# Prueba en Windows: levanta un servidor aparte, le crea una sesión, abre la ventana nativa y saca capturas en «capturas».
# Falla si la ventana no abre o se cierra sola. Usa un puerto y una carpeta propios: no toca una instalación que ya esté andando.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$fotos = New-Item -ItemType Directory -Force "$raiz\capturas"
# El TEMP de GitHub viene con el nombre corto (RUNNER~1); Get-Item lo deja igual, por eso se usa la carpeta del usuario.
$lugar = New-Item -ItemType Directory -Force "$env:USERPROFILE\cm-prueba"
Copy-Item "$raiz\claude-manager.exe", "$raiz\claude-manager-nativa.exe" $lugar
$repo = New-Item -ItemType Directory -Force "$lugar\proyecto"
'# Proyecto de ejemplo' | Set-Content "$repo\LEEME.md"
git -C $repo init -q
@{ profiles = @(@{ name = 'Prueba'; label = 'PRUEBA'; configDir = "$lugar\cuenta"; color = '#4fb3ff'; extraEnv = @{} }) } |
  ConvertTo-Json -Depth 5 | Set-Content "$lugar\profiles.json"

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Foto($nombre) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $i.Save("$fotos\$nombre.png")
}
function Teclas($t, $espera = 1500) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $espera }

# Como la abre el acceso directo. Sin -Wait: espera también a los programas hijos, y la ventana queda abierta.
function Abrir {
  $p = Start-Process "$lugar\claude-manager.exe" '-abrir -port 8791' -WindowStyle Hidden -PassThru
  if (-not $p.WaitForExit(20000)) { throw '«-abrir» no terminó' }
}

$servidor = $ventana = $null
# Los tests de la ventana, compilados en la PC: scripts/empaquetar.sh pruebas-windows.
if (Test-Path "$raiz\pruebas-ventana.exe") {
  & "$raiz\pruebas-ventana.exe" 2>&1 | Out-String -Stream | Where-Object { $_ -notmatch ' ok$' }
  if ($LASTEXITCODE -ne 0) { throw 'Fallaron tests de la ventana' }
}

try {
  $servidor = Start-Process "$lugar\claude-manager.exe" '-port 8791 -no-window -tray=false' -PassThru -WindowStyle Hidden `
    -RedirectStandardError "$fotos\servidor.log"
  $clave = "$lugar\.runtime-8791\token"
  foreach ($i in 1..60) { if (Test-Path $clave) { break }; Start-Sleep -Milliseconds 250 }
  Start-Sleep 1
  $cab = @{ Cookie = "cpm3=$((Get-Content $clave -Raw).Trim())"; Origin = 'http://127.0.0.1:8791' }
  $cuerpo = @{ cwd = "$repo"; kind = 'shell'; profile = 'Prueba'; name = 'proyecto' } | ConvertTo-Json
  $sesion = Invoke-RestMethod http://127.0.0.1:8791/api/sessions -Method Post -Headers $cab -ContentType application/json -Body $cuerpo

  # El servidor tiene que encontrar la ventana al lado suyo.
  Abrir
  Start-Sleep 6
  $ventana = Get-Process claude-manager-nativa -ErrorAction SilentlyContinue
  Foto '1-abre'
  if (-not $ventana) { throw 'La ventana no quedó abierta' }
  Abrir
  Start-Sleep 1
  $cuantas = @(Get-Process claude-manager-nativa).Count
  if ($cuantas -ne 1) { throw "Abrir de nuevo tenía que traerla al frente, y ahora hay $cuantas" }

  [void](New-Object -ComObject WScript.Shell).AppActivate($ventana.Id)
  Teclas '^+p' 1000
  Teclas 'proyecto' 800
  Teclas '{ENTER}' 3000
  Teclas 'echo hola desde $PWD{ENTER}'
  Foto '2-sesion'
  Teclas '^+j' 3500
  Teclas 'echo terminal de abajo{ENTER}'
  Foto '3-terminal-de-abajo'
  Teclas 'sleep 60{ENTER}'
  Teclas '^c'
  Teclas 'echo se pudo cortar{ENTER}'
  Foto '3b-ctrl-c'
  Teclas '^+n' 2500
  Foto '4-sesion-nueva'
  Teclas '{ESC}'
  Teclas '^,' 2500
  Teclas '{UP}'
  Foto '5-ajustes'
  foreach ($i in 1..9) { Teclas '{DOWN}' 200 }
  Start-Sleep 1
  Foto '6-acerca'
  if ($ventana.HasExited) { throw 'La ventana se cerró sola' }
  "Memoria de la ventana: $([math]::Round((Get-Process -Id $ventana.Id).WorkingSet64 / 1MB)) MB"
  "Sesión: $($sesion.id)"
} catch {
  Foto 'falla'
  throw
} finally {
  Get-Process claude-manager-nativa -ErrorAction SilentlyContinue | Where-Object Path -like "$lugar*" | Stop-Process -Force
  if ($servidor -and -not $servidor.HasExited) { taskkill /F /T /PID $servidor.Id 2>&1 | Out-Null }
  $global:LASTEXITCODE = 0 # que un hijo ya haya terminado no es una falla
}
