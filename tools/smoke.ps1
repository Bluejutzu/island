# Runs the island on a real desktop, checks what Wine can't show, and takes pictures.
# On your own PC, quit the island first: tools\smoke.ps1 -Program target\release\island.exe
param([string]$Program = "target\release\island.exe", [string]$Pictures = "pictures")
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
  [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 90; Picture "3-opening"
  Start-Sleep -Milliseconds 1200; Picture "4-open"
  Check "opens on click" ([Win]::At($middle, 100) -eq "Island") ([Win]::At($middle, 100))
  Check "clicks pass beside it" ([Win]::At($middle - 230, 60) -eq "Behind") ([Win]::At($middle - 230, 60))
  Check "clicks pass through its shadow" ([Win]::At($middle, 128) -eq "Behind") ([Win]::At($middle, 128))
  Check "still hasn't taken the keyboard" ([Win]::GetForegroundWindow() -eq $front) "window in front"

  Move-To $middle 600 1500; Picture "5-closed"
  Check "closes when you leave" ([Win]::At($middle, 100) -eq "Behind") ([Win]::At($middle, 100))
  $before = $island.TotalProcessorTime.TotalMilliseconds
  Start-Sleep -Seconds 5; $island.Refresh()
  $used = $island.TotalProcessorTime.TotalMilliseconds - $before
  Check "sleeps while nothing moves" ($used -lt 100) "$used ms of processor time in 5 s"
  Write-Host ("memory: {0:N1} MB" -f ($island.PrivateMemorySize64 / 1MB))
} finally {
  if (-not $island.HasExited) { $island.Kill() }
  $behind.Close()
}
exit $failed
