# Signs one program with the certificate in ISLAND_CERTIFICATE.
param([Parameter(Mandatory)][string]$File)
$ErrorActionPreference = "Stop"
$bytes = [Convert]::FromBase64String($env:ISLAND_CERTIFICATE)
$certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($bytes, $env:ISLAND_CERTIFICATE_PASSWORD)
$servers = "http://timestamp.digicert.com", "http://timestamp.sectigo.com", "http://time.certum.pl"
foreach ($server in $servers * 2) {
  # with the time in it, the signature outlives the certificate
  try { Set-AuthenticodeSignature $File $certificate -HashAlgorithm SHA256 -TimestampServer $server | Out-Null } catch { Write-Host "$server`: $_" }
  $now = Get-AuthenticodeSignature $File
  if ($now.SignerCertificate.Thumbprint -eq $certificate.Thumbprint -and $now.TimeStamperCertificate) { exit 0 }
  Start-Sleep -Seconds 3
}
Write-Host "Couldn't sign $File."
exit 1
