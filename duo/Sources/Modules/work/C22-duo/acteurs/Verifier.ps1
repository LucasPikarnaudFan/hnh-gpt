$ErrorActionPreference='Stop'
$proc=Get-Process -Id $PID
$before=$proc.PriorityClass
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$vc=Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
$ot=$env:TEMP; $ou=$env:TMP
$previous=@($env:C22_DUO_DIR,$env:C22_DUO_INSTANCE,$env:C22_DUO_LOCAL)
Push-Location -LiteralPath $PSScriptRoot
try{
    $proc.PriorityClass='Idle'
    $env:TEMP=$PSScriptRoot; $env:TMP=$PSScriptRoot
    & py.exe -3 -B .\enum.py.in
    if($LASTEXITCODE){throw 'Source mod'}
    $line='call "'+$vc+'" >nul && cl.exe /nologo /std:c++17 /EHsc /permissive- /W4 /WX /utf-8 /MD /I..\..\C22-reprise-19\A2 duo_test.cpp /Fe:duo_test.exe /link /INCREMENTAL:NO'
    & "$env:SystemRoot\System32\cmd.exe" /d /c $line
    if($LASTEXITCODE){throw 'Test numérique'}
    $report=foreach($side in 0,1){
        $env:C22_DUO_DIR=(New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot ('essai-'+[guid]::NewGuid().ToString('N')))).FullName
        $env:C22_DUO_INSTANCE='18446744073709551614'
        $env:C22_DUO_LOCAL=[string]$side
        & .\duo_test.exe --verify
        if($LASTEXITCODE){throw 'Échec du contrat numérique'}
        foreach($file in 'local.bin','distant.bin'){ Remove-Item -LiteralPath (Join-Path $env:C22_DUO_DIR $file) }
        Remove-Item -LiteralPath $env:C22_DUO_DIR
    }
    $report | Set-Content -LiteralPath 'io.txt' -Encoding utf8
    $report
}finally{
    Pop-Location
    $env:C22_DUO_DIR,$env:C22_DUO_INSTANCE,$env:C22_DUO_LOCAL=$previous
    $proc.PriorityClass=$before
    $env:TEMP=$ot;$env:TMP=$ou
}
