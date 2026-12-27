<# Make the two keys that sign DDayOS releases. For the project owner, on a PC WITHOUT NETWORK. Windows PowerShell 5.1, no administrator needed.

   powershell -NoProfile -ExecutionPolicy Bypass -File make-keys.ps1 -ReleaseTo Y:\ -BackupTo Z:\

   -ReleaseTo  the stick (or folder) for the release key: makes release-key\ddayos-release.key and release-key\release-key.pub there
   -BackupTo   another stick for the backup key: makes backup-key\ddayos-backup.key and backup-key\backup-key.pub there
               Leave one of the two out to make only the other key.
   Copies of the two .pub files go to the folder bring-back beside this script. Only those go back to your normal PC.

   minisign.exe 2.0.1 must be beside this script. minisign itself asks for the passphrases. This script never sees them.
   It never replaces a file. It refuses network folders, git checkouts and the folders of common cloud programs; it cannot know every such program.
   -NetworkIsOn goes on although the PC has a network. For tests with keys you throw away. #>
param([string]$ReleaseTo, [string]$BackupTo, [switch]$NetworkIsOn)
$ErrorActionPreference = 'Stop'
# minisign.exe out of minisign-2.0.1-win64.zip: x86_64, aarch64
$known = '6a77aa1044fcb96f507263baeca5e895193e41608de759ef8e8f7e6d210bf438', '8d0475baa27cb2dd58cca996b25e9f21f13fb1e0e8647e0f66d83f45999d05e2'
$made = @()

Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices; using System.Text; using Microsoft.Win32.SafeHandles;
public static class RealPath {
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFileW(string n, uint access, uint share, IntPtr sa, uint how, uint flags, IntPtr t);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern uint GetFinalPathNameByHandleW(SafeFileHandle h, StringBuilder s, uint n, uint flags);
  public static string Of(string p) {
    using (var h = CreateFileW(p, 0, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero)) {
      if (h.IsInvalid) throw new Win32Exception(Marshal.GetLastWin32Error());
      var s = new StringBuilder(32768); uint n = GetFinalPathNameByHandleW(h, s, 32768, 0);
      if (n == 0 || n >= 32768) throw new Win32Exception(Marshal.GetLastWin32Error());
      return s.ToString();
    }
  }
}
'@

# The place a path really leads to: links, junctions and SUBST drives are followed.
function Get-RealPath([string]$Path) {
  $p = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path); $rest = @()
  while (-not (Test-Path -LiteralPath $p)) {
    $up = Split-Path -Parent $p
    if (-not $up) { throw "There is no drive for $Path." }
    $rest = @(Split-Path -Leaf $p) + $rest; $p = $up
  }
  $r = [RealPath]::Of($p)
  if ($r -notmatch '^\\\\\?\\[A-Za-z]:\\') { throw "$Path is not on a drive of this PC." }
  $r = $r.Substring(4)
  foreach ($x in $rest) { $r = Join-Path $r $x }
  $r
}

# Folders that cloud programs on this PC have told Windows or their own settings about.
function Get-CloudFolder {
  $env:OneDrive; $env:OneDriveConsumer; $env:OneDriveCommercial
  Get-ItemProperty 'HKCU:\Software\Microsoft\OneDrive\Accounts\*' -ErrorAction SilentlyContinue | ForEach-Object { $_.PSObject.Properties['UserFolder'].Value }
  Get-Item 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager\*\UserSyncRoots' -ErrorAction SilentlyContinue | ForEach-Object { $k = $_; $k.GetValueNames() | ForEach-Object { $k.GetValue($_) } }
  foreach ($f in "$env:LOCALAPPDATA\Dropbox\info.json", "$env:APPDATA\Dropbox\info.json") {
    if (Test-Path -LiteralPath $f) { ([IO.File]::ReadAllText($f) | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $_.Value.path } }
  }
}

function Assert-SafePlace([string]$Dir) {
  $drive = New-Object IO.DriveInfo ($Dir.Substring(0, 3))
  if ('Fixed', 'Removable' -notcontains "$($drive.DriveType)") { throw "$Dir is on a drive of the kind $($drive.DriveType). Use a USB stick or a disk of this PC." }
  if ($drive.VolumeLabel -match 'Google Drive|OneDrive|Dropbox|pCloud|iCloud') { throw "$($drive.Name) is the drive of a cloud program." }
  $here = Get-RealPath $PSScriptRoot
  if ("$($drive.DriveType)" -eq 'Removable' -and $here.Substring(0, 3) -eq $drive.Name) { throw "$($drive.Name) is the stick with this script, which goes back to your normal PC. Put the key on another stick." }
  foreach ($c in (Get-CloudFolder | Where-Object { $_ })) {
    try { $c = Get-RealPath $c } catch { continue }
    if (($Dir.TrimEnd('\') + '\').StartsWith($c.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw "$Dir is inside $c, which a cloud program copies to the internet." }
  }
  for ($d = $Dir; $d; $d = Split-Path -Parent $d) {
    if ((Split-Path -Leaf $d) -match '^(OneDrive|Dropbox|Google ?Drive|GoogleDrive|My Drive|iCloud ?Drive|Nextcloud|ownCloud|MEGA|MEGAsync|pCloud ?Drive|pCloudSync|Box|Box Sync|Syncthing|Proton ?Drive|SynologyDrive|Creative Cloud Files)\b') { throw "$d looks like the folder of a cloud program." }
    foreach ($m in '.git', '.dropbox', '.dropbox.cache', '.stfolder', '.tmp.drivedownload', '.tmp.driveupload', '.sync') {
      if (Test-Path -LiteralPath (Join-Path $d $m)) { throw "$d has $m in it: it is a git checkout or a folder that is copied to other computers." }
    }
  }
}

try {
  if (-not $ReleaseTo -and -not $BackupTo) { throw 'Say where the keys go: -ReleaseTo Y:\ -BackupTo Z:\' }
  $minisign = Join-Path $PSScriptRoot 'minisign.exe'
  if (-not (Test-Path -LiteralPath $minisign)) { throw "minisign.exe is not in $PSScriptRoot. RELEASING.md says how to get it." }
  if ($known -notcontains (Get-FileHash -LiteralPath $minisign -Algorithm SHA256).Hash) { throw 'This minisign.exe is not the one of version 2.0.1 from its project page. Do not use it.' }
  $net = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { "$($_.OperationalStatus)" -eq 'Up' -and $_.GetIPProperties().GatewayAddresses.Count })
  if ($net -and -not $NetworkIsOn) { throw "This PC has a network ($($net[0].Name)). Pull out the cable and turn off Wi-Fi, then start again." }

  $back = Join-Path $PSScriptRoot 'bring-back'; $jobs = @()
  foreach ($j in @{ Name = 'release'; To = $ReleaseTo }, @{ Name = 'backup'; To = $BackupTo }) {
    if (-not $j.To) { continue }
    $dir = Join-Path (Get-RealPath $j.To) "$($j.Name)-key"
    Assert-SafePlace $dir
    $j.Dir = $dir; $j.Key = Join-Path $dir "ddayos-$($j.Name).key"; $j.Pub = Join-Path $dir "$($j.Name)-key.pub"; $j.Back = Join-Path $back "$($j.Name)-key.pub"
    if (Test-Path -LiteralPath $dir) { throw "$dir is there already. Nothing in it was touched. To make only the other key, leave out this one." }
    if (Test-Path -LiteralPath $j.Back) { throw "$($j.Back) is there already, from an earlier key. Move it away first." }
    $jobs += $j
  }
  New-Item -ItemType Directory -Force $back | Out-Null

  foreach ($j in $jobs) {
    New-Item -ItemType Directory $j.Dir | Out-Null
    Write-Host "`n=== The $($j.Name) key ===" -ForegroundColor Cyan
    Write-Host 'Think of a strong passphrase that you use nowhere else, and write it on paper. You type it twice, and see nothing while you type.'
    # not piped and not caught: minisign talks to you directly
    & $minisign -G -E -p $j.Pub -s $j.Key
    if ($LASTEXITCODE -or -not (Test-Path -LiteralPath $j.Key) -or -not (Test-Path -LiteralPath $j.Pub)) {
      if (@(Get-ChildItem -LiteralPath $j.Dir -Force).Count) { throw "minisign did not finish the $($j.Name) key. Delete $($j.Dir) and start again." }
      Remove-Item -LiteralPath $j.Dir; throw "minisign did not make the $($j.Name) key. Were the two passphrases the same? Start again." }
    $made += $j
    $line = @(Get-Content -LiteralPath $j.Pub)[1]
    if ($line -notmatch '^RW[A-Za-z0-9+/]{54}$') { throw "$($j.Pub) is the wrong kind of key: its second line must begin with RW." }

    Write-Host "`nNow a test of this key: sign a small file and check it. Type the same passphrase once more, from your paper."
    $try = Join-Path $j.Dir 'test.txt'; [IO.File]::WriteAllText($try, "A test of the $($j.Name) key.`n")
    & $minisign -S -m $try -s $j.Key -x "$try.minisig"; $signed = $LASTEXITCODE -eq 0
    if ($signed) { & $minisign -V -m $try -x "$try.minisig" -p $j.Pub; $signed = $LASTEXITCODE -eq 0 }
    Remove-Item -LiteralPath $try, "$try.minisig" -ErrorAction SilentlyContinue
    if (-not $signed) { throw "The $($j.Name) key did not pass the test, so do not use it. If you are not sure of the passphrase, delete $($j.Dir) and start again." }
    Copy-Item -LiteralPath $j.Pub -Destination $j.Back
  }

  Write-Host "`nOK. Every key was made and tested." -ForegroundColor Green
  foreach ($j in $jobs) { Write-Host "SECRET, never on a PC with network: $($j.Key)`n   Copy the whole folder $($j.Dir) to one more stick." }
  Write-Host "Take back to your normal PC: $back"
  foreach ($j in $jobs) { Write-Host "   $($j.Name)-key.pub  SHA-256 $((Get-FileHash -LiteralPath $j.Back -Algorithm SHA256).Hash.ToLower())" }
} catch {
  Write-Host "STOPPED: $($_.Exception.Message)" -ForegroundColor Red
  foreach ($j in $made) { if (Test-Path -LiteralPath $j.Back) { Write-Host "The $($j.Name) key was finished and is good: $($j.Dir)" } }
  exit 1
}
