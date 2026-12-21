# SPDX-License-Identifier: GPL-3.0-or-later
# Reconstruction dans une copie de travail. Ne modifie pas les empreintes officielles.
param([switch]$HorsLigne,[switch]$MoteursOfficiels,[ValidateSet('06','07','42','43','43r3','r2')][string[]]$Revision=@('42','07','06','43','43r3','r2'))
$ErrorActionPreference='Stop'
$base=(Resolve-Path "$PSScriptRoot\..").Path
$spec=Get-Content -Raw -LiteralPath "$base\versions.json" | ConvertFrom-Json
function Build-HnhDuo([string]$rev){
    $edition=if($rev -eq 'r2'){$spec.diagnostic}else{$spec.duos|Where-Object revision -eq $rev}
    $recent=$rev -in '42','43','43r3','r2'
    if(!$edition){throw 'Révision Duo absente'}
    $root=Join-Path $PSScriptRoot 'Sources'
    $dst=Join-Path $PSScriptRoot "sortie\$rev"
    if(Test-Path $dst){throw 'Utilise une nouvelle copie de travail pour reconstruire Duo.'}
    $null=New-Item -ItemType Directory -Path $dst
    # La 07 complète la 06. La 42 fournit ses propres modules et partage le transport.
    foreach($folder in 'Modules','Interface','Moteur','Reseau'){
        $null=New-Item -ItemType Directory -Force -Path "$dst\Sources\$folder"
        $sources=if($recent -and $folder -eq 'Moteur'){@("$root\$rev\$folder")}elseif($recent -and $folder -ne 'Reseau'){@("$root\42\$folder")}else{@("$root\$folder","$root\$rev\$folder")}
        foreach($path in $sources){
            if(Test-Path -LiteralPath $path){
                Get-ChildItem -LiteralPath $path -Force | ForEach-Object {
                    Copy-Item -LiteralPath $_.FullName -Destination "$dst\Sources\$folder" -Force -Recurse
                }
            }
        }
    }
    $root="$dst\Sources"
    if($rev -ne 'r2'){
        $hostDir="$dst\Duo-C22-$rev"
        Copy-Item -LiteralPath "$PSScriptRoot\online\Duo-C22-$rev" -Destination $hostDir -Recurse
        if($recent){
            $tools="$root\Modules\work"
            $movement="$tools\C22-10\mouvement"
            $world="$tools\src\monde"
            Copy-Item -LiteralPath "$hostDir\monde\garde.cjs" -Destination $world
            & "$movement\Verifier.ps1"
            & "$world\Verifier.ps1" -CompilationSeule
            & "$root\Modules\relais42\compiler.ps1"
            & "$root\Interface\compiler-materiel.ps1" -Sortie "$dst\Outils"
        }else{
            $tools="$root\Modules\work\C22-duo"
            & "$root\Modules\Recompiler.ps1"
            & "$tools\acteurs\Recompiler-C22-05.ps1"
        }
        & "$root\Interface\compiler-session.ps1"
        $previousFlags=$env:RUSTFLAGS
        $previousTarget=$env:CARGO_TARGET_DIR
        Push-Location -LiteralPath "$root\Reseau"
        try {
            $env:RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=/hnh-build"
            $env:CARGO_TARGET_DIR="$PSScriptRoot\sortie\transport\target"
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
            'transport/hnh-reseau.exe'="$PSScriptRoot\sortie\transport\target\release\hnh-reseau.exe"
        }
        foreach($file in 'sections/sections.exe','poses/relais.exe','monde/garde.exe','acteurs/duo_section_test.exe'){
            $embedded[$file]=Join-Path $tools $file
        }
        if($recent){
            $embedded['acteurs/C22Duo.compat.dll']="$movement\build\C22Duo.compat.dll"
            $embedded['sections/sections.exe']="$movement\build\sections.exe"
            $embedded['acteurs/duo_section_test.exe']="$movement\build\duo_section_test.exe"
            $embedded['monde/garde.exe']="$world\garde.exe"
            $embedded['poses/relais.exe']="$root\Modules\relais42\relais.exe"
            $scan=(Get-FileHash "$dst\Outils\HNH-Config.exe").Hash.ToLowerInvariant()
            $module="$hostDir\hote-local.cjs"
            $text=[IO.File]::ReadAllText($module) -replace "const scanSignature='[0-9a-f]{64}';","const scanSignature='$scan';"
            [IO.File]::WriteAllText($module,$text)
        }
        foreach($file in $embedded.Keys){
            $path=Join-Path $hostDir $file
            $null=New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path)
            Copy-Item -LiteralPath $embedded[$file] -Destination $path -Force
        }
    }
    if($MoteursOfficiels){
        $exe="$PSScriptRoot\target\$rev\vodka.exe"
        if((Get-FileHash -LiteralPath $exe).Hash -ne $edition.sha256){throw 'Moteur Duo incompatible'}
    }else{
        $engine="$dst\moteur"
        $null=New-Item -ItemType Directory -Path $engine
        foreach($from in "$base\moteur","$root\Moteur"){
            Get-ChildItem -LiteralPath $from -Force | Where-Object Name -ne 'target' | ForEach-Object {
                Copy-Item -LiteralPath $_.FullName -Destination $engine -Recurse -Force
            }
        }
        Copy-Item -LiteralPath "$base\Compiler-Moteur.ps1" -Destination $dst
        @{buildId=$edition.buildId} | ConvertTo-Json | Set-Content -LiteralPath "$dst\versions.json" -Encoding utf8
        & "$dst\Compiler-Moteur.ps1" -HorsLigne:$HorsLigne
        $exe="$engine\target\x86_64-pc-windows-msvc\release\vodka.exe"
    }
    Copy-Item -LiteralPath $exe -Destination "$dst\vodka.exe"
    if($rev -eq 'r2'){return}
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
    $lines=foreach($line in Get-Content -LiteralPath "$PSScriptRoot\..\launcher\ressources\online-$rev.sha256"){
        $name=$line.Substring(66)
        (Get-FileHash -LiteralPath (Join-Path $hostDir $name)).Hash.ToLowerInvariant()+'  '+$name
    }
    if($lines.Count -ne 21){throw 'Inventaire incomplet'}
    [IO.File]::WriteAllLines("$dst\online-$rev.sha256",[string[]]$lines,[Text.Encoding]::ASCII)
    "Modules Duo $rev prêts."
}
foreach($rev in $Revision){Build-HnhDuo $rev}
