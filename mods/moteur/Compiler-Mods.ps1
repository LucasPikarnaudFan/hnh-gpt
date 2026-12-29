# Mode solo avec menu de mods. R4 public 10c70047 + sources Rust de d16d4af.
# Depuis la racine du depot : .\mods\moteur\Compiler-Mods.ps1 -Taches 8
param([switch]$HorsLigne,[int]$Taches=4,[switch]$SourcesSeules)
$ErrorActionPreference='Stop'
$repo=Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$stage="$PSScriptRoot\sortie"
$buildId='hnh-gpt-mods-r4-d16d4af-1121'
& "$repo\Compiler-R4.ps1" -SourcesSeules

function New-DossierMods([string]$path){
    $null=[IO.Directory]::CreateDirectory($path)
    if([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint){throw "Lien refuse $path"}
}
function Test-FichierMods([string]$path){
    if([IO.File]::Exists($path) -and ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint)){throw "Lien refuse $path"}
}
function Copy-SourcesMods([string]$liste,[string]$base,[bool]$mods){
    $seen=@{}
    foreach($row in Get-Content -LiteralPath $liste){
        if($row -notmatch '^([0-9a-f]{64})  ([a-z0-9_+./-]+)$'){throw "Ligne invalide $row"}
        $hash=$Matches[1]
        $name=$Matches[2]
        $parts=$name.Split('/')
        if($parts -contains '..' -or $parts -contains '.' -or $parts -contains '' -or $parts[0] -eq 'target' -or $seen.ContainsKey($name)){throw "Chemin invalide $name"}
        if($mods -and $name -notmatch '^(apps|crates)/.+\.rs$'){throw "Source Mods inattendue $name"}
        $seen[$name]=$true
        $source=Join-Path $base $name
        Test-FichierMods $source
        if((Get-FileHash -LiteralPath $source).Hash -ne $hash){throw "Source differente $name"}
        $dir="$stage\moteur"
        for($i=0;$i -lt $parts.Count-1;$i++){$dir=Join-Path $dir $parts[$i];New-DossierMods $dir}
        $path=Join-Path $dir $parts[-1]
        Test-FichierMods $path
        [IO.File]::Copy($source,$path,$true)
    }
    if($mods -and $seen.Count -ne 22){throw 'Sources Mods incompletes'}
}

New-DossierMods $stage
New-DossierMods "$stage\moteur"
New-DossierMods "$stage\moteur\target"
Copy-SourcesMods "$repo\r4\sources.sha256" "$repo\r4\sortie\moteur" $false
Copy-SourcesMods "$PSScriptRoot\sources.sha256" "$PSScriptRoot\Sources" $true
foreach($file in 'Compiler-Moteur.ps1','versions.json','vodka.exe'){Test-FichierMods "$stage\$file"}
Copy-Item -LiteralPath "$repo\Compiler-Moteur.ps1" -Destination $stage -Force
@{buildId=$buildId} | ConvertTo-Json | Set-Content -LiteralPath "$stage\versions.json" -Encoding ASCII
if(!$SourcesSeules){
    & "$stage\Compiler-Moteur.ps1" -HorsLigne:$HorsLigne -Taches $Taches
    Copy-Item -LiteralPath "$stage\moteur\target\x86_64-pc-windows-msvc\release\vodka.exe" -Destination "$stage\vodka.exe" -Force
    Get-FileHash -LiteralPath "$stage\vodka.exe"
}
