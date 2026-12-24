# Tests for report.ps1 in Windows PowerShell 5.1, without the stick: a pretend DDayOS folder with small pretend programs. usage: powershell -NoProfile -ExecutionPolicy Bypass -File test_report.ps1 [-Python python.exe]
param([string]$Python = 'python')
$ErrorActionPreference = 'Stop'; $bad = 0; $self = Join-Path $PSScriptRoot 'report.ps1'
function ok($name, $value, $detail = '') { if ($value) { "PASS $name" } else { $script:bad++; "FAIL $name   $detail" } }

$errors = $null; $tokens = $null; $tree = [Management.Automation.Language.Parser]::ParseFile($self, [ref]$tokens, [ref]$errors)
ok "syntax in PowerShell $($PSVersionTable.PSVersion)" ($errors.Count -eq 0) $errors
$used = @($tree.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() } | Where-Object { $_ } | Select-Object -Unique)
$forbidden = @($used | Where-Object { $_ -match '^(Set|Add|New|Remove|Enable|Disable|Clear|Rename|Update)-' -and $_ -notin 'Set-Known', 'New-Object', 'New-Item', 'Remove-Item' }) + @($used | Where-Object { $_ -match '^(reg|sc|netsh|icacls|takeown|schtasks|bcdedit|manage-bde|Start-Process|Invoke-Expression)(\.exe)?$' })
ok 'no command that could change a setting' ($forbidden.Count -eq 0) $forbidden

# a pretend stick
$t = Join-Path ([IO.Path]::GetTempPath()) ('real-pc-test-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)); $s = "$t\stick"; [void](New-Item -ItemType Directory "$s\apps\win-x64", "$s\models", "$s\my-files", "$s\docs", "$t\temp"); $old = $env:TEMP, $env:TMP; $env:TEMP = $env:TMP = "$t\temp"   # own temporary folder: another DDayOS may run on this PC
try {
  Set-Content "$s\START-HERE.html" '<a href="docs/a%20b.html">a</a> <a href="docs/gone.pdf">b</a> <a href="https://example.org/x">c</a> <a href="#top">d</a>' -Encoding ASCII; Set-Content "$s\docs\a b.html" 'x'
  [IO.File]::WriteAllBytes("$s\models\Small-test-Q4.gguf", (New-Object byte[] (6MB))); Set-Content "$s\MODE" 'ok'
  # chat program: says which cards there are, answers questions
  $cs = 'using System;using System.IO;using System.Net;using System.Net.Sockets;using System.Text;class P{static string Arg(string[] a,string n){int i=Array.IndexOf(a,n);return i<0?"":a[i+1];}
  static int Main(string[] a){string mode=File.ReadAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"..\\..\\MODE")).Trim();
  if(Array.IndexOf(a,"--list-devices")>=0){Console.Write("Available devices:\n  Vulkan0: NVIDIA GeForce RTX 3060 (12288 MiB, 11000 MiB free)\n  Vulkan1: Microsoft Basic Render Driver (100 MiB, 100 MiB free)\n");return 0;}
  bool card=Arg(a,"--device")!="none";if(card&&mode=="crash")return 3;var l=new TcpListener(IPAddress.Loopback,int.Parse(Arg(a,"--port")));l.Start();
  while(true){using(var c=l.AcceptTcpClient())using(var s=c.GetStream()){var r=new StreamReader(s,Encoding.ASCII);string first=r.ReadLine();int n=0;string h;while(!string.IsNullOrEmpty(h=r.ReadLine()))if(h.ToLower().StartsWith("content-length:"))n=int.Parse(h.Substring(15));
  if(first==null)continue;if(first.StartsWith("POST")&&n>0){if(h!=null){var b=new char[n];int g=0;while(g<n){int k=r.Read(b,g,n-g);if(k<=0)break;g+=k;}}}
  bool good=first.Contains(Arg(a,"--api-prefix")+"/");string o="{\"choices\":[{\"message\":{\"content\":\""+(card&&mode=="wrong"?"zz":"Paris.")+"\"}}],\"timings\":{\"prompt_n\":380,\"prompt_per_second\":"+(card?"300.04":"21.55")+",\"predicted_n\":48,\"predicted_per_second\":"+(card?"41.26":"6.04")+"}}";
  var x=Encoding.ASCII.GetBytes("HTTP/1.1 "+(good?"200 OK":"404 No")+"\r\nContent-Length: "+o.Length+"\r\nConnection: close\r\n\r\n"+o);s.Write(x,0,x.Length);}}}}'
  Add-Type -TypeDefinition $cs -OutputAssembly "$s\apps\win-x64\llama-server.exe" -OutputType ConsoleApplication
  # DDayOS itself: prints its address like the real one, stops on Enter
  Set-Content "$s\host.py" @'
import http.server, json, sys, threading, os, tempfile, shutil
mode = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "MODE")).read().strip(); tmp = tempfile.mkdtemp(prefix="ddayos-")
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self): b = json.dumps({"engine": {"state": {"phase": "ready", "model": "Small-test", "device": "Processor", "tokens_per_second": 6.04, "message": ""}}, "library": {"url": "http://127.0.0.1:1/"}}).encode(); self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=s.serve_forever, daemon=True).start()
print("\n  DDayOS\n\n  Open: http://127.0.0.1:%d/0123456789abcdef0123456789abcdef/\n\n  Press Enter here" % s.server_port, flush=True)
sys.stdin.readline()
if mode != "messy": shutil.rmtree(tmp)
'@ -Encoding ASCII
  Set-Content "$s\start-windows.cmd" "@echo off`r`n`"$Python`" `"%~dp0host.py`"" -Encoding ASCII

  foreach ($mode in 'ok', 'wrong', 'crash', 'messy') {
    Set-Content "$s\MODE" $mode; Remove-Item "$s\my-files\reports" -Recurse -Force -ErrorAction SilentlyContinue
    $o = powershell.exe -NoProfile -ExecutionPolicy Bypass -File $self -Root $s 2>&1; $code = $LASTEXITCODE; $f = @(Get-ChildItem "$s\my-files\reports" -Filter *.json -ErrorAction SilentlyContinue)
    if ($f.Count -ne 1) { ok "$mode`: a report was written" $false ($o -join "`n"); continue }
    $raw = [IO.File]::ReadAllText($f[0].FullName); $j = $raw | ConvertFrom-Json; $c = @{}; $j.checks | ForEach-Object { $c[$_.id] = $_.result }
    ok "$mode`: finished" ($code -eq 0 -and $j.state -eq 'finished') ($o -join "`n")
    ok "$mode`: DDayOS was started, seen and closed" ($c.win_ddayos -eq 'pass' -and $c.win_library -eq 'pass' -and $c.win_chat -eq 'pass' -and $c.loopback -eq 'pass' -and $c.win_settings_same -eq 'pass') ($j.checks | ConvertTo-Json -Compress)
    ok "$mode`: speeds" ($j.speeds.Count -eq 2 -and $j.speeds[0].on -eq 'processor' -and $j.speeds[0].answer_per_s -eq 6 -and $c.chat_cpu -eq 'pass') ($j.speeds | ConvertTo-Json -Compress)
    ok "$mode`: the card" ($c.chat_card -eq $(if ($mode -in 'wrong', 'crash') { 'fail' } else { 'pass' })) ($j.speeds | ConvertTo-Json -Compress)
    ok "$mode`: leftovers" ($c.clean_stop -eq $(if ($mode -eq 'messy') { 'fail' } else { 'pass' })) ($j.start.left -join ', ')
    if ($mode -eq 'ok') {
      ok 'missing link found, others not' ((@($j.start_page.missing) -join '|') -eq 'docs/gone.pdf') $j.start_page.missing
      $private = @($env:USERNAME, $env:COMPUTERNAME, (Get-CimInstance Win32_BIOS).SerialNumber) + @(Get-CimInstance Win32_DiskDrive | ForEach-Object { "$($_.SerialNumber)".Trim() }) + @(Get-CimInstance Win32_NetworkAdapter | ForEach-Object { $_.MACAddress }) + @('0123456789abcdef0123456789abcdef') | Where-Object { $_ -and $_.Length -ge 4 -and $_ -notmatch 'O\.E\.M|Default|System' }
      $all = $raw + [IO.File]::ReadAllText(($f[0].FullName -replace 'json$', 'txt')); $n = @($private | Where-Object { $all -match ('(?i)(?<![0-9a-z])' + [regex]::Escape($_) + '(?![0-9a-z])') }).Count
      ok "none of this PC's own $(@($private).Count) private values in the report" ($n -eq 0) "$n found"
    }
  }

  # single functions with made-up input
  $env:DDAYOS_REPORT_TEST = '1'; try { . $self -Root $s } finally { Remove-Item Env:DDAYOS_REPORT_TEST }
  $sh = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'report.sh')) -replace "`r", ''; $want = [regex]::Match($sh, '(?s)TEXT = """(.*?)"""').Groups[1].Value; ok 'the fixed text is the same as in report.sh' ($Text -ceq $want)
  ok 'Defender rule: warns' ((Get-UsbRule @('aaaa', 'B2B3F03D-6A65-4F7B-A9C7-1C7EF74A9BA4') @(1, 6)) -eq 'warns'); ok 'Defender rule: not there' ((Get-UsbRule @('aaaa') @(1)) -eq 'not set'); ok 'Defender rule: nothing readable' ((Get-UsbRule $null $null) -eq 'not set')
  Set-Known @('anna.k', 'ANNAS-PC', 'S4EVNX0N123456', 'Default string', $null, '0')
  foreach ($x in 'C:\Users\Someone Else\x', 'on ANNAS-PC', 'by anna.k now', 'S4EVNX0N123456', 'aa:bb:cc:dd:ee:ff', 'S-1-5-21-1-2-3-1001', '{1f0c2b6e-93a4-4a6e-8f7e-aa11bb22cc33}', 'Serial Number: 99X', 'fe80::1', '2001:db8:1:2:3:4:5:6') { ok "hidden: $x" ((Hide-Private $x) -match 'hidden' -and (Hide-Private $x) -notmatch 'Someone|ANNAS|anna|S4EV|aa:bb|1001|1f0c|99X|fe80|2001') (Hide-Private $x) }
  ok 'hidden in free text: 192.168.1.5' ((Hide-Private 'at 192.168.1.5' -Free) -eq 'at [address hidden]')
  [void](New-Item -ItemType Directory "$t\temp\ddayos-aaaa1111", "$t\temp\ddayos-bbbb2222"); Set-Content "$t\temp\ddayos-aaaa1111\lock" ''; $there = @(Get-ChildItem $env:APPDATA, $env:LOCALAPPDATA -Directory | ForEach-Object { $_.Name }); $held = [IO.File]::Open("$t\temp\ddayos-aaaa1111\lock", 'Open', 'ReadWrite', 'None')
  try { Get-ChildItem "$t\temp" -Directory -Filter 'ddayos-*' | Where-Object { $_.Name -notmatch 'aaaa1111|bbbb2222' } | Remove-Item -Recurse; ok 'the folder of another DDayOS that still runs is no leftover, a forgotten one is' (@(Get-Leftover $there) -join '|' -eq 'temporary folder') (@(Get-Leftover $there) -join '|') } finally { $held.Close() }
  foreach ($x in 'NVIDIA GeForce RTX 3090', '32.0.15.9159', 'Microsoft Windows 11 Pro 10.0.26300', '127.0.0.1', 'Default string') { ok "kept: $x" ((Hide-Private $x) -eq $x) (Hide-Private $x) }
} finally { $env:TEMP, $env:TMP = $old; Remove-Item -Recurse -Force $t -ErrorAction SilentlyContinue }
if ($bad) { "$bad FAILED"; exit 1 } else { 'ALL PASS' }
