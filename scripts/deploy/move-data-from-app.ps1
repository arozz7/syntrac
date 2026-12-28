# Run by the app's Settings page ("Data location"). Compatible with Windows PowerShell 5.1.
#
#   move-data-from-app.ps1 -NewDataDir D:\Syntrac -ResultFile <file> [-ProgressFile <file>] [-UseExisting] [-DryRun]
#
# Runs move-data.ps1 for the signed-in user and writes what happened to -ResultFile as JSON: {"state": "...", "lines": ["..."]}.
#   -DryRun   checks only (nothing changes, no administrator rights needed): state "checked"
#   otherwise the move itself, in a window that Windows asks the user to allow (the usual administrator prompt): state "moved",
#   "cancelled" when the prompt was declined, "failed" otherwise. move-data.ps1 puts everything back when a step fails.
# The folder is checked here again (the app already did): only a plain folder name on a drive letter gets any further.
param(
    [Parameter(Mandatory = $true)][string]$NewDataDir,
    [Parameter(Mandatory = $true)][string]$ResultFile,
    # Where the move says what step it is on and how far it has got; the page reads it while this runs.
    [string]$ProgressFile,
    [switch]$UseExisting,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$TailLines = 60

function Write-Result {
    param([string]$State, [string[]]$Lines)
    $kept = @($Lines | Where-Object { $_ -and $_.Trim() } | Select-Object -Last $TailLines)
    $json = ConvertTo-Json -Compress -InputObject ([ordered]@{ state = $State; lines = $kept })
    [IO.File]::WriteAllText($ResultFile, $json, (New-Object Text.UTF8Encoding $false))
}

function Test-PlainFolder {
    param([string]$Folder)
    return ($Folder -match '^[A-Za-z]:\\[A-Za-z0-9 ._()\\-]+$') -and ($Folder -notmatch '(^|\\)\.+(\\|$)')
}

function ConvertTo-SingleQuoted {
    param([string]$Text)
    return "'" + $Text.Replace("'", "''") + "'"
}

if (-not (Test-PlainFolder $NewDataDir)) {
    Write-Result 'failed' @("That is not a folder this can use: $NewDataDir")
    exit 1
}

$mover = Join-Path $PSScriptRoot 'move-data.ps1'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value

try {
    if ($DryRun) {
        $arguments = @{ UserSid = $sid; NewDataDir = $NewDataDir; DryRun = $true }
        if ($UseExisting) { $arguments.UseExisting = $true }
        if ($ProgressFile) { $arguments.ProgressFile = $ProgressFile }
        $global:LASTEXITCODE = 0
        $output = @(& $mover @arguments *>&1 | ForEach-Object { "$_" })
        if ($LASTEXITCODE -ne 0) { Write-Result 'failed' $output } else { Write-Result 'checked' $output }
        exit 0
    }

    # The real move: elevated, its output kept in a file that is read back afterwards.
    $log = Join-Path ([IO.Path]::GetTempPath()) ("syntrac-move-log-{0}.txt" -f [guid]::NewGuid().ToString('N'))
    $call = "& $(ConvertTo-SingleQuoted $mover) -UserSid $(ConvertTo-SingleQuoted $sid) -NewDataDir $(ConvertTo-SingleQuoted $NewDataDir)"
    if ($UseExisting) { $call += ' -UseExisting' }
    if ($ProgressFile) { $call += " -ProgressFile $(ConvertTo-SingleQuoted $ProgressFile)" }
    $inner = "try { $call *> $(ConvertTo-SingleQuoted $log) } catch { `$_ | Out-File -Append -FilePath $(ConvertTo-SingleQuoted $log) }; exit `$LASTEXITCODE"
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($inner))
    try {
        $process = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden `
            -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $encoded)
    } catch {
        Write-Result 'cancelled' @('The administrator prompt was not accepted, so nothing was changed.')
        exit 0
    }
    $lines = @()
    if (Test-Path -LiteralPath $log) { $lines = @(Get-Content -LiteralPath $log -ErrorAction SilentlyContinue | ForEach-Object { "$_" }) }
    Remove-Item -LiteralPath $log -Force -ErrorAction SilentlyContinue
    $moved = ($process.ExitCode -eq 0) -and ($lines -match '^(Moved\.|The service already uses)')
    if ($moved) { Write-Result 'moved' $lines } else { Write-Result 'failed' $lines }
} catch {
    Write-Result 'failed' @("$_")
}
exit 0
