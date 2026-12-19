# SPDX-License-Identifier: GPL-3.0-or-later
# Build the isolated HNH C22-03 module only, without loading it.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
if(Get-Process -Name 'vodka*','larp*','game_scarlett*' -ErrorAction SilentlyContinue){throw 'Attendre la fermeture de la partie.'}
$proc=Get-Process -Id $PID
$before=$proc.PriorityClass
$vswhere=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if(!$vs){throw 'MSVC x64 requis'}
$vc=Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
$oldTmp=$env:TMP
$oldTemp=$env:TEMP
Push-Location -LiteralPath $PSScriptRoot
try {
    $proc.PriorityClass='Idle'
    $env:TMP=$PSScriptRoot
    $env:TEMP=$PSScriptRoot
    if(Test-Path -LiteralPath '.\build-c22-03'){throw 'Sortie existante. Utiliser une nouvelle copie de travail.'}
    New-Item -ItemType Directory -Path '.\build-c22-03'|Out-Null
    $cc='cl.exe /nologo /std:c++17 /EHsc /permissive- /W3 /utf-8 /MD /Gy /Gw /Od /c /Icompat-headers /I. /I../../C22-reprise-19/A2 story_compat.cpp /Fo:build-c22-03\story_compat.obj'
    $link='link.exe /nologo /DLL /Brepro /INCREMENTAL:NO /OPT:REF /OPT:ICF /DYNAMICBASE /NXCOMPAT /OUT:build-c22-03\C22Duo.compat.dll /IMPLIB:build-c22-03\module.lib build-c22-03\story_compat.obj'
    $inspect='dumpbin.exe /nologo /dependents build-c22-03\C22Duo.compat.dll >build-c22-03\dependents.txt && dumpbin.exe /nologo /exports build-c22-03\C22Duo.compat.dll >build-c22-03\exports.txt && dumpbin.exe /nologo /imports build-c22-03\C22Duo.compat.dll >build-c22-03\imports.txt'
    $cmd='call "'+$vc+'" >nul && '+$cc+' && '+$link+' && '+$inspect
    & "$env:SystemRoot\System32\cmd.exe" /d /c $cmd
    if($LASTEXITCODE){throw 'Compilation ou inspection du module incomplete'}
    $deps=@(Get-Content '.\build-c22-03\dependents.txt' |ForEach-Object {$_.Trim()} |Where-Object {$_ -match '^\S+\.dll$'})
    if(!$deps -or @($deps|Where-Object {$_ -notmatch '^(KERNEL32|MSVCP140(_\d+)?|VCRUNTIME140(_\d+)?|api-ms-win-crt-[0-9a-z-]+)\.dll$'}).Count){throw 'Dependance inattendue'}
    if((Get-Content -Raw '.\build-c22-03\exports.txt') -notmatch '\bshvi_plugin_load\b'){throw 'Point d entree absent'}
    if((Get-Content -Raw '.\build-c22-03\imports.txt') -match '\b(CreateRemoteThread|VirtualProtect|WriteProcessMemory|SetWindowsHookEx|GetAsyncKeyState|XInputGetState|LoadLibrary|WSAStartup|connect|WinHttpOpen|ShellExecute|CreateProcess)\w*\b'){throw 'Dependance inattendue'}
    (Get-FileHash -LiteralPath '.\build-c22-03\C22Duo.compat.dll').Hash
}finally{
    Pop-Location
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    $proc.PriorityClass=$before
}
