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
    ('['+$heure.AddSeconds(15).ToString('HH:mm:ss.fff')+'] [plugin] hnh_route contact_proche=1')
    ('['+$heure.AddSeconds(16).ToString('HH:mm:ss.fff')+'] [plugin] hnh_route contacts=2 rattrapages=28 retraits=3 refus=1 poses=122')
    ('['+$heure.AddSeconds(17).ToString('HH:mm:ss.fff')+'] [plugin] hnh_route contacts=2 rattrapages=28 retraits=3 refus=1 poses=122 codeSECRET')
    'vehicules : conflits=2 doublons=0 corrections=0'
)| Set-Content "$d\shvi.log" -Encoding UTF8
$iso=$origine.AddSeconds(7).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')
@('startup cache reuse shader_hits=4567 shader_misses=89','DLSS frame generation: on, requested (4x)',"$iso  WARN gpu: hitch: frame interval exceeded threshold title_drain_ms=31.5 dt_ms=168.4 draws=225 codeSECRET","$iso  ERROR DXGI_ERROR_DEVICE_REMOVED 192.168.10.11 X:\Exemple\JoueurTest")|Set-Content "$d\play.log" -Encoding UTF8
'-1'|Set-Content "$d\sortie.txt" -Encoding ASCII
$b=Importer-Bilan
foreach($x in 'Series S','4567','89','4','168.4','31.5','0xFFFFFFFF','175 ms','2 conflits','liaison · 1','reconnus · 1','3 relev','relevés · 1','modules · 3','Personnage toujours absent','Véhicule toujours absent','2 rapprochements','28 corrections progressives','3 véhicules rendus','122 poses proposées','Dernière protection de proximité'){if(!$b.Contains($x)){throw $x}}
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
# Rejouer une sortie anormale sur un profil factice. La partie qui suit ne
# doit ni effacer l'incident ni réutiliser les données de l'invité.
$observerFin=$as.GetType('Hnh.RapportOnline1152',$true).GetMethod('TerminerAvecSortie',[Reflection.BindingFlags]'Static,NonPublic')
$d=New-Item -ItemType Directory -Path "$racine\incident"
# Le journal conserve les millisecondes, la fin de processus a la même précision dans ce scénario.
$baseTemps=[DateTime]::UtcNow.AddSeconds(-120)
$origine=$baseTemps.AddTicks(-($baseTemps.Ticks % [TimeSpan]::TicksPerMillisecond))
$heure=$origine.ToLocalTime()
function Marquer-Suivi([int]$s,[string]$texte){
    '['+$heure.AddSeconds($s).ToString('HH:mm:ss.fff')+'] [plugin] '+$texte
}
$invite='hnh_suivi t=0 hot=0 nb=3 etat=4 mods=0 crea=1 rep=2 frais=2 auto=2 assis=2 ping=79 conflits=0 doublons=0 corrections=0'
$annonces=@(
    (Marquer-Suivi 0 $invite)
    (Marquer-Suivi 1 'hnh_style activation=1 lecture=1')
    (Marquer-Suivi 2 'hnh_style envoi=1')
    (Marquer-Suivi 3 'hnh_style recu=1')
    (Marquer-Suivi 4 'hnh_style preparation=1')
    (Marquer-Suivi 5 'hnh_style retenue=vehicule')
    (Marquer-Suivi 6 'hnh_style annule=1')
    (Marquer-Suivi 7 'hnh_style pose=1 incomplet=0')
    (Marquer-Suivi 7 'hnh_veh1156b etape=depart')
    (Marquer-Suivi 7 'hnh_veh1156b etape=retour codeSECRET')
    (Marquer-Suivi 8 'hnh_veh1156b etape=encombre')
    (Marquer-Suivi 9 'hnh_veh1156b etape=siege')
    (Marquer-Suivi 8 'hnh_style retenue=codeSECRET')
    (Marquer-Suivi 9 'hnh_style recu=1 codeSECRET')
    (Marquer-Suivi 10 'hnh_conduite blocages=2 degagements=3 attentes=4 poses_agees=5')
    (Marquer-Suivi 11 'hnh_conduite blocages=1 degagements=2 attentes=3 poses_agees=4')
    (Marquer-Suivi 12 'hnh_conduite blocages=9 degagements=9 attentes=9 poses_agees=9 codeSECRET')
    (Marquer-Suivi 13 'hnh_route contacts=1 rattrapages=228 retraits=0 refus=0 poses=13')
    (Marquer-Suivi 15 $invite.Replace('t=0 hot','t=15000 hot').Replace('frais=2','frais=1'))
    (Marquer-Suivi 20 $invite.Replace('t=0 hot','t=20000 hot').Replace('nb=3','nb=2').Replace('rep=2 frais=2','rep=1 frais=1'))
    (Marquer-Suivi 25 $invite.Replace('t=0 hot','t=25000 hot').Replace('nb=3','nb=1').Replace('rep=2 frais=2','rep=0 frais=0'))
    (Marquer-Suivi 35 'hnh_style retenue=mission')
)
$annonces |Set-Content "$d\shvi.log" -Encoding UTF8
$null=$observerFin.Invoke($null,[object[]]@([string]$d.FullName,[string]$racine,'S',"$d\shvi.log",$origine,'codeSECRET',[int]-1073741819,$origine.AddSeconds(27),$true))
$b=Get-Content "$d\BILAN-ONLINE.md" -Encoding UTF8 -Raw
foreach($element in '0xC0000005','Écriture incomplète','2 s avant la fin','Module véhicules 1.15.6 B détecté','placement demandé','place occupée','rôle actif sur ce PC · invité','3 → 2','2 → 1','encore frais','première anomalie de fraîcheur','blocages 3, dégagements 5, attentes 7, positions anciennes 9','228 corrections progressives','réceptions 1, préparations 1, applications complètes 1','annulations 1','Dernier motif · véhicule','Interruptions de plus de 12 s · 1'){
    if(!$b.Contains($element)){throw "Contexte d'incident, élément absent $element"}
}
if(!$b.Contains('HNH Online '+$as.GetName().Version.ToString(3)+' · bilan de partie')){throw 'Version publiée absente du rapport'}
if($b -match 'codeSECRET|Dernier motif · mission|retour de la commande de placement'){throw 'Fuite ou ligne hors période'}
$incident="$racine\dernier-incident-online.md"
$empreinte=(Get-FileHash "$d\BILAN-ONLINE.md").Hash
if((Get-FileHash $incident).Hash -ne $empreinte){throw 'Incident non archivé'}
$d=New-Item -ItemType Directory -Path "$racine\partie-saine"
'0' |Set-Content "$d\sortie.txt" -Encoding Ascii
$b=Importer-Bilan
if(($b -match 'rôle actif|incomplète|0xC0000005')-or (Get-FileHash $incident).Hash -ne $empreinte){throw 'Une partie normale a remplacé le dernier incident'}
$d=New-Item -ItemType Directory -Path "$racine\demarrage"
'1' |Set-Content "$d\sortie.txt" -Encoding Ascii
$b=Importer-Bilan
if(!$b.Contains('Aucun rôle actif observé')-or (Get-FileHash $incident).Hash -ne (Get-FileHash "$d\BILAN-ONLINE.md").Hash){throw 'Sortie avant connexion non archivée'}
$drainer=$as.GetType('Hnh.OnlineXS',$true).GetMethod('DrainerJournal',[Reflection.BindingFlags]'Static,NonPublic')
$entree=[IO.MemoryStream]::new([byte[]]::new(220000))
$sortie=[IO.MemoryStream]::new()
$sortie.Dispose()
try {
    $controle=$drainer.Invoke($null,[object[]]@($entree,$sortie))
    if(!$controle.Wait(10000)-or $controle.Result -or $entree.Position -ne $entree.Length){throw 'Flux non vidé sur erreur'}
} finally {$entree.Dispose()}
"OK diagnostic de fin, protections, apparences, interruption, incident conservé et flux en erreur"
