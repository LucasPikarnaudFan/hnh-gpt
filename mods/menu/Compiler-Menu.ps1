# SPDX-License-Identifier: GPL-3.0-or-later
# Windows x64, PowerShell 7, Visual Studio 2022 et CMake >= 3.24.
param(
    [string]$Travail=(Join-Path $PSScriptRoot 'sortie\construction'),
    [ValidateRange(1,4)][int]$Taches=3
)
$ErrorActionPreference='Stop'
[Diagnostics.Process]::GetCurrentProcess().PriorityClass='Idle'
$cmake=(Get-Command cmake.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if(!$cmake){
    $cmake=Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe' |
        Select-Object -First 1 -ExpandProperty FullName
}
if(!$cmake){throw 'Installer les outils CMake pour Windows avec Visual Studio 2022.'}
$ctest=Join-Path (Split-Path -Parent $cmake) 'ctest.exe'
$ancien=$env:CL
try {
    $env:CL='/MP1'
    & $cmake -S $PSScriptRoot -B $Travail -G 'Visual Studio 17 2022' -A x64 '-DCMAKE_SYSTEM_VERSION=10.0.26100.0'
    if($LASTEXITCODE){throw 'Configuration impossible.'}
    & $cmake --build $Travail --config Release --parallel $Taches --target shvi_core trainer shvi_trainer_tests shvi_hnh_tests -- "/m:$Taches" /p:CL_MPCount=1 /nodeReuse:false /nologo /v:m
    if($LASTEXITCODE){throw 'Échec de compilation du menu.'}
    & $ctest --test-dir $Travail -C Release --output-on-failure --timeout 60
    if($LASTEXITCODE){throw 'Échec des tests du menu.'}
} finally {
    $env:CL=$ancien
}
$sortie=Join-Path $PSScriptRoot 'sortie\shvi'
$null=New-Item -ItemType Directory -Force -Path "$sortie\plugins"
Copy-Item -LiteralPath "$Travail\Release\shvi_core.dll" -Destination "$sortie\shvi_core.dll"
Copy-Item -LiteralPath "$Travail\Release\trainer.asi" -Destination "$sortie\plugins\trainer.asi"
Copy-Item -LiteralPath "$PSScriptRoot\samples\trainer\trainer_models_vehicles.txt" -Destination "$sortie\trainer_models.txt"
$table=Join-Path $PSScriptRoot 'nativedb\db\1794606036\native_table_full.json'
if((Get-FileHash -LiteralPath $table -Algorithm SHA256).Hash -ne '4CF36D398780C4BC669EB61CEBBCDF2D92EB7C75423119FA1D4561264198F4F7'){
    throw 'La table NativeDB ne correspond pas à la version attendue.'
}
$null=New-Item -ItemType Directory -Force -Path "$sortie\natives"
Copy-Item -LiteralPath $table -Destination "$sortie\natives\1794606036.json"
$textes=foreach($f in 'MENTIONS.txt','LICENSE','tiers\minhook\LICENSE.txt','tiers\imgui\LICENSE.txt','LICENSE-CC-BY-4.0.txt'){
    [IO.File]::ReadAllText((Join-Path $PSScriptRoot $f))
}
[IO.File]::WriteAllText("$sortie\LICENCE-GPL-3.0.txt",($textes -join "`n`n"),[Text.UTF8Encoding]::new($false))
Get-ChildItem -LiteralPath $sortie -Recurse -File | Get-FileHash -Algorithm SHA256
