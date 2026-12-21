import json,statistics,math
from trace23 import mean
def fmt(x,unit=''):
    return 'INCONNU' if x is None else format(x,'.2f').replace('.',',')+unit
def lines(rows):return '\n'.join('- '+v for v in rows)
def details(tr,c,s,a,resource):
    T=tr.tables
    b=[r for r in tr.blocks if r['valid'] and r['phase']=='jeu']
    groups={v['groupe']:v for v in a['comparaisons']}
    def g(k,x):return groups.get(k,{}).get(x)
    def avg(k,f=1):
        den=sum(r['count'] for r in b if r.get(k)!=None)
        return sum(r[k]*r['count'] for r in b if r.get(k)!=None)*f/den if den else None
    def mx(k):return max((r[k] for r in b if r.get(k)!=None),default=None)
    def sec(k):return fmt(avg(k),' ms')
    def mem(k):return fmt(avg(k,2**-30),' Gio')
    def rate(k):return fmt(avg(k),' %')
    def gap(k):return fmt(1000/g(k,'fps')-1000/60 if g(k,'fps') else None,' ms')
    def agg(k):return fmt(sum(r[k] for r in b)/sum(r['frames'] for r in b)/1000 if b and all(k in r for r in b) else None,' ms')
    stamps=T.get('gpu_queues',[])
    observed=[r for r in stamps if r.get('queue')=='graphics']
    gpu=mean(observed,'ms_per_frame')
    dlss=mean([r for r in T.get('gpu_passes',[]) if 'dlss' in str(r.get('family','')).lower()],'ms_per_frame')
    clocks=[abs(r['clock_delta_us']) for r in T.get('focus',[]) if 'clock_delta_us' in r]
    free=min((r['available_B']/2**30 for r in T.get('ram',[]) if r.get('available_B')!=None),default=None)
    extra=sum(r.get('extra',0) for r in tr.blocks)
    n=len(tr.blocks);bad=sum(1 for r in tr.blocks if not r['valid'])
    picked=sum(bool(T.get(k)) for k in coverage)
    rankings=a['persistants'][:3]
    ranking='   ·   '.join(str(i+1)+'. '+r['famille']+' '+fmt(r['part_pct'],' %')+' ('+r['confiance']+')' for i,r in enumerate(rankings)) or 'INCONNU'
    close='Relecture partielle PC43 du 20/12/2026, hors ligne' if s['replay'] else ('Collecte partielle' if s['partial'] else 'Durée cible observée')
    from court23 import resume
    diag=resume(tr,c,s)
    header=close+'   •   Series '+c['series']+'   /   '+c['api']+'   /   '+c['mode']
    cost=fmt(c['tracker_cpu_us']*100/c['wall_us'],' % d’un cœur') if c.get('wall_us') else 'INCONNU'
    performance=f"{s['seconds']/60:.2f} min de jeu estimées  ·  {s['count']} intervalles  ·  {fmt(s['fps'])} FPS moteur  ·  1 % bas {fmt(s['low1'])}  ·  0,1 % bas {fmt(s['low01'])}"
    status=f"{diag['status']}   ·   {diag['valid_intervals']}/{diag['all_intervals']} intervalles retenus   ·   {diag['submission_blocks']}/{diag['valid_game_blocks']} blocs avec soumission"
    if c['mode']=='court-b':
        status+='   ·   '+str(diag['chain_events'])+' événements CPU   ·   familles GPU '+('concordantes' if diag['gpu_control_valid'] else 'à vérifier')
    summary='\n'.join([header,performance,status,
      f"P99 {fmt(s['p99_ms'],' ms')}   ·   {s['stutters']} saccades   ·   {s['freezes']} gels   ·   Moyenne {fmt(s['mean_ms'],' ms')}   ·   Écart à 60 FPS {fmt(s['gap_ms'],' ms')}",
      f"CPU préparation {agg('prep_us')}   ·   Envoi avec traduction {sec('submit_ms')}   ·   Attente GPU côté hôte {agg('gpu_wait_us')}",
      f"Attente de traduction • travailleur {sec('worker_wait_ms')} sur {diag['worker_blocks']} blocs • présentateur {sec('thin_wait_ms')} sur {diag['presenter_blocks']} blocs",
      f"Présentation {sec('host_present_ms')}   ·   Drain {sec('drain_present_ms')}   ·   Segments GPU, {diag['graphics_reports']} rapports toutes phases {fmt(gpu,' ms')}",
      f"RAM résidente {mem('working_B')}   ·   VRAM locale {mem('local_used')}   ·   Activité carte {rate('util_gpu_pct')}",
      f"Affichage physique, latence des commandes et chemin critique non mesurés   ·   {extra} images supplémentaires hors référence",
      f"Collecteur {cost}, effet FPS non mesuré   ·   {picked}/{len(coverage)} familles renseignées   ·   {len(a['incidents'])} épisodes fusionnés",
      'Associations à vérifier   '+ranking])
    panel=performance+'\nCharge dense '+fmt(g('dense','fps'),' FPS')+'   /   GPU '+rate('util_gpu_pct')+'   /   '+c['series']+' '+c['api']+' '+c['mode']
    answers=[
    f"[C] Les {g('38–42','frames') or 0} intervalles des blocs 38–42 donnent {fmt(g('38–42','fps'),' FPS')}. Écart moyen signé {gap('38–42')}. Cause unique INCONNUE. Rapprocher les attentes au niveau de chaque liste.",
    f"[M/C] Activité carte {rate('util_gpu_pct')}, moteur 3D du processus {rate('hnh_3d_pct')}, puissance {fmt(avg('power_mW',.001),' W')}. Charge externe et dépendances possibles. Pour distinguer manque de travail et unités saturées, mesurer l’occupation et les files simultanément.",
    f"[M/C] Fil le plus chargé {rate('top_thread_pct')}, processus {fmt(avg('process_cores'))} cœurs équivalents. [I] Une limite CPU causale nécessite des jalons de fin de simulation et d’envoi reliés aux mêmes images.",
    f"[I] {len(T.get('gpu_timestamps',[]))} écarts horodatés toutes phases. Une absence de soumission ne démontre pas à elle seule une absence de travail. Comparer les files et leurs clôtures.",
    f"[M] {len(T.get('gpu_passes',[]))} lignes de familles GPU. [I] Une saturation spécifique exige les compteurs d’unités ou une comparaison ciblée. Le temps de file ne mesure pas l’activité ALU.",
    f"[C] Travailleur d’envoi {sec('submit_ms')}, retard au départ {sec('lag_ms')}. [I] Part bloquante de la traduction INCONNUE. Le compteur thin_wait du présentateur est distinct de celui du travailleur. La durée du travailleur inclut d’autres opérations et peut recouvrir le CPU.",
    f"[C] Drain {sec('drain_present_ms')}, présentation {sec('host_present_ms')}, attente GPU hôte {agg('gpu_wait_us')}. Ces postes ne sont pas additifs. Comparer présentation et préparation à charge égale.",
    f"[I] {len(T.get('intervalles_soumission',[]))} fenêtres de détail. Le découpage C30 désactive le profil PC de référence. Mesurer séparément début et fin d’envoi sans modifier sa politique.",
    f"[M] {len(T.get('routes_buffers',[]))} relevés de routage. INCONNU pour les doublons utiles ou éliminables. Nécessite des identifiants de générations de ressources.",
    f"[M] {len(T.get('gpu_pipelines_couteux',[]))} groupes classés. Les groupes visibles ne sont pas des identités persistantes de shaders. Hors couverture, coût INCONNU. Séparer blocages de création et durée d’exécution.",
    "[I] INCONNU. Les agrégats de passes ne mesurent pas l’effet propre de la traduction des shaders. Comparer des charges fonctionnellement identiques.",
    f"[C] Transferts hôte {agg('copy_us')}, retours {agg('back_us')}, moteur de copie {rate('hnh_copy_pct')}. [I] Pour le débit limitant il manque une jointure entre clôture de copie et premier consommateur.",
    f"[M] {len(T.get('chargements',[]))} relevés de chargement, {len(T.get('blocages_pso',[]))} blocages de pipelines toutes phases. Vérifier leurs horloges autour des pics. Une concomitance ne suffit pas.",
    f"[C] Disponible système au minimum {fmt(free,' Gio')} toutes phases. Working set en jeu {mem('working_B')}, privé {mem('private_B')}. [I] Confirmer avec défauts matériels, lectures disque et pression d’autres processus.",
    f"[C] Budget local moyen {mem('local_budget')}, maximum des relevés locaux moyens par bloc {fmt(mx('local_used')/2**30 if mx('local_used')!=None else None,' Gio')}. [I] Allocation et utilisation utile diffèrent. Comparer évictions et réutilisations.",
    f"[C] Segment partagé {mem('shared_used')}. [I] La valeur inclut des allocations légitimes et ne quantifie pas le coût de la mémoire unifiée. Mesurer octets redondants et clôtures.",
    f"[M] {len(T.get('cpu_par_coeur',[]))} points logiques. [I] L’affinité autorisée ne décrit pas les migrations. Il faut une trace d’ordonnancement pour attribuer les retards aux P ou E.",
    "[I] INCONNU. Faire ensuite un essai à nombre de travailleurs fixé et mesurer les attentes, le débit et les changements de contexte par rôle.",
    f"[M/C] {len(T.get('attentes_ecriture',[]))} relevés d’attentes d’écriture, retard de lancement {sec('lag_ms')}. Déterminer le propriétaire du verrou et la chaîne critique avant toute correction.",
    f"[C] Attente hôte visible {agg('gpu_wait_us')} par image. [I] Nécessité des synchronisations INCONNUE sans chronologie producteur, signal et consommateur.",
    f"[M] {len(T.get('presentation',[]))} fenêtres deux étages, {len(T.get('cout_traduction',[]))} envoi. "+("Traces historiques, configuration complète INCONNUE." if c['replay'] else "Contrôle de politique PC43 à 15 requis au démarrage réel. Une option demandée ne démontre pas son activation à chaque image."),
    f"[I] Présentation déclarée {c['api']}. Aucun A/B causal par cette seule prise. Comparer la même scène avec le même cache et les mêmes surfaces.",
    f"[C] Appel de présentation {sec('host_present_ms')}. [I] Latence d’affichage INCONNUE, à mesurer séparément du temps CPU de l’appel avec des dates de présentation effectives.",
    f"[M] {len(T.get('reconstruction',[]))} valeurs maximales de contexte. Couples largeur image et sortie en jeu {sorted(set((v.get('image_w',0),v.get('output_w',0)) for v in b))[:6]}. [I] Vérifier les tailles effectives et l’ordre des passes avant de conclure à un traitement double.",
    f"[M] {len(tr.markers)} marqueurs. Comparer les fenêtres voisines aux témoins. Sans marqueur, le symptôme visuel reste INCONNU.",
    f"[C] DLSS {fmt(dlss,' ms')} par rapport disponible, toutes phases. [I] Coût incrémental à isoler sur une paire à résolution interne comparable.",
    f"[M] {extra} images supplémentaires comptées toutes phases. Les blocs concernés restent séparés. Coût incrémental INCONNU sans contrôle identique.",
    f"[C] Écarts moyens signés au budget de 60 FPS, jeu {gap('jeu')}, charge dense {gap('dense')}, légère {gap('leger')}. Écart du P99 au budget {fmt(s['p99_ms']-1000/60 if s['p99_ms'] else None,' ms')}.",
    "[I] INCONNU. Les durées mélangent appels CPU, exécution différée et échantillons de file. Il faut des identifiants communs et bornes synchronisées. Aucun reste artificiel par soustraction.",
    f"[H] Signaux associés au dépassement ordinaire par bloc, {ranking}. D’abord corréler fin de préparation et premier envoi, ensuite vérifier les trous GPU sur les mêmes lots, enfin isoler les défauts de résidence et compilations. Aucun gain promis."
    ]
    questions=resource('questions.txt').strip().splitlines()
    assert len(questions)==len(answers)==30
    refs=['14','05','04','05','05','06','10','06','07','05','05','07','08','07','07','07','04','04','06','10','06','10','10','10','10','05','03','14','03','11']
    qa='\n\n'.join('## '+q+'\n\n'+v+f' Voir groupes {ref} et 03.' for q,v,ref in zip(questions,answers,refs))
    intro=f"""# HNH Performance Hunter — PC43

{summary}

## Lecture des résultats

[C] La part du dépassement imputable aux intervalles inférieurs à 50 ms atteint {fmt(g('jeu','ordinary_pct'),' %')}. C’est un bilan de durées, sans estimation du temps récupérable. [E] La charge dense désigne au moins 8 000 dessins par image en moyenne de bloc. {g('dense','frames') or 0} intervalles, {fmt(g('dense','fps'),' FPS')}. Le classement repose sur des associations de bloc à faible confiance.

[M] {len(tr.frames)} intervalles conservés dans {n} blocs, dont {bad} invalides. [E] {len(b)} blocs retenus. Les phases écartées du résumé sont dans les CSV. Les images générées sont comptées au niveau du bloc, sans inventer leur position. Les FPS physiques de l’écran demeurent inconnus.

Les chiffres de synthèse sont [C], calculés à partir des intervalles [M] et des sondes disponibles. Les valeurs d’activité moyennes utilisent le nombre d’intervalles par bloc comme poids, uniquement pour les blocs avec échantillons. Les segments GPU sont séparés des intervalles entre listes. Les durées de segments sont des moyennes des rapports disponibles toutes phases, y compris les chargements. Le classement visible est tronqué. Le délai avant envoi est inclus dans les intervalles entre listes. Aucune soustraction des intervalles aux segments ne définit un temps de travail. Les marqueurs et les exemples ne valent pas preuve causale.

## Données de contrôle

Fin de collecte {c['fin']}. Écart maximal absolu de l’horloge murale à la référence monotone {fmt(max(clocks) if clocks else None,' µs')}. Les dates individuelles sont reconstruites depuis la fin des blocs et comportent une incertitude sur leur position absolue.

"""
    return summary,panel,intro+qa,answers
coverage={
'cpu_global':'Compteurs processus et système', 'cpu_par_coeur':'Windows, par processeur logique','cpu_par_fil':'Windows, fils et rôles anonymes','gpu_global':'NVML, carte compatible requise','gpu_moteurs':'PDH par moteur de processus','gpu_queues':'Horodatages cardzones, profil complet ou approfondi et retours du pilote','gpu_timestamps':'Gaps C21, dates locales de files, échantillonnage requis','gpu_passes':'Classement visible tronqué de cardzones','ram':'Compteurs de mémoire du processus','lectures':'PDH disque global','pagination':'PDH défauts système','chargements':'G0, sonde de chargements','compilations':'C31, pipeline','cout_traduction':'Compteur du travailleur envoi','presentation':'CPU présentation','commandes':'C27, préparations échantillonnées si disponibles','intervalles_soumission':'Découpage C30 incompatible avec le témoin PC43','reconstruction':'Taille maximale du contexte enregistrée au démarrage','latence_ecran':'Pas de source physique liée à cet identifiant','etapes_liees':'Pas de chaîne de dépendances complète disponible sur PC43','cout_tracker':'Mesure du collecteur uniquement en capture directe'}