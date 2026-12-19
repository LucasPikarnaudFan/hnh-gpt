$ErrorActionPreference='Stop'
(Get-Process -Id $PID).PriorityClass='Idle'
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$vc=Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
Push-Location $PSScriptRoot
try {
 $line='call "'+$vc+'" >nul && cl.exe /nologo /std:c++17 /EHsc /permissive- /W4 /WX /utf-8 /O2 /MD /I..\..\C22-reprise-19\A2 sections.cpp /Fe:sections.exe /link /INCREMENTAL:NO /Brepro'
 & "$env:SystemRoot\System32\cmd.exe" /d /c $line
 if($LASTEXITCODE){throw 'Compilation des échanges locaux'}
}finally{Pop-Location}
