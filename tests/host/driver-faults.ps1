# Graphics driver faults must end on the processor, never in a dead chat. usage: driver-faults.ps1 -Dev FOLDER -Exe ddayos.exe -Fake fake-llama.exe
param([string]$Dev, [string]$Exe, [string]$Fake, [string[]]$Modes = @('crash-detect', 'hang-detect', 'crash-load', 'die-later'))
$ErrorActionPreference = 'Stop'
Get-Process ddayos -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Dev*" } | Stop-Process -Force; Start-Sleep 2
$b = "$Dev\apps\win-x64"; $here = $PSScriptRoot
if (-not (Test-Path "$b\llama-real.exe")) { Move-Item "$b\llama-server.exe" "$b\llama-real.exe" }
Copy-Item $Fake "$b\llama-server.exe" -Force
try {
  foreach ($m in $Modes) {
    Set-Content "$b\mode.txt" $m -Encoding ASCII
    $r = & "$here\start-dev.ps1" -Dev $Dev -Exe $Exe; $u = $r[-1]; "[$m] $($r[0])"
    if ($m -eq 'die-later') { Start-Sleep 25 }
    $body = "$Dev\q.json"; Set-Content $body '{"messages":[{"role":"user","content":"Capital of France? One word."}]}' -Encoding ASCII
    "   chat: " + ((curl.exe -s -m 100 "${u}api/chat" -H 'Content-Type: application/json' -d "@$body") -join ' ')
    $s = (curl.exe -s "${u}api/status" | ConvertFrom-Json).engine.state; "   now: $($s.phase) on $($s.device) $([int]$s.tokens_per_second) tokens/s"
    curl.exe -s "${u}api/quit" -H 'Content-Type: application/json' -d '{}' | Out-Null; Start-Sleep 2
    "   left running: $(@(Get-Process llama-real, llama-server, kiwix-serve, ddayos -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Dev*" }).Count)"
  }
} finally { Copy-Item "$b\llama-real.exe" "$b\llama-server.exe" -Force; Remove-Item "$b\mode.txt" }
