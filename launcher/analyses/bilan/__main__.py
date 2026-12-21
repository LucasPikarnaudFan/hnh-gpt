"""PC43 R3. Relecture hors du jeu, données locales exclusivement."""
from pathlib import Path
import math,bisect,json,csv,sys,zipfile,collections,statistics,datetime as dt
from trace23 import Trace
from matcher import optimum,stats,bucket
def point(b,ds):
    d=float(b['draws_per_frame'])
    return dict(d=d,dt=sum(ds),ds=ds,des=tuple(int(b[k]) for k in ('image_w','image_h','output_w','output_h'))+(bucket(d),))
def archive(path):
    def get(file):
        with (path/file).open(encoding='utf-8-sig',newline='') as f:yield from csv.DictReader(f)
    frames=collections.defaultdict(list)
    for row in get('frames.csv'):
        frames[int(row['block_id'])].append(int(row['duration_us']))
    out={}
    for b in get('chronologie.csv'):
        if b['phase']!='jeu' or b['valid']!='1' or float(b['foreground'])!=1 or int(b['extra']):continue
        i=int(b['block_id']);ds=frames[i]
        if len(ds)!=int(b['count']) or min(ds)<1 or sum(ds)!=int(b['total_us']):raise ValueError('archive')
        out[i]=point(b,ds)
    return out
def normal(folder):
    trace=Trace()
    with (folder/'signaux.txt').open(encoding='utf-8-sig') as file:
        for line in file:trace.feed(line)
    trace.finish()
    samples=[list(map(int,r.split(','))) for r in (folder/'charge.csv').read_text('utf-8-sig').splitlines() if r]
    times=[x[0] for x in samples]
    if times!=sorted(times):raise ValueError('horloge')
    frames=collections.defaultdict(list)
    for r in trace.frames:frames[r['block_id']].append(r['duration_us'])
    out={};extra=omissions=inc=0;charge=[]
    for b in trace.blocks:
        if not b['valid']:inc+=1;continue
        if b['draws_per_frame']<=1000:continue
        start=trace.origin+b['start_us'];end=trace.origin+b['end_us']
        cur=samples[bisect.bisect_left(times,start):bisect.bisect_right(times,end)]
        stamps=[start]+[x[0] for x in cur]+[end]
        if not cur or min(x[1] for x in cur)!=1 or max(b-a for a,b in zip(stamps,stamps[1:]))>1800000:inc+=1;continue
        extra+=b.get('extra',0);omissions+=b.get('dropped',0)
        out[b['block_id']]=point(b,frames[b['block_id']])
        for x in cur:charge.append((x[2],x[3],b.get('local_used',0)))
    flags=(folder/'profil.txt').read_text('utf-8-sig').strip().split(',')
    unsafe=bool(extra or trace.lost or omissions or flags!=['X','0','1','0','0'])
    return out,unsafe,dict(non_retenus=inc,images_supplementaires=extra,omissions=omissions,
        ruptures=dict(trace.lost),ram_pic_Gio=max((c[0] for c in charge),default=0)/2**30 or None,
        prive_pic_Gio=max((c[1] for c in charge),default=0)/2**30 or None,vram_locale_pic_Gio=max((c[2] for c in charge),default=0)/2**30 or None)
def duo(folder):
    def rows(name):
        with (folder/name).open(encoding='utf-8-sig',newline='') as f:yield from csv.DictReader(f)
    data=collections.defaultdict(list)
    for r in rows('images.csv'):
        data[(r['segment'],r['window_first'])].append(int(r['interval_us']))
    out={};extra=omissions=inc=0
    for b in rows('pc.csv'):
        n=int(b['window_frames']);ds=data.pop((b['segment'],b['window_first']),[])
        if n<=0 or int(b['window_draws'])/n<=1000:continue
        if not ds or min(ds)<1 or len(ds)!=int(b['interval_count']) or n not in (len(ds),len(ds)+int(b['window_first']=='0')):inc+=1;continue
        b['draws_per_frame']=int(b['window_draws'])/n
        out[int(b['window'])]=point(b,ds)
        extra+=int(b['window_extra']);omissions+=int(b['window_dropped'])
    return out,True,dict(non_retenus=inc,images_supplementaires=extra,omissions=omissions)
def stat(d):
    if not d:return None
    s=stats('','',d.values())
    return {k:s[k] for k in ['blocs','n','seconds','fps','bas1','p99_ms','saccades','gels']}
def compare(current,refs,unsafe):
    result=[];lines=[]
    for zone,condition in (('Jeu',0),('Forte charge',8000)):
        part={i:v for i,v in current.items() if v['d']>=condition}
        total=stat(part);report=dict(zone=zone,mesures=total,paires={});result.append(report)
        if not total:
            lines.append(zone+'   •   aucune fenêtre exploitable');continue
        lines.append(('%s   /   %.1f FPS moteur    ·    1 %% bas %.1f    ·    P99 %.1f ms    ·    %d gel(s) > 100 ms    ·    %d images'%(zone,total['fps'],total['bas1'],total['p99_ms'],total['gels'],total['n'])).replace('.',','))
        if unsafe:continue
        for label,old in refs.items():
            pairs=optimum(part,old)
            if not pairs:continue
            now=stat({a:part[a] for a,_,_ in pairs});past=stat({b:old[b] for _,b,_ in pairs})
            report['paires'][label]=dict(ids=pairs,candidate=now,reference=past)
            if len(pairs)>=3:
                lines.append(('  %s    ·    %d paires    ·    %.2f → %.2f FPS    ·    écart observé %+.2f'%(label,len(pairs),past['fps'],now['fps'],now['fps']-past['fps'])).replace('.',','))
    return result,lines
def main(folder,dest,online):
    name='Duo' if online else 'Solo'
    with zipfile.ZipFile(sys.argv[0]) as z:refs=json.loads(z.read('refs.json'))
    for key in refs:
        refs[key]={int(i):dict(b,des=tuple(b['des']))for i,b in refs[key].items()}
    view,unsafe,details=(duo if online else normal)(folder)
    # Ne valider que si une fenêtre de jeu contient des durées réelles et positives.
    if not view or any(not v['ds'] or min(v['ds'])<=0 for v in view.values()):return
    if not online:
        flags=(folder/'profil.txt').read_text('utf-8-sig').strip().split(',')
        if len(flags)!=5 or flags[4]!='0' or flags[3]!='0':return
    results,lines=compare(view,refs,unsafe)
    lines=['PC43 R3   /   '+name,'Lecture des fenêtres complètes du moteur. Forte charge à partir de 8 000 dessins par image.','']+lines
    if online:lines.append('Duo sans témoin réseau équivalent. Premier plan non contrôlé.')
    elif unsafe:lines.append('Profil, génération, intégrité ou premier plan non comparables aux références.')
    else:lines.append('Fenêtres voisines à ±1 % de dessins, 0,5 s et dimensions identiques. Au moins 3 paires par écart affiché.')
    lines.append('Images générées comptées séparément  %d   ·   Omissions  %d   ·   Blocs invalides ou hors focus  %d'%(details['images_supplementaires'],details['omissions'],details['non_retenus']))
    lines.append("Bilan — gain non déterminé. La charge et le trajet d’une partie libre varient.")
    (dest/'mesures.json').write_text(json.dumps(dict(mode=name,controle=details,analyse=results,blocs=view),ensure_ascii=False,indent=1),'utf8')
    (dest/'bilan.txt').write_text('\n'.join(lines)+'\n','utf-8-sig')
    (dest/'valide').write_text('R3-ok','ascii')
if __name__=='__main__':main(Path(sys.argv[1]),Path(sys.argv[2]),sys.argv[3]=='duo')
