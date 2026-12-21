"""Diagnostic C23 hors ligne. Entrées numériques de trace23, durées et temps en µs."""
from bisect import bisect_right
from collections import defaultdict
from math import ceil, isfinite
from statistics import fmean

BUDGET_NS = 1_000_000_000/60
LIMITS = (8330, BUDGET_NS/1000, 20000, 25000, 33330, 50000, 100000, 250000)
LABELS = ('<8,33', '8,33–16,67', '16,67–20', '20–25', '25–33,33',
          '33,33–50', '50–100', '100–250', '250–1000', '>1000')
BANDS = ('<30', '30–38', '38–45', '45–55', '55–60', '≥60')
RADIUS = 5_000_000
MARKERS = ('Saccade','Flou','Point noir','Texture manquante','Scintillement','Caméra saccadée','Commande en retard','Autre')

# Une règle fournit une hypothèse conditionnelle et un test, jamais un gain promis.
GUIDE = {
    'inconnu': ('Cause non isolée', 'Recouper les jalons', 'Rejouer au même niveau de charge avec identifiants de fin de tâches et de présentation'),
    'simulation': ('Simulation longue', 'Examiner la dépendance de simulation', 'Tracer simulation puis première commande dépendante'),
    'CPU': ('Fil très occupé ou préparation longue', 'Vérifier la sérialisation CPU', 'Identifier le fil et son dernier travail précédant la soumission'),
    'GPU': ('Occupation 3D élevée ou file longue', 'Isoler les lots coûteux', 'Comparer temps de file à charge égale avec deux résolutions internes'),
    'soumission': ('Envoi différé', 'Examiner la file de soumission', 'Comparer entrée et départ des mêmes lots avec leurs signaux'),
    'traduction': ('Attente de traduction', 'Examiner le dernier lot traduit', 'Lier sa fin au réveil du fil en attente'),
    'RAM': ('Peu de mémoire disponible', 'Vérifier la résidence mémoire', 'Mesurer les défauts majeurs et la pagination pendant le passage'),
    'VRAM': ('Pression sur le budget local', 'Examiner la résidence des ressources', 'Recouper évictions et rechargements à budget comparable'),
    'stockage': ('Attente de lecture', 'Vérifier le préchargement', 'Comparer une première traversée et une répétition avec latences de lecture'),
    'lectures': ('Lectures du processus et latence disque élevée', 'Vérifier la contention du stockage', 'Tracer les requêtes physiques du processus et la tâche qui en attend le retour'),
    'shaders': ('Attente de shader', 'Examiner la compilation', 'Comparer les mêmes variantes à cache froid puis chaud'),
    'pipelines': ('Attente de pipeline', 'Examiner les défauts de cache', 'Associer le pipeline attendu au dessin consommateur sur deux passages'),
    'synchronisation': ('Attente de signal', 'Identifier le producteur du signal', 'Relier attente, signal et première tâche débloquée'),
    'barrières': ('Attente de barrière', 'Examiner les transitions', 'Vérifier les ressources et les dépendances des deux côtés'),
    'présentation': ('Présentation longue', 'Contrôler la cadence de sortie', 'Distinguer appel hôte, attente et affichage avec identifiants de présentation'),
    'Reflex': ('Attente Reflex', 'Vérifier la régulation', 'Comparer les jalons de temporisation avec et sans Reflex sur une copie'),
    'plafond': ('Limiteur actif', 'Vérifier le plafond demandé', 'Comparer les temps de sommeil à deux consignes connues'),
    'thermique': ('Réduction thermique signalée', 'Vérifier le refroidissement', 'Comparer fréquences, motifs du pilote et durée à charge égale'),
    'électricité': ('Réduction électrique signalée', 'Vérifier la limite du pilote', 'Comparer les fréquences à charge égale selon le motif du pilote'),
    'cadence': ('Intervalles irréguliers', 'Examiner la régularité des présentations', 'Comparer la dispersion avant et après présentation'),
    'travailleurs': ('Dispersion entre traducteurs', 'Examiner la distribution des lots', 'Comparer tailles, files et dernier traducteur attendu'),
    'GPU inactif': ('Inactivité instrumentée', 'Vérifier le rythme de production', 'Aligner toutes les files et les derniers envois CPU'),
    'ressources': ('Ressource perdue ou dessin omis', 'Examiner les ressources requises', 'Relier l’omission au pipeline et à la ressource demandée')
}


def _num(v):
    return type(v) in (float, int) and isfinite(v)


def _ns(d):
    return max(0, d * 1000 - BUDGET_NS)


def _stats(ds):
    s = sorted(ds)
    n = len(s)
    def low(denom):
        k = (n+denom-1)//denom
        return k*1e6/sum(s[-k:])
    return dict(frames=n, fps=n*1e6/sum(s), low1=low(100), low01=low(1000),
                p95_us=s[ceil(n*.95)-1], p99_us=s[ceil(n*.99)-1],
                excess_us=sum(map(_ns, s))/1000)


def _index(rows):
    by_time = defaultdict(list)
    for row in rows:
        t = row.get('timestamp_us')
        if _num(t):
            by_time[t].append(row)
    stamps = sorted(by_time)
    def window(a, z):
        for i in range(bisect_right(stamps, a), bisect_right(stamps, z)):
            yield from by_time[stamps[i]]
    return window


def _causal(rows, frames):
    """Chaînes disjointes en temps, uniquement avec dépendances déclarées complètes."""
    events, terminals, bad = {}, {}, set()
    for r in rows:
        e, frame = r.get('event_id'), r.get('frame_id')
        if type(e) != int or type(frame) != int or e <= 0:
            continue
        if e in events:
            bad.add(e)
        events[e] = r
        if r.get('terminal') == 1:
            terminals[frame] = e if frame not in terminals else None
    ready = {}
    ordered = [e for e,r in events.items() if _num(r.get('end_us'))]
    for e in sorted(ordered,key=lambda e:events[e]['end_us']):
        r = events[e]
        start, end = r.get('start_us'), r['end_us']
        parents = r.get('parents')
        if (e in bad or r.get('complete') != 1 or r.get('synchronized') != 1
                or not _num(start) or end<=start or not isinstance(parents,(tuple,list))
                or any(type(p)!=int or p not in ready or events[p]['end_us']>start for p in parents)):
            continue
        producers = [p for p in parents if events[p]['end_us']==start]
        ready[e] = producers[0] if len(producers)==1 else None
    out = []
    for f in frames:
        fid, end = f.get('frame_id'), f.get('timestamp_us')
        e = terminals.get(fid)
        if e not in ready or events[e]['end_us']!=end:
            continue
        start = end-f['duration_us']
        path = []
        while e is not None:
            r = events[e]
            a = max(r['start_us'],start)
            path.append(dict(frame_id=fid,event_id=e,source_frame_id=r['frame_id'],
                             start_us=a,end_us=r['end_us'],duration_us=r['end_us']-a))
            if a==start:
                out.extend(reversed(path))
                break
            e = ready[e]
    return out


def _diag(b, windows, previous):
    # L'ordre de tri compare des indices relatifs à des seuils. Les durées ne s'ajoutent pas.
    scores, flags = [], set()
    n = b.get('frames') or len(b['_rows'])
    def offer(name, field, value, threshold, duration=False):
        if _num(value) and value >= threshold:
            scores.append((value/threshold, name, field, value, value if duration else None))
    for k, kind, scale, threshold in (
        ('prep_us','CPU',1/n,12500), ('lag_ms','soumission',1000,3000),
        ('thin_wait_ms','traduction',1000,3000), ('drain_present_ms','soumission',1000,3000),
        ('host_present_ms','présentation',1000,3000), ('gpu_wait_us','synchronisation',1/n,2000),
        ('fence_wait_ms','synchronisation',1000,2000), ('pso_long','pipelines',1,4000),
        ('simulation_us_per_frame','simulation',1,12500), ('gpu_us_per_frame','GPU',1,16000),
        ('io_wait_us_per_frame','stockage',1,3000), ('shader_wait_us_per_frame','shaders',1,3000),
        ('barrier_wait_us_per_frame','barrières',1,3000), ('reflex_wait_us_per_frame','Reflex',1,2000),
        ('limiter_wait_us_per_frame','plafond',1,2000), ('confirmed_gpu_idle_us_per_frame','GPU inactif',1,3000)
    ):
        v = b.get(k)
        if not _num(v):
            continue
        x = v*scale
        offer(kind, k, x, threshold, True)
        if x >= threshold and kind != 'CPU':
            flags.add(kind)
        old = previous.get(k)
        if _num(old) and old > 0 and k != 'pso_long':
            prior = old/(previous.get('frames') or len(previous['_rows'])) if k in ('prep_us','gpu_wait_us') else old*scale
            if x > 1.5*prior and x-prior > 2000:
                flags.add('hausse_'+k)
    offer('CPU','top_thread_pct',b.get('top_thread_pct'),95)
    offer('GPU','hnh_3d_pct',b.get('hnh_3d_pct'),95)
    if b['p95_us'] > 1.6*1e6/b['fps'] and b['p95_us'] > 20_000:
        offer('cadence','p95_us',b['p95_us'],1.6*1e6/b['fps'],True)
    budget = b.get('local_budget') or b.get('local_budget_bytes')
    ram = b.get('available_B')
    used = b.get('local_used', b.get('local_used_bytes'))
    if _num(budget) and budget > 0 and _num(used) and used >= .93*budget:
        offer('VRAM','budget_pct',100*used/budget,93)
        flags.add('VRAM')
    if _num(ram) and 0 <= ram < 2**31:
        offer('RAM','deficit_B_sous_4Gio',2**32-ram,2**31)
        flags.add('RAM')
    a, z = b['_a'], b['_z']
    for row in windows['gpu_global'](a,z):
        for k, kind in (('thermal_limit','thermique'), ('power_limit','électricité')):
            if row.get(k) == 1:
                offer(kind,k,1,1)
                flags.add(kind)
    def maximum(table, field):
        return max((r[field] for r in windows[table](a,z) if _num(r.get(field))), default=None)
    # Les E/S processus peuvent être servies par le cache. Les compteurs disque sont globaux.
    read_bps = maximum('stockage','read_Bps')
    disk_s = maximum('lectures','disk_read_s')
    lost_levels = maximum('mipmaps','lost_levels')
    if read_bps and read_bps>0 and disk_s and disk_s>=.02:
        offer('lectures','disk_read_s',disk_s,.02)
        flags.add('lectures')
    if lost_levels and lost_levels>0:
        flags.add('niveaux_perdus')
    # Les heures des rapports GPU différés ne datent pas l'exécution des lots.
    reports = []
    for q in windows['gpu_queues'](a,z):
        if _num(q.get('ms_per_frame')) and _num(q.get('report_id')):
            reports.append(q['report_id'])
    by_stamp = defaultdict(list)
    for r in windows['cpu_par_fil'](a,z):
        if r.get('role') == 'traduction' and _num(r.get('cpu_pct')):
            by_stamp[r['timestamp_us']].append(r['cpu_pct'])
    spreads = [max(v)-min(v) for v in by_stamp.values() if len(v)>1]
    if spreads:
        offer('travailleurs','ecart_pct',fmean(spreads),60)
    if b.get('mesh') or b.get('dropped'):
        flags.add('omission')
        offer('ressources','omissions',1,1)
    if any(r.get('device_removed') for r in windows['erreurs'](a,z)):
        flags.add('perte_périphérique')
        offer('ressources','device_removed',1,1)
    if previous:
        for key in ('submit_ms','gpu_ms'):
            new, old = b.get(key), previous.get(key)
            if _num(new) and _num(old) and old > 0 and new > 1.5*old and new-old > 2:
                flags.add('hausse_'+key)
    scores.sort(key=lambda x:x[0], reverse=True)
    _, family, field, value, obs = scores[0] if scores else (0,'inconnu',None,None,None)
    others = list(dict.fromkeys(r[1] for r in scores if r[1]!=family))
    reason, path, test = GUIDE[family]
    return dict(block_id=b['block_id'], famille=family, cause=('[H] ' if scores else '[I] ')+reason,
                confiance='faible' if scores else 'inconnue', modules='|'.join([family]+others),
                observed_us=obs, blocking_us=None, indicateur=field, valeur=value,
                read_Bps_max=read_bps,disk_read_s_max=disk_s,lost_levels_max=lost_levels,
                gpu_reports='|'.join(map(str,sorted(set(reports)))) or None,
                delai_soumission_us_max=maximum('cout_traduction','max_lag_us'),
                attente_traduction_us_max=maximum('dependances','drain_us'),
                presentation_ns_max=maximum('presentation_lente','ns'),
                signaux='|'.join(sorted(flags)) or None,
                alternatives=' | '.join(others) or 'Régulation, files concurrentes ou travail non instrumenté',
                manques='Identifiants de dépendance et fin critique par image',
                piste=path, test=test), flags


def _ranks(blocks, peaks):
    groups = defaultdict(list)
    for b in blocks:
        vals = [r['duration_us'] for r in b['_rows'] if (r['duration_us']>=50000)==peaks and r['excess_us']>0]
        if vals:
            groups[b['_diag']['famille']].append((b, vals))
    out = []
    for family, members in groups.items():
        diag = members[0][0]['_diag']
        times = [d for _,vals in members for d in vals]
        out.append(dict(famille=family, frames=len(times), blocks=len(members),
                        excess_us=sum(map(_ns,times))/1000, max_us=max(times),
                        confiance=diag['confiance'], cause=diag['cause'], piste=diag['piste'], test=diag['test']))
    total = sum(r['excess_us'] for r in out)
    out.sort(key=lambda r:r['excess_us'],reverse=True)
    for i,r in enumerate(out,1):
        r.update(rang=i,part_pct=100*r['excess_us']/total)
    return out


def _compare(groups):
    out = []
    for name, bs in groups.items():
        stats = _stats([r['duration_us'] for b in bs for r in b['_rows']])
        row = dict(groupe=name,blocks=len(bs),**stats,mean_excess_us=stats['excess_us']/stats['frames'])
        row['ordinary_excess_us'] = sum(_ns(r['duration_us']) for b in bs for r in b['_rows'] if r['duration_us']<50000)/1000
        row['ordinary_pct'] = 100*row['ordinary_excess_us']/stats['excess_us'] if stats['excess_us'] else None
        for key in ('draws_per_frame','util_gpu_pct','hnh_3d_pct','top_thread_pct','host_present_ms','thin_wait_ms','submit_ms','prep_us','gpu_wait_us'):
            pairs = [(b[key]/(b.get('frames') or len(b['_rows'])) if key.endswith('_us') else b[key], len(b['_rows'])) for b in bs if _num(b.get(key))]
            count = sum(n for _, n in pairs)
            k = key+'_per_frame' if key.endswith('_us') else key
            row[k] = sum(v*n for v,n in pairs)/count if count else None
            row[k+'_n'] = count
        out.append(row)
    return out


def _episodes(events, blocks):
    merged = []
    for t,b,flags in sorted(events,key=lambda e:(e[1]['_run'],e[0])):
        if not merged or merged[-1][-1][1]['_run'] != b['_run'] or t-merged[-1][-1][0]>2*RADIUS:
            merged.append([])
        merged[-1].append((t,b,flags))
    out = []
    for i, evs in enumerate(merged,1):
        a,z = evs[0][0], evs[-1][0]
        group = {b['block_id']:b for _,b,_ in evs}
        rows = [r for b in group.values() for r in b['_rows']]
        peak = max(rows,key=lambda r:r['duration_us'])
        b = group[peak['block_id']]
        flags = sorted(set.union(*(ev[2] for ev in evs)))
        stats = _stats([r['duration_us'] for r in rows])
        load = b.get('draws_per_frame')
        def match(c):
            v = c.get('draws_per_frame')
            return (_num(v) and abs(load-v)<=.1*load and c['block_id'] not in group
                    and (c['_a']>=z+RADIUS or c['_z']<=a-RADIUS))
        ref = min((c for c in blocks if match(c)),key=lambda c:(abs(load-c['draws_per_frame']),abs(a-c['_z'])),default=None) if _num(load) and load>0 else None
        out.append(dict(incident_id=i,timestamp_us=a,start_us=a-RADIUS,end_us=z+RADIUS,
                        duration_us=z-a,frame_id=peak.get('frame_id'),peak_us=peak['duration_us'],
                        repetitions=len(evs),declencheurs='|'.join(flags),**b['_diag'],**stats,
                        temoin_id=ref['block_id'] if ref else None,
                        delta_fps=stats['fps']-ref['fps'] if ref else None,
                        delta_low1=stats['low1']-ref['low1'] if ref else None))
    return out


def analyse(frames, blocks, tables, markers):
    """Enrichit les images de jeu valides. Une liste vide signifie aucune ligne exploitable."""
    tables = tables or {}
    windows = {key:_index(tables.get(key) or []) for key in
               ('gpu_global','cpu_par_fil','erreurs','lectures','stockage','mipmaps',
                'gpu_queues','cout_traduction','dependances','presentation_lente')}
    marks = _index(markers or [])
    by_block = defaultdict(list)
    for r in frames or []:
        if (r.get('valid') == 1 and r.get('phase') == 'jeu' and r.get('block_id') is not None
                and _num(r.get('duration_us')) and r['duration_us']>0 and r.get('extra') in (0,None)):
            by_block[r['block_id']].append(r)
    hist = [[0,0,0] for _ in LABELS]
    events, active, refs = [], [], []
    groups = defaultdict(list)
    last = {}
    seen_markers = set()
    previous, slow, run = {}, 0, 0
    for raw in blocks or []:
        rows = by_block.pop(raw.get('block_id'),[])
        if raw.get('valid')!=1 or raw.get('phase')!='jeu' or not rows:
            previous = {}
            continue
        b = dict(raw)
        ds = [r['duration_us'] for r in rows]
        total = sum(ds)
        z = b.get('end_us')
        if not _num(z):
            z = rows[-1].get('timestamp_us')
        if not _num(z):
            continue
        a = z-total
        if previous:
            sid, prev = rows[0].get('source_id'), previous['_rows'][-1].get('source_id')
            if (_num(sid) and _num(prev) and sid!=prev+1) or abs(previous['_z']-a)>500000:
                previous = {}
        if not previous:
            slow = 0
            run += 1
        b.update(_run=run,_rows=rows,_a=a,_z=z,**_stats(ds))
        b['frames'] = raw.get('frames') or len(ds)
        diag, flags = _diag(b,windows,previous)
        b['_diag'] = diag
        active.append(b)
        previous = b
        fps = b['fps']
        band = BANDS[bisect_right((30,38,45,55,60),fps)]
        groups['jeu'].append(b)
        groups[band].append(b)
        if 38<=fps<=42:
            groups['38–42'].append(b)
        if _num(b.get('draws_per_frame')):
            groups['dense' if b['draws_per_frame']>=8000 else 'leger'].append(b)
        if band not in last or z-last[band]>=120_000_000:
            refs.append(dict(block_id=b['block_id'],timestamp_us=z,groupe=band,start_us=z-RADIUS,end_us=z+RADIUS))
            last[band] = z
        slow = slow+total if fps<45 else 0
        if slow>3_000_000:
            flags.add('sous_45_plus_3s')
        if fps<35:
            flags.add('sous_35')
        if fps<30:
            flags.add('sous_30')
        if flags:
            events.append((z,b,flags))
        for m in marks(a,z):
            if id(m) not in seen_markers:
                category = m.get('category')
                events.append((m['timestamp_us'],b,{'manuel',category} if category in MARKERS else {'manuel'}))
                seen_markers.add(id(m))
        for r,d in zip(rows,ds):
            j = bisect_right(LIMITS,d) if d<=1_000_000 else 9
            h = hist[j]
            h[0] += 1
            h[1] += d
            h[2] += _ns(d)
            r.update(categorie=LABELS[j],excess_us=_ns(d)/1000)
            if d>50000:
                t = r.get('timestamp_us')
                events.append((t if _num(t) else z,b,{'plus_100ms'} if d>100000 else {'plus_50ms'}))
    total_ns = sum(h[2] for h in hist)
    budget = [dict(categorie=key,frames=n,total_us=t,excess_us=x/1000,part_pct=100*x/total_ns if total_ns else None)
              for key,(n,t,x) in zip(LABELS,hist)] if active else []
    path = _causal(tables.get('etapes_liees') or [],(r for b in active for r in b['_rows'])) if tables.get('etapes_liees') else []
    return dict(incidents=_episodes(events,active),budget=budget,persistants=_ranks(active,False),
                temporaires=_ranks(active,True),comparaisons=_compare(groups),temoins=refs,
                diagnostics=[b['_diag'] for b in active],chemins=path)
