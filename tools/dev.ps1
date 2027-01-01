# Builds what's here and puts it in place of the island that's installed. It says it's a dev
# build, and the next release can be installed over it like over any other version.
param([string]$Kind = "release")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$app = "$env:LOCALAPPDATA\Programs\Island"
if (-not (Test-Path "$app\unins000.exe")) { throw "Install a release first: https://github.com/bluejutzu/island/releases" }

# the public half of the key releases are signed with, which is in every release too
$env:ISLAND_UPDATE_KEY = "38A0066175C678052F99481EA8F59FF9EAF1B7B62DF590E52C14CEA1AD0CE4C600090CE41645B7FFA2F4C824547E7F4917DDD771D8C38419577B5F6BAB56A273"
# with a + if something isn't committed
$env:ISLAND_BUILD = git -C $root describe --always --exclude "*" --dirty=+
$env:ISLAND_VERSION = $null
if (-not $env:ISLAND_GOOGLE_SECRET) { Write-Host "Without ISLAND_GOOGLE_SECRET, this build can't connect Google Calendar." }
Push-Location $root
try { cargo build --profile $Kind --locked --bins } finally { Pop-Location }
if ($LASTEXITCODE) { throw "It doesn't build." }

$running = { Get-Process island -ErrorAction SilentlyContinue | Where-Object Path -eq "$app\island.exe" }
if (& $running) { Start-Process "$app\island.exe" "--quit" -Wait }
for ($i = 0; (& $running) -and $i -lt 50; $i++) { Start-Sleep -Milliseconds 200 }
if (& $running) { throw "The island is still running. Right-click it and choose Quit, then try again." }
try {
  Copy-Item "$root\target\$Kind\island.exe" "$app\island.exe"
  Copy-Item "$root\target\$Kind\island-command.exe" "$app\bin\island.exe"
} finally { Start-Process "$app\island.exe" }
Write-Host "Island dev $env:ISLAND_BUILD is installed and running."
