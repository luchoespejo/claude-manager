//go:build windows

package notify

import (
	"os"
	"os/exec"
	"syscall"
)

// toastScript muestra una notificación nativa (toast) con las clases de WinRT que trae todo Windows 10 y 11, sin instalar nada.
// El título y el mensaje viajan por variables de entorno, nunca dentro del script: lo que dice una sesión no puede inyectar
// PowerShell. El AppId es el de Windows PowerShell, el único que un toast puede usar sin registrar la app.
const toastScript = `$ErrorActionPreference='Stop'
[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]
$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$t=$x.GetElementsByTagName('text')
[void]$t.Item(0).AppendChild($x.CreateTextNode($env:CM_TOAST_TITLE))
[void]$t.Item(1).AppendChild($x.CreateTextNode($env:CM_TOAST_MSG))
$n=[Windows.UI.Notifications.ToastNotification]::new($x)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($n)`

func desktopOther(title, msg string) {
	cmd := exec.Command("powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", toastScript)
	cmd.Env = append(os.Environ(), "CM_TOAST_TITLE="+title, "CM_TOAST_MSG="+msg)
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true}
	cmd.Run()
}
