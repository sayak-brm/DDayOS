<# Try DDayOS by hand in a Hyper-V window. Windows 10/11 Pro, Windows PowerShell 5.1, run as administrator.
   Uses a disk FILE and a throwaway layer on top of it. Never a real drive. The VM has no network.

   Start:   powershell -NoProfile -ExecutionPolicy Bypass -File try-in-vm.ps1 -Disk C:\path\ddayos.vhdx [-MemoryGB 8]
   Remove:  the same with -Remove instead of -MemoryGB. Deletes the VM and its throwaway layer, keeps the disk file.

   Make the disk file from the image once:  python tools\make_vhdx.py work\image\ddayos.img ddayos.vhdx #>
param([Parameter(Mandatory)][string]$Disk, [ValidateSet(8, 16)][int]$MemoryGB = 8, [switch]$Remove)
$ErrorActionPreference = 'Stop'; $name = 'DDayOS-try'; $made = $null
function Wait-Key { [void](Read-Host "`nPress Enter to close this window") }
try {
  if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run this as administrator.' }
  if (-not (Get-Command New-VM -ErrorAction SilentlyContinue)) { throw 'Hyper-V is not installed on this PC.' }
  $Disk = (Resolve-Path -LiteralPath $Disk).Path; if ($Disk -notmatch '\.vhdx$') { throw 'Give a .vhdx disk file.' }
  $folder = Join-Path (Split-Path $Disk) 'try-vm'; $layer = Join-Path $folder 'throwaway.vhdx'
  $old = Get-VM -Name $name -ErrorAction SilentlyContinue
  if ($old -and @($old | Where-Object { $_.Path -notlike "$folder*" }).Count) { throw "Another VM is already called $name. It is not ours, so nothing was changed." }
  if ($Remove) {
    if ($old) { if ($old.State -ne 'Off') { Stop-VM -VM $old -TurnOff -Force }; Remove-VM -VM $old -Force }
    if (Test-Path -LiteralPath $layer) { Remove-Item -LiteralPath $layer -Force }
    if (Test-Path -LiteralPath "$folder\$name") { Remove-Item -LiteralPath "$folder\$name" -Recurse -Force }
    if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder)) { Remove-Item -LiteralPath $folder }
    Write-Host "Removed the VM and its throwaway layer. Kept: $Disk"; Wait-Key; return
  }
  if ($old) { if ($old.State -eq 'Off') { Start-VM -VM $old }; Write-Host 'The VM already exists. Opening its window.'; Start-Process vmconnect.exe -ArgumentList 'localhost', $name; Wait-Key; return }
  $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB
  if ($free -lt $MemoryGB + 3) { throw "The VM needs $MemoryGB GB of memory and 3 GB must stay free, but only $([math]::Round($free, 1)) GB is free now." }
  $drive = New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($Disk)); if ($drive.AvailableFreeSpace -lt 10GB) { throw "Only $([math]::Round($drive.AvailableFreeSpace / 1GB, 1)) GB is free on $($drive.Name). 10 GB is needed." }
  if (-not (Test-VHD -Path $Disk -ErrorAction SilentlyContinue)) { throw 'Hyper-V says this disk file is damaged. Make it again.' }
  Write-Host "Making the VM: $MemoryGB GB memory, 4 processors, no network, at most a few GB on $($drive.Name)"
  [void](New-Item -ItemType Directory -Force $folder); if (Test-Path -LiteralPath $layer) { Remove-Item -LiteralPath $layer -Force }
  [void](New-VHD -Path $layer -ParentPath $Disk -Differencing)
  $vm = New-VM -Name $name -Generation 2 -MemoryStartupBytes ($MemoryGB * 1GB) -NoVHD -Path $folder; $made = $vm
  Get-VMNetworkAdapter -VM $vm | Remove-VMNetworkAdapter
  Set-VM -VM $vm -StaticMemory -ProcessorCount 4 -CheckpointType Disabled -AutomaticStartAction Nothing -AutomaticStopAction TurnOff -SmartPagingFilePath $folder -SnapshotFileLocation $folder
  $d = Add-VMHardDiskDrive -VM $vm -Path $layer -Passthru
  Set-VMFirmware -VM $vm -EnableSecureBoot On -SecureBootTemplate MicrosoftUEFICertificateAuthority -FirstBootDevice $d
  $fw = Get-VMFirmware -VM $vm; if ("$($fw.SecureBoot)" -ne 'On' -or @(Get-VMNetworkAdapter -VM $vm).Count) { throw 'The VM did not get the expected settings.' }
  Start-Process vmconnect.exe -ArgumentList 'localhost', $name; Start-Sleep 4; Start-VM -VM $vm
  Write-Host @"

DDayOS is starting in its own window, with Secure Boot on.

Things to try:
 1. Let the menu start "DDayOS (nothing is saved)". The browser opens by itself; the chat is ready some minutes later.
 2. Ask: How do I make river water safe to drink?   Open one of the sources under the answer.
 3. Ask "Make a timer for 5 minutes". A widget must appear and count.
 4. Open Library and search.
 5. System menu, "DDayOS: set up saved data". Restart, pick "with saved data", and check that a file on the desktop survives.

There is no network and no graphics card in the VM, so remote services do not work and answers are slow.
Changes go to a throwaway layer. Remove the VM with the same command and -Remove.
"@
} catch {
  Write-Host "STOPPED: $($_.Exception.Message)" -ForegroundColor Red
  if ($made) { try { if ((Get-VM -Id $made.Id).State -ne 'Off') { Stop-VM -VM $made -TurnOff -Force }; Remove-VM -VM $made -Force; Remove-Item -LiteralPath $layer -Force; Write-Host 'The half-made VM was removed.' } catch { Write-Host "Could not remove it: $($_.Exception.Message)" } }
}
Wait-Key
