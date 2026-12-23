<# Copy the DDayOS folder onto a USB stick that is ALREADY exFAT, then check every file. Never formats or deletes.
   Windows PowerShell 5.1, no admin rights.
   Look only:  powershell -NoProfile -ExecutionPolicy Bypass -File copy-to-stick.ps1 -Drive X
   Copy:       the same, plus -Copy   (asks for the drive letter and serial number to be typed) #>
param([Parameter(Mandatory)][ValidatePattern('^[A-Za-z]$')][string]$Drive, [switch]$Copy,
      [string]$Source, [string]$ExpectSerial)
$ErrorActionPreference = 'Stop'
if (-not $Source) { $Source = Join-Path $PSScriptRoot '..\work\folder' }
function Stop-Here([string]$why) { Write-Host "STOPPED: $why Nothing was written."; exit 1 }
$Drive = $Drive.ToUpper(); $src = (Resolve-Path $Source).Path.TrimEnd('\')
$sums = Join-Path $src 'SHA256SUMS'
if (-not (Test-Path $sums)) { Stop-Here 'The DDayOS folder has no SHA256SUMS. Rebuild it.' }
$part = Get-Partition -DriveLetter $Drive -ErrorAction SilentlyContinue
if (-not $part) { Stop-Here "No drive $Drive`: with a partition." }
$disk = $part | Get-Disk; $vol = Get-Volume -DriveLetter $Drive
$serial = "$($disk.SerialNumber)".Trim(); if (-not $serial) { $serial = 'NONE' }
Write-Host "Drive $Drive`:  $($disk.FriendlyName)  serial $serial  $([math]::Round($disk.Size / 1GB, 2)) GiB  $($disk.BusType)  $($vol.DriveType)"
Write-Host "Format $($vol.FileSystem)  label '$($vol.FileSystemLabel)'  free $([math]::Round($vol.SizeRemaining / 1GB, 2)) GiB"
if ($ExpectSerial -and $ExpectSerial -cne $serial) { Stop-Here 'The serial number is not the expected one.' }
if ($disk.IsBoot -or $disk.IsSystem) { Stop-Here 'This is a Windows system disk.' }
if ($disk.BusType -ne 'USB' -or $vol.DriveType -ne 'Removable') { Stop-Here 'This is not a removable USB drive.' }
if ($disk.Size -gt 70GB) { Stop-Here 'This is larger than a 64 GB stick.' }
if ($vol.FileSystem -ne 'exFAT') { Stop-Here 'The stick is not exFAT. It would need formatting, which erases it and needs its own go.' }
$need = (Get-ChildItem $src -Recurse -File | Measure-Object Length -Sum).Sum
Write-Host "DDayOS needs $([math]::Round($need / 1GB, 2)) GiB."
if ($vol.SizeRemaining -lt $need + 200MB) { Stop-Here 'Not enough free space.' }
$top = Get-ChildItem $src | ForEach-Object Name
$clash = @($top | Where-Object { Test-Path "$Drive`:\$_" })
if ($clash) { Stop-Here "The stick already has: $($clash -join ', ')." }
$there = @(Get-ChildItem "$Drive`:\" -ErrorAction SilentlyContinue | ForEach-Object Name)
Write-Host "Already on the stick (will be left alone): $(if ($there) { $there -join ', ' } else { 'nothing' })"
if (-not $Copy) { Write-Host 'Looks fine. Nothing was written. Add -Copy to copy.'; exit 0 }
if ((Read-Host "Type  $Drive $serial  to copy to this drive") -cne "$Drive $serial") { Stop-Here 'The text did not match.' }
$t = Get-Date
robocopy $src "$Drive`:\" /E /J /R:2 /W:2 /NP /NDL /NFL /NJH
if ($LASTEXITCODE -ge 8) { Write-Host "COPY FAILED (robocopy $LASTEXITCODE). The stick is incomplete."; exit 1 }
$w = ((Get-Date) - $t).TotalSeconds; Write-Host "Copied in $([math]::Round($w)) s, $([math]::Round($need / 1MB / $w)) MiB/s. Checking every file..."
Write-VolumeCache -DriveLetter $Drive -ErrorAction SilentlyContinue
$t = Get-Date; $bad = 0; $n = 0
foreach ($line in Get-Content $sums -Encoding UTF8) {
  $h = $line.Substring(0, 64); $f = "$Drive`:\" + $line.Substring(66).Replace('/', '\'); $n++
  if (-not (Test-Path -LiteralPath $f) -or (Get-FileHash -LiteralPath $f).Hash -ne $h) { Write-Host "BAD: $f"; $bad++ }
}
Write-Host "Checked $n files, $bad bad, $([math]::Round($need / 1MB / ((Get-Date) - $t).TotalSeconds)) MiB/s reading (Windows may have cached part of it)."
if ($bad) { exit 1 }
Write-Host "Done. Eject the stick in Windows, plug it in again, then open START-HERE.html on it."
