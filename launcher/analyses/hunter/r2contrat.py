"""Validation de l'intention et de la capture. Pas d'armement avant preuve de vie."""
import hashlib,re
from pathlib import Path
VERSION='1.11.3'
SHORT=('court-a','court-b')
FMT=r'(?:(?:leger|complet|profond) (?:300|600|900|1800|3600) (?:0|11[2-9]|12[0-2])|court-[ab] 75 117) [XS] (?:dx12|vulkan)'
def fingerprint(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest().upper()
def check(path,mode,seconds,key,series,api,trace,gate):
    request=f'{mode} {seconds} {key} {series} {api}'
    def get(file):return (path/file).read_text('ascii').strip()
    if not re.fullmatch(FMT,request):raise ValueError('Commande non reconnue')
    if get('selection-r2.txt')!=request or get('traitement.txt')!=request:raise ValueError('Sélection, mode ou durée différents')
    short=mode in SHORT
    b=mode=='court-b'
    modules={type(m).__name__ for m in trace.modules}
    required={'GpuFamilles','CpuSonde'}
    if ((required & modules)!=(required if b else set()) or bool(gate and gate.handle)!=b or
        bool(getattr(trace,'short',False))!=short):
        raise ValueError('Collecteur ou porte de sondage non conforme')
    if 'frame_generation=off' not in get('demandes_image.txt').split():raise ValueError('Génération non confirmée')
    if short:
        engine=get('moteur-r2.txt').split()
        if len(engine)!=3 or engine[1:]!=[mode,series] or not re.fullmatch('[A-F0-9]{64}',engine[0]):raise ValueError('Moteur R2 non confirmé')
    engine='PC43-R2-1112' if short else 'PC43'
    receipt='|'.join([request,VERSION,engine,str(int(b)),fingerprint(path/'hunter.pyz')])
    if get('attente-r2.txt')!=receipt:raise ValueError('Versions du lanceur et du collecteur incompatibles')
    trace.r2mode=mode
    trace.r2allow=False
    trace.r2armed=False
    return receipt,dict(selection=request,commande=request,accuse=request,lanceur=VERSION,collecteur=VERSION,moteur=engine,
                        serie=series,api=api,sonde_configuree=b,porte_creee=b,duree_s=seconds,touche=key)
def ready(tr,active,keys):
    b=tr.blocks[-1] if tr.blocks else {}
    return bool(active and 0 in keys.active and getattr(tr,'r2mode',None) in SHORT
                and tr.options.get('pc43') is not None and b.get('valid')==1 and b.get('extra')==0
                and b.get('foreground')==1 and b.get('draws_per_frame',0)>1000 and not getattr(tr,'r2foreign',False))
def message(tr,active,keys):
    if getattr(tr,'r2foreign',False):return 'Sondes inattendues • capture invalide'
    if not active:return 'Remets le jeu au premier plan'
    if 0 not in keys.active:return 'F6 indisponible • libère la touche pour mesurer'
    if not tr.r2allow:return 'Attente du premier bloc de jeu complet sans génération'
    return ('Témoin A · prêt · 75 s' if tr.r2mode=='court-a' else 'Sonde B · prête · 75 s')+'  •  F6 au départ'
def verdict(tr,c,s,diag):
    mode=c['mode']
    if mode not in SHORT:return {}
    b=mode=='court-b';reasons=[]
    def expect(ok,msg):
        if not ok:reasons.append(msg)
    r=c.get('contrat_r2',{})
    exp=f"{mode} 75 117 {c['series']} {c['api']}"
    expect(r.get('selection')==r.get('commande')==r.get('accuse')==exp and r.get('moteur')=='PC43-R2-1112' and
        r.get('lanceur')==r.get('collecteur')==VERSION and r.get('sonde_configuree')==b and r.get('porte_creee')==b,'contrat différent')
    expect(c.get('target_s')==75 and c.get('fin')=='duree' and not c.get('replay') and not s['partial'],'arrêt anticipé ou relecture')
    expect(getattr(tr,'r2armed',False) and diag.get('armed_us')!=None,'départ F6 absent')
    expect(c.get('options_demandees',{}).get('frame_generation')=='off' and not diag['extra_total'],'génération ou réglage inconnu')
    games=[x for x in tr.blocks if x['phase']=='jeu']
    total=sum(x.get('total_us',0) for x in games)
    expect(games and total>=75000000 and total-games[-1]['total_us']<75000000 and abs(total-s['seconds']*1e6)<1 and
      all(x['valid'] and x.get('foreground')==1 and x.get('extra')==0 and x.get('draws_per_frame',0)>1000 and
          x.get('start_us',-1)>=(diag.get('armed_us') if diag.get('armed_us')!=None else 1<<62) for x in games),'75 s utiles non vérifiées')
    expect(diag['submission_blocks']==diag['worker_blocks']==diag['presenter_blocks']==len(games) and len(games)>0,'blocs CPU manquants')
    expect(diag['trace_anomalies']==0 and diag.get('graphics_reports',0)>0,'données perdues ou compteurs graphiques absents')
    if b:
        expect(diag['gpu_control_valid'],'familles GPU non vérifiées')
        cpu=diag.get('chemin_cpu',{})
        expect(diag['chain_events']>0 and not diag.get('chain_truncated') and cpu.get('statut')=='mesuré' and
          cpu.get('listes',0)>0 and cpu.get('chemins_hote',0)>0 and cpu.get('anomalies')==0,'chaîne CPU absente, incohérente ou tronquée')
    else:
        expect(not getattr(tr,'r2foreign',False) and not diag['chain_events'] and not tr.tables.get('gpu_familles'),'sondes inattendues')
    name=('B' if b else 'A')+(' incomplet' if reasons else ' valide')
    return dict(valide=not reasons,profil=mode,motifs=reasons,texte=name+(' · '+', '.join(reasons) if reasons else ''))