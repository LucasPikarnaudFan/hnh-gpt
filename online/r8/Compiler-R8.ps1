# SPDX-License-Identifier: GPL-3.0-or-later
param([string]$Travail="",[int]$Taches=4,[switch]$HorsLigne,[switch]$SourcesSeules)
$ErrorActionPreference='Stop'
$repo=Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if(!$Travail){$Travail=Join-Path $PSScriptRoot 'sortie\construction'}
$source=Join-Path $Travail 'source'
function New-DossierR8([string]$d){
    $null=[IO.Directory]::CreateDirectory($d)
    if([IO.File]::GetAttributes($d) -band [IO.FileAttributes]::ReparsePoint){throw 'Lien de dossier interdit'}
}
New-DossierR8 $Travail
New-DossierR8 $source
$liste=@{}
foreach($ligne in Get-Content -LiteralPath "$PSScriptRoot\sources.sha256"){
    if($ligne -cnotmatch '^([a-f0-9]{64})  ([a-zA-Z0-9_+./-]+)  ((?:moteur|r4/Moteur|rendu|online/r8/Sources)/[a-zA-Z0-9_+./-]+)$'){throw "Ligne invalide $ligne"}
    $hash=$Matches[1];$nom=$Matches[2];$depuis=$Matches[3]
    $parts=$nom.Split('/')
    if($parts -contains '..' -or $parts -contains '.' -or $parts -contains '' -or $depuis.Split('/') -contains '..' -or $liste.ContainsKey($nom)){throw "Chemin invalide $nom"}
    $liste[$nom]=$true
    $src=Join-Path $repo $depuis
    if((Get-FileHash -LiteralPath $src).Hash -ne $hash){throw "Source différente $depuis"}
    $d=$source
    for($i=0;$i -lt $parts.Length-1;$i++){$d=Join-Path $d $parts[$i];New-DossierR8 $d}
    $file=Join-Path $source $nom
    if([IO.File]::Exists($file) -and ([IO.File]::GetAttributes($file) -band [IO.FileAttributes]::ReparsePoint)){throw "Lien interdit $nom"}
    if(![IO.File]::Exists($file) -or (Get-FileHash -LiteralPath $file).Hash -ne $hash){[IO.File]::Copy($src,$file,$true)}
}
if($liste.Count -ne 1359){throw 'Inventaire R8 incomplet'}
Write-Output "R8 PC, $($liste.Count) fichiers contrôlés"
if($SourcesSeules){return}
$env:CARGO_TARGET_DIR=Join-Path $Travail 'target'
$env:HNH_SANS_CARTE='1'
$env:LARP_OPUS_SRC='../../third-party/opus-1.5.2'
$env:LARP_DEFLATE_SRC='../../third-party/libdeflate-1.27'
$env:VODKA_BUILD_ID='hnh-r8pc-07f6bc65-public-1142'
$env:CARGO_PROFILE_RELEASE_DEBUG='0'
$env:CARGO_ENCODED_RUSTFLAGS=@('-C','target-cpu=x86-64-v3',"--remap-path-prefix=$env:USERPROFILE=HNH","--remap-path-prefix=$Travail=HNH_BUILD") -join [char]31
$opts=@('build','--release','--locked','-p','larp','--target','x86_64-pc-windows-msvc','-j',$Taches)
if($HorsLigne){$opts+='--offline'}
Push-Location $source
try{
    & cargo @opts
    if($LASTEXITCODE){throw 'Compilation R8 en échec'}
    New-DossierR8 "$PSScriptRoot\sortie"
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\x86_64-pc-windows-msvc\release\vodka.exe" -Destination "$PSScriptRoot\sortie\vodka.exe" -Force
    $dep="$env:CARGO_TARGET_DIR\x86_64-pc-windows-msvc\release\shader-replace"
    foreach($ligne in Get-Content -LiteralPath "$PSScriptRoot\shader-index.txt"){
        if($ligne -cnotmatch '^([0-9A-F]{64}) [01] ([a-z0-9_./-]+)$'){throw 'Catalogue incorrect'}
        $hash=$Matches[1];$nom=$Matches[2]
        if($nom.Contains('..') -or $nom.StartsWith('/')){throw 'Fichier inattendu'}
        if((Get-FileHash -LiteralPath "$dep\$nom").Hash -cne $hash){throw "Rendu inattendu $nom"}
        $cible=Join-Path "$PSScriptRoot\sortie\shader-replace" $nom
        New-DossierR8 (Split-Path $cible -Parent)
        Copy-Item -LiteralPath "$dep\$nom" -Destination $cible -Force
    }
    Get-FileHash -LiteralPath "$PSScriptRoot\sortie\vodka.exe"
}finally{Pop-Location}
