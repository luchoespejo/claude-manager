; Instalador de Claude Manager para Windows (Inno Setup 6). Lo arma scripts/empaquetar.sh. A mano, en Windows:
;   iscc /DAppVersion=0.1.0 instalador\claude-manager.iss
;
; Instala por usuario, sin pedir administrador, en %LocalAppData%\Programs\Claude Manager. Copia el .exe y le pide que se
; instale él mismo (-instalar: acceso directo del menú Inicio e inicio automático), que es la misma lógica que usa
; `claude-manager.exe -instalar` a mano. El estado (.runtime-*) y los logins de las cuentas quedan junto al .exe y NO se
; borran al desinstalar: son datos del usuario.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Exe
  #define Exe "..\claude-manager.exe"
#endif
; La ventana. El servidor la busca al lado suyo y, si no está, abre Edge o Chrome.
#ifndef Nativa
  #define Nativa "..\claude-manager-nativa.exe"
#endif

[Setup]
AppId={{6F0C2B7A-4E0E-4C3B-9D58-5B9A6C0E1A21}
AppName=Claude Manager
AppVersion={#AppVersion}
AppPublisher=luchoespejo
DefaultDirName={localappdata}\Programs\Claude Manager
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputBaseFilename=Claude-Manager-Setup-{#AppVersion}
OutputDir=..\dist
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
SetupIconFile=..\escritorio\recursos\app.ico
UninstallDisplayIcon={app}\claude-manager-nativa.exe
UninstallDisplayName=Claude Manager
; Sin esto Inno intentaría cerrar el servidor por su cuenta; lo hace -desinstalar (ver [Code]).
CloseApplications=no

; Se elige solo según el idioma de Windows. El primero es el que queda para cualquier otro.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.Creando=Creating the shortcut and autostart entry...
es.Creando=Creando el acceso directo y el inicio automático...
en.Abrir=Open Claude Manager
es.Abrir=Abrir Claude Manager

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Nativa}"; DestDir: "{app}"; Flags: ignoreversion

[Run]
; -instalar crea el acceso directo y el inicio automático, y falla si el puerto 8790 lo tiene otra instancia.
Filename: "{app}\claude-manager.exe"; Parameters: "-instalar"; Flags: runhidden; StatusMsg: "{cm:Creando}"
Filename: "{app}\claude-manager.exe"; Parameters: "-abrir"; Description: "{cm:Abrir}"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\claude-manager.exe"; Parameters: "-desinstalar"; Flags: runhidden; RunOnceId: "QuitarClaudeManager"

[Code]
// Al actualizar, la versión instalada hay que pararla antes de reemplazar el .exe (Windows no deja pisar uno en uso).
// -desinstalar corta el servidor y quita el acceso directo y el inicio automático; [Run] los vuelve a crear.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Viejo: String;
  Codigo: Integer;
begin
  if CurStep = ssInstall then begin
    Viejo := ExpandConstant('{app}\claude-manager.exe');
    if FileExists(Viejo) then
      Exec(Viejo, '-desinstalar', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
  end;
end;
