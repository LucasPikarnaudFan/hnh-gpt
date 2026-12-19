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
    $line='call "'+$vc+'" >nul && py.exe -3 -B section_build.py'
    & "$env:SystemRoot\System32\cmd.exe" /d /c $line
    if($LASTEXITCODE){throw 'Échec de compilation ou de contrôle du module isolé'}
}finally{
    Pop-Location
    $proc.PriorityClass=$before
    $env:TEMP=$ot;$env:TMP=$ou
}

