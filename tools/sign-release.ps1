<# Sign release.json with the release key, on a PC WITHOUT NETWORK. Windows PowerShell 5.1, no administrator needed.

   powershell -NoProfile -ExecutionPolicy Bypass -File sign-release.ps1 -KeyFolder Y:\release-key -File X:\release.json

   -KeyFolder  the folder that make-keys.ps1 made: release-key, with ddayos-release.key and release-key.pub
   -File       the release.json from the draft. The signature is written beside it: release.json.minisig

   A key notice, keys.json, is signed the same way with the folder backup-key. Any other pair of key and file is refused.
   minisign.exe 2.0.1 must be beside this script. minisign itself asks for the passphrase. This script never sees it.
   -NetworkIsOn goes on although the PC has a network. For tests with keys you throw away. #>
param([Parameter(Mandatory)][string]$KeyFolder, [Parameter(Mandatory)][string]$File, [switch]$NetworkIsOn)
$ErrorActionPreference = 'Stop'
# minisign.exe out of minisign-2.0.1-win64.zip: x86_64, aarch64
$known = '6a77aa1044fcb96f507263baeca5e895193e41608de759ef8e8f7e6d210bf438', '8d0475baa27cb2dd58cca996b25e9f21f13fb1e0e8647e0f66d83f45999d05e2'
try {
  $minisign = Join-Path $PSScriptRoot 'minisign.exe'
  if (-not (Test-Path -LiteralPath $minisign)) { throw "minisign.exe is not in $PSScriptRoot. RELEASING.md says how to get it." }
  if ($known -notcontains (Get-FileHash -LiteralPath $minisign -Algorithm SHA256).Hash) { throw 'This minisign.exe is not the one of version 2.0.1 from its project page. Do not use it.' }
  $net = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { "$($_.OperationalStatus)" -eq 'Up' -and $_.GetIPProperties().GatewayAddresses.Count })
  if ($net -and -not $NetworkIsOn) { throw "This PC has a network ($($net[0].Name)). Pull out the cable and turn off Wi-Fi, then start again." }

  $File = (Resolve-Path -LiteralPath $File).ProviderPath; $KeyFolder = (Resolve-Path -LiteralPath $KeyFolder).ProviderPath
  $kind = switch (Split-Path -Leaf $File) { 'release.json' { 'release' } 'keys.json' { 'backup' } default { throw 'Only release.json and keys.json are signed. The file must have one of these names.' } }
  $key = Join-Path $KeyFolder "ddayos-$kind.key"; $pub = Join-Path $KeyFolder "$kind-key.pub"; $sig = "$File.minisig"
  foreach ($f in $key, $pub) { if (-not (Test-Path -LiteralPath $f)) { throw "$f is missing. $(Split-Path -Leaf $File) is signed with the $kind key." } }
  if (Test-Path -LiteralPath $sig) { throw "$sig is there already. Move it away first." }

  $j = [IO.File]::ReadAllText($File) | ConvertFrom-Json
  Write-Host "You sign: $File"
  if ($kind -eq 'release') {
    if (-not $j.version -or -not $j.serial -or -not $j.made) { throw 'This release.json has no version, serial or made. It is not the list of a release.' }
    Write-Host "  version $($j.version), number $($j.serial), made $($j.made)"
  } else {
    if ($j.release_key -notmatch '^RW[A-Za-z0-9+/]{54}$' -or -not $j.number) { throw 'This keys.json has no number, or its release_key does not begin with RW.' }
    Write-Host "  number $($j.number), new release key $($j.release_key)`n  reason: $($j.reason)"
  }
  $sum = (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLower()
  Write-Host "  SHA-256 $sum"
  if ($kind -eq 'release') { Write-Host '  Compare it with the line of release.json in SHA256SUMS.txt of the draft. If it differs, press Ctrl+C.' }

  # not piped and not caught: minisign talks to you directly
  & $minisign -S -m $File -s $key -x $sig
  if ($LASTEXITCODE -or -not (Test-Path -LiteralPath $sig)) { throw 'minisign did not sign. Was the passphrase right?' }
  & $minisign -V -m $File -x $sig -p $pub
  if ($LASTEXITCODE) { throw "The signature does not fit $pub. Do not use $sig." }
  if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $sum) { throw "$File changed while it was being signed. Do not use $sig." }
  Write-Host "`nOK. Take this file back and upload it: $sig" -ForegroundColor Green
} catch { Write-Host "STOPPED: $($_.Exception.Message)" -ForegroundColor Red; exit 1 }
