# SPDX-License-Identifier: GPL-3.0-or-later
# Reconstruction dans une copie de travail. Ne modifie pas les empreintes officielles.
param([switch]$HorsLigne)
$ErrorActionPreference='Stop'
$root=Join-Path $PSScriptRoot 'Sources'
$dst=Join-Path $PSScriptRoot 'sortie'
if(Test-Path $dst){throw 'Utilise une nouvelle copie de travail pour reconstruire Duo.'}
$null=New-Item -ItemType Directory -Path $dst
Copy-Item -LiteralPath $root -Destination "$dst\Sources" -Recurse
$root="$dst\Sources"
$hostDir="$dst\Duo-C22-03"
Copy-Item -LiteralPath "$PSScriptRoot\online\Duo-C22-03" -Destination $hostDir -Recurse
$tools="$root\Modules\work\C22-duo"
& "$root\Modules\Recompiler.ps1"
& "$tools\acteurs\Recompiler-C22-03.ps1"
& "$root\Interface\compiler-session.ps1"
$previousFlags=$env:RUSTFLAGS
$previousTarget=$env:CARGO_TARGET_DIR
Push-Location -LiteralPath "$root\Reseau"
try {
    $env:RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=/hnh-build"
    $env:CARGO_TARGET_DIR="$root\Reseau\target"
    $opts=@('build','--release','--locked')
    if($HorsLigne){$opts+='--offline'}
    & cargo.exe @opts
    if($LASTEXITCODE){throw 'Compilation du transport impossible'}
}finally{
    Pop-Location
    $env:RUSTFLAGS=$previousFlags
    $env:CARGO_TARGET_DIR=$previousTarget
}
$embedded=@{
    'SessionDuo.exe'="$root\Interface\SessionDuo.exe"
    'acteurs/C22Duo.compat.dll'="$tools\acteurs\build-c22-03\C22Duo.compat.dll"
    'transport/hnh-reseau.exe'="$root\Reseau\target\release\hnh-reseau.exe"
}
foreach($file in 'sections/sections.exe','poses/relais.exe','monde/garde.exe','acteurs/duo_section_test.exe'){
    $embedded[$file]=Join-Path $tools $file
}
foreach($file in $embedded.Keys){
    $path=Join-Path $hostDir $file
    $null=New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path)
    Copy-Item -LiteralPath $embedded[$file] -Destination $path -Force
}
& node.exe "$hostDir\controle.cjs" references-jeu
if($LASTEXITCODE){throw 'Inventaire du module impossible'}
$lines=foreach($line in Get-Content -LiteralPath "$root\Interface\online-c22.sha256"){
    $name=$line.Substring(66)
    (Get-FileHash -LiteralPath (Join-Path $hostDir $name)).Hash.ToLowerInvariant()+'  '+$name
}
if($lines.Count -ne 21){throw 'Inventaire incomplet'}
[IO.File]::WriteAllLines("$dst\online-c22.sha256",[string[]]$lines,[Text.Encoding]::ASCII)
"Modules locaux prêts. Pour les intégrer, passe -DuoLocal à launcher\compiler.ps1."
