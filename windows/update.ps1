# Installs a release package that the settings window has downloaded and checked.
# Runs with administrator rights from the program folder; the window has closed itself before.
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$Sha256,
    # Open the settings window again afterwards
    [switch]$Reopen
)
$ErrorActionPreference = "Stop"

$german = (Get-UICulture).TwoLetterISOLanguageName -eq "de"
function Say($english, $deutsch) { if ($german) { $deutsch } else { $english } }

$Host.UI.RawUI.WindowTitle = "RightSaidDisplay Update"
$work = Join-Path $env:SystemRoot "Temp\RightSaidDisplay-update"
$exe = Join-Path $PSScriptRoot "rightsaiddisplay.exe"
$ok = $false
try {
    Write-Host (Say "Updating RightSaidDisplay ..." "RightSaidDisplay wird aktualisiert ...")
    Write-Host ""
    # Check once more: the package lay in a folder that every program of the user can write to
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $Package).Hash -ne $Sha256.ToUpperInvariant()) {
        throw (Say "The package does not match its checksum." "Das Paket passt nicht zu seiner Prüfsumme.")
    }
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    $ProgressPreference = "SilentlyContinue"
    Expand-Archive -LiteralPath $Package -DestinationPath $work
    $ProgressPreference = "Continue"
    $installer = Join-Path $work "RightSaidDisplay\install.ps1"
    if (-not (Test-Path -LiteralPath $installer)) {
        throw (Say "The package contains no installer." "Das Paket enthält keinen Installer.")
    }
    # The installer of the new version does the work, as if started by hand
    & $installer -PawnIO no
    $ok = $true
} catch {
    Write-Host ""
    Write-Host ((Say "The update failed: " "Das Update ist fehlgeschlagen: ") + $_) -ForegroundColor Red
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Package -Force -ErrorAction SilentlyContinue
    $folder = Split-Path -Parent $Package
    if ((Split-Path -Leaf $folder) -eq "RightSaidDisplay-update") {
        Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($Reopen -and (Test-Path -LiteralPath $exe)) {
    # Through Explorer the window runs as the signed-in user, without administrator rights
    Start-Process explorer.exe -ArgumentList "`"$exe`""
}
if ($ok) {
    Start-Sleep -Seconds 4
} else {
    Write-Host ""
    Read-Host (Say "Press Enter to close" "Zum Schließen Enter drücken") | Out-Null
}
