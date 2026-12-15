# Installs, updates or removes RightDisplay on Windows.
param(
    [ValidateSet("install", "uninstall")][string]$Action = "install",
    # Without asking: "yes" installs the PawnIO driver if it is missing, "no" leaves it out
    [ValidateSet("ask", "yes", "no")][string]$PawnIO = "ask"
)
$ErrorActionPreference = "Stop"

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Start-Process powershell -Verb RunAs -Wait -ArgumentList "-NoProfile -ExecutionPolicy Bypass -NoExit -File `"$PSCommandPath`" -Action $Action -PawnIO $PawnIO"
    exit
}

$programDir = Join-Path $env:ProgramFiles "RightDisplay"
$dataDir = Join-Path $env:ProgramData "RightDisplay"
$link = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\RightDisplay.lnk"
$task = "RightDisplay"
$exe = Join-Path $programDir "rightdisplay.exe"

# Stop the running service and an open window, otherwise the file is locked
Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
Get-Process rightdisplay -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
Start-Sleep -Milliseconds 500

if ($Action -eq "uninstall") {
    Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
    foreach ($target in $link, $programDir, $dataDir) {
        if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    }
    Write-Host "RightDisplay has been removed. PawnIO stays because other programs may use it."
    exit
}

New-Item -ItemType Directory -Force $programDir, $dataDir | Out-Null
Copy-Item (Join-Path $PSScriptRoot "rightdisplay.exe") $exe -Force
# The window runs without admin rights and must be able to save here (S-1-5-32-545 = Users)
icacls $dataDir /grant "*S-1-5-32-545:(OI)(CI)M" | Out-Null

# Starts with Windows, even before logon
$a = New-ScheduledTaskAction -Execute $exe -Argument "service"
$t = New-ScheduledTaskTrigger -AtStartup
$p = New-ScheduledTaskPrincipal -UserId "S-1-5-18" -RunLevel Highest
$s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries `
    -DontStopIfGoingOnBatteries -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName $task -Action $a -Trigger $t -Principal $p -Settings $s -Force | Out-Null

$w = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$w.TargetPath = $exe
$w.Save()

function Install-PawnIO {
    # A fixed release, checked against the hash from its winget manifest
    $url = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe"
    $hash = "1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032"
    $setup = Join-Path $env:TEMP "PawnIO_setup_2.2.0.exe"
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $setup
    } catch {
        Write-Host "Download failed: $_"
        return $false
    }
    if ((Get-FileHash -Algorithm SHA256 $setup).Hash -ne $hash) {
        Remove-Item $setup -ErrorAction SilentlyContinue
        Write-Host "The download does not match the expected checksum and was deleted."
        return $false
    }
    $p = Start-Process -FilePath $setup -ArgumentList "-install", "-silent" -Wait -PassThru
    Remove-Item $setup -ErrorAction SilentlyContinue
    return ($p.ExitCode -eq 0 -or $p.ExitCode -eq 3010)
}

if (-not (Test-Path "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO")) {
    Write-Host ""
    Write-Host "CPU temperature and power need the signed driver PawnIO (pawnio.eu), which is missing."
    if ($PawnIO -eq "ask") {
        $PawnIO = if ((Read-Host "Install it now? (y/n)") -eq "y") { "yes" } else { "no" }
    }
    if ($PawnIO -eq "yes") {
        if (Install-PawnIO) {
            Write-Host "PawnIO is installed."
        } else {
            Write-Host "That did not work. Please install PawnIO from https://pawnio.eu yourself."
        }
    }
}

Start-ScheduledTask -TaskName $task
Write-Host ""
Write-Host "Done. You find the settings in the start menu: RightDisplay."
Write-Host "Log of the service: $(Join-Path $dataDir 'service.log')"
Write-Host "Please quit the Thermalright software (TRCC), otherwise both will fight over the display."
