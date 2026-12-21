"""A5 • sonde indicative DXGI indépendante du fabricant et rapprochement des incidents.
Lecture seule. La sonde observe son propre budget, jamais celui d’un jeu futur.
"""
import bisect
import csv
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys

GIB = 1 << 30
MIB = 1 << 20


def _dxgi():
    """Un seul adaptateur physique est exigé pour éviter un rapprochement ambigu."""
    import ctypes as c
    import uuid

    P = c.c_void_p
    U = c.c_uint32
    I = c.c_int32
    PP = c.POINTER(P)
    GUID = c.c_ubyte * 16
    def guid(s):
        return GUID.from_buffer_copy(uuid.UUID(s).bytes_le)

    class Desc(c.Structure):
        _fields_ = [('name', c.c_wchar*128), ('vendor', U), ('device', U),
                    ('subsys', U), ('revision', U), ('dedicated', c.c_size_t),
                    ('system', c.c_size_t), ('shared', c.c_size_t),
                    ('luid', U*2), ('flags', U)]
    class Info(c.Structure):
        _fields_ = [(k, c.c_uint64) for k in ('budget', 'used', 'allowed', 'reserved')]

    # Windows SDK • dxgi.h et dxgi1_4.h, appels COM de consultation uniquement.
    factory_guid = guid('770aae78-f26f-4dba-a829-253c83d1b387')
    adapter_guid = guid('645967a4-1392-4310-a798-8053ce3e93fd')

    def func(obj, slot, result, *args):
        table = c.cast(obj, c.POINTER(PP))[0]
        return c.WINFUNCTYPE(result, P, *args)(table[slot])

    def release(obj):
        if obj.value:
            func(obj, 2, U)(obj)

    create = c.WinDLL('dxgi.dll', winmode=0x800).CreateDXGIFactory1
    create.argtypes = [c.POINTER(GUID), PP]
    create.restype = I
    root = P()
    if create(c.byref(factory_guid), c.byref(root)) < 0 or not root.value:
        return {'status': 'indisponible'}
    values = []
    try:
        enum = func(root, 12, I, U, PP)
        for i in range(32):
            obj, handle = P(), P()
            hr = enum(root, i, c.byref(obj))
            if hr & 0xFFFFFFFF == 0x887A0002:
                break
            if hr < 0 or not obj.value:
                return {'status': 'indisponible'}
            try:
                desc = Desc()
                if func(obj, 10, I, c.POINTER(Desc))(obj, c.byref(desc)) < 0:
                    return {'status': 'indisponible'}
                if desc.flags & 3 or (desc.vendor,desc.device) == (0x1414,0x8c):
                    continue
                if values:
                    return {'status': 'multi_gpu'}
                row = {'status':'indisponible','dedicated_B':desc.dedicated}
                values.append(row)
                if func(obj, 0, I, c.POINTER(GUID), PP)(obj, c.byref(adapter_guid), c.byref(handle)) < 0 or not handle.value:
                    continue
                query = func(handle, 14, I, U, U, c.POINTER(Info))
                for kind, field in enumerate(('local','shared')):
                    m = Info()
                    if query(handle, 0, kind, c.byref(m)) >= 0 and m.budget:
                        row[field + '_budget_B'] = m.budget
                        row[field + '_usage_probe_B'] = m.used
                        if not kind:
                            row['status']='mesure'
            finally:
                release(handle)
                release(obj)
        else:
            return {'status':'multi_gpu'}
    finally:
        release(root)
    return values[0] if values else {'status':'indisponible'}


def _reference(path, series, api):
    """Dernière capture directe compatible. Ne reprend aucun lien ni chemin dans la sortie."""
    if series not in ('X','S') or api not in ('dx12','vulkan'):
        return {}
    root = Path(path).resolve().parent
    sessions = sorted((p for p in root.iterdir() if re.fullmatch(r'\d{8}-\d{6}-[a-f0-9]{10}',p.name)),reverse=True)
    for folder in sessions[:64]:
        try:
            if folder == Path(path) or not (folder/'termine').is_file():
                continue
            audit = folder/'audit'
            config = audit/'01_CONFIGURATION'/'configuration.json'
            blocks = audit/'03_IMAGES_BRUTES'/'chronologie.csv'
            if not all(x.resolve().is_relative_to(root) and x.is_file() for x in (config,blocks)):
                continue
            if config.stat().st_size>256000 or blocks.stat().st_size>8000000:
                continue
            cfg = json.loads(config.read_text(encoding='utf-8-sig'))
            if (cfg.get('replay') is not False or cfg.get('series')!=series or cfg.get('api')!=api
                    or cfg.get('options_demandees',{}).get('frame_generation')!='off'
                    or 'PC43' not in cfg.get('version','')):
                continue
            hist=[]
            with blocks.open('r',encoding='utf-8-sig',newline='') as f:
                for r in csv.DictReader(f):
                    if (r['phase']=='jeu' and int(r['valid'])==1 and float(r['foreground'])==1
                            and int(r['extra'])==0 and float(r['draws_per_frame'])>1000):
                        b,u=int(r['local_budget']),int(r['local_used'])
                        if 0 < b < 1<<50 and 0 < u < 1<<50:
                            hist.append((b,u))
            if len(hist)>=5:
                return {'reference_budget_B':round(statistics.median(b for b,_ in hist)),
                        'reference_p95_B':sorted(u for _,u in hist)[math.ceil(.95*len(hist))-1],
                        'reference_blocks':len(hist)}
        except (OSError,ValueError,TypeError,KeyError,AttributeError,csv.Error):
            continue
    return {}


def _sentence(values):
    data=dict(values)
    b=data.get('local_budget_B')
    ref=data.get('reference_budget_B')
    p95=data.get('reference_p95_B')
    fmt=lambda n:('%.2f'%(n/GIB)).replace('.',',')
    flags=[]
    if not b:
        m='Budget DXGI indisponible'
        if data.get('status')=='multi_gpu':
            m+=' · plusieurs GPU possibles'
    else:
        m='Budget DXGI avant jeu '+fmt(b)+' Gio'
        if ref:
            m+=' · référence '+fmt(ref)+' Gio'
            if abs(b-ref)*5 >= ref:
                flags.append('ecart')
        else:
            m+=' · référence indisponible'
        if p95:
            data['margin_to_p95_B']=b-p95
            if b - max(160*MIB,b//32) < p95:
                m+=' · usage P95 antérieur '+fmt(p95)+' Gio'
                flags.append('pression')
    if 'pression' in flags:
        m='Marge faible • '+m
    elif 'ecart' in flags:
        m='Budget différent • '+m
    data['flags']=flags
    data['message']=m+'. Budget du jeu à confirmer.'
    return data


def _collect(path,series,api):
    try:
        data=_dxgi()
        if data.get('local_budget_B'):
            try:
                data.update(_reference(path,series,api))
            except Exception:
                pass
        return _sentence(data)
    except Exception:
        return _sentence({'status':'indisponible'})


def probe(path,series=None,api=None):
    """Avis informatif limité à deux secondes. L’absence de DXGI ne refuse aucune partie."""
    if os.name!='nt':
        return _sentence({'status':'indisponible'})
    # Isole l'appel pilote dans un processus de lecture à temporisation bornée.
    try:
        mod=str(Path(__file__).resolve().parent)
        cmd=('import sys,json;sys.path.insert(0,sys.argv[1]);import budget23 as m;'
             'print(json.dumps(m._collect(*sys.argv[2:])))')
        output=subprocess.run([sys.executable,'-I','-B','-X','utf8','-c',cmd,mod,
                               str(path),series or '',api or ''],capture_output=True,
                               timeout=2,check=True,creationflags=subprocess.CREATE_NO_WINDOW)
        result=json.loads(output.stdout)
        if isinstance(result,dict) and isinstance(result.get('message'),str):
            return result
    except Exception:
        pass
    return _sentence({'status':'indisponible'})


def _clock(rows):
    v=sorted([r for r in rows if isinstance(r.get('timestamp_us'),int)],key=lambda r:r['timestamp_us'])
    return [r['timestamp_us'] for r in v],v


def _prior(index,t,age):
    keys,rows=index
    i=bisect.bisect_right(keys,t)-1
    if i>=0 and 0<=t-keys[i]<=age:
        return rows[i], t-keys[i]
    return {},None


def incidents(frames,blocks,ram,hitches,mips):
    """Avant incident, dernière observation disponible. Débits instantanés non inférés."""
    if not frames:
        return []
    by_id={b['block_id']:b for b in blocks}
    times,near=_clock(hitches)
    dx=[]
    for b in blocks:
        e,age=b.get('end_us'),b.get('dxgi_age_us')
        if isinstance(age,int) and age>=0 and isinstance(e,int) and b.get('local_budget'):
            dx.append(dict(timestamp_us=e-age,**{k:b.get(k) for k in
                ('block_id','local_budget','local_used','shared_budget','shared_used')}))
    budgets=_clock(dx)
    system=_clock(ram)
    levels=_clock(mips)
    rows=[]
    for f in frames:
        if f.get('valid')!=1 or f.get('duration_us',0)<=50000:
            continue
        b=by_id[f['block_id']]
        end=f['timestamp_us']
        start=end-f['duration_us']
        d,age=_prior(budgets,start,6500000)
        r,rage=_prior(system,start,2000000)
        mip,mage=_prior(levels,start,2000000)
        hit=[x for x in near[bisect.bisect_left(times,end-4000):bisect.bisect_right(times,end+4000)]
             if x.get('dt_ms')!=None and abs(x['dt_ms']*1000-f['duration_us'])<=51]
        info=hit[0] if len(hit)==1 else {}
        margin=d['local_budget']-d['local_used'] if d.get('local_used')!=None else None
        rows.append(dict(frame_id=f['frame_id'],block_id=f['block_id'],phase=f.get('phase'),start_us=start,
            end_us=end,duration_us=f['duration_us'],dense_block=int(b['draws_per_frame']>=8000) if b.get('draws_per_frame')!=None else None,
            dxgi_block=d.get('block_id'),dxgi_age_us=age,budget_B=d.get('local_budget'),usage_B=d.get('local_used'),
            margin_B=margin,shared_B=d.get('shared_used'),shared_budget_B=d.get('shared_budget'),
            ram_age_us=rage,available_B=r.get('available_B'),working_B=r.get('working_B'),private_B=r.get('private_B'),
            commit_free_B=r.get('commit_free_B'),available_under_2GiB=int(r['available_B'] < 2*GIB) if r.get('available_B')!=None else None,
            mip_age_us=mage,evicted_cache_period=mip.get('evicted'),evicted_cache_period_B=mip.get('evicted_bytes'),
            **{k:info.get(k) for k in ('copies_ms','copies_mb','copyback_ms','copyback_mb')},
            upload_block_B=b.get('copy_bytes'),readback_block_B=b.get('back_bytes')))
    return rows