# SPDX-License-Identifier: GPL-3.0-or-later
param()
$ErrorActionPreference='Stop'
$base=if($env:HNH_TEST_ROOT){$env:HNH_TEST_ROOT}else{[IO.Path]::GetTempPath()}
$d=Join-Path $base ('cadence-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $d -Force
$racine=Split-Path -Parent $PSScriptRoot
$cs=Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1
if(!$cs){throw 'Compilateur Roslyn absent'}
$fw=Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
$dll=Join-Path $d 'cadence.dll'
# Compiler la fonction de validation des chemins du vrai launcher sans ses autres modules WPF.
$original=[IO.File]::ReadAllText("$racine\src\DetectionLocale.cs")
$fin=$original.IndexOf('    // Le Shell fournit',[StringComparison]::Ordinal)
if($fin -lt 0){throw 'Isoler à nouveau DetectionLocale.Local dans le test'}
[IO.File]::WriteAllText("$d\Local.cs",$original.Substring(0,$fin)+"} }",[Text.UTF8Encoding]::new($false))
& $cs.FullName /nologo /target:library /noconfig /nostdlib+ /langversion:7.3 /platform:x64 /optimize+ /debug- /codepage:65001 /warn:4 /utf8output "/reference:$fw\mscorlib.dll" "/reference:$fw\System.dll" "/reference:$fw\System.Core.dll" "/out:$dll" "$d\Local.cs" "$racine\src\CadenceOnline1152.cs"
if($LASTEXITCODE){throw 'Échec de compilation du contrôle'}
$api=[Reflection.Assembly]::LoadFile($dll).GetType('Hnh.CadenceOnline1152',$true).GetMethod('Analyser',[Reflection.BindingFlags]'Static,NonPublic')
$csv=Join-Path $d 'latence.csv'
$utf8=New-Object Text.UTF8Encoding($false)
$script:compte=0
function Mesurer-CadenceHnh([string]$racineTest) {
    $texte=$api.Invoke($null,@($racineTest))
    if(!$texte.StartsWith("## Cadence locale") -or $texte -match 'PRIVE|https?://|[A-Za-z]:\\|latence\.csv'){throw 'Sortie non anonymisée'}
    return $texte
}
function Confirmer-CadenceHnh([string]$texte,[string]$fragment) {
    if(!$texte.Contains($fragment)){throw "Attendu $fragment dans $texte"}
    $script:compte++
}
function Simuler-CadenceHnh([string]$contenu){
    [IO.File]::WriteAllText($csv,$contenu,$utf8)
    return Mesurer-CadenceHnh $d
}
Confirmer-CadenceHnh (Mesurer-CadenceHnh $d) 'Aucune trace locale'
Confirmer-CadenceHnh (Simuler-CadenceHnh '') 'Trace vide'
Confirmer-CadenceHnh (Simuler-CadenceHnh "n,PRIVE") 'Colonnes'
Confirmer-CadenceHnh (Simuler-CadenceHnh "frame,sim_start_us,frame") 'hors limites'
Confirmer-CadenceHnh (Simuler-CadenceHnh ("frame,sim_start_us`n"+('A'*2048))) 'hors limites'
Confirmer-CadenceHnh (Simuler-CadenceHnh "frame,sim_start_us`n0,100`n1,200") 'insuffisantes'
$donnees=New-Object Text.StringBuilder
$null=$donnees.AppendLine('frame,sim_start_us,pc_us,card_us,present_us,PRIVE')
$us=1234L
for($i=0;$i -le 1000;$i++){
    if($i -eq 1000){$us+=100000L} elseif($i){$us+=20000L}
    $null=$donnees.AppendLine("$i,$us,38000,17500,400,PRIVE")
}
$bilan=Simuler-CadenceHnh $donnees.ToString()
foreach($attendu in '49,80 FPS','1 % bas 35,71 FPS','0,1 % bas 10,00 FPS','1000 intervalles','1 ≥ 100 ms',
'| Entre simulations | 1000 | 20,080 | 20,000 | 20,000 | 20,000 | 100,000 |',
'| T+00:00:19,980 | 100,000 | 38,000 | 17,500 | 0,400 |','Heure locale non confirmée','GPU occupé | 0 | NA'){
    Confirmer-CadenceHnh $bilan $attendu
}
$donnees.Clear()|Out-Null
$null=$donnees.AppendLine('sim_start_us,frame')
for($i=0;$i -le 125;$i++){
    if($i -eq 70){$null=$donnees.AppendLine("PRIVE")}
    if($i -ne 50){$null=$donnees.AppendLine((100+$i*1000000).ToString()+","+$i)}
}
$bilan=Simuler-CadenceHnh $donnees.ToString()
foreach($attendu in '125 relevés valides','122 intervalles','2 ruptures','1 numéro','1 ligne','0,1 % bas NA','| 00:01 |','| 00:02 |'){
    Confirmer-CadenceHnh $bilan $attendu
}
"$script:compte contrôles validés"
