<#
.SYNOPSIS
    Compila, instala (.msi) y configura arranque inmediato de alta prioridad para Horizon (Zenith + Harbor).

.PARAMETER SkipBuild
    Omite la compilacion y usa los .msi ya generados en target\release\bundle\msi\.

.EXAMPLE
    .\install-horizon.ps1
.EXAMPLE
    .\install-horizon.ps1 -SkipBuild
#>
param(
    [switch]$SkipBuild,
    [switch]$OnlyHarbor,
    [switch]$OnlyZenith,
    [switch]$InstallOnly,
    [switch]$KeepScancodeMap,
    [string]$TargetUser = "$env:USERDOMAIN\$env:USERNAME"
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path

$ZenithDir = Join-Path $Root 'zenith'
$HarborDir = Join-Path $Root 'harbor'
$ZenithMsiGlob = Join-Path $ZenithDir 'src-tauri\target\release\bundle\msi\Zenith_*.msi'
$HarborMsiGlob = Join-Path $HarborDir 'src-tauri\target\release\bundle\msi\Harbor_*.msi'

function Write-Step($msg) {
    Write-Host "`n==> $msg" -ForegroundColor Cyan
}

function Find-InstalledExe([string]$AppName, [string]$ExeName) {
    $candidates = @(
        (Join-Path $env:ProgramFiles "$AppName\$ExeName"),
        (Join-Path ${env:ProgramFiles(x86)} "$AppName\$ExeName"),
        (Join-Path $env:LOCALAPPDATA "$AppName\$ExeName"),
        (Join-Path $env:LOCALAPPDATA "Programs\$AppName\$ExeName")
    )
    foreach ($p in $candidates) {
        if ($p -and (Test-Path $p)) { return $p }
    }
    return $null
}

function Register-FastLogonTask([string]$TaskName, [string]$ExePath, [string]$UserId) {
    $workDir = if ($env:USERPROFILE -and (Test-Path $env:USERPROFILE)) { $env:USERPROFILE } else { Split-Path -Parent $ExePath }
    $action = New-ScheduledTaskAction -Execute $ExePath -WorkingDirectory $workDir
    $trigger = New-ScheduledTaskTrigger -AtLogOn -User $UserId
    $principal = New-ScheduledTaskPrincipal -UserId $UserId -LogonType Interactive -RunLevel Limited

    $settings = New-ScheduledTaskSettingsSet `
        -AllowStartIfOnBatteries `
        -DontStopIfGoingOnBatteries `
        -StartWhenAvailable `
        -ExecutionTimeLimit (New-TimeSpan -Seconds 0) `
        -MultipleInstances IgnoreNew

    # Prioridad real en Windows Task Scheduler:
    # 0=Realtime, 1=High, 2-3=AboveNormal, 4-6=Normal, 7-8=BelowNormal, 9-10=Idle.
    # Usamos 2 (AboveNormal real) para que arranque con prioridad por encima del resto de apps.
    $settings.Priority = 2

    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue
    Register-ScheduledTask `
        -TaskName $TaskName `
        -Action $action `
        -Trigger $trigger `
        -Principal $principal `
        -Settings $settings `
        -Description "Inicio inmediato de alta prioridad para $TaskName (suite Horizon)" `
        -Force | Out-Null

    Write-Host "  [OK] Tarea '$TaskName' registrada (AtLogon, 0s delay, Priority=2 AboveNormal) -> $ExePath" -ForegroundColor Green
}

function Clear-OrphanedMsiProduct([string]$AppName) {
    $compressedGuids = New-Object System.Collections.Generic.HashSet[string]

    # 1) Buscar en HKLM:\SOFTWARE\Classes\Installer\Products por ProductName exacto
    $prodRoot = 'HKLM:\SOFTWARE\Classes\Installer\Products'
    Get-ChildItem $prodRoot -ErrorAction SilentlyContinue | ForEach-Object {
        $props = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        if ($props.ProductName -eq $AppName) {
            [void]$compressedGuids.Add($_.PSChildName)
            Remove-Item -Path $_.PSPath -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    # 2) Buscar en Uninstall por DisplayName exacto (intentar /x primero y si falla limpiar clave)
    $uninstRoot = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
    Get-ChildItem $uninstRoot -ErrorAction SilentlyContinue | ForEach-Object {
        $props = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        if ($props.DisplayName -eq $AppName) {
            $guid = $_.PSChildName
            if ($guid -match '^\{[0-9A-Fa-f-]+\}$') {
                Start-Process msiexec.exe -ArgumentList "/x $guid /qn /norestart" -Wait -PassThru | Out-Null
            }
            Remove-Item -Path $_.PSPath -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    # 3) Limpiar referencias huerfanas en UserData y UpgradeCodes para esos CompressedGuids
    foreach ($cg in $compressedGuids) {
        $userDataPath = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UserData\S-1-5-18\Products\$cg"
        Remove-Item -Path $userDataPath -Recurse -Force -ErrorAction SilentlyContinue

        foreach ($upgRoot in @(
            'HKLM:\SOFTWARE\Classes\Installer\UpgradeCodes',
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UpgradeCodes'
        )) {
            Get-ChildItem $upgRoot -ErrorAction SilentlyContinue | ForEach-Object {
                $vals = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
                if ($vals.PSObject.Properties.Name -contains $cg) {
                    Remove-ItemProperty -Path $_.PSPath -Name $cg -ErrorAction SilentlyContinue
                }
            }
        }
    }
}

function Install-HorizonMsi([string]$AppName, [System.IO.FileInfo]$MsiFile) {
    Write-Step "Instalando $($MsiFile.Name)..."
    $p = Start-Process msiexec.exe -ArgumentList "/i `"$($MsiFile.FullName)`" /qn /norestart" -Wait -PassThru
    if ($p.ExitCode -eq 0 -or $p.ExitCode -eq 3010) {
        return
    }

    if ($p.ExitCode -eq 1603) {
        Write-Host "  [AVISO] Windows Installer devolvio 1603 (posible instalacion previa huerfana 1714/1612). Limpiando y reintentando..." -ForegroundColor Yellow
        Clear-OrphanedMsiProduct -AppName $AppName
        Start-Sleep -Milliseconds 400
        $p2 = Start-Process msiexec.exe -ArgumentList "/i `"$($MsiFile.FullName)`" /qn /norestart" -Wait -PassThru
        if ($p2.ExitCode -eq 0 -or $p2.ExitCode -eq 3010) {
            Write-Host "  [OK] $AppName instalado correctamente tras limpiar la entrada previa." -ForegroundColor Green
            return
        }
        throw "Error instalando $AppName MSI tras reintento (codigo $($p2.ExitCode))"
    }

    throw "Error instalando $AppName MSI (codigo $($p.ExitCode))"
}

# ==============================================================================
# FASE 2 (Elevada): Cerrar procesos, instalar .msi y registrar arranque rapido
# ==============================================================================
if ($InstallOnly) {
    try {
        $zenithMsi = Get-Item $ZenithMsiGlob -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        $harborMsi = Get-Item $HarborMsiGlob -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1

        if (-not $zenithMsi) { throw "No se encontro el instalador MSI de Zenith en $ZenithMsiGlob" }
        if (-not $harborMsi) { throw "No se encontro el instalador MSI de Harbor en $HarborMsiGlob" }

        Write-Step "Cerrando watchdog e instancias en ejecucion de Zenith y Harbor..."
        Get-CimInstance Win32_Process -Filter "Name='harbor.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.CommandLine -like '*--watchdog*' } |
            ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 150
        # Cierre ordenado primero para que WebView2 guarde su estado antes de forzar el cierre
        Get-Process -Name zenith, harbor, freeNusa, freeDock -ErrorAction SilentlyContinue | ForEach-Object {
            if ($_.MainWindowHandle -ne 0) {
                $null = $_.CloseMainWindow()
            }
        }
        Start-Sleep -Milliseconds 650
        Get-Process -Name zenith, harbor, freeNusa, freeDock -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 400

        Install-HorizonMsi -AppName 'Zenith' -MsiFile $zenithMsi
        Install-HorizonMsi -AppName 'Harbor' -MsiFile $harborMsi

        Write-Step "Configurando arranque inmediato de alta prioridad (Task Scheduler)..."
        $zenithExe = Find-InstalledExe 'Zenith' 'zenith.exe'
        $harborExe = Find-InstalledExe 'Harbor' 'harbor.exe'

        if (-not $zenithExe) { throw "Zenith se instalo pero no se encontro zenith.exe" }
        if (-not $harborExe) { throw "Harbor se instalo pero no se encontro harbor.exe" }

        Register-FastLogonTask -TaskName 'Horizon - Zenith' -ExePath $zenithExe -UserId $TargetUser
        Register-FastLogonTask -TaskName 'Horizon - Harbor' -ExePath $harborExe -UserId $TargetUser

        # Restaurar tecla Win real si existia el Scancode Map anterior (salvo -KeepScancodeMap)
        $kbLayoutKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Keyboard Layout'
        $existingMap = Get-ItemProperty -Path $kbLayoutKey -Name 'Scancode Map' -ErrorAction SilentlyContinue
        if ($existingMap) {
            if ($KeepScancodeMap) {
                Write-Step "Conservando Scancode Map existente (-KeepScancodeMap)."
                Write-Host "  [INFO] No se elimino Scancode Map del registro." -ForegroundColor Cyan
            } else {
                Write-Step "Eliminando Scancode Map antiguo para restaurar todos los atajos Win + tecla..."
                Remove-ItemProperty -Path $kbLayoutKey -Name 'Scancode Map' -ErrorAction SilentlyContinue
                Write-Host "  [OK] Scancode Map eliminado. Reinicia el PC una vez para recuperar Win + Shift + S / Win + D / etc." -ForegroundColor Yellow
            }
        }

        exit 0
    } catch {
        Write-Host "`n[ERROR] $($_.Exception.Message)" -ForegroundColor Red
        Read-Host "Pulsa Enter para cerrar"
        exit 1
    }
}

# ==============================================================================
# FASE 1 (Usuario normal): Compilar Zenith y Harbor
# ==============================================================================
if (-not $SkipBuild) {
    if (-not $OnlyHarbor) {
        Write-Step "Compilando Zenith (.msi)..."
        Push-Location $ZenithDir
        try {
            npx tauri build --bundles msi
            if ($LASTEXITCODE -ne 0) { throw "Fallo la compilacion de Zenith" }
        } finally {
            Pop-Location
        }
    }

    if (-not $OnlyZenith) {
        Write-Step "Compilando Harbor (.msi)..."
        Push-Location $HarborDir
        try {
            npx tauri build --bundles msi
            if ($LASTEXITCODE -ne 0) { throw "Fallo la compilacion de Harbor" }
        } finally {
            Pop-Location
        }
    }
} else {
    Write-Step "Omitiendo compilacion (-SkipBuild): usando los .msi existentes..."
}

# Limpiar entradas lentas de HKCU\...\Run (tienen ~10s de Startup Delay en Windows 11)
Write-Step "Limpiando entradas antiguas de HKCU\...\Run para evitar duplicados y retrasos..."
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
foreach ($oldName in @('Zenith', 'Harbor', 'freeNusa', 'freeDock')) {
    Remove-ItemProperty -Path $runKey -Name $oldName -ErrorAction SilentlyContinue
}

# Lanzar FASE 2 con un unico prompt UAC (solo instalacion + tareas de alta prioridad)
Write-Step "Solicitando permisos de administrador para instalar los .msi y registrar el arranque prioritario..."
$scriptPath = $MyInvocation.MyCommand.Path
$elevArgs = @(
    '-NoProfile',
    '-ExecutionPolicy', 'Bypass',
    '-File', "`"$scriptPath`"",
    '-InstallOnly',
    '-TargetUser', "`"$TargetUser`""
)
if ($KeepScancodeMap) {
    $elevArgs += '-KeepScancodeMap'
}
$elevProc = Start-Process powershell.exe -Verb RunAs -ArgumentList $elevArgs -Wait -PassThru
if ($elevProc.ExitCode -ne 0) {
    throw "La fase de instalacion fallo o fue cancelada (codigo $($elevProc.ExitCode))."
}

# ==============================================================================
# FASE 3 (Usuario normal): Arrancar Zenith y Harbor ya instalados
# ==============================================================================
Write-Step "Iniciando Zenith y Harbor instalados..."
$zenithExe = Find-InstalledExe 'Zenith' 'zenith.exe'
$harborExe = Find-InstalledExe 'Harbor' 'harbor.exe'

if ($zenithExe) { Start-Process $zenithExe }
if ($harborExe) { Start-Process $harborExe }

Start-Sleep -Seconds 2
Write-Host "`nListo! Horizon instalado y configurado con arranque inmediato de alta prioridad." -ForegroundColor Green
Write-Host "Configuraciones guardadas en: $(Join-Path $env:APPDATA 'Horizon')" -ForegroundColor DarkGray
Get-Process -Name zenith, harbor -ErrorAction SilentlyContinue |
    Select-Object Name, Id, @{N='RAM_MB';E={[math]::Round($_.WorkingSet64/1MB,1)}}, Path |
    Format-Table -AutoSize
