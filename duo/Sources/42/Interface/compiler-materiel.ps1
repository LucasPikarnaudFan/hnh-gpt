# SPDX-License-Identifier: GPL-3.0-or-later
param([Parameter(Mandatory=$true)][string]$Sortie)
$ErrorActionPreference='Stop'
(Get-Process -Id $PID).PriorityClass='Idle'
$tools=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe' |Sort-Object FullName -Descending|Select-Object -First 1).FullName
if(!$tools){throw 'MSVC x64 absent'}
$vs=[IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $tools) '..\..\..'))
$sdk='C:\Program Files (x86)\Windows Kits\10'
$ver='10.0.26100.0'
if(!(Test-Path -LiteralPath "$sdk\Include\$ver\shared\dxgi1_6.h")){throw 'SDK Windows absent'}
$out=New-Item -Path $Sortie -ItemType Directory -Force
$exe=Join-Path $out.FullName 'HNH-Config.exe'
$obj=Join-Path $out.FullName 'HardwarePc.obj'
& $tools /nologo /std:c++17 /O2 /MT /EHsc /permissive- /W4 /WX /utf-8 /guard:cf "/I$vs\include" "/I$sdk\Include\$ver\ucrt" "/I$sdk\Include\$ver\shared" "/I$sdk\Include\$ver\um" "/I$sdk\Include\$ver\winrt" "/Fo$obj" "/Fe$exe" "$PSScriptRoot\HardwarePc.cpp" /link /Brepro /INCREMENTAL:NO /DYNAMICBASE /NXCOMPAT /guard:cf "/LIBPATH:$vs\lib\x64" "/LIBPATH:$sdk\Lib\$ver\um\x64" "/LIBPATH:$sdk\Lib\$ver\ucrt\x64" dxgi.lib kernel32.lib
if($LASTEXITCODE){throw 'Compilation matériel'}
(Get-FileHash -LiteralPath $exe).Hash
