# Self-test for data-root.ps1 (run by verify.ps1). Exit code 0 = all passed.
# The decision about whether a folder is a safe place for the collector's data is pure: it is given facts about the
# volume, so every case (USB disk, network share, nearly full drive, ...) is tested without such hardware.
. (Join-Path $PSScriptRoot 'data-root.ps1')

$script:failures = 0
function Assert-That {
    param([string]$Name, [bool]$Condition)
    if ($Condition) { Write-Host "  ok   $Name" } else { Write-Host "  FAIL $Name" -ForegroundColor Red; $script:failures++ }
}

function New-Facts {
    param([bool]$Exists = $true, [string]$DriveType = 'Fixed', [string]$BusType = 'SATA', [int64]$FreeBytes = 263GB)
    return [pscustomobject]@{ Exists = $Exists; DriveType = $DriveType; BusType = $BusType; FreeBytes = $FreeBytes }
}

$min = 20GB
$good = Test-DataRootChoice -DataRoot 'D:\Syntrac' -Volume (New-Facts) -MinFreeBytes $min
Assert-That 'a fixed internal SSD with plenty of room is accepted' ($good.Ok -and $good.Problems.Count -eq 0)

Assert-That 'the drive root itself is accepted' ((Test-DataRootChoice -DataRoot 'O:\' -Volume (New-Facts) -MinFreeBytes $min).Ok)
Assert-That 'NVMe is accepted' ((Test-DataRootChoice -DataRoot 'D:\Syntrac' -Volume (New-Facts -BusType 'NVMe') -MinFreeBytes $min).Ok)
Assert-That 'a disk whose bus cannot be determined is not refused for that reason' ((Test-DataRootChoice -DataRoot 'D:\Syntrac' -Volume (New-Facts -BusType 'Unknown') -MinFreeBytes $min).Ok)

$usb = Test-DataRootChoice -DataRoot 'M:\Syntrac' -Volume (New-Facts -BusType 'USB') -MinFreeBytes $min
Assert-That 'a USB-connected disk is refused (it can be unplugged under a running service)' (-not $usb.Ok)
Assert-That 'the reason names USB' (($usb.Problems -join ' ') -match 'USB')
Assert-That 'a FireWire disk is refused too' (-not (Test-DataRootChoice -DataRoot 'M:\Syntrac' -Volume (New-Facts -BusType '1394') -MinFreeBytes $min).Ok)
Assert-That 'an iSCSI disk is refused too' (-not (Test-DataRootChoice -DataRoot 'M:\Syntrac' -Volume (New-Facts -BusType 'iSCSI') -MinFreeBytes $min).Ok)

Assert-That 'a removable drive is refused' (-not (Test-DataRootChoice -DataRoot 'E:\Syntrac' -Volume (New-Facts -DriveType 'Removable') -MinFreeBytes $min).Ok)
Assert-That 'a mapped network drive is refused' (-not (Test-DataRootChoice -DataRoot 'Z:\Syntrac' -Volume (New-Facts -DriveType 'Network') -MinFreeBytes $min).Ok)
Assert-That 'an optical drive is refused' (-not (Test-DataRootChoice -DataRoot 'K:\Syntrac' -Volume (New-Facts -DriveType 'CD-ROM') -MinFreeBytes $min).Ok)

$unc = Test-DataRootChoice -DataRoot '\\server\share\Syntrac' -Volume (New-Facts) -MinFreeBytes $min
Assert-That 'a network share (UNC path) is refused' (-not $unc.Ok)
Assert-That 'the UNC reason names the network' (($unc.Problems -join ' ') -match 'network')

$relative = Test-DataRootChoice -DataRoot 'Syntrac\data' -Volume (New-Facts) -MinFreeBytes $min
Assert-That 'a relative path is refused (the service starts in System32)' (-not $relative.Ok)
Assert-That 'the relative-path reason says absolute' (($relative.Problems -join ' ') -match 'absolute')

$missing = Test-DataRootChoice -DataRoot 'Q:\Syntrac' -Volume (New-Facts -Exists $false) -MinFreeBytes $min
Assert-That 'a drive that is not there is refused' (-not $missing.Ok)
Assert-That 'the missing-drive reason names the drive' (($missing.Problems -join ' ') -match 'Q:')

$low = Test-DataRootChoice -DataRoot 'D:\Syntrac' -Volume (New-Facts -FreeBytes 5GB) -MinFreeBytes $min
Assert-That 'a drive without enough free space is refused' (-not $low.Ok)
Assert-That 'the space reason gives the numbers' (($low.Problems -join ' ') -match '5(\.0)? GB' -and ($low.Problems -join ' ') -match '20(\.0)? GB')
Assert-That 'exactly the minimum free space is enough' ((Test-DataRootChoice -DataRoot 'D:\Syntrac' -Volume (New-Facts -FreeBytes $min) -MinFreeBytes $min).Ok)

$both = Test-DataRootChoice -DataRoot 'M:\Syntrac' -Volume (New-Facts -BusType 'USB' -FreeBytes 1GB) -MinFreeBytes $min
Assert-That 'every problem is reported together, not just the first' ($both.Problems.Count -eq 2)

Assert-That 'the default minimum free space is a sensible amount' ($script:DefaultMinFreeBytes -ge 10GB)

# --- proving a copy of the database is faithful (reports come from `syntrac-service --check-db`)
$original = @('database:  C:/ProgramData/Syntrac/data/syntrac.db', 'schema:    v3', 'integrity: ok', 'table events 83259', 'table flows 29629')
$copy = @('database:  D:/Syntrac/data/syntrac.db', 'schema:    v3', 'integrity: ok', 'table events 83259', 'table flows 29629')
$same = Compare-DatabaseReports -Source $original -Copy $copy
Assert-That 'a faithful copy is identical apart from its path' ($same.Identical -and $same.Differences.Count -eq 0)

$short = @('database:  O:/x.db', 'schema:    v3', 'integrity: ok', 'table events 83000', 'table flows 29629')
$lost = Compare-DatabaseReports -Source $original -Copy $short
Assert-That 'a copy with fewer rows is not identical' (-not $lost.Identical)
Assert-That 'the difference names the table' (($lost.Differences -join ' ') -match 'events')

$missingTable = @('database:  O:/x.db', 'schema:    v3', 'integrity: ok', 'table events 83259')
Assert-That 'a copy missing a table is not identical' (-not (Compare-DatabaseReports -Source $original -Copy $missingTable).Identical)

$otherVersion = @('database:  O:/x.db', 'schema:    v2', 'integrity: ok', 'table events 83259', 'table flows 29629')
Assert-That 'a copy at a different schema version is not identical' (-not (Compare-DatabaseReports -Source $original -Copy $otherVersion).Identical)

Assert-That 'a report whose integrity check passed is healthy' (Test-DatabaseReportHealthy $original)
Assert-That 'a report with a failed integrity check is not healthy' (-not (Test-DatabaseReportHealthy @('database:  x', 'schema:    v3', 'integrity: FAILED (Page 7 damaged)', 'table events 1')))
Assert-That 'an empty report is not healthy' (-not (Test-DatabaseReportHealthy @()))

# --- when the storage cmdlets know nothing about a drive (some virtual machines), the plain drive information is used
$fallback = ConvertTo-VolumeFactsFromDriveInfo -IsReady $true -DriveType 'Fixed' -FreeBytes 50GB
Assert-That 'a ready fixed drive from the plain drive information exists' ($fallback.Exists -and $fallback.DriveType -eq 'Fixed' -and $fallback.FreeBytes -eq 50GB)
Assert-That 'its disk bus is unknown, which is not a reason to refuse it' ($fallback.BusType -eq 'Unknown' -and (Test-DataRootChoice -DataRoot 'C:\ProgramData\Syntrac' -Volume $fallback -MinFreeBytes 20GB).Ok)
Assert-That 'a drive that is not ready does not exist' (-not (ConvertTo-VolumeFactsFromDriveInfo -IsReady $false -DriveType 'Fixed' -FreeBytes 0).Exists)
Assert-That 'a removable drive from the plain information is still refused' (-not (Test-DataRootChoice -DataRoot 'E:\Syntrac' -Volume (ConvertTo-VolumeFactsFromDriveInfo -IsReady $true -DriveType 'Removable' -FreeBytes 50GB) -MinFreeBytes 20GB).Ok)

# --- the quick look at a database that was copied by hand (`syntrac-service --db-schema <file>`; the full check reads every page)
Assert-That 'a readable schema no newer than the program is accepted' ((Test-DatabaseOpens -ExitCode 0 -SchemaLines @('schema:    v17') -LatestSchema 17).Ok)
Assert-That 'an older schema is accepted (the service upgrades it when it starts)' ((Test-DatabaseOpens -ExitCode 0 -SchemaLines @('schema:    v9') -LatestSchema 17).Ok)
$newer = Test-DatabaseOpens -ExitCode 0 -SchemaLines @('schema:    v18') -LatestSchema 17
Assert-That 'a schema newer than the program is refused, saying so' (-not $newer.Ok -and $newer.Message -match 'newer')
Assert-That 'a failed read is refused' (-not (Test-DatabaseOpens -ExitCode 1 -SchemaLines @('error: could not read the schema version of J:\x.db: file is not a database') -LatestSchema 17).Ok)
Assert-That 'output with no schema line is refused even when the exit code is 0' (-not (Test-DatabaseOpens -ExitCode 0 -SchemaLines @('hello') -LatestSchema 17).Ok)
Assert-That 'a program that did not report its own schema cannot vouch for the file' (-not (Test-DatabaseOpens -ExitCode 0 -SchemaLines @('schema:    v17') -LatestSchema $null).Ok)

# --- progress the page shows (a small JSON file the script rewrites; the app only reads it)
$progressFile = Join-Path ([IO.Path]::GetTempPath()) ("syntrac-progress-test-{0}.json" -f [guid]::NewGuid().ToString('N'))
Write-MoveProgress -File $progressFile -Label 'Copying the database' -Done 512 -Total 2048
$written = Get-Content -LiteralPath $progressFile -Raw | ConvertFrom-Json
Assert-That 'progress is written as label, bytes done, bytes total' ($written.label -eq 'Copying the database' -and $written.done -eq 512 -and $written.total -eq 2048)
Assert-That 'progress says whether the number is only an estimate' ($written.estimate -eq $false)
Write-MoveProgress -File $progressFile -Label 'Checking' -Done 1 -Total 2 -Estimate $true
Assert-That 'a later write replaces the earlier one' ((Get-Content -LiteralPath $progressFile -Raw | ConvertFrom-Json).estimate -eq $true)
Assert-That 'no half-written temporary file is left behind' (-not (Test-Path -LiteralPath ($progressFile + '.tmp')))
Remove-Item -LiteralPath $progressFile -Force
Write-MoveProgress -File '' -Label 'Nothing to write to'
Write-MoveProgress -File 'Z:\no\such\folder\progress.json' -Label 'An unwritable place'
Assert-That 'with no file, or one that cannot be written, progress is skipped without an error' $true

# --- a collector run whose own progress is read from outside (the integrity check prints nothing until it ends)
$shell = (Get-Command powershell.exe).Source
$runFile = Join-Path ([IO.Path]::GetTempPath()) ("syntrac-run-test-{0}.json" -f [guid]::NewGuid().ToString('N'))
$run = Invoke-CollectorWithProgress -Executable $shell -Arguments @('-NoProfile', '-Command', 'Write-Output "line one"; [Console]::Error.WriteLine("line two"); Start-Sleep -Milliseconds 1500; exit 3') `
    -ProgressFile $runFile -Label 'Checking the database' -TotalBytes 1000
Assert-That 'the exit code comes back as it does from a plain run' ($run.ExitCode -eq 3)
Assert-That 'both output streams come back as lines' ((@($run.Lines) -contains 'line one') -and (@($run.Lines) -contains 'line two'))
Assert-That 'while it ran, progress was written as an estimate against the size given' ((Test-Path -LiteralPath $runFile) -and ((Get-Content -LiteralPath $runFile -Raw | ConvertFrom-Json).total -eq 1000) -and ((Get-Content -LiteralPath $runFile -Raw | ConvertFrom-Json).estimate -eq $true))
Remove-Item -LiteralPath $runFile -Force -ErrorAction SilentlyContinue
$argsScript = Join-Path ([IO.Path]::GetTempPath()) ("syntrac-args-test-{0}.ps1" -f [guid]::NewGuid().ToString('N'))
Set-Content -LiteralPath $argsScript -Value 'Write-Output $args.Count'
$spaced = Invoke-CollectorWithProgress -Executable $shell -Arguments @('-NoProfile', '-File', $argsScript, 'a b', 'c') -ProgressFile '' -Label 'x' -TotalBytes 0
Remove-Item -LiteralPath $argsScript -Force
Assert-That 'an argument with a space stays one argument' ((@($spaced.Lines) -contains '2'))

# --- copying with progress
$sourceFile = Join-Path ([IO.Path]::GetTempPath()) ("syntrac-copy-src-{0}.bin" -f [guid]::NewGuid().ToString('N'))
$targetFile = $sourceFile + '.copy'
[IO.File]::WriteAllBytes($sourceFile, (New-Object byte[] (3MB + 123)))
$copied = Copy-FileWithProgress -From $sourceFile -To $targetFile -ProgressFile '' -Label 'Copying' -DoneBefore 0 -TotalBytes 3MB
Assert-That 'a copy has the same size as the original and reports the bytes it copied' ((Get-Item -LiteralPath $targetFile).Length -eq (3MB + 123) -and $copied -eq (3MB + 123))
Remove-Item -LiteralPath $sourceFile, $targetFile -Force

if ($script:failures -gt 0) { Write-Host "$($script:failures) failed" -ForegroundColor Red; exit 1 }
Write-Host 'data root helpers: all passed'
exit 0
