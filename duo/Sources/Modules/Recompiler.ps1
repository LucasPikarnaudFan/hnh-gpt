# SPDX-License-Identifier: GPL-3.0-or-later
#requires -Version 7.2
param([switch]$TestsLocaux,[switch]$AvecModule,[switch]$VerifierSeulement)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $PSScriptRoot).Path
$base=Join-Path $root 'work\C22-duo'
$manifest=Get-Content -Raw -LiteralPath (Join-Path $root 'SOURCES.json') | ConvertFrom-Json -AsHashtable
if($manifest.Count -lt 1){throw 'Manifeste absent'}
foreach($entry in $manifest.GetEnumerator()){
    $name=$entry.Key
    if($name -notmatch '^[a-zA-Z0-9._/-]+$' -or $name -match '\.\.|^/'){throw 'Chemin non conforme'}
    $file=Join-Path $root $name
    $item=Get-Item -LiteralPath $file
    if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       $item.Length -ne $entry.Value.octets -or (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $entry.Value.sha256){
        throw "Source absente ou modifiée $name"
    }
}
Write-Output ("{0} empreintes vérifiées" -f $manifest.Count)
if($VerifierSeulement){return}
if(!$IsWindows -or ![Environment]::Is64BitProcess){throw 'Windows x64 requis'}
foreach($exe in 'rustc.exe','node.exe','py.exe'){Get-Command -CommandType Application $exe -ErrorAction Stop|Out-Null}
$vswhere=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if(!$vs){throw 'Outils de compilation C++ MSVC x64 introuvables'}
$vc=Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if(!(Test-Path -LiteralPath $vc)){throw 'vcvars64.bat introuvable'}
if($TestsLocaux -and !(Test-Path -LiteralPath 'C:\Program Files\Git\mingw64\bin\openssl.exe')){throw 'OpenSSL de Git pour Windows requis'}
if($AvecModule){
    $zip=Join-Path $HOME 'Downloads\4PlayersCoop-v1.1.0-Corresponding-Source.zip'
    if((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne 'EC066C88432460F7BDAD643D4012C275E16D980A36BFCEBDEB80CE75AB67FF91'){
        throw 'Vérifier le ZIP source 4PlayersCoop 1.1.0'
    }
}
$proc=Get-Process -Id $PID
$before=$proc.PriorityClass
$tmp0=$env:TMP
$temp0=$env:TEMP
Push-Location -LiteralPath $base
try{
    $proc.PriorityClass='Idle'
    $env:TMP=$base
    $env:TEMP=$base
    Push-Location -LiteralPath (Join-Path $base 'poses')
    try{
        & rustc.exe --edition 2024 -D warnings --crate-type rlib --crate-name duo_poses lib.rs -o libduo_poses.rlib
        if($LASTEXITCODE){throw 'Compilation des poses'}
        & rustc.exe --edition 2024 -D warnings --extern duo_poses=libduo_poses.rlib relais.rs -o relais.exe
        if($LASTEXITCODE){throw 'Compilation du relais'}
        if($TestsLocaux){& .\Verifier.ps1}
    }finally{Pop-Location}
    & .\sections\compiler.ps1
    Push-Location -LiteralPath (Join-Path $base 'acteurs')
    try{
        if($AvecModule){
            & .\Section.ps1
            if($TestsLocaux){& .\Modele.ps1}
        }else{
            $command='call "'+$vc+'" >nul && cl.exe /nologo /std:c++17 /EHsc /permissive- /W4 /WX /utf-8 /O2 /MD /I../../C22-reprise-19/A2 duo_section_test.cpp /Fe:duo_section_test.exe /link /INCREMENTAL:NO /Brepro'
            & "$env:SystemRoot\System32\cmd.exe" /d /c $command
            if($LASTEXITCODE){throw 'Compilation du simulateur de section'}
        }
    }finally{Pop-Location}
    & .\monde\Verifier.ps1 -CompilationSeule:(!$TestsLocaux)
    if($TestsLocaux){
        & node.exe .\transport\tester.cjs
        if($LASTEXITCODE){throw 'Essai de transport local'}
    }
    foreach($product in 'poses\relais.exe','sections\sections.exe','acteurs\duo_section_test.exe','monde\garde.exe'){
        if(!(Test-Path -LiteralPath $product -PathType Leaf)){throw "Produit absent $product"}
    }
    Write-Output 'Reconstruction locale terminée'
}finally{
    Pop-Location
    $env:TMP=$tmp0
    $env:TEMP=$temp0
    $proc.PriorityClass=$before
}
