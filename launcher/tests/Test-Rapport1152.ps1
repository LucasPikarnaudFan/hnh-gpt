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
# Une carte graphique perdue est un signal grave, compté une fois même si le moteur le redit sans heure ; les derniers gels avant l'arrêt sont gardés, pas seulement les premiers.
$origine=[DateTime]::UtcNow.AddSeconds(-600)
$d=New-Item -ItemType Directory -Path "$racine\carte-perdue"
$perte='host GPU device removed after a submission of 4 lists; device removed: The GPU device instance has been suspended. (0x887A0005)'
$l=@(0..79|ForEach-Object{$origine.AddSeconds(5*$_+1).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')+"  WARN gpu: hitch: frame interval exceeded threshold dt_ms=$(100+$_).5 draws=1"})
$l+=$origine.AddSeconds(420).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')+'  ERROR larp_gpu::host: '+$perte
$l+='larp: host GPU failure: '+$perte
$l+=$origine.AddSeconds(421).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')+'  WARN larp_gpu::pipeline: pipeline library refused the blob (0x887A0020)'
$l|Set-Content "$d\play.log.err" -Encoding UTF8
'-1'|Set-Content "$d\sortie.txt" -Encoding ASCII
$b=Importer-Bilan
if($b -notmatch 'graves reconnus · 1\.' -or $b -notmatch 'Erreur de périphérique graphique'){throw 'Carte perdue non reconnue, ou comptée deux fois'}
$gels=@([regex]::Matches($b,'(?m)^- [0-9:.]+ · Intervalle moteur ([0-9.]+) ms')|ForEach-Object{$_.Groups[1].Value})
if($gels.Count -ne 48 -or $gels[31] -ne '131.5' -or $gels[32] -ne '164.5' -or $gels[47] -ne '179.5' -or $b -notmatch '16 derniers intervalles'){throw "Derniers gels perdus : $gels"}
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
    (Marquer-Suivi 4 'hnh_style diagnostic=absent')
    (Marquer-Suivi 4 'hnh_style retenue=corps')
    (Marquer-Suivi 4 'hnh_style diagnostic=different')
    (Marquer-Suivi 4 'hnh_style diagnostic=instable')
    (Marquer-Suivi 4 'hnh_style retenue=corps')
    (Marquer-Suivi 4 'hnh_style diagnostic=partiel')
    (Marquer-Suivi 4 'hnh_style chargement=1')
    (Marquer-Suivi 5 'hnh_style retenue=vehicule')
    (Marquer-Suivi 6 'hnh_style annule=1')
    (Marquer-Suivi 7 'hnh_style pose=1 incomplet=0')
    (Marquer-Suivi 7 'hnh_veh1157 etape=depart')
    (Marquer-Suivi 7 'hnh_siege1157 etape=demande')
    (Marquer-Suivi 7 'hnh_siege1157 etape=accord')
    (Marquer-Suivi 7 'hnh_siege1157 etape=entree')
    (Marquer-Suivi 7 'hnh_siege1157 etape=place')
    (Marquer-Suivi 7 'hnh_siege1157 etape=confirme')
    (Marquer-Suivi 7 'hnh_siege1157 etape=attente')
    (Marquer-Suivi 7 'hnh_siege1157 etape=bloque')
    (Marquer-Suivi 7 'hnh_siege1157 etape=sortie')
    (Marquer-Suivi 7 'hnh_siege1157 etape=refus codeSECRET')
    (Marquer-Suivi 7 'hnh_siege1157 etape=codeSECRET')
    (Marquer-Suivi 7 'hnh_physique1157 verticale=0 rotation=1 frein=2 recopie=3')
    (Marquer-Suivi 7 'hnh_physique1157 verticale=4 rotation=5 frein=6 recopie=7')
    (Marquer-Suivi 7 'hnh_physique1157 verticale=9 rotation=9 frein=9 recopie=9 codeSECRET')
    (Marquer-Suivi 7 'hnh_veh1157 etape=retour codeSECRET')
    (Marquer-Suivi 8 'hnh_veh1157 etape=encombre')
    (Marquer-Suivi 9 'hnh_veh1157 etape=siege')
    (Marquer-Suivi 8 'hnh_style retenue=codeSECRET')
    (Marquer-Suivi 9 'hnh_style recu=1 codeSECRET')
    (Marquer-Suivi 9 'hnh_style confirme=1')
    (Marquer-Suivi 9 'hnh_style confirme=1 codeSECRET')
    (Marquer-Suivi 9 'hnh_style identique=1')
    (Marquer-Suivi 9 'hnh_style identique=1 codeSECRET')
    (Marquer-Suivi 9 'hnh_style diagnostic=absent codeSECRET')
    (Marquer-Suivi 9 'hnh_style diagnostic=codeSECRET')
    (Marquer-Suivi 9 'hnh_style retenue=corps codeSECRET')
    (Marquer-Suivi 9 'hnh_style chargement=0')
    (Marquer-Suivi 10 'hnh_liaisons pairs=2 mesures=2 extrapoles=2 figes=1 age_max_ms=270 sans_ping=1')
    (Marquer-Suivi 10 'hnh_passants demandes=4 lots=3 emis=0 recus=5 lies=2 ambigus=1 rejetes=1 max_cm=180 indispo=0')
    (Marquer-Suivi 10 'hnh_liaisons pairs=2 mesures=2 extrapoles=1 figes=2 age_max_ms=300 sans_ping=0')
    (Marquer-Suivi 10 'hnh_liaisons pairs=2 mesures=2 extrapoles=0 figes=0 age_max_ms=4294967296 sans_ping=1')
    (Marquer-Suivi 10 'hnh_liaisons pairs=2 mesures=2 extrapoles=0 figes=0 age_max_ms=16777216 sans_ping=1')
    (Marquer-Suivi 10 'hnh_passants demandes=2 lots=2 emis=0 recus=1 lies=1 ambigus=1 rejetes=0 max_cm=100 indispo=0')
    (Marquer-Suivi 10 'hnh_passants demandes=1 lots=1 emis=0 recus=1 lies=1 ambigus=0 rejetes=0 max_cm=251 indispo=0')
    (Marquer-Suivi 10 'hnh_liaisons pairs=2 mesures=1 extrapoles=1 figes=0 age_max_ms=310 sans_ping=1 codeSECRET')
    (Marquer-Suivi 10 'hnh_passants demandes=3 lots=2 emis=0 recus=2 lies=1 ambigus=0 rejetes=0 max_cm=230 indispo=0 codeSECRET')
    (Marquer-Suivi 10 'hnh_visible etat=masque')
    (Marquer-Suivi 10 'hnh_visible etat=transparent')
    (Marquer-Suivi 10 'hnh_visible etat=retabli')
    (Marquer-Suivi 10 'hnh_visible etat=ecart')
    (Marquer-Suivi 11 'hnh_visible etat=ecart')
    (Marquer-Suivi 11 'hnh_visible etat=bloque')
    (Marquer-Suivi 12 'hnh_visible etat=reprise')
    (Marquer-Suivi 12 'hnh_visible etat=verifie')
    (Marquer-Suivi 12 'hnh_visible etat=codeSECRET')
    (Marquer-Suivi 12 'hnh_visible etat=verifie codeSECRET')
    (Marquer-Suivi 12 'hnh_visible etat=masque|transparent')
    (Marquer-Suivi 10 'hnh_conduite blocages=2 degagements=3 attentes=4 poses_agees=5')
    (Marquer-Suivi 11 'hnh_conduite blocages=1 degagements=2 attentes=3 poses_agees=4')
    (Marquer-Suivi 12 'hnh_conduite blocages=9 degagements=9 attentes=9 poses_agees=9 codeSECRET')
    (Marquer-Suivi 13 'hnh_route contacts=1 rattrapages=228 retraits=0 refus=0 poses=13')
    (Marquer-Suivi 15 $invite.Replace('t=0 hot','t=15000 hot').Replace('frais=2','frais=1'))
    (Marquer-Suivi 15 'hnh_liaisons pairs=2 mesures=1 extrapoles=1 figes=0 age_max_ms=130 sans_ping=0')
    (Marquer-Suivi 20 $invite.Replace('t=0 hot','t=20000 hot').Replace('nb=3','nb=2').Replace('rep=2 frais=2','rep=1 frais=1'))
    (Marquer-Suivi 20 'hnh_liaisons pairs=1 mesures=1 extrapoles=0 figes=0 age_max_ms=35 sans_ping=1')
    (Marquer-Suivi 20 'hnh_passants demandes=3 lots=2 emis=0 recus=6 lies=3 ambigus=2 rejetes=2 max_cm=102 indispo=1')
    (Marquer-Suivi 25 $invite.Replace('t=0 hot','t=25000 hot').Replace('nb=3','nb=1').Replace('rep=2 frais=2','rep=0 frais=0'))
    (Marquer-Suivi 35 'hnh_style retenue=mission')
    (Marquer-Suivi 35 'hnh_style chargement=1')
    (Marquer-Suivi 35 'hnh_liaisons pairs=1 mesures=1 extrapoles=1 figes=1 age_max_ms=600 sans_ping=0')
    (Marquer-Suivi 35 'hnh_passants demandes=1 lots=1 emis=0 recus=1 lies=1 ambigus=0 rejetes=0 max_cm=250 indispo=0')
    (Marquer-Suivi 35 'hnh_visible etat=retabli')
)
$annonces |Set-Content "$d\shvi.log" -Encoding UTF8
$avant=$origine.AddSeconds(22).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')
$apres=$origine.AddSeconds(23).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ')
@(
    "$avant  INFO lecture"
    'larp: first-chance exception 0xc0000005 at codeSECRET'
    'larp: unhandled exception 0xc0000005 at codeSECRET'
    'autre ligne larp: Unhandled Exception 0xC0000005 at codeSECRET'
    "$apres  INFO suite"
) |Set-Content "$d\play.log.err" -Encoding UTF8
$null=$observerFin.Invoke($null,[object[]]@([string]$d.FullName,[string]$racine,'S',"$d\shvi.log",$origine,'codeSECRET',[int]-1073741819,$origine.AddSeconds(27),$true))
$b=Get-Content "$d\BILAN-ONLINE.md" -Encoding UTF8 -Raw
foreach($element in '0xC0000005','Écriture incomplète','2 s avant la fin','Module véhicules 1.15.7 détecté','place demandée','place accordée','occupant confirmé à la relecture','siège libéré','accès au siège bloqué','verticale 4, rotation 6, frein 8, recopie 10',"Exception non gérée · violation d’accès mémoire",'Signaux graves reconnus · 1','Lignes qui encadrent ce signal','placement demandé','place occupée','rôle actif sur ce PC · invité','3 → 2','2 → 1','encore frais','première anomalie de fraîcheur','blocages 3, dégagements 5, attentes 7, positions anciennes 9','228 corrections progressives','réceptions 1, préparations 1, applications complètes 1','annulations 1','Dernier motif · véhicule','Interruptions de plus de 12 s · 1'){
    if(!$b.Contains($element)){throw "Contexte d'incident, élément absent $element"}
}
if($b -match "codeSECRET|Dernier motif · mission|retour de la commande de placement|place refusée par l’hôte"){throw 'Fuite ou ligne hors période'}
if(!$b.StartsWith("# HNH Online $($as.GetName().Version.ToString(3)) · bilan de partie`n`nÉdition du bilan 1.17.0`n`n")){throw 'Édition du bilan absente sous le titre'}
foreach($element in 'Ma tenue · 1 confirmation(s)', 'Tenues déjà identiques · 1. Chargements lancés · 1.', 'corps non lu 1, corps différent sans pièce à charger 1, lecture instable 1, sélection partielle 1.', 'Reports liés au corps · 2.', "Reports d’apparence signalés · 3.", '· tenue déjà identique.'){
    if(!$b.Contains($element)){throw "Diagnostic d’apparence absent ou incorrect $element"}
}
foreach($element in 'Liaisons · 3 relevé(s)', 'Observations de joueurs distants 5, dont 2 sans ping exploitable.', "Positions avec âge connu 4, au-delà du tampon d’interpolation 3, dont 1 figée.", "horloge commune · 270 ms.", 'Passants · 2 intervalle(s)', 'Demandes 7, lots 5, observations émises 0, reçues 11, rejets 3, lectures indisponibles 1.', 'Correspondances possibles 5, cas ambigus 3.', 'Écart maximal des correspondances · 180 cm.'){
    if(!$b.Contains($element)){throw "Bilan réseau incorrect $element"}
}
$dernierVisible=$heure.AddSeconds(12).ToString('HH:mm:ss.fff',[Globalization.CultureInfo]::InvariantCulture)
foreach($element in 'masquages 1, transparences 1, écarts de position 2, blocages 1.', 'Rétablissements demandés 1, recréations demandées après écart prolongé 1.', 'Contrôles de visibilité réussis 1.', "Il ne garantit pas sa présence à l’écran.", "Dernier signal de visibilité · $dernierVisible · état de la réplique vérifié."){
    if(!$b.Contains($element)){throw "Bilan de visibilité incorrect $element"}
}
$incident="$racine\dernier-incident-online.md"
$empreinte=(Get-FileHash "$d\BILAN-ONLINE.md").Hash
if((Get-FileHash $incident).Hash -ne $empreinte){throw 'Incident non archivé'}
$d=New-Item -ItemType Directory -Path "$racine\partie-saine"
'0' |Set-Content "$d\sortie.txt" -Encoding Ascii
@(
    (Marquer-Suivi 5 'hnh_liaisons pairs=1 mesures=0 extrapoles=0 figes=0 age_max_ms=0 sans_ping=1')
    (Marquer-Suivi 10 'hnh_passants demandes=3 lots=3 emis=4 recus=0 lies=0 ambigus=0 rejetes=0 max_cm=0 indispo=0')
    (Marquer-Suivi 10 'hnh_visible etat=retabli')
) |Set-Content "$d\shvi.log" -Encoding UTF8
$b=Importer-Bilan
foreach($element in 'horloge commune · non mesuré.', 'observations émises 4, reçues 0', 'Écart maximal des correspondances · non mesuré.'){
    if(!$b.Contains($element)){throw "Une donnée absente a été remplacée par zéro $element"}
}
if(!$b.Contains('Contrôles de visibilité réussis 0.') -or !$b.Contains('· rétablissement demandé.')){throw 'Une demande seule a été présentée comme une confirmation'}
if(($b -match 'rôle actif|incomplète|0xC0000005')-or (Get-FileHash $incident).Hash -ne $empreinte){throw 'Une partie normale a remplacé le dernier incident'}
$d=New-Item -ItemType Directory -Path "$racine\demarrage"
'1' |Set-Content "$d\sortie.txt" -Encoding Ascii
(Marquer-Suivi 2 'hnh_veh1156b etape=depart') | Set-Content "$d\shvi.log" -Encoding UTF8
$b=Importer-Bilan
if(!$b.Contains('Module véhicules 1.15.6 B détecté')){throw 'Lecture de la version précédente'}
if($b -match 'Liaisons ·|Passants ·|Visibilité des répliques'){throw 'Les anciens journaux ne contiennent pas ces mesures'}
if(!$b.Contains('Édition du bilan 1.17.0') -or $b.Contains('Tenues déjà identiques')){throw 'Confusion entre édition du bilan et version du module'}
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
