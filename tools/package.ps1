# Builds everything a release consists of: the installer, the program alone, the
# signed file about them that installed islands look at, and their checksums.
# Needs PowerShell 7 and Inno Setup 6. The keys come from tools\keys.ps1 and are
# read from the environment. Without them nothing is signed, and that island
# doesn't update itself. The programs that went into the installer stay in $Programs, if
# that's given.
param([Parameter(Mandatory)][string]$Version, [string]$To = "dist", [string]$Kind = "release", [string]$Programs)
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "$Version isn't a version like 1.2.3." }
$root = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force $To | Out-Null
$To = (Resolve-Path $To).Path

$key = $null
if ($env:ISLAND_SIGNING_KEY) {
  $key = [System.Security.Cryptography.ECDsa]::Create()
  $read = 0
  $key.ImportPkcs8PrivateKey([Convert]::FromBase64String($env:ISLAND_SIGNING_KEY), [ref]$read)
  $q = $key.ExportParameters($false).Q
  # what installed islands check with
  $env:ISLAND_UPDATE_KEY = [Convert]::ToHexString($q.X) + [Convert]::ToHexString($q.Y)
}
$env:ISLAND_VERSION = $Version
Push-Location $root
try { cargo build --profile $Kind --locked --bins } finally { Pop-Location }

$keep = [bool]$Programs
if (-not $keep) { $Programs = Join-Path $To "programs" }
New-Item -ItemType Directory -Force $Programs | Out-Null
$Programs = (Resolve-Path $Programs).Path
$sign = Join-Path $PSScriptRoot "sign.ps1"
foreach ($p in "island.exe", "island-command.exe") {
  Copy-Item (Join-Path $root "target\$Kind\$p") $Programs
  if ($env:ISLAND_CERTIFICATE) { pwsh -NoProfile -File $sign (Join-Path $Programs $p) }
}

$inno = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $inno) { throw "Inno Setup 6 is missing: winget install JRSoftware.InnoSetup" }
$how = @("/Qp", "/O$To", "/DPrograms=$Programs")
if ($env:ISLAND_CERTIFICATE) { $how += "/DSigned", "/Sown=pwsh -NoProfile -File `$q$sign`$q `$f" }
& $inno @how (Join-Path $root "installer\island.iss")

Copy-Item (Join-Path $Programs "island.exe") (Join-Path $To "island.exe")
if (-not $keep) { Remove-Item $Programs -Recurse }
$files = @("Island-Setup.exe", "island.exe")
$sum = { (Get-FileHash (Join-Path $To $args[0]) -Algorithm SHA256).Hash.ToLower() }
if ($key) {
  $setup = Get-Item (Join-Path $To "Island-Setup.exe")
  $about = "version = $Version`nsize = $($setup.Length)`nsha256 = $(& $sum 'Island-Setup.exe')`n"
  $hash = [System.Security.Cryptography.HashAlgorithmName]::SHA256
  $signature = [Convert]::ToHexString($key.SignData([Text.Encoding]::UTF8.GetBytes($about), $hash)).ToLower()
  [IO.File]::WriteAllText((Join-Path $To "update.txt"), "${about}signature = $signature`n")
  $files += "update.txt"
}
$sums = $files | ForEach-Object { "$(& $sum $_)  $_`n" }
[IO.File]::WriteAllText((Join-Path $To "SHA256SUMS"), -join $sums)
Get-ChildItem $To | Format-Table Name, Length
