# SPDX-License-Identifier: GPL-3.0-or-later
# Run with PowerShell 7. Synthetic identities are held in memory only.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$owner=Get-Process -Id $PID
$before=$owner.PriorityClass
$owner.PriorityClass='Idle'
function New-DuoLoopIdentity([int]$slot) {
    $cert=$key=$raw=$null
    try {
        $key=[System.Security.Cryptography.ECDsa]::Create([System.Security.Cryptography.ECCurve+NamedCurves]::nistP256)
        $name=('hnh-p{0}.local' -f ($slot+1))
        $req=[System.Security.Cryptography.X509Certificates.CertificateRequest]::new(
            'CN='+$name,$key,[System.Security.Cryptography.HashAlgorithmName]::SHA256)
        $san=[System.Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new()
        $san.AddDnsName($name)
        $req.CertificateExtensions.Add($san.Build())
        $req.CertificateExtensions.Add([System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false,$false,0,$true))
        $req.CertificateExtensions.Add([System.Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new(
            [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,$true))
        $oids=[System.Security.Cryptography.OidCollection]::new()
        [void]$oids.Add([System.Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.'+($slot+1)))
        $req.CertificateExtensions.Add([System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($oids,$false))
        $now=[DateTimeOffset]::UtcNow
        $cert=$req.CreateSelfSigned($now.AddMinutes(-2),$now.AddMinutes(30))
        $raw=$key.ExportPkcs8PrivateKey()
        return @{cert=[Convert]::ToBase64String($cert.RawData);key=[Convert]::ToBase64String($raw)}
    } finally {
        if($raw){[Array]::Clear($raw,0,$raw.Length)}
        if($cert){$cert.Dispose()}
        if($key){$key.Dispose()}
    }
}
$child=$null
try {
    $si=[Diagnostics.ProcessStartInfo]::new()
    $si.FileName=Join-Path $env:ProgramFiles 'nodejs\node.exe'
    $si.ArgumentList.Add((Join-Path $PSScriptRoot 'essai.cjs'))
    $si.WorkingDirectory=$PSScriptRoot
    $si.UseShellExecute=$false
    $si.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $si.CreateNoWindow=$true
    $si.RedirectStandardInput=$si.RedirectStandardOutput=$si.RedirectStandardError=$true
    $si.StandardInputEncoding=[Text.UTF8Encoding]::new($false)
    $si.Environment.Clear()
    $si.Environment['SystemRoot']=$env:SystemRoot
    $si.Environment['PATH']=[Environment]::SystemDirectory
    $child=[Diagnostics.Process]::Start($si)
    $child.PriorityClass='Idle'
    $output=$child.StandardOutput.ReadToEndAsync()
    $errors=$child.StandardError.ReadToEndAsync()
    try {
        foreach($n in 0..1){
            $entry=New-DuoLoopIdentity ($n%2)
            try {$child.StandardInput.WriteLine((ConvertTo-Json -Compress -InputObject $entry))}
            finally {$entry.Clear()}
        }
    } finally {$child.StandardInput.Close()}
    if(!$child.WaitForExit(22000)){throw 'Loopback transport test timeout'}
    # Do not forward arbitrary child output, even on failure.
    $summary=$output.GetAwaiter().GetResult().Trim()
    if($child.ExitCode -ne 0 -or $errors.GetAwaiter().GetResult().Length -ne 0 -or $summary -cne '2 rôles, 16 transitions vérifiées par le garde local.'){
        throw ('Loopback transport test failed, stage '+$child.ExitCode)
    }
    Write-Output $summary
} finally {
    if($child){$child.Dispose()}
    $owner.PriorityClass=$before
}
