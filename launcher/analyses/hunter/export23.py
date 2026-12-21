import os,sys,zipfile,datetime as dt,html,csv,re,json,hashlib,shutil,tempfile,statistics,collections
from pathlib import Path
from incidents23 import analyse
from guide23 import details,coverage
from memory23 import TABLES as memory
from verification import check,digest,need
from recalcul import stats
dirs='00_LIRE_EN_PREMIER 01_CONFIGURATION 02_ARCHITECTURE 03_IMAGES_BRUTES 04_CPU 05_GPU 06_TRADUCTION 07_MEMOIRE 08_STREAMING 09_SHADERS_PIPELINES 10_IMAGE_LATENCE 11_INCIDENTS 12_ANALYSE 13_GRAPHIQUES 14_COMPARAISONS 15_METHODOLOGIE 16_RECALCUL 17_HISTORIQUE 18_CONTROLE'.split()
def asset(name):
    if sys.argv[0].endswith('.pyz'):
        with zipfile.ZipFile(sys.argv[0]) as z:return z.read(name).decode('utf-8-sig').replace('\r\n','\n')
    for base in [Path(__file__).parent]+list(Path(__file__).parent.glob('a[1-6]')):
        if (base/name).is_file():return (base/name).read_text(encoding='utf-8-sig')
    raise KeyError(name)
def table_dir(k):
    if k in memory:return dirs.index(memory[k])
    if k.startswith('cpu_'):return 4
    if k.startswith('gpu_'):return 5
    if k in ('focus','surfaces','reflex','reconstruction','presentation','presentation_lente','marqueurs_visuels'):return 10
    if k in ('declenchements','tampon','gels_moteur','omissions','erreurs'):return 11
    if k in ('cout_tracker','capteurs'):return 18
    if k=='attentes_pipelines':return 9
    return 6
def dumps(x):return json.dumps(x,ensure_ascii=True,allow_nan=False,separators=(',',':')).replace('<',r'\u003c')
def unit(col):
    if col.endswith(('_us','_us_per_frame')):return 'µs'
    if col.endswith(('_us_max','_us_min')):return 'µs'
    if col.endswith(('_ms','_ms_per_frame')) or col=='ms':return 'ms'
    if col.endswith('_ns'):return 'ns'
    if col.endswith('_ticks'):return 'ticks de la file GPU'
    if col.endswith('100ns'):return '100 ns'
    if col.endswith(('_bytes','_B','_used','_budget')):return 'octets'
    if col.endswith('_pct'):return '%'
    if col.endswith('_MHz') or col.endswith('_mhz'):return 'MHz'
    if col.endswith('_mW'):return 'mW'
    if col.endswith('_Bps'):return 'octets/s'
    if col.endswith('_KBs'):return 'Ko/s'
    if col.endswith('_C'):return '°C'
    if col.endswith(('_w','_h')):return 'pixels'
    return 'valeur native, code ou décompte'
def page(r):
    parts=[]
    for p in r.split('\n\n'):
        p=p.strip()
        if not p:continue
        tag='h1' if p.startswith('# ') else 'h2' if p.startswith('## ') else 'p'
        parts.append('<'+tag+'>'+html.escape(p.lstrip('# ')).replace('\n','<br>')+'</'+tag+'>')
    return """<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>C23 · Rapport PC43</title>
<style>body{background:#100d20;color:#e0e1f4;font:16px/1.65 "Segoe UI",sans-serif;max-width:920px;margin:4vw auto;padding:24px}a{color:#74eadc}h1{font-size:clamp(28px,5vw,46px);color:#ff9794;letter-spacing:-.04em}h2{font-size:21px;margin:38px 0 6px;color:#ffcc90}p{margin-top:0}p:first-of-type{background:#211c35;border-left:3px solid #fa689f;padding:22px;border-radius:12px;line-height:2;font-variant-numeric:tabular-nums}</style>
<a href="../13_GRAPHIQUES/DASHBOARD.html">Explorer les graphiques et les images ↗</a>"""+''.join(parts)+'</html>'
def export(tr,c,where):
    created=dt.datetime.now().astimezone()
    title=created.strftime('%d/%m %H:%M')+'  ·  '+c['mode']+'  ·  '+c['series']+'  ·  '+c['api']
    t=tr.tables
    root=Path(tempfile.mkdtemp(prefix='.audit-',dir=where))
    for d in dirs:(root/d).mkdir()
    used=[];columns={};counts={}
    def new(idx,name):
        need(re.fullmatch(r'[\w-]+\.(csv|md|html|txt|json|py|mmd)',name) and name.count('.')==1,'nom')
        p=root/dirs[idx]/name
        need(not p.exists() and p not in used,'doublon '+name);used.append(p);return p
    def write(i,name,v):new(i,name).write_text(v,encoding='utf8')
    def data(i,name,value):write(i,name,json.dumps(value,ensure_ascii=False,allow_nan=False,indent=2))
    def rows(i,name,values,fields=()):
        if not values and not fields:return
        fields=fields or list(dict.fromkeys(k for r in values for k in r))
        columns[name]=fields;counts[name]=len(values)
        with new(i,name+'.csv').open('w',encoding='utf8',newline='') as f:
            w=csv.DictWriter(f,fieldnames=fields,lineterminator='\n');w.writeheader();w.writerows(values)
    import court23
    court23.attach(tr)
    a=analyse(tr.frames,tr.blocks,t,tr.markers)
    s=stats(f['duration_us'] for f in tr.frames if f['valid'] and f['phase']=='jeu')
    import court23
    s.update({k:c[k] for k in ('mode','api','series','replay')},partial=c['fin']!='duree' or bool(tr.lost['blocs_invalides'] or tr.lost['ruptures']),all_count=len(tr.frames))
    import couverture_gpu,chaine_r2,budget23,r2contrat
    couverture_gpu.enrich(t)
    diag=court23.resume(tr,c,s)
    if c['mode']=='court-b':
        diag['chemin_cpu']=chaine_r2.export(tr,t.get('commandes',[]),rows)
    rows(7,'memoire_incidents',budget23.incidents(tr.frames,tr.blocks,t.get('ram',[]),t.get('gels_moteur',[]),t.get('mipmaps',[])))
    verdict=r2contrat.verdict(tr,c,s,diag)
    if verdict:
        diag['verdict']=verdict
        if not verdict['valide']:
            s['partial']=True
            diag['status']=verdict['texte']
    data(12,'diagnostic_court.json',diag)
    rows(14,'classes_revue',list(court23.groups(tr)))
    rows(5,'segments_et_intervalles',list(court23.graph_rows(tr)))
    summary,panel,report,answers=details(tr,c,s,a,asset)
    if c.get('simulation'):
        title='SYNTHÉTIQUE / '+title
        report='# SYNTHÉTIQUE · hors jeu\n\n'+report
        summary='SYNTHÉTIQUE · hors jeu\n'+summary
    if verdict:
        title=verdict['texte'].split(' · ')[0]+'  /  '+title
        summary=verdict['texte']+'\n'+summary
        report='# '+verdict['texte']+'\n\n'+report
    import couverture_incidents
    inc,couv,note_inc=couverture_incidents.analyse(tr.frames,tr.blocks,t.get('gels_moteur',[]))
    rows(11,'incidents_detail',inc)
    rows(11,'couverture_incidents',couv)
    rows(5,'controle_perimetres',couverture_incidents.perimetres(t.get('gpu_queues',[]),t.get('gpu_temps_non_attribues',[])))
    report+=note_inc+couverture_gpu.describe(t)
    c.update(created=created.isoformat(timespec='seconds'),version='PC43 / C23 1.11.3',options_observees=tr.options)
    rows(3,'frames',tr.frames,list(dict.fromkeys(k for r in tr.frames for k in r)) or ['frame_id','block_id','timestamp_us','duration_us','phase','valid'])
    rows(3,'chronologie',tr.blocks,list(dict.fromkeys(k for r in tr.blocks for k in r)) or ['block_id','phase','valid'])
    rows(3,'phases_session',[dict(phase=k,**stats(r['duration_us'] for r in tr.frames if r['phase']==k and r['valid'])) for k in sorted({r['phase'] for r in tr.frames})])
    rows(3,'images_lentes',[r for r in tr.frames if r['duration_us']>50000])
    rows(3,'images_generees',[dict(block_id=b['block_id'],end_us=b['end_us'],generated=b['extra'],frames=b['frames'],intervals=b['count']) for b in tr.blocks if b.get('extra')])
    for name in ('vram','copies','resolutions'):
        keys={'vram':'local_used local_budget shared_used shared_budget dxgi_age_us','copies':'copy_bytes copy_us back_bytes back_us','resolutions':'image_w image_h output_w output_h'}[name]
        rows(10 if name=='resolutions' else 7,name,[{k:r.get(k) for k in ('block_id end_us '+keys).split()} for r in tr.blocks])
    rows(10,'marqueurs_visuels',tr.markers)
    if hasattr(tr,'chain_spool'):
        stream=tr.chain_spool
        if tr.chain_count:
            stream.flush();stream.seek(0)
            columns['cpu_chaine']=next(csv.reader(stream));counts['cpu_chaine']=tr.chain_count;stream.seek(0)
            with new(4,'cpu_chaine.csv').open('w',encoding='utf8',newline='') as out:shutil.copyfileobj(stream,out)
        stream.close()
    for k,v in t.items():
        if not v:continue
        need(re.fullmatch('[a-z0-9_]+',k),k)
        if k=='cpu_par_fil' and hasattr(tr,'thread_spool'):
            stream=tr.thread_spool;stream.flush();stream.seek(0)
            columns[k]=next(csv.reader(stream));counts[k]=tr.thread_count;stream.seek(0)
            with new(4,k+'.csv').open('w',encoding='utf8',newline='') as out:shutil.copyfileobj(stream,out)
            stream.close()
        else:rows(table_dir(k),k,v)
    for k,v in a.items():
        rows(14 if k in ('comparaisons','temoins') else 11,dict(persistants='blocages_persistants',temporaires='blocages_temporaires',comparaisons='comparaisons_charges').get(k,k),v)
    scope=dict(coverage)
    if c['mode']=='court-b':
        scope.update(gpu_avant_classement='Totaux et contrôle en ticks, marques globales et coupures par file',cpu_chaine='Événements de tâches, passage B uniquement',gpu_familles='Familles avant classement',gpu_familles_controle='Concordance des ticks par file')
    observed={k:counts.get(k,0) for k in scope}
    rows(18,'COUVERTURE_CAPTEURS',[dict(sensor=k,rows=n,status='relevé' if n else 'Non mesuré',source_ou_condition=scope[k]) for k,n in observed.items()])
    lost=dict(tr.lost)
    for m in tr.modules:
        bad=getattr(m,'rejected',0)
        if bad:lost[type(m).__name__]=sum(bad.values()) if hasattr(bad,'values') else int(bad)
    rows(18,'EVENEMENTS_PERDUS',[dict(type=k,count=v) for k,v in lost.items() if v] or [dict(type='anomalies_de_lecture_detectees',count=0)])
    data(1,'configuration.json',c);data(12,'resume.json',s)
    write(12,'RAPPORT_COMPLET.md',report);write(12,'RAPPORT.html',page(report))
    write(0,'RESUME_EXECUTIF.md',summary)
    write(0,'README.md',intro+'\n\n'+summary+'\n\n'+str(created.isoformat(timespec='seconds'))+'\n\n'+'\n'.join('- '+d for d in dirs))
    for name,ids in {'CPU':[3,17,18,19],'GPU':[2,4,5,10,11,26],'TRADUCTION':[6,7,8,9],'MEMOIRE':[12,14,15,16],'STREAMING':[13,25],'IMAGE_LATENCE':[22,23,24,27],'CHEMIN_CRITIQUE':[1,20,21,28,29,30]}.items():
        write(12,'ANALYSE_'+name+'.md','# '+name.replace('_',' ')+'\n\n'+'\n\n'.join(f'Question {i} — '+answers[i-1] for i in ids)+'\n\nVoir le rapport complet pour le périmètre et les groupes justificatifs.')
    for src,name in [('GUIDE_CPU.md','FILS'),('GPU.md','GPU'),('CARTOGRAPHIE_TRADUCTION.md','TRADUCTION'),('CARTOGRAPHIE_MEMOIRE.md','MEMOIRE')]:
        write(2,'CARTOGRAPHIE_'+name+'.md',asset(src))
    write(2,'ARCHITECTURE_ACTUELLE.md',arch);write(2,'schemas_architecture.mmd',graph)
    write(15,'BLOCAGES.md',asset('BLOCAGES.md'))
    write(15,'METHODE.md',method)
    write(15,'CAPTEURS_INDISPONIBLES.md','# Manques et conditions d’observation\n\n'+'\n'.join('- '+k+' — '+scope[k] for k,n in observed.items() if not n)+'\n\n'+limits)
    write(15,'DICTIONNAIRE_DES_DONNEES.md',dico+'\n\n'+'\n\n'.join('## '+name+'\n\n'+' · '.join(k+' ('+unit(k)+')' for k in fields) for name,fields in columns.items()))
    write(15,'COUT_TRACKER.md',bench);write(15,'banc.json',asset('banc.json'));write(15,'banc-direct.json',asset('banc-direct.json'))
    for name in ('recalcul.py','verification.py'):write(16,name,asset(name))
    write(16,'instructions.md','Extraire le ZIP puis exécuter python -B verification.py dans 16_RECALCUL, puis python -B recalcul.py. Python 3.10+ standard. Aucun droit spécial, réseau, jeu ou module externe.')
    write(17,'EVOLUTION_HNH.md',asset('historique.md'));write(17,'paires_reference.csv',asset('paires_reference.csv'))
    data_for_graph=dict(frames={k:[r.get(k) for r in tr.frames] for k in ('frame_id','block_id','timestamp_us','duration_us','phase','valid')},
        blocks=tr.blocks,tables={k:v for k,v in t.items() if k not in ('routes_buffers','copies_directes','attentes_maj','transferts_directs','cpu_chaine','commandes','decompression')},
        markers=tr.markers,summary=s,**a)
    template=asset('dashboard23.html')
    need(template.count('__HNH_DATA__')==1,'template')
    write(13,'DASHBOARD.html',template.replace('__HNH_DATA__',dumps(data_for_graph)))
    for section in ('CPU','GPU','MEMOIRE','STREAMING','TRADUCTION','LATENCE','INCIDENTS','COMPARAISONS'):
        write(13,section+'.html','<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0;url=DASHBOARD.html#'+section+'"><a href="DASHBOARD.html#'+section+'">'+section+'</a>')
    write(18,'VALIDATION_EXPORT.md',privacy)
    verified=check(root)
    write(16,'resultats_verification.txt',f'{verified} intervalles relus. Identifiants, sommes des blocs valides et recalcul du bilan conformes.')
    def rel(p):return p.relative_to(root).as_posix()
    rows(18,'MANIFEST',[dict(path=rel(p),bytes=p.stat().st_size,sha256=digest(p),source='C23, compteurs filtrés ou calculs' if p.suffix=='.csv' else 'C23, ressource ou document généré',anonymisation='liste positive') for p in used])
    write(18,'SHA256SUMS.txt','\n'.join(digest(p)+'  '+rel(p) for p in used))
    need(set(root.rglob('*'))==set(used)|{root/d for d in dirs},'élément imprévu')
    for p in used:validate(p)
    name='HNH-C23-AUDIT-COMPLET-'+created.strftime('%Y-%m-%d-%H%M')+'.zip'
    if c['mode'] in court23.SHORT:
        name=name.replace('AUDIT-','AUDIT-'+c['mode'].upper()+'-')
    if s['partial']:name=name.replace('COMPLET','PARTIEL')
    dest=where/name;temp=dest.with_suffix('.tmp')
    with zipfile.ZipFile(temp,'x',zipfile.ZIP_DEFLATED,compresslevel=5) as z:
        for p in used:z.write(p,rel(p))
    with zipfile.ZipFile(temp) as z:
        need(z.namelist()==list(map(rel,used)) and z.testzip() is None,'ZIP')
        for p in used:
            with z.open(rel(p)) as f:need(hashlib.file_digest(f,'sha256').hexdigest()==digest(p),'ZIP empreinte')
    root.rename(where/'audit');temp.rename(dest)
    if verdict:(where/'resultat-r2.txt').write_text(verdict['texte'],encoding='utf8')
    for key,value in [('titre.txt',title),('resume.txt',summary),('comparaison.txt',panel),(name+'.sha256',digest(dest)+'  '+name),('termine',str(len(used)))]:
        (where/key).write_text(value,encoding='utf8')
    return dest
private=re.compile(r'(?i)(?:[A-Z]:[\\/](?:Users|HNH|Program|Windows|GTA)|\\\\[^\\ ]+\\|-----BEGIN [\w ]*PRIVATE KEY|github_pat_|ghp_\w{20}|Bearer [\w.-]+|(?:password|token|secret|api_key)\s*[:=]\s*["\w]|[\w.+-]+@[\w-]+\.[\w.-]+|(?:\b\d{1,3}\.){3}\d{1,3}\b|(?:[A-F0-9]{2}:){5}[A-F0-9]{2})')
def validate(p):
    need(p.is_file() and not p.is_symlink() and p.stat().st_size>0,'type')
    user=os.environ.get('USERNAME','').lower()
    with p.open(encoding='utf8',newline='') as f:
        while part:=f.read(262144):
            need('\0' not in part and (len(user)<4 or user not in part.lower()),p.name+' identité')
            if p.suffix=='.html':need(not re.search(r'(?i)(https?://|<iframe|<script\s+src|fetch\(|xmlhttprequest|websocket)',part),p.name+' réseau')
            if p.suffix not in ('.csv','.html'):
                need(not private.search(part),p.name+' motif privé')
            else:
                need(not re.search(r'(?i)(?:[A-Z]:[\\/](?:users|windows|hnh|program)|-----BEGIN|github_pat_|(?:\b\d{1,3}\.){3}\d{1,3}\b|@[\w-]+\.[a-z]{2,})',part),p.name+' données privées')
    if p.suffix=='.json':json.loads(p.read_text(encoding='utf8'))
    if p.suffix=='.csv':
        with p.open(encoding='utf8',newline='') as f:
            r=csv.reader(f,strict=True);h=next(r);need(len(h)==len(set(h)),p.name+' entête')
            for row in r:need(len(h)==len(row) and not any(x.startswith(('=','+','@')) for x in row),p.name+' csv')
from notes23 import intro,arch,graph,method,limits,bench,privacy,dico