# Makes the two keys releases are signed with and stores them as secrets of the
# repository. Run it once, on your own PC:
#
#   powershell -ExecutionPolicy Bypass -File tools\keys.ps1
#
# ISLAND_SIGNING_KEY      every installed island checks updates against its other half
# ISLAND_CERTIFICATE      signs the programs themselves, with its password in
# ISLAND_CERTIFICATE_PASSWORD
#
# With -To, they become files in that folder instead, to keep somewhere safe or to
# try things out. -From stores such files again. Whoever has them can release as you.
param(
  [string]$Repo = "bluejutzu/island",
  [string]$To,
  [string]$From,
  # Islands that are already installed stop updating when the key changes.
  [switch]$Replace
)
$ErrorActionPreference = "Stop"
$names = "ISLAND_SIGNING_KEY", "ISLAND_CERTIFICATE", "ISLAND_CERTIFICATE_PASSWORD"

if (-not $To) {
  $gh = Get-Command gh -ErrorAction SilentlyContinue
  if ($gh) { cmd /c "gh auth status >nul 2>&1"; if ($LASTEXITCODE -ne 0) { throw "Sign in first: gh auth login" } }
  if ($gh -and -not $Replace) {
    $have = @(& gh secret list --repo $Repo | ForEach-Object { ($_ -split "\s+")[0] })
    if ($LASTEXITCODE -ne 0) { throw "Couldn't look at the secrets of $Repo." }
    if ($have -contains $names[0]) {
      throw "$Repo already has a key. With a new one, islands that are already installed can't update any more. Add -Replace if that's what you want."
    }
  }
}

$made = @{}
if ($From) {
  foreach ($n in $names) { $made[$n] = (Get-Content (Join-Path $From "$n.txt") -Raw).Trim() }
} else {
  $how = New-Object System.Security.Cryptography.CngKeyCreationParameters
  $how.ExportPolicy = [System.Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
  $key = [System.Security.Cryptography.CngKey]::Create([System.Security.Cryptography.CngAlgorithm]::ECDsaP256, $null, $how)
  $made[$names[0]] = [Convert]::ToBase64String($key.Export([System.Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob))

  $random = New-Object byte[] 24
  $dice = [System.Security.Cryptography.RandomNumberGenerator]::Create(); $dice.GetBytes($random)
  $password = [Convert]::ToBase64String($random)
  $file = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString() + ".pfx")
  $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Island (bluejutzu)" `
    -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy Exportable `
    -NotAfter (Get-Date).AddYears(10) -CertStoreLocation Cert:\CurrentUser\My
  try {
    $secret = ConvertTo-SecureString $password -AsPlainText -Force
    Export-PfxCertificate -Cert $certificate -FilePath $file -Password $secret | Out-Null
    $made[$names[1]] = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
    $made[$names[2]] = $password
  } finally {
    if (Test-Path $file) { Remove-Item $file }
    Remove-Item "Cert:\CurrentUser\My\$($certificate.Thumbprint)" -DeleteKey
  }
}

if ($To) {
  New-Item -ItemType Directory -Force $To | Out-Null
  foreach ($n in $names) { [IO.File]::WriteAllText((Join-Path (Resolve-Path $To) "$n.txt"), $made[$n]) }
  Write-Host "The keys are in $To. Keep them to yourself."
  return
}
foreach ($n in $names) {
  if ($gh) {
    $made[$n] | & gh secret set $n --repo $Repo
    if ($LASTEXITCODE -ne 0) { throw "Couldn't store $n." }
  } else {
    Set-Clipboard $made[$n]
    Start-Process "https://github.com/$Repo/settings/secrets/actions/new"
    Read-Host "$n is on the clipboard. Give the new secret that name, paste, save it, then press Enter here"
  }
}
if (-not $gh) { Set-Clipboard " " }
Write-Host "Done. Releases are signed from now on: https://github.com/$Repo/actions/workflows/release.yml"
