# SPDX-License-Identifier: GPL-3.0-or-later
#requires -Version 7.2
param([switch]$AvecJeu,[switch]$SeulementVerifier)
$ErrorActionPreference='Stop'
$base=Join-Path $PSScriptRoot 'work\C22-duo'
& (Join-Path $PSScriptRoot 'Recompiler.ps1') -VerifierSeulement:$SeulementVerifier
if($SeulementVerifier){return}
Push-Location -LiteralPath $base
try {
    $cmd='references'
    if($AvecJeu){
        & .\acteurs\Compat.ps1
        $cmd='references-jeu'
    }
    & node.exe .\controle.cjs $cmd
    if($LASTEXITCODE){throw 'Inventaire incomplet'}
    & node.exe .\essai-profils.cjs
    if($LASTEXITCODE){throw 'Le test des deux profils a echoue'}
    if($AvecJeu){
        & node.exe .\duo.cjs controle
        if($LASTEXITCODE){throw 'Verification de la coop locale incomplete'}
    }
    Write-Output 'Termine. Ouvrir work\C22-duo\Duo.cmd'
}finally{Pop-Location}
