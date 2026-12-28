# Windows x64, PowerShell 7. Le test d'intégration utilise les téléchargements publics.
param([Parameter(Mandatory=$true)][string]$Fichier)
$ErrorActionPreference='Stop'
$testRoot=if($env:HNH_TEST_ROOT){$env:HNH_TEST_ROOT}else{[IO.Path]::GetTempPath()}
$exe=(Resolve-Path -LiteralPath $Fichier).Path
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw 'Compilateur Roslyn introuvable'}
$fw=Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
$refs='System.Xaml','WPF\WindowsBase','WPF\PresentationCore','WPF\PresentationFramework' | ForEach-Object {"/reference:$fw\$_.dll"}
$dir=Join-Path $testRoot ('hnh-sl-'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $dir
& $csc /nologo /target:exe /langversion:7.3 /platform:x64 /codepage:65001 @refs "/out:$dir\test.exe" "$PSScriptRoot\TestStreamline.cs"
if($LASTEXITCODE){throw 'Compilation des tests'}
& "$dir\test.exe" $exe
if($LASTEXITCODE){throw 'Échec du test Streamline'}
