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
$hostDir="$dst\Duo-C22-05"
Copy-Item -LiteralPath "$PSScriptRoot\online\Duo-C22-05" -Destination $hostDir -Recurse
$tools="$root\Modules\work\C22-duo"
& "$root\Modules\Recompiler.ps1"
& "$tools\acteurs\Recompiler-C22-05.ps1"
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
    'acteurs/C22Duo.compat.dll'="$tools\acteurs\build-c22-05\C22Duo.compat.dll"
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
# La RC3 solo reste intacte. Seuls trois fichiers changent pour la variante Duo.
$base=(Resolve-Path "$PSScriptRoot\..").Path
$spec=Get-Content -Raw -LiteralPath "$base\versions.json" | ConvertFrom-Json
$engine="$dst\moteur"
$null=New-Item -ItemType Directory -Path $engine
Get-ChildItem -LiteralPath "$base\moteur" -Force | Where-Object Name -ne 'target' | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination $engine -Recurse
}
foreach($unit in 'main.rs','run.rs','hnh_duo.rs'){
    Copy-Item -LiteralPath "$root\Moteur\apps\larp\src\$unit" -Destination "$engine\apps\larp\src\$unit" -Force
}
Copy-Item -LiteralPath "$base\Compiler-Moteur.ps1" -Destination $dst
@{buildId=$spec.duoBuildId} | ConvertTo-Json | Set-Content -LiteralPath "$dst\versions.json" -Encoding utf8
& "$dst\Compiler-Moteur.ps1" -HorsLigne:$HorsLigne
$exe="$engine\target\x86_64-pc-windows-msvc\release\vodka.exe"
Copy-Item -LiteralPath $exe -Destination "$dst\vodka.exe"
$sha=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
# Recalcul des deux inventaires admis pour le moteur recompilé.
$list=@{}
$resources="$base\launcher\ressources"
foreach($row in Get-Content -LiteralPath "$resources\duo-rc3.sha256"){$list[$row.Substring(66)]=$row.Substring(0,64)}
$list['vodka.exe']=$sha
function Get-DuoDigest($files){
    [string[]]$rows=foreach($name in $files.Keys){$files[$name]+'  '+$name.ToLowerInvariant()}
    [array]::Sort($rows,[StringComparer]::Ordinal)
    $raw=[Text.Encoding]::UTF8.GetBytes([string]::Join([char]10,$rows))
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($raw)).ToLowerInvariant()
}
$one=Get-DuoDigest $list
foreach($row in Get-Content -LiteralPath "$resources\duo-rc3-hnh.sha256"){$list[$row.Substring(66)]=$row.Substring(0,64)}
$two=Get-DuoDigest $list
$file="$hostDir\controle.cjs"
$text=[IO.File]::ReadAllText($file) -replace 'const REFS=\[[^\r\n]+;', "const REFS=['$one','$two'];"
[IO.File]::WriteAllText($file,$text)
& node.exe "$hostDir\controle.cjs" references-jeu
if($LASTEXITCODE){throw 'Inventaire du module impossible'}
$lines=foreach($line in Get-Content -LiteralPath "$PSScriptRoot\..\launcher\ressources\online-c22.sha256"){
    $name=$line.Substring(66)
    (Get-FileHash -LiteralPath (Join-Path $hostDir $name)).Hash.ToLowerInvariant()+'  '+$name
}
if($lines.Count -ne 21){throw 'Inventaire incomplet'}
[IO.File]::WriteAllLines("$dst\online-c22.sha256",[string[]]$lines,[Text.Encoding]::ASCII)
"Modules locaux prêts. Pour les intégrer, passe -DuoLocal à launcher\compiler.ps1."
