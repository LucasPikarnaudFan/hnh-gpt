# SPDX-License-Identifier: GPL-3.0-or-later
#requires -Version 7.2
[CmdletBinding()]
param([switch]$TestsSeuls,[switch]$PendantPartie)
$ErrorActionPreference='Stop'
function Test-HnhMouvementLibre {
    if ($PendantPartie) {return}
    if (Get-Process -Name 'vodka*','larp*','game_scarlett*','aces','GTA5*','RDR2*' -ErrorAction SilentlyContinue) {
        throw 'Attendre la fermeture de la partie.'
    }
}
Test-HnhMouvementLibre
if (!$IsWindows -or ![Environment]::Is64BitProcess) { throw 'Windows x64 requis' }
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) { throw 'MSVC x64 requis' }
$vc = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if (!(Test-Path -LiteralPath $vc -PathType Leaf)) { throw 'vcvars64.bat absent' }
$root = (Resolve-Path -LiteralPath $PSScriptRoot).Path
$out = Join-Path $root 'build'
if (Test-Path -LiteralPath $out) {
    if (((Get-Item -LiteralPath $out).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        (Get-ChildItem -LiteralPath $out -Attributes ReparsePoint)) { throw 'Lien inattendu dans la sortie' }
} else { New-Item -ItemType Directory -Path $out | Out-Null }
$proc=Get-Process -Id $PID
$before=$proc.PriorityClass
$oldTmp=$env:TMP
$oldTemp=$env:TEMP
$cc='cl.exe /nologo /std:c++17 /EHsc /permissive- /W3 /utf-8 /MD /Gy /Gw /O2 /Iacteurs\compat-headers /Iacteurs /IA2 '
$start='call "'+$vc+'" >nul && '
Push-Location -LiteralPath $root
try {
    $proc.PriorityClass='Idle'
    $env:TMP=$out
    $env:TEMP=$out
    $test=$cc+'test_mouvement.cpp /Fo:build\test_mouvement.obj /Fe:build\test_mouvement.exe /link /Brepro /INCREMENTAL:NO'
    & "$env:SystemRoot\System32\cmd.exe" /d /c ($start+$test)
    if ($LASTEXITCODE) { throw 'Compilation du test impossible' }
    & (Join-Path $out 'test_mouvement.exe') | Tee-Object -FilePath (Join-Path $out 'resultats.txt')
    if ($LASTEXITCODE) { throw 'Echec du test synthetique' }
    $mission=$cc+'/DHNH_TEST_REFERENCE test_mission42.cpp /Fo:build\test_mission42.obj /Fe:build\test_mission42.exe /link /Brepro /INCREMENTAL:NO'
    & "$env:SystemRoot\System32\cmd.exe" /d /c ($start+$mission)
    if ($LASTEXITCODE) {throw 'Compilation défi'}
    & (Join-Path $out 'test_mission42.exe')
    if ($LASTEXITCODE) {throw 'Test défi Duo'}
    foreach($part in 'test_pvp42','acteurs\test_repere','acteurs\test_repere_ui'){
        $tag=[IO.Path]::GetFileName($part)
        $cmd=$cc+$part+'.cpp /Fo:build\'+$tag+'.obj /Fe:build\'+$tag+'.exe /link /Brepro /INCREMENTAL:NO'
        & "$env:SystemRoot\System32\cmd.exe" /d /c ($start+$cmd)
        if($LASTEXITCODE){throw "Compilation du test $tag"}
        & (Join-Path $out "$tag.exe")
        if($LASTEXITCODE){throw "Échec du test $tag"}
        Write-Output "OK $tag"
    }
    if ($TestsSeuls) { return }
    Test-HnhMouvementLibre
    foreach($part in 'sections','duo_section_test'){
        $src=if($part -eq 'sections'){'sections\sections.cpp'}else{'acteurs\duo_section_test.cpp'}
        $tool=$cc+' '+$src+' /Fo:build\'+$part+'.obj /Fe:build\'+$part+'.exe /link /Brepro /INCREMENTAL:NO'
        & "$env:SystemRoot\System32\cmd.exe" /d /c ($start+$tool)
        if($LASTEXITCODE){throw "Compilation IPC $part"}
        (Get-FileHash -LiteralPath "build\$part.exe").Hash | Set-Content "build\$part.sha256" -Encoding ascii
    }
    $compile=$cc+'/c acteurs\story_compat.cpp /Fo:build\story_compat.obj'
    $link='link.exe /nologo /DLL /Brepro /INCREMENTAL:NO /OPT:REF /OPT:ICF /DYNAMICBASE /NXCOMPAT /OUT:build\C22Duo.compat.dll /IMPLIB:build\module.lib build\story_compat.obj'
    $dump='dumpbin.exe /nologo /dependents build\C22Duo.compat.dll >build\dependents.txt && dumpbin.exe /nologo /exports build\C22Duo.compat.dll >build\exports.txt && dumpbin.exe /nologo /imports build\C22Duo.compat.dll >build\imports.txt'
    & "$env:SystemRoot\System32\cmd.exe" /d /c ($start+$compile+' && '+$link+' && '+$dump)
    if ($LASTEXITCODE) { throw 'Compilation ou inspection du module incomplete' }
    $deps = @(Get-Content -LiteralPath 'build\dependents.txt' | ForEach-Object {$_.Trim()} | Where-Object {$_ -match '^\S+\.dll$'})
    if (!$deps -or @($deps|Where-Object {$_ -notmatch '^(KERNEL32|MSVCP140(_\d+)?|VCRUNTIME140(_\d+)?|api-ms-win-crt-[0-9a-z-]+)\.dll$'}).Count) { throw 'Dependance inattendue' }
    if ((Get-Content -Raw -LiteralPath 'build\exports.txt') -notmatch '\bshvi_plugin_load\b') { throw 'Point d entree absent' }
    if ((Get-Content -Raw -LiteralPath 'build\imports.txt') -match '\b(CreateRemoteThread|VirtualProtect|WriteProcessMemory|SetWindowsHookEx|GetAsyncKeyState|XInputGetState|LoadLibrary|WSAStartup|connect|WinHttpOpen|ShellExecute|CreateProcess)\w*\b') { throw 'Dependance inattendue' }
    $sha = (Get-FileHash -LiteralPath 'build\C22Duo.compat.dll' -Algorithm SHA256).Hash
    Set-Content -LiteralPath 'build\module.sha256' -Value $sha -Encoding ascii
    Write-Output "C22Duo.compat.dll $sha"
} finally {
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    $proc.PriorityClass=$before
    Pop-Location
}
