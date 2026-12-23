# Try write-image.ps1 on ordinary files: a good copy, a damaged image, and the refusals. No stick and no administrator needed.
$t = Join-Path ([IO.Path]::GetTempPath()) ('ddayos-wi-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)); [void](New-Item -ItemType Directory $t); $s = Join-Path $PSScriptRoot '..\..\tools\write-image.ps1'; $bad = 0
function Check([string]$n, [bool]$ok) { if ($ok) { "PASS $n" } else { "FAIL $n"; $script:bad++ } }
function Run([string[]]$a) { (& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $s @a 2>&1 | Out-String) }
$b = New-Object byte[] (130MB); (New-Object Random 3).NextBytes($b); [Text.Encoding]::ASCII.GetBytes('EFI PART').CopyTo($b, 512); [IO.File]::WriteAllBytes("$t\i.img", $b)
"$((Get-FileHash "$t\i.img").Hash.ToLower())  i.img" | Set-Content "$t\i.img.sha256" -Encoding ASCII
$o = Run @('-Image', "$t\i.img", '-TestFile', "$t\out.bin"); Check 'copy is exact' (($o -match 'OK: DDayOS') -and (Get-FileHash "$t\out.bin").Hash -eq (Get-FileHash "$t\i.img").Hash); if ($o -notmatch 'OK: ') { $o }
Copy-Item "$t\i.img" "$t\d.img"; Copy-Item "$t\i.img.sha256" "$t\d.img.sha256"; $f = [IO.File]::OpenWrite("$t\d.img"); $f.Position = 90MB; $f.WriteByte(1); $f.WriteByte(2); $f.Close()
$o = Run @('-Image', "$t\d.img", '-TestFile', "$t\out2.bin"); $h = New-Object byte[] 520; $f = [IO.File]::OpenRead("$t\out2.bin"); [void]$f.Read($h, 0, 520); $f.Close()
Check 'damaged image refused, target left without a partition table' (($o -match 'does not match its checksum') -and [Text.Encoding]::ASCII.GetString($h, 512, 8) -ne 'EFI PART')
Check 'device path as test file refused' ((Run @('-Image', "$t\i.img", '-TestFile', '\\.\PhysicalDrive99')) -match 'STOPPED')
Check 'no target, no write' ((Run @('-Image', "$t\i.img")) -match 'STOPPED')
Remove-Item -Recurse -Force $t; if ($bad) { "$bad failed"; exit 1 } else { 'ALL PASS' }
