# Assemble uniquement les sources répertoriées de PC43 R4, puis lance Cargo.
param([switch]$HorsLigne,[int]$Taches=4,[switch]$SourcesSeules)
$ErrorActionPreference='Stop'
$meta=(Get-Content -Raw -LiteralPath "$PSScriptRoot\versions.json" | ConvertFrom-Json).soloR4
if($meta.buildId -notmatch '^[a-zA-Z0-9._-]+$'){throw 'Identifiant R4 invalide'}
$stage="$PSScriptRoot\r4\sortie"
function New-DossierR4([string]$path){
    $null=[IO.Directory]::CreateDirectory($path)
    if([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint){throw "Lien refusé $path"}
}
New-DossierR4 $stage
New-DossierR4 "$stage\moteur"
$all=@{}
$rows=Get-Content -LiteralPath "$PSScriptRoot\r4\sources.sha256"
foreach($row in $rows){
    if($row -notmatch '^([0-9a-f]{64})  ([a-z0-9_+./-]+)$'){throw "Ligne invalide $row"}
    $hash=$Matches[1]
    $name=$Matches[2]
    $parts=$name.Split('/')
    if($parts -contains '..' -or $parts -contains '.' -or $parts -contains '' -or $parts[0] -eq 'target' -or $all.ContainsKey($name)){throw "Chemin invalide $name"}
    $all[$name]=$true
    $source="$PSScriptRoot\r4\Moteur\$name"
    if(![IO.File]::Exists($source)){$source="$PSScriptRoot\moteur\$name"}
    if((Get-FileHash -LiteralPath $source).Hash -ne $hash){throw "Source différente $name"}
    $dir="$stage\moteur"
    for($i=0;$i -lt $parts.Count-1;$i++){$dir=Join-Path $dir $parts[$i];New-DossierR4 $dir}
    $path=Join-Path $dir $parts[-1]
    if([IO.File]::Exists($path) -and ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint)){throw "Lien refusé $path"}
    [IO.File]::Copy($source,$path,$true)
}
if($all.Count -ne $meta.sources){throw 'Sources R4 incomplètes'}
Copy-Item -LiteralPath "$PSScriptRoot\Compiler-Moteur.ps1" -Destination $stage -Force
@{buildId=$meta.buildId} | ConvertTo-Json | Set-Content -LiteralPath "$stage\versions.json" -Encoding ASCII
if(!$SourcesSeules){& "$stage\Compiler-Moteur.ps1" -HorsLigne:$HorsLigne -Taches $Taches}
