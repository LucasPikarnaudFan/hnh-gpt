import re,datetime as dt,statistics,collections,math
from collections import defaultdict
def epoch(line):
    if len(line)<20 or line[4]!='-' or 'T' not in line[:12]:return
    try:
        d=dt.datetime.fromisoformat(line.split(' ',1)[0])-dt.datetime(1970,1,1,tzinfo=dt.timezone.utc)
        return (d.days*86400+d.seconds)*1000000+d.microseconds
    except (ValueError,TypeError):return
def numbers(line,fields):
    return {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)\b',line) if k in fields.split()}
def mean(rows,k):
    vals=[r[k] for r in rows if isinstance(r.get(k),(float,int)) and math.isfinite(r[k])]
    return statistics.fmean(vals) if vals else None
def marker(t,name):return dict(timestamp_us=t,category=name)
class Trace:
    def __init__(self,origin=None,modules=()):
        self.frames=[];self.blocks=[];self.tables=defaultdict(list);self.modules=modules
        self.origin=origin;self.last=0;self.block=None;self.pso={};self.expect=0
        self.seen=False;self.lost=collections.Counter();self.play=0;self.options={}
        self.markers=[];self.detail_until=0;self.normal={};self.slow=0
    def add(self,rows):
        for k,v in (rows or {}).items():
            if v:self.tables[k.split('/')[-1].removesuffix('.csv')].extend(v)
    def feed(self,line):
        if getattr(self,'r2mode',None)=='court-a' and ('hnh c23 families v1 ' in line or 'hnh c23 chain v=' in line):self.r2foreign=True
        if line.startswith('settings '):
            for k,v in re.findall(r'(\w+)=([a-z0-9.]+)(?=[,\s]|$)',line):
                if k in 'upscaler upscaler_mode display_mode frame_rate hdr frame_generation frame_generator reflex upscaler_sharpening ray_reconstruction vsync'.split() and re.fullmatch(r'off|on|borderless|fullscreen|windowed|dlss|fsr|xess|quality|dlaa|performance|balanced|auto|ultraperformance|[0-9.]{1,6}',v): self.options[k]=v
        if 'frame generation off at the start' in line:self.options['fg_depart']='off'
        t=epoch(line)
        if t==None:return
        if self.origin==None:self.origin=t
        t-=self.origin;self.last=t
        # Les paquets de tâches arrivent en rafales. Ne les soumettre qu'au décodeur de chaîne.
        if len(self.modules)==5 and 'hnh c23 chain v=' in line:
            try:self.add(self.modules[-1].feed(line,t))
            except Exception:self.lost['CpuSonde']+=1
            return
        for mod in self.modules:
            try:self.add(mod.feed(line,t))
            except Exception:self.lost[type(mod).__name__]+=1
        try:self._feed(line,t)
        except (ValueError,KeyError,IndexError,AttributeError,OverflowError,TypeError):self.lost['ligne_incomplete']+=1
    def _feed(self,line,t):
        if 'swap_chain_size=[' in line:
            m=re.search(r'swap_chain_size=\[(\d+),\s*(\d+)\]',line)
            if m:self.tables['surfaces'].append(dict(timestamp_us=t,surface_w=int(m[1]),surface_h=int(m[2]),filter_down=1 if 'filtered down' in line else None,**numbers(line,'frame width height format')))
        if 'Reflex:' in line and (r:=re.search(r'mode=(OnPlusBoost|On|Off)\b',line)):
            self.tables['reflex'].append(dict(timestamp_us=t,mode=r[1]))
        if 'vsync_requested=' in line:self.options['vsync_requested']=int('vsync_requested=true' in line)
        if 'hnh native PC policy pc43=' in line:
            self.options.update(numbers(line,'pc43'))
        if 'max_render=' in line:
            v=re.search(r'max_render=(\d+)x(\d+) max_upscale=(\d+)x(\d+)',line)
            if v:self.tables['reconstruction'].append(dict(timestamp_us=t,**dict(zip(('max_render_w','max_render_h','max_upscale_w','max_upscale_h'),map(int,v.groups())))))
        if 'hnh gpt196 load hints=' in line:
            w=numbers(line,'hints hot late waits us max_us')
            self.pso.update(pso_us=w['us'],pso_n=w['waits'],pso_long=w['max_us'])
            self.tables['attentes_pipelines'].append(dict(timestamp_us=t,**w))
        elif 'hnh gpt194 omissions sites=' in line:
            sites=list(map(int,re.search(r'sites=\[([\d, ]+)\]',line)[1].split(',')))
            self.pso['mesh']=sites[4]
            self.tables['omissions'].append(dict(timestamp_us=t,**{'site_'+str(i):n for i,n in enumerate(sites)}))
        elif 'hitch: frame interval' in line:
            self.tables['gels_moteur'].append(dict(timestamp_us=t,**{k:float(v) for k,v in re.findall(r'\b([a-z_]+)=([\d.]+)',line) if k in 'title_layer_ms title_thin_ms title_take_ms title_prep_ms title_drain_ms title_present_ms title_fence_ms title_submits dt_ms present_ms dlssfg_ms prep_ms pre_prep_ms gpu_wait_ms thin_wait_ms reflex_ms frame_wait_ms heapfeed_ms pso_wait_ms copies_ms copies_mb copyback_ms copyback_mb draws making'.split()}))
        elif ' ERROR ' in line or 'device removed' in line.lower():
            self.tables['erreurs'].append(dict(timestamp_us=t,device_removed=int('device removed' in line.lower())))
        elif 'hnh pc frames=' in line:
            if self.block:self.commit()
            b=numbers(line,'frames elapsed_us image_w image_h output_w output_h gpu_wait_us copy_us copy_bytes back_us back_bytes dxgi_age_us local_budget local_used shared_budget shared_used')
            b.update(self.pso);self.pso={}
            b.update(block_id=len(self.blocks)+1,start_us=t-b['elapsed_us'],end_us=t,valid=0)
            self.block=b
        elif (b:=self.block) is not None:
            if 'hnh window frames=' in line:
                w=numbers(line,'frames draws prep_us dropped')
                if w.pop('frames')==b['frames']:b.update(w)
            elif 'hnh gpt191 intervals' in line:
                a,n,e,vals=re.search(r'first=(\d+) count=(\d+) extra=(\d+) us=([0-9,]+)',line).groups()
                b.update(first=int(a),count=int(n),extra=int(e),dt=list(map(int,vals.split(','))))
            elif 'times between presents over' in line:
                fields=re.search(r'over (\d+) frames:.*?total interval (\d+) us; gpt_extra=(\d+)',line)
                b['valid']=int([b['count'],sum(b['dt']),b['extra']]==list(map(int,fields.groups())) and b['frames'] in (b['count'],b['count']+int(b['first']==0)) and b['count']==len(b['dt']) and min(b['dt'])>0 and 'draws' in b)
            elif 'deux etages (HNH,' in line:
                for k in ('drain_present','host_present','thin_wait','fence_wait','prepare','held'):
                    v=re.search(r'\b'+k+r'=([0-9.]+)',line)
                    if v:b[k+'_ms']=float(v[1])
            elif 'submit ahead (LARP_SUBMIT_AHEAD)' in line:
                q=re.search(r'larp-submit-ahead ([0-9.]+) ms running them, begun ([0-9.]+) ms',line)
                if q:b['submit_ms'],b['lag_ms']=map(float,q.groups())
            elif ' fps,' in line and 'draws/frame' in line:self.commit()
    def commit(self):
        b=self.block;self.block=None
        if not b:return
        vals=b.pop('dt',[]);t=b['end_us'];n=len(vals)
        if b.get('first',0)!=self.expect:
            self.lost['ruptures']+=1
            if b['first']<self.expect:b['valid']=0
            else:self.lost['intervalles_absents']+=b['first']-self.expect
        if n:self.expect=max(self.expect,b['first']+n)
        if not b['valid']: self.lost['blocs_invalides']+=1
        def window(key):
            rows=[]
            for r in reversed(self.tables.get(key,())):
                stamp=r.get('timestamp_us')
                if stamp is None:continue
                if stamp<=b['start_us']:break
                if stamp<=t:rows.append(r)
            return rows
        for key,fields in [('focus','foreground'),('gpu_global','util_gpu_pct power_mW clock_MHz temp_C vram_board_B'),('gpu_moteurs','hnh_3d_pct hnh_copy_pct hnh_compute_pct'),('ram','working_B private_B available_B'),('cpu_global','top_thread_pct process_cores system_pct')]:
            rows=window(key)
            for k in fields.split():
                v=mean(rows,k)
                if v!=None:b[k]=v
        b['draws_per_frame']=load=b.get('draws',0)/max(b['frames'],1)
        if not b['valid']:ph='inconnu'
        elif load<=1000:ph='chargement' if self.seen else 'demarrage'
        elif b.get('foreground')==None:ph='inconnu'
        elif b['foreground']<1:ph='hors_focus'
        elif b.get('extra'):ph='jeu_fg';self.seen=True
        else:ph='jeu';self.seen=True
        if getattr(self,'short',False):
            from court23 import phase
            ph=phase(self,b,ph,t-sum(vals))
        b['phase']=ph;b['dense']=int(load>=8000);b['total_us']=total=sum(vals)
        b['fps']=n*1e6/total if total else None
        self.blocks.append(b);pos=t-total
        for j,d in enumerate(vals):
            pos+=d
            self.frames.append(dict(frame_id=len(self.frames)+1,block_id=b['block_id'],timestamp_us=pos,duration_us=d,phase=ph,extra=0 if b.get('extra')==0 else None,draws_per_frame=load,valid=b['valid'],source_id=b['first']+j))
        if ph!='jeu':return
        self.play+=total;self.slow+=sum(v>50000 for v in vals)
        fps=b['fps'];band=next((x for x in (60,55,45,38,30,0) if fps>=x),0)
        reasons=[]
        if t-self.normal.get(band,-120000000)>=120000000:reasons.append('reference_'+str(band));self.normal[band]=t
        if fps<35 or (fps<45 and total>=3000000):reasons.append('cadence')
        if max(vals)>50000:reasons.append('pointe')
        if b.get('dropped') or b.get('mesh'):reasons.append('omission')
        if b.get('pso_long',0)>4000:reasons.append('pipeline')
        if b.get('local_used',0)>.93*b.get('local_budget',1) or b.get('available_B',2**33)<2**31:reasons.append('memoire')
        if b.get('gpu_wait_us',0)>n*2000 or b.get('thin_wait_ms',0)>3:reasons.append('attente')
        if len(self.blocks)>1:
            prev=self.blocks[-2]
            for k in ('submit_ms','gpu_wait_us','prep_us','util_gpu_pct'):
                if b.get(k,0)>1.5*prev.get(k,0)>0:reasons.append(k)
        if reasons:
            self.detail_until=t+5000000
            self.tables['declenchements'].append(dict(timestamp_us=t,causes='|'.join(reasons)))
    def finish(self):
        if self.block:self.commit()
        for mod in self.modules:
            try:self.add(mod.finish())
            except Exception:self.lost[type(mod).__name__]+=1