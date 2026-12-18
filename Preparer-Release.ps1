# PowerShell 7 sur Windows. Aucun acces reseau. La cle DPAPI reste hors du depot.
param([Parameter(Mandatory=$true)][string]$Cle,[string]$Moteur,[string]$BaseHnh)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$manifest=Get-Content -LiteralPath "$root\versions.json" -Raw | ConvertFrom-Json
$v=$manifest.launcher
if($v -notmatch '^\d+\.\d+\.\d+$' -or ([version]$v).ToString(3) -cne $v){throw 'Version invalide'}
if(!$Moteur){$Moteur="$root\moteur\target\x86_64-pc-windows-msvc\release\vodka.exe"}
$Moteur=(Resolve-Path -LiteralPath $Moteur).Path
if((Get-FileHash -LiteralPath $Moteur).Hash -cne $manifest.sha256){throw 'Verifier le moteur et versions.json'}
$bin=[IO.File]::ReadAllBytes($Moteur)
$ascii=[Text.Encoding]::ASCII.GetString($bin)
if(!$ascii.Contains($manifest.buildId) -or $ascii -match '(?i)[a-z]:[\\/]users[\\/]|github_pat_[a-z0-9_]{20,}|gh[pousr]_[a-z0-9]{25,}'){throw 'Identifiant absent ou donnees personnelles dans le moteur'}
$bin=$ascii=$null
$dist=Join-Path $root "dist\v$v"
$asset=Join-Path $dist 'HNH-GPT-Launcher.exe'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
& "$root\launcher\tests\Test-GptUpdate.ps1"
& "$root\launcher\compiler.ps1" -Version $v -Moteur $Moteur
$exe=Join-Path $root 'launcher\sortie\HNH GPT Launcher.exe'
if([Reflection.AssemblyName]::GetAssemblyName($exe).Version.ToString() -ne "$v.0"){throw 'Version assemblee incorrecte'}
$p=Start-Process -FilePath $exe -ArgumentList '--controle-paquet' -WindowStyle Hidden -PassThru -Wait
if($p.ExitCode -ne 0){throw 'Controle du moteur incorpore en echec'}
$key=[Security.Cryptography.RSA]::Create()
try{
    $secret=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Cle).Path),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    $key.FromXmlString([Text.Encoding]::UTF8.GetString($secret))
    if($key.ToXmlString($false) -cne [IO.File]::ReadAllText("$root\launcher\ressources\gpt-public.xml")){throw 'Cle de signature differente'}
    $data=[IO.File]::ReadAllBytes($exe)
    $alg=[Security.Cryptography.HashAlgorithmName]::SHA256
    $pad=[Security.Cryptography.RSASignaturePadding]::Pkcs1
    $sig=$key.SignData($data,$alg,$pad)
    if(!$key.VerifyData($data,$sig,$alg,$pad)){throw 'Signature invalide'}
    [IO.File]::WriteAllBytes($asset,$data)
    [IO.File]::WriteAllBytes($asset+'.sig',$sig)
}finally{
    if($secret){[Array]::Clear($secret,0,$secret.Length)}
    $key.Dispose()
}
& "$root\launcher\tests\Verifier-Paquet.ps1" -Fichier $asset -BaseHnh $BaseHnh
[IO.File]::WriteAllText("$dist\version.txt","v$v"+[char]10,[Text.Encoding]::ASCII)
$lines=foreach($name in 'HNH-GPT-Launcher.exe','HNH-GPT-Launcher.exe.sig','version.txt'){
    (Get-FileHash -LiteralPath "$dist\$name").Hash.ToLowerInvariant()+'  '+$name
}
[IO.File]::WriteAllLines("$dist\SHA256SUMS.txt",[string[]]$lines,[Text.Encoding]::ASCII)
"Paquet signe v$v valide. Moteur $($manifest.moteur)."
$lines
