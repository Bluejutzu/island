# Runs the island on a real desktop, checks what Wine can't show, and takes pictures.
# On your own PC, quit the island first: tools\smoke.ps1 -Program target\release\island.exe
# Build the pretend music player first: cargo build --release --example fake_player
param(
  [string]$Program = "target\release\island.exe",
  [string]$Player = "target\release\examples\fake_player.exe",
  [string]$Pictures = "pictures"
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public static string At(int x, int y) { var s = new StringBuilder(200); GetWindowText(WindowFromPoint(new P { X = x, Y = y }), s, 200); return s.ToString(); }
}
"@
[void][Win]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $Pictures | Out-Null
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$middle = [int]($screen.Width / 2)
$failed = 0

function Picture($name) {
  $b = New-Object System.Drawing.Bitmap $screen.Width, 300
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $b.Save((Join-Path (Resolve-Path $Pictures) "$name.png")); $g.Dispose(); $b.Dispose()
}
function Check($what, $ok, $saw) {
  if (-not $ok) { $script:failed++ }
  Write-Host ("{0}  {1}  ({2})" -f $(if ($ok) { "ok    " } else { "FAILED" }), $what, $saw)
}
function Click($button = "left") {
  $down, $up = @{ left = 2, 4; right = 8, 16; middle = 32, 64 }[$button]
  [Win]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
  [Win]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
}
function Press($key) { [Win]::keybd_event($key, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event($key, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 350 }
# waits until the pretend player has heard something new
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
  $island.Refresh(); $before = $island.TotalProcessorTime.TotalMilliseconds
  Start-Sleep -Seconds 5; $island.Refresh()
  $used = $island.TotalProcessorTime.TotalMilliseconds - $before
  Check $what ($used -lt $limit) "$used ms of processor time in 5 s"
}
function Move-To($x, $y, $ms = 700) { [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds $ms }

# a light window behind it, so the shape and its shadow can be seen
$behind = New-Object System.Windows.Forms.Form -Property @{ Text = "Behind"; FormBorderStyle = "None"; StartPosition = "Manual"; BackColor = [System.Drawing.Color]::FromArgb(255, 196, 154) }
$behind.SetBounds(0, 0, $screen.Width, $screen.Height - 100)
$behind.Show(); $behind.Activate(); [System.Windows.Forms.Application]::DoEvents()

$front = [Win]::GetForegroundWindow()
$island = Start-Process $Program -PassThru
try {
  Move-To $middle 600 2500
  [System.Windows.Forms.Application]::DoEvents()
  Check "keeps running" (-not $island.HasExited) "exit code $($island.ExitCode)"
  Check "doesn't take the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
  Picture "1-rest"
  Check "the lip catches clicks" ([Win]::At($middle, 4) -eq "Island") ([Win]::At($middle, 4))
  Check "just below it they pass" ([Win]::At($middle, 40) -eq "Behind") ([Win]::At($middle, 40))

  Move-To $middle 60; Picture "2-near"
  Move-To $middle 6 400
  Click
  Start-Sleep -Milliseconds 90; Picture "3-opening"
  Start-Sleep -Milliseconds 1200; Picture "4-open"
  Check "opens on click" ([Win]::At($middle, 50) -eq "Island") ([Win]::At($middle, 50))
  Check "clicks pass beside it" ([Win]::At($middle - 230, 40) -eq "Behind") ([Win]::At($middle - 230, 40))
  Check "clicks pass through its shadow" ([Win]::At($middle, 84) -eq "Behind") ([Win]::At($middle, 84))
  Check "still hasn't taken the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
  Move-To $middle 600 1500; Picture "5-closed"
  Check "closes when you leave" ([Win]::At($middle, 50) -eq "Behind") ([Win]::At($middle, 50))
  Busy "sleeps while nothing moves" 100

  $log = Join-Path $env:TEMP "fake_player.txt"
  $music = Start-Process $Player -PassThru -WindowStyle Hidden -RedirectStandardOutput $log
  Heard "ready"
  Start-Sleep -Seconds 2; Picture "6-song"
  Check "the song shows by itself" ([Win]::At($middle - 120, 20) -eq "Island") ([Win]::At($middle - 120, 20))
  Busy "stays light while the bars dance" 500
  Move-To $middle 20; Click "middle"; Heard "pause"
  Start-Sleep -Milliseconds 1200; Picture "7-song-paused"
  Click "middle"; Heard "play"
  Click; Start-Sleep -Milliseconds 1200; Picture "8-player"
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
  Check "never took the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"
  Move-To $middle 600 1000
  $music.Kill(); Start-Sleep -Seconds 3
  Check "goes back when the player quits" ([Win]::At($middle - 120, 20) -eq "Behind") ([Win]::At($middle - 120, 20))

  Move-To $middle 6; Click "right"; Start-Sleep -Milliseconds 700
  Press 0x28; Press 0x27; Picture "12-menu"; Press 0x0D
  Move-To $middle 600 1500; Picture "13-timer"
  Check "a timer starts from the menu" ([Win]::At($middle - 50, 20) -eq "Island") ([Win]::At($middle - 50, 20))
  Move-To $middle 20; Click; Start-Sleep -Milliseconds 1200; Picture "14-timer-open"
  Move-To ($middle + 120) 46; Click; Move-To $middle 600 1500
  Check "and stops" ([Win]::At($middle - 60, 30) -eq "Behind") ([Win]::At($middle - 60, 30))
  $island.Refresh()
  Write-Host ("memory: {0:N1} MB" -f ($island.PrivateMemorySize64 / 1MB))
} finally {
  if ($music -and -not $music.HasExited) { $music.Kill() }
  if (-not $island.HasExited) { $island.Kill() }
  $behind.Close()
}
exit $failed
