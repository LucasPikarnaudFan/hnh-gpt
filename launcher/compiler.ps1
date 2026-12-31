# Compilation locale de HNH GPT Launcher (WPF .NET Framework 4.8)
param([switch]$DuoLocal,[string]$Version="",[string]$Moteur="",[string]$TestSource="",[string]$Sortie="")
$ErrorActionPreference="Stop"
$manifest=Get-Content -LiteralPath "$PSScriptRoot\..\versions.json" -Raw | ConvertFrom-Json
if(!$Version){$Version=$manifest.launcher}
if(!$Moteur){$Moteur="$PSScriptRoot\..\moteur\target\x86_64-pc-windows-msvc\release\vodka.exe"}
if($manifest.moteur -notmatch '^\d+\.\d+\.\d+( RC[1-9][0-9]*)?$'){throw 'Version moteur invalide'}
$Moteur=(Resolve-Path -LiteralPath $Moteur).Path
$mhash=(Get-FileHash -LiteralPath $Moteur).Hash
if($mhash -ne $manifest.sha256){Write-Warning "Moteur local different de la distribution officielle. Empreinte retenue $mhash"}
if($Version -notmatch '^\d+\.\d+\.\d+$'){throw 'Version invalide'}
if(!$Sortie){$Sortie=Join-Path $PSScriptRoot 'sortie'}
$csc=$null
foreach($edition in 'Community','BuildTools','Professional','Enterprise'){
    $path="C:\Program Files\Microsoft Visual Studio\2022\$edition\MSBuild\Current\Bin\Roslyn\csc.exe"
    if(Test-Path -LiteralPath $path){$csc=$path;break}
}
if(!$csc){throw "Installer Roslyn dans Visual Studio 2022."}
$fw=Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
$refs='mscorlib','System','System.Core','System.Web.Extensions','System.Xml','System.Xaml','System.Drawing','System.Management','System.IO.Compression','System.IO.Compression.FileSystem','System.Security','System.Numerics','WPF\WindowsBase','WPF\PresentationCore','WPF\PresentationFramework'
New-Item -ItemType Directory -Force -Path $Sortie | Out-Null
$r=Join-Path $PSScriptRoot 'ressources'
$archive=Join-Path $Sortie 'moteur.gz'
$stream=[IO.File]::Create($archive)
try {
    $z=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionLevel]::Optimal)
    try{
        $f=[IO.File]::OpenRead($Moteur)
        try{$f.CopyTo($z)}finally{$f.Dispose()}
    }finally{$z.Dispose()}
}finally{$stream.Dispose()}
$target4=Join-Path $PSScriptRoot '..\r4\sortie\moteur\target'
$exe4=Join-Path $target4 'x86_64-pc-windows-msvc\release\vodka.exe'
$hash4=(Get-FileHash -LiteralPath $exe4).Hash
if(!$DuoLocal -and $hash4 -ne $manifest.soloR4.sha256){throw 'Empreinte PC43 R4 invalide'}
# La même paire est livrée à tous les joueurs. Seules les empreintes des fichiers publics entrent dans le launcher.
$online=@()
$clesOnline=@()
foreach($nom in 'hnh-online.exe','hnh_online.dll'){
    $file=Join-Path "$PSScriptRoot\..\online\sortie" $nom
    $sum=(Get-FileHash -LiteralPath $file).Hash
    if(!$DuoLocal -and $manifest.online.$nom -cne $sum){throw "Empreinte HNH Online invalide pour $nom"}
    $clesOnline+=$sum
    $temp=Join-Path $Sortie "$nom.gz"
    $f=[IO.File]::OpenRead($file)
    try{
        $gz=[IO.Compression.GZipStream]::new([IO.File]::Create($temp),[IO.Compression.CompressionLevel]::Optimal)
        try{$f.CopyTo($gz)}finally{$gz.Dispose()}
    }finally{$f.Dispose()}
    $online+="/resource:$temp,online.$nom.gz"
}
# Le kit solo est incorporé au launcher. Les chemins de sortie ne proviennent jamais du PC du joueur.
$r8=Join-Path $PSScriptRoot '..\online\r8'
$r8exe=Join-Path $r8 'sortie\vodka.exe'
$sha8=(Get-FileHash -LiteralPath $r8exe).Hash
if(!$DuoLocal -and $sha8 -cne $manifest.onlineR8.sha256){throw 'Empreinte R8 PC incorrecte'}
$temp=Join-Path $Sortie 'r8.gz'
$stream=[IO.File]::OpenRead($r8exe)
try{
    $gz=[IO.Compression.GZipStream]::new([IO.File]::Create($temp),[IO.Compression.CompressionLevel]::Optimal)
    try{$stream.CopyTo($gz)}finally{$gz.Dispose()}
}finally{$stream.Dispose()}
$online+="/resource:$temp,online.r8.gz"
$online+="/resource:$r8\reglages-xs.txt,r8.reglages"
$online+="/resource:$r8\shader-index.txt,r8.catalogue"
$rendus8=@{}
foreach($ligne in Get-Content -LiteralPath "$r8\shader-index.txt"){
    if($ligne -cnotmatch '^([0-9A-F]{64}) [01] ([a-z0-9_./-]+)$'){throw "Programme R8 inconnu $ligne"}
    $hash=$Matches[1];$nom=$Matches[2]
    if($nom.Split('/') -contains '..' -or $nom.StartsWith('/') -or $rendus8.ContainsKey($nom)){throw 'Chemin R8 interdit'}
    $rendus8[$nom]=$true
    $fichier=Join-Path "$r8\sortie\shader-replace" $nom
    if((Get-FileHash -LiteralPath $fichier).Hash -cne $hash){throw "Programme R8 incorrect $nom"}
    $online+="/resource:$fichier,r8.rendu.$nom"
}
if($rendus8.Count -ne 211){throw 'Catalogue de rendu R8 incomplet'}
$resourcesMods=@()
$hashesMods=@()
$nomsMods=@('VODKA/vodka.exe','menu/shvi/shvi_core.dll','menu/shvi/plugins/trainer.asi','menu/shvi/trainer_models.txt','menu/shvi/natives/1794606036.json','menu/shvi/LICENCE-GPL-3.0.txt')
if($manifest.mods.Count -ne $nomsMods.Count){throw 'Inventaire du kit de mods incomplet'}
for($i=0;$i -lt $nomsMods.Count;$i++){
    $nom=$nomsMods[$i]
    if($nom -cne $manifest.mods[$i].nom){throw 'Chemin du kit de mods incorrect'}
    $file=if($i -eq 0){"$PSScriptRoot\..\mods\moteur\sortie\vodka.exe"}else{Join-Path "$PSScriptRoot\..\mods\menu\sortie" $nom.Substring(5)}
    $sum=(Get-FileHash -LiteralPath $file).Hash
    if(!$DuoLocal -and $sum -cne $manifest.mods[$i].sha256){throw "Empreinte invalide $nom"}
    $gzMods=Join-Path $Sortie "mods-$i.gz"
    $stream=[IO.File]::Create($gzMods)
    try{
        $z=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionLevel]::Optimal)
        try{
            $f=[IO.File]::OpenRead($file)
            try{$f.CopyTo($z)}finally{$f.Dispose()}
        }finally{$z.Dispose()}
    }finally{$stream.Dispose()}
    $resourcesMods+="/resource:$gzMods,mods.$i"
    $hashesMods+='"'+$sum+'  '+$nom+'"'
}
$resources4=@()
$shaders4=@()
foreach($item in $manifest.soloR4.programmes){
    $nom=$item.nom
    if($nom -cnotmatch '^[0-9a-f]{16}\.compute\.(dxil|cbvs|srvs|tsrvs|tuavs)$'){throw 'Nom de programme R4 invalide'}
    $file4=Join-Path $target4 "shader-replace\$nom"
    $sum4=(Get-FileHash -LiteralPath $file4).Hash
    if(!$DuoLocal -and $sum4 -ne $item.sha256){throw "Programme R4 différent $nom"}
    $resources4+="/resource:$file4,r4.$nom"
    $shaders4+='"'+$sum4+'  '+$nom+'"'
}
if(($shaders4 | Sort-Object -Unique).Count -ne 20){throw 'Inventaire R4 incomplet'}
$archive4=Join-Path $Sortie 'solo-r4.gz'
$stream=[IO.File]::Create($archive4)
try {
    $z=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionLevel]::Optimal)
    try{
        $f=[IO.File]::OpenRead($exe4)
        try{$f.CopyTo($z)}finally{$f.Dispose()}
    }finally{$z.Dispose()}
}finally{$stream.Dispose()}
$commun=$manifest.duos[0].sha256
$probe=Join-Path $r 'HNH-Config.exe'
if($DuoLocal){
    $commun=(Get-FileHash "$PSScriptRoot\..\duo\sortie\42\vodka.exe").Hash
    $probe="$PSScriptRoot\..\duo\sortie\42\Outils\HNH-Config.exe"
}
$probeHash=(Get-FileHash -LiteralPath $probe).Hash
if(!$DuoLocal -and $probeHash -ne $manifest.sonde){throw 'Empreinte de la sonde PC non conforme'}

function Get-EditionHash([string]$rev){
    if($DuoLocal){return (Get-FileHash "$PSScriptRoot\..\duo\sortie\$rev\vodka.exe").Hash}
    return ($manifest.duos | Where-Object revision -eq $rev).sha256
}
# Les outils de mesure sont fournis intégralement en source, sans trace de partie.
function New-AnalyseArchive([string]$name){
    $path=Join-Path $Sortie "$name.pyz"
    $out=[IO.File]::Create($path)
    try{
        $zip=[IO.Compression.ZipArchive]::new($out,[IO.Compression.ZipArchiveMode]::Create,$true)
        try{
            foreach($f in (Get-ChildItem -LiteralPath "$PSScriptRoot\analyses\$name" -File | Sort-Object Name)){
                if($f.Extension -notin '.py','.json','.md','.html','.txt','.csv'){throw 'Type de source inattendu'}
                $entry=$zip.CreateEntry($f.Name)
                $entry.LastWriteTime=[DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
                $stream=$entry.Open()
                try{$octets=[IO.File]::ReadAllBytes($f.FullName);$stream.Write($octets,0,$octets.Length)}finally{$stream.Dispose()}
            }
        }finally{$zip.Dispose()}
    }finally{$out.Dispose()}
    return $path
}
$hunter=New-AnalyseArchive 'hunter'
$bilan=New-AnalyseArchive 'bilan'
$diag=if($DuoLocal){"$PSScriptRoot\..\duo\sortie\r2\vodka.exe"}else{"$PSScriptRoot\..\duo\target\r2\vodka.exe"}
$diagHash=(Get-FileHash -LiteralPath $diag).Hash
if(!$DuoLocal -and $diagHash -ne $manifest.diagnostic.sha256){throw 'Moteur de diagnostic différent'}
$r2=Join-Path $Sortie 'c23r2.gz'
$stream=[IO.File]::Create($r2)
try{
    $z=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionLevel]::Optimal)
    try{
        $f=[IO.File]::OpenRead($diag)
        try{$f.CopyTo($z)}finally{$f.Dispose()}
    }finally{$z.Dispose()}
}finally{$stream.Dispose()}
$assembly=Join-Path $Sortie 'Version.cs'
@"
using System.Reflection;
[assembly: AssemblyTitle("HNH GPT Launcher")]
[assembly: AssemblyProduct("HNH GPT Launcher")]
[assembly: AssemblyCompany("HNH GPT")]
[assembly: AssemblyDescription("Lanceur local avec profils et mises a jour signees")]
[assembly: AssemblyCopyright("GPL-3.0")]
[assembly: AssemblyVersion("$Version.0")]
[assembly: AssemblyFileVersion("$Version.0")]
[assembly: AssemblyInformationalVersion("$Version")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]
namespace Hnh { internal static class EmpreinteXS { internal const string Moteur="$sha8"; } }
namespace Hnh { internal static class OnlineEmpreintes { internal static string Programme="$($clesOnline[0])",Bibliotheque="$($clesOnline[1])"; } }
namespace Hnh { internal static class PaquetPublic { internal const string Moteur="$($manifest.moteur)"; internal const string Sha="$mhash"; internal const string Commun="$commun"; internal const string Sonde="$probeHash"; internal const string Pc43="$(Get-EditionHash '43')"; internal static readonly string[] Mods={$($hashesMods -join ',')}; internal const string R4="$hash4"; internal static readonly string[] ProgrammesR4={$($shaders4 -join ',')}; internal const string R3="$(Get-EditionHash '43r3')"; } }
namespace Hnh { internal static class C23Embarque {public const string Hash="$diagHash"; public const string Collector="$((Get-FileHash -LiteralPath $hunter).Hash)";} }
"@ | Set-Content -LiteralPath $assembly -Encoding UTF8
$opts=@('/define:ESSAI_LOCAL','/noconfig','/nologo','/nostdlib+','/langversion:7.3','/platform:x64','/optimize+','/debug-','/codepage:65001','/utf8output','/warn:4','/nowarn:0649','/deterministic+','/highentropyva+',"/win32icon:$PSScriptRoot\images\icone.ico","/win32manifest:$r\app.manifest")
foreach($image in 'fond.jpg','logo-h.png','logo-h-moitie.png','logo-h-petit.png'){
    $opts+="/resource:$PSScriptRoot\images\$image,image.$image"
}
$opts+=@('/parallel-','/define:HNH_C23_VALIDATE_PROBES',"/resource:$hunter,hunter.pyz","/resource:$bilan,bilan.pyz","/resource:$r2,c23r2.gz")
$opts+="/resource:$archive,moteur.gz"
$opts+="/resource:$archive4,solo-r4.gz"
$opts+=$resources4
$opts+=$resourcesMods
$opts+=$online
$opts+="/resource:$probe,pc36.exe"
foreach($ref in $refs){$opts+="/reference:$fw\$ref.dll"}
foreach($res in 'configuration-requise.json','gpt-public.xml','analyser.py','analyser191.py','gpt-start.ps1','coop-110.sha256','images.connus'){ $opts+="/resource:$r\$res,$res" }
# Base autonome sur un PC sans installation HNH. Les six bibliothèques
# graphiques proviennent du paquet de coop vérifié lors de l'installation.
$variantes=@{}
foreach($ligne in Get-Content -LiteralPath "$r\duo-rc3-hnh.sha256"){$variantes[$ligne.Substring(66)]=$ligne.Substring(0,64)}
$rendu=@()
foreach($ligne in Get-Content -LiteralPath "$r\duo-rc3.sha256"){
    $nom=$ligne.Substring(66)
    if(!$nom.StartsWith('shader-replace/')){continue}
    if($nom -cnotmatch '^shader-replace/(nvidia-od/)?[0-9a-f]{16}\.(compute|pixel|vertex|mesh)\.(dxil|views|interface)$'){throw "Fichier de rendu inattendu $nom"}
    $fichier=Join-Path "$PSScriptRoot\..\rendu\sortie" $nom
    $somme=(Get-FileHash -LiteralPath $fichier).Hash.ToLowerInvariant()
    if($somme -cne $ligne.Substring(0,64) -and $somme -cne $variantes[$nom]){throw "Programme graphique incorrect $nom"}
    $rendu+=($somme+'  '+$nom)
    $opts+="/resource:$fichier,rendu.$($nom.Replace('/','.'))"
}
if($rendu.Count -ne 166){throw 'Rendu incomplet'}
$listeRendu=Join-Path $Sortie 'rendu.sha256'
[IO.File]::WriteAllLines($listeRendu,[string[]]$rendu,[Text.Encoding]::ASCII)
$opts+="/resource:$listeRendu,rendu.sha256"
$opts+="/resource:$r\duo-rc3-hnh.sha256,duo-rc3-hnh.sha256"
if(($manifest.duos.revision -join ',') -ne '42,07,06,43r3,43'){throw 'Révisions Duo manquantes'}
foreach($edition in $manifest.duos){
    $rev=$edition.revision
    $duo=Join-Path $PSScriptRoot "..\duo\online\Duo-C22-$rev"
    $duoList="$r\online-$rev.sha256"
    $duoExe=Join-Path $PSScriptRoot "..\duo\target\$rev\vodka.exe"
    if($DuoLocal){
        $duoExe=Join-Path $PSScriptRoot "..\duo\sortie\$rev\vodka.exe"
        $duo=Join-Path $PSScriptRoot "..\duo\sortie\$rev\Duo-C22-$rev"
        $duoList=Join-Path $PSScriptRoot "..\duo\sortie\$rev\online-$rev.sha256"
    }
    $duoHash=(Get-FileHash -LiteralPath $duoExe).Hash
    if(!$DuoLocal -and $duoHash -cne $edition.sha256){throw 'Moteur Duo incorrect'}
    $binary=[Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($duoExe))
    if(!$binary.Contains("VODKA-BUILD-ID:$($edition.buildId);") -or (!$DuoLocal -and $binary -match '(?i)[a-z]:[\\/]users[\\/]|HNHBuild[\\/]|[a-z]:[\\/][^\\/\x00]+[\\/]GPT-C22-')){
        throw 'Identifiant ou chemin du moteur Duo invalide'
    }
    $binary=$null
    $duoArchive=Join-Path $Sortie "duo-$rev.gz"
    $output=[IO.File]::Create($duoArchive)
    try{
        $gzip=[IO.Compression.GZipStream]::new($output,[IO.Compression.CompressionLevel]::Optimal)
        try{
            $inputFile=[IO.File]::OpenRead($duoExe)
            try{$inputFile.CopyTo($gzip)}finally{$inputFile.Dispose()}
        }finally{$gzip.Dispose()}
    }finally{$output.Dispose()}
    $duoIndex=Join-Path $Sortie "duo-$rev.sha256"
    $records=Get-Content -LiteralPath "$r\duo-rc3.sha256"
    if($records.Count -ne 178){throw 'Inventaire du moteur Duo invalide'}
    $records+=($duoHash.ToLowerInvariant()+'  vodka.exe')
    [IO.File]::WriteAllLines($duoIndex,[string[]]$records,[Text.Encoding]::ASCII)
    $opts+="/resource:$duoArchive,duo-$rev.gz"
    $opts+="/resource:$duoIndex,duo-$rev.sha256"
    $opts+="/resource:$duoList,online-$rev.sha256"
    $inventory=Get-Content -LiteralPath $duoList
    if($inventory.Count -ne 21){throw 'Inventaire Duo incomplet'}
    foreach($row in $inventory){
        if($row -notmatch '^([a-f0-9]{64})  ([a-z0-9_.-]+(/[a-z0-9_.-]+)*)$' -or $row.Contains('..')){throw 'Fichier Duo invalide'}
        $file=Join-Path $duo $Matches[2]
        $key=$Matches[2]
        $digest=$Matches[1]
        if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw "Module manquant $key. Voir duo\README.md."}
        if((Get-FileHash -LiteralPath $file).Hash -ne $digest){throw "Module Duo non conforme : $key"}
        $opts+="/resource:$file,duo-$rev.$key"
    }
}
# Les cinq scripts de visite utilisent le moteur et les profils R3 du joueur.
foreach($script in 'hote-local.cjs','liaison.cjs','salon.cjs','snapshots.cjs','transport/duo.cjs'){
    $opts+="/resource:$PSScriptRoot\..\duo\histoire\$script,histoire.$script"
}
if($TestSource){$opts+=@('/target:exe','/main:Hnh.Smoke',"/out:$Sortie\test.exe",$TestSource)}
else{$opts+=@('/target:winexe',"/out:$Sortie\HNH GPT Launcher.exe")}
$units=@(Get-ChildItem -LiteralPath "$PSScriptRoot\src" -Filter '*.cs' | Sort-Object Name | ForEach-Object {$_.FullName})
(Get-Process -Id $PID).PriorityClass='Idle'
# Le chemin de chaque module est explicite et peut contenir des espaces.
$response=Join-Path $Sortie 'launcher.rsp'
$arguments=@($opts | Where-Object {$_ -ne '/noconfig'})+@($assembly)+$units
$lines=[string[]]($arguments | ForEach-Object {'"'+$_+'"'})
[IO.File]::WriteAllLines($response,$lines,[Text.UTF8Encoding]::new($true))
& $csc /noconfig "@$response"
if($LASTEXITCODE -ne 0){throw "Compilation impossible, code $LASTEXITCODE"}
