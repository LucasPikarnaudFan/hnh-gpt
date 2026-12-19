$ErrorActionPreference='Stop'
$proc=Get-Process -Id $PID
$before=$proc.PriorityClass
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$vc=Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
$ot=$env:TEMP; $ou=$env:TMP
Push-Location -LiteralPath $PSScriptRoot
try{
    $proc.PriorityClass='Idle'
    $env:TEMP=$PSScriptRoot; $env:TMP=$PSScriptRoot
    $src=Get-Content -LiteralPath 'story_compat.cpp' -Raw
    $src=$src.Substring($src.IndexOf('namespace {'))
    $src=$src.Substring(0,$src.IndexOf('void run(void*)'))+"}"+[Environment]::NewLine
    $src | Set-Content -LiteralPath 'host_compat_fixture.inc' -Encoding utf8
    $line='call "'+$vc+'" >nul && cl.exe /nologo /std:c++17 /EHsc /permissive- /W4 /WX /utf-8 /MD /I..\..\C22-reprise-19\A2 modele_compat.cpp /Fe:modele_compat.exe /link /INCREMENTAL:NO'
    & "$env:SystemRoot\System32\cmd.exe" /d /c $line
    if($LASTEXITCODE){throw 'Échec de compilation ou de contrôle du module isolé'}
    $output=& .\modele_compat.exe
    if($LASTEXITCODE){throw 'Échec du cycle simulé'}
    $output | Set-Content -LiteralPath 'modele_compat.txt' -Encoding utf8
    $output
}finally{
    Pop-Location
    $proc.PriorityClass=$before
    $env:TEMP=$ot;$env:TMP=$ou
}


