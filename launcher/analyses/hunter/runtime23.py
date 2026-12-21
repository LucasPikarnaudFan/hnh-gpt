import sys,os,time,ctypes as c,ctypes.wintypes as wt,json,math,shutil,csv,statistics,re,platform,collections
from pathlib import Path
import cpu23,gpu23,memory23,translation23,court23
from trace23 import Trace,epoch,marker
u=c.WinDLL('user32',use_last_error=True);kernel=c.WinDLL('kernel32')
u.GetForegroundWindow.restype=wt.HWND
u.GetWindowThreadProcessId.argtypes=[wt.HWND,c.POINTER(wt.DWORD)]
kernel.OpenProcess.restype=wt.HANDLE;kernel.CloseHandle.argtypes=[wt.HANDLE]
kernel.WaitForSingleObject.argtypes=[wt.HANDLE,wt.DWORD]
def front(pid):
    x=wt.DWORD();u.GetWindowThreadProcessId(u.GetForegroundWindow(),c.byref(x));return int(x.value==pid)
def atom(p,value):
    q=p.with_suffix(p.suffix+'.tmp')
    q.write_text(value,encoding='utf8')
    for _ in range(10):
        try:q.replace(p);return
        except PermissionError:time.sleep(.02)
    raise PermissionError
def hardware():
    d={'system':platform.release(),'build':sys.getwindowsversion().build,'python':platform.python_version()}
    for key,mod in [('cpu',cpu23),('gpu',gpu23),('ram',memory23)]:
        try:d[key]=mod.config()
        except Exception:d[key]={}
    return d
def clock():return time.perf_counter_ns()//1000
def now():return time.time_ns()//1000
labels=['Saccade','Flou','Point noir','Texture manquante','Scintillement','Caméra saccadée','Commande en retard','Autre']
class Keys:
    def __init__(self,key):
        self.active=set();self.key=key
    def read(self,t,on,trace):
        if on and self.key and not self.active:
            for i,mod in enumerate([0,2,4,1,6,3,5,7]):
                if u.RegisterHotKey(None,3000+i,0x4000|mod,self.key):self.active.add(i)
            if len(self.active)<8:trace.lost['raccourcis_indisponibles']=8-len(self.active)
        elif on and self.key and getattr(trace,'short',False) and 0 not in self.active and t>=getattr(self,'retry_main',0):
            self.retry_main=t+1000000
            if u.RegisterHotKey(None,3000,0x4000,self.key):self.active.add(0)
        elif not on:self.close()
        msg=wt.MSG()
        while u.PeekMessageW(c.byref(msg),None,0x312,0x312,1):
            if on and msg.wParam-3000 in self.active:
                if msg.wParam==3000 and getattr(trace,'short',False) and trace.start_short is None:
                    if getattr(trace,'r2allow',False) and court23.arm(trace,t):trace.r2armed=True
                    continue
                trace.markers.append(marker(t,labels[msg.wParam-3000]));trace.detail_until=t+5000000
    def close(self):
        for i in self.active:u.UnregisterHotKey(None,3000+i)
        self.active.clear()
class Reader:
    def __init__(self,path):
        self.path=path;self.offset=0;self.left=b'';self.retry=0
    def poll(self,trace):
        try:
            with self.path.open('rb') as f:
                f.seek(self.offset);data=f.read(4<<20)
                if b'\x00' in data:
                    # Une extension de fichier peut précéder le dernier octet réellement écrit.
                    if self.retry<3:
                        self.retry+=1
                        return 1
                    trace.lost['octets_nuls']+=data.count(b'\x00')
                self.retry=0;self.offset=f.tell()
        except (FileNotFoundError,PermissionError):return 0
        lines=(self.left+data).split(b'\n');self.left=lines.pop()
        if len(self.left)>1048576:self.left=b'';trace.lost['ligne_trop_longue']+=1
        for line in lines:trace.feed(line.decode('utf8','replace').rstrip('\r'))
        return len(data)
def probe(path,series=None,api=None):
    p=os.getpid();h=hardware();mods=[cpu23.Cpu(),gpu23.Gpu(),memory23.Memory()];seen=set()
    mods[-1].prepare()
    times=[];start=clock();cpu=time.process_time()
    try:
        for i in range(5):
            before=clock()
            for mod in mods:
                for key,rows in mod.sample(p,clock()-start,not isinstance(mod,gpu23.Gpu)).items():
                    if rows:seen.add(key)
            times.append(clock()-before)
            if i<4:time.sleep(.27)
    finally:
        for mod in mods:mod.close()
    h.update(sample_us=int(statistics.median(times)),cpu_us=round((time.process_time()-cpu)*1e6),tables=sorted(seen),free_B=shutil.disk_usage(path).free)
    import budget23
    try:h['budget']=budget23.probe(path,series,api)
    except Exception:h['budget']=dict(status='indisponible',message='Budget local non mesuré')
    if h['budget'].get('flags'):atom(path/'alerte-budget.txt',h['budget']['message'])
    atom(path/'probe.json',json.dumps(h))
    status='  ·  '.join(name+(' OK' if k in seen else ' N/D') for k,name in [('cpu_par_fil','Fils'),('cpu_par_coeur','Cœurs'),('ram','RAM'),('stockage','E/S'),('gpu_global','GPU'),('gpu_moteurs','Moteurs Windows')])
    models=[h.get('cpu',{}).get('model'),h.get('gpu',{}).get('gpu_model'),h.get('gpu',{}).get('driver')]
    status='   /   '.join(str(v) for v in models if v)+'\n'+status
    atom(path/'probe.txt',status+'\n'+f"Appel médian {h['sample_us']/1000:.2f} ms sur le collecteur   •   {h['free_B']/2**30:.1f} Gio libres   •   Surcoût en jeu inconnu"+'\n'+h['budget']['message'])
    return 0 if {'cpu_global','ram'}<=seen else 3
def create(mode,origin=None):
    mem=memory23.Memory()
    mods=[translation23.Translation(),gpu23.GpuLog(),mem]
    if mode=='court-b':
        from gpu_familles import GpuFamilles
        from decode_chain import CpuSonde
        mods.extend([GpuFamilles(),CpuSonde()])
    trace=Trace(origin,mods)
    return trace,mem
def capture(path,mode,seconds,key,series,api):
    config=hardware()
    config.update(mode=mode,series=series,api=api,target_s=seconds,replay=False)
    trace,mem=create(mode)
    court23.configure(trace,mode,seconds)
    if mode in court23.SHORT and key!=117:raise ValueError('F6 obligatoire pour les passages courts')
    requested=path/'demandes_image.txt'
    if requested.is_file():
        temp=Trace()
        temp.feed('settings '+requested.read_text(encoding='ascii')[:512])
        config['options_demandees']=temp.options
    mods=[cpu23.Cpu(),gpu23.Gpu(),mem]
    mem.prepare()
    import tempfile,porte23
    gate=porte23.Gate(path.name) if mode=='court-b' else None
    if gate:porte23.spool(trace)
    trace.thread_spool=tempfile.TemporaryFile(mode='w+',encoding='utf8',newline='')
    writer=csv.DictWriter(trace.thread_spool,fieldnames=cpu23.SCHEMAS['cpu_par_fil'],lineterminator='\n')
    writer.writeheader();trace.thread_count=0
    keys=Keys(key)
    for x in ('screen','policy','dimm'):
        f=path/(x+'.txt')
        if f.exists():config[x]=[int(i) if i.isdigit() else None for i in f.read_text(encoding='ascii').split(',')]
    atom(path/'collector',str(os.getpid()))
    import r2contrat
    atom(path/'recu-r2.txt',f'{mode} {seconds} {key} {series} {api}')
    receipt,config['contrat_r2']=r2contrat.check(path,mode,seconds,key,series,api,trace,gate)
    atom(path/'ready',receipt)
    for _ in range(900):
        if (path/'pid').exists():break
        if (path/'stop').exists():return
        time.sleep(.1)
    else:raise TimeoutError()
    pid=int((path/'pid').read_text(encoding='ascii').strip())
    trace.origin=now();start=clock();handle=kernel.OpenProcess(0x100000,False,pid)
    readers=[Reader(path/'play.log.err'),Reader(path/'play.log')]
    begin=time.process_time();sample=refresh=0;was=0;last=0;neg=0
    ring=collections.deque(maxlen=32);detailed=0
    try:
        while True:
            t=clock()-start
            active=front(pid)
            if mode in court23.SHORT and not active:trace.r2allow=False
            keys.read(t,active,trace)
            if gate:
                if active and trace.start_short!=None and trace.play<seconds*1000000:gate.send()
                else:gate.pause()
            if t>=sample:
                delta=now()-trace.origin-t
                trace.tables['focus'].append(dict(timestamp_us=t,foreground=active,clock_delta_us=delta))
                detail=mode=='profond' or (mode=='complet' and trace.detail_until>=t and detailed<seconds*500000)
                interval=350000 if detail else 1000000 if mode=='leger' else 650000
                if detail:detailed+=interval
                cpu=time.process_time();before=clock();extended=False
                for mod in mods:
                    try:
                        extended=(mode=='profond' and t-last>=2000000) or (mode=='complet' and detail and t-last>=10000000)
                        rows=mod.sample(pid,t,extended if isinstance(mod,gpu23.Gpu) else detail and len(trace.tables['cout_tracker'])%12==1)
                        if 'cpu_par_fil' in rows:
                            threads=rows['cpu_par_fil']
                            writer.writerows(threads);trace.thread_count+=len(threads)
                            rows['cpu_par_fil']=sorted(threads,key=lambda r:r.get('cpu_us') or 0,reverse=True)[:4]
                        trace.add(rows)
                    except Exception:trace.lost[type(mod).__name__]+=1
                if extended:last=t
                trace.tables['cout_tracker'].append(dict(timestamp_us=t,detail=int(detail),sample_us=clock()-before,cpu_us=round((time.process_time()-cpu)*1e6),cum_cpu_us=round((time.process_time()-begin)*1e6)))
                sample=t+interval
                ring.append((t,len(trace.tables['cout_tracker'])))
            for rd in readers:rd.poll(trace)
            if gate:porte23.flush(trace)
            if len(trace.blocks)>was:
                was=len(trace.blocks)
                if trace.detail_until>t and ring:
                    trace.tables['tampon'].append(dict(timestamp_us=t,first_sample=next((v for w,v in ring if w>=t-5000000),ring[-1][1]),last_sample=ring[-1][1]))
            if t>=refresh:
                b=trace.blocks[-1] if trace.blocks else {}
                rem=max(0,math.ceil(seconds-trace.play/1e6));fps=b.get('fps')
                info='Mesure du démarrage' if not fps else ('%.1f FPS moteur    +%.1f gén.    %.1f ms    %d pointes >50 ms'%(fps,b.get('extra',0)*1e6/b['total_us'],1000/fps,trace.slow))
                if mode in court23.SHORT and trace.start_short is None:
                    trace.r2allow=r2contrat.ready(trace,active,keys)
                    info=r2contrat.message(trace,active,keys)
                if getattr(trace,'short',False) and trace.start_short is not None:
                    if trace.play==0:info='Repère reçu • en attente du premier bloc complet en jeu'
                    if gate:
                        # Le bilan GPU est consolidé à la clôture du rapport suivant.
                        info+='    B • CPU '+str(trace.chain_count)+' • GPU '+str(len(trace.tables.get('gpu_familles_controle',[]))//2)
                    else:info+='    A • témoin'
                if t>90000000 and mode!='leger' and not trace.tables.get('gpu_queues'):info+='    GPU daté en attente'

                if active and key and len(keys.active-{0})<7:info+='    Repère secondaire indisponible'
                if trace.markers:info+='    Repères '+str(len(trace.markers))
                atom(path/'etat.txt',f"{rem//60:02}:{rem%60:02}    {b.get('phase','initialisation')}    {info}"+('\nEn attente de la première présentation vérifiable' if t>15000000 and not trace.frames else ''))
                refresh=t+1000000
            done=(path/'exit').exists()
            if handle and kernel.WaitForSingleObject(handle,0)==0:neg+=1
            if not handle and not (path/'exit').exists() and t>30000000 and not trace.blocks:neg+=1
            if done or neg>=25 or (path/'stop').exists() or trace.play>=seconds*1000000:
                if done or neg>=25:
                    for rd in readers:
                        while rd.poll(trace):pass
                        if rd.left:trace.lost['fin_incomplete']+=1
                config['fin']='duree' if trace.play>=seconds*1000000 else 'manuel' if (path/'stop').exists() else 'sortie' if done and (path/'exit').read_text()=='0' else 'incident'
                break
            time.sleep(.10)
    finally:
        if gate:gate.close()
        if handle:kernel.CloseHandle(handle)
        keys.close()
        trace.finish()
        if gate:
            porte23.flush(trace)
            if trace.chain_gap:trace.lost['chaine_evenements_ou_paquets']=trace.chain_gap
        for mod in mods:mod.close()
    config.update(wall_us=clock()-start,tracker_cpu_us=round((time.process_time()-begin)*1e6))
    atom(path/'etat.txt','Collecte terminée    •    Vérification et création du rapport')
    from export23 import export
    export(trace,config,path)
def historical(log,folder,mode='complet'):
    with log.open('rb') as f:
        origin=next(v for r in f if (v:=epoch(r.decode('utf8','replace'))) is not None)
    trace,mem=create(mode,origin)
    for file in ('carte','moteurs'):
        if not (folder/(file+'.csv')).exists():continue
        with (folder/(file+'.csv')).open(encoding='utf-8-sig') as f:
            prev=None
            for row in csv.DictReader(f):
                t=int(row['unix_ms'])*1000-origin
                def add(table,keys):
                    record={'timestamp_us':t}
                    for a,b in keys.items():
                        v=row.get(a,'')
                        if re.fullmatch(r'-?\d+(?:\.\d+)?',v):record[b]=int(v) if v.isdigit() else float(v)
                    trace.tables[table].append(record)
                if file=='carte':
                    add('focus',{'foreground':'foreground'})
                    add('gpu_global',{k:k for k in 'util_gpu_pct util_mem_pct clock_MHz mem_MHz power_mW temp_C vram_board_B tx_KBs rx_KBs'.split()})
                    if row['cpu_us'].isdigit():
                        cur=int(row['cpu_us'])
                        if prev and t>prev[0]:trace.tables['cpu_global'].append(dict(timestamp_us=t,process_cores=(cur-prev[1])/(t-prev[0])))
                        prev=t,cur
                else:
                    add('ram',dict(working='working_B',private='private_B',available='available_B',commit_free='commit_free_B'))
                    add('gpu_moteurs',{k:k+'_pct' for k in ('hnh_3d','hnh_copy','hnh_compute','hnh_other','autre_3d')})
    with log.open(encoding='utf8',errors='replace') as f:
        for line in f:trace.feed(line.rstrip())
    trace.finish();mem.close()
    return trace