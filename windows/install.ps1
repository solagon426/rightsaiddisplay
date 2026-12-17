# Installs, updates or removes RightSaidDisplay on Windows.
# The settings window updates through update.ps1, which runs this script of the new version.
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

if ($Action -eq "uninstall") {
    & (Join-Path $PSScriptRoot "uninstall.ps1")
    exit $LASTEXITCODE
}

$version = "dev" # package.sh writes the version in here
$programDir = Join-Path $env:ProgramFiles "RightSaidDisplay"
$dataDir = Join-Path $env:ProgramData "RightSaidDisplay"
$link = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\RightSaidDisplay.lnk"
$task = "RightSaidDisplay"
$exe = Join-Path $programDir "rightsaiddisplay.exe"

# Stop the running service and an open window, otherwise the file is locked
Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
Get-Process rightsaiddisplay -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
Start-Sleep -Milliseconds 500

# Earlier versions ran under other names and would fight over the display
$earlier = @(
    @{ Name = "RightDisplay"; Process = "rightdisplay"; Link = "RightDisplay.lnk"; KeepSettings = $true },
    @{ Name = "Kuehlerdisplay"; Process = "kuehlerdisplay"; Link = "Kühlerdisplay.lnk"; KeepSettings = $false }
)
foreach ($o in $earlier) {
    $oldProgram = Join-Path $env:ProgramFiles $o.Name
    $oldData = Join-Path $env:ProgramData $o.Name
    $oldLink = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\$($o.Link)"
    $oldTask = Get-ScheduledTask -TaskName $o.Name -ErrorAction SilentlyContinue
    if (-not $oldTask -and -not (Test-Path -LiteralPath $oldProgram)) { continue }
    if ($oldTask) {
        Stop-ScheduledTask -TaskName $o.Name -ErrorAction SilentlyContinue
        Unregister-ScheduledTask -TaskName $o.Name -Confirm:$false
    }
    Get-Process $o.Process -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    # RightDisplay used the same settings format, so keep them
    if ($o.KeepSettings) {
        New-Item -ItemType Directory -Force $dataDir | Out-Null
        foreach ($f in "settings.json", "profiles.json") {
            $from = Join-Path $oldData $f
            $to = Join-Path $dataDir $f
            if ((Test-Path -LiteralPath $from) -and -not (Test-Path -LiteralPath $to)) { Copy-Item -LiteralPath $from $to }
        }
    }
    foreach ($target in $oldLink, $oldProgram, $oldData) {
        if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    }
    Write-Host "Removed the earlier version $($o.Name)."
}

New-Item -ItemType Directory -Force $programDir, $dataDir | Out-Null
Copy-Item (Join-Path $PSScriptRoot "rightsaiddisplay.exe") $exe -Force
# The settings window starts these two for updating and uninstalling
foreach ($f in "update.ps1", "uninstall.ps1") {
    Copy-Item (Join-Path $PSScriptRoot $f) (Join-Path $programDir $f) -Force
}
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

# Entry under "Installed apps", with the uninstaller
$entry = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\RightSaidDisplay"
$uninstall = "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$(Join-Path $programDir 'uninstall.ps1')`""
$size = (Get-ChildItem -LiteralPath $programDir -Recurse -File | Measure-Object -Property Length -Sum).Sum
New-Item -Path $entry -Force | Out-Null
$texts = @{
    DisplayName = "RightSaidDisplay"
    DisplayVersion = $version
    Publisher = "solagon426"
    DisplayIcon = $exe
    InstallLocation = $programDir
    URLInfoAbout = "https://github.com/solagon426/rightsaiddisplay"
    HelpLink = "https://github.com/solagon426/rightsaiddisplay/issues"
    UninstallString = $uninstall
    QuietUninstallString = "$uninstall -Quiet"
}
foreach ($t in $texts.GetEnumerator()) {
    New-ItemProperty -Path $entry -Name $t.Key -Value $t.Value -PropertyType String -Force | Out-Null
}
$numbers = @{ NoModify = 1; NoRepair = 1; EstimatedSize = [int]($size / 1KB) }
foreach ($n in $numbers.GetEnumerator()) {
    New-ItemProperty -Path $entry -Name $n.Key -Value $n.Value -PropertyType DWord -Force | Out-Null
}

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
Write-Host "Done. You find the settings in the start menu: RightSaidDisplay."
Write-Host "Updates: settings window, Extras, Program. Uninstall: Settings, Apps, Installed apps."
Write-Host "Log of the service: $(Join-Path $dataDir 'service.log')"
Write-Host "Please quit the Thermalright software (TRCC), otherwise both will fight over the display."
