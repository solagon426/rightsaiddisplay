# Removes RightSaidDisplay. Started from "Installed apps", from the settings window or with
# "install.cmd uninstall". Asks first and offers to keep the settings, unless -Quiet is given.
param(
    # No questions and no messages, for scripts
    [switch]$Quiet,
    # Delete settings and profiles as well (the dialog asks for this without -Quiet)
    [switch]$RemoveSettings
)
$ErrorActionPreference = "Stop"

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSCommandPath`""
    if ($Quiet) { $arguments += " -Quiet" }
    if ($RemoveSettings) { $arguments += " -RemoveSettings" }
    try {
        # Not "-WindowStyle Hidden" here: Windows would hide the question below as well
        $p = Start-Process powershell -Verb RunAs -ArgumentList $arguments -Wait -PassThru
        exit $p.ExitCode
    } catch {
        exit 1 # "No" at the Windows prompt
    }
}

$german = (Get-UICulture).TwoLetterISOLanguageName -eq "de"
function Say($english, $deutsch) { if ($german) { $deutsch } else { $english } }

$programDir = Join-Path $env:ProgramFiles "RightSaidDisplay"
$dataDir = Join-Path $env:ProgramData "RightSaidDisplay"
$link = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\RightSaidDisplay.lnk"
$task = "RightSaidDisplay"
$exe = Join-Path $programDir "rightsaiddisplay.exe"
$entry = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\RightSaidDisplay"
$title = Say "Uninstall RightSaidDisplay" "RightSaidDisplay deinstallieren"

if (-not $Quiet) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    [Windows.Forms.Application]::EnableVisualStyles()
    $form = New-Object Windows.Forms.Form -Property @{
        Text = $title
        FormBorderStyle = "FixedDialog"
        MaximizeBox = $false
        MinimizeBox = $false
        ShowIcon = $false
        StartPosition = "CenterScreen"
        TopMost = $true
        AutoSize = $true
        AutoSizeMode = "GrowAndShrink"
        # The panel sits at 16, 14; this is the space to the right and below it
        Padding = New-Object Windows.Forms.Padding(0, 0, 16, 14)
        Font = New-Object Drawing.Font("Segoe UI", 9)
    }
    $panel = New-Object Windows.Forms.FlowLayoutPanel -Property @{
        Location = New-Object Drawing.Point(16, 14)
        FlowDirection = "TopDown"
        WrapContents = $false
        AutoSize = $true
    }
    $text = New-Object Windows.Forms.Label -Property @{
        AutoSize = $true
        MaximumSize = New-Object Drawing.Size(420, 0)
        Margin = New-Object Windows.Forms.Padding(0, 0, 0, 12)
        Text = (Say "This removes the program, the service and the start menu entry. The display goes dark." `
                    "Entfernt werden Programm, Dienst und Startmenü-Eintrag. Das Display wird dunkel.")
    }
    $check = New-Object Windows.Forms.CheckBox -Property @{
        AutoSize = $true
        Margin = New-Object Windows.Forms.Padding(0, 0, 0, 16)
        Text = (Say "Also delete my settings and profiles" "Auch meine Einstellungen und Profile löschen")
    }
    $buttons = New-Object Windows.Forms.FlowLayoutPanel -Property @{
        FlowDirection = "RightToLeft"
        WrapContents = $false
        AutoSize = $true
        Anchor = "Right"
        Margin = New-Object Windows.Forms.Padding 0
    }
    $cancel = New-Object Windows.Forms.Button -Property @{
        Text = (Say "Cancel" "Abbrechen")
        DialogResult = "Cancel"
        AutoSize = $true
        MinimumSize = New-Object Drawing.Size(100, 30)
    }
    $go = New-Object Windows.Forms.Button -Property @{
        Text = (Say "Uninstall" "Deinstallieren")
        DialogResult = "OK"
        AutoSize = $true
        MinimumSize = New-Object Drawing.Size(100, 30)
    }
    $buttons.Controls.AddRange(@($cancel, $go))
    $panel.Controls.AddRange(@($text, $check, $buttons))
    $form.Controls.Add($panel)
    $form.AcceptButton = $go
    $form.CancelButton = $cancel
    $form.Add_Shown({ $form.Activate() })
    if ($form.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) { exit 1 }
    $RemoveSettings = $check.Checked
}

# Stop the service and open windows, otherwise the files are locked
Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
Get-Process rightsaiddisplay -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
Start-Sleep -Milliseconds 500

# Otherwise the display keeps showing the last picture
if (Test-Path -LiteralPath $exe) {
    try {
        $off = Start-Process -FilePath $exe -ArgumentList "off" -WindowStyle Hidden -PassThru
        if (-not $off.WaitForExit(5000)) { $off.Kill() }
        Start-Sleep -Milliseconds 300
    } catch { }
}

Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
Set-Location -LiteralPath $env:SystemRoot # do not hold the program folder open
$left = @()
foreach ($target in $link, $programDir, (Join-Path $env:SystemRoot "Temp\RightSaidDisplay-update")) {
    if (Test-Path -LiteralPath $target) {
        try { Remove-Item -LiteralPath $target -Recurse -Force } catch { $left += $target }
    }
}
if (Test-Path -LiteralPath $dataDir) {
    if ($RemoveSettings) {
        try { Remove-Item -LiteralPath $dataDir -Recurse -Force } catch { $left += $dataDir }
    } else {
        # Settings and profiles stay for a later installation; logs and status go
        Get-ChildItem -LiteralPath $dataDir -Force |
            Where-Object { $_.Name -notin "settings.json", "profiles.json" } |
            Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    }
}
Remove-Item -LiteralPath $entry -Recurse -Force -ErrorAction SilentlyContinue

if ($Quiet) {
    if ($left) { Write-Host "Could not be deleted: $($left -join ', ')"; exit 2 }
    exit 0
}
$message = Say "RightSaidDisplay has been removed." "RightSaidDisplay wurde entfernt."
if (-not $RemoveSettings -and (Test-Path -LiteralPath $dataDir)) {
    $message += "`n`n" + (Say "Your settings stay in $dataDir for a later installation." `
                              "Deine Einstellungen bleiben für eine spätere Installation in $dataDir.")
}
if (Test-Path "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO") {
    $message += "`n`n" + (Say "The PawnIO driver stays installed because other programs may use it. You can remove it under Installed apps." `
                              "Der Treiber PawnIO bleibt installiert, weil andere Programme ihn nutzen können. Du kannst ihn unter „Installierte Apps“ entfernen.")
}
if ($left) {
    $message += "`n`n" + (Say "Could not be deleted:" "Konnte nicht gelöscht werden:") + "`n" + ($left -join "`n")
}
$owner = New-Object Windows.Forms.Form -Property @{ TopMost = $true }
$icon = if ($left) { "Warning" } else { "Information" }
[Windows.Forms.MessageBox]::Show($owner, $message, $title, "OK", $icon) | Out-Null
if ($left) { exit 2 }
