# SPDX-License-Identifier: GPL-3.0-or-later
$ErrorActionPreference='Stop'
$proc=Get-Process -Id $PID
$prio=$proc.PriorityClass
$oldTemp=$env:TEMP
$oldTmp=$env:TMP
Push-Location -LiteralPath $PSScriptRoot
try {
    $proc.PriorityClass='Idle'
    $env:TEMP=$env:TMP=$PSScriptRoot
    $flags=@('--edition','2024','-D','warnings')
    rustc --version
    rustc @flags --test --crate-name duo_poses lib.rs -o essais.exe
    if($LASTEXITCODE){throw 'Compilation des tests'}
    .\essais.exe --test-threads=1
    if($LASTEXITCODE){throw 'Tests Rust'}
    rustc @flags --crate-type rlib --crate-name duo_poses lib.rs -o libduo_poses_test.rlib
    if($LASTEXITCODE){throw 'Compilation Rust'}
    rustc @flags --extern duo_poses=libduo_poses_test.rlib relais.rs -o relais_test.exe
    if($LASTEXITCODE){throw 'Compilation du relais'}
    node .\controle.cjs (Join-Path $PSScriptRoot 'relais_test.exe')
    if($LASTEXITCODE){throw 'Interopérabilité'}
    $files=@('lib.rs','cm02.rs','ffi.rs','duo_poses.h','relais.rs','tests.rs','controle.cjs',
        '../../C22-V2-integration/wire.rs','../../C22-V2-integration/acteurs.rs',
        '../../C22-V2-integration/trajectoire.rs',
        '../../C22-reprise-19/A3/motion.rs','../transport/states.cjs')
    $files|ForEach-Object{"$((Get-FileHash -LiteralPath $_).Hash)  $_"}|Set-Content -Encoding ascii 'sources.sha256'
} finally {
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    $proc.PriorityClass=$prio
    Pop-Location
}
