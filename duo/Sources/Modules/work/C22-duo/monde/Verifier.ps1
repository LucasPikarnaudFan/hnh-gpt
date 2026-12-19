param([switch]$CompilationSeule)
$ErrorActionPreference='Stop'
$tool=Split-Path -Parent (Get-Command rustc.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$tmp0=$env:TMP; $temp0=$env:TEMP
$me=Get-Process -Id $PID
$before=$me.PriorityClass
Push-Location -LiteralPath $PSScriptRoot
try {
    $me.PriorityClass='Idle'
    $env:TMP=$PSScriptRoot; $env:TEMP=$PSScriptRoot
    $base='../../C22-V2-integration'
    $old='../../C22-reprise-19'
    foreach ($u in @(
        @{path="$base/monde.rs";child='trajet';dest='ensemble.rs'},
        @{path="$old/A5/trajet.rs";child='garde';dest='trajet.rs'}
    )){
        $body=[IO.File]::ReadAllBytes((Resolve-Path $u.path))
        $add=[Text.Encoding]::UTF8.GetBytes([Environment]::NewLine + ('#[path="{0}.rs"] pub(crate) mod {0};' -f $u.child) + [Environment]::NewLine)
        [IO.File]::WriteAllBytes((Join-Path $PSScriptRoot $u.dest), [byte[]]($body+$add))
    }
    if (!$CompilationSeule) {
    & "$tool/rustc.exe" --edition 2024 --test -C debuginfo=0 -C strip=debuginfo main.rs -o tests.exe
    if ($LASTEXITCODE) {throw 'Compilation des tests'}
    $result=& .\tests.exe --test-threads=1
    if ($LASTEXITCODE) { $result;throw 'Controles monde' }
    $result | Set-Content resultats.txt -Encoding UTF8
    $result
    }
    & "$tool/rustc.exe" --edition 2024 -C debuginfo=0 -C strip=debuginfo main.rs -o garde.exe
    if ($LASTEXITCODE) {throw 'Compilation du controle local'}
    if ($CompilationSeule) {return}
    & node.exe .\essai.cjs
    if ($LASTEXITCODE) {throw 'Rejeu des evenements'}
    @("$base/monde.rs","$base/acteurs.rs","$base/mission.rs","$base/histoire.rs","$old/A4/reprise.rs","$old/A5/trajet.rs",
      'main.rs','garde.rs','garde.cjs','essai.cjs','Verifier.ps1') |
        ForEach-Object { "$((Get-FileHash -LiteralPath $_).Hash)  $_" } | Set-Content sources.sha256 -Encoding ASCII
} finally {
    $env:TMP=$tmp0; $env:TEMP=$temp0
    $me.PriorityClass=$before
    Pop-Location
}
