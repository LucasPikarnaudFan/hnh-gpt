param([Parameter(Mandatory=$true)][string]$Fichier, [string]$BaseHnh, [switch]$EnLigne)
$ErrorActionPreference='Stop'
$lab=Join-Path $PSScriptRoot ([Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $lab
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw "Compilation indisponible"}
& $csc /nologo /target:exe /langversion:7.3 /platform:x64 /codepage:65001 "/out:$lab\test.exe" "$PSScriptRoot\TestPaquet.cs"
if($LASTEXITCODE -ne 0){throw 'Compilation des tests'}
$opts=@((Resolve-Path -LiteralPath $Fichier).Path)
if($BaseHnh){$opts+=(Resolve-Path -LiteralPath $BaseHnh).Path}
if($EnLigne){$opts+='--public'}
& "$lab\test.exe" @opts
if($LASTEXITCODE -ne 0){throw 'Echec du test du paquet'}
