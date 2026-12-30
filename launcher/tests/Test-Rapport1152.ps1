# SPDX-License-Identifier: GPL-3.0-or-later
# Tests hors jeu, .NET Framework 4.8
param([Parameter(Mandatory=$true)][string]$Binaire)
$ErrorActionPreference='Stop'
$base=if($env:HNH_TEST_ROOT){$env:HNH_TEST_ROOT}else{[IO.Path]::GetTempPath()}
$racine=Join-Path $base ('bilan-'+[guid]::NewGuid().ToString('N'))
$Binaire=(Resolve-Path -LiteralPath $Binaire).ProviderPath
$d=New-Item -ItemType Directory -Path "$racine\partie"
$as=[Reflection.Assembly]::LoadFile($Binaire)
$m=$as.GetType('Hnh.RapportOnline1152',$true).GetMethod('Terminer',[Reflection.BindingFlags]'Static,NonPublic')
$serie='S'
$origine=[DateTime]::UtcNow.AddSeconds(-120)
$heure=$origine.ToLocalTime()
function Importer-Bilan {
    $null=$m.Invoke($null,[object[]]@([string]$d.FullName,[string]$racine,[string]$serie,[string]"$d\shvi.log",[datetime]$origine))
    if(!(Test-Path -LiteralPath "$d\BILAN-ONLINE.md") -or (Get-FileHash "$d\BILAN-ONLINE.md").Hash -ne (Get-FileHash "$racine\dernier-bilan-online.md").Hash){throw 'Archive absente ou differente'}
    Get-Content "$d\BILAN-ONLINE.md" -Raw -Encoding UTF8
}
$suivi="hnh_suivi t=0 hot=1 nb=2 etat=2 mods=1 crea=2 rep=1 frais=1 auto=1 assis=0 ping=34 conflits=0 doublons=0 corrections=0"
@(
    ('['+$heure.ToString('HH:mm:ss.fff')+'] JoueurTest '+$suivi)
    ('['+$heure.AddSeconds(5).ToString('HH:mm:ss.fff')+'] '+$suivi.Replace('t=0 hot','t=5000 hot').Replace('34 conflits=0','175 conflits=2').Replace('rep=1 frais=1','rep=0 frais=0'))
    ('['+$heure.AddSeconds(10).ToString('HH:mm:ss.fff')+'] '+$suivi.Replace('t=0 hot','t=10000 hot').Replace('34 conflits=0','0 conflits=2').Replace('etat=2','etat=5').Replace('mods=1','mods=0'))
    ('['+$heure.AddSeconds(15).ToString('HH:mm:ss.fff')+'] '+$suivi+' codeSECRET')
    ('['+$heure.AddSeconds(12).ToString('HH:mm:ss.fff')+'] pantins : joueur 1, son personnage n''est pas arrive en vingt secondes : redemande')
    ('['+$heure.AddSeconds(13).ToString('HH:mm:ss.fff')+'] vehicules : numero 88, la voiture n''est pas arrivee en vingt secondes : redemandee')
    ('['+$heure.AddSeconds(14).ToString('HH:mm:ss.fff')+'] carte : la fonction codeSECRET manque a ce jeu')
    'vehicules : conflits=2 doublons=0 corrections=0'
)| Set-Content "$d\shvi.log" -Encoding UTF8
$iso=$origine.AddSeconds(7).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')
@('startup cache reuse shader_hits=4567 shader_misses=89','DLSS frame generation: on, requested (4x)',"$iso  WARN gpu: hitch: frame interval exceeded threshold title_drain_ms=31.5 dt_ms=168.4 draws=225 codeSECRET","$iso  ERROR DXGI_ERROR_DEVICE_REMOVED 192.168.10.11 X:\Exemple\JoueurTest")|Set-Content "$d\play.log" -Encoding UTF8
'-1'|Set-Content "$d\sortie.txt" -Encoding ASCII
$b=Importer-Bilan
foreach($x in 'Series S','4567','89','4','168.4','31.5','0xFFFFFFFF','175 ms','2 conflits','liaison · 1','reconnus · 1','3 relev','relevés · 1','modules · 3','Personnage toujours absent','Véhicule toujours absent'){if(!$b.Contains($x)){throw $x}}
$csv=Import-Csv "$d\suivi-online.csv"
if($csv.Count -ne 3 -or $csv[1].ping_max_ms -ne 175 -or $csv[2].etat -ne 5){throw 'CSV'}
if(($b+(Get-Content "$d\suivi-online.csv" -Raw)) -match 'JoueurTest|codeSECRET|192\.168|Users'){throw 'Contenu interdit'}
$origine=[DateTime]::UtcNow.AddMinutes(2)
$d=New-Item -ItemType Directory -Path "$racine\autre"
Copy-Item "$racine\partie\shvi.log" $d.FullName
$b=Importer-Bilan
if($b -notmatch 'Suivi absent' -or $b -match '175 ms' -or (Test-Path "$d\suivi-online.csv")){throw 'Fuite entre parties'}
"OK export, anonymisation, etats, incident, ancien journal, CSV, compteurs, index"
# Même ordonnanceur de sortie que la partie, un petit processus Windows en guise de moteur
$echantillon=Join-Path $racine 'echantillon.txt'
'startup cache reuse shader_hits=9981 shader_misses=29' | Set-Content $echantillon -Encoding Ascii
$obs=$as.GetType('Hnh.OnlineXS',$true).GetMethod('Observer',[Reflection.BindingFlags]'Static,NonPublic')
foreach($rc in 0,1){
    $p=[Diagnostics.ProcessStartInfo]::new()
    $p.FileName=Join-Path ([Environment]::SystemDirectory) 'findstr.exe'
    $p.Arguments=if($rc){'autre "'+$echantillon+'"'}else{'startup "'+$echantillon+'"'}
    $p.UseShellExecute=$false
    $p.RedirectStandardOutput=$p.RedirectStandardError=$p.CreateNoWindow=$true
    $d=New-Item -ItemType Directory -Path "$racine\moteur$rc"
    $val=$obs.Invoke($null,[object[]]@($p,[string]$d.FullName,[string]$racine,'S',"$d\shvi.log"))
    $txt=Get-Content "$d\BILAN-ONLINE.md" -Raw -Encoding UTF8
    if($val -ne $rc -or (!$rc -and $txt -notmatch '9981') -or ($rc -and $txt -notmatch '0x00000001') -or $txt -match 'interrompue'){throw 'Fin de processus'}
}
"OK fermeture complete, relecture stdout, sortie en erreur"
