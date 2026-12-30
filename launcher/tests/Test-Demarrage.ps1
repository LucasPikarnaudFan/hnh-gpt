# Tests hors partie, avec un jeu et des profils factices
param([Parameter(Mandatory=$true)][string]$Fichier,[string]$JeuLocal)
$ErrorActionPreference='Stop'
$base=if($env:HNH_TEST_ROOT){$env:HNH_TEST_ROOT}else{[IO.Path]::GetTempPath()}
$dir=Join-Path $base ('depart-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $dir
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw 'Compilateur Roslyn introuvable'}
& $csc /nologo /target:exe /langversion:7.3 /platform:x64 /codepage:65001 "/out:$dir\test.exe" "$PSScriptRoot\TestDemarrage.cs"
if($LASTEXITCODE){throw 'Compilation des tests'}
$parametres=@((Resolve-Path -LiteralPath $Fichier).Path)
if($JeuLocal){$parametres+=(Resolve-Path -LiteralPath $JeuLocal).Path}
& "$dir\test.exe" @parametres
if($LASTEXITCODE){throw 'Échec du test de démarrage'}
