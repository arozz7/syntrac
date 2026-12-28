# Rules and helpers for WHERE the collector keeps its data (the "data root", default C:\ProgramData\Syntrac).
# Shared by install-service.ps1 and move-data.ps1. Compatible with Windows PowerShell 5.1.
#
# The decision (Test-DataRootChoice) is pure: it is handed facts about the volume, so each case is tested without
# the hardware (see data-root.tests.ps1). Reading those facts (Get-VolumeFacts) and applying permissions
# (Set-DataRootAcls) touch the machine and are verified by the smoke test.

# A data drive needs room for the database plus its write-ahead log and some growth. This is a floor for refusing a
# clearly unsuitable drive, not a size forecast.
$script:DefaultMinFreeBytes = 20GB

# Buses that can disappear under a running service, or that are not a disk in this machine.
$script:RemovableBuses = @('USB', '1394', 'iSCSI')

function Test-DataRootChoice {
    param(
        [Parameter(Mandatory = $true)][string]$DataRoot,
        [Parameter(Mandatory = $true)]$Volume,
        [int64]$MinFreeBytes = $script:DefaultMinFreeBytes
    )
    $problems = New-Object System.Collections.ArrayList

    if ($DataRoot.StartsWith('\\')) {
        [void]$problems.Add("$DataRoot is a network share. The collector's data must be on a disk inside this machine.")
    } elseif ($DataRoot -notmatch '^[A-Za-z]:[\\/]') {
        [void]$problems.Add("$DataRoot is not an absolute path on a drive letter (the service starts in System32, so a relative path would land in the wrong place).")
    } else {
        $drive = $DataRoot.Substring(0, 2).ToUpper()
        if (-not $Volume.Exists) {
            [void]$problems.Add("Drive $drive is not available on this machine.")
        } else {
            if ($Volume.DriveType -ne 'Fixed') {
                [void]$problems.Add("Drive $drive is a $($Volume.DriveType) drive. The data must be on a fixed disk.")
            }
            if ($script:RemovableBuses -contains $Volume.BusType) {
                [void]$problems.Add("Drive $drive is on a $($Volume.BusType)-connected disk. It can be unplugged or powered off while the service runs, which would stop collection.")
            }
            if ($Volume.FreeBytes -lt $MinFreeBytes) {
                [void]$problems.Add(("Drive $drive has only {0:N1} GB free; at least {1:N1} GB is required." -f ($Volume.FreeBytes / 1GB), ($MinFreeBytes / 1GB)))
            }
        }
    }
    return [pscustomobject]@{ Ok = ($problems.Count -eq 0); Problems = [string[]]$problems.ToArray() }
}

# The facts of a drive from the plain .NET drive information (ready, type, free space). The disk bus is not known this way.
function ConvertTo-VolumeFactsFromDriveInfo {
    param([bool]$IsReady, [string]$DriveType, [int64]$FreeBytes)
    return [pscustomobject]@{ Exists = $IsReady; DriveType = $DriveType; BusType = 'Unknown'; FreeBytes = $FreeBytes }
}

# Facts about the volume a data root would live on. A UNC path or an unreadable volume yields "does not exist"
# facts; Test-DataRootChoice has already refused a UNC path for its own reason.
function Get-VolumeFacts {
    param([Parameter(Mandatory = $true)][string]$DataRoot)
    $facts = [pscustomobject]@{ Exists = $false; DriveType = 'Unknown'; BusType = 'Unknown'; FreeBytes = [int64]0 }
    if ($DataRoot -notmatch '^[A-Za-z]:') { return $facts }
    $letter = $DataRoot.Substring(0, 1)
    $volume = Get-Volume -DriveLetter $letter -ErrorAction SilentlyContinue
    if (-not $volume) {
        # The storage cmdlets can know nothing about a drive that is fine (Windows Sandbox, some virtual machines): ask .NET instead.
        $drive = New-Object IO.DriveInfo($letter)
        if ($drive.IsReady) { return ConvertTo-VolumeFactsFromDriveInfo -IsReady $true -DriveType $drive.DriveType.ToString() -FreeBytes $drive.AvailableFreeSpace }
        return $facts
    }
    $facts.Exists = $true
    $facts.DriveType = [string]$volume.DriveType
    $facts.FreeBytes = [int64]$volume.SizeRemaining
    try {
        $facts.BusType = [string](Get-Partition -DriveLetter $letter -ErrorAction Stop | Get-Disk -ErrorAction Stop).BusType
    } catch {
        $facts.BusType = 'Unknown'
    }
    return $facts
}

# Stops with a readable message listing every problem.
function Assert-DataRootAcceptable {
    param([Parameter(Mandatory = $true)][string]$DataRoot, [int64]$MinFreeBytes = $script:DefaultMinFreeBytes)
    $verdict = Test-DataRootChoice -DataRoot $DataRoot -Volume (Get-VolumeFacts -DataRoot $DataRoot) -MinFreeBytes $MinFreeBytes
    if (-not $verdict.Ok) {
        throw ("The data folder '$DataRoot' cannot be used:`n  - " + ($verdict.Problems -join "`n  - "))
    }
}

# --- proving that a copy of the database is a faithful copy. The reports are the lines printed by
#     `syntrac-service --check-db <file>`: the first line is the path, the rest are facts that must match exactly.
function Test-DatabaseReportHealthy {
    param([string[]]$Report)
    return (@($Report) -contains 'integrity: ok')
}

# A database copied by hand, looked at quickly: `syntrac-service --db-schema <file>` opens it and reads its schema number. That proves it is a database of
# this program (not a stray file, not from a newer version); it does not read every page the way --check-db does, which takes an hour on a large file
# on a spinning disk. -LatestSchema is the newest schema the program can open (the second line of `--version`).
function Test-DatabaseOpens {
    param([int]$ExitCode, [string[]]$SchemaLines, $LatestSchema)
    $found = $null
    foreach ($line in @($SchemaLines)) { if ($line -match '^\s*schema:\s+v(\d+)\s*$') { $found = [int]$Matches[1]; break } }
    if ($ExitCode -ne 0 -or $null -eq $found) {
        return [pscustomobject]@{ Ok = $false; Schema = $found; Message = ('The file could not be opened as a SYNTRAC database: ' + (@($SchemaLines) -join ' ')) }
    }
    if ($null -eq $LatestSchema) {
        return [pscustomobject]@{ Ok = $false; Schema = $found; Message = 'The installed program did not say which database schema it can open.' }
    }
    if ($found -gt [int]$LatestSchema) {
        return [pscustomobject]@{ Ok = $false; Schema = $found; Message = "The database uses schema v$found, which is newer than this program understands (v$LatestSchema)." }
    }
    return [pscustomobject]@{ Ok = $true; Schema = $found; Message = "schema v$found" }
}

# --- progress for the Settings page. The page runs this script and, while it works, reads a small JSON file:
#     {"label": "...", "done": bytes, "total": bytes, "estimate": true|false}. Written whole and moved into place, so the page never
#     reads half of it. It is a courtesy: a file that cannot be written is skipped, never a reason to stop a move.
function Write-MoveProgress {
    param([string]$File, [string]$Label, [int64]$Done = 0, [int64]$Total = 0, [bool]$Estimate = $false)
    if (-not $File) { return }
    try {
        $json = ConvertTo-Json -Compress -InputObject ([ordered]@{ label = $Label; done = $Done; total = $Total; estimate = $Estimate })
        $part = $File + '.tmp'
        [IO.File]::WriteAllText($part, $json, (New-Object Text.UTF8Encoding $false))
        Move-Item -LiteralPath $part -Destination $File -Force
    } catch { }
}

# Runs the collector like Invoke-Collector (same answer: ExitCode and Lines) but writes progress while it works. The integrity check says
# nothing until it ends, so the estimate is how many bytes the process has read so far against the size of the file it is reading: about
# once each page, so near the truth, though a spinning disk makes it jump. Never above 99% until the process is done.
function Invoke-CollectorWithProgress {
    param([string]$Executable, [string[]]$Arguments, [string]$ProgressFile, [string]$Label, [int64]$TotalBytes)
    $stamp = [guid]::NewGuid().ToString('N')
    $outFile = Join-Path ([IO.Path]::GetTempPath()) "syntrac-run-$stamp.out"
    $errFile = Join-Path ([IO.Path]::GetTempPath()) "syntrac-run-$stamp.err"
    # Each argument as one Windows command-line word: quotes inside it escaped, backslashes before a quote or the end doubled.
    $quoted = @($Arguments | ForEach-Object { '"' + (($_ -replace '(\\*)"', '$1$1\"') -replace '(\\+)$', '$1$1') + '"' })
    try {
        Write-MoveProgress -File $ProgressFile -Label $Label -Done 0 -Total $TotalBytes -Estimate $true
        $process = Start-Process -FilePath $Executable -ArgumentList $quoted -NoNewWindow -PassThru `
            -RedirectStandardOutput $outFile -RedirectStandardError $errFile
        $null = $process.Handle   # keeps the exit code readable after the process ends
        while (-not $process.WaitForExit(1000)) {
            $info = Get-CimInstance Win32_Process -Filter "ProcessId = $($process.Id)" -ErrorAction SilentlyContinue
            $done = if ($info) { [int64][math]::Min([double]$info.ReadTransferCount, [double]$TotalBytes * 0.99) } else { 0 }
            Write-MoveProgress -File $ProgressFile -Label $Label -Done $done -Total $TotalBytes -Estimate $true
        }
        $process.WaitForExit()
        $lines = @()
        foreach ($file in $outFile, $errFile) {
            if (Test-Path -LiteralPath $file) { $lines += @(Get-Content -LiteralPath $file | ForEach-Object { "$_" }) }
        }
        return [pscustomobject]@{ ExitCode = $process.ExitCode; Lines = [string[]]$lines }
    } finally {
        Remove-Item -LiteralPath $outFile, $errFile -Force -ErrorAction SilentlyContinue
    }
}

# Copies one file in blocks and reports the bytes copied so far (-DoneBefore: bytes of the files copied before this one, -TotalBytes: all of them).
# Returns the bytes this file came to. The original is only read.
function Copy-FileWithProgress {
    param([string]$From, [string]$To, [string]$ProgressFile, [string]$Label, [int64]$DoneBefore, [int64]$TotalBytes)
    $buffer = New-Object byte[] (4MB)
    $copied = [int64]0
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $in = [IO.File]::Open($From, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try {
        $out = [IO.File]::Open($To, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            while (($count = $in.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $out.Write($buffer, 0, $count)
                $copied += $count
                if ($clock.ElapsedMilliseconds -ge 1000) {
                    Write-MoveProgress -File $ProgressFile -Label $Label -Done ($DoneBefore + $copied) -Total $TotalBytes
                    $clock.Restart()
                }
            }
            $out.Flush()
        } finally { $out.Dispose() }
    } finally { $in.Dispose() }
    return $copied
}

function Compare-DatabaseReports {
    param([string[]]$Source, [string[]]$Copy)
    $sourceFacts = @($Source | Select-Object -Skip 1)
    $copyFacts = @($Copy | Select-Object -Skip 1)
    $differences = New-Object System.Collections.ArrayList
    foreach ($line in $sourceFacts) { if ($copyFacts -notcontains $line) { [void]$differences.Add("source has '$line', the copy does not") } }
    foreach ($line in $copyFacts) { if ($sourceFacts -notcontains $line) { [void]$differences.Add("the copy has '$line', the source does not") } }
    return [pscustomobject]@{ Identical = ($differences.Count -eq 0); Differences = [string[]]$differences.ToArray() }
}

function Invoke-Icacls {
    param([string[]]$Arguments)
    & icacls.exe @Arguments | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "icacls failed ($LASTEXITCODE): $($Arguments -join ' ')" }
}

# Creates the data root with its two sub-folders and sets who may do what:
#   the root          SYSTEM and Administrators full control; the reading user may only traverse it
#   data\             the reading user may MODIFY (SQLite must create the WAL "-shm" file so an unelevated reader works)
#   logs\             a SIBLING of data\; the reading user may only READ it
# Nobody else gets in. Safe to run again on an existing root.
function Set-DataRootAcls {
    param([Parameter(Mandatory = $true)][string]$DataRoot, [Parameter(Mandatory = $true)][string]$UserSid)
    $databaseFolder = Join-Path $DataRoot 'data'
    $logFolder = Join-Path $DataRoot 'logs'
    New-Item -ItemType Directory -Force -Path $DataRoot | Out-Null
    Invoke-Icacls @($DataRoot, '/inheritance:r', '/grant:r', '*S-1-5-18:(OI)(CI)F', '*S-1-5-32-544:(OI)(CI)F', "*${UserSid}:(RX)")
    New-Item -ItemType Directory -Force -Path $databaseFolder, $logFolder | Out-Null
    Invoke-Icacls @($databaseFolder, '/grant:r', "*${UserSid}:(OI)(CI)M")
    Invoke-Icacls @($logFolder, '/grant:r', "*${UserSid}:(OI)(CI)RX")
}
