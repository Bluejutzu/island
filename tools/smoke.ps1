# Runs the island on a real desktop, checks what Wine can't show, and takes pictures.
# On your own PC, quit the island first, and use PowerShell 7: tools\smoke.ps1 -Program target\release\island.exe
# Build the pretend music player and what knows the settings first: cargo build --release --examples
param(
  [string]$Program = "target\release\island.exe",
  [string]$Command = "target\release\island-command.exe",
  [string]$Player = "target\release\examples\fake_player.exe",
  [string]$Places = "target\release\examples\places.exe",
  [string]$Pictures = "pictures",
  # only this one; the build tries all of them at once, each on a machine of its own
  [ValidateSet("", "first", "music", "settings", "keys", "chats", "more", "crash")][string]$Part = ""
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, System.Security
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("kernel32.dll")] static extern IntPtr CreateRemoteThread(IntPtr process, IntPtr how, IntPtr stack, IntPtr start, IntPtr with, uint flags, IntPtr id);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibrary(string name);
  [DllImport("kernel32.dll", CharSet = CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr library, string name);
  // ends it the way Windows does when its memory got mixed up
  public static void Crash(IntPtr process) { CreateRemoteThread(process, IntPtr.Zero, IntPtr.Zero, GetProcAddress(LoadLibrary("ntdll.dll"), "RtlRaiseStatus"), (IntPtr)unchecked((int)0xC0000374), 0, IntPtr.Zero); }
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  public static void Wheel(int by) { mouse_event(0x800, 0, 0, unchecked((uint)(by * 120)), UIntPtr.Zero); }
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, int[] r);
  public static int Wide() { var r = new int[4]; GetClientRect(GetForegroundWindow(), r); return r[2]; }
  public static int High() { var r = new int[4]; GetClientRect(GetForegroundWindow(), r); return r[3]; }
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
  public static int Seen(int[] of) { int n = 0; if (of == null) return n; EnumWindows((h, p) => { uint id; GetWindowThreadProcessId(h, out id); if (IsWindowVisible(h) && Array.IndexOf(of, (int)id) >= 0) n++; return true; }, IntPtr.Zero); return n; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  public static string All(int[] of) { if (of == null) return "none"; var all = new StringBuilder(); EnumWindows((h, p) => { uint id; GetWindowThreadProcessId(h, out id); if (Array.IndexOf(of, (int)id) >= 0) { var c = new StringBuilder(80); var t = new StringBuilder(80); GetClassName(h, c, 80); GetWindowText(h, t, 80); all.Append(h + " " + c + " '" + t + "'" + (IsWindowVisible(h) ? " seen" : "") + (IsIconic(h) ? " small" : "") + "; "); } return true; }, IntPtr.Zero); return all.ToString(); }
  public static bool There(string n) { var h = FindWindow(null, n); return h != IntPtr.Zero && IsWindowVisible(h); }
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern uint GetLongPathName(string s, StringBuilder l, uint n);
  public static string Long(string s) { var l = new StringBuilder(600); return s != null && GetLongPathName(s, l, 600) > 0 ? l.ToString() : s; }
  public static string Front() { var s = new StringBuilder(200); GetWindowText(GetForegroundWindow(), s, 200); return s.ToString(); }
  public static P Corner() { var p = new P(); ClientToScreen(GetForegroundWindow(), ref p); return p; }
  [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Get(uint a, uint n, ref int v, uint f);
  [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Set(uint a, uint n, IntPtr v, uint f);
  public static bool Animated() { int v = 0; Get(0x1042, 0, ref v, 0); return v != 0; }
  public static void Animate(bool on) { Set(0x1043, 0, (IntPtr)(on ? 1 : 0), 0); }
  public static int Holes(byte[] p) { int n = 0; for (int i = 3; i < p.Length; i += 4) if (p[i] == 0) n++; return n; }
  public static int Differ(byte[] a, byte[] b) { int n = 0; for (int i = 0; i < a.Length; i++) if (Math.Abs(a[i] - b[i]) > 12) n++; return n; }
  public static string At(int x, int y) { var s = new StringBuilder(200); GetWindowText(WindowFromPoint(new P { X = x, Y = y }), s, 200); return s.ToString(); }
}
"@
[void][Win]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $Pictures | Out-Null
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$middle = [int]($screen.Width / 2)
. "$PSScriptRoot\checks.ps1"

function Picture($name, $high = 340) {
  $b = New-Object System.Drawing.Bitmap $screen.Width, $high
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $b.Save((Join-Path (Resolve-Path $Pictures) "$name.png")); $g.Dispose(); $b.Dispose()
}
# what's on the screen there, as bytes
function Look-At($x, $y, $w, $h) {
  $b = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $g.Dispose()
  $all = New-Object System.Drawing.Rectangle 0, 0, $w, $h
  $d = $b.LockBits($all, "ReadOnly", "Format32bppArgb")
  $bytes = New-Object byte[] ($w * $h * 4)
  [System.Runtime.InteropServices.Marshal]::Copy($d.Scan0, $bytes, 0, $bytes.Length)
  $b.UnlockBits($d); $b.Dispose()
  , $bytes
}
function Click($button = "left") {
  $down, $up = @{ left = 2, 4; right = 8, 16; middle = 32, 64 }[$button]
  [Win]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
  [Win]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
}
function Drag-To($x, $y, $tox, $toy) {
  Move-To ($middle + $x) $y 500; [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  foreach ($i in 1..8) { [void][Win]::SetCursorPos($middle + $x + ($tox - $x) * $i / 8, $y + ($toy - $y) * $i / 8); Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 300; [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Press($key) { [Win]::keybd_event($key, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event($key, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 350 }
# all of them down, then up again
function Chord([byte[]]$keys) {
  foreach ($k in $keys) { [Win]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
  [array]::Reverse($keys)
  foreach ($k in $keys) { [Win]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
  Start-Sleep -Milliseconds 1200
}
# waits until the pretend player has heard something new
$log = Join-Path $env:TEMP "fake_player.txt"
$script:heard = 0
function Heard($word) {
  foreach ($i in 1..30) {
    $lines = @(Get-Content $log -ErrorAction SilentlyContinue)
    if ($lines.Count -gt $script:heard) { break }
    Start-Sleep -Milliseconds 100
  }
  $new = @($lines | Select-Object -Skip $script:heard) -join ", "
  $script:heard = $lines.Count
  Check "the player hears '$word'" ($new -eq $word) $new
}
function Busy($what, $limit) {
  # these machines are shared, so one slow stretch says nothing
  foreach ($try in 1..3) {
    $island.Refresh(); $before = $island.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 5; $island.Refresh()
    $used = $island.TotalProcessorTime.TotalMilliseconds - $before
    if ($used -lt $limit) { break }
    Note "$used ms, once more"
  }
  Check $what ($used -lt $limit) "$used ms of processor time in 5 s"
}
function Shows($what, $x, $y, $who = "Island") { $at = [Win]::At($middle + $x, $y); Check $what ($at -eq $who) $at }
function Click-At($x, $y, $ms = 900) { Move-To ($middle + $x) $y 250; Click; Start-Sleep -Milliseconds $ms }
function Pump($ms) { $clock = [Diagnostics.Stopwatch]::StartNew(); do { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 } while ($clock.ElapsedMilliseconds -lt $ms) }
# other programs and windows take their time on some days
function Until($there, $seconds = 30) { for ($i = 0; $i -lt $seconds * 5 -and -not (& $there); $i++) { Pump 200 } }
$t = "`t"
# what's in a file the island encrypted: how long the locked key is, that key, 12 bytes that are new each time, 16 to check it, and the text
function Get-Locked($name) {
  $path = Join-Path $env:APPDATA "Island\$name.locked"
  if (-not (Test-Path $path)) { return "" }
  [byte[]]$all = [IO.File]::ReadAllBytes($path); $at = 2 + [BitConverter]::ToUInt16($all, 0)
  [byte[]]$key = [Security.Cryptography.ProtectedData]::Unprotect([byte[]]$all[2..($at - 1)], $null, "CurrentUser")
  $text = [byte[]]::new($all.Length - $at - 28)
  $aes = [Security.Cryptography.AesGcm]::new($key)
  $aes.Decrypt([byte[]]$all[$at..($at + 11)], [byte[]]$all[($at + 28)..($all.Length - 1)], [byte[]]$all[($at + 12)..($at + 27)], $text)
  $aes.Dispose(); [Text.Encoding]::UTF8.GetString($text)
}
function Get-Story { Get-Locked "history" }
function Settings { (Get-Content (Join-Path $env:APPDATA "Island\settings.txt") -Raw) + "`n" + (Get-Locked "personal") }
# changes a line of the settings file, which the island picks up by itself
function Set-Island($name, $value, $ms = 1500) {
  $path = Join-Path $env:APPDATA "Island\settings.txt"
  $text = [IO.File]::ReadAllText($path)
  if ($text -match "(?m)^$name =") { $text = $text -replace "(?m)^$name =.*$", "$name = $value" } else { $text += "`n$name = $value`n" }
  [IO.File]::WriteAllText($path, $text); Start-Sleep -Milliseconds $ms
}
function Move-To($x, $y, $ms = 700) { [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds $ms }
function Open-Settings { $script:page, $script:scrolled = "Look", 0; Move-To $middle 6; Click "right"; Start-Sleep -Milliseconds 700; Press 0x26; Press 0x26; Press 0x0D; Start-Sleep -Milliseconds 1500 }
function In-Settings($x, $y, $ms = 600) { Move-To ($corner.X + $x) ($corner.Y + $y) 250; Click; Start-Sleep -Milliseconds $ms }
# where something in the settings is, by the name of its Part in src/panel.rs: how far to roll
# down, how far down that is, and one or two points to click
function Find-Setting($what, $words = "") {
  $free = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - $corner.Y
  $said = Settings | & $Places ([Win]::Wide()) ([Win]::High()) $free $page $scrolled $what $words
  if ($LASTEXITCODE) { Note "can't click it: $said"; return }
  [int[]]($said -split " ")
}
# goes to a page, and scrolls down to its name first if that's far below
function Open-Page($name, $ms = 1300) {
  $script:page, $script:scrolled = $name, 0
  Move-To ($corner.X + 112) ($corner.Y + 400) 250; [Win]::Wheel(20); Pump 600
  $at = Find-Setting "Section($name)"; if (-not $at) { return }
  if ($at[0]) { [Win]::Wheel(-$at[0]); Pump 700 }
  In-Settings $at[2] $at[3] $ms
}
# turns the wheel over the page, and not over the names
function Roll($by, $ms = 700) {
  Move-To ($corner.X + 600) ($corner.Y + 30) 250; [Win]::Wheel($by); Pump $ms
  $script:scrolled = [math]::Max(0, $scrolled - 110 * $by)
}
# scrolls to something on the page that's open, and says where it is then
function Show-Setting($what, $words = "") {
  $at = Find-Setting $what $words; if (-not $at) { return }
  if ($at[0]) { Roll (-$at[0]) }
  $script:scrolled = $at[1]
  $at[2..($at.Count - 1)]
}
# clicks it. For one to pick, such as "Pick(Paused, 2)", it folds out the others first
function Click-Setting($what, $ms = 600, $words = "") {
  $at = Show-Setting $what $words; if (-not $at) { return }
  if ($at.Count -gt 2) { In-Settings $at[0] $at[1] 400 }
  In-Settings $at[-2] $at[-1] $ms
}
function Say { & $Command @args | Out-Null; $LASTEXITCODE }
# whether so many pictures stay for a day, if Deezer has any just now
function Kept-Pictures($what, $least) {
  $many = @(Get-ChildItem (Join-Path $env:LOCALAPPDATA "Island\pictures") -File -ErrorAction SilentlyContinue).Count
  $there = try { (Invoke-WebRequest "https://api.deezer.com/infos" -UseBasicParsing -TimeoutSec 10).StatusCode -eq 200 } catch { $false }
  Check $what ($many -ge $least -or -not $there) "$many files, Deezer answers: $there"
}
function Trying($name) { -not $Part -or $Part -eq $name }

# a light window behind it, so the shape and its shadow can be seen
$behind = New-Object System.Windows.Forms.Form -Property @{ Text = "Behind"; FormBorderStyle = "None"; StartPosition = "Manual"; BackColor = [System.Drawing.Color]::FromArgb(255, 196, 154) }
$behind.SetBounds(0, 0, $screen.Width, $screen.Height - 100)
$behind.Show(); $behind.Activate(); [System.Windows.Forms.Application]::DoEvents()

# its own settings and shelf, so yours stay as they are
$scratch = Join-Path $env:TEMP ("island-" + [guid]::NewGuid())
New-Item -ItemType Directory $scratch | Out-Null
$before = $env:APPDATA; $env:APPDATA = $scratch
# and settings of Claude Code that aren't yours either
$claudes = $env:CLAUDE_CONFIG_DIR; $env:CLAUDE_CONFIG_DIR = Join-Path $scratch "claude"
New-Item -ItemType Directory $env:CLAUDE_CONFIG_DIR | Out-Null
$hooks = Join-Path $env:CLAUDE_CONFIG_DIR "settings.json"
[IO.File]::WriteAllText($hooks, "{`n  `"model`": `"opus`"`n}`n"); $theirs = [IO.File]::ReadAllText($hooks)
# nor those of Codex
$codexs = $env:CODEX_HOME; $env:CODEX_HOME = Join-Path $scratch "codex"
New-Item -ItemType Directory $env:CODEX_HOME | Out-Null
$codex = Join-Path $env:CODEX_HOME "hooks.json"
# nor those of Copilot
$copilots = $env:COPILOT_HOME; $env:COPILOT_HOME = Join-Path $scratch "copilot"
$front = [Win]::GetForegroundWindow()
# test machines have animation effects off, until the end of this it's on
$animated = [Win]::Animated(); [Win]::Animate($true)
Note "animations were $(if ($animated) { 'on' } else { 'off' }), now $(if ([Win]::Animated()) { 'on' } else { 'off' })"
if (-not (Trying "first")) {
  New-Item -ItemType Directory (Join-Path $scratch "Island") | Out-Null
  [IO.File]::WriteAllText((Join-Path $scratch "Island\settings.txt"), "guide = seen`n")
  if ($Part -eq "more") {
    # what someone listened to last week
    [IO.File]::AppendAllText((Join-Path $scratch "Island\settings.txt"), "wraps = on`nkeys wrap = Ctrl + Alt + W`n")
    $day = [DateTime]::Now.Date; while ($day.DayOfWeek -ne "Monday") { $day = $day.AddDays(-1) }
    $from = [long]($day.AddDays(-7) - [DateTime]"1970-01-01").TotalSeconds
    $some = @("8a4bff`tMagnolia`tPlayboi Carti", "ff7a45ff7a45b0322a2a1a3cf2c48d`tBlinding Lights`tThe Weeknd", "26b79c`tbad guy`tBillie Eilish", "4a78ff`tSo Close to Nobody`tNobody You Know At All")
    $plays = foreach ($i in 0..39) {
      $c, $title, $artist = $some[($i * $i + $i % 3) % 4] -split "`t"
      "$($from + 86400 * ($i % 7) + 3600 * (9 + $i % 13))`t$(150 + 7 * $i)`t$c`tSpotify.exe`t$title`t$artist`t$title"
    }
    [IO.File]::WriteAllText((Join-Path $scratch "Island\wraps.txt"), "told`t0`t0`n$($plays -join "`n")`n")
  }
}
# where Windows keeps who has the microphone, which a new machine may not have yet
$listens = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged"
if (-not (Test-Path $listens)) { New-Item $listens -Force | Out-Null }
$island = Start-Process $Program -PassThru; $null = $island.Handle
$as = @{ Check = "{0}"; Shows = "{0}"; Busy = "{0}"; "Kept-Pictures" = "{0}"; Heard = "the player hears '{0}'" }
Start-Checks "Real desktop$(if ($Part) { ", $Part" })" $as $Part
# 0 is how it ends when it's asked to
$checks.gone = { if ($island.HasExited -and $island.ExitCode -ne 0) { "the island crashed with 0x{0:X8}" -f $island.ExitCode } }
try {
  if (Trying "first") {
    Move-To $middle 600 350; Picture "01-guide-arriving"; Start-Sleep -Milliseconds 2000
    [System.Windows.Forms.Application]::DoEvents()
    Check "keeps running" (-not $island.HasExited) "exit code $($island.ExitCode)"
    Check "doesn't take the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Shows "the first run shows you around" 0 100; Picture "02-guide-welcome"
    Click-At 164 160 260; Picture "03-guide-look-arriving"; Start-Sleep -Milliseconds 1100; Picture "04-guide-look"
    $holes = [Win]::Holes((Look-At ($middle - 210) 0 420 220))
    Check "the colours have no holes" ($holes -eq 0) "$holes pixels"
    Click-At 102 120; Shows "it floats right away" 0 4 "Behind"; Picture "05-guide-floating"
    Click-At -102 120; Shows "and grows from the edge again" 0 4
    Click-At 164 194 1400; Picture "06-guide-colours"
    Click-At 133 95; Picture "07-guide-colours-off"
    Check "colours can be off" ((Settings) -match "colours = off") "settings file"
    Click-At -133 95; Click-At 60 136
    Check "and flow, as strong as you like" ((Settings) -match "(?s)colours = flow.*strength = 0\.5") "settings file"
    Click-At 164 234 1400; Picture "08-guide-shows"
    Click-At 164 200 450; Picture "08a-guide-apps-arriving"; Start-Sleep -Milliseconds 1100; Picture "08b-guide-apps"
    $icons = Look-At ($middle - 170) 74 340 36; Start-Sleep -Milliseconds 500
    $moved = [Win]::Differ($icons, (Look-At ($middle - 170) 74 340 36))
    Check "the apps drift by" ($moved -gt 200) "$moved of 48960 changed"
    Click-At -102 149; Click-At 102 149; Picture "08c-guide-apps-connected"
    $with = [IO.File]::ReadAllText($hooks); $also = Get-Content $codex -Raw -ErrorAction SilentlyContinue
    Check "Claude Code connects from there" (($with -match 'UserPromptSubmit') -and ($with -match '"model": "opus"')) (($with -replace '\s+', ' '))
    Check "and Codex" (($also -match 'PermissionRequest') -and ($also -match 'island-command.exe\\" codex')) ($also -replace '\s+', ' ')
    Click-At -102 149; Click-At 102 149
    Check "and both let go" (([IO.File]::ReadAllText($hooks) -eq $theirs) -and ((Get-Content $codex -Raw) -notmatch 'island')) (Get-Content $codex -Raw)
    Click-At 164 276 1400; Picture "09-guide-done"
    Click-At 164 202 2400; Picture "09a-tour"; Shows "then there's a tour" 150 100
    Click-At 91 131 900; Shows "that can be stopped" 150 100 "Behind"
    Move-To $middle 600 1500
    Check "it's shown only once" ((Settings) -match "guide = seen") "settings file"

    Picture "1-rest"
    Shows "the lip catches clicks" 0 4
    Shows "just below it they pass" 0 40 "Behind"

    Move-To $middle 60; Picture "2-near"
    Move-To $middle 6 400
    Click
    Start-Sleep -Milliseconds 90; Picture "3-opening"
    Start-Sleep -Milliseconds 1200; Picture "4-open"
    Check "opens on click" ([Win]::At($middle, 50) -eq "Island") ([Win]::At($middle, 50))
    Check "clicks pass beside it" ([Win]::At($middle - 230, 40) -eq "Behind") ([Win]::At($middle - 230, 40))
    Check "clicks pass through its shadow" ([Win]::At($middle, 150) -eq "Behind") ([Win]::At($middle, 150))
    Check "still hasn't taken the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Click-At -56 115 1100; Picture "4d-going-nothing"
    Click-At 0 91 1100; Picture "4a-shelf-empty"
    Click-At 56 115 1100; Picture "4b-clock"
    Click-At 168 127 3200; Picture "4e-pc"; Shows "how busy the PC is has a page" 0 200
    Click-At 112 315 1100; Picture "4c-controls"
    Shows "the controls open" 0 60
    Check "looking around didn't either" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Move-To $middle 600 1500; Picture "5-closed"
    Check "closes when you leave" ([Win]::At($middle, 50) -eq "Behind") ([Win]::At($middle, 50))
    Busy "sleeps while nothing moves" 100

    # the overview, and what always stays beside the island
    Click-At 0 6 1200; Click-At -100 50 1200; Picture "5a-overview-to-clock"
    Shows "a card on the overview goes to its page" 0 100
    Move-To $middle 600 1500
    Set-Island "overview" "time, song, going, shelf"; Click-At 0 6 1200; Picture "5b-overview-four"
    Shows "four cards make it taller" 0 180
    Drag-To -100 50 100 50; Picture "5ba-overview-dragged"
    Check "a card goes where it's dragged" ((Settings) -match "overview = song, time, going, shelf") "settings file"
    Move-To $middle 600 1500; Set-Island "overview" "time, weather"
    Set-Island "left" "time"; Set-Island "right" "day"; Move-To $middle 600 800; Picture "5c-always-beside"
    Shows "the time can always be there" -125 20
    Shows "and the day on the other side" 125 20
    Shows "with the lip in between" 0 20 "Behind"
    Set-Island "pair" "joined"; Picture "5d-always-joined"; Set-Island "pair" "apart"
    Click-At -125 20 1300; Shows "a click there opens its page" 0 60; Move-To $middle 600 1500
    Busy "still sleeps with them" 100
    Set-Island "left" "nothing"; Set-Island "right" "nothing"
    Shows "and they go again" -125 20 "Behind"
  }

  if (Trying "music") {
    if ($Part) { Move-To $middle 600 2500 }
    $music = Start-Process $Player -PassThru -WindowStyle Hidden -RedirectStandardOutput $log
    Heard "ready"
    Start-Sleep -Seconds 2; Picture "6-song"
    Check "the song shows by itself" ([Win]::At($middle - 120, 20) -eq "Island") ([Win]::At($middle - 120, 20))
    $bars = Look-At ($middle + 90) 6 40 28; Start-Sleep -Milliseconds 400
    $moved = [Win]::Differ($bars, (Look-At ($middle + 90) 6 40 28))
    Check "the bars move" ($moved -gt 40) "$moved of 4480 changed"
    Busy "stays light while the bars dance" 600
    # without its corners, where the colours flow by
    $away = Look-At ($middle - 123) 8 20 14
    Move-To $middle 20 1200; Picture "6a-song-hover"
    $moved = [Win]::Differ($away, (Look-At ($middle - 123) 8 20 14))
    Check "the cover stays put when you hover" ($moved -lt 40) "$moved of 1120 changed"
    Click "middle"; Heard "pause"
    Start-Sleep -Milliseconds 1200; Picture "7-song-paused"
    Click "middle"; Heard "play"
    Click; Start-Sleep -Milliseconds 1200; Picture "8-player"
    Shows "the tabs tuck away" 0 212 "Behind"
    Move-To $middle 196 900; Picture "8a-player-tabs"
    Shows "and come out at the bottom edge" 0 212
    Move-To $middle 60 900
    Shows "and go back in" 0 212 "Behind"
    Check "the player opens" ([Win]::At($middle, 170) -eq "Island") ([Win]::At($middle, 170))
    Move-To $middle 152; Click; Heard "pause"
    Start-Sleep -Milliseconds 1200; Picture "9-player-paused"
    Click; Heard "play"
    Move-To ($middle + 60) 152; Click; Heard "next"
    Start-Sleep -Milliseconds 1500; Picture "10-player-next"
    Move-To ($middle - 60) 152; Click; Heard "previous"
    Start-Sleep -Milliseconds 500
    Move-To $middle 112; Click; Heard "seek 107"
    Start-Sleep -Milliseconds 1200; Picture "11-player-seek"
    Move-To ($middle + 191) 152 400; Picture "11d-genius"
    Shows "the player is lower than the page of a song" 0 290 "Behind"
    Click-At 156 152 2500; Picture "11da-stats"
    Shows "the song has a page" 0 290
    Click-At 190 22 1200; Shows "the cross goes back to the player" 0 290 "Behind"
    Check "never took the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Click-At -116 152 400; Heard "shuffle on"
    Click-At 116 152 400; Heard "repeat all"; Picture "11a-player-shuffle"
    Busy "stays light while the colours flow" 900
    # there's a big one as well, to lean back
    Click-At -181 152 1600; Picture "11ab-big-player"
    Shows "the big player opens" 0 380
    Click-At -248 356 300; Heard "pause"; Click-At -248 356 300; Heard "play"
    Move-To $middle 600 2500; Shows "and stays open when the pointer leaves" 0 380
    Picture "11ac-big-player-alone"
    Click-At 340 362 1500; Shows "until it's made small again" 0 380 "Behind"
    Move-To $middle 100 600; Shows "which leaves the player" 0 150
    Click-At 56 197 1100
    Shows "a shorter page doesn't close it" 0 60; Picture "11aa-clock-with-song"
    Click-At 145 37 900
    Move-To $middle 600 1800; Picture "11b-song-and-stopwatch"
    Shows "the stopwatch splits off" 209 20
    Shows "with a gap in between" 148 34 "Behind"
    # swipe to what else is going on
    function Drag-Island([int]$from, [int]$by) {
      Move-To ($middle + $from) 20 500; [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80
      foreach ($i in 1..8) { [void][Win]::SetCursorPos($middle + $from + $by * $i / 8, 20); Start-Sleep -Milliseconds 25 }
      [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    }
    Drag-Island 20 -56; Start-Sleep -Milliseconds 120; Picture "11ca-swiping"; Start-Sleep -Milliseconds 900; Picture "11cb-swiped"
    Move-To $middle 600 1000
    Shows "a swipe brings the stopwatch to the middle" -110 20 "Behind"
    Shows "and the song beside it" 136 20; Picture "11cc-stopwatch-and-song"
    Move-To $middle 20 500; [Win]::mouse_event(0x1000, 0, 0, 120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900
    Move-To $middle 600 1000
    Shows "two fingers do the same" -120 20
    Shows "and it goes round" 209 20
    Click-At 0 20 1200; Move-To $middle 196 900; Click-At -56 197 1100; Picture "11cd-going-on"
    Shows "all of it has a page" 0 60
    Move-To $middle 600 1500
    Click-At 209 20 1200; Picture "11c-stopwatch"
    Click-At 161 45 300; Move-To $middle 600 1500
    Shows "and goes away again" 209 20 "Behind"
    Move-To $middle 600 1000

    # a long title glides by; without colours and bars nothing else moves there
    Set-Island "titles" "repeat"; Set-Island "pace" "40"; Set-Island "every" "5"
    Set-Island "colours" "off"; Set-Island "player" "volume, progress, shuffle, genius, icon"
    Click-At 0 20 1200; Click-At 60 152 300; Heard "next"
    Move-To $middle 600 1200; Picture "11e-long-title"
    $title = Look-At ($middle - 88) 8 200 24
    Start-Sleep -Milliseconds 3500; Picture "11f-long-title-glides"
    $moved = [Win]::Differ($title, (Look-At ($middle - 88) 8 200 24))
    Check "a long title glides by" ($moved -gt 300) "$moved of 19200 changed"
    Set-Island "pace" "60"; Set-Island "titles" "once" 14000
    $title = Look-At ($middle - 88) 8 200 24
    Start-Sleep -Milliseconds 6000
    $moved = [Win]::Differ($title, (Look-At ($middle - 88) 8 200 24))
    Check "once is only once" ($moved -lt 40) "$moved of 19200 changed"
    Set-Island "titles" "cut"; Picture "11g-long-title-cut"
    $title = Look-At ($middle - 88) 8 200 24
    Start-Sleep -Milliseconds 3500
    $moved = [Win]::Differ($title, (Look-At ($middle - 88) 8 200 24))
    Check "or stays cut" ($moved -lt 40) "$moved of 19200 changed"
    Set-Island "titles" "once"; Set-Island "pace" "14"; Set-Island "colours" "flow"
    Set-Island "player" "bars, volume, progress, shuffle, genius, icon"
    Set-Island "bars" "many"; Set-Island "rise" "bottom"; Picture "11h-many-bars"
    Click-At 0 20 1200; Picture "11i-many-bars-open"; Move-To $middle 600 1200
    Set-Island "bars" "normal"; Set-Island "rise" "middle"

    # hidden songs still show for a moment when they're new
    Set-Island "song" "hide"
    Shows "a hidden song is gone" -120 20 "Behind"
    Click-At 0 6 1200; Click-At -60 152 200; Heard "previous"
    Move-To $middle 600 1500; Picture "11j-peek"
    Shows "a new one shows for a moment" -120 20
    Start-Sleep -Milliseconds 4000
    Shows "and goes again" -120 20 "Behind"
    Set-Island "song" "show"
    Shows "back to always" -120 20

    # apps that don't count
    Set-Island "without" "fake_player.exe" 2600
    Shows "a song from an app that's off is gone" -120 20 "Behind"
    Set-Island "without" "" 1600
    Shows "and back when it counts again" -120 20
    Set-Island "apps" "picked" 2600
    Shows "nobody counts until picked" -120 20 "Behind"
    Set-Island "with" "fake_player.exe" 1600
    Shows "and then they do" -120 20
    Set-Island "with" ""; Set-Island "apps" "all" 1600

    # how long a paused song stays
    Set-Island "paused" "leave"
    Move-To $middle 20 400; Click "middle"; Heard "pause"; Move-To $middle 600 2500
    Shows "a paused song can leave at once" -120 20 "Behind"
    Set-Island "paused" "stay"
    Shows "or stay" -120 20
    Move-To $middle 20 400; Click "middle"; Heard "play"; Move-To $middle 600 800
    Set-Island "paused" "linger"
    $music.Kill(); Start-Sleep -Seconds 3

    # pages with something on them, only to look at: the sites may be busy
    $known = Start-Process $Player "Magnolia","`"Playboi Carti`"" -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 4; Click-At 0 20 1200; Click-At 156 152 6000; Picture "12a-stats-song"
    Click-At -60 99 6000; Picture "12b-stats-artist"
    [Win]::Wheel(-3); Start-Sleep -Milliseconds 900; Picture "12c-stats-artist-on"
    Click-At -194 22 1200; Picture "12d-stats-back"
    Kept-Pictures "pictures from the internet are kept" 1
    Move-To $middle 600 1500
    Set-Island "roomy" "120"; Set-Island "small" "cover, lyrics, bars" 5000; Picture "12da-lyrics-roomy"
    Set-Island "small" "cover, title, bars"; Set-Island "roomy" "0"
    $known.Kill(); Start-Sleep -Seconds 3
    # two songs of an album in a row, so the third can be guessed
    Set-Island "next" "always"
    $album = Start-Process $Player "`"One More Time`"","`"Daft Punk`"","Discovery","1" -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 3; $album.Kill()
    $album = Start-Process $Player "Aerodynamic","`"Daft Punk`"","Discovery","2" -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 7; Picture "12e-next"; Set-Island "pair" "joined"; Picture "12f-next-joined"
    Shows "the next song waits beside it" 200 20
    Set-Island "pair" "apart"; Set-Island "next" "end"
    Shows "or only near the end" 200 20 "Behind"
    # a call has a place of its own beside the song
    $caller = Join-Path $listens "C:#Apps#Discord#Discord.exe"
    New-Item $caller -Force | Out-Null
    New-ItemProperty $caller LastUsedTimeStart -PropertyType QWord -Value ([DateTime]::UtcNow.ToFileTimeUtc()) -Force | Out-Null
    New-ItemProperty $caller LastUsedTimeStop -PropertyType QWord -Value 0 -Force | Out-Null
    Until { [Win]::At($middle + 200, 20) -eq "Island" } 15; Pump 1200; Picture "12g-call"; Shows "a call shows beside the song" 200 20; Shows "which stays" -120 20
    New-ItemProperty $caller LastUsedTimeStop -PropertyType QWord -Value ([DateTime]::UtcNow.ToFileTimeUtc()) -Force | Out-Null
    Until { [Win]::At($middle + 200, 20) -eq "Behind" } 20; Shows "until it's over" 200 20 "Behind"
    Remove-Item $caller -Recurse
    $album.Kill(); Start-Sleep -Seconds 3
    Check "goes back when the player quits" ([Win]::At($middle - 120, 20) -eq "Behind") ([Win]::At($middle - 120, 20))
    Check "the history knows whose songs showed" ((Get-Story) -match "played${t}1${t}Fake_player") "history file"
  }

  if (Trying "keys") {
    if ($Part) { Move-To $middle 600 2500 }
    Move-To $middle 6; Click "right"; Start-Sleep -Milliseconds 700
    Shows "the menu opens at the pointer" 60 60 "Island menu"
    Shows "and on top of the island" 20 14 "Island menu"
    Press 0x1B; Start-Sleep -Milliseconds 300
    Shows "and Escape closes it" 60 60 "Behind"
    Move-To $middle 6; Click "right"; Start-Sleep -Milliseconds 700
    Press 0x28; Picture "12-menu"; Press 0x0D
    Start-Sleep -Milliseconds 300
    Check "the menu gives the keyboard back" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Move-To $middle 600 1500; Picture "13-timer"
    Check "a timer starts from the menu" ([Win]::At($middle - 50, 20) -eq "Island") ([Win]::At($middle - 50, 20))
    Move-To $middle 20; Click; Start-Sleep -Milliseconds 1200; Picture "14-timer-open"
    Move-To ($middle + 161) 45; Click; Move-To $middle 600 1500
    Shows "and stops" -60 30 "Behind"

    Press 0x14; Start-Sleep -Milliseconds 500; Picture "14a-caps-on"
    Shows "Caps Lock shows" 0 30
    Press 0x14; Start-Sleep -Milliseconds 500; Picture "14b-caps-off"
    Shows "off as well" 0 30
    Start-Sleep -Milliseconds 2000
    Shows "for a moment" 0 30 "Behind"

    # clicking somewhere else closes the menu
    Move-To $middle 6; Click "right"; Start-Sleep -Milliseconds 700
    Move-To ($middle - 300) 300; Click; Pump 600
    Shows "a click elsewhere closes the menu" 60 60 "Behind"
  }

  if (Trying "settings") {
    if ($Part) {
      # an app to choose, which only shows up once it played
      $music = Start-Process $Player -PassThru -WindowStyle Hidden -RedirectStandardOutput $log
      Move-To $middle 600 3500; $music.Kill(); Start-Sleep -Seconds 3
    }
    # the settings have a window of their own
    Open-Settings
    Check "the settings open in front" ([Win]::Front() -eq "Island settings") ([Win]::Front())
    $corner = [Win]::Corner()
    Picture "22-settings" 700
    Click-Setting "Look(Floating)"; Check "it floats when you say so" ((Settings) -match "look = floating") "settings file"
    Click-Setting "Undo"; Check "a click takes that back" ((Settings) -match "look = edge") "settings file"
    Chord 0x11, 0x59; Check "and Ctrl and Y does it again" ((Settings) -match "look = floating") "settings file"
    Click-Setting "Look(Edge)"; Check "and grows from the edge again" ((Settings) -match "look = edge") "settings file"
    Open-Page "Profiles"; Picture "23p-settings-profiles" 700
    Click-Setting "Pick(Profile, 4)" 1200; Check "a profile can be in use" ((Settings) -match "(?m)^profile = Music") "settings file"
    Open-Page "Look" 900; Click-Setting "Look(Floating)" 900
    Check "what you change then is kept in it" ((Settings) -match "(?m)^profile Music = .*look=floating" -and (Settings) -match "(?m)^look = edge") "settings file"
    Open-Page "Profiles" 900; Click-Setting "Pick(Profile, 0)" 1200
    Check "and everything is as it was without it" ((Settings) -match "(?m)^profile = none" -and (Settings) -match "(?m)^look = edge") "settings file"
    Open-Page "Songs"; Picture "23-settings-songs" 700
    Click-Setting "Toggle(Song)"; Check "a switch is kept" ((Settings) -match "song = hide") "settings file"
    Click-Setting "Toggle(Song)"; Check "and back" ((Settings) -match "song = show") "settings file"
    Click-Setting "Open(Paused)" 500; Picture "23l-settings-choices" 700
    Press 0x1B; Check "Escape only folds it in again" ([Win]::Front() -eq "Island settings") ([Win]::Front())
    Click-Setting "Pick(Paused, 2)"; Check "a paused song stays if you like" ((Settings) -match "paused = stay") "settings file"
    Click-Setting "Pick(Paused, 1)"; Check "or lingers" ((Settings) -match "paused = linger") "settings file"
    Roll -1; Picture "23e-settings-titles" 700
    Click-Setting "Pick(Titles, 2)" 3500; Check "long titles can come again" ((Settings) -match "titles = repeat") "settings file"
    Picture "23f-settings-titles-gliding" 700
    Click-Setting "Pick(Titles, 0)"; Check "or stay put" ((Settings) -match "titles = cut") "settings file"
    Click-Setting "Pick(Titles, 1)"; Check "or glide by once" ((Settings) -match "titles = once") "settings file"
    Open-Page "Colours"; Picture "23a-settings-colours" 700
    Click-Setting "Dial(Strength)"; Check "a bar is kept" ((Settings) -match "strength = 0\.5") "settings file"
    Click-Setting "Pick(Black, 1)" 900; Picture "23aa-settings-colours-turned" 700
    Check "the colours can come from above" ((Settings) -match "black = bottom") "settings file"
    Click-Setting "Pick(Black, 0)"; Check "or from below" ((Settings) -match "black = top") "settings file"
    Open-Page "Bars"; Picture "23b-settings-bars" 700
    Click-Setting "Step(Bars, true)"; Click-Setting "Step(Bars, true)"; Click-Setting "Pick(Below, 1)"; Picture "23c-settings-bars-many" 700
    Check "many bars from the bottom" ((Settings) -match "(?s)bars = 7.*rise = bottom") "settings file"
    Click-Setting "Step(Bars, false)"; Click-Setting "Step(Bars, false)"; Click-Setting "Pick(Below, 0)"
    Open-Page "Apps"; Picture "23d-settings-apps" 700
    Click-Setting "Pick(Who, 1)"; Check "browsers can stay away" ((Settings) -match "apps = no browsers") "settings file"
    Click-Setting "Pick(Who, 0)"; Check "and come back" ((Settings) -match "apps = all") "settings file"
    Click-Setting "Add(0)"; Check "an app can be turned off" ((Settings) -match "without = fake_player\.exe") "settings file"
    Click-Setting "Add(0)"; Check "and on again" ((Settings) -match "(?m)^without =\s*$") "settings file"
    Roll -4 900; Picture "23g-settings-apps-scrolled" 768; Roll 9
    foreach ($k in 0x43, 0x4C, 0x41, 0x55, 0x44, 0x45) { Press $k }
    Picture "23h-settings-apps-found" 768
    Press 0x0D; Pump 1000; Picture "23i-settings-app" 768
    Click-Setting "Connect" 900; $with = [IO.File]::ReadAllText($hooks)
    Check "Claude Code can be connected" (($with -match 'PermissionRequest') -and ($with -match 'claude"') -and ($with -match '"model": "opus"')) (($with -replace '\s+', ' '))
    Picture "23j-settings-app-connected" 768
    Click-Setting "Connect" 900
    Check "and let go without a trace" ([IO.File]::ReadAllText($hooks) -eq $theirs) "settings of Claude Code"
    $copy = Join-Path $env:CLAUDE_CONFIG_DIR "settings.before-island.json"
    Check "with a copy of how they were" ([IO.File]::ReadAllText($copy) -eq $theirs) "settings.before-island.json"
    Press 0x1B; Press 0x1B; Pump 300
    Click-Setting "Fold" 900; Check "the names of the pages fold in" ((Settings) -match "sidebar = icons") "settings file"
    Picture "23k-settings-folded" 768
    Click-Setting "Fold" 900; Check "and out" ((Settings) -match "sidebar = names") "settings file"
    function Pull-Edge($by) {
      $wide = [Win]::Wide(); Move-To ($corner.X + $wide + 2) ($corner.Y + 300) 250
      [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
      Move-To ($corner.X + $wide + 2 + $by) ($corner.Y + 300) 250
      [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400
      [Win]::Wide() - $wide
    }
    $less = Pull-Edge -120; Picture "23m-settings-smaller" 768; $more = Pull-Edge 120
    Check "the window can be made smaller and larger" (($less -eq -120) -and ($more -eq 120)) "$less, $more"
    Open-Page "Player"; Picture "24-settings-player" 700
    Click-Setting "Toggle(Extra(Stats))"; Check "the stats button can go" ((Settings) -match "player = .*no stats") "settings file"
    Click-Setting "Toggle(Extra(Stats))"; Check "and come back too" ((Settings) -match "player = .*icon, stats") "settings file"
    Click-Setting "Toggle(Extra(Genius))"; Check "the Genius button can go" ((Settings) -match "player = bars, volume, progress, shuffle, icon, stats") "settings file"
    Picture "24a-settings-player-less" 700
    Click-Setting "Toggle(Extra(Genius))"; Check "and come back" ((Settings) -match "player = .*genius") "settings file"
    Click-Setting "Pick(Corner, 1)"; Check "lyrics can be where the bars are" ((Settings) -match "corner = lyrics" -and (Settings) -match "foot = nothing") "settings file"
    Click-Setting "Pick(Foot, 0)"; Check "and the bars below" ((Settings) -match "foot = bars") "settings file"
    Picture "24b-settings-player-moved" 700
    Click-Setting "Pick(Corner, 0)"; Click-Setting "Pick(Foot, 2)"
    Check "and back" ((Settings) -match "corner = bars" -and (Settings) -match "foot = nothing") "settings file"
    Open-Page "Small"; Picture "24c-settings-small" 700
    Click-Setting "Pick(Last, 0)"; Check "two things trade places" ((Settings) -match "small = bars, title, cover") "settings file"
    Picture "24d-settings-small-turned" 700
    Click-Setting "Pick(First, 0)"; Check "and again" ((Settings) -match "small = cover, title, bars") "settings file"
    Open-Page "Lyrics"; Picture "24e-settings-lyrics" 700
    Click-Setting "Pick(Sung, 2)" 1500; Check "one word at a time" ((Settings) -match "sung = one") "settings file"
    Picture "24f-settings-lyrics-one" 700
    Click-Setting "Pick(Sung, 0)"; Click-Setting "Toggle(Along)"
    Check "lyrics go on the small island" ((Settings) -match "small = cover, lyrics, bars" -and (Settings) -match "wide = 340") "settings file"
    Click-Setting "Pick(Censor, 3)"; Check "rude words can turn into stars" ((Settings) -match "censor = lean") "settings file"
    Click-Setting "Pick(Adlibs, 1)"; Check "adlibs go where the bars are" ((Settings) -match "adlibs = bars") "settings file"
    Click-Setting "Toggle(Gives)"; Check "the bars can stay in songs with them" ((Settings) -match "gives = off") "settings file"
    Click-Setting "Toggle(Gives)"; Check "or leave them the room" ((Settings) -match "gives = on") "settings file"
    Roll 9 2500; Picture "24g-settings-lyrics-adlibs" 700
    Click-Setting "Pick(Censor, 0)"; Click-Setting "Pick(Adlibs, 0)"
    Check "and back into their line" ((Settings) -match "adlibs = line" -and (Settings) -match "censor = off") "settings file"
    Click-Setting "Toggle(Along)"; Check "and off it again" ((Settings) -match "small = cover, title, bars") "settings file"
    Set-Island "wide" "270"
    Open-Page "Shelf"; Picture "25-settings-shelf" 700
    # what's changed shows itself for a while, and has a way back
    $before = (Settings) -match "timers = 1, 5, 10, 25"
    Open-Page "Timers"; Click-Setting "More(3)" 900; Picture "25a-settings-shows-timers" 700
    Shows "a change shows what it's about" 0 24
    Check "one more minute" ($before -and (Settings) -notmatch "timers = 1, 5, 10, 25") "settings file"
    Pump 4500; Shows "and it goes again after that" 0 24 "Behind"
    Click-Setting "UsualTimes(false)"; Check "the arrow brings back what it was" ((Settings) -match "timers = 1, 5, 10, 25") "settings file"
    Pump 4800
    Open-Page "General"; Picture "26-settings-general" 700
    $x, $y = Show-Setting "Toggle(Start)"; $x += $corner.X; $y += $corner.Y - 20
    $words = Look-At $x $y 300 40
    Click-Setting "Pick(Tongue, 2)" 1200; Check "it speaks German" ((Settings) -match "language = deutsch") "settings file"
    Check "right away" ([Win]::Differ($words, (Look-At $x $y 300 40)) -gt 200) "the row below"
    Check "its title too" ([Win]::Front() -eq "Einstellungen der Insel") ([Win]::Front())
    Picture "26-settings-german" 700
    Click-Setting "Pick(Tongue, 0)" 1200; Check "and like Windows again" ((Settings) -match "language = windows") "settings file"
    Open-Page "Sound"; Picture "26z-settings-sounds" 700
    Open-Page "Notifications"; Picture "26y-settings-notifications" 700
    Click-Setting "Toggle(Toasts)"; Check "notifications of other apps can show" ((Settings) -match "(?m)^notifications = show") "settings file"
    Click-Setting "Toggle(Toasts)"; Check "and stay away again" ((Settings) -match "(?m)^notifications = hide") "settings file"
    Open-Page "Chats"; Picture "26a-settings-chats" 700
    Click-Setting "Toggle(Chats)"; Check "chats can stay away" ((Settings) -match "chats = hide") "settings file"
    Click-Setting "Toggle(Chats)"; Check "and come back" ((Settings) -match "chats = show") "settings file"
    Open-Page "Weather"; Click-Setting "Toggle(Weather)"; Check "the weather can be turned on" ((Settings) -match "weather = show") "settings file"
    # Windows itself asks whether it may know, which takes the keyboard
    Pump 2500; Picture "26fa-windows-asks" 768
    if ([Win]::Front() -notlike "*Island*") { Press 0x1B; Pump 900 }
    if ([Win]::Front() -notlike "*Island*") { Press 0x0D; Pump 900 }
    Click-Setting "Find"
    foreach ($k in 0x53, 0x59, 0x44, 0x4E, 0x45) { Press $k }
    Picture "26f-settings-weather-found" 768
    Press 0x0D; Pump 500; Check "a town can be added" ((Settings) -match "places = here; -33\.8\d 151\.2\d Sydney") "settings file"
    $x, $y = Show-Setting "Grip(1)"; $x += $corner.X; $y += $corner.Y
    Move-To $x $y 250; [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Pump 100
    foreach ($up in 14, 29, 44, 59) { Move-To $x ($y - $up) 60 }
    Picture "26g-settings-weather-dragged" 768; [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Pump 500
    Check "and dragged to the front" ((Settings) -match "places = -33\.8\d 151\.2\d Sydney; here") "settings file"
    Pump 3000; Picture "26h-settings-weather" 768
    Open-Page "Privacy"; Picture "26b-settings-privacy" 768
    Roll -9 900; Picture "26c-settings-privacy-end" 768
    Click-Setting "Log" 1300; Picture "26d-settings-privacy-history" 768
    Open-Page "Overview"; Picture "26i-settings-overview" 700
    Click-Setting "Pick(Deal, 3)"; Check "a card can be added to the overview" ((Settings) -match "overview = time, weather, song") "settings file"
    Click-Setting "Wide(2)"; Check "and be as wide as two" ((Settings) -match "overview = time, weather, song wide") "settings file"; Picture "26ja-settings-overview-wide" 700
    Click-Setting "Untile(2)"; Check "and go again" ((Settings) -match "(?m)^overview = time, weather\s*$") "settings file"
    Open-Page "Pages"; Picture "26ia-settings-pages" 700
    Open-Page "Beside"; Picture "26j-settings-side-islands" 700
    Click-Setting "Pick(Left, 1)" 900; Check "the time can stay on the left" ((Settings) -match "(?m)^left = time") "settings file"
    Click-Setting "Pick(Left, 0)" 900; Check "or not" ((Settings) -match "(?m)^left = nothing") "settings file"
    # what people call it finds it, and it works right there
    foreach ($k in 0x4A, 0x4F, 0x49, 0x4E, 0x45, 0x44) { Press $k }
    Pump 500; $page, $scrolled = "Find", 0; Picture "26k-settings-find-joined" 700
    Click-Setting "Pick(Pair, 1)" 900 "joined"; Check "typing finds a setting to change right there" ((Settings) -match "(?m)^pair = joined") "settings file"
    Click-Setting "Pick(Pair, 0)" 900 "joined"; Check "and to change back" ((Settings) -match "(?m)^pair = apart") "settings file"
    Press 0x0D; Pump 900; $page = "Beside"; Click-Setting "Pick(Pair, 1)" 900; Check "Enter goes to its page" ((Settings) -match "(?m)^pair = joined") "settings file"
    Click-Setting "Pick(Pair, 0)" 900
    Open-Page "Hiding"; Picture "26e-settings-hiding" 700
    Click-Setting "Stays(0)" 900; Picture "26ea-settings-stays-over" 700
    Check "it can stay over an app that runs" ((Settings) -match "(?m)^over = .+\.exe") "settings file"
    Click-Setting "Leaves(0)" 900; Check "and leave it again" ((Settings) -notmatch "(?m)^over = .+\.exe") "settings file"
    Click-Setting "Browse" 900; Until { [Win]::Front() -like "Which app*" }; Pump 900; Picture "26eb-settings-browse" 768
    Check "Windows asks for the file" ([Win]::Front() -like "Which app*") ([Win]::Front())
    Press 0x1B; Pump 700
    Open-Page "Updates"; Picture "27-settings-updates" 700
    Click-Setting "Pick(Updates, 2)"; Check "it never looks for updates if you like" ((Settings) -match "updates = off") "settings file"
    Click-Setting "Pick(Updates, 1)"; Check "or tells you" ((Settings) -match "updates = tell") "settings file"
    # nothing's left of it but what you wanted
    $saved = Join-Path $env:APPDATA "Island"; $kept = Get-Content $saved\settings.txt -Raw
    Open-Page "Privacy"; Click-Setting "Delete"; Picture "27a-settings-sure" 700
    Check "deleting asks once more" (Test-Path $saved\settings.txt) "settings file"
    Click-Setting "Delete"; Check "then nothing is left" (-not (Test-Path $saved\settings.txt) -and -not (Test-Path $saved\personal.locked) -and -not (Test-Path $saved\shelf.locked)) "$(Get-ChildItem $saved | ForEach-Object Name)"
    Set-Content $saved\settings.txt $kept -NoNewline; Pump 1500
    Move-To ($corner.X + 200) ($corner.Y - 12) 200
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
    Move-To ($corner.X + 260) ($corner.Y + 28) 200
    [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
    $now = [Win]::Corner()
    Check "it can be moved" (($now.X - $corner.X -eq 60) -and ($now.Y - $corner.Y -eq 40)) "$($now.X - $corner.X), $($now.Y - $corner.Y)"
    Press 0x1B; Pump 500
    Check "and Escape closes it" ([Win]::Front() -ne "Island settings") ([Win]::Front())
    $behind.Activate(); Pump 300; $front = [Win]::GetForegroundWindow()
  }

  if (Trying "keys") {
    # typing one takes the keyboard, and gives it back
    Click-At 0 6 1100; Click-At 56 115 1100; Click-At -60 37 500
    Check "typing goes to the island" ([Win]::GetForegroundWindow() -ne $front) "window in front"
    foreach ($k in 0x54, 0x45, 0x41, 0x20, 0x35) { Press $k }
    Picture "15-typing"; Press 0x0D; Start-Sleep -Milliseconds 800; Picture "16-typed"
    Check "then you get the keyboard back" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Move-To $middle 600 1500
    Shows "the typed timer runs" -50 20
    Click-At 0 20 1200; Click-At 161 45 300; Move-To $middle 600 1500

    # everything from the keyboard
    $behind.Activate(); Pump 300; $front = [Win]::GetForegroundWindow()
    Chord 0x5B, 0x12, 0x49; Picture "16a-shortcut"
    Shows "the shortcut opens it" 0 60
    Check "with the keyboard on it" ([Win]::GetForegroundWindow() -ne $front) "window in front"
    foreach ($i in 1..4) { Press 0x09 }; Start-Sleep -Milliseconds 900
    Press 0x28; Press 0x27; Picture "16b-arrows"
    Press 0x35; Press 0x0D; Start-Sleep -Milliseconds 900; Picture "16c-typed-at-once"
    Press 0x1B; Pump 1500
    Check "Escape gives the keyboard back" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Shows "a timer typed right away runs" -50 20
    Chord 0x5B, 0x12, 0x49; Shows "it opens again" 0 60
    Chord 0x5B, 0x12, 0x49; Shows "and the same keys close it" 0 60 "Behind"
    Click-At 0 20 1200; Click-At 161 45 300; Move-To $middle 600 1500
    & $Command timer focus; Pump 1200; Picture "16d-focus"; Shows "rounds of work start from the terminal" -50 20
    Click-At 0 20 1200; Click-At 161 45 300; Move-To $middle 600 1500

    # looks that change with the settings file
    Set-Island "clock" "show"; Picture "16e-time"; Shows "the time shows if you like" -60 20
    Set-Island "clock" "hide"; Shows "or not" -60 20 "Behind"
    Set-Island "size" "1.5"; Click-At 0 6 1200; Picture "16f-large"
    Shows "it can be larger" 0 95
    Move-To $middle 600 1500; Set-Island "size" "1"
    Set-Island "place" "0" 2000; Picture "16g-left"
    Shows "it moves along the edge" 0 4 "Behind"
    $left = 250 - $middle; Shows "to the left" $left 4
    Click-At $left 6 1200; Picture "16h-left-open"; Shows "and opens there" $left 60
    Move-To $middle 600 1500; Set-Island "place" "0.5" 2000; Shows "and comes back" 0 4
    # the other edges, where the taskbar starts at the bottom
    $work = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $half = [int]($screen.Height / 2)
    Set-Island "edge" "bottom" 2000; Picture "16i-bottom" $screen.Height; Shows "it can be at the bottom" 0 ($work.Bottom - 5)
    Shows "and isn't at the top then" 0 4 "Behind"
    Click-At 0 ($work.Bottom - 6) 1200; Picture "16j-bottom-open" $screen.Height; Shows "it opens upwards there" 0 ($work.Bottom - 60)
    Move-To $middle 300 1500; Set-Island "edge" "left" 2000; Picture "16k-left-edge" $screen.Height
    Shows "it can be at the left" ($work.Left + 4 - $middle) $half
    Click-At ($work.Left + 5 - $middle) $half 1200; Picture "16l-left-edge-open" $screen.Height; Shows "it opens to the right there" ($work.Left + 60 - $middle) $half
    Move-To $middle 300 1500; Set-Island "edge" "right" 2000; Shows "or at the right" ($work.Right - 5 - $middle) $half
    Move-To $middle 600 1500; Set-Island "edge" "top" 2000; Shows "and back at the top" 0 4

    # whoever starts it again looks for it
    $second = Start-Process $Program -PassThru
    Check "a second one leaves" ($second.WaitForExit(5000)) "exited"
    Pump 1500; Check "and the settings open instead" ([Win]::There("Island settings")) "in front: $([Win]::Front())"
    Press 0x1B; Pump 500
    if ([Win]::There("Island settings")) { & $Command settings; Pump 800; Press 0x1B; Pump 500 }

    # the weather, there and of where the PC is
    Set-Island "keys page weather" "Ctrl + Alt + W"; Set-Island "sky" "show"
    Set-Island "places" "38.72 -9.13 Lisbon; -33.87 151.21 Sydney"; Set-Island "weather" "show"; Move-To $middle 600 1500
    Chord 0x11, 0x12, 0x57; Pump 5000; Picture "28-weather"
    Shows "the weather has a page" 0 200
    Move-To $middle 40 300; [Win]::Wheel(-1); Pump 5000; Picture "28a-weather-next"
    Press 0x1B; Move-To $middle 600 2500; Picture "28b-weather-small"
    Set-Island "weather" "hide"; Set-Island "sky" "hide"; Set-Island "keys page weather" "off"

    # any page as large as the big player
    Set-Island "keys enlarge" "Ctrl + Alt + B"; $big = { Move-To $middle 640 300; Chord 0x11, 0x12, 0x42; Pump 900 }
    & $big; Picture "28c-big-island"; Shows "a key opens the big island" 0 380
    Click-At 0 640 1500; Shows "a click elsewhere closes it" 0 380 "Behind"
    Set-Island "big closes" "never, never"
    & $big; Click-At 0 640 1500; Shows "unless it should stay" 0 380
    Click-At 357 23 1800; Shows "until its button makes it small" 0 380 "Behind"
    Set-Island "big closes" "never, timer"; Set-Island "big stays" "30, 5"
    & $big; Click-At 0 640 1200; Shows "with a timer a click doesn't matter" 0 380
    Pump 6500; Shows "but the time does" 0 380 "Behind"
    Set-Island "big closes" "never, click"; Set-Island "keys enlarge" "off"

    # other keys, and back to how it came
    Set-Island "clock" "show"; Open-Settings; $corner = [Win]::Corner()
    Open-Page "Keys"; Click-Setting "Keys(Open)"; Picture "27a-settings-keys" 700
    Chord 0x11, 0x12, 0x4B; Check "you can choose the keys" ((Settings) -match "shortcut = Ctrl \+ Alt \+ K") "settings file"
    Click-Setting "Keys(Hide)"; Press 0x4B; Check "a letter alone is turned down" ((Settings) -match "keys hide = off") "settings file"
    Chord 0x11, 0x12, 0x4B; Picture "27d-settings-keys-taken" 700
    Check "and what has keys keeps them" ((Settings) -match "keys hide = off" -and (Settings) -match "shortcut = Ctrl") "settings file"
    Chord 0x11, 0x12, 0x4B
    Check "until they're pressed again" ((Settings) -match "keys hide = Ctrl \+ Alt \+ K" -and (Settings) -match "shortcut = off") "settings file"
    Pump 500; Chord 0x11, 0x12, 0x4B; Pump 1800; Shows "a shortcut throws it away" 0 4 "Behind"
    Chord 0x11, 0x12, 0x4B; Pump 1800; Shows "and gets it back" 0 4
    Press 0x09; Press 0x09; Picture "27b-settings-tab" 700
    Open-Page "General"; Click-Setting "Reset"; Picture "27c-settings-sure" 700
    Check "starting over asks first" ((Settings) -match "clock = show") "settings file"
    Click-Setting "Reset"; Check "and then does" ((Settings) -match "clock = hide" -and (Settings) -match "shortcut = Win \+ Alt \+ I" -and (Settings) -match "guide = seen") "settings file"
    Press 0x1B; Pump 500; $behind.Activate(); Pump 300; $front = [Win]::GetForegroundWindow(); Move-To $middle 600 800

    [System.Windows.Forms.Clipboard]::SetText("#FF8A5C"); Pump 1200; Picture "17-copied-colour"
    Shows "a copied colour shows" 0 30
    Pump 4000
    [System.Windows.Forms.Clipboard]::SetText("nothing special"); Pump 1200
    Shows "other text doesn't" 0 34 "Behind"

    # drag a file onto it; the mouse needs someone else to move it meanwhile
    $file = Join-Path $scratch "Holiday photo.png"
    $photo = New-Object System.Drawing.Bitmap 320, 200
    $g = [System.Drawing.Graphics]::FromImage($photo); $g.Clear([System.Drawing.Color]::SeaGreen)
    $g.FillEllipse([System.Drawing.Brushes]::Coral, 170, 40, 90, 90); $g.Dispose(); $photo.Save($file)
    $hand = [powershell]::Create().AddScript({
      param($middle)
      Start-Sleep -Milliseconds 500
      foreach ($i in 1..30) { [void][Win]::SetCursorPos($middle, 400 - $i * 13); Start-Sleep -Milliseconds 25 }
      foreach ($i in 1..30) { [void][Win]::SetCursorPos($middle + $i % 2, 20); Start-Sleep -Milliseconds 30 }
      [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    }).AddArgument($middle)
    Move-To $middle 400 300
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Pump 100
    $files = New-Object System.Collections.Specialized.StringCollection; [void]$files.Add($file)
    $data = New-Object System.Windows.Forms.DataObject; $data.SetFileDropList($files)
    $job = $hand.BeginInvoke()
    $effect = $behind.DoDragDrop($data, [System.Windows.Forms.DragDropEffects]"Copy, Move, Link")
    $hand.EndInvoke($job); $hand.Dispose(); Pump 1500; Picture "18-shelf"
    $kept = (Get-Locked "shelf").Trim()
    Check "a dropped file is kept" ($kept -eq $file) "$kept, $effect"
    Check "and stays where it was" (Test-Path $file) $file

    # and out again onto the window behind
    $script:got = $null
    $behind.AllowDrop = $true
    $behind.Add_DragEnter({ $_.Effect = "Copy" }); $behind.Add_DragOver({ $_.Effect = "Copy" })
    $behind.Add_DragDrop({ $script:got = @($_.Data.GetFileDropList())[0] })
    Move-To ($middle - 162) 90 300
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Pump 200
    foreach ($i in 1..30) { [void][Win]::SetCursorPos($middle - 162, 90 + $i * 12); Pump 40 }
    Picture "19-dragging-out"
    [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Pump 1500
    Check "it can be dragged out again" ([Win]::Long($script:got) -eq [Win]::Long($file)) $script:got
    Check "and has left the shelf" (-not (Get-Locked "shelf").Trim()) "shelf file"
    Check "but not the disk" (Test-Path $file) $file

    $shots = Join-Path ([Environment]::GetFolderPath("MyPictures")) "Screenshots"
    $new = -not (Test-Path $shots)
    if ($new) { New-Item -ItemType Directory $shots | Out-Null; Pump 1000 }
    $shot = Join-Path $shots "Island check.png"
    Note "screenshots: $shots, new: $new, $((Settings) -match 'screenshots = keep')"
    Copy-Item $file $shot; (Get-Item $shot).CreationTime = Get-Date; Pump 1500; Picture "20-screenshot"
    Shows "a new screenshot shows" 0 30
    Click-At 0 20 1300; Picture "21-screenshot-shelf"
    Check "and lands on the shelf" ([Win]::Long((Get-Locked "shelf").Trim()) -eq [Win]::Long($shot)) (Get-Locked "shelf")
    Remove-Item $shot; if ($new) { Remove-Item $shots -Recurse }
    Move-To $middle 600 1200
  }

  if (Trying "chats") {
    if ($Part) { Move-To $middle 600 2500 }
    # the command
    Check "it hears the command" ((Say push Backup --progress 40) -eq 0) "exit code"
    Pump 900; Picture "28-task"; Shows "a task shows" -60 20
    [void](Say push Backup --done); Pump 900; Picture "29-task-done"; Shows "and when it's done" 0 30
    Pump 4500; Shows "for a moment only" 0 34 "Behind"
    [void](Say push "Claude is done" --icon claude); Pump 900; Picture "29a-note-claude"
    Pump 3500
    [System.Windows.Forms.Clipboard]::SetText("https://github.com/bluejutzu"); Pump 1200; Picture "29b-link"
    Pump 3500
    $said = Join-Path $scratch "said.txt"
    # as Claude Code calls it
    $hook = Join-Path $scratch "hook.json"
    '{"hook_event_name":"PermissionRequest","cwd":"C:\\src\\shop","permission_mode":"default","tool_name":"Bash","tool_input":{"command":"npm test"}}' | Set-Content $hook
    $ask = Start-Process $Command "claude" -PassThru -WindowStyle Hidden -RedirectStandardInput $hook -RedirectStandardOutput $said
    $null = $ask.Handle
    Pump 1800; Picture "29c-claude"
    Click-At -130 90 300; [void]$ask.WaitForExit(5000)
    Check "Claude may do it after a click" ((Get-Content $said -Raw) -match '"behavior":"allow"') (Get-Content $said -Raw)
    Move-To $middle 600 1200
    # one of its questions, with answers too long to be side by side
    '{"hook_event_name":"PermissionRequest","cwd":"C:\\src\\shop","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Push both?","options":[{"label":"Push both (Recommended)"},{"label":"Not yet"}]}]}}' | Set-Content $hook
    $ask = Start-Process $Command "claude" -PassThru -WindowStyle Hidden -RedirectStandardInput $hook -RedirectStandardOutput $said
    $null = $ask.Handle
    Pump 1800; Picture "29d-claude-asks"
    Click-At 0 133 300; [void]$ask.WaitForExit(5000)
    Check "Claude gets the answer you clicked" ((Get-Content $said -Raw) -match '"answers":\{"Push both\?":"Not yet"\}') (Get-Content $said -Raw)
    Move-To $middle 600 1200
    $ask = Start-Process $Command 'ask "Deploy?" --text "to production" Yes Later No' -PassThru -WindowStyle Hidden -RedirectStandardOutput $said
    $null = $ask.Handle
    Pump 1800; Picture "30-question"; Shows "it asks a question" 0 90
    Check "without taking the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
    Click-At 0 90 300; [void]$ask.WaitForExit(5000)
    Check "and passes on the answer" ((Get-Content $said) -eq "Later" -and $ask.ExitCode -eq 1) "$(Get-Content $said), $($ask.ExitCode)"
    Move-To $middle 600 1200
    # any page can have a link, so it only asks
    Start-Process $Program "island://connect/github"
    Pump 2000; Picture "30b-link"; Shows "a link asks before it connects anything" 0 109
    Click-At 100 109 1200
    Check "and not now means no" ([Win]::Front() -ne "Island settings") ([Win]::Front())
    Shows "without staying around" 0 109 "Behind"
    Move-To $middle 600 1200
    & $Command run --title Build cmd /c "exit 3"; $code = $LASTEXITCODE; Pump 700; Picture "31-run-failed"
    Check "a program ends the same way" ($code -eq 3) "exit code $code"
    Pump 4000

    # chats: whose turn it is, side by side
    function Hook($who, $chat, $what, $more = "") {
      $json = '{"hook_event_name":"' + $what + '","session_id":"' + $chat + '","cwd":"C:\\src\\shop"' + $more + '}'
      $json | & $Command $who | Out-Null
    }
    Hook "claude" "one" "UserPromptSubmit" ',"prompt":"my secret plan"'; Pump 1700
    Hook "claude" "one" "PreToolUse" ',"tool_name":"Bash","tool_input":{"command":"npm test"}'; Pump 900; Picture "31d-chat"
    Shows "a chat shows while it works" 0 20
    Hook "codex" "two" "UserPromptSubmit"; Pump 1500; Picture "31e-two-chats"
    Shows "two of them at once" 130 20
    Hook "claude" "one" "PreToolUse" ',"tool_name":"Edit","tool_input":{"file_path":"C:\\src\\shop\\cart.ts","old_string":"a","new_string":"b\\nc"}'
    # looking at its window already, a few words are enough
    Hook "claude" "one" "Stop" ',"last_assistant_message":"The **cart** adds up."'; Pump 700; Picture "31f-chat-done-note"
    Shows "it says when it's your turn" 0 30
    Shows "in a few words if you see the chat" 0 100 "Behind"
    Pump 4000
    $other = Start-Process mspaint -PassThru -ErrorAction SilentlyContinue
    if (-not $other) { $other = Start-Process notepad -PassThru }
    # until then you still see the chat
    Until { [Win]::GetForegroundWindow() -ne $front }
    Pump 1500; Note "in front: $([Win]::Front())"
    Hook "claude" "one" "UserPromptSubmit" ',"prompt":"my secret plan","model":"claude-opus-4-8"'
    Hook "claude" "one" "PreToolUse" ',"tool_name":"Edit","tool_input":{"file_path":"C:\\src\\shop\\cart.ts","old_string":"a","new_string":"b\\nc"}'
    Hook "claude" "one" "Stop" ',"last_assistant_message":"The **cart** adds up."'; Pump 1500; Picture "31g-turn"
    Shows "its page opens when you're elsewhere" 0 100
    Pump 9500; Shows "and closes by itself" 0 100 (([Win]::At($middle + 300, 100)))
    if (-not $other.HasExited) { $other.Kill() }
    $behind.Activate(); Pump 600; $front = [Win]::GetForegroundWindow()
    Click-At 0 20 1300; Picture "31h-turn-opened"
    Shows "a click on it opens the page" 0 100
    Click-At -195 31 1200; Picture "31i-going-on"
    Shows "and from there to all of them" 0 80
    Click-At 0 33 1200; Picture "31j-codex"
    Click-At 186 31 1200; Picture "31k-going-on-less"
    Move-To $middle 600 1500
    Hook "claude" "one" "SessionEnd"; Hook "codex" "two" "SessionEnd"; Pump 1500
    Shows "and they go when the chat ends" 0 20 "Behind"
    Hook "claude" "one" "PreToolUse" ',"tool_name":"Bash","tool_input":{"command":"npm test"}'; Pump 1200
    Shows "nothing late brings it back" 0 20 "Behind"
    Hook "claude" "three" "PreToolUse" ',"tool_name":"Bash","tool_input":{"command":"npm test"}'; Pump 1500; Picture "31l-chat-midway"
    Shows "one that was busy already shows too" 0 20
    Hook "claude" "three" "SessionEnd"; Pump 1500

    # who did what is kept
    Set-Island "quiet" "npm"
    Check "a program can be turned away" ((Say push "Not now" --icon npm) -eq 2) "quiet = npm"
    Set-Island "quiet" ""
    $history = Get-Story
    Check "the history knows what Claude wanted, where and with which permission" ($history -match "asked${t}1${t}Claude${t}claude${t}Claude wants to run, in shop${t}npm test${t}C:\\src\\shop${t}[^$t]*${t}Run commands${t}Asks[^$t]*${t}Allowed") "history file"
    Check "and what you answered to others" ($history -match "Deploy\?${t}to production${t}.*${t}Later") "history file"
    Check "and who was turned away" ($history -match "Not now${t}.*${t}Turned away") "history file"
    Check "and one line for each turn" (([regex]::Matches($history, "Worked for you")).Count -eq 3) "history file"
    Check "but never what you or they said" ($history -notmatch "secret|adds up") "history file"
    Note $history
    Open-Settings; $corner = [Win]::Corner()
    Open-Page "History"; Picture "31a-settings-history" 768
    Click-Setting "Which(Asked)" 900; Picture "31b-settings-history-asked" 768
    Click-Setting "Entry(1)" 1200; Picture "31c-settings-history-one" 768
    Press 0x1B; Press 0x1B; Pump 500
    Check "Escape goes back first, then closes it" ([Win]::Front() -ne "Island settings") ([Win]::Front())
    # and it's all there after a restart, such as for an update
    & $Program --quit; $gone = $island.WaitForExit(5000)
    $island = Start-Process $Program -PassThru; $null = $island.Handle; Pump 4000
    $behind.Activate(); Pump 300
    Open-Settings; $corner = [Win]::Corner()
    Open-Page "History"; Picture "31d-settings-history-again" 768
    # the red button to clear it is only there if there's something to clear
    $x, $y = Show-Setting "Clear"; $seen = Look-At ($corner.X + $x - 59) ($corner.Y + $y - 18) 130 36; $red = 0
    for ($i = 0; $i -lt $seen.Length; $i += 4) { if ($seen[$i + 2] -gt 160 -and $seen[$i + 1] -lt 80 -and $seen[$i] -lt 80) { $red++ } }
    Check "the history shows right after a restart" ($gone -and $red -gt 500 -and (Get-Story) -match "Worked for you") "$red red pixels, left: $gone"
    Press 0x1B; Pump 500
    $behind.Activate(); Pump 300; Move-To $middle 600 800
  }

  if (Trying "more") {
    if ($Part) {
      Move-To $middle 600 2500; Picture "38-wrap-ready"
      Chord 0x11, 0x12, 0x57; Pump 700; Picture "38a-wrap-arriving"; Pump 2000; Picture "38b-wrap"
      Press 0x27; Pump 250; Picture "38c-wrap-turning"; Pump 1800; Picture "38d-wrap-minutes"
      1..3 | ForEach-Object { Press 0x27; Pump 300 }; Pump 1200; Picture "38e-wrap-race"
      $one = Look-At ($middle - 200) 60 400 200; Pump 400; $other = Look-At ($middle - 200) 60 400 200
      $moved = [Win]::Differ($one, $other)
      Check "the artists run for their places" ($moved -gt 300) "$moved pixels"
      Pump 2500; Picture "38f-wrap-artists"; 1..5 | ForEach-Object { Press 0x27; Pump 300 }; Pump 1500; Picture "38g-wrap-all"
      # three of its songs are real, and the third page has the first one's cover
      Kept-Pictures "its covers and artists come from the internet" 4
      1..7 | ForEach-Object { Press 0x25; Pump 300 }; Pump 1500; Picture "38h-wrap-song"
      Press 0x1B; Press 0x1B; Pump 900; Shows "and Escape puts it away" -200 100 "Behind"
      # and from the settings, where the pointer is far away from it
      Open-Settings; $corner = [Win]::Corner()
      foreach ($k in 0x59, 0x4F, 0x55, 0x52, 0x20, 0x57, 0x45, 0x45, 0x4B) { Press $k }
      Pump 500; $page = "Find"; Click-Setting "Wrap" 3000 "your week"; Picture "38i-wrap-from-settings" 700
      Shows "the button in the settings opens it, and it stays" -150 100
      Move-To $middle 100 800; Move-To ($corner.X + 945) ($corner.Y + 500) 1500
      Shows "until the pointer was there and left" -150 100 "Island settings"
      Press 0x1B; Press 0x1B; Pump 500; $behind.Activate(); Pump 300
      Move-To $middle 600 800
    }
    # a line to remember, typed right away
    Set-Island "keys notes" "Ctrl + Alt + N"
    Chord 0x11, 0x12, 0x4E; Pump 1200
    foreach ($k in 0x42, 0x55, 0x59, 0x20, 0x4D, 0x49, 0x4C, 0x4B) { Press $k }
    Picture "35-notes-typing"; Press 0x0D
    $notes = Join-Path $env:APPDATA "Island\notes.locked"
    Check "a note is kept" ((Get-Locked "notes").Trim() -eq "buy milk") (Get-Locked "notes")
    Check "but nobody else can read it" ([Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($notes)) -notmatch "milk") "notes file"
    $plays = Join-Path $env:APPDATA "Island\wraps.txt"
    Check "what was text before is encrypted now" (-not (Test-Path $plays) -and (Get-Locked "wraps") -match "Magnolia") "as text: $(Test-Path $plays)"
    Click-At -190 95 700; Picture "35a-notes-ticked"
    Check "until it's ticked off" (-not (Test-Path $notes)) "notes file"
    Press 0x1B; Move-To $middle 600 1500

    # the quick bar, from another app
    function Enter-Text($words) { foreach ($c in $words.ToCharArray()) { [System.Windows.Forms.SendKeys]::SendWait($(if ("+^%~(){}" -match [regex]::Escape($c)) { "{$c}" } else { "$c" })); Start-Sleep -Milliseconds 40 }; Pump 500 }
    function Copied { [System.Windows.Forms.Clipboard]::GetText() }
    $behind.Activate(); Pump 300; Chord 0x11, 0x4B; Picture "35c-quick"
    Enter-Text "remind me to stretch in 1 min"; Picture "35d-quick-reminder"; Press 0x0D
    $soon = [DateTime]::Now; Pump 1200
    Check "a reminder is a note with a time" ((Get-Locked "notes") -match "stretch @ ") (Get-Locked "notes")
    Chord 0x11, 0x4B; Enter-Text "12*8"; Picture "35e-quick-sum"; Press 0x0D; Pump 500
    Check "Ctrl and K works things out" ((Copied) -eq "96") (Copied)
    Check "and gives the keyboard back" ([Win]::GetForegroundWindow() -eq $behind.Handle) "window in front"
    Chord 0x11, 0x4B; Enter-Text "time in tokyo"; Picture "35f-quick-time"; Press 0x0D; Pump 500
    $there = [TimeZoneInfo]::ConvertTimeBySystemTimeZoneId([DateTime]::UtcNow, "UTC", "Tokyo Standard Time")
    Check "it knows the time elsewhere" ((Copied) -match "$($there.ToString('%h')):|$($there.ToString('HH')):") "$(Copied), there it's $there"
    Chord 0x11, 0x4B; Enter-Text "3+4"; Chord 0x11, 0x0D; Pump 500
    Check "Ctrl and Enter keeps a note of anything" ((Get-Locked "notes") -match "3\+4") (Get-Locked "notes")
    Chord 0x11, 0x4B; Enter-Text "show downloads"; Picture "35fa-quick-setting"; Press 0x0D; Pump 500
    Check "the quick bar flips a setting" ((Settings) -match "(?m)^downloads = hide") "settings file"
    Chord 0x11, 0x4B; Enter-Text "show downloads"; Press 0x0D; Pump 500
    Check "and flips it back" ((Settings) -match "(?m)^downloads = show") "settings file"
    Chord 0x11, 0x4B; Press 0x1B; Pump 900
    Check "Escape closes it" ([Win]::GetForegroundWindow() -eq $behind.Handle) "window in front"

    # a colour from the screen
    Set-Island "keys colour" "Ctrl + Alt + C"; Move-To $middle 520 300; Chord 0x11, 0x12, 0x43
    [Win]::Wheel(1); Pump 300; Picture "35g-pipette" 800; Click; Pump 900
    Check "a click picks the colour below it" ((Copied) -eq "#FFC49A") (Copied)
    Picture "35h-picked"
    Until { [DateTime]::Now -gt $soon.AddSeconds(63) } 70; Picture "35i-reminded"
    Shows "a reminder comes when it's time" 0 30
    Chord 0x11, 0x12, 0x4E; Pump 1200; Picture "35j-notes"
    Click-At -190 95 700; Click-At -190 95 700; Press 0x1B; Move-To $middle 600 1500

    # what was copied, off until someone wants it
    [System.Windows.Forms.Clipboard]::SetText("before"); Pump 800
    Set-Island "clipboard" "keep"; Set-Island "keys copied" "Ctrl + Alt + V"
    [System.Windows.Forms.Clipboard]::SetText("the first words"); Pump 800
    [System.Windows.Forms.Clipboard]::SetText("some others"); Pump 800
    Chord 0x11, 0x12, 0x56; Pump 1200; Picture "35b-copied"
    Click-At -60 152 900
    Check "a click copies it again" ([System.Windows.Forms.Clipboard]::GetText() -eq "the first words") ([System.Windows.Forms.Clipboard]::GetText())
    Move-To $middle 600 2500; Set-Island "clipboard" "off"

    # a real browser with a slow download, which goes on out of sight
    $slow = [powershell]::Create().AddScript({
      $l = New-Object System.Net.HttpListener; $l.Prefixes.Add("http://localhost:8753/"); $l.Start()
      while ($l.IsListening) {
        $c = $l.GetContext(); $r = $c.Response
        if ($c.Request.Url.AbsolutePath -eq "/end") { $r.Close(); $l.Stop(); break }
        if ($c.Request.Url.AbsolutePath -ne "/film") { $r.StatusCode = 404; $r.Close(); continue }
        $r.ContentType = "video/mp4"; $r.ContentLength64 = 200 * 65536
        $r.AddHeader("Content-Disposition", 'attachment; filename="island check.mp4"')
        $some = New-Object byte[] 65536
        try { foreach ($i in 1..200) { $r.OutputStream.Write($some, 0, $some.Length); $r.OutputStream.Flush(); Start-Sleep -Milliseconds 200 }; $r.Close() } catch {}
      }
    })
    $serves = $slow.BeginInvoke()
    $film = Join-Path (Join-Path $env:USERPROFILE "Downloads") "island check.mp4"
    $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
    function Browsers { @(Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }).Count }
    Check "no browser is open yet" ((Browsers) -eq 0) "$(Browsers) windows"
    $edges = Join-Path $scratch "edge"
    Start-Process $edge "--user-data-dir=`"$edges`" --no-first-run --no-default-browser-check --window-size=900,600 --window-position=60,300 http://localhost:8753/film"
    Until { (Get-ChildItem (Split-Path $film) -Filter *.crdownload -ErrorAction SilentlyContinue).Count -gt 0 }
    Until { [Win]::At($middle - 70, 20) -eq "Island" } 15; Pump 1200; Picture "36-download"; Shows "a download shows on the island" -70 20
    Pump 2500; Picture "36a-download-offer"
    $open = Browsers
    $window = (Get-Process msedge | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowHandle
    Set-Island "keys downloads" "Ctrl + Alt + D" 800; Chord 0x11, 0x12, 0x44; Pump 1200; Picture "36b-downloads"
    Click-At 146 63 1500; Picture "36c-download-hidden" 700
    Check "its browser can go out of sight" ($open -gt 0 -and (Browsers) -eq 0) "$open windows, then $(Browsers)"
    # with everything that belongs to it, such as its little list of downloads
    $all = [Win]::Seen(@(Get-Process msedge).Id)
    Check "and nothing of it stays" ($all -eq 0) "$all windows"
    $size = { (Get-ChildItem (Split-Path $film) -Filter *.crdownload | Measure-Object Length -Sum).Sum }
    $had = & $size; Until { (& $size) -gt $had } 10; $has = & $size
    Check "and goes on downloading" ($has -gt $had) "$had, then $has bytes"
    Press 0x1B; Move-To $middle 600 1200; Picture "36d-download-goes-on"
    Until { Test-Path $film } 90; Pump 1500; Picture "36e-download-done"
    Check "until all of it is there" ((Get-Item $film -ErrorAction SilentlyContinue).Length -eq 200 * 65536) "$((Get-Item $film -ErrorAction SilentlyContinue).Length) bytes"
    # Edge itself goes on without a window, as it likes to
    Until { -not [Win]::IsWindow($window) }
    Check "then the browser closes" ($window -ne 0 -and -not [Win]::IsWindow($window)) "window $window of $([Win]::All(@(Get-Process msedge -ErrorAction SilentlyContinue).Id))"
    Pump 3000; Chord 0x11, 0x12, 0x44; Pump 1200; Picture "36f-downloads-recent"
    Press 0x1B; Move-To $middle 600 800
    # waiting for it to stop could take forever, as it waits for someone itself
    try { $null = Invoke-WebRequest "http://localhost:8753/end" -UseBasicParsing -TimeoutSec 5 } catch {}
    $null = $slow.BeginStop($null, $null); Remove-Item $film -ErrorAction SilentlyContinue

    # the calendar without a link, and something typed into it
    Set-Island "calendar" "show"; Set-Island "keys page calendar" "Ctrl + Alt + K" 800
    Chord 0x11, 0x12, 0x4B; Pump 1200; Picture "36g-calendar"
    Enter-Text "lunch tomorrow at 1 @ Main Street 4"; Picture "36h-calendar-typed"
    Press 0x0D; Pump 1000; Picture "36i-calendar-added"
    Check "an event of your own is saved, and encrypted" ((Get-Locked "events") -match "lunch") "events: $((Get-Locked "events").Length) letters"
    Press 0x1B; Press 0x1B; Move-To $middle 600 800; Set-Island "calendar" "linked"

    # and the pages in the settings that are about all that
    Open-Settings; $corner = [Win]::Corner()
    Open-Page "Calendar"; Picture "37-settings-calendar" 700
    [System.Windows.Forms.Clipboard]::SetText("not a link"); Click-Setting "Calendar" 900
    Check "only the link of a calendar is one" (-not (Test-Path (Join-Path $env:APPDATA "Island\calendars.key"))) "calendars file"
    Open-Page "Loads"; Picture "37a-settings-downloads" 700
    Click-Setting "Toggle(Loads)"; Check "downloads can stay away" ((Settings) -match "(?m)^downloads = hide") "settings file"
    Click-Setting "Toggle(Loads)"; Check "and show again" ((Settings) -match "(?m)^downloads = show") "settings file"
    Press 0x1B; Pump 500; $behind.Activate(); Pump 300; Move-To $middle 600 800
  }

  if (Trying "first") {
    # something that fills the whole screen
    $film = New-Object System.Windows.Forms.Form -Property @{ Text = "Film"; FormBorderStyle = "None"; StartPosition = "Manual"; BackColor = [System.Drawing.Color]::FromArgb(150, 190, 230) }
    $film.Bounds = $screen
    $film.Show(); $film.Activate(); [System.Windows.Forms.Application]::DoEvents()
    $frames = @()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 2500) {
      [System.Windows.Forms.Application]::DoEvents()
      $frames += , (Look-At ($middle - 60) 0 120 14); Start-Sleep -Milliseconds 8
    }
    $kinds = 1; for ($i = 1; $i -lt $frames.Count; $i++) { if ([Win]::Differ($frames[$i - 1], $frames[$i]) -gt 20) { $kinds++ } }
    Shows "it disappears for a full-screen film" 0 4 "Film"
    Picture "32-film" 120
    $dark = 0; $last = $frames[-1]; for ($i = 0; $i -lt $last.Length; $i += 4) { if ($last[$i] -lt 200) { $dark++ } }
    Check "completely" ($dark -eq 0) "$dark pixels left"
    Check "and moves on its way out" ($kinds -ge 5) "$kinds different pictures of $($frames.Count)"
    $ask = Start-Process $Command 'ask "Now?"' -PassThru -WindowStyle Hidden; $null = $ask.Handle
    $done = $ask.WaitForExit(5000); if (-not $done) { $ask.Kill() }
    Check "it asks nothing meanwhile" ($done -and $ask.ExitCode -eq 2) "ended: $done"
    # someone goes on working elsewhere, and the film goes on as well
    $small = New-Object System.Windows.Forms.Form -Property @{ Text = "Small"; StartPosition = "Manual" }
    $small.SetBounds(40, 300, 360, 240); $small.Show(); $small.Activate(); Pump 2500
    Shows "it stays away while you work beside the film" 0 4 "Film"
    $own = [Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
    Set-Island "over" $own 200; $film.Activate(); Pump 3000
    Shows "it stays over the apps you want" 0 4; Picture "32a-over-a-film" 120
    Set-Island "over" "" 200; Pump 3000; Shows "and only over those" 0 4 "Film"
    $film.Text = ""; Pump 2500
    Shows "and so it does beside a game without a name" 0 4 ""
    $small.Close(); $film.Close(); $behind.Activate(); Pump 2500
    Shows "it comes back after the film" 0 4
    Picture "33-back" 120

    # hidden, until the pointer rests at the top edge
    Move-To $middle 600; Set-Island "shows" "hover"
    Shows "it hides if you like" 0 4 "Behind"
    Busy "sleeps while it hides" 100
    Move-To $middle 0 250; Shows "passing by doesn't bring it back" 0 4 "Behind"
    Move-To $middle 600 300; Move-To $middle 0 200; Click; Pump 1500
    Shows "nor does a click up there" 0 4 "Behind"
    Move-To $middle 600 300; Move-To $middle 0 1600; Picture "34-rested" 120
    Shows "resting at the edge does" 0 4
    Move-To $middle 600 1800; Shows "and it goes when you leave" 0 4 "Behind"
    $ask = Start-Process $Command 'ask "Deploy?" Yes No' -PassThru -WindowStyle Hidden; $null = $ask.Handle
    Pump 1800; Picture "34a-asks-anyway"; Shows "a question still comes out" 0 60
    if (-not $ask.HasExited) { $ask.Kill() }
    Pump 2500; Shows "and it hides again after that" 0 4 "Behind"
    Set-Island "shows" "always"; Shows "it can stay as well" 0 4
    Move-To $middle 8 500; Picture "34e-handle" 120
    Move-To $middle 22 400; Shows "a handle comes out below it" 0 22
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    Move-To $middle 14 700; Picture "34f-held" 120; [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Pump 900
    Shows "a nudge doesn't throw it" 0 4
    Move-To $middle 22 400; [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    Move-To $middle 8 100; Move-To $middle 0 120; Picture "34b-thrown" 120; [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Move-To $middle 600 1800; Picture "34c-gone" 120
    Shows "thrown at the edge it's gone" 0 4 "Behind"
    Check "until someone calls it, not for good" ((Settings) -match "shows = always") "settings file"
    Busy "sleeps while it's gone" 100
    Move-To $middle 0 1100; Picture "34d-together" 120; Pump 900
    Shows "resting at the edge calls it back" 0 4
    Move-To $middle 600 1500; Shows "and it stays then" 0 4
  }

  Busy "still sleeps after all that" 100
  $island.Refresh()
  Note ("memory: {0:N1} MB" -f ($island.PrivateMemorySize64 / 1MB))
  $island.Refresh(); & $Program --quit; $gone = $island.WaitForExit(5000)
  Check "it leaves when asked to" $gone "quit"
  $wrong = Join-Path $env:LOCALAPPDATA "Island\island.log"
  Check "nothing went wrong on the way" (-not (Test-Path $wrong)) "$(Get-Content $wrong -Tail 5 -ErrorAction SilentlyContinue)"

  if (Trying "crash") {
    # Windows brings it back if it's closed the hard way, once it ran for a minute
    $checks.gone = $null
    $island = Start-Process $Program -PassThru; $null = $island.Handle; Note "it has to run for a minute first"; Pump 65000
    [Win]::Crash($island.Handle); $fell = $island.WaitForExit(20000); $first = $island.Id
    Check "it can be made to crash" ($fell -and $island.ExitCode -eq 0xC0000374) ("exit code 0x{0:X8}" -f $island.ExitCode)
    $name = [IO.Path]::GetFileNameWithoutExtension($Program)
    Until { Get-Process $name -ErrorAction SilentlyContinue | Where-Object Id -ne $first } 45; Pump 3000
    $next = @(Get-Process $name -ErrorAction SilentlyContinue | Where-Object Id -ne $first)
    Check "and comes back by itself" ($next.Count -eq 1) "$($next.Count) running"
    Check "and says so in its log" ((Get-Content $wrong -Raw -ErrorAction SilentlyContinue) -match "Windows had to close it") "$(Get-Content $wrong -Tail 1 -ErrorAction SilentlyContinue)"
    Shows "and why on the island" 0 100
    Picture "39-came-back"
    if ($next) { $island = $next[0]; & $Program --quit; $null = $island.WaitForExit(5000) }
  }
} finally {
  $failed = Stop-Checks
  if ($music -and -not $music.HasExited) { $music.Kill() }
  if (-not $island.HasExited) { $island.Kill() }
  $behind.Close()
  $env:APPDATA = $before; $env:CLAUDE_CONFIG_DIR = $claudes; $env:CODEX_HOME = $codexs; $env:COPILOT_HOME = $copilots
  [Win]::Animate($animated)
}
exit $failed
