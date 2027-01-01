# Installs the island, lets it update itself, tries to trick it, and uninstalls it,
# with keys and a download page that only exist for this. It changes this account's
# installed programs, so it only runs on a test machine.
param([string]$Kind = "release")
if (-not $env:CI) { throw "Only for a test machine." }
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$work = Join-Path $env:RUNNER_TEMP ("install-" + [guid]::NewGuid())
New-Item -ItemType Directory $work | Out-Null
. "$PSScriptRoot\checks.ps1"

# the oldest PowerShell there is has to do
Step "makes keys, only for this" {
  powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\keys.ps1" -To "$work\keys"
  if ($LASTEXITCODE -ne 0) { throw "no keys" }
}
foreach ($f in Get-ChildItem "$work\keys") { Set-Item "env:$($f.BaseName)" (Get-Content $f -Raw) }
$env:ISLAND_RELEASES = "http://localhost:8377"
foreach ($v in 1, 2) { Step "builds version 0.0.$v" { & "$PSScriptRoot\package.ps1" -Version "0.0.$v" -To "$work\$v" -Kind $Kind } }

$site = "$work\site"
New-Item -ItemType Directory "$site\latest\download", "$site\download\v0.0.2", "$site\download\v0.0.9" | Out-Null
$server = Start-Process python -ArgumentList "-u", "-m", "http.server", "8377", "--bind", "127.0.0.1", "--directory", $site -PassThru -WindowStyle Hidden -RedirectStandardError "$work\log.txt"
function Asked($for) { @(Select-String -Path "$work\log.txt" -SimpleMatch $for).Count }
function Wait-For($seconds, $what) { foreach ($i in 1..$seconds) { if (& $what) { return $true }; Start-Sleep 1 }; $false }

$app = "$env:LOCALAPPDATA\Programs\Island"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$list = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{5B1E1C6E-7D0B-4C53-9B1C-2C8E7B5D1A90}_is1"
function Installed { if (Test-Path "$app\bin\island.exe") { & "$app\bin\island.exe" --version } }
function Running { @(Get-Process island -ErrorAction SilentlyContinue | Where-Object Path -EQ "$app\island.exe").Count }
$links = "HKCU:\Software\Classes\island"
function Heard-Link($name) { [bool](Select-String -Path "$env:LOCALAPPDATA\Island\island.log" -SimpleMatch "a link asks to connect $name" -Quiet -ErrorAction SilentlyContinue) }
function Folders { (Get-ItemProperty HKCU:\Environment).Path }
function Restart-Island {
  $p = Start-Process "$app\island.exe" "--quit" -PassThru; [void]$p.WaitForExit(10000)
  [void](Wait-For 15 { (Running) -eq 0 })
  Start-Process "$app\island.exe"
}
# only for the program itself: -Wait would wait for the island it starts as well
function Start-Setup($file, $more) {
  $p = Start-Process $file (@("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART") + $more) -PassThru
  $null = $p.Handle
  if (-not $p.WaitForExit(60000)) { $p.Kill(); return "still running" }
  $p.ExitCode
}
function Tamper($path, $at) { $b = [IO.File]::ReadAllBytes($path); $b[$at] = $b[$at] -bxor 1; [IO.File]::WriteAllBytes($path, $b) }
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point 300, 500
New-Item -ItemType Directory -Force "$root\pictures" | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Mouse {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  public static void Click(int x, int y) {
    SetCursorPos(x, y); Thread.Sleep(150);
    mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(4, 0, 0, 0, IntPtr.Zero);
    Thread.Sleep(100); SetCursorPos(300, 500);
  }
}
"@
function Shot($name) {
  $b = New-Object Drawing.Bitmap 1024, 200; $g = [Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$root\pictures\$name.png")
}

Start-Checks "Installer"
try {
  $settings = "$env:APPDATA\Island\settings.txt"
  New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
  Set-Content $settings "guide = seen`nupdates = auto"
  if (-not (Test-Path $run)) { New-Item $run | Out-Null }
  New-ItemProperty $run -Name Island -Value '"C:\Downloads\island.exe"' -Force | Out-Null

  # someone changed the file about the newest version
  (Get-Content "$work\2\update.txt" -Raw) -replace "0\.0\.2", "0.0.9" | Set-Content "$site\latest\download\update.txt" -NoNewline
  Copy-Item "$work\2\Island-Setup.exe" "$site\download\v0.0.9"
  $code = Start-Setup "$work\1\Island-Setup.exe" "/LOG=$work\setup.txt"
  Check "it installs without asking anything" ($code -eq 0) "exit code $code"
  Check "the command is there" ((Installed) -eq "island 0.0.1") (Installed)
  Check "it runs afterwards" (Wait-For 10 { (Running) -eq 1 }) "$(Running) running"
  Check "Windows lists it" ((Get-ItemProperty $list -ErrorAction SilentlyContinue).DisplayVersion -eq "0.0.1") $list
  Check "terminals find the command" ((Folders) -like "*$app\bin*") (Folders)
  Check "it starts from its new place" (Wait-For 10 { (Get-ItemProperty $run).Island -eq "`"$app\island.exe`"" }) (Get-ItemProperty $run).Island
  $about = (Get-Item "$app\island.exe").VersionInfo
  Check "it says which version it is" ($about.ProductVersion -eq "0.0.1") "$($about.ProductName) $($about.ProductVersion)"
  foreach ($f in "$work\1\Island-Setup.exe", "$app\island.exe", "$app\bin\island.exe", "$app\unins000.exe") {
    $s = Get-AuthenticodeSignature $f
    Check "signed: $(Split-Path $f -Leaf)" ($s.SignerCertificate.Subject -like "*Island*" -and $s.TimeStamperCertificate -and $s.Status -ne "HashMismatch") "$($s.SignerCertificate.Subject), $($s.Status)"
  }
  Check "it looks for updates" (Wait-For 40 { (Asked "update.txt") -ge 1 }) "$(Asked 'update.txt') times"
  Start-Sleep 5
  Check "but doesn't believe a changed file" ((Asked "Island-Setup.exe") -eq 0) "$(Asked 'Island-Setup.exe') downloads"

  # or the installer itself
  Copy-Item "$work\2\update.txt" "$site\latest\download\update.txt"
  Copy-Item "$work\2\Island-Setup.exe" "$site\download\v0.0.2"
  Tamper "$site\download\v0.0.2\Island-Setup.exe" 700000
  Restart-Island
  Check "it downloads a new version" (Wait-For 40 { (Asked "v0.0.2/Island-Setup.exe") -ge 1 }) "$(Asked 'Island-Setup.exe') downloads"
  Start-Sleep 8
  Check "but doesn't install a changed one" ((Installed) -eq "island 0.0.1" -and (Running) -eq 1) "$(Installed), $(Running) running"

  Copy-Item "$work\2\Island-Setup.exe" "$site\download\v0.0.2" -Force
  # someone who wants to be asked: one click gets it, and it waits for the restart
  Set-Content $settings "guide = seen`nupdates = tell`nnotes = 10"
  $before = Asked "v0.0.2/Island-Setup.exe"
  Restart-Island
  $middle = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width / 2
  # each click gets time to work, as another one on the next note would restart it
  $asked = { (Asked "v0.0.2/Island-Setup.exe") -gt $before }
  $click = { [Mouse]::Click($middle, 20); Wait-For 5 $asked }
  Start-Sleep 14
  Check "a click on the note gets it" (Wait-For 6 $click) "$((Asked 'v0.0.2/Island-Setup.exe') - $before) downloads"
  Start-Sleep 6
  Check "and it waits to be restarted" ((Installed) -eq "island 0.0.1" -and (Running) -eq 1) "$(Installed), $(Running) running"
  Shot "update-waits"
  Set-Content $settings "guide = seen`nupdates = auto`nlog = detailed"
  Restart-Island
  Check "it installs a genuine one by itself" (Wait-For 60 { (Installed) -eq "island 0.0.2" }) (Installed)
  Check "and comes back" (Wait-For 15 { (Running) -eq 1 }) "$(Running) running"
  Start-Sleep 2
  & "$app\bin\island.exe" push "Hello from the command"
  Check "the command reaches it" ($LASTEXITCODE -eq 0) "exit code $LASTEXITCODE"
  Check "links go to it" ((Get-ItemProperty "$links\shell\open\command" -ErrorAction SilentlyContinue).'(default)' -eq "`"$app\island.exe`" `"%1`"") $links
  Start-Process "island://connect/github"
  Check "a link reaches the one that runs" ((Wait-For 10 { Heard-Link "GitHub" }) -and (Running) -eq 1) "$(Running) running"
  Shot "link-asks"
  Check "the settings survived" ((Get-Content $settings -Raw) -match "updates = auto") $settings
  Check "the command is on the path only once" (([regex]::Matches((Folders), [regex]::Escape("$app\bin"))).Count -eq 1) (Folders)

  $code = Start-Setup "$app\unins000.exe" "/LOG=$work\uninstall.txt"
  Check "it uninstalls" (Wait-For 20 { -not (Test-Path $app) }) "exit code $code"
  Check "it's gone from memory" (@(Get-Process island -ErrorAction SilentlyContinue).Count -eq 0) "processes"
  Check "from the list" (-not (Test-Path $list)) $list
  Check "links go nowhere" (-not (Test-Path $links)) $links
  Check "from the path" ((Folders) -notlike "*Programs\Island*") (Folders)
  Check "and from the start of Windows" (-not (Get-ItemProperty $run).Island) (Get-ItemProperty $run).Island
  Check "but keeps the settings" (Test-Path $settings) $settings
} finally {
  $failed = Stop-Checks
  Get-Content "$work\setup.txt" -Tail 25 -ErrorAction SilentlyContinue
  Get-Content "$work\log.txt" -ErrorAction SilentlyContinue
  Get-Process island -ErrorAction SilentlyContinue | Where-Object Path -EQ "$app\island.exe" | Stop-Process
  Stop-Process $server
  Remove-Item "$work\keys" -Recurse
}
exit $failed
