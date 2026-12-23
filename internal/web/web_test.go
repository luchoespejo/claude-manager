package web

import (
	"io/fs"
	"regexp"
	"strings"
	"testing"
)

// La interfaz tiene que andar sin internet: nada de scripts, estilos ni fuentes pedidos a un CDN. Lo de terceros va en
// static/vendor (ver su README). Los enlaces de navegación (<a href>) y los textos de ayuda no cuentan.
var externo = regexp.MustCompile(`(?:src|href)\s*=\s*["']https?://|\.src\s*=\s*["']https?://|url\(\s*["']?https?://|@import\s+["']?https?://`)

func TestInterfazNoPideNadaAInternet(t *testing.T) {
	err := fs.WalkDir(FS, "static", func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() || strings.HasPrefix(p, "static/vendor/") {
			return err
		}
		if !strings.HasSuffix(p, ".html") && !strings.HasSuffix(p, ".js") && !strings.HasSuffix(p, ".css") {
			return nil
		}
		b, err := fs.ReadFile(FS, p)
		if err != nil {
			return err
		}
		for i, l := range strings.Split(string(b), "\n") {
			if externo.MatchString(l) && !strings.Contains(l, "<a ") {
				t.Errorf("%s:%d pide un recurso a internet: %s", p, i+1, strings.TrimSpace(l))
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

func TestVendorEmbebido(t *testing.T) {
	for _, f := range []string{"xterm/xterm.js", "xterm/xterm.css", "xterm/addon-fit.js", "xterm/addon-webgl.js", "marked.min.js", "purify.min.js", "qrcode.min.js", "fonts/fonts.css", "fonts/Figtree.woff2", "fonts/JetBrainsMono.woff2", "fonts/CascadiaCode-Regular.woff2", "fonts/CascadiaCode-Bold.woff2", "fonts/FiraCode-Regular.woff2", "fonts/FiraCode-Bold.woff2", "fonts/Hack-Regular.woff2", "fonts/Hack-Bold.woff2", "fonts/SourceCodePro-Regular.woff2", "fonts/SourceCodePro-Bold.woff2", "fonts/IBMPlexMono-Regular.woff2", "fonts/IBMPlexMono-Bold.woff2", "fonts/GeistMono-Regular.woff2", "fonts/GeistMono-Bold.woff2", "fonts/UbuntuMono-Regular.woff2", "fonts/UbuntuMono-Bold.woff2", "fonts/VictorMono-Regular.woff2", "fonts/VictorMono-Bold.woff2", "fonts/RobotoMono-Regular.woff2", "fonts/RobotoMono-Bold.woff2", "fonts/Inconsolata-Regular.woff2", "fonts/Inconsolata-Bold.woff2", "fonts/CommitMono-Regular.woff2", "fonts/CommitMono-Bold.woff2", "fonts/MapleMono-Regular.woff2", "fonts/MapleMono-Bold.woff2"} {
		if b, err := fs.ReadFile(FS, "static/vendor/"+f); err != nil || len(b) == 0 {
			t.Errorf("falta static/vendor/%s", f)
		}
	}
}

// Cada <script src> y <link href> de las páginas tiene que existir en lo embebido: un archivo movido o mal escrito
// dejaría la interfaz a medias sin ningún error del servidor.
var refLocal = regexp.MustCompile(`(?:src|href)="/static/([^"]+)"`)

func TestPaginasApuntanAArchivosQueExisten(t *testing.T) {
	for _, page := range []string{"static/index.html", "static/m.html"} {
		b, err := fs.ReadFile(FS, page)
		if err != nil {
			t.Fatal(err)
		}
		refs := refLocal.FindAllStringSubmatch(string(b), -1)
		if page == "static/index.html" && len(refs) < 20 {
			t.Fatalf("index.html debería referenciar sus css y js, encontré %d", len(refs))
		}
		for _, m := range refs {
			if _, err := fs.Stat(FS, "static/"+m[1]); err != nil {
				t.Errorf("%s apunta a /static/%s y no existe", page, m[1])
			}
		}
	}
}
