<# ERASE one USB stick and format it as exFAT for copy-to-stick.ps1. Windows PowerShell 5.1, run as administrator.
   usage: powershell -NoProfile -ExecutionPolicy Bypass -File format-stick.ps1 -Drive X -Serial SERIAL
   Not needed for write-image.ps1. #>
param([Parameter(Mandatory)][ValidatePattern('^[A-Za-z]$')][string]$Drive, [Parameter(Mandatory)][string]$Serial)
$ErrorActionPreference = 'Stop'
try {
  $p = Get-Partition -DriveLetter $Drive; $d = $p | Get-Disk; $v = Get-Volume -DriveLetter $Drive; $real = "$($d.SerialNumber)".Trim()
  Write-Host "$Drive`: $($d.FriendlyName), serial $real, $([math]::Round($d.Size / 1GB, 1)) GiB, $($v.FileSystem), $([math]::Round(($v.Size - $v.SizeRemaining) / 1GB, 2)) GiB used"
  if ($real -cne $Serial.Trim()) { throw 'The serial number is a different one.' }
  if ($d.BusType -ne 'USB' -or $v.DriveType -ne 'Removable' -or $d.IsBoot -or $d.IsSystem -or $d.Size -gt 300GB) { throw 'This is not a removable USB stick.' }
  if ((Read-Host 'EVERYTHING ON IT WILL BE ERASED. Type the serial number to go on') -cne $real) { throw 'That did not match.' }
  if ("$((Get-Partition -DriveLetter $Drive | Get-Disk).SerialNumber)".Trim() -cne $real) { throw 'The drive changed.' }
  $n = Format-Volume -DriveLetter $Drive -FileSystem exFAT -NewFileSystemLabel DDAYOS -Force -Confirm:$false
  Write-Host "OK: $Drive`: is now $($n.FileSystem) with $([math]::Round($n.SizeRemaining / 1GB, 1)) GiB free."
} catch { Write-Host "STOPPED: $($_.Exception.Message) Nothing was written."; exit 1 }
