"""PC43 R2. Pourcentage de pointes ayant un détail moteur unique, sans attribution causale."""
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
from math import isfinite

PHASES = ('jeu','demarrage','chargement','hors_focus','jeu_fg','avant_test','apres_test','inconnu')
DENSE = 8000
# Les durées de l'alerte sont arrondies au dixième de ms à partir de la mesure initiale.
END_US = 4000
DT_US = 51

def number(x):
    return type(x) in (float,int) and isfinite(x) and x >= 0

def _int(x):
    return type(x) == int and x >= 0

def _charge(block):
    x=block.get('draws_per_frame')
    if number(x):
        return x
    if number(block.get('draws')) and _int(block.get('frames')) and block['frames']:
        return block['draws']/block['frames']
    return None

def _detail_unique(hitches, frames):
    # Jointure bijective sur tous les intervalles admissibles avant filtrage des phases.
    entries = sorted((r['timestamp_us'],i) for i,r in enumerate(hitches)
                     if _int(r.get('timestamp_us')) and number(r.get('dt_ms')))
    ts=[t for t,i in entries]
    uses=Counter()
    pairs={}
    for i,f in enumerate(frames):
        t=f.get('timestamp_us'); d=f.get('duration_us')
        if not _int(t) or not _int(d):continue
        indexes=[k for _,k in entries[bisect_left(ts,t-END_US):bisect_right(ts,t+END_US)]
                 if abs(hitches[k]['dt_ms']*1000-d) <= DT_US+1e-8]
        if indexes:
            uses.update(indexes)
            pairs[i]=indexes
    return pairs,uses

def _fmt(x,dec=1):
    return 'inconnu' if x is None else f'{x:,.{dec}f}'.replace(',',' ').replace('.',',')

def analyse(frames,blocks,hitches):
    """Entrées du collecteur C23. Retourne les pointes, la couverture et le texte du rapport."""
    hitches=list(hitches)
    frames=[f for f in frames if _int(f.get('duration_us')) and f['duration_us']>=50000-DT_US]
    pairs,uses=_detail_unique(hitches,frames)
    ids=Counter(b.get('block_id') for b in blocks)
    by={b['block_id']:b for b in blocks if _int(b.get('block_id')) and ids[b['block_id']]==1}
    inc=[]
    for i,f in enumerate(frames):
        duration=f['duration_us']
        if duration<=50000:continue
        bid=f.get('block_id')
        b=by.get(bid,{})
        load=_charge(b)
        ph=b.get('phase','inconnu')
        if (ph not in PHASES or f.get('phase')!=ph or b.get('valid')!=1 or f.get('valid')!=1 or
            (ph=='jeu' and (not number(load) or load<=1000 or b.get('extra')!=0 or b.get('foreground')!=1))):
            ph='inconnu'
        dense=int(load>=DENSE) if load is not None else None
        cand=pairs.get(i,())
        exact=len(cand)==1 and uses[cand[0]]==1
        h=hitches[cand[0]] if exact else {}
        draws=h.get('draws')
        draws=int(draws) if number(draws) and int(draws)==draws else None
        row=dict(frame_id=f.get('frame_id') if _int(f.get('frame_id')) else None,
                 block_id=bid if _int(bid) else None,phase=ph,
                 timestamp_us=f.get('timestamp_us') if _int(f.get('timestamp_us')) else None,
                 duration_us=duration,incident='gel' if duration>100000 else 'saccade',
                 block_draws_per_frame=load,block_dense=dense,frame_draws=draws,
                 frame_at_least_8000=int(draws>=DENSE) if draws is not None else None,
                 matched=int(exact),match_status='unique' if exact else 'ambigu' if cand else 'absent',
                 offset_us=h['timestamp_us']-f['timestamp_us'] if exact else None)
        for k in ('thin_wait_ms','prep_ms','gpu_wait_ms','title_drain_ms','pso_wait_ms','reflex_ms'):
            row[k]=h[k] if number(h.get(k)) else None
        inc.append(row)
    groups={}
    groups['jeu']=[x for x in inc if x['phase']=='jeu']
    for label,lo,hi in [('1000_3999',1000,4000),('4000_5999',4000,6000),('6000_7999',6000,8000),
                        ('8000_9999',8000,10000),('10000_plus',10000,float('inf')),('dense',8000,float('inf'))]:
        groups[label]=[x for x in groups['jeu'] if lo<=x['block_draws_per_frame']<hi]
    for ph in PHASES[1:]:
        groups[ph]=[x for x in inc if x['phase']==ph]
    cov=[]
    for name,g in groups.items():
        count=len(g)
        matched=sum(x['matched'] for x in g)
        freezes=sum(x['incident']=='gel' for x in g)
        cov.append(dict(group=name,peaks=count,stutters=count-freezes,freezes=freezes,matched=matched,
                        unmatched=count-matched,ambiguous=sum(x['match_status']=='ambigu' for x in g),
                        coverage_pct=100*matched/count if count else None,
                        draws_measured=sum(x['frame_draws'] is not None for x in g)))
    def ratio(key):
        x=next(x for x in cov if x['group']==key)
        if not x['peaks']:return 'aucune pointe'
        return f"{x['matched']}/{x['peaks']} ({_fmt(x['coverage_pct'])} %)"
    note=['## Couverture des incidents moteur',
          'Les pointes dépassent 50 ms. Les gels dépassent 100 ms. La densité du bloc utilise sa moyenne de dessins par image, avec seuil à 8 000. La charge individuelle provient uniquement d’une alerte moteur appariée de façon unique à ±4 ms sur la fin et ±51 µs sur la durée. Les durées imbriquées restent séparées.',
          f"Détail moteur en jeu — {ratio('jeu')}. Blocs denses — {ratio('dense')}. De 6 000 à moins de 8 000 dessins par image — {ratio('6000_7999')}. Une pointe sans détail conserve une cause inconnue. Une association temporelle seule ne démontre aucune cause.",
          f"Gels de démarrage — {sum(x['incident']=='gel' for x in groups['demarrage'])}. Gels en jeu — {sum(x['incident']=='gel' for x in groups['jeu'])}."]
    def mention(x):
        d='dense' if x['block_dense'] else 'sous le seuil de densité'
        return (f"Intervalle {_fmt(x['frame_id'],0)} · {_fmt(x['duration_us']/1000,3)} ms · bloc {_fmt(x['block_id'],0)} {d} "
                f"({_fmt(x['block_draws_per_frame'],0)} dessins par image) · dessins sur cette image {_fmt(x['frame_draws'],0)} · "
                f"attente de traduction en ms {_fmt(x['thin_wait_ms'])} · préparation en ms {_fmt(x['prep_ms'])}.")
    featured=[x for x in groups['jeu'] if x['matched'] and (x['incident']=='gel' or
              (x['thin_wait_ms'] or 0)>=40 or (x['prep_ms'] or 0)>=40)]
    if featured:
        note.append('\n'.join(mention(x) for x in sorted(featured,key=lambda r:-r['duration_us'])[:8]))
    note.append('Les fichiers incidents_detail.csv et couverture_incidents.csv distinguent charge de l’image, charge du bloc et données manquantes.' if inc else
                'Le fichier couverture_incidents.csv indique les effectifs. Les taux sans dénominateur restent vides.')
    note.append('Les segments GPU et les intervalles entre listes ont des bornes distinctes. Ni leur somme ni leur différence ne donnent une durée utile vérifiée. Les files parallèles sont séparées.')
    return inc,cov,'\n\n'+'\n\n'.join(note)+'\n'

def perimetres(queues,intervals):
    """Comparaison descriptive des deux compteurs. Aucune durée combinée dérivée."""
    segments=defaultdict(list);gaps=defaultdict(list)
    for r in queues:
        if _int(r.get('report_id')) and r.get('queue') in ('graphics','compute','copy'):
            segments[r['report_id'],r['queue']].append(r)
    for r in intervals:
        if r.get('family')=='all_gaps' and _int(r.get('report_id')) and r.get('queue') in ('graphics','compute','copy'):
            gaps[r['report_id'],r['queue']].append(r)
    result=[]
    for i,q in sorted(segments.keys()|gaps.keys()):
        seq=segments[i,q]; gs=gaps[i,q]
        def one(seq):
            return seq[0]['ms_per_frame'] if len(seq)==1 and number(seq[0].get('ms_per_frame')) else None
        a=one(seq); z=one(gs)
        same=(a is not None and z is not None and _int(seq[0].get('frames')) and
              seq[0]['frames']>0 and gs[0].get('frames')==seq[0]['frames']
              and _int(seq[0].get('timestamp_us')) and gs[0].get('timestamp_us')==seq[0]['timestamp_us'])
        status='doublon' if len(seq)>1 or len(gs)>1 else 'manquant_ou_incompatible' if not same else (
            'contre_exemple' if z>a else 'bornes_non_validees')
        result.append(dict(report_id=i,queue=q,segments_ms=a,all_gaps_ms=z,status=status,
                           subtraction_allowed=0,addition_allowed=0,useful_ms=None))
    return result