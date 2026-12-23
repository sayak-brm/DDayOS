# The model program is killed in the middle of an answer. The next question must work, on the processor. usage: -Dev FOLDER (already running)
param([string]$Dev)
$u = [regex]::Match((Get-Content "$Dev\out.txt" -Raw), 'http://\S+').Value; $h = 'Content-Type: application/json'
Set-Content "$Dev\long.json" '{"messages":[{"role":"user","content":"Write a very long story about a lighthouse, at least 1500 words."}]}' -Encoding ASCII; Set-Content "$Dev\q.json" '{"messages":[{"role":"user","content":"Capital of France? One word."}]}' -Encoding ASCII
$j = Start-Job { param($u, $f, $h) curl.exe -s -m 60 "${u}api/chat" -H $h -d "@$f" } -ArgumentList $u, "$Dev\long.json", $h
Start-Sleep 4; Get-Process llama-server | Where-Object { $_.Path -like "$Dev*" } | Stop-Process -Force
$a = (Receive-Job $j -Wait) -join ' '; "first answer ended with: " + $a.Substring([math]::Max(0, $a.Length - 170))
"state: $((curl.exe -s "${u}api/status" | ConvertFrom-Json).engine.state.phase)"
"next answer: " + ((curl.exe -s -m 100 "${u}api/chat" -H $h -d "@$Dev\q.json") -join ' ')
$s = (curl.exe -s "${u}api/status" | ConvertFrom-Json).engine.state; "now: $($s.phase) on $($s.device)"
# turning off during loading must end the program at once
$m = (curl.exe -s "${u}api/status" | ConvertFrom-Json).engine.models[0].file; Set-Content "$Dev\m.json" "{`"file`":`"$m`"}" -Encoding ASCII; Set-Content "$Dev\off.json" '{}' -Encoding ASCII
curl.exe -s "${u}api/model" -H $h -d "@$Dev\m.json" | Out-Null; Start-Sleep -Milliseconds 700; curl.exe -s "${u}api/model" -H $h -d "@$Dev\off.json" | Out-Null; Start-Sleep 1
$s = (curl.exe -s "${u}api/status" | ConvertFrom-Json).engine.state; "after off: $($s.phase) '$($s.message)', programs left: $(@(Get-Process llama-server -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Dev*" }).Count)"
