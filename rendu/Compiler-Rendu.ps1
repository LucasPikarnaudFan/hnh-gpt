# SPDX-License-Identifier: GPL-3.0-or-later
# HNH 0.7.6, 5168dd6749ce4e848aa4141c366e5e4e0d3d6f1e, shaders/replace.
# Les options DXC reprennent apps/larp/build.rs. Voir ../moteur/LICENSE.
# Depuis la racine du depot : .\rendu\Compiler-Rendu.ps1
param(
    [string]$Dxc=$env:DXC,
    [string]$Sortie=(Join-Path $PSScriptRoot 'sortie')
)
$ErrorActionPreference='Stop'
if(!$Dxc){
    $Dxc=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
}
if(!(Test-Path -LiteralPath $Dxc -PathType Leaf)){
    throw 'Preciser -Dxc avec le chemin du compilateur x64 du SDK Windows 10.0.26100.0 (DXC 1.8.2502.11).'
}
$repo=Split-Path $PSScriptRoot -Parent
$src=@{}
foreach($row in Get-Content -LiteralPath "$PSScriptRoot\sources.sha256"){
    if($row -cnotmatch '^([a-f0-9]{64})  (rendu/Sources|r4/Moteur/shaders/replace)/([a-z0-9_]+(?:\.(?:compute|pixel))?\.(?:hlsl|hlsli|interface|views))$'){throw "Source invalide $row"}
    $hash=$Matches[1]
    $name=$Matches[3]
    $path=Join-Path $repo ($Matches[2]+'/'+$name)
    if($src.ContainsKey($name) -or (Get-FileHash -LiteralPath $path).Hash -ne $hash){throw "Source incorrecte $name"}
    $src[$name]=$path
}
if($src.Count -ne 167){throw 'Sources du rendu incompletes'}

function New-DossierRendu([string]$path){
    $d=[IO.Directory]::CreateDirectory($path)
    if($d.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Lien refuse $path"}
}
New-DossierRendu $Sortie
New-DossierRendu "$Sortie\shader-replace"
New-DossierRendu "$Sortie\shader-replace\nvidia-od"
$done=@{}
foreach($row in Get-Content -LiteralPath "$PSScriptRoot\rendu.sha256"){
    if($row -cnotmatch '^([a-f0-9]{64})  shader-replace/(nvidia-od/)?([a-f0-9]{16}\.(compute|pixel))\.(dxil|interface|views)$'){throw "Sortie invalide $row"}
    $hash=$Matches[1]
    $variant=$Matches[2]
    $stem=$Matches[3]
    $type=$Matches[4]
    $extension=$Matches[5]
    $rel=$row.Substring(66)
    $out=Join-Path $Sortie $rel
    if($done.ContainsKey($rel)){throw "Doublon $rel"}
    if(Test-Path -LiteralPath $out){
        if([IO.File]::GetAttributes($out) -band [IO.FileAttributes]::ReparsePoint){throw "Lien refuse $out"}
    }
    if($extension -eq 'dxil'){
        $profile=if($type -eq 'compute'){'cs_6_6'}else{'ps_6_6'}
        $opt=if($variant){'-Od'}else{'-O3'}
        $from=$src["$stem.hlsl"]
        & $Dxc -nologo -T $profile -E main -HV 2021 $opt -Qstrip_reflect $from -Fo $out
        if($LASTEXITCODE -ne 0){throw "Echec de DXC sur $rel"}
    }else{
        [IO.File]::Copy($src["$stem.$extension"],$out,$true)
    }
    if((Get-FileHash -LiteralPath $out).Hash -ne $hash){throw "Empreinte incorrecte pour $rel. Utiliser DXC 1.8.2502.11."}
    $done[$rel]=$true
}
if($done.Count -ne 166){throw 'Inventaire du rendu incomplet'}
Write-Output "166 fichiers verifies dans $Sortie\shader-replace."
