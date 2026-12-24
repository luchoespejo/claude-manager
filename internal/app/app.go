// Claude Manager: servidor en Go.
//
// El servidor es dueño de las terminales; la ventana de la PC y la app del celular son clientes que se conectan
// y se desconectan sin afectar a las sesiones.
package app

import (
	"crypto/rand"
	"encoding/base64"
	"flag"
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/window"
	"io/fs"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"time"

	"github.com/luchoespejo/claude-manager/internal/chat"
	"github.com/luchoespejo/claude-manager/internal/dictation"
	"github.com/luchoespejo/claude-manager/internal/ghpr"
	"github.com/luchoespejo/claude-manager/internal/httpgzip"
	"github.com/luchoespejo/claude-manager/internal/hub"
	"github.com/luchoespejo/claude-manager/internal/jira"
	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/perms"
	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/repoinfo"
	"github.com/luchoespejo/claude-manager/internal/resources"
	"github.com/luchoespejo/claude-manager/internal/settings"
	"github.com/luchoespejo/claude-manager/internal/usage"
	"github.com/luchoespejo/claude-manager/internal/web"
)

// staticFS es la interfaz de la PC, embebida en el binario por el paquete web.
var staticFS = web.FS

type App struct {
	// chatLaunch lanza el claude del modo chat; nil es el real (chat.LaunchClaude). Los tests ponen uno falso.
	chatLaunch chat.Launcher
	Port       int
	Runtime    string // carpeta de esta instancia: otro puerto, otra carpeta
	Token      string
	Root       string // carpeta del binario, para buscar profiles.json
	State      *Store
	Hub        *hub.Hub
	Usage      *usage.Store
	Settings   *SettingsStore
	Orch       *orch.Service
	Remote     *remote.Store
	Perms      *perms.Perms
	Voice      *dictation.Transcriber
	Res        *resources.Monitor // consumo por sesión (ver recursos.go)
	Baul       string             // carpeta del baúl; vacío = ~/privado/baul (ver baul.go)
	Jira       *jira.Service      // cuentas de Jira y sus tarjetas (jira.go)
	PRs        *ghpr.Service      // pull requests abiertos del repo de una sesión, vía gh
	Repos      *repoinfo.Cache    // a qué repo y rama pertenece la carpeta de cada sesión (el panel agrupa por repo)

	remotoMu   sync.Mutex      // protege remotoOpen
	remotoOpen map[string]bool // PCs remotas con ventana abierta (ver remotos.go)

	latest latestRelease // última versión publicada (ver latest.go)
}

// Main es el punto de entrada del servidor: lee los flags y arranca. cmd/claude-manager solo lo llama.
func Main() {
	port := flag.Int("port", envInt("CPM3_PORT", 8790), "puerto local (nunca escucha fuera de 127.0.0.1)")
	noWindow := flag.Bool("no-window", false, "no abrir la ventana al arrancar")
	tray := flag.Bool("tray", runtime.GOOS == "windows", "icono en la bandeja del sistema (Linux y Windows; en Windows va activado): abrir, reiniciar y salir")
	install := flag.Bool("instalar", false, "instalar como servicio de usuario y agregar la app al menú")
	uninstall := flag.Bool("desinstalar", false, "quitar el servicio y la entrada del menú")
	open := flag.Bool("abrir", false, "abrir la ventana (arranca el servicio si hace falta): lo que lanza el menú")
	otraPC := flag.String("remoto", "", "abrir la ventana de otra PC (por SSH) con ese nombre de la lista y salir al cerrarla")
	flag.Parse()
	if !*install && !*uninstall {
		hideOwnConsole() // en Windows, sin esto el servidor deja una ventana de consola abierta
	}
	switch {
	case *otraPC != "":
		os.Exit(remotoCmd(*otraPC))
	case *install:
		os.Exit(installCmd(*port))
	case *uninstall:
		os.Exit(uninstallCmd())
	case *open:
		os.Exit(openCmd(*port))
	}

	home, _ := os.UserHomeDir()
	os.Setenv("PATH", withLocalBin(os.Getenv("PATH"), home))
	root := exeDir()
	runtimeDir := runtimeFor(*port)
	if err := os.MkdirAll(runtimeDir, 0o700); err != nil {
		log.Fatal(err)
	}

	app := &App{Port: *port, Runtime: runtimeDir, Root: root, Token: loadToken(runtimeDir), Hub: hub.New(), Baul: os.Getenv("CPM3_BAUL")}
	app.Repos = repoinfo.New(app.Hub.Changed)
	app.Remote = remote.New(runtimeDir)
	app.PRs = ghpr.New()
	app.Perms = perms.New()
	app.Voice = dictation.New(runtimeDir, app.Hub.Changed)
	app.Res = resources.New()
	app.Usage = usage.Open(runtimeDir)
	app.Settings = settings.Open(runtimeDir)
	app.Jira = jira.New(runtimeDir, jira.Deps{OnChange: app.Hub.Changed, Notify: app.jiraNotify})
	app.Orch = orch.New(appHost{app})
	app.State = openStore(app)
	app.State.restore()
	go app.jiraLoop()
	go app.memLoop()

	ln, err := listenRetry(fmt.Sprintf("127.0.0.1:%d", *port), 10*time.Second)
	if err != nil {
		log.Fatalf("el puerto %d está ocupado: %v", *port, err)
	}
	url := localURL(*port, app.Token)
	log.Printf("Claude Manager en http://127.0.0.1:%d (runtime %s)", *port, runtimeDir)
	if !*noWindow {
		go window.OpenLocal(app.Runtime, *port, url)
	} else {
		// Sin ventana, la URL con la clave es la forma de entrar. Va a la consola, que es local.
		log.Printf("abrí: %s", url)
	}

	if *tray {
		app.startTray()
	}

	srv := &http.Server{Handler: app.routes(), ReadHeaderTimeout: 10 * time.Second}
	log.Fatal(srv.Serve(ln))
}

func (a *App) routes() http.Handler {
	mux := http.NewServeMux()
	sub, _ := fs.Sub(staticFS, "static")
	mux.Handle("GET /static/", http.StripPrefix("/static/", http.FileServerFS(sub)))
	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		http.ServeFileFS(w, r, sub, "index.html")
	})

	mux.HandleFunc("GET /api/autostart", a.apiGetAutostart)
	mux.HandleFunc("PUT /api/autostart", a.apiPutAutostart)
	mux.HandleFunc("POST /api/restart", a.apiRestart)
	mux.HandleFunc("GET /api/claude/version", a.apiClaudeVersion)
	mux.HandleFunc("POST /api/claude/update", a.apiClaudeUpdate)
	mux.HandleFunc("GET /login", a.apiRemoteLogin)
	mux.HandleFunc("POST /login", a.apiRemoteLogin)
	mux.HandleFunc("POST /api/test-phone", a.apiTestPhone)
	mux.HandleFunc("GET /api/remotos", a.apiRemotos)
	mux.HandleFunc("PUT /api/remotos", a.apiPutRemotos)
	mux.HandleFunc("POST /api/remotos/{name}/abrir", a.apiOpenRemoto)
	mux.HandleFunc("GET /api/remote", a.apiRemote)
	mux.HandleFunc("POST /api/remote/rotate", a.apiRemoteRotate)
	mux.HandleFunc("GET /m", a.pageHandler("m.html"))
	mux.HandleFunc("GET /manifest.webmanifest", a.manifest)
	mux.HandleFunc("GET /api/version", a.apiVersion)
	mux.HandleFunc("GET /api/about", a.apiAbout)
	mux.HandleFunc("GET /api/m/sessions", a.apiMobileSessions)
	mux.HandleFunc("GET /api/m/recent", a.apiMobileRecent)
	mux.HandleFunc("GET /api/m/chats", a.apiChatsAll)
	mux.HandleFunc("GET /api/m/commands", a.apiMobileCommands)
	mux.HandleFunc("POST /api/m/trust/{id}", a.apiMobileTrust)
	mux.HandleFunc("GET /api/suggest", a.apiSuggest)
	mux.HandleFunc("GET /api/permissions", a.apiPermissions)
	mux.HandleFunc("POST /api/permissions/{id}", a.apiDecidePermission)
	mux.HandleFunc("POST /api/transcribe/warm", a.apiTranscribeWarm)
	mux.HandleFunc("POST /api/transcribe", a.apiTranscribe)
	mux.HandleFunc("POST /api/baul", a.apiBaulGuardar)
	mux.HandleFunc("GET /api/baul", a.apiBaulLista)
	mux.HandleFunc("DELETE /api/baul/{id}", a.apiBaulBorrar)
	mux.HandleFunc("POST /api/sessions/{id}/image", a.apiPasteImage)
	mux.HandleFunc("POST /api/sessions/{id}/attach", a.apiAttachFile)
	mux.HandleFunc("GET /ws/chat/{id}", a.wsChat)
	mux.HandleFunc("GET /api/state", a.apiState)
	mux.HandleFunc("GET /api/profiles", a.apiProfiles)
	mux.HandleFunc("GET /api/dirs", a.apiDirs)
	mux.HandleFunc("GET /api/repo", a.apiRepo)
	mux.HandleFunc("POST /api/mkdir", a.apiMkdir)
	mux.HandleFunc("GET /api/profiles/{name}/models", a.apiModels)
	mux.HandleFunc("GET /api/profiles/{name}/auth", a.apiProfileAuth)
	mux.HandleFunc("GET /api/usage", a.apiUsage)
	mux.HandleFunc("GET /api/resources", a.apiResources)
	mux.HandleFunc("POST /api/profiles", a.apiAddProfile)
	mux.HandleFunc("DELETE /api/profiles/{name}", a.apiDeleteProfile)
	mux.HandleFunc("GET /api/library/defaults", a.apiLibraryDefaults)
	mux.HandleFunc("GET /api/settings", a.apiGetSettings)
	mux.HandleFunc("PUT /api/settings", a.apiPutSettings)
	mux.HandleFunc("POST /api/tasks", a.apiCreateTask)
	mux.HandleFunc("PATCH /api/tasks/{id}", a.apiPatchTask)
	mux.HandleFunc("DELETE /api/tasks/{id}", a.apiDeleteTask)
	mux.HandleFunc("POST /api/open", a.apiOpen)
	mux.HandleFunc("GET /api/resolve", a.apiResolve)

	mux.HandleFunc("POST /api/workspaces", a.apiCreateWorkspace)
	mux.HandleFunc("PATCH /api/workspaces/{id}", a.apiPatchWorkspace)
	mux.HandleFunc("DELETE /api/workspaces/{id}", a.apiDeleteWorkspace)

	mux.HandleFunc("POST /api/sessions", a.apiCreateSession)
	mux.HandleFunc("PATCH /api/sessions/{id}", a.apiPatchSession)
	mux.HandleFunc("DELETE /api/sessions/{id}", a.apiDeleteSession)
	mux.HandleFunc("POST /api/sessions/{id}/restart", a.apiRestartSession)
	mux.HandleFunc("POST /api/sessions/{id}/reveal", a.apiRevealSession)
	mux.HandleFunc("POST /api/sessions/{id}/seen", a.apiSeenSession)
	mux.HandleFunc("GET /api/sessions/{id}/worktree", a.apiSessionWorktree)

	mux.HandleFunc("POST /api/sessions/{id}/fork", a.apiForkSession)

	mux.HandleFunc("GET /api/sessions/{id}/git", a.apiGitStatus)
	mux.HandleFunc("GET /api/sessions/{id}/git/diff", a.apiGitDiff)
	mux.HandleFunc("GET /api/sessions/{id}/git/graph", a.apiGitGraph)
	mux.HandleFunc("GET /api/sessions/{id}/git/commit", a.apiGitCommitInfo)
	mux.HandleFunc("GET /api/sessions/{id}/git/inout", a.apiGitInOut)
	mux.HandleFunc("GET /api/sessions/{id}/git/file", a.apiGitFile)
	mux.HandleFunc("GET /api/sessions/{id}/prs", a.apiPRs)
	mux.HandleFunc("GET /api/sessions/{id}/prs/{n}", a.apiPR)
	mux.HandleFunc("GET /api/prs", a.apiPRInbox)
	mux.HandleFunc("GET /api/prs/repos", a.apiPRRepos)
	mux.HandleFunc("GET /api/prs/{owner}/{repo}/{n}", a.apiPRInboxOne)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/review", a.apiPRReview)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/merge", a.apiPRMerge)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/agent", a.apiPRAgent)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/send", a.apiPRSend)
	// Celular (ver prs_mobile.go): ver y escribir usan los mismos manejadores; lanzar un revisor arma el mensaje acá.
	mux.HandleFunc("GET /api/m/prs", a.apiMobilePRInbox)
	mux.HandleFunc("GET /api/m/prs/{owner}/{repo}/{n}", a.apiPRInboxOne)
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/review", a.apiPRReview)
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/merge", a.apiPRMerge)
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/agent", a.apiMobilePRAgent)
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/send", a.apiMobilePRSend)
	a.registerJiraRoutes(mux)
	a.registerVozRoutes(mux)
	a.registerChatRoutes(mux)
	mux.HandleFunc("POST /api/jira/open", a.apiJiraOpen)
	mux.HandleFunc("PUT /api/sessions/{id}/jira", a.apiJiraLink)
	mux.HandleFunc("DELETE /api/sessions/{id}/jira", a.apiJiraLink)
	mux.HandleFunc("GET /api/inspect", a.apiInspect)
	// Solo lectura para el celular (abiertas a propósito en remoteAllowed): tarjetas ya traídas y avisos.
	mux.HandleFunc("POST /api/m/jira/open", a.apiMobileJiraOpen)
	mux.HandleFunc("GET /api/m/jira/issue", a.apiMobileJiraIssue)
	mux.HandleFunc("POST /api/sessions/{id}/git/fetch", a.apiGitFetch)
	mux.HandleFunc("POST /api/sessions/{id}/git/stage", a.apiGitStage)
	mux.HandleFunc("POST /api/sessions/{id}/git/unstage", a.apiGitUnstage)
	mux.HandleFunc("POST /api/sessions/{id}/git/commit", a.apiGitCommit)
	mux.HandleFunc("GET /api/sessions/{id}/files", a.apiFiles)
	mux.HandleFunc("GET /api/sessions/{id}/chats", a.apiChats)
	mux.HandleFunc("GET /api/sessions/{id}/file", a.apiFile)
	mux.HandleFunc("GET /api/sessions/{id}/image", a.apiImage)
	mux.HandleFunc("GET /api/read", a.apiRead)
	mux.HandleFunc("GET /api/raw", a.apiRaw)

	mux.HandleFunc("GET /api/jobs/{id}/diff", a.apiJobDiff)
	mux.HandleFunc("POST /api/jobs/{id}/answer", a.apiJobAnswer)
	mux.HandleFunc("POST /api/jobs/{id}/cancel", a.apiJobCancel)
	mux.HandleFunc("POST /api/orch/{id}/stop", a.apiOrchStop)
	mux.HandleFunc("PUT /api/orch/{id}/limits", a.apiOrchLimits)
	mux.HandleFunc("GET /api/m/orch", a.apiMobileOrch)
	mux.HandleFunc("GET /api/m/orch/library", a.apiMobileOrchLibrary)
	mux.HandleFunc("POST /api/runs/{id}/apply", a.apiRunApply)
	mux.HandleFunc("POST /api/runs/{id}/deliver", a.apiRunDeliver)
	mux.HandleFunc("POST /api/runs/{id}/discard", a.apiRunDiscard)
	mux.HandleFunc("GET /api/runs/{id}/diff", a.apiRunDiff)
	mux.HandleFunc("POST /api/jobs/{id}/discard", a.apiJobDiscard)
	mux.HandleFunc("DELETE /api/jobs/{id}", a.apiJobRemove)

	mux.HandleFunc("POST /mcp/o/{id}", a.apiMCP)
	mux.HandleFunc("POST /mcp/w/{id}", a.apiMCP)
	mux.HandleFunc("POST /mcp/s/{id}", a.apiEntreMCP)
	mux.HandleFunc("POST /hook/worker", a.apiWorkerHook)
	mux.HandleFunc("POST /hook", a.apiHook)
	mux.HandleFunc("POST /hook/statusline", a.apiStatusline)
	mux.HandleFunc("GET /ws/events", a.wsEvents)
	mux.HandleFunc("GET /ws/term/{id}", a.wsTerm)
	return httpgzip.Handler(idioma.Middleware(a.guard(mux)))
}

func loadToken(dir string) string {
	path := filepath.Join(dir, "token")
	if b, err := os.ReadFile(path); err == nil && len(strings.TrimSpace(string(b))) >= 24 {
		return strings.TrimSpace(string(b))
	}
	buf := make([]byte, 24)
	if _, err := rand.Read(buf); err != nil {
		log.Fatal(err)
	}
	tok := base64.RawURLEncoding.EncodeToString(buf)
	if err := os.WriteFile(path, []byte(tok), 0o600); err != nil {
		log.Fatal(err)
	}
	return tok
}

func exeDir() string {
	// Con `go run` el ejecutable vive en una carpeta temporal: ahí se usa la carpeta actual.
	exe, err := os.Executable()
	if err == nil && !strings.Contains(exe, os.TempDir()+"/go-build") {
		return filepath.Dir(exe)
	}
	wd, _ := os.Getwd()
	return wd
}

func envInt(name string, def int) int {
	var n int
	if _, err := fmt.Sscanf(os.Getenv(name), "%d", &n); err == nil && n > 0 {
		return n
	}
	return def
}
