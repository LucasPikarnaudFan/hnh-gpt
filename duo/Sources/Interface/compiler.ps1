# SPDX-License-Identifier: GPL-3.0-or-later
param([string]$Sortie=(Join-Path $PSScriptRoot 'sortie'),[string]$Test='')
$ErrorActionPreference='Stop'
$fw=Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
$csc=$null
foreach($edition in 'Community','Professional','Enterprise','BuildTools'){
 $testPath="C:\Program Files\Microsoft Visual Studio\2022\$edition\MSBuild\Current\Bin\Roslyn\csc.exe"
 if(Test-Path -LiteralPath $testPath){$csc=$testPath;break}
}
if(!$csc){throw "Roslyn VS 2022 requis pour la compilation."}
$refs='mscorlib','System','System.Core','System.Xml','System.Xaml','System.Web.Extensions','System.Security','WPF\WindowsBase','WPF\PresentationCore','WPF\PresentationFramework'
New-Item -ItemType Directory -Force -Path $Sortie | Out-Null
$opts=@('/noconfig','/parallel-','/nologo','/nostdlib+','/langversion:7.3','/platform:x64','/optimize+','/debug-','/codepage:65001','/utf8output','/warn:4','/deterministic+','/highentropyva+',"/resource:$PSScriptRoot\online-c22.sha256,online-c22.sha256")
foreach($ref in $refs){$opts+="/reference:$fw\$ref.dll"}
if($Test){$opts+=@('/target:exe','/main:Hnh.DuoTest',"/out:$Sortie\test.exe",$Test)}
else{$opts+=@('/target:winexe',"/out:$Sortie\HNH-Duo.exe")}
(Get-Process -Id $PID).PriorityClass='Idle'
& $csc @opts "$PSScriptRoot\Main.cs" "$PSScriptRoot\DuoWindow.cs" "$PSScriptRoot\DuoFiles.cs"
if($LASTEXITCODE -ne 0){throw "Compilation impossible, code $LASTEXITCODE"}
