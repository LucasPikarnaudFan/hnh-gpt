# Windows x64, PowerShell 7. Test d'intégration explicite, sans jeu ni profil personnel.
param([Parameter(Mandatory=$true)][string]$Fichier, [switch]$Annulations)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Fichier).Path
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw 'Compilateur Roslyn introuvable'}
$fw=Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
$refs='System.Xaml','WPF\WindowsBase','WPF\PresentationCore','WPF\PresentationFramework' | ForEach-Object {"/reference:$fw\$_.dll"}
$dir=Join-Path $env:TEMP ('hnh-'+[Guid]::NewGuid().ToString('N').Substring(0,12))
$null=New-Item -ItemType Directory -Path $dir
& $csc /nologo /target:exe /langversion:7.3 /platform:x64 /codepage:65001 @refs "/out:$dir\test.exe" "$PSScriptRoot\TestCoopAuto.cs"
if($LASTEXITCODE){throw 'Compilation des tests'}
& "$dir\test.exe" $exe
if($LASTEXITCODE){throw 'Installation coop incomplète'}
if($Annulations){
    foreach($step in 'Téléchargement de LarpCity','Installation de LarpCity'){
        & "$dir\test.exe" $exe $step
        if($LASTEXITCODE){throw "Échec du test d’arrêt pendant $step"}
    }
}
