# Compila los sombreadores del motor gráfico (HLSL) con las mismas opciones que su build.rs. fxc.exe solo corre en Windows; con el resultado
# en escritorio/recursos/sombreadores, la ventana de Windows se arma desde Linux. Solo hace falta al cambiar de versión de GPUI.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$sale = New-Item -ItemType Directory -Force "$raiz\sombreadores"
$v = [regex]::Match((Get-Content "$raiz\escritorio\Cargo.lock" -Raw), 'name = "gpui_renderer_d3d11"\r?\nversion = "([^"]+)"').Groups[1].Value
curl.exe -fsSL -o crate.tgz "https://static.crates.io/crates/gpui_renderer_d3d11/gpui_renderer_d3d11-$v.crate"
tar -xzf crate.tgz
$hlsl = Resolve-Path "gpui_renderer_d3d11-$v\src\shaders.hlsl"
$fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" | Sort-Object FullName | Select-Object -Last 1
foreach ($m in 'quad', 'opaque_quad', 'shadow', 'path_tile', 'underline', 'monochrome_sprite', 'subpixel_sprite', 'polychrome_sprite') {
  foreach ($e in @('vertex', 'vs'), @('fragment', 'ps')) {
    & $fxc.FullName /nologo /T "$($e[1])_4_1" /E "$($m)_$($e[0])" /Fo "$sale\$($m)_$($e[1]).cso" /O3 $hlsl
    if ($LASTEXITCODE -ne 0) { exit 1 }
  }
}
(Get-FileHash $hlsl -Algorithm SHA256).Hash.ToLower() | Set-Content -NoNewline "$sale\origen.sha256"
Get-ChildItem $sale
