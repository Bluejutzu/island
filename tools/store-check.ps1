# Installs the package for the Microsoft Store, updates and removes it, and looks at
# everything that works differently in one. The certificate is only made for this. It
# changes this account's installed programs, so it only runs on a test machine.
param([string]$Programs = "target\release", [string]$Pictures = "pictures")
if (-not $env:CI) { throw "Only for a test machine." }
$ErrorActionPreference = "Stop"
# the newer PowerShell can't do packages by itself
if ($PSVersionTable.PSEdition -eq "Core") { Import-Module Appx -UseWindowsPowerShell -WarningAction SilentlyContinue }
$work = Join-Path $env:RUNNER_TEMP ("store-" + [guid]::NewGuid())
New-Item -ItemType Directory $work, $Pictures -Force | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
. "$PSScriptRoot\checks.ps1"
function Wait-For($seconds, $what) { foreach ($i in 1..($seconds * 4)) { if (& $what) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, int[] r);
  public static int[] Size() { var r = new int[4]; GetClientRect(GetForegroundWindow(), r); return new[] { r[2], r[3] }; }
  public static string Front() { var s = new StringBuilder(200); GetWindowText(GetForegroundWindow(), s, 200); return s.ToString(); }
  public static P Corner() { var p = new P(); ClientToScreen(GetForegroundWindow(), ref p); return p; }
}
"@
[void][Win]::SetProcessDPIAware()
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function Picture($name) {
  $b = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $b.Save("$Pictures\$name.png"); $g.Dispose(); $b.Dispose()
}
function Click-At($x, $y, $down = 2) {
  [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 500
  [Win]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
  [Win]::mouse_event($down * 2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Press($key) { [Win]::keybd_event($key, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event($key, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 350 }

$who = "CN=Island Test"
$certificate = New-SelfSignedCertificate -Type Custom -Subject $who -KeyUsage DigitalSignature -CertStoreLocation "Cert:\CurrentUser\My" -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
Export-Certificate -Cert $certificate -FilePath "$work\test.cer" | Out-Null
$trusted = Import-Certificate -FilePath "$work\test.cer" -CertStoreLocation "Cert:\LocalMachine\TrustedPeople"
$signtool = (Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" | Select-Object -Last 1).FullName
foreach ($v in "0.0.1", "0.0.2") {
  Step "packs version $v" {
    & "$PSScriptRoot\store.ps1" -Version $v -To "$work\$v" -Programs $Programs -Name "Island.Test" -Publisher $who
    & $signtool sign /q /fd SHA256 /sha1 $certificate.Thumbprint "$work\$v\Island.msix"
    if ($LASTEXITCODE -ne 0) { throw "couldn't sign it" }
  }
}

function Package { Get-AppxPackage Island.Test }
function Running { @(Get-Process island -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*WindowsApps*Island.Test*" }).Count }
$command = "$env:LOCALAPPDATA\Microsoft\WindowsApps\island.exe"
$usual = "$env:APPDATA\Island"
$kept = "$work\kept"
if (Test-Path $usual) { Move-Item $usual $kept }
Start-Checks "Store package"
try {
  # as if the other one was there before
  New-Item -ItemType Directory $usual | Out-Null
  Set-Content "$usual\settings.txt" "guide = seen`nlog = detailed`nbounce = 0.10`nplaces = 1.50 2.50 Somewhere"
  Set-Content "$usual\notes.txt" "buy milk"
  $covers = "$env:LOCALAPPDATA\Island\pictures"
  New-Item -ItemType Directory $covers -Force | Out-Null
  Set-Content "$covers\0123456789abcdef" "a cover"
  Add-AppxPackage "$work\0.0.1\Island.msix"
  $family = (Package).PackageFamilyName
  Check "it installs" ([bool]$family) "$family $((Package).Version)"
  $own = "$env:LOCALAPPDATA\Packages\$family\LocalState"
  Start-Process "shell:AppsFolder\$family!Island"
  Check "it runs" (Wait-For 15 { (Running) -eq 1 }) "$(Running) running"
  Start-Sleep 3
  Check "and keeps running" ((Running) -eq 1) "$(Running) running"
  Check "it takes over the settings that were there" (Wait-For 5 { (Get-Content "$own\settings.txt" -Raw -ErrorAction SilentlyContinue) -match "bounce = 0\.10" }) $own
  Check "with what's personal locked" ((Test-Path "$own\notes.locked") -and (Test-Path "$own\personal.locked") -and -not (Select-String "$own\*.*" -Pattern "milk|Somewhere" -Quiet)) "$(Get-ChildItem $own -Name)"
  Check "and nothing of that stays behind as text" (Wait-For 5 { -not (Test-Path "$usual\notes.txt") -and -not (Test-Path $covers) -and (Get-Content "$usual\settings.txt" -Raw) -notmatch "Somewhere" }) "$(Get-ChildItem $usual, $covers -Name -ErrorAction SilentlyContinue) $(Get-Content "$usual\settings.txt" -Raw)"

  & $command --version | Tee-Object -Variable said | Out-Null
  Check "terminals have the command" ($said -like "island *") "$said"
  & $command push "Hello from the command"
  Check "which reaches it" ($LASTEXITCODE -eq 0) "exit code $LASTEXITCODE"
  # Claude Code starts its hooks in there
  $bash = "$env:ProgramFiles\Git\bin\bash.exe"
  $said = & $bash -lc "island --version" 2>&1
  Check "also in Git Bash" ("$said" -like "island *") "$said"
  $said = cmd /c "island --version" 2>&1
  Check "and in the old command line" ("$said" -like "island *") "$said"

  $middle = [int]($screen.Width / 2)
  Start-Sleep 5
  [void][Win]::SetCursorPos($middle, 6); Start-Sleep -Milliseconds 700
  Click-At $middle 6 8; Press 0x26; Press 0x26; Press 0x0D; Start-Sleep -Milliseconds 1500
  $corner = [Win]::Corner()
  Check "its settings open" ([Win]::Front() -like "*Island*" -or [Win]::Front() -like "*ettings*") ([Win]::Front())
  # everything in there is clicked by its name, see examples/places.rs. Nothing on these pages has to be scrolled to, only their names
  function Wheel($by) { [void][Win]::SetCursorPos($corner.X + 112, $corner.Y + 400); Start-Sleep -Milliseconds 300; [Win]::mouse_event(0x800, 0, 0, [BitConverter]::ToUInt32([BitConverter]::GetBytes(120 * $by), 0), [UIntPtr]::Zero); Start-Sleep -Milliseconds 700 }
  function Click-Setting($page, $what) {
    $wide, $high = [Win]::Size(); $free = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - $corner.Y
    $said = "" | & "$Programs\examples\places.exe" $wide $high $free $page 0 $what; if ($LASTEXITCODE) { Note "can't click it: $said"; return }
    $at = [int[]]($said -split " "); if ($what -like "Section(*") { Wheel 20; if ($at[0]) { Wheel (-$at[0]) } }
    Click-At ($corner.X + $at[2]) ($corner.Y + $at[3])
  }
  Click-Setting "Look" "Section(Updates)"; Picture "store-updates"
  Click-Setting "Look" "Section(General)"; Picture "store-general"
  $task = "HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\$family\Island"
  function State { (Get-ItemProperty $task -ErrorAction SilentlyContinue).State }
  Check "it doesn't start with Windows by itself" ((State) -ne 2) "state $(State)"
  Click-Setting "General" "Toggle(Start)"; Picture "store-starts"
  Check "but does if you want" (Wait-For 5 { (State) -eq 2 }) "state $(State)"
  Click-Setting "General" "Toggle(Start)"
  Check "and not any more" (Wait-For 5 { (State) -ne 2 }) "state $(State)"
  $run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
  Check "without an entry of its own" (-not (Get-ItemProperty $run -ErrorAction SilentlyContinue).Island) $run
  Click-Setting "Look" "Section(General)"
  Click-Setting "General" "Toggle(Tips)"
  Check "what you change is where others find it" (Wait-For 5 { (Get-Content "$own\settings.txt" -Raw) -match "tips = off" }) "$own\settings.txt"
  Check "and not where the other one keeps it" ((Get-Content "$usual\settings.txt" -Raw) -notmatch "tips") $usual

  Start-Process "island://connect/github"
  Check "a link reaches the one that runs" ((Wait-For 10 { Select-String -Path "$own\island.log" -SimpleMatch "a link asks to connect GitHub" -Quiet -ErrorAction SilentlyContinue }) -and (Running) -eq 1) "$(Running) running"
  Picture "store-link"

  Add-AppxPackage "$work\0.0.2\Island.msix" -ForceApplicationShutdown
  Check "the Store can update it" ((Package).Version -eq "1.0.2.0") (Package).Version
  Start-Process "island://connect/github"
  Check "and a link starts it again" (Wait-For 15 { (Running) -eq 1 }) "$(Running) running"
  Check "with its settings" ((Get-Content "$own\settings.txt" -Raw) -match "tips = off") "$own\settings.txt"

  Remove-AppxPackage (Package).PackageFullName
  Check "it goes away again" (Wait-For 20 { -not (Package) -and (Running) -eq 0 }) "$(Running) running"
  Check "with all it kept" (Wait-For 10 { -not (Test-Path $own) }) $own
} finally {
  $failed = Stop-Checks
  if (Package) { Remove-AppxPackage (Package).PackageFullName }
  Remove-Item $usual -Recurse -Force -ErrorAction SilentlyContinue
  if (Test-Path $kept) { Move-Item $kept $usual }
  Remove-Item "Cert:\LocalMachine\TrustedPeople\$($trusted.Thumbprint)", "Cert:\CurrentUser\My\$($certificate.Thumbprint)" -ErrorAction SilentlyContinue
}
exit $failed
