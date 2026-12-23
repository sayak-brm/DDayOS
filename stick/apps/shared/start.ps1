# Windows launcher (Windows PowerShell 5.1). Started by start-windows.cmd.
# Listens on 127.0.0.1 only, stops only the two programs it started, keeps logs in a temporary folder it removes.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$bin  = Join-Path $root 'apps\win-x64'
$docsOnly = $args -contains 'docs'; $cpuOnly = $args -contains 'cpu'; $noBrowser = $args -contains 'nobrowser'
# Logs left by a session whose window was closed with the X (files still in use by another session stay).
Get-ChildItem ([IO.Path]::GetTempPath()) -Directory -Filter 'ddayos-????????' | Where-Object { $_.LastWriteTime -lt (Get-Date).AddMinutes(-1) } |
  ForEach-Object { Remove-Item -Recurse -Force $_.FullName -ErrorAction SilentlyContinue }
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('ddayos-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
[void](New-Item -ItemType Directory $tmp)
$procs = @()

function Get-FreePort([int]$want) {
  foreach ($p in @($want, 0)) {
    try { $l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, $p); $l.ExclusiveAddressUse = $true
          $l.Start(); $n = $l.LocalEndpoint.Port; $l.Stop(); return $n } catch { }
  }
  throw 'No free network port on this PC.'
}
function Start-Tool([string]$exe, [string]$arguments, [string]$dir, [string]$log) {
  $p = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $dir -NoNewWindow -PassThru `
    -RedirectStandardOutput "$tmp\$log.out" -RedirectStandardError "$tmp\$log.err"
  [void]$p.Handle   # keeps the exit code readable
  return $p
}
function Wait-Url([string]$url, $p, [int]$seconds) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if ($p.HasExited) { return $false }
    try { $r = [Net.WebRequest]::Create($url); $r.Proxy = $null; $r.Timeout = 2000; $r.GetResponse().Close(); return $true }
    catch { Start-Sleep -Milliseconds 300 }
  }
  return $false
}
function Stop-Tool($p) { if ($p -and -not $p.HasExited) { try { $p.Kill(); [void]$p.WaitForExit(5000) } catch { } } }
function Show-Log([string]$log) { Get-Content "$tmp\$log.err" -Tail 6 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "    $_" } }

try {
  Write-Host "`n  DDayOS: documents and chat, on this PC only`n"

  # ---- documents
  if (Test-Path (Join-Path $root 'docs\zim\*.zim')) {
    Write-Host "  Opening the documents. From a slow disk this can take minutes."
    $port = Get-FreePort 8790
    $k = Start-Tool "$bin\kiwix-serve.exe" "--address 127.0.0.1 --port $port --attachToProcess $PID --blockexternal --skipInvalid zim" (Join-Path $root 'docs') 'docs'
    $procs += $k
    if (Wait-Url "http://127.0.0.1:$port/" $k 600) {
      Write-Host "  Documents:  http://127.0.0.1:$port/"
      if (-not $noBrowser) { Start-Process "http://127.0.0.1:$port/" }
    } else { Write-Host '  The document library did not start. Open START-HERE.html for the plain documents.'; Show-Log 'docs' }
  } else { Write-Host '  No document library found in docs\zim.' }

  # ---- chat
  $model = Get-ChildItem (Join-Path $root 'models') -Filter *.gguf -ErrorAction SilentlyContinue | Sort-Object Length | Select-Object -First 1
  $ram = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB
  if (-not $docsOnly -and $model -and $ram -lt 7) {
    Write-Host ('  This PC has {0:N1} GB of memory. The chat may be very slow or make the PC unresponsive.' -f $ram)
    $docsOnly = (Read-Host '  Start the chat anyway? [y/N]') -notmatch '^[yY]'
  }
  $blocked = $null
  if (-not $docsOnly -and $model) {
    # Windows can refuse unsigned programs from a USB stick. Say so and keep the documents running. Do not work around it.
    try { $v = Start-Tool "$bin\llama-server.exe" '--version' $bin 'version'; if (-not $v.WaitForExit(20000)) { Stop-Tool $v } }
    catch { $blocked = $_.Exception.Message }
  }
  if ($blocked) {
    Write-Host "  Chat: Windows did not allow it to start. ($blocked)"
    Write-Host '  Windows security may block unsigned programs that run from a USB stick. The documents still work.'
    Write-Host '  If Windows shows a notification with Unblock, and this is your PC and you trust this stick, choose it and start again.'
    Write-Host '  On a company PC, ask the people who manage it.'
  }
  elseif (-not $docsOnly -and $model) {
    # A graphics driver can crash or hang, so it is tried first in a separate process.
    if (-not $cpuOnly) {
      $d = Start-Tool "$bin\llama-server.exe" '--list-devices' $bin 'gpu'
      if (-not $d.WaitForExit(10000)) { Stop-Tool $d; $cpuOnly = $true }
      elseif ($d.ExitCode -ne 0 -or -not (Select-String -Path "$tmp\gpu.*" -Pattern '^\s+Vulkan\d+:' -Quiet)) { $cpuOnly = $true }
    }
    $port = Get-FreePort 8791
    # Random address path per session: other web pages and users cannot guess it.
    $b = New-Object byte[] 16; $rng = [Security.Cryptography.RandomNumberGenerator]::Create(); $rng.GetBytes($b)
    $secret = ($b | ForEach-Object { $_.ToString('x2') }) -join ''
    $base = "http://127.0.0.1:$port/$secret"
    $common = "-m `"$($model.FullName)`" --host 127.0.0.1 --port $port --api-prefix /$secret --cors-origins localhost " +
              "--offline --no-slots -np 1 -c 8192 --cache-ram 512 --load-mode none --reasoning off"
    $modes = @(); if (-not $cpuOnly) { $modes += '' }; $modes += '--device none'
    foreach ($m in $modes) {
      $where = if ($m) { 'the processor' } else { 'the graphics card' }
      Write-Host "  Chat: loading $($model.BaseName) on $where. From a USB stick this can take minutes."
      $s = Start-Tool "$bin\llama-server.exe" "$common $m" $bin 'chat'
      $procs += $s
      if (Wait-Url "$base/health" $s 900) {
        Write-Host "  Chat:       $base/"
        Write-Host '  The chat model can be wrong. Check medical and safety answers in the documents.'
        if (-not $noBrowser) { Start-Process "$base/" }
        break
      }
      Write-Host "  The chat did not start on $where."; Show-Log 'chat'; Stop-Tool $s
    }
  }

  if (-not ($procs | Where-Object { -not $_.HasExited })) { exit 1 }
  Write-Host "`n  Keep this window open. Press Enter here, or close it, to stop everything.`n"
  [void](Read-Host)
}
finally {
  foreach ($p in $procs) { Stop-Tool $p }
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
