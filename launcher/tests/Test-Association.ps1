# Tests hors partie, avec une base HNH 0.7.6 locale et des fichiers de jeu factices.
param([Parameter(Mandatory=$true)][string]$Fichier, [Parameter(Mandatory=$true)][string]$BaseHnh)
$ErrorActionPreference='Stop'
if(!$env:HNH_TEST_ROOT){throw 'Définir HNH_TEST_ROOT dans un dossier de tests local.'}
$lab=Join-Path $env:HNH_TEST_ROOT ('association-'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $lab
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw 'Compilateur Roslyn introuvable'}
& $csc /nologo /target:exe /langversion:7.3 /platform:x64 /codepage:65001 "/out:$lab\test.exe" "$PSScriptRoot\TestAssociation.cs"
if($LASTEXITCODE){throw "Compilation des tests d'association impossible"}
$exe=(Resolve-Path -LiteralPath $Fichier).Path
$base=(Resolve-Path -LiteralPath $BaseHnh).Path
# Les essais sans installation HNH reçoivent uniquement leurs copies locales des six DLL.
foreach($mode in 'copie-coop','neuf','reouverture','copie-secours','secours','choix','complet','lie','explicite','auto','ancien'){
    $source=if($mode -in 'neuf','reouverture','secours'){'sans-base'}else{$base}
    & "$lab\test.exe" $exe $source $mode
    if($LASTEXITCODE){throw "Échec de l’association pour le scénario $mode"}
}
