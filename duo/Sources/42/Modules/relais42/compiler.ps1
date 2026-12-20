$ErrorActionPreference='Stop';Push-Location $PSScriptRoot
try{
$env:RAYON_NUM_THREADS='1'
$opts=@('--edition','2024','-D','warnings','-C','codegen-units=1','-C','debuginfo=0','-C','opt-level=2',"--remap-path-prefix=$pwd=hnh-duo")
rustc @opts --test --crate-name duo_poses lib.rs -o essais.exe
if($LASTEXITCODE){throw 'Compilation des tests'}
.\essais.exe --test-threads=1 --nocapture | Tee-Object "$PSScriptRoot\relais42.txt"
if($LASTEXITCODE){throw 'Tests Rust'}
rustc @opts --crate-type rlib --crate-name duo_poses lib.rs -o libduo_poses.rlib
if($LASTEXITCODE){throw 'Compilation Rust'}
rustc @opts --extern duo_poses=libduo_poses.rlib relais.rs -o relais.exe
if($LASTEXITCODE){throw 'Compilation du relais'}
node .\controle.cjs (Join-Path $pwd 'relais.exe')
if($LASTEXITCODE){throw 'Interopérabilité'}
(Get-FileHash .\relais.exe).Hash |Set-Content 'relais.sha256' -Encoding ascii
}finally{Pop-Location}
