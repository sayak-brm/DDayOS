# DDayOS report for the stick inside running Windows (Windows PowerShell 5.1, no administrator rights).
#   powershell -NoProfile -ExecutionPolicy Bypass -File F:\my-files\report.ps1
# It starts DDayOS from the stick the normal way, measures it, closes it and looks for anything left behind. About 5 minutes.
# It reads Windows settings and never changes one. If Windows blocks a program, that is a result: it is written down and not worked around.
# It writes a .txt and a .json to my-files\reports. No serial numbers, addresses or names.   -FactsOnly: start nothing.
param([string]$Root = '', [string]$Out = '', [switch]$FactsOnly)
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
if (-not $Root) { $Root = $PSScriptRoot; while ($Root -and -not (Test-Path -LiteralPath (Join-Path $Root 'apps\win-x64'))) { $Root = Split-Path $Root } }
if (-not $Root) { Write-Host '  Put this file into the folder my-files on the DDayOS stick and start it there.'; exit 1 }
$Root = (Resolve-Path -LiteralPath $Root).ProviderPath.TrimEnd('\'); $bin = Join-Path ($Root + '\') 'apps\win-x64'
if (-not $Out) { $Out = Join-Path ($Root + '\') 'my-files\reports' }

# The same text as in report.sh, so that the speeds can be compared.
$Text = @'
Water from a river, a lake or a shallow well can carry germs even when it looks clear. Boiling is the surest way to make it safe. If the water is cloudy, let it
settle first and pour it through a clean cloth, a paper towel or a coffee filter. Then bring it to a full rolling boil for one minute. Above two thousand metres, boil it for three
minutes, because water boils at a lower temperature there. Let it cool by itself and keep it in clean containers with tight covers. Boiled water tastes flat. Pour it from one
container to another a few times, or add a small pinch of salt for each litre. If boiling is not possible, use plain household bleach without scent. Look at the label for the
strength. With six percent bleach, add eight drops to a gallon of clear water, stir, and let it stand for thirty minutes. It should smell slightly of chlorine. If it does not, add
the same amount again and wait another fifteen minutes. Bleach does not remove fuel, salt, heavy metals or other chemicals, and boiling does not remove them either. Do not drink
water that smells of fuel. Store at least four litres for each person and day, half of it for drinking and half for washing and cooking. Hot weather, illness, children and nursing
mothers need more. Write the date on each container and change the water every six months.

A short summary for a family, in plain words:
'@ -replace "`r", ''

function Try-Get([scriptblock]$what, $otherwise = $null) { try { $v = & $what; if ($null -eq $v) { $otherwise } else { $v } } catch { $otherwise } }
function Get-Reg([string]$path, [string]$name) { Try-Get { (Get-ItemProperty -LiteralPath $path -Name $name).$name } }

# ---- privacy: only named fields are collected, and every text goes through this before it is written
$Rules = @(
  @('(?i)\b(?:[0-9a-f]{2}[:-]){5,7}[0-9a-f]{2}\b', '[address hidden]'),
  @('(?i)\{?\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b\}?', '[id hidden]'),
  @('S-1-\d+(?:-\d+){2,}', '[id hidden]'),
  @('(?i)([a-z]:\\Users\\)[^\\"'',;]+', '$1[hidden]'),
  @('(?i)(serial(?:[ _-]?(?:number|no\.?))?\s*[:=#]\s*)\S+', '$1[hidden]'),
  @('(?i)(?<![0-9a-f:.])(?:[0-9a-f]{1,4}:){4,7}[0-9a-f]{1,4}(?![0-9a-f:])', '[address hidden]'),
  @('(?i)(?<![0-9a-z:])(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5})?(?![0-9a-z:])', '[address hidden]'),
  @('[\w.+-]+@[\w-]+(?:\.[\w-]+)+', '[address hidden]'),
  @('/[0-9a-f]{32}\b', '/[hidden]'))
# Version numbers of Windows drivers look like network addresses, so an address is hidden only in free text.
$IPv4 = '\b(?!127\.|0\.0\.0\.0\b)(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b(?!\.\d)'
$script:Known = @()
function Set-Known([string[]]$values) {
  $junk = 'default string', 'to be filled by o.e.m.', 'system serial number', 'none', 'unknown', 'not specified', 'user', 'admin', 'administrator', 'workgroup', 'windows', 'ddayos'
  $script:Known = @($values | Where-Object { $_ } | ForEach-Object { $_.Trim() } | Where-Object { $_.Length -ge 3 -and $junk -notcontains $_.ToLower() -and @($_.ToCharArray() | Select-Object -Unique).Count -gt 1 } | Sort-Object Length -Descending -Unique)
}
function Hide-Private([string]$t, [switch]$Free) {
  foreach ($k in $script:Known) { $t = [regex]::Replace($t, '(?i)(?<![0-9a-z])' + [regex]::Escape($k) + '(?![0-9a-z])', '[hidden]') }
  foreach ($r in $Rules) { $t = [regex]::Replace($t, $r[0], $r[1]) }
  if ($Free) { $t = [regex]::Replace($t, $IPv4, '[address hidden]') }
  $t
}
function Protect-Tree($o) {
  if ($o -is [string]) { return (Hide-Private $o) }
  if ($o -is [Collections.IDictionary]) { $n = [ordered]@{}; foreach ($k in @($o.Keys)) { $n[$k] = Protect-Tree $o[$k] }; return $n }
  if ($o -is [Collections.IEnumerable]) { $l = New-Object Collections.ArrayList; foreach ($x in $o) { [void]$l.Add((Protect-Tree $x)) }; return , $l.ToArray() }
  $o
}
function Get-KnownPrivate {
  $v = @($env:USERNAME, $env:COMPUTERNAME, $env:USERDOMAIN, $env:USERDNSDOMAIN)
  $v += Try-Get { (Get-CimInstance Win32_BIOS).SerialNumber }; $v += Try-Get { (Get-CimInstance Win32_BaseBoard).SerialNumber }; $v += Try-Get { (Get-CimInstance Win32_ComputerSystemProduct).UUID }
  $v += Try-Get { (Get-CimInstance Win32_ComputerSystem).PrimaryOwnerName }; $v += Try-Get { @(Get-CimInstance Win32_DiskDrive | ForEach-Object { $_.SerialNumber }) }; $v += Try-Get { @(Get-CimInstance Win32_NetworkAdapter | ForEach-Object { $_.MACAddress }) }
  @($v)
}

# ---- what Windows allows. Reading only
$UsbRule = 'b2b3f03d-6a65-4f7b-a9c7-1c7ef74a9ba4'
$AsrWords = @{ 0 = 'off'; 1 = 'blocks'; 2 = 'only logs'; 5 = 'not set'; 6 = 'warns' }
function Get-UsbRule($ids, $actions) {
  $ids = @($ids); $actions = @($actions)
  for ($i = 0; $i -lt $ids.Count; $i++) { if ("$($ids[$i])" -eq $UsbRule) { $n = [int]$actions[$i]; if ($AsrWords.ContainsKey($n)) { return $AsrWords[$n] } else { return "state $n" } } }
  'not set'
}
function Get-Walls {
  $w = [ordered]@{}
  $mp = Try-Get { Get-MpPreference }
  $w.defender_usb_rule = if ($mp) { Get-UsbRule $mp.AttackSurfaceReductionRules_Ids $mp.AttackSurfaceReductionRules_Actions } else { 'cannot be read' }
  $pol = Get-Reg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\ASR\Rules' $UsbRule
  if ($null -ne $pol) { $w.defender_usb_rule_by_policy = Get-UsbRule @($UsbRule) @($pol) }
  $cfa = $null; if ($mp) { $cfa = @{ '0' = 'off'; '1' = 'on'; '2' = 'only logs'; '3' = 'on for disk sectors only'; '4' = 'only logs disk sectors' }["$([int]$mp.EnableControlledFolderAccess)"] }
  $w.controlled_folder_access = if ($cfa) { $cfa } else { 'cannot be read' }
  $s = Get-Reg 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' 'VerifiedAndReputablePolicyState'
  $w.smart_app_control = if ($null -eq $s) { 'not there' } else { @('off', 'on', 'watching')[[int]$s] }
  $p = Get-Reg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' 'EnableSmartScreen'; $u = Get-Reg 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer' 'SmartScreenEnabled'
  $w.smartscreen = if ($null -ne $p) { "by policy: $p" } elseif ($u) { "$u" } else { 'standard' }
  $w.script_policy = @(Get-ExecutionPolicy -List | Where-Object { $_.ExecutionPolicy -ne 'Undefined' -and $_.Scope -ne 'Process' } | ForEach-Object { "$($_.Scope): $($_.ExecutionPolicy)" }) -join ', '
  if (-not $w.script_policy) { $w.script_policy = 'standard' }
  $w.powershell_language = "$($ExecutionContext.SessionState.LanguageMode)"
  $w.usb_programs_denied_by_policy = [bool](@(Try-Get { Get-ChildItem 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\RemovableStorageDevices' | ForEach-Object { $_.GetValue('Deny_Execute') } } @()) -contains 1)
  $al = Try-Get { [xml](Get-AppLockerPolicy -Effective -Xml) }
  $w.applocker_programs = if ($al) { $e = $al.AppLockerPolicy.RuleCollection | Where-Object { $_.Type -eq 'Exe' }; if ($e -and $e.EnforcementMode) { "$($e.EnforcementMode)" } else { 'not set' } } else { 'cannot be read' }
  $w
}
function Find-MissingLink([string]$page) {
  $t = [IO.File]::ReadAllText($page); $dir = Split-Path $page
  @([regex]::Matches($t, '(?:href|src)="([^"#]+)') | ForEach-Object { [Uri]::UnescapeDataString($_.Groups[1].Value) } | Where-Object { $_ -notmatch '^[a-z]+:' } | Select-Object -Unique | Where-Object { -not (Test-Path -LiteralPath (Join-Path $dir $_)) })
}
function Read-Devices([string]$t) {   # llama-server --list-devices, the same rules as host/src/engine.rs
  @([regex]::Matches($t, '(?m)^  (\S+): (.+) \((\d+) MiB, (\d+) MiB free\)') | Where-Object { $_.Groups[1].Value -notmatch '^(CPU|BLAS)' -and $_.Groups[2].Value -notmatch 'llvmpipe|swiftshader|basic render' } |
    ForEach-Object { [ordered]@{ id = $_.Groups[1].Value; name = $_.Groups[2].Value; total_mib = [int]$_.Groups[3].Value; free_mib = [int]$_.Groups[4].Value; nvidia = $_.Groups[2].Value -match 'nvidia|geforce|quadro|tesla' } })
}
function Measure-Read([string]$path, [int]$seconds) {   # past the Windows cache
  $b = New-Object byte[] (4MB); $n = 0L; $f = New-Object IO.FileStream ($path, 'Open', 'Read', 'Read', 4096, [IO.FileOptions]0x20000000)
  try { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds -and $n -lt 1GB) { $k = $f.Read($b, 0, $b.Length); if ($k -le 0) { break }; $n += $k }; $s = $w.Elapsed.TotalSeconds } finally { $f.Close() }
  [ordered]@{ mb_per_s = [int]($n / 1e6 / $s); read_mib = [int]($n / 1MB); how = 'direct' }
}

# ---- programs
function Get-Family([int]$id) {   # a program we started and everything it started
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CreationDate); $ids = @($id); do { $n = $ids.Count; $ids = @($ids + @($all | Where-Object { $ids -contains $_.ParentProcessId } | ForEach-Object { [int]$_.ProcessId }) | Select-Object -Unique) } while ($ids.Count -gt $n)
  @($all | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [pscustomobject]@{ Id = [int]$_.ProcessId; Name = $_.Name; Started = $_.CreationDate } })
}
function Stop-Mine($family) { foreach ($p in $family) { $q = Get-Process -Id $p.Id -ErrorAction SilentlyContinue; if ($q -and "$($q.ProcessName).exe" -eq $p.Name -and [math]::Abs(($q.StartTime - $p.Started).TotalSeconds) -lt 2) { try { $q.Kill() } catch { } } } }
function Invoke-Local([string]$url, $body, [int]$seconds) {
  $r = [Net.WebRequest]::Create($url); $r.Proxy = $null; $r.Timeout = $seconds * 1000; $r.ReadWriteTimeout = $seconds * 1000
  if ($null -ne $body) { $d = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json $body -Depth 6 -Compress)); $r.Method = 'POST'; $r.ContentType = 'application/json'; $r.ContentLength = $d.Length; $s = $r.GetRequestStream(); $s.Write($d, 0, $d.Length); $s.Close() }
  $a = $r.GetResponse(); try { (New-Object IO.StreamReader ($a.GetResponseStream(), [Text.Encoding]::UTF8)).ReadToEnd() } finally { $a.Close() }
}
function Get-FreeMiB { [int]((Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory).FreePhysicalMemory / 1024) }
function Test-InUse([string]$p) { if (-not (Test-Path -LiteralPath $p)) { return $false }; try { $f = New-Object IO.FileStream ($p, 'Open', 'ReadWrite', 'None'); $f.Close(); $false } catch { $true } }   # another DDayOS that still runs holds this file
function Get-Leftover([string[]]$before) {
  $l = @(Get-ChildItem -LiteralPath ([IO.Path]::GetTempPath()) -Directory -Filter 'ddayos-*' -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Name -and -not (Test-InUse (Join-Path $_.FullName 'lock')) } | ForEach-Object { 'temporary folder' })
  foreach ($d in $env:APPDATA, $env:LOCALAPPDATA) { $l += @(Get-ChildItem -LiteralPath $d -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(ddayos|llama|kiwix|ggml)' -and $before -notcontains $_.Name } | ForEach-Object { "folder $($_.Name) in the user profile" }) }
  @($l)
}
# In the same window, so that closing the window also ends the program.
function Start-Quiet([string]$exe, [string]$arguments, [string]$dir, [string]$log) {
  $i = New-Object Diagnostics.ProcessStartInfo; $i.FileName = $env:ComSpec; $i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.WorkingDirectory = $dir
  $i.Arguments = "/d /s /c `"`"$exe`" $arguments > `"$log`" 2>&1`""; [Diagnostics.Process]::Start($i)
}
function Read-Log([string]$p) { Try-Get { $f = New-Object IO.FileStream ($p, 'Open', 'Read', 'ReadWrite'); try { (New-Object IO.StreamReader ($f, [Text.Encoding]::UTF8)).ReadToEnd() } finally { $f.Close() } } '' }

function Measure-Model([string]$model, [string]$device, [string]$tmp) {
  $r = [ordered]@{ model = Split-Path $model -Leaf; result = 'ok' }; $l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $l.Start(); $port = $l.LocalEndpoint.Port; $l.Stop()
  $key = [Guid]::NewGuid().ToString('N'); $base = "http://127.0.0.1:$port/$key"; $w = [Diagnostics.Stopwatch]::StartNew(); $log = Join-Path $tmp 'server.log'; $least = Get-FreeMiB
  $p = Start-Quiet "$bin\llama-server.exe" "-m `"$model`" --host 127.0.0.1 --port $port --api-prefix /$key --cors-origins localhost --no-ui --offline --no-slots -np 1 -c 8192 --cache-ram 0 --load-mode none --reasoning off --device $device" $bin $log
  try {
    $ready = $false; while (-not $ready -and $w.Elapsed.TotalSeconds -lt 300) { if ($p.HasExited) { $r.result = 'the chat program ended while loading, or was blocked'; return $r }; $ready = Try-Get { [void](Invoke-Local "$base/health" $null 2); $true } $false; $least = [math]::Min($least, (Get-FreeMiB)); if (-not $ready) { Start-Sleep -Milliseconds 400 } }
    if (-not $ready) { $r.result = 'loading took too long'; return $r }
    $r.load_s = [math]::Round($w.Elapsed.TotalSeconds, 1)
    try {
      $a = Invoke-Local "$base/v1/chat/completions" @{ messages = @(@{ role = 'user'; content = 'Capital of France? One word.' }); max_tokens = 24; temperature = 0 } 120 | ConvertFrom-Json; $r.right_answer = [bool]($a.choices[0].message.content -match 'paris')
      $t = (Invoke-Local "$base/completion" @{ prompt = $Text; n_predict = 48; ignore_eos = $true; cache_prompt = $false; temperature = 0 } 240 | ConvertFrom-Json).timings
      $r.reading_tokens = $t.prompt_n; $r.reading_per_s = [math]::Round($t.prompt_per_second, 1); $r.answer_tokens = $t.predicted_n; $r.answer_per_s = [math]::Round($t.predicted_per_second, 1)
    } catch { $r.result = if ($p.HasExited) { 'the chat program ended while answering' } else { 'no answer in time' } }
    $r.least_free_mib = [math]::Min($least, (Get-FreeMiB)); $r
  } finally { Stop-Mine (Get-Family $p.Id); [void]$p.WaitForExit(5000) }
}

# ---- pass or fail, the same shape as report.sh
function Get-Checks($R) {
  $c = New-Object Collections.ArrayList
  function add($id, $text, $ok, $detail = '') { $v = if ($null -eq $ok) { 'unknown' } elseif ($ok) { 'pass' } else { 'fail' }; [void]$c.Add([ordered]@{ id = $id; text = $text; result = $v; detail = "$detail" }) }
  add 'win_no_admin' 'Tested on an account without administrator rights' $(if ($R.computer.administrator_account) { $null } else { $true })
  add 'win_page' 'START-HERE.html is there and its links work' ($R.start_page.there -and $R.start_page.missing.Count -eq 0) ($R.start_page.missing -join ', ')
  if ($R.stick_read) { add 'stick_speed' 'The stick reads at least 100 MB/s' ($R.stick_read.mb_per_s -ge 100) "$($R.stick_read.mb_per_s) MB/s" }
  $s = $R.start
  if ($s) {
    add 'win_ddayos' 'start-windows.cmd starts the main DDayOS program' $s.main_program $s.said
    add 'win_library' 'The library works' $s.library; add 'win_chat' 'The chat is ready' $s.chat "$($s.model) on $($s.device), $($s.tokens_per_second) tokens/s"
    add 'loopback' 'No program can be reached from other computers' $(if ($s.listening -eq 0) { $null } else { $s.reachable_ports.Count -eq 0 }) ($s.reachable_ports -join ', ')
    add 'clean_stop' 'Closing DDayOS leaves nothing behind' ($s.left.Count -eq 0) ($s.left -join ', ')
    add 'win_settings_same' 'No Windows setting was changed' $s.settings_same
  }
  $sp = @($R.speeds); $cpu = @($sp | Where-Object { $_.on -eq 'processor' }); $card = @($sp | Where-Object { $_.on -ne 'processor' })
  if ($cpu.Count) { add 'chat_cpu' 'The chat works on the processor' ($cpu[0].result -eq 'ok' -and $cpu[0].right_answer) $(if ($cpu[0].result -eq 'ok') { "$($cpu[0].answer_per_s) tokens/s" } else { $cpu[0].result }) }
  if ($card.Count) { add 'chat_card' 'The chat works on the graphics card' (@($card | Where-Object { $_.result -ne 'ok' -or -not $_.right_answer }).Count -eq 0) (@($card | ForEach-Object { "$($_.on): " + $(if ($_.result -eq 'ok') { "$($_.answer_per_s) tokens/s" } else { $_.result }) }) -join '; ') }
  , $c.ToArray()
}
function Format-Report($R) {
  $m = @{ pass = 'ok'; fail = 'PROBLEM'; unknown = '?' }; $c = $R.computer
  $l = @("DDayOS report, inside Windows: $($c.maker) $($c.model)", "Made $($R.made). State: $($R.state)", ''); foreach ($x in $R.checks) { $l += ('  {0,-7}  {1}' -f $m[$x.result], $x.text) + $(if ($x.detail) { ": $($x.detail)" }) }
  $l += '', 'PC', "  $($c.windows)", "  Processor: $($c.cpu.name), $($c.cpu.cores) cores", ('  Memory: {0:N1} GiB, {1:N1} free at the start' -f ($c.memory.total_mib / 1024), ($c.memory.available_mib / 1024)); foreach ($g in $c.graphics) { $l += "  Graphics: $($g.name), driver $($g.driver_version)" }
  $l += "  Power: $(if ($c.on_mains) { 'mains' } else { 'battery (this makes a PC slower)' }), processor already $($c.busy_percent)% busy", '', 'What Windows allows (only read, never changed)'; foreach ($k in $R.walls.Keys) { $l += "  $($k -replace '_', ' '): $($R.walls[$k])" }
  $l += '', 'Programs on the stick'; foreach ($p in $R.programs) { $l += "  $($p.name): $($p.signature)" }
  if (@($R.speeds).Count) { $l += '', 'Speeds with the fixed text (tokens per second)'; foreach ($x in $R.speeds) { $l += '  {0,-44} {1}' -f $x.on, $(if ($x.result -eq 'ok') { "reads $($x.reading_per_s), answers $($x.answer_per_s), loaded in $($x.load_s) s" + $(if (-not $x.right_answer) { '. WRONG ANSWER' }) } else { $x.result }) } }
  if ($R.notes.Count) { $l += '', 'Notes'; foreach ($n in $R.notes) { $l += "  $n" } }
  ($l -join "`n") + "`n"
}
function Save-Report([string]$state) {
  $R.state = $state; $R.checks = Get-Checks $R; $safe = Protect-Tree $R; $utf8 = New-Object Text.UTF8Encoding $false
  [IO.File]::WriteAllText("$file.json", (ConvertTo-Json $safe -Depth 8) + "`n", $utf8); [IO.File]::WriteAllText("$file.txt", (Format-Report $safe), $utf8)
}

function Get-Facts {
  $cs = Get-CimInstance Win32_ComputerSystem; $os = Get-CimInstance Win32_OperatingSystem; $cpu = @(Get-CimInstance Win32_Processor)[0]; $bat = Try-Get { @(Get-CimInstance Win32_Battery) } @()
  $id = [Security.Principal.WindowsIdentity]::GetCurrent(); $groups = @($id.Groups | ForEach-Object { $_.Value })
  $admin = ($groups -contains 'S-1-5-32-544') -or [bool]($id.Claims | Where-Object { $_.Value -eq 'S-1-5-32-544' })   # also when the rights are switched off until asked for
  $R.computer = [ordered]@{ maker = $cs.Manufacturer; model = $cs.Model; version = "$(Try-Get { (Get-CimInstance Win32_ComputerSystemProduct).Version })"; windows = "$($os.Caption) $($os.Version)"; virtual_machine = $(if ($cs.Model -match 'Virtual|VMware|KVM|QEMU') { $cs.Model } else { $null }); administrator_account = $admin
    cpu = [ordered]@{ name = $cpu.Name.Trim(); cores = $cpu.NumberOfCores; threads = $cpu.NumberOfLogicalProcessors }; memory = [ordered]@{ total_mib = [int]($cs.TotalPhysicalMemory / 1MB); available_mib = Get-FreeMiB; modules = @(Try-Get { @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object { [ordered]@{ mib = [int]($_.Capacity / 1MB); speed = "$($_.ConfiguredClockSpeed) MT/s" } }) } @()) }
    graphics = @(Get-CimInstance Win32_VideoController | ForEach-Object { [ordered]@{ name = $_.Name; driver_version = $_.DriverVersion } }); on_mains = ($bat.Count -eq 0 -or @($bat | Where-Object { $_.BatteryStatus -eq 1 }).Count -eq 0); busy_percent = [int]$cpu.LoadPercentage }
  $drive = Try-Get { New-Object IO.DriveInfo ($Root.Substring(0, 1)) }; $R.stick = [ordered]@{ file_system = "$(Try-Get { $drive.DriveFormat })"; kind = "$(Try-Get { $drive.DriveType })"; free_gib = Try-Get { [math]::Round($drive.AvailableFreeSpace / 1GB, 1) } }
  $page = Join-Path ($Root + '\') 'START-HERE.html'; $there = Test-Path -LiteralPath $page; $R.start_page = [ordered]@{ there = $there; missing = @(if ($there) { Find-MissingLink $page }) }
  $R.programs = @('ddayos.exe', 'kiwix-serve.exe', 'llama-server.exe' | ForEach-Object { $p = Join-Path $bin $_; [ordered]@{ name = $_; signature = $(if (Test-Path -LiteralPath $p) { "$(Try-Get { (Get-AuthenticodeSignature -LiteralPath $p).Status } 'cannot be read')" } else { 'missing' }) } })
  $R.walls = Get-Walls
}

function Test-Start([string]$tmp) {
  $s = [ordered]@{ main_program = $false; library = $false; chat = $false; model = ''; device = ''; tokens_per_second = $null; ready_s = $null; listening = 0; reachable_ports = @(); left = @(); settings_same = $null; said = '' }; $R.start = $s
  $before = @(Get-ChildItem -LiteralPath ([IO.Path]::GetTempPath()), $env:APPDATA, $env:LOCALAPPDATA -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
  $log = Join-Path $tmp 'start.log'; $w = [Diagnostics.Stopwatch]::StartNew(); $since = Get-Date
  $p = Start-Quiet (Join-Path ($Root + '\') 'start-windows.cmd') 'nobrowser' $Root $log; $family = @()
  try {
    while ($w.Elapsed.TotalSeconds -lt 600 -and -not $p.HasExited) {
      Start-Sleep 1; $t = Read-Log $log; $u = [regex]::Match($t, 'Open: (http://127\.0\.0\.1:\S+)').Groups[1].Value
      if ($u) {
        $s.main_program = $true; $j = Try-Get { Invoke-Local "${u}api/status" $null 5 | ConvertFrom-Json }; if (-not $j) { continue }
        $e = $j.engine.state; $s.library = [bool]$j.library.url; $s.model = "$($e.model)"; $s.device = "$($e.device)"; $s.chat = $e.phase -eq 'ready'; if ($s.chat) { $s.tokens_per_second = [math]::Round($e.tokens_per_second, 1) }
        if ($e.phase -in 'failed', 'off' -and $e.message) { $s.said = "$($e.message)" }
        if ($s.library -and ($s.chat -or $e.phase -eq 'failed' -or ($e.phase -eq 'off' -and $w.Elapsed.TotalSeconds -gt 60))) { break }
      } elseif ($t -match 'Press Enter here') {   # the simple version, when Windows blocks the main program
        $s.library = $t -match 'Documents:  http'; $s.chat = $t -match 'Chat:       http'; $s.device = [regex]::Match($t, 'loading \S+ on (the [a-z ]+)').Groups[1].Value; break }
    }
    $s.ready_s = [int]$w.Elapsed.TotalSeconds; $t = Read-Log $log
    if ($t -match 'did not allow the main DDayOS program') { $s.said = 'Windows blocked ddayos.exe, or it is missing. The simple version started instead' }; if ($t -match 'did not allow it to start') { $s.said += '. Windows blocked the chat program' }
    $family = Get-Family $p.Id; $ids = @($family | ForEach-Object { $_.Id }); $ports = @(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $ids -contains $_.OwningProcess })
    $s.listening = $ports.Count; $s.reachable_ports = @($ports | Where-Object { $_.LocalAddress -notmatch '^(127\.|::1$)' } | ForEach-Object { $_.LocalPort } | Select-Object -Unique)
    $s.programs = @($family | ForEach-Object { $_.Name } | Where-Object { $_ -match 'ddayos|kiwix|llama' } | Sort-Object -Unique)
  } finally {
    try { 1..3 | ForEach-Object { $p.StandardInput.WriteLine('') }; $p.StandardInput.Close() } catch { }   # Enter, as a person would do
    [void]$p.WaitForExit(20000); Start-Sleep 2
    $s.left = @($family | Where-Object { $_.Name -match 'ddayos|kiwix|llama' } | Where-Object { Get-Process -Id $_.Id -ErrorAction SilentlyContinue } | ForEach-Object { "$($_.Name) still runs" }) + @(Get-Leftover $before)
    Stop-Mine $family
  }
  $ev = Try-Get { @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; Id = 1121, 1122; StartTime = $since } -ErrorAction Stop) } @()
  $R.defender_events = @($ev | ForEach-Object { "event $($_.Id): " + [regex]::Match($_.Message, '(ddayos|llama-server|kiwix-serve)\.exe').Value } | Select-Object -Unique)
  $s.settings_same = (ConvertTo-Json (Get-Walls)) -eq (ConvertTo-Json $R.walls)
}

if ($env:DDAYOS_REPORT_TEST) { return }   # the tests load the functions only

Write-Host "`n  DDayOS report, inside Windows. It changes no setting and installs nothing.`n"
[void](New-Item -ItemType Directory -Force $Out)
Set-Known (Get-KnownPrivate)
$R = [ordered]@{ format = 1; system = 'windows'; made = (Get-Date).ToString('yyyy-MM-dd HH:mm'); mode = $(if ($FactsOnly) { 'facts' } else { 'quick' }); state = ''; checks = @(); speeds = @(); notes = @() }
$name = (Hide-Private "$((Get-CimInstance Win32_ComputerSystem).Model)") -replace '[^A-Za-z0-9]+', '-'; $file = Join-Path $Out ("windows-{0}-{1}" -f (Get-Date).ToString('yyyyMMdd-HHmmss'), $name.Trim('-').Substring(0, [math]::Min(24, $name.Trim('-').Length)))
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('dday-report-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)); [void](New-Item -ItemType Directory $tmp)
try {
  Write-Host '  1. This PC, and what Windows allows'; Get-Facts; Save-Report 'the PC is described, nothing was started'
  if (Get-Process ddayos, llama-server, kiwix-serve -ErrorAction SilentlyContinue) { $R.notes += 'DDayOS was already running. Close it and start the report again for clean numbers.' }
  $models = @(Get-ChildItem -LiteralPath (Join-Path ($Root + '\') 'models') -Filter *.gguf | Sort-Object Length)
  if (-not $FactsOnly) {
    if ($models.Count) { Write-Host '  2. The stick'; try { $R.stick_read = Measure-Read $models[-1].FullName 8 } catch { $R.notes += 'The speed of the stick could not be measured.' } }
    Write-Host '  3. DDayOS itself. This can take some minutes'; Test-Start $tmp; Save-Report 'DDayOS was started and closed, speeds not yet'
    if ($models.Count) {
      Write-Host '  4. Speeds'; $list = Join-Path $tmp 'devices.log'; $d = Start-Quiet "$bin\llama-server.exe" '--list-devices' $bin $list; if (-not $d.WaitForExit(15000)) { Stop-Mine (Get-Family $d.Id); $R.notes += 'Looking for graphics cards took too long.' }
      foreach ($g in @([ordered]@{ id = 'none'; name = 'processor'; nvidia = $false }) + @(Read-Devices (Read-Log $list))) {
        Write-Host "     $($g.name)"
        $free = Get-FreeMiB; $need = $models[0].Length / 1MB + 2100
        $x = if ($free -lt $need) { [ordered]@{ model = $models[0].Name; result = "skipped: $free MiB free, $([int]$need) needed" } } else { Measure-Model $models[0].FullName $g.id $tmp }
        $n = [ordered]@{ on = $g.name; nvidia = $g.nvidia }; foreach ($k in $x.Keys) { $n[$k] = $x[$k] }; $R.speeds += $n; Save-Report 'measuring speeds' }
    }
  }
  Save-Report 'finished'
  Write-Host ''; Write-Host ([IO.File]::ReadAllText("$file.txt")); Write-Host "  Finished. The report is here:`n    $file.txt and .json`n  Eject the stick before you pull it out."
} finally { Remove-Item -Recurse -Force -LiteralPath $tmp -ErrorAction SilentlyContinue }
