param([switch]$HorsLigne,[int]$Taches=4)
$ErrorActionPreference='Stop'
$manifest=Get-Content -LiteralPath "$PSScriptRoot\versions.json" -Raw | ConvertFrom-Json
if($manifest.buildId -notmatch '^[a-zA-Z0-9._-]+$'){throw 'Identifiant de build invalide'}
$env:VODKA_BUILD_ID=$manifest.buildId
$env:CARGO_PROFILE_RELEASE_LTO='fat'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS='1'
$env:CARGO_PROFILE_RELEASE_DEBUG='0'
$env:LARP_OPUS_SRC='../../third-party/opus-1.5.2'
$env:LARP_DEFLATE_SRC='../../third-party/libdeflate-1.27'
$env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot 'moteur\target'
$env:CARGO_ENCODED_RUSTFLAGS=@('-C','target-cpu=x86-64-v3',"--remap-path-prefix=$PSScriptRoot\moteur=hnh-gpt","--remap-path-prefix=$env:USERPROFILE\.cargo=cargo",'-C','link-arg=/PDBALTPATH:vodka.pdb') -join [char]31
$opts=@('build','--release','--locked','--target','x86_64-pc-windows-msvc','-p','larp','--bin','vodka','-j',$Taches)
if($HorsLigne){$opts+='--offline'}
Push-Location -LiteralPath "$PSScriptRoot\moteur"
try{
    & cargo @opts
    if($LASTEXITCODE -ne 0){throw 'Compilation du moteur interrompue'}
    $file=Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc\release\vodka.exe'
    $bin=[Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($file))
    if(!$bin.Contains($manifest.buildId)){throw "Identifiant incorrect"}
    if($bin.Contains($env:USERPROFILE)){Write-Warning 'Chemin personnel dans le moteur. Utiliser un dossier de compilation neutre avant diffusion.'}
    Get-FileHash -LiteralPath $file
}finally{Pop-Location}
