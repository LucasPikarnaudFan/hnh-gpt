"""Profils courts C23R2. Le témoin et la sonde partagent l'instrumentation PC43 de base."""
from collections import Counter
import math
SHORT=('court-a','court-b')
def configure(trace,mode,seconds):
    if mode in SHORT:
        if seconds!=75:raise ValueError('Durée de passage')
        trace.short=True
        trace.start_short=None
    elif mode not in ('leger','complet','profond') or seconds not in (300,600,900,1800,3600):
        raise ValueError('Profil ou durée inconnus')
def arm(trace,t):
    if getattr(trace,'short',False) and trace.start_short is None:
        trace.start_short=t
        return True
    return False
def phase(trace,b,ph,first_us):
    if ph=='jeu' and getattr(trace,'short',False):
        start=getattr(trace,'start_short',None)
        if start is None or min(b['start_us'],first_us)<start:
            return 'avant_test'
        if trace.play>=75000000:return 'apres_test'
    return ph
def validate(rows):
    import couverture_gpu
    return couverture_gpu.valid(rows)
def resume(tr,c,s):
    games=[b for b in tr.blocks if b['phase']=='jeu' and b['valid']]
    basic=s.get('partial') or not games
    mode=c['mode']
    status='partiel' if basic else 'durée atteinte'
    if any(b.get('extra') for b in tr.blocks):status+=' • génération détectée, blocs écartés'
    if mode=='court-b':
        if not validate(tr.tables):status+=' • familles GPU non mesurées'
        if not getattr(tr,'chain_count',0) and not tr.tables.get('cpu_chaine'):status+=' • chaîne CPU non mesurée'
    if mode in SHORT and (not games or getattr(tr,'start_short',None)==None):status='non armé ou jeu valide absent'
    if mode=='court-b' and tr.lost.get('troncature_chaine',0):status+=' • chaîne partielle, tampon plein'
    errs=sum(n for k,n in tr.lost.items() if k!='raccourcis_indisponibles')
    for module in tr.modules:
        bad=getattr(module,'rejected',0)
        errs+=sum(bad.values()) if hasattr(bad,'values') else int(bad)
    if errs:status+=' • anomalies de collecte'
    return dict(status=status,valid_game_blocks=len(games),valid_intervals=s['count'],all_intervals=len(tr.frames),
        submission_blocks=sum(b.get('submit_ms') is not None for b in games),
        worker_blocks=sum(b.get('worker_wait_ms') is not None for b in games),
        presenter_blocks=sum(b.get('thin_wait_ms') is not None for b in games),
        armed_us=getattr(tr,'start_short',None),chain_events=getattr(tr,'chain_count',0),gpu_control_valid=validate(tr.tables),extra_total=sum(b.get('extra') or 0 for b in tr.blocks),
        screen_fps=None,input_latency_ms=None,probe_cost_fps=None,
        chain_limit=2000000,chain_truncated=tr.lost.get('troncature_chaine',0),raccourcis_indisponibles=tr.lost.get('raccourcis_indisponibles',0),trace_anomalies=errs,graphics_reports=sum(r.get('queue')=='graphics' and r.get('ms_per_frame')!=None for r in tr.tables.get('gpu_queues',[])))
def groups(tr):
    from recalcul import stats
    from collections import defaultdict
    ds=defaultdict(list)
    for f in tr.frames:
        if f['phase']=='jeu' and f['valid']:ds[f['block_id']].append(f['duration_us'])
    by=[b for b in tr.blocks if b['block_id'] in ds]
    plateau=[b for b in by if 38<=b['fps']<=42]
    def group(bs,a,z):return [b for b in bs if a<=b['draws_per_frame']<z]
    total=stats([x for vs in ds.values() for x in vs])
    for key,bins in [('jeu',by),('6000_7999',group(by,6000,8000)),('8000_plus',group(by,8000,math.inf)),('10000_plus',group(by,10000,math.inf)),('38_42',plateau),('38_42_moins_3000',group(plateau,0,3000)),('38_42_milieu',group(plateau,3000,5000)),('38_42_5000_plus',group(plateau,5000,math.inf))]:
        vals=[x for b in bins for x in ds[b['block_id']]]
        r=stats(vals)
        if not vals:continue
        pos=r['excess_ms']
        yield dict(groupe=key,blocs=len(bins),**r,
            part_retard_pct=pos*100/total['excess_ms'] if total['excess_ms'] else None,
            ecart_signe_ms=r['mean_ms']-1000/60,
            plus50_min=(r['stutters']+r['freezes'])*60/r['seconds'],plus100_min=r['freezes']*60/r['seconds'])
def graph_rows(tr):
    # Une ligne par rapport et file. Le temps des segments est publié séparément des trous.
    from collections import defaultdict
    keys=defaultdict(list);families=defaultdict(list)
    for r in tr.tables.get('gpu_temps_non_attribues',[]):
        if r.get('family') in ('all_gaps','unsent'):keys[r['report_id'],r['queue'],r['family']].append(r.get('ms_per_frame'))
    for r in tr.tables.get('gpu_passes',[]):
        if r.get('ms_per_frame') is not None:families[r['report_id'],r['queue']].append(r['ms_per_frame'])
    for r in tr.tables.get('gpu_queues',[]):
        key=(r['report_id'],r['queue']);vs=families[key];ms=r.get('ms_per_frame')
        def one(f):
            v=keys[key+(f,)]
            return v[0] if len(v)==1 else None
        a=one('all_gaps');u=one('unsent')
        gap_note='périmètres distincts'
        if a!=None and ms!=None and a>ms:gap_note='entre-listes supérieur aux segments'
        if any(len(keys[key+(f,)])>1 for f in ('all_gaps','unsent')):gap_note='intervalle dupliqué, jointure refusée'
        if a!=None and u!=None and u>a+.001:gap_note='sous-total incohérent'
        left=ms-sum(vs) if vs and ms!=None else None
        tol=.005+len(vs)*.0005
        detail=('non mesuré' if left==None else 'incohérent' if left< -tol else 'détail tronqué' if left>tol else 'compatible avec les arrondis')
        yield dict(report_id=key[0],queue=key[1],segments_ms=ms,entre_listes_ms=a,avant_envoi_ms=u,
            detail_visible_ms=sum(vs) if vs else None,ecart_classement_ms=left,statut_classement=detail,statut_perimetre=gap_note)
def attach(tr):
    """Jointure de fenêtres par publication. Les valeurs d'origine restent dans les tables brutes."""
    import bisect
    from collections import defaultdict
    ends=[b['end_us'] for b in tr.blocks]
    monotone=all(a<b for a,b in zip(ends,ends[1:]))
    for key,fields in (
        ('presentation',{'worker_wait_ms':'worker_thin_wait_us_per_frame','thin_wait_ms':'thin_wait_us_per_frame',
                         'drain_present_ms':'drain_present_us_per_frame','host_present_ms':'host_present_us_per_frame',
                         'prepare_ms':'prepare_us_per_frame','held_ms':'held_us_per_frame','fence_wait_ms':'fence_wait_us_per_frame'}),
        ('cout_traduction',{'submit_ms':'worker_us_per_frame','lag_ms':'lag_us'})):
        hits=defaultdict(list)
        for row in tr.tables.get(key,[]):
            t=row.get('timestamp_us')
            if not monotone or not isinstance(t,int):continue
            i=bisect.bisect_left(ends,t-4000)
            if bisect.bisect_right(ends,t)!=i+1:continue
            if row.get('frames')==tr.blocks[i].get('frames'):hits[i].append(row)
        for i,b in enumerate(tr.blocks):
            records=hits.get(i,())
            if len(records)>1:tr.lost['fenetre_dupliquee']+=1
            for name,col in fields.items():
                b.pop(name,None)
                x=records[0].get(col) if len(records)==1 else None
                if isinstance(x,(int,float)) and math.isfinite(x) and x>=0:b[name]=x/1000
