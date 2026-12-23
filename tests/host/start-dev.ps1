# Start a development copy of DDayOS. usage: start-dev.ps1 -Dev FOLDER -Exe ddayos.exe [-More 'cpu']   Prints the address when the model is ready.
param([string]$Dev, [string]$Exe, [string]$More = '', [int]$Seconds = 80)
Get-Process ddayos -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Dev*" } | Stop-Process -Force; Start-Sleep 1
Copy-Item $Exe "$Dev\apps\win-x64\ddayos.exe" -Force
$p = Start-Process "$Dev\apps\win-x64\ddayos.exe" -ArgumentList "nobrowser $More" -NoNewWindow -PassThru -RedirectStandardOutput "$Dev\out.txt" -RedirectStandardError "$Dev\err.txt"
$sw = [Diagnostics.Stopwatch]::StartNew()
do { Start-Sleep 1; $u = [regex]::Match((Get-Content "$Dev\out.txt" -Raw), 'http://\S+').Value; $j = if ($u) { curl.exe -s "${u}api/status" | ConvertFrom-Json } } while (($j.engine.state.phase -in 'loading', 'off', $null -or -not $j.library.url) -and $sw.Elapsed.TotalSeconds -lt $Seconds)
"pid $($p.Id) after $([int]$sw.Elapsed.TotalSeconds) s: $($j.engine.state | ConvertTo-Json -Compress)"; $u
