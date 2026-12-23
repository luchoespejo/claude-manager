# Lanzador para Windows: compila, arranca y mantiene viva la instancia (equivale a lanzar.sh).
#
#   .\lanzar.ps1                 compila y corre; si el proceso muere, lo levanta de nuevo
#   .\lanzar.ps1 -Vigilar        además, si cambia el código (cmd\ o internal\), recompila y reinicia solo
#   .\lanzar.ps1 -SinVentana     no abre la ventana (la URL con la clave sale por consola)
#
# Puerto: CPM3_PORT (8790 por defecto). Para probar sin tocar la instancia real: $env:CPM3_PORT=8791.
#
# Recompila antes de reiniciar: si el código nuevo no compila, sigue corriendo la versión anterior. Reiniciar corta las
# sesiones (las terminales viven en este proceso).
param([switch]$Vigilar, [switch]$SinVentana)

Set-Location $PSScriptRoot
$puerto = if ($env:CPM3_PORT) { $env:CPM3_PORT } else { '8790' }
$bin = Join-Path $PSScriptRoot 'claude-manager.exe'
$extra = @(); if ($SinVentana) { $extra += '-no-window' }
$script:proc = $null

function Compilar {
    # Se compila aparte y se mueve: un .exe en uso no se puede pisar, pero sí reemplazar una vez parado el proceso.
    go build -o "$bin.next" ./cmd/claude-manager
    return ($LASTEXITCODE -eq 0)
}

function Huella {
    $archivos = Get-ChildItem cmd, internal -Recurse -File -Exclude '*_test.go' | Select-Object FullName, LastWriteTimeUtc, Length
    $archivos += Get-ChildItem go.mod, go.sum -File | Select-Object FullName, LastWriteTimeUtc, Length
    return ($archivos | ForEach-Object { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks) $($_.Length)" }) -join "`n"
}

function Arrancar {
    $script:proc = Start-Process $bin -ArgumentList (@('-port', $puerto) + $extra) -PassThru -NoNewWindow
    $script:inicio = Get-Date
    Write-Host "[lanzar] servidor en 127.0.0.1:$puerto (pid $($script:proc.Id))"
}

function Parar {
    # Solo el proceso que arrancó este script, nunca otro claude-manager que corra en la máquina.
    if ($script:proc -and -not $script:proc.HasExited) {
        Stop-Process -Id $script:proc.Id -Force
        $script:proc.WaitForExit(5000) | Out-Null
    }
}

if (-not (Compilar)) { Write-Error '[lanzar] no compila; no hay nada que correr'; exit 1 }
Move-Item -Force "$bin.next" $bin
Arrancar
$ultima = Huella
$caidas = 0
try {
    while ($true) {
        Start-Sleep 2
        if ($script:proc.HasExited) {
            # Solo cuenta como caída «en bucle» si duró poco; una que corrió horas no suma.
            if (((Get-Date) - $script:inicio).TotalSeconds -lt 20) { $caidas++ } else { $caidas = 1 }
            if ($caidas -ge 5) { Write-Error '[lanzar] cayó 5 veces seguidas; me rindo'; exit 1 }
            Write-Host "[lanzar] el proceso cayó; reintento en 3 s ($caidas/5)"
            Start-Sleep 3
            Arrancar
            continue
        }
        if ($Vigilar) {
            $ahora = Huella
            if ($ahora -ne $ultima) {
                Start-Sleep 2   # que termine de guardar varios archivos seguidos
                $ultima = Huella
                Write-Host '[lanzar] cambió el código; compilo'
                if (Compilar) {
                    Write-Host '[lanzar] reinicio con la versión nueva'
                    Parar
                    Move-Item -Force "$bin.next" $bin
                    Arrancar
                } else {
                    Remove-Item -Force "$bin.next" -ErrorAction SilentlyContinue
                    Write-Warning '[lanzar] no compila; sigue corriendo la versión anterior'
                }
            }
        }
    }
} finally {
    Write-Host '[lanzar] apagando'
    Parar
}
