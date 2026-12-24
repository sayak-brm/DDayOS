<# Write the finished DDayOS image onto a USB stick. ERASES THE WHOLE STICK. Windows PowerShell 5.1, run as administrator.

   List sticks:  Get-Disk | Where-Object BusType -eq USB | Format-Table Number, FriendlyName, SerialNumber, Size
   Write:        powershell -NoProfile -ExecutionPolicy Bypass -File write-image.ps1 -Image ddayos.img -DiskNumber N -Serial SERIAL
   You must type the serial number again to start. Both number and serial must match, so a renumbered disk is not hit by mistake.

   -TestFile PATH writes to an ordinary file instead, to try the script without a stick (no administrator needed). #>
param([Parameter(Mandatory)][string]$Image, [int]$DiskNumber = -1, [string]$Serial, [string]$TestFile, [string]$Log)
$ErrorActionPreference = 'Stop'
function Say([string]$s) { Write-Host $s; if ($Log) { Add-Content -LiteralPath $Log -Value $s -Encoding UTF8 } }
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Security.Cryptography; using Microsoft.Win32.SafeHandles;
public static class DDayRaw {
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr sec, uint how, uint flags, IntPtr t);
  public static FileStream Open(string path, bool write) {
    // write-through, so that "written" means on the stick
    SafeFileHandle h = CreateFile(path, write ? 0xC0000000u : 0x80000000u, 3, IntPtr.Zero, 3, write ? 0x80000000u : 0u, IntPtr.Zero);
    if (h.IsInvalid) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
    return new FileStream(h, write ? FileAccess.ReadWrite : FileAccess.Read, 4096, false);
  }
  static int Fill(Stream s, byte[] b) { int n = 0, k; while (n < b.Length && (k = s.Read(b, n, b.Length - n)) > 0) n += k; return n; }
  static string Hex(byte[] b) { return BitConverter.ToString(b).Replace("-", "").ToLowerInvariant(); }
  // The first block holds the partition table. It goes last: until then Windows sees an empty disk and an interrupted stick is not half-usable.
  public static string Write(string image, FileStream to, byte[] first, Action<long> tick) {
    using (FileStream f = new FileStream(image, FileMode.Open, FileAccess.Read, FileShare.Read)) using (SHA256 all = SHA256.Create()) {
      byte[] b = new byte[4 << 20]; long done = 0; int n;
      while ((n = Fill(f, b)) > 0) {
        all.TransformBlock(b, 0, n, null, 0);
        if (done == 0) { Array.Copy(b, first, b.Length); to.Seek(b.Length, SeekOrigin.Begin); } else to.Write(b, 0, n);
        done += n; if (done % (256L << 20) == 0) tick(done);
      }
      to.Flush(true); all.TransformFinalBlock(b, 0, 0); return Hex(all.Hash);
    }
  }
  public static void WriteFirst(FileStream to, byte[] first) { to.Seek(0, SeekOrigin.Begin); to.Write(first, 0, first.Length); to.Flush(true); }
  // Reads everything after the first block back and joins it with the first block we hold.
  public static string ReadBack(FileStream from, byte[] first, long size, Action<long> tick) {
    using (SHA256 all = SHA256.Create()) {
      byte[] b = new byte[4 << 20]; all.TransformBlock(first, 0, first.Length, null, 0); long done = first.Length; from.Seek(done, SeekOrigin.Begin);
      while (done < size) { int want = (int)Math.Min(b.Length, size - done); int n = 0, k; while (n < want && (k = from.Read(b, n, want - n)) > 0) n += k; if (n < want) throw new IOException("the stick ended early"); all.TransformBlock(b, 0, n, null, 0); done += n; if (done % (1024L << 20) == 0) tick(done); }
      all.TransformFinalBlock(b, 0, 0); return Hex(all.Hash);
    }
  }
}
'@
$started = $false
try {
  $Image = (Resolve-Path -LiteralPath $Image).Path; $size = (Get-Item -LiteralPath $Image).Length
  if ($size % 1MB -ne 0 -or $size -lt 100MB) { throw 'This does not look like a DDayOS image.' }
  $want = (Get-Content -LiteralPath "$Image.sha256" -TotalCount 1).Substring(0, 64).ToLower()
  if ($want -notmatch '^[0-9a-f]{64}$') { throw 'The checksum file beside the image is damaged.' }
  $head = New-Object byte[] 520; $f = [IO.File]::OpenRead($Image); [void]$f.Read($head, 0, 520); $f.Close()
  if ([Text.Encoding]::ASCII.GetString($head, 512, 8) -ne 'EFI PART') { throw 'The image has no partition table.' }
  if ($TestFile) {
    if ($TestFile -match '^\\\\[.?]') { throw 'A test file must be an ordinary file.' }
    $f = [IO.File]::Open($TestFile, 'Create'); $f.SetLength($size); $f.Close(); $path = (Resolve-Path -LiteralPath $TestFile).Path; Say "Test: writing to the file $path"
  } else {
    if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run this as administrator.' }
    if ($DiskNumber -lt 0 -or -not $Serial) { throw 'Give -DiskNumber and -Serial. See the top of this script.' }
    function Test-Target {
      $d = Get-Disk -Number $DiskNumber; $w = Get-CimInstance Win32_DiskDrive -Filter "Index=$DiskNumber"
      if ("$($d.SerialNumber)".Trim() -cne $Serial.Trim()) { throw "Disk $DiskNumber has serial '$("$($d.SerialNumber)".Trim())', not '$Serial'." }
      if ($d.BusType -ne 'USB') { throw 'This is not a USB drive.' }
      if ($d.IsBoot -or $d.IsSystem) { throw 'This is a Windows system disk.' }
      if ("$($w.MediaType)" -notmatch 'Removable') { throw "Windows does not call this a removable drive ($($w.MediaType)). External hard disks are refused." }
      if ($d.Size -lt $size) { throw 'The stick is too small.' }
      if ($d.Size -gt 300GB) { throw 'This is larger than 256 GB. Refusing, in case it is not a stick.' }
      if ($d.IsReadOnly) { throw 'The stick is write-protected.' }
      return $d
    }
    $d = Test-Target
    Say "Stick: disk $DiskNumber, $($d.FriendlyName), serial $("$($d.SerialNumber)".Trim()), $([math]::Round($d.Size / 1GB, 1)) GiB"
    foreach ($p in Get-Partition -DiskNumber $DiskNumber -ErrorAction SilentlyContinue) { $v = $p | Get-Volume -ErrorAction SilentlyContinue; Say "  now on it: $($p.DriveLetter): '$($v.FileSystemLabel)' $($v.FileSystem), $([math]::Round(($v.Size - $v.SizeRemaining) / 1GB, 2)) GiB used" }
    Write-Host "`nEVERYTHING ON THIS STICK WILL BE ERASED." -ForegroundColor Yellow
    if ((Read-Host "Type the serial number to erase it and write DDayOS") -cne $Serial.Trim()) { throw 'The serial number did not match. Nothing was written.' }
    $d = Test-Target
    # First see whether writing is allowed at all: put the first block back as it is. If something forbids it, the stick is still as it was.
    try { $s = [DDayRaw]::Open("\\.\PhysicalDrive$DiskNumber", $true); try { $b = New-Object byte[] 4096; if ($s.Read($b, 0, 4096) -ne 4096) { throw 'The stick could not be read.' }; [void]$s.Seek(0, 'Begin'); $s.Write($b, 0, 4096); $s.Flush($true) } finally { $s.Dispose() } }
    catch {
      $guard = try { [int](Get-MpPreference -ErrorAction Stop).EnableControlledFolderAccess } catch { 0 }
      if ($guard -eq 1 -or $guard -eq 3) { throw "Windows Security did not let PowerShell write to the stick. Nothing was changed.`n  The setting is 'Controlled folder access' (protection against ransomware). This script never changes it. You can:`n  - allow PowerShell yourself, if this is your PC: Windows Security > Virus & threat protection > Manage ransomware protection > Allow an app through Controlled folder access. Remove it again afterwards, as it then holds for every PowerShell script;`n  - or make the stick on another PC;`n  - on a company PC, ask the people who manage it.`n  Windows said: $($_.Exception.Message)" }
      throw "Windows did not allow writing to the stick. Nothing was changed. A security program or a company rule may block USB drives. Windows said: $($_.Exception.Message)"
    }
    $started = $true
    if ($d.PartitionStyle -ne 'RAW') { Clear-Disk -Number $DiskNumber -RemoveData -RemoveOEM -Confirm:$false }
    $path = "\\.\PhysicalDrive$DiskNumber"
  }
  $t = Get-Date; $first = New-Object byte[] (4MB)
  $tick = [Action[long]] { param($n) if ($n % 1GB -eq 0) { Write-Host ("  {0:N0} of {1:N1} GiB, {2:N0} MiB/s" -f ($n / 1GB), ($size / 1GB), ($n / 1MB / ((Get-Date) - $t).TotalSeconds)) } }
  Say 'Writing...'; $s = [DDayRaw]::Open($path, $true)
  try {
    if ([DDayRaw]::Write($Image, $s, $first, $tick) -ne $want) { throw 'The image does not match its checksum. The stick was left empty.' }
    Say "Written in $([math]::Round(((Get-Date) - $t).TotalMinutes, 1)) min. Reading it back..."; $t = Get-Date
  } finally { $s.Dispose() }
  $s = [DDayRaw]::Open($path, $false)
  try { $got = [DDayRaw]::ReadBack($s, $first, $size, $tick) } finally { $s.Dispose() }
  if ($got -ne $want) { throw 'The stick returned different data. It was left without a partition table. Try another stick or port.' }
  $s = [DDayRaw]::Open($path, $true); try { [DDayRaw]::WriteFirst($s, $first) } finally { $s.Dispose() }
  $s = [DDayRaw]::Open($path, $false); try { $b = New-Object byte[] (4MB); $n = 0; while ($n -lt $b.Length) { $k = $s.Read($b, $n, $b.Length - $n); if ($k -le 0) { break }; $n += $k } } finally { $s.Dispose() }
  if ([BitConverter]::ToString($b, 0, 65536) -ne [BitConverter]::ToString($first, 0, 65536)) { throw 'The partition table did not read back correctly.' }
  if (-not $TestFile) { Update-Disk -Number $DiskNumber -ErrorAction SilentlyContinue }
  Say 'OK: DDayOS is on the stick and every byte was checked. Eject it, plug it in again, or restart the PC and boot from it.'
} catch { Say "STOPPED: $($_.Exception.Message)$(if ($started) { ' The stick is no longer usable as it was; run this again.' })"; $global:LASTEXITCODE = 1; exit 1 }
