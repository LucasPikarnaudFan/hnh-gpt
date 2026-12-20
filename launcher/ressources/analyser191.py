"""HNH GPT Launcher • bilan local après fermeture du jeu.

py -3 -I -B -X utf8 analyser.py <dossier contenant play.log>

Le lanceur force LARP_HITCH_MS=20 et combine les deux flux dans play.log.
Les blocs en jeu exigent 1 000 dessins par image. Les FPS affichés utilisent les
présentations supplémentaires comptées en jeu si elles sont disponibles. Les gels comptés dépassent
strictement 100 ms. Un champ vide indique une donnée non vérifiable.
Le pic de VRAM est celui des relevés card_mb du moteur, en Mio.
"""
import bisect
import hashlib
import json
import datetime as dt
import math
import os
from pathlib import Path
import re
import sys
import tempfile

# HNH lire-partie.py • SHA-256 d53bbe313460d37e410a935f4d59e002eb8bd8c302f692af0baa787276852a23

ANSI = re.compile(r'\x1b\[[0-9;]*m')

TETE = re.compile(r'^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})(?:\.(\d+))?Z\s+(\w+)\s+(\S+)')

CINQ = re.compile(
    r'([\d.]+) fps(?: \(frame gen ([\d.]+) fps\))?, ([\d.]+) ms/frame \(([\d.]+)(?: ms)? preparing: copies ([\d.]+) ms '
    r'([\d.]+) MB.*?; ([\d.]+)(?: ms)? on the GPU; ([\d.]+)(?: ms)? copying back ([\d.]+) MB\), ([\d.]+) draws/frame')

PRESENTS = re.compile(
    r'times between presents over (\d+) frames: shortest ([\d.]+) ms, median ([\d.]+), 95th percentile ([\d.]+), '
    r'99th ([\d.]+), longest ([\d.]+)')

DEMARRAGE_FINI = re.compile(r'pipelines: startup queue drained|the title is not held at its menu')

ARRONDI = 0.05

MARGE_ECRITE = 0.051

def virgule(x, n=1):
    if x is None:
        return '-'
    return ('%.*f' % (n, x)).replace('.', ',')

def bas_exact(sc, images):
    """Le 1 % bas exact : 1000 / moyenne des ceil(images / 100) images les plus longues. Exact seulement si les
    lignes « hitch » (toutes les images au-dessus du seuil) en comptent au moins autant ; sinon (None, k).
    (Tâche 47 bis : resume() ne s'en sert que si la couverture est vérifiée, voir couverture().)"""
    k = max(1, int(math.ceil(images / 100.0)))
    if len(sc) < k:
        return None, k
    pire = sorted((x['dt_ms'] for x in sc), reverse=True)[:k]
    return 1000.0 / (sum(pire) / k), k

def bas_borne(sc, images, seuil):
    """(Tâche 47 bis, D9) Moins de k = ceil(images / 100) lignes « hitch » : le 1 % bas est AU-DESSUS de
    1000 × k / (S + 0,051 × h + (k - h) × seuil), h lignes de durée totale S (chaque image non écrite dure moins
    que le seuil ; 0,051 : MARGE_ECRITE, l'arrondi au dixième et la troncature des microsecondes de chaque durée
    écrite, tâche 65). (borne ou None, k)."""
    k = max(1, int(math.ceil(images / 100.0)))
    h = len(sc)
    if h >= k or not seuil or seuil <= 0:
        return None, k
    s = sum(x['dt_ms'] for x in sc) + MARGE_ECRITE * h
    return 1000.0 * k / (s + (k - h) * seuil), k

def couverture(A, seuil):
    """(Tâche 47 bis, D9) Ce que valent les lignes « hitch » pour les images du monde. Rend un dictionnaire :
    images : le compte exact des images du monde (somme des « over N frames » de la ligne de présentations de chaque
             bloc du monde ; None s'il en manque une) ; presents : ces lignes de présentations ([] s'il en manque) ;
    saccades : les lignes « hitch » de ces images (chacune compte pour la ligne de présentations qui la suit) ;
    couvert : vrai si toute image du monde au-dessus du seuil a sa ligne « hitch » (voir le docstring du module) ;
    pourquoi : la vérification faite, ou ce qui manque ; verifies, au_dessus : blocs vérifiés, et ceux d'entre eux
    qui ont une image au-dessus du seuil ; max_present : la plus longue image des blocs du monde (ms) ;
    ecartees : (13 déc.) les lignes « card_sample=1 » de ces blocs (lire_journal : j['ecartees']), comptées dans la
    vérification de chaque bloc mais pas dans saccades (ni « 1 % bas » ni gels)."""
    j, blocs = A['j'], A['blocs']
    m = [b for b in blocs if b['monde']]
    r = {'images': None, 'presents': [], 'saccades': [], 'couvert': False, 'pourquoi': '', 'verifies': 0,
         'au_dessus': 0, 'max_present': None, 'ecartees': 0}
    if not m:
        r['pourquoi'] = 'jamais dans le monde'
        return r
    pr = j['presents']
    tp = [x['t'] for x in pr]
    idx, sans = [], 0
    for b in m:
        # La ligne de présentations du même rapport : écrite juste avant la ligne de 5 s (host.rs, intervals_line).
        i = bisect.bisect_left(tp, b['t'] - dt.timedelta(seconds=1))
        meilleur = None
        while i < len(tp) and tp[i] <= b['t'] + dt.timedelta(seconds=1):
            if meilleur is None or abs((tp[i] - b['t']).total_seconds()) < abs((tp[meilleur] - b['t']).total_seconds()):
                meilleur = i
            i += 1
        if meilleur is None:
            sans += 1
        else:
            idx.append(meilleur)
    complet = not sans and len(set(idx)) == len(idx)
    if complet:
        r['images'] = sum(pr[i]['n'] for i in idx)
        r['presents'] = [pr[i] for i in idx]
        r['max_present'] = max(pr[i]['max'] for i in idx)
    dans = set(idx)
    par = {}
    for x in j['saccades']:
        ip = bisect.bisect_left(tp, x['t'])
        if ip in dans:
            r['saccades'].append(x)
            par.setdefault(ip, []).append(x)
    # (13 déc.) Une image échantillonnée par la sonde de la carte reste une image au-dessus du seuil avec sa ligne, et
    # peut être la plus longue de son bloc : la vérification la garde (sinon « sans sa ligne « hitch » »).
    for x in j.get('ecartees', ()):
        ip = bisect.bisect_left(tp, x['t'])
        if ip in dans:
            r['ecartees'] += 1
            par.setdefault(ip, []).append(x)
    debut = m[0]['t'] - dt.timedelta(seconds=m[0]['duree'])
    fin = j['demarrage_fini']
    if seuil is None:
        r['pourquoi'] = 'seuil LARP_HITCH_MS inconnu'
    elif seuil <= 0:
        r['pourquoi'] = 'LARP_HITCH_MS=0 : VODKA n\'écrit aucune ligne « hitch »'
    elif fin is None:
        r['pourquoi'] = ('le journal ne dit pas la fin du démarrage des pipelines (« startup queue drained ») : VODKA '
                         'tait les saccades jusque-là (LarpCity et larp n\'en écrivent pas)')
    elif fin > debut:
        r['pourquoi'] = ('VODKA n\'écrivait pas encore les saccades au début du monde (démarrage des pipelines fini à '
                         '%s, monde dès %s)' % (fin.strftime('%H:%M:%S'), debut.strftime('%H:%M:%S')))
    elif not complet:
        r['pourquoi'] = ('%d bloc(s) du monde sans leur ligne « times between presents » : les images ne se comptent '
                         'pas, la couverture ne se vérifie pas' % max(sans, 1))
    else:
        sous = trop = manque = 0
        exemple = ''
        for ip in idx:
            p, h = pr[ip], par.get(ip, [])
            plus = max((x['dt_ms'] for x in h), default=None)
            if any(x['dt_ms'] < seuil - ARRONDI for x in h):
                sous += 1
                exemple = exemple or ('ligne « hitch » de %s ms sous le seuil de %s ms (bloc de %s)' % (
                    virgule(min(x['dt_ms'] for x in h)), virgule(seuil, 0), p['t'].strftime('%H:%M:%S')))
            if plus is not None and plus > p['max'] + ARRONDI:
                trop += 1
                exemple = exemple or ('ligne « hitch » de %s ms pour une plus longue image de %s ms (bloc de %s)' % (
                    virgule(plus), virgule(p['max']), p['t'].strftime('%H:%M:%S')))
            if p['max'] >= seuil + 2 * ARRONDI:
                r['au_dessus'] += 1
                if plus is None or abs(plus - p['max']) > ARRONDI:
                    manque += 1
                    exemple = exemple or ('plus longue image de %s ms sans sa ligne « hitch » (bloc de %s)' % (
                        virgule(p['max']), p['t'].strftime('%H:%M:%S')))
        r['verifies'] = len(idx)
        if sous or trop or manque:
            r['pourquoi'] = ('lignes « hitch » en désaccord avec les présentations : %d bloc(s) avec une image au-dessus '
                             'du seuil sans sa ligne, %d avec une ligne sous le seuil, %d avec une ligne trop longue ; '
                             'par exemple %s' % (manque, sous, trop, exemple))
        else:
            r['couvert'] = True
            r['pourquoi'] = ('vérifiée sur %d blocs de 5 s, dont %d avec une image au-dessus du seuil (chacune avec sa '
                             'ligne « hitch »)' % (len(idx), r['au_dessus']))
    return r

# HNH recap-partie.py • SHA-256 b91f57622515c3b88563a1972eefefa1ab8e6b965118881f3212527ed3eb321f

R_LAT = re.compile(r"latency \(HNH, LARP_HNH_LATENCE[^)]*\): (\d+) rendered frames.*?PC latency \([^)]*\) ([\d.]+) / ([\d.]+)")

# Lecture allégée des compteurs utiles au bilan, en une passe, sans accès au jeu.
SEUIL = 20.0
DT_MS = re.compile(r'\bdt_ms=(\d+(?:\.\d+)?)\b')
COMPTEURS = ('thin_wait_ms','prep_ms','gpu_wait_ms','pso_wait_ms','copies_ms','copies_mb','draws')
POSTES = re.compile(r'\b('+'|'.join(COMPTEURS)+r')=(\d+(?:\.\d+)?)\b')
TRANSITION = re.compile(r'DLSS frame generation: (?:on, .*?generated_each=(\d+)|off;|paused for frame)')
PRESENTATION = re.compile(r'that presents the layer ([\d.]+) ms a frame.*?\bdrain_present=([\d.]+)')
LECTURES = ('lu_mo','ds_lu_mo','fic_lu_mo','inflate_ms','attente_ds_ms','attente_jeu_ms','attente_image_ms')
CHARGE = re.compile(r'\b('+'|'.join(LECTURES)+r')=(\d+(?:\.\d+)?)\b')
SONDE = re.compile(r'\bcard_sample=1\b')
CARTE = re.compile(r'\bcard_mb=(\d+)\b')
CLES = ('fps', 'fps_aff', 'bas', 'bas_sorte', 'gels100', 'latence_ms', 'minutes', 'vram_mio')
EXTRA = re.compile(r'\bgpt_extra=(\d+)\b')
DROPS = re.compile(r'dropped per frame: (\d+) without a host pipeline')
STAGES = {"host pipeline workers: started":"start", "pipelines: startup queue drained":"drained",
          "pipelines: the title's render phases are built":"ready"}
MOTIFS = (b'host pipeline workers: started', b'pipelines: the title', b'queued listed=', b'pipeline warm manifest:',
          b'pipelines: startup cache reuse', b'hnh mip cache', b'frame generation by DLSS',
          b'menu: ', b'DLSS frame generation:', b'deux etages (HNH', b'hnh chargement image dt_ms=', b'hitch: frame interval', b'times between presents', b'draws/frame',
          b'pipelines: startup queue drained', b'the title is not held at its menu',
          b'LARP_HNH_LATENCE', b'card memory summary', b'time by what ran (LARP_CARD_TIMES)', b'hnh vram soft_mib',
          b'hnh feed reveil', b'hnh zlib cache', b'one copy (HNH M1', b'selected hardware adapter',
          b'hnh cadence samples=', b'hnh_active_handoffs_total', b'hnh memory lanes', b"the layer's memory on the host device",
          b'thread placement: background', b'thread placement: selected title')


def lire(log):
    j = {'demarrage_fini': None, 'presents': [], 'saccades': [], 'ecartees': []}
    meta = j['meta'] = {}
    stages = {}
    j["carte"] = []
    j["commutations"] = []
    j["files_gpu"] = []
    j["presentation"] = []
    j["cadence_gpt"] = []
    j["lots_lents"] = []
    blocs = []
    latences = []
    pic = None
    with log.open('rb') as fichier:
        for brute in fichier:
            if not any(motif in brute for motif in MOTIFS):
                continue
            ligne = ANSI.sub('', brute.decode('utf-8', 'replace').lstrip('\ufeff'))
            if "menu: frame_generation " in ligne and re.search(r"-> [234]x", ligne):
                meta["fg_f10"] = 1
            if 'menu: ' in ligne and ' -> ' in ligne and 'menu: frame_generation ' not in ligne:
                meta['reglage_change'] = True
            if 'frame generation by DLSS available' in ligne or 'DLSS frame generation: on,' in ligne:
                meta['dlss_dispo'] = 1
            elif re.search(r'frame generation by DLSS (?:not |unavailable|unsupported)', ligne):
                meta.setdefault('dlss_dispo', 0)
            m = TETE.match(ligne)
            if not m:
                continue
            # Tous les horodatages du journal combiné sont en UTC.
            t = dt.datetime.fromisoformat(m.group(1)).replace(
                microsecond=int((m.group(2) or '0')[:6].ljust(6, '0')))
            texte = ligne[m.end():]
            if 'hnh cadence samples=' in texte:
                x = re.search(r'hnh cadence samples=(\d+) sum_us=(\d+) peak_us=(\d+) deferred=(\d+) slow=(\d+)',texte)
                if x:
                    j['cadence_gpt'].append((t,*map(int,x.groups())))
            if 'DLSS frame generation:' in texte:
                mode = TRANSITION.search(texte)
                if mode:
                    j['commutations'].append((t, int(mode[1] or 0)))
            if 'queued listed=' in texte:
                for k,v in re.findall(r'\b(listed|selected|quad_mask_variants|drawn_preloads)=(\d+)',texte):
                    meta['depart_'+k] = int(v)
            if 'time by what ran (LARP_CARD_TIMES)' in texte:
                compte = re.search(r'per frame over (\d+) frames: graphics queue ([\d.]+) ms .*?compute queue ([\d.]+) ms in (\d+) kinds',texte)
                gap = re.search(r'between lists: a submission not yet sent ([\d.]+) \(',texte)
                if compte and int(compte[1]) > 0:
                    j['files_gpu'].append((t,int(compte[1]),float(compte[2]),float(compte[3]),int(compte[4]),float(gap[1]) if gap else None))
            if 'deux etages (HNH' in texte:
                present = PRESENTATION.search(texte)
                if present:
                    # Ajouter l'attente de l'image précédente, même lorsque le drain vaut zéro.
                    previous = re.search(r'\bpresent_before=([\d.]+)',texte)
                    j['presentation'].append((t, float(present[1]), float(present[2]) + (float(previous[1]) if previous else 0.)))
            if 'hnh chargement image dt_ms=' in texte and j['saccades']:
                # La sonde écrit après l'image. Exiger la même durée et un horodatage proche.
                event = j['saccades'][-1]
                if event['dt_ms'] >= 100 and 0 <= (t - event['t']).total_seconds() < .010:
                    d = DT_MS.search(texte)
                    if d and float(d[1]) == event['dt_ms']:
                        event.update(CHARGE.findall(texte.partition(' fils=')[0]))
            if 'hnh memory lanes' in texte:
                # Quantités instantanées et compteurs cumulés sur la vie du processus.
                for k,v in re.findall(r'\b(transfer_empty_mib|shared_heap_mib|gates|direct|fallback)=(\d+)',texte):
                    meta['lanes_'+k] = max(meta.get('lanes_'+k,0),int(v))
                for k,raw in re.findall(r'\b(waits|us)=\[([0-9, ]+)\]',texte):
                    fields=raw.split(',')
                    if len(fields)==5 and all(v.strip().isdigit() for v in fields):
                        for pos,name in enumerate(('carte','transfert','lecture','partage','tuiles')):
                            key='lanes_'+k+'_'+name
                            meta[key]=max(meta.get(key,0),int(fields[pos]))
            if "the layer's memory on the host device" in texte:
                local=re.search(r"card's own memory in use (\d+) of a budget of (\d+)", texte)
                if local:
                    meta['vram_detail_pic']=max(meta.get('vram_detail_pic',0),int(local[1]))
                    meta['budget_min']=min(meta.get('budget_min',int(local[2])),int(local[2]))
            if 'thread placement: background' in texte:
                count=re.search(r'\bcount=(\d+)',texte)
                if count:
                    meta['fils_fond']=int(count[1])
            if 'selected hardware adapter' in texte:
                a = re.search(r'vendor=(\S+) device=(\S+) vram_mib=(\d+)',texte)
                if a:
                    meta['adapter'] = '-'.join(a.groups())
            elif "hnh vram soft_mib=" in texte:
                for k,v in re.findall(r'\b(soft_mib|kept_limit_mib|reduced)=(\d+)',texte):
                    if k == 'reduced':
                        meta['serres'] = meta.get('serres',0)+int(v)
                        meta['vram_releves'] = meta.get('vram_releves',0)+1
                    elif int(v):
                        meta[k+'_min'] = min(meta.get(k+'_min',int(v)),int(v))
                        meta[k+'_max'] = max(meta.get(k+'_max',0),int(v))
                a = re.search(r'compacted since the start: (\d+) textures moved \((\d+) MB\)',texte)
                if a:
                    meta['compact_mio'] = max(meta.get('compact_mio',0),int(a[2]))
            elif 'hnh zlib cache' in texte:
                for k,v in re.findall(r'\b(held_bytes|target_mib|requests|hits)=(\d+)',texte):
                    if k=='target_mib':
                        meta['zlib_min'] = min(meta.get('zlib_min',int(v)),int(v))
                    elif k=='held_bytes':
                        meta['zlib_pic'] = max(meta.get('zlib_pic',0),int(v)/1048576)
                    else:
                        meta['zlib_'+k] = max(meta.get('zlib_'+k,0),int(v))
            elif 'hnh feed reveil' in texte:
                for k,v in re.findall(r'\b(waits|wait_ns|frames|timeout_or_fallback)=(\d+(?:\.\d+)?)',texte):
                    meta['direct_'+k]=meta.get('direct_'+k,0)+float(v)
            elif 'hnh_active_handoffs_total' in texte:
                times = re.search(r'\btotal_us=(\d+).*?\binline_us=(\d+).*?\bsleep_us=(\d+)',texte)
                if times:
                    j['lots_lents'].append((t,*map(int,times.groups())))
                a = re.search(r'hnh_active_handoffs_total=(\d+)',texte)
                if a:
                    meta['relais'] = max(meta.get('relais',0),int(a[1]))
            elif 'one copy (HNH M1' in texte:
                a = re.search(r'(\d+) MB of title buffers',texte)
                if a:
                    meta['bar_max'] = max(meta.get('bar_max',0),int(a[1]))
            if 'pipeline' in texte and 'draws/frame' not in texte:
                for event, key in STAGES.items():
                    if event in texte:
                        stages.setdefault(key, t)
                if 'startup cache reuse' in texte or 'startup queue drained' in texte:
                    for k,v in re.findall(r'\b(loaded_with_blob|made_without|manifest_skipped|kept_preloaded|damaged|refused|write_failed)=(\d+)',texte):
                        meta[k] = int(v)
                if "render phases are built" in texte:
                    match = re.search(r'\bms=(\d+)', texte)
                    if match:
                        meta['phase_ms'] = int(match[1])
            if "hnh mip cache" in texte:
                for k,v in re.findall(r'\b(hit_kept|promoted|hit_promoted|requests)=(\d+)', texte):
                    meta[k] = meta.get(k, 0) + int(v)
            if 'hitch: frame interval exceeded threshold' in texte:
                d = DT_MS.search(texte)
                if d:
                    cle = 'saccades'  # 191 inclut les images sondées
                    event = {'t': t, 'dt_ms': float(d.group(1))}
                    if event['dt_ms'] >= 100:
                        event.update(POSTES.findall(texte))
                    j[cle].append(event)
            elif 'times between presents' in texte:
                p = PRESENTS.search(texte)
                if p:
                    extra = EXTRA.search(texte)
                    j['presents'].append({'t': t, 'n': int(p.group(1)), 'max': float(p.group(6)),
                                          'extra': int(extra[1]) if extra else None})
            elif 'draws/frame' in texte:
                c = CINQ.search(texte)
                if c:
                    # In this build only the unrounded windows can count missing work.
                    # Counting rounded per-frame means as omissions loses short bursts.
                    d = (t - blocs[-1]['t']).total_seconds() if blocs else 5.0
                    blocs.append({'t': t, 'duree': d if 0 < d <= 10 else 5.0,
                                  'prep': float(c.group(4)), 'fps': float(c.group(1)), 'fps_aff': float(c.group(2) or c.group(1)),
                                  'draws': float(c.group(10)), 'monde': float(c.group(10)) >= 1000})
            elif 'card memory summary' in texte:
                v = CARTE.search(texte)
                if v and int(v.group(1)) > 0:
                    pic = max(pic or 0, int(v.group(1)))
                    j['carte'].append((t,int(v.group(1))))
            elif 'LARP_HNH_LATENCE' in texte:
                r = R_LAT.search(texte)
                if r:
                    marker = re.search(r"(\d+) with the input's reading marked",texte)
                    latences.append((t, int(r.group(1)), float(r.group(2)), int(marker[1]) if marker else 0))
            elif j['demarrage_fini'] is None and DEMARRAGE_FINI.search(texte):
                j['demarrage_fini'] = t
    if 'start' in stages:
        for key in ('ready','drained'):
            if key in stages and stages[key] >= stages['start']:
                meta[key+'_s'] = (stages[key]-stages['start']).total_seconds()
    return j, blocs, latences, pic


POSTES_AB = ('sim_gpu', 'presentation', 'prep', 'cpu', 'ws', 'prive', 'carte', 'dediee','partagee')

def ressources(log, j, blocs, resultat):
    """Associer les séries datées aux blocs en jeu. Pas d'interpolation sur les menus."""
    series = {'carte': j['carte']}
    for fichier, colonnes in (('memoire',('ws','prive')),('processeur',('cpu',)),('carte',('dediee','partagee'))):
        try:
            with (log.parent/'mesure'/(fichier+'.csv')).open(encoding='utf-8-sig') as file:
                next(file, None)
                for line in file:
                    try:
                        date, *champs = line.strip().split(';')
                        t=dt.datetime.fromisoformat(date)
                        if t.tzinfo is None:
                            continue
                        t=t.astimezone(dt.timezone.utc).replace(tzinfo=None)
                        for cle,val in zip(colonnes,champs):
                            x=float(val)
                            if math.isfinite(x) and x >= 0:
                                series.setdefault(cle,[]).append((t,x))
                    except (ValueError,OverflowError):
                        continue
        except (OSError,UnicodeError):
            continue
    fins=[b['t'] for b in blocs]
    mesures={}
    for cle, valeurs in series.items():
        for t,x in valeurs:
            i=bisect.bisect_left(fins,t)
            if i<len(blocs) and 0 <= (fins[i]-t).total_seconds() < blocs[i]['duree']:
                mesures.setdefault(i,{}).setdefault(cle,[]).append(x)
    resultat['postes']={}
    stable = resultat['stable'] = {'classes':{},'postes':{}}
    core_seconds=core_time=0.
    for i,b in enumerate(blocs):
        group=str(int(b['draws']//500))
        row=resultat['postes'].setdefault(group,{})
        values=mesures.get(i,{})
        values['prep']=[b['prep']]
        if 'sim_gpu' in b:
            values['sim_gpu']=[b['sim_gpu']]
        if 'attente' in b:
            values['presentation']=[b['attente']]
        if b.get('stable'):
            duo = stable['classes'].setdefault(group,[0.,0.])
            duo[0] += b['duree']
            duo[1] += b['duree'] * b['fps']
        for k,points in values.items():
            n=b['fps']*b['duree']
            if not n:
                continue
            avg=sum(points)/len(points)
            # CPU agrégé sur tous les cœurs. La préparation est une durée par image.
            if k=='cpu':
                core_seconds+=avg*b['duree']
                core_time+=b['duree']
                avg=1000*avg/b['fps']
            weight=n if k in ('cpu','prep','presentation','sim_gpu') else b['duree']
            lignes = [row]
            if b.get('stable'):
                lignes.append(stable['postes'].setdefault(group,{}))
            for ligne in lignes:
                pair=ligne.setdefault(k,[0.,0.,0.])
                pair[0]+=avg*weight
                pair[1]+=weight
                pair[2]+=b['duree']
    for k in POSTES_AB:
        pairs=[d[k] for d in resultat['postes'].values() if k in d]
        if pairs:
            resultat[k+'_moy']=sum(p[0] for p in pairs)/sum(p[1] for p in pairs)
    if core_time:
        resultat['coeurs_moy']=core_seconds/core_time
    if resultat.get('direct_frames'):
        resultat['reveil_us']=resultat.get('direct_wait_ns',0)/1000/resultat['direct_frames']

def segments(j, monde, c, r, double=False):
    """Compter les images dans les blocs complets. Les transitions restent au bilan global."""
    pr = c['presents']
    if not pr or any(p.get('extra') is None for p in pr):
        return
    changements = sorted(j['commutations'])
    etats = [t for t, _ in changements]
    seuil = monde[0]['t'] - dt.timedelta(seconds=monde[0]['duree']) + dt.timedelta(seconds=60)
    postes = sorted(j['presentation'])
    fins = [t for t, _, _ in postes]
    groupes = {'sans': [], 'avec': [], 'transition': []}
    for b, p in zip(monde, pr):
        n = p['n']
        fin = b['t']
        debut = fin - dt.timedelta(seconds=b['duree'])
        index = bisect.bisect_left(etats, debut)
        precedent = changements[index-1][1] if index else 0
        change = index < len(etats) and etats[index] <= fin + dt.timedelta(seconds=1)
        extra = p['extra']
        if not n or change or b.get('groupe191') == 'transition':
            groupe = 'transition'
        elif extra == 0 and not precedent and not b.get('fg_signale'):
            if debut < seuil:
                continue
            groupe = 'sans'
            b['stable'] = not double
        elif extra in (n, 2*n, 3*n) and (not precedent or extra == precedent*n):
            groupe = 'avec'
            if double and debut >= seuil and extra == n:
                b['stable'] = True
                groupes.setdefault('double',[]).append((b,p))
        else:
            groupe = 'transition'
        groupes[groupe].append((b, p))
    if double and sum(b['duree'] for b,_ in groupes.get('double',()))<60 and sum(b['duree'] for b,_ in groupes['sans'])>=60:
        # F10 a changé de mode. Ne jamais agréger deux modes pour atteindre le seuil.
        r.pop('calcul_x2',None)
        r['calcul_sans']=1
        for b,_ in groupes.get('double',()):
            b['stable']=False
        for b,_ in groupes['sans']:
            b['stable']=True
    for nom, rows in groupes.items():
        if not rows:
            continue
        duree = sum(b['duree'] for b, _ in rows)
        r[nom+'_s'] = duree
        if nom == 'transition':
            continue
        total = sum(p['n'] for _, p in rows)
        r[nom+'_fps'] = total / duree
        r[nom+'_aff'] = (total + sum(p['extra'] for _, p in rows)) / duree
        v = couverture({'j':j, 'blocs':[b for b, _ in rows]}, SEUIL)
        if v['couvert']:
            bas, _ = bas_exact(v['saccades'], total)
            if bas is not None:
                r[nom+'_bas'] = bas
            r[nom+'_gels'] = sum(x['dt_ms'] >= 100 for x in v['saccades'])
        # Les compteurs du fil du jeu ont leur propre horloge. Écarter les décalages.
        somme = attente = images = 0
        for b,p in rows:
            i = bisect.bisect_left(fins,b['t'] - dt.timedelta(seconds=.65))
            if i < len(fins) and abs((fins[i] - b['t']).total_seconds()) <= .65:
                b['attente'] = postes[i][2]
                somme += postes[i][1] * p['n']
                attente += postes[i][2] * p['n']
                images += p['n']
        if images:
            r[nom+'_fil_ms'] = somme / images
            r[nom+'_attente_ms'] = attente / images
            r[nom+'_part_pct'] = 100 * images / total


def bilan(log):
    j, blocs, latences, pic = lire(log)
    m = [b for b in blocs if b['monde']]
    if not m:
        return j['meta']
    # Une recréation de Presenter perd la fin non publiée de son Meter.
    # Le temps entre deux lignes du journal comprend aussi cette lacune.
    try:
        with Path(log).open(encoding='utf-8-sig',errors='replace') as source:
            counts=blocks191(source)
        check191(len(counts)==len(blocs) and all(t['draws']==b['draws'] for t,b in zip(counts,blocs)),'blocs différents')
    except (ValueError,TypeError,ArithmeticError):
        counts=[]
        # Les anciens journaux sans séries détaillées gardent leur bilan
        # historique. Une série GPT rompue après recréation ne peut pas
        # devenir un résultat par simple différence entre dates de rapport.
        with Path(log).open(encoding='utf-8-sig',errors='replace') as source:
            creations=resets=0
            for line in source:
                creations+=int('swap chain: presenting to a window' in line)
                resets+=int('hnh gpt191 intervals first=0 ' in line)
        if resets>1 or (creations>1 and resets):
            return dict(j['meta'],hnh_invalide=1,reglage_change=True)
    if counts and counts[-1]['segment']>1:
        for b,z in zip(blocs,counts):
            b.update(duree=z['us']/1e6,groupe191=z['groupe'],fps=z['n']*1e6/z['us'])
        j['meta'].update(hnh_segments=counts[-1]['segment'],hnh_reportees=sum(z['reportees'] for z in counts),
                         hnh_mixte=int(any(z['extra'] or z['fg_demande'] for z in counts)),reglage_change=True)
    c = couverture({'j': j, 'blocs': blocs}, SEUIL)
    if c['presents'] and all(p['extra'] is not None for p in c['presents']):
        for b, p in zip(m, c['presents']):
            if 'groupe191' in b:
                b['fg_signale'] = b['groupe191']!='sans'
            else:
                b['fg_signale'] = b['fps_aff'] > b['fps'] + .5
            b['fps'] = p['n'] / b['duree']
    secondes = sum(b['duree'] for b in m)
    ech = sum(b['fps'] * b['duree'] for b in m)
    ech_aff = sum(b['fps_aff'] * b['duree'] for b in m)
    images = c['images'] or ech
    r = dict(j['meta'], minutes=secondes / 60, vram_mio=pic)
    # Never turn an incomplete/mismatched window into an assertion of zero.
    try:
        start=next(z['depart_us'] for z in counts if z['draws']>=1000)
        r['omissions']=sum(z['dropped'] for z in counts if z['depart_us']>=start)
        r['omissions_monde']=sum(z['dropped'] for z in counts if z['draws']>=1000)
        r['blocs_omis']=sum(z['dropped']>0 for z in counts if z['depart_us']>=start)
    except (ValueError,TypeError,StopIteration,ArithmeticError):
        r.pop('omissions',None)
    # Conserver les FPS réels par intervalle, après exclusion des menus.
    pas = max(1, math.ceil(len(m) / 1000))
    r["cadence"] = [sum(b["fps"] * b["duree"] for b in m[i:i+pas]) /
                    sum(b["duree"] for b in m[i:i+pas]) for i in range(0,len(m),pas)]
    # Chaque classe regroupe les blocs par tranches de 500 dessins par image.
    classes = {}
    for bloc in m:
        bucket = str(int(bloc['draws'] // 500))
        row = classes.setdefault(bucket, [0., 0.])
        row[0] += bloc['duree']
        row[1] += bloc['duree'] * bloc['fps']
    r['classes'] = classes
    info = lire_ini(log.parent/"session.ini")
    double = (info.get("calcul") in ("essai","suivi") and info.get("fg")=="DLSS 2x" and info.get("sl_prepare")=="1")
    if double:
        r["calcul_x2"]=1
    segments(j,m,c,r,double)
    if (info.get('presentation_auto')=='1' and not double and r.get('sans_s',0)>=60):
        r['calcul_sans']=1
    # Le pilote de Streamline mesure depuis la simulation. Ne jamais mêler
    # ses durées avec celles qui commencent au marqueur de lecture NVAPI.
    fins_sim = [b['t'] for b in blocs]
    for t,n,ms,marques in latences:
        if not n or marques or not math.isfinite(ms) or ms <= 0:
            continue
        i = bisect.bisect_left(fins_sim,t)
        k = min((v for v in (i-1,i) if 0<=v<len(blocs)),key=lambda v:abs((fins_sim[v]-t).total_seconds()))
        delta = abs((fins_sim[k]-t).total_seconds())
        if delta<=2.5 and blocs[k].get('stable') and delta<blocs[k].get('_delta',3):
            blocs[k].update(sim_gpu=ms,_delta=delta)
    ressources(log,j,m,r)
    if images > 0:
        r['fps'] = images / secondes
        # Uniquement les présentations supplémentaires comptées dans les mêmes blocs du monde.
        if c['presents'] and all(p['extra'] is not None for p in c['presents']):
            r['ajoutees'] = sum(p['extra'] for p in c['presents'])
            r['fps_aff'] = (images + r['ajoutees']) / secondes
        elif ech > 0 and not any(p.get("extra") is not None for p in j["presents"]):
            r['fps_aff'] = images * (ech_aff / ech) / secondes
    if c['couvert'] and c['images']:
        comptees = c['saccades']
        exact, _ = bas_exact(comptees, images)
        if exact is None:
            r['bas'], _ = bas_borne(comptees, images, SEUIL)
            r['bas_sorte'] = 'borne'
        else:
            r['bas'] = exact
            r['bas_sorte'] = 'exact'
        r['gels'] = [x for x in comptees if x['dt_ms'] >= 100]
        r['gels100'] = len(r['gels'])
        if r['gels']:
            r['pire_gel_ms'] = max(x['dt_ms'] for x in r['gels'])
    elif c['max_present'] is not None and c['max_present'] < 100:
        r['gels100'] = 0
    # Horloges décalées, associer le rapport le plus proche à son bloc.
    # Les menus n'entrent ni dans les temps de carte ni dans la latence.
    fins = [b['t'] for b in blocs]
    debut = m[0]['t'] - dt.timedelta(seconds=m[0]['duree']) + dt.timedelta(seconds=60)
    def en_jeu(t, tolerance):
        i = bisect.bisect_left(fins,t)
        k = min((n for n in (i-1,i) if 0 <= n < len(fins)), key=lambda n:abs((fins[n]-t).total_seconds()))
        return (blocs[k]['monde'] and abs((fins[k]-t).total_seconds()) <= tolerance
                and fins[k]-dt.timedelta(seconds=blocs[k]['duree']) >= debut)
    lat = [(n,ms,count) for t,n,ms,count in latences if en_jeu(t,2.6)]
    total = sum(n for n,_,_ in lat)
    if total:
        r['latence_ms'] = sum(n * ms for n,ms,_ in lat) / total
        marked = sum(count for _,_,count in lat)
        r['origine_latence'] = 'simulation' if not marked else 'entree' if marked == total else 'mixte'
    ticks = [a for a in j['cadence_gpt'] if en_jeu(a[0],.85)]
    if ticks:
        r['hnh_differees'] = sum(a[4] for a in ticks)
        r['hnh_entrees'] = sum(a[1] for a in ticks)
        if r['hnh_entrees']:
            r['hnh_entree_ms'] = sum(a[2] for a in ticks) / (1000*r['hnh_entrees'])
            r['hnh_pic_ms'] = max(a[3] for a in ticks)/1000
            r['hnh_plus100'] = sum(a[5] for a in ticks)
    lots = [a for a in j['lots_lents'] if en_jeu(a[0],2.6)]
    if lots:
        _,duree,travail,attente = max(lots,key=lambda x:x[1])
        r.update(hnh_long_ms=duree/1000,hnh_travail_ms=travail/1000,hnh_sommeil_ms=attente/1000)
    gpu = [p for p in j['files_gpu'] if en_jeu(p[0],.75)]
    if gpu:
        n = sum(p[1] for p in gpu)
        r['gpu_mesures'] = len(gpu)
        r['gpu_actifs'] = sum(p[3] > 0 and p[4] > 0 for p in gpu)
        r['gpu_calcul_ms'] = sum(p[1]*p[3] for p in gpu)/n
        r['gpu_graphique_ms'] = sum(p[1]*p[2] for p in gpu)/n
        # Un poste absent du classement des travaux les plus longs reste inconnu.
        retard = [(p[1],p[5]) for p in gpu if p[5] is not None]
        if retard:
            r['gpu_retard_n'] = len(retard)
            r['gpu_retard_ms'] = sum(k*ms for k,ms in retard)/sum(k for k,_ in retard)
    return r


def lire_ini(path):
    if not path.is_file():
        return {}
    return dict(line.split("=", 1) for line in path.read_text(encoding="utf-8-sig").splitlines() if "=" in line)


def comparer(dossier, mesures):
    """Même profil, moteur de test et réglages de départ. La scène peut différer."""
    if mesures.get('hnh_segments',1)>1:
        return
    here = lire_ini(dossier / "session.ini")
    config = dossier / "settings-depart.ini"
    mode = here.get("essai", "off")
    if mode == "off" or here.get("code") != "0" or not here.get("labo") or not config.is_file():
        return
    if not mesures.get("classes") or mesures.get("minutes", 0) < 1:
        return
    if mesures.get("ajoutees",0) or abs(mesures.get("fps_aff", 0) - mesures.get("fps", 0)) > .1:
        return
    # Une référence par configuration initiale. Aucun fichier de jeu dans ce relevé.
    key = hashlib.sha256(config.read_bytes() + b"\x00" + (here["labo"]+"|"+mesures.get("adapter","")).encode("ascii")).hexdigest()
    ref = dossier / "temoins" / (key + ".json")
    if mode == "temoin":
        ref.parent.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(mode="w",dir=ref.parent,encoding="utf-8",delete=False) as f:
            json.dump({"classes":mesures["classes"], "postes":mesures.get("postes",{})}, f, allow_nan=False)
        os.replace(f.name, ref)
        return
    if not ref.is_file():
        return
    old = json.loads(ref.read_text(encoding="utf-8"))
    rapprocher(old,mesures,mesures)


def decision_calcul(mesures, avant):
    """Toute absence de preuve laisse le profil ordinaire au prochain lancement."""
    if (mesures.get('gpu_mesures',0)<3 or mesures.get('gpu_actifs',0)<1):
        return "inactif"
    double = mesures.get('calcul_x2') == 1
    periode = 'double' if double else 'sans'
    sans = mesures.get('calcul_sans') == 1
    if sans and (double or mesures.get('sans_s',0)<60):
        return "insuffisant"
    if mesures.get('hnh_requis') and sans and (mesures.get('hnh_differees',0)<60
            or mesures.get('hnh_entrees',0)<60 or mesures.get('hnh_commun_s',0)<60):
        return "insuffisant"
    if (mesures.get('commun_s',0)<60 or avant.get('ajoutees')!='0'
            or (double and (mesures.get('double_s',0)<60 or not mesures.get('ajoutees')))
            or (not double and not sans and (mesures.get('ajoutees')!=0 or mesures.get('transition_s',0)>0))):
        return "insuffisant"
    try:
        actuel, temoin = mesures['essai_fps'], mesures['temoin_fps']
        bas = float(avant['sans_bas'])
        valeurs = [actuel,temoin,bas,mesures[periode+'_bas']]
        if not all(math.isfinite(x) and x > 0 for x in valeurs):
            return "insuffisant"
        if (round(mesures[periode+'_bas'],2)<bas or mesures[periode+'_gels']>int(avant['sans_gels'])
                or mesures['omissions']>int(avant['omissions'])):
            return "regularite"
        if mesures.get('hnh_commun_s',0)>=60:
            avant_ms,apres_ms = mesures['hnh_ancien_ms'],mesures['hnh_actuel_ms']
            if not all(math.isfinite(x) and x>0 for x in (avant_ms,apres_ms)):
                return "insuffisant"
            if apres_ms > avant_ms:
                return "latence"
        if actuel < temoin*1.10 and 1000/temoin-1000/actuel < 3:
            return "lent"
        return "garde"
    except (ValueError,TypeError,KeyError,ArithmeticError):
        return "insuffisant"


def comparer_simulation(archives, ici, courant, mesures):
    """Référence Reflex identique, indépendamment du témoin de FPS en mode direct."""
    for path in archives[:30]:
        try:
            infos = lire_ini(path.parent/"session.ini")
            if infos.get("sl_prepare")!="1" or infos.get("code")!="0" or infos.get("essai")!="off":
                continue
            if any(ici.get(k)!=infos.get(k) for k in ("machine","traduction","compilation_jeu","arene_mio","pipelines","pressions_ms")):
                continue
            precedent = lire_ini(path.parent/"bilan.ini")
            if precedent.get("calcul_x2")=="1" or float(precedent.get("sans_s",0))<60 or path.stat().st_size>2000000:
                continue
            avant=json.loads(path.read_text(encoding="utf-8"))
            if avant.get("profil") != courant["profil"]:
                continue
            points={}
            rapprocher(avant,courant,points)
            if points.get('commun_sim_gpu',0)>=60:
                mesures.update(hnh_date=infos.get('date',''),hnh_ancien_ms=points['temoin_sim_gpu'],
                               hnh_actuel_ms=points['essai_sim_gpu'],hnh_commun_s=points['commun_sim_gpu'])
                return
        except (OSError,ValueError,TypeError,AttributeError,ArithmeticError,KeyError,IndexError):
            continue


def parties(dossier, mesures):
    """Référence locale par profil, adaptateur et réglages. Ne pas solliciter le jeu."""
    ici = lire_ini(dossier / "session.ini")
    config = dossier / "settings-depart.ini"
    courant = mesures.get("stable")
    test = ici.get("calcul") in ("essai","suivi")
    double = test and mesures.get("calcul_x2")==1
    sans = test and mesures.get("calcul_sans")==1
    if test and ici.get("presentation_auto")=="1":
        mesures["hnh_requis"]=1
    if test:
        mesures["calcul_resultat"] = "insuffisant"
        if ici.get("rendu")!="5" or ici.get("sl_prepare")!=("1" if double or sans else "0"):
            return
    if (ici.get("essai") != "off" or ici.get("code") != "0" or not mesures.get("adapter")
            or mesures.get("reglage_change") or not courant or mesures.get("double_s" if double else "sans_s",0) < 60
            or not config.is_file()):
        return
    configuration = config.read_bytes()
    if double or (sans and ici.get("fg")=="DLSS 2x"):
        # L'écart mesure l'ensemble du nouveau profil face au profil direct.
        configuration, count = re.subn(rb'(?m)^([ \t]*frame_generation[ \t]*=[ \t]*)2x(?=[ \t]*\r?$)',rb'\1off',configuration)
        if count!=1:
            return
    cle = hashlib.sha256(configuration + b"\x00" + mesures["adapter"].encode("ascii")).hexdigest()
    courant["profil"] = cle
    with tempfile.NamedTemporaryFile(mode="w",dir=dossier,encoding="utf-8",delete=False) as f:
        json.dump(courant, f, allow_nan=False)
    os.replace(f.name, dossier / "passages.json")
    archives = sorted((dossier/"historique").glob("*/passages.json"), reverse=True)
    if sans and mesures.get("hnh_requis"):
        comparer_simulation(archives, ici, courant, mesures)
    for path in archives[:30]:
        try:
            if path.stat().st_size > 2000000:
                continue
            ancien = json.loads(path.read_text(encoding="utf-8"))
            if ancien.get("profil") != cle:
                continue
            chiffres = {}
            rapprocher(ancien, courant, chiffres)
            if "commun_s" not in chiffres:
                continue
            infos = lire_ini(path.parent / "session.ini")
            if infos.get("calcul","off")!="off":
                continue
            if test:
                if infos.get("essai")!="off" or infos.get("code")!="0" or infos.get("sl_prepare")!="0":
                    continue
                if any(ici.get(k)!=infos.get(k) for k in ("machine","traduction","compilation_jeu","arene_mio","pipelines")):
                    continue
                avant = lire_ini(path.parent/"bilan.ini")
                if avant.get("ajoutees")!="0" or infos.get("rendu") not in ("6","7","8"):
                    continue
                mesures["calcul_resultat"]=decision_calcul({**mesures,**chiffres},avant)
            date = infos.get("date","")
            if re.fullmatch(r"\d{2}/\d{2}/\d{4} \d{2}:\d{2}",date):
                chiffres["date_avant"] = date
            mesures.update(chiffres)
            break
        except (OSError,ValueError,TypeError,AttributeError,ArithmeticError,KeyError,IndexError):
            continue


def rapprocher(old, mesures, resultat):
    base = old.get("postes",{})
    old = old["classes"]
    stats = {k:[0.,0.,0.] for k in POSTES_AB}
    overlap = left = right = 0.
    for number, (seconds, frames) in mesures["classes"].items():
        if number not in old:
            continue
        before, count = old[number]
        # Ne comparer que des tranches observées pendant au moins dix secondes des deux côtés.
        weight = min(before, seconds)
        if weight < 10:
            continue
        for k,acc in stats.items():
            a = base.get(number,{}).get(k)
            b = mesures.get("postes",{}).get(number,{}).get(k)
            if a and b and min(a[1],b[1])>0:
                dt_commun=min(weight,a[2],b[2])
                if dt_commun>=10:
                    acc[0]+=dt_commun*a[0]/a[1]
                    acc[1]+=dt_commun*b[0]/b[1]
                    acc[2]+=dt_commun
        overlap += weight
        left += weight * count / before
        right += weight * frames / seconds
    if overlap >= 60 and left > 0:
        for k,(a,b,sec) in stats.items():
            if sec>=60:
                resultat['temoin_'+k]=a/sec
                resultat['essai_'+k]=b/sec
                resultat['commun_'+k]=sec
        resultat.update(commun_s=overlap, temoin_fps=left/overlap, essai_fps=right/overlap)


def ecrire(dossier, mesures):
    def valeur(cle, x):
        if x is None:
            return ''
        if isinstance(x, float):
            return format(x, '.4f' if cle == 'latence_ms' else '.2f') if math.isfinite(x) else ''
        return str(x)

    # Écriture atomique. Le lanceur ne peut pas lire un fichier à moitié rempli.
    fichier = tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', newline='\n',
                                          dir=dossier, prefix='bilan-', suffix='.tmp', delete=False)
    try:
        with fichier:
            fields = ['coeurs_moy','vram_detail_pic','budget_min','fils_fond','soft_mib_min','soft_mib_max','kept_limit_mib_min','kept_limit_mib_max','compact_mio','serres','vram_releves',
                      'zlib_min','zlib_pic','zlib_requests','zlib_hits','relais','bar_max','reveil_us','direct_waits','direct_timeout_or_fallback']
            fields.extend(sorted(k for k in mesures if k.startswith(('lanes_', 'depart_', 'sans_', 'avec_', 'transition_', 'gpu_', 'calcul_resultat', 'calcul_x2', 'calcul_sans', 'hnh_', 'double_'))))
            for k in POSTES_AB:
                fields.extend((k+'_moy','temoin_'+k,'essai_'+k,'commun_'+k))
            for cle in list(CLES)+[k for k in fields if k in mesures]+[k for k in ('p95_ms','pire_gel_ms','commun_s','temoin_fps','essai_fps',
                'date_avant','origine_latence','drained_s','ready_s','phase_ms','loaded_with_blob','made_without','manifest_skipped','kept_preloaded',
                'damaged','refused','write_failed','fg_f10','dlss_dispo','ajoutees','omissions','omissions_monde','blocs_omis','hit_kept','promoted','hit_promoted','requests') if k in mesures]:
                fichier.write(cle + '=' + valeur(cle, mesures.get(cle)) + '\n')
        os.replace(fichier.name, dossier / 'bilan.ini')
        if mesures.get('gels'):
            with tempfile.NamedTemporaryFile(mode="w",encoding="ascii",dir=dossier,delete=False) as detail:
                detail.write("utc;dt_ms;" + ";".join(COMPTEURS + LECTURES) + "\n")
                for event in mesures['gels']:
                    row = [event['t'].isoformat()+'Z',str(event['dt_ms'])] + [event.get(k,'') for k in COMPTEURS + LECTURES]
                    detail.write(';'.join(row)+'\n')
            os.replace(detail.name, dossier / "gels.csv")
        if mesures.get("cadence"):
            with tempfile.NamedTemporaryFile(mode="w",encoding="ascii",dir=dossier,delete=False) as trace:
                trace.writelines(f"{fps:.2f}\n" for fps in mesures["cadence"])
            os.replace(trace.name, dossier / "cadence.txt")
    finally:
        if os.path.exists(fichier.name):
            os.unlink(fichier.name)


# HNH GPT 1.9.1. Compteurs de présentation ordonnés, sans requête réseau.
import csv,math,re,statistics
from pathlib import Path
from datetime import datetime
import json
window191=re.compile(r'hnh window frames=(\d+) draws=(\d+) prep_us=(\d+) dropped=(\d+)')
numbers191=re.compile(r'hnh gpt191 intervals first=(\d+) count=(\d+) extra=(\d+) us=([0-9,]+)\s*$')
total191=re.compile(r'times between presents over (\d+) frames:.*?total interval (\d+) us; gpt_extra=(\d+)')
draws191=re.compile(r'\), ([0-9.]+) draws/frame')
# Seul un Presenter recréé construit un nouveau Meter avec first=0. Les
# lignes « menu » peuvent être écrites avant tous les blocs du journal.
stamp191=r'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?)Z\s+INFO\s+larp_gpu::'
handoff191=re.compile(stamp191+r'host::gpt1918: hnh gpt1919 Vulkan handoff image_mode=(?:true|false) bytes=[1-9]\d*\s*$')
swap191=re.compile(stamp191+r'host: swap chain: presenting to a window width=[1-9]\d* height=[1-9]\d* '
                   r'format=\d+ tearing=(?:true|false) picture=\[\d+, \d+\] swap_chain_size=\[([1-9]\d*), ([1-9]\d*)\] '
                   r'path="([^"]+)" vsync=(?:true|false) sync_interval=\d+\s*$')
evidence191=re.compile(stamp191+r'dlssfg::c23: hnh c23 DLSS-G Vulkan WSI evidence reason="([^"]+)" '
                       r'code=(-?\d+) extra_confirmed=(\d+) rejected=(\d+) generated_each=(\d+)\s*$')
def check191(ok,reason):
    if not ok:raise ValueError(reason)
def blocks191(lines):
    out=[];count=0;pending=None;clock=0;raw=None;valid=False;since=None
    local=0;segment=1;handoff=swap=size=None;last=None
    extra_total=0;each=0;stopped=None;confirmed=0;reliable=True;changed=False
    for line in lines:
        if 'hnh gpt1919 Vulkan handoff' in line:
            m=handoff191.match(line)
            handoff=datetime.fromisoformat(m[1]) if m and pending is None else None
        elif 'swap chain: presenting to a window' in line:
            m=swap191.match(line)
            if m:
                created=datetime.fromisoformat(m[1])
                check191(pending is None and (not out or (last<=created and swap is None)),
                         'recréation de présentation hors séquence')
                if m[4]=='D3D12 rendering, Vulkan Win32 presentation':
                    proven=handoff is not None and (not out or last<=handoff) and handoff<=created
                else:
                    proven=m[4].startswith(("VODKA's own:",'LARP_HNH_FLIP:','swap chain bigger than the screen:'))
                if proven:
                    swap=created
                    size=m[2]+'x'+m[3]
            handoff=None
        elif 'hnh c23 DLSS-G Vulkan WSI evidence' in line:
            m=evidence191.match(line)
            if not m:
                reliable=False;changed=True
                continue
            reason=m[2]
            code,total,rejected,factor=map(int,m.groups()[2:])
            reliable &= code==0 and rejected==0 and total>=confirmed and factor in (1,2,3)
            confirmed=total
            if reason=='request':
                changed=True;each=factor;stopped=None
            elif reason=='stop':
                stopped=(datetime.fromisoformat(m[1]),total) if reliable and each==factor else None
                changed=True;each=0
            elif reason=='state':
                each=factor
            else:
                changed=True
        elif 'DLSS frame generation:' in line:
            m=TRANSITION.search(line)
            if m:
                each=int(m[1] or 0)
                changed=True
        elif 'hnh window frames=' in line:
            check191(raw is None and pending is None,'un bloc a perdu sa fin')
            m=window191.search(line)
            check191(m,'en-tête tronqué')
            pending=list(map(int,m.groups()))
            since=datetime.fromisoformat(line.partition('Z')[0])
        elif 'hnh gpt191 intervals' in line:
            m=numbers191.search(line)
            check191(m and pending and raw is None,'séquence de durées manquante ou double')
            i,n,e=map(int,m.groups()[:3])
            raw=list(map(int,m[4].split(',')))
            if out and swap is not None:
                check191(i==0 and swap<=since and pending[0]==n+1,'recréation sans première fenêtre valide')
                segment+=1;local=0
            check191(i==local and len(raw)==n and n>0 and min(raw)>0 and max(raw)<4294967295,'trou dans les durées')
            check191(pending[0]==n or (i==0 and pending[0]==n+1),'compteur de fenêtre différent')
            valid=False
        elif 'times between presents over' in line:
            m=total191.search(line)
            check191(m and raw and not valid,'séquence des présentations invalide')
            check191((len(raw),sum(raw),e)==tuple(map(int,m.groups())),'écart entre durées et présentations')
            valid=True
        elif 'draws/frame' in line and ' fps,' in line:
            q=draws191.search(line)
            check191(q and raw and valid,'rapport incomplet')
            now=datetime.fromisoformat(line.partition('Z')[0])
            check191(abs((now-since).total_seconds())<2,'horodatage de bloc incompatible')
            # GPT_EXTRA est global et remis à zéro à la publication, tandis
            # que C23 EXTRAS est cumulatif. Un reliquat n'est attribuable que
            # si le stop précède le remplacement et clôt exactement la somme.
            restart=bool(out and i==0)
            delayed=0
            if restart and stopped and reliable and last<=stopped[0]<=swap and stopped[1]==extra_total+e:
                delayed=e
            group='transition'
            if not restart and not changed:
                if e==0 and not each:
                    group='sans'
                elif e in (n,2*n,3*n) and (not each or e==each*n):
                    group='avec'
            out.append(dict(first=count,first_segment=i,segment=segment,taille=size,groupe=group,reportees=delayed,
                            fg_demande=each,n=n,depart_us=clock,us=sum(raw),extra=e,draws=float(q[1]),draws_complet=pending[1]/pending[0],prep_us=pending[2],dropped=pending[3],utc=now.isoformat(),dt=raw))
            last=now;local+=n;extra_total+=e;changed=False;stopped=swap=handoff=None
            clock+=sum(raw);count+=n;raw=None;pending=None;valid=False
    check191(out and raw is None and pending is None,'dernier bloc incomplet')
    return out
def metrics191(intervals):
    v=sorted(intervals)
    n=len(v);us=sum(v)
    check191(n and v[0]>0,'aucune durée valide')
    def low(den):
        k=(n+den-1)//den
        return k*1e6/sum(v[-k:])
    r=dict(images=n,secondes=us/1e6,fps=n*1e6/us,bas1=low(100),bas01=low(1000),mediane_ms=statistics.median(v)/1000,pic_ms=v[-1]/1000)
    for p in (900,950,990,999):r['p'+str(p/10)+'_ms']=v[(n*p+999)//1000-1]/1000
    for t in (50,100,250,500):
        hits=[q for q in v if q>=t*1000]
        r['gels'+str(t)]=len(hits);r['cumul'+str(t)+'_ms']=sum(hits)/1000
    for fps in (40,45,50,55,60):r['sous'+str(fps)+'_s']=sum(q for q in v if q*fps>1_000_000)/1e6
    r['au_moins_60_s']=sum(q for q in v if q*60<=1_000_000)/1e6
    return r
def partition191(rows):
    """Horloge cumulée des intervalles publiés, sans inventer les fins manquantes."""
    partitions={}
    classes={}
    for z in rows:
        part=partitions.setdefault(z['segment'],dict(segment=z['segment'],taille=z['taille'],premier=z['first'],
                      debut_us=z['depart_us'],blocs=0,images=0,us=0,extra_lues=0,reportees=0))
        part['blocs']+=1
        part['images']+=z['n']
        part['us']+=z['us']
        part['extra_lues']+=z['extra']
        part['reportees']+=z['reportees']
        if z['draws']>=1000:
            classes.setdefault(z['groupe'],[]).append(z)
    groupes={}
    for name,blocks in classes.items():
        groupes[name]=dict(metrics191([q for z in blocks for q in z['dt']]),blocs=len(blocks),
                           extra_lues=sum(z['extra'] for z in blocks),reportees=sum(z['reportees'] for z in blocks))
    return dict(segments=list(partitions.values()),monde_par_mode=groupes,
                reportees=sum(z['reportees'] for z in rows),
                mixte=any(z['extra'] or z['fg_demande'] for z in rows))
def dense1942(rows,t0):
    # Sélectionner la charge sur le compteur entier, avant arrondi à l'écran.
    # Les fins de session non publiées restent hors de la mesure.
    stats={}
    for name,threshold in (('dense',8000),('tres_dense',9000)):
        keep=[x for x in rows if x['depart_us']>=t0+30_000_000 and x['draws_complet']>=threshold]
        if not keep:
            continue
        m=metrics191([dt for x in keep for dt in x['dt']])
        m['blocs']=len(keep)
        m['omissions']=sum(x['dropped'] for x in keep)
        m['extra']=sum(x['extra'] for x in keep)
        m['retard_ms_par_image']=max(0,m['secondes']*1000/m['images']-1000/60)
        m['conformes']=sum(60*dt<=1_000_000 for x in keep for dt in x['dt'])
        stats[name]=m
    suspect=any(z['extra'] or z['fg_demande'] or z['dropped'] or z['groupe']!='sans' for z in rows)
    stats['mixte_ou_omissions']=suspect
    return stats

def resume1942(s):
    dense=s.get('dense')
    if not dense:return 'Forte charge · aucun bloc stabilisé à 8 000 dessins par image.'
    low=(' · 1 %% bas %.1f'%(dense['bas1'])) if dense['images']>=100 else ''
    note='Hors comparaison (génération, transition ou omission).' if s['mixte_ou_omissions'] else 'Aucune image supplémentaire détectée.'
    return (('Forte charge · %.2f FPS réels%s · %.1f s sur %.1f s au-dessus de 16,67 ms'%
         (dense['fps'],low,dense['sous60_s'],dense['secondes'])).replace('.',',')+' · '+note)

def finale191(folder):
    with (folder/'play.log').open(encoding='utf-8-sig',errors='replace') as f:
        rows=blocks191(f)
    first=next((x for x in rows if x['draws']>=1000),None)
    check191(first is not None,'aucune entrée en jeu')
    t0=first['depart_us']
    result={}
    for title,begin in [('integral',0),('jeu',t0),('stable',t0+30_000_000)]:
        group=[x for x in rows if x['depart_us']>=begin]
        if group:
            result[title]=dict(metrics191([q for x in group for q in x['dt']]),generes=sum(x['extra'] for x in group),omissions=sum(x['dropped'] for x in group))
    for title,minimum,begin in [('monde',1000,t0),('actif',1000,t0+30_000_000),('dense',8000,t0+30_000_000)]:
        group=[x for x in rows if x['depart_us']>=begin and x['draws']>=minimum]
        if group:
            result[title]=dict(metrics191([q for x in group for q in x['dt']]),generes=sum(x['extra'] for x in group),omissions=sum(x['dropped'] for x in group))
    if rows[-1]['segment']>1:
        result.update(partition191(rows))
    if lire_ini(folder/'session.ini').get('HNH_GPT_1942_MODE')=='solo':
        result['charge1942']=dense1942(rows,t0)
    with (folder/'images191.csv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter=';');w.writerow(('i','debut_us','duree_us','bloc','phase'))
        for j,x in enumerate(rows):
            t=x['depart_us']
            phase='avant' if t<t0 else 'stable' if t>=t0+30_000_000 else 'borne30' if t+x['us']>t0+30_000_000 else 'debut30'
            for i,q in enumerate(x['dt'],x['first']):
                w.writerow((i,t,q,j,phase));t+=q
    (folder/'stats191.json').write_text(json.dumps(result,ensure_ascii=False,indent=2,allow_nan=False),encoding='utf8')
    if 'segments' in result:
        s=f"{len(result['segments'])} segments · {result['integral']['images']} intervalles publiés"
        if result['mixte']:
            s+=" · session mixte hors protocole"
        s+=f" · {result['integral']['generes']} images supplémentaires"
        if result['reportees']:
            s+=f" dont {result['reportees']} reportées"
        if result['jeu']['omissions']:
            s+=f" · {result['jeu']['omissions']} commandes omises"
        for key,label in (('sans','sans génération'),('avec','avec génération')):
            g=result['monde_par_mode'].get(key)
            if g:
                s+=(" · %s %.2f FPS réels (%.1f s)"%(label,g['fps'],g['secondes'])).replace('.',',')
        return s+" · transitions exclues des groupes, scènes non appariées."
    x=result.get('stable')
    if x is None:return "Partie trop courte pour isoler les blocs stabilisés."
    extra=result['integral']['generes']
    dropped=result['jeu']['omissions']
    if extra or dropped:
        reasons=[]
        if extra: reasons.append(f"{extra} image(s) générée(s)")
        else: reasons.append("aucune image générée")
        if dropped: reasons.append(f"{dropped} commande(s) graphique(s) omise(s) depuis l’entrée en jeu")
        return "Session hors protocole. "+" · ".join(reasons)+"."
    if 'actif' in result:
        return ("Jeu actif stabilisé   •   %.2f FPS réels   /   1 %% bas %.2f   /   %d gel(s) ≥ 100 ms   •   Avec scènes légères %.2f FPS" % (result['actif']['fps'], result['actif']['bas1'],result['actif']['gels100'],x['fps'])).replace('.',',')
    return ("Jeu stabilisé   •   %.2f FPS réels   /   1 %% bas %.2f   /   0,1 %% bas %.2f   /   %d gel%s ≥ 100 ms."%(x['fps'],x['bas1'],x['bas01'],x['gels100'], 's' if x['gels100']>1 else '')).replace('.',',').rstrip(',')+'.'
def record191(folder):
    try:
        phrase=finale191(folder)
        if lire_ini(folder/'session.ini').get('HNH_GPT_1942_MODE')=='solo':
            phrase+='\n'+resume1942(json.loads((folder/'stats191.json').read_text('utf-8'))['charge1942'])
    except (OSError,ValueError,TypeError,ArithmeticError) as err:
        phrase="Mesure à contrôler. "+str(err)
    (folder/'resultat191.txt').write_text(phrase,'utf8')


def main():
    if len(sys.argv) != 2:
        print('Usage : py -3 -I -B -X utf8 analyser.py <dossier>', file=sys.stderr)
        return 2
    dossier = Path(sys.argv[1])
    record191(dossier)
    try:
        mesures = bilan(dossier / 'play.log')
        trace = dossier / 'latence.csv'
        if trace.is_file():
            import csv
            try:
                with trace.open(encoding="utf-8-sig") as file:
                    values = sorted(int(r['pc_us']) for r in csv.DictReader(file)
                                    if (r.get('pc_us') or '').isdigit() and 0 < int(r['pc_us']) < 60_000_000)
                if len(values) >= 100:
                    mesures['p95_ms'] = values[math.ceil(.95 * len(values))-1] / 1000.0
            except (OSError,ValueError,csv.Error):
                pass
        try:
            comparer(dossier, mesures)
            parties(dossier, mesures)
        except (OSError,ValueError,TypeError,AttributeError,ArithmeticError):
            pass
        ecrire(dossier, mesures)
    except (OSError, ValueError, OverflowError) as err:
        print('Analyse impossible : ' + str(err), file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
