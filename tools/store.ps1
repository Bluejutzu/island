# Makes Island.msix for the Microsoft Store from programs that are built already:
#   tools\store.ps1 -Version 1.2.3 -To dist
# Who it's from is on the page "Product identity" of the Partner Center. The Store signs
# it, so it isn't signed here. Needs the Windows SDK.
param(
  [Parameter(Mandatory)][string]$Version,
  [string]$To = "dist",
  [string]$Programs = "target\release",
  [string]$Name = $env:ISLAND_STORE_NAME,
  [string]$Publisher = $env:ISLAND_STORE_PUBLISHER,
  [string]$PublisherName = $env:ISLAND_STORE_PUBLISHER_NAME,
  [string]$Title = $env:ISLAND_STORE_TITLE
)
$ErrorActionPreference = "Stop"
if ($Version -notmatch '^(\d+)\.(\d+)\.(\d+)$') { throw "$Version isn't a version like 1.2.3." }
# the Store wants no 0 in front and a 0 at the end, so its versions are one ahead
$packed = "$([int]$Matches[1] + 1).$($Matches[2]).$($Matches[3]).0"
if (-not $Name -or -not $Publisher) {
  Write-Host "No identity from the Partner Center, so this one is only for trying it."
  $Name = "Island.Test"; $Publisher = "CN=Island Test"
}
if (-not $PublisherName) { $PublisherName = "Bluejutzu" }
if (-not $Title) { $Title = "Island" }
$root = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force $To | Out-Null
$To = (Resolve-Path $To).Path

$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$kit = Get-ChildItem "$kits\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $kit) { throw "The Windows SDK is missing: winget install Microsoft.WindowsSDK.10.0.26100" }
function Run($tool) {
  $said = & (Join-Path $kit.DirectoryName $tool) @args 2>&1
  if ($LASTEXITCODE -ne 0) { $said | Write-Host; throw "$tool failed." }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ("island-store-" + [guid]::NewGuid())
$all = Join-Path $work "all"
New-Item -ItemType Directory "$all\bin" | Out-Null
try {
  Copy-Item (Join-Path $Programs "island.exe") $all
  Copy-Item (Join-Path $Programs "island-command.exe") "$all\bin\island.exe"
  Copy-Item "$root\store\pictures" $all -Recurse
  Copy-Item "$root\LICENSE" "$all\LICENSE.txt"
  Copy-Item "$root\THIRD-PARTY.txt" $all
  $manifest = [IO.File]::ReadAllText("$root\store\AppxManifest.xml")
  foreach ($part in @{ NAME = $Name; PUBLISHER = $Publisher; VERSION = $packed; TITLE = $Title; PUBLISHER_NAME = $PublisherName }.GetEnumerator()) {
    $manifest = $manifest.Replace("@$($part.Key)@", [Security.SecurityElement]::Escape($part.Value))
  }
  [IO.File]::WriteAllText("$all\AppxManifest.xml", $manifest)
  # says which picture is for which size
  Run makepri.exe createconfig /cf "$work\pictures.xml" /dq en-US /pv 10.0.0 /o
  Run makepri.exe new /pr $all /cf "$work\pictures.xml" /mn "$all\AppxManifest.xml" /of "$all\resources.pri" /o
  Run makeappx.exe pack /d $all /p "$To\Island.msix" /o
} finally {
  Remove-Item $work -Recurse -Force
}
Write-Host "$To\Island.msix is $Name $packed from $Publisher"
