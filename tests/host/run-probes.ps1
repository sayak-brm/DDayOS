# usage: run-probes.ps1 -Dev FOLDER -Exe ddayos.exe -Python python.exe   Starts a development copy without a model and runs the sandbox probes.
param([string]$Dev, [string]$Exe, [string]$Python)
$env:PYTHONUTF8 = '1'; Set-Content "$Dev\secret.txt" 'SECRET-MARKER-42'
$r = & "$PSScriptRoot\start-dev.ps1" -Dev $Dev -Exe $Exe; $r[0]
& $Python "$PSScriptRoot\sandbox_probes.py" $r[-1] "$Dev\apps\win-x64\ddayos.exe" "$Dev\secret.txt" 2>&1
