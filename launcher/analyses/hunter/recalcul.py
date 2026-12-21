"""Recalcul hors ligne, Python 3.10+ sans dépendance."""
import csv,json,math,sys
from pathlib import Path
def stats(ds):
    s=sorted(ds);n=len(s);total=sum(s)
    r=dict(count=n,seconds=total/1e6)
    if not n:return dict(r,**dict.fromkeys('fps low1 low01 p50_ms p95_ms p99_ms mean_ms gap_ms excess_ms stutters freezes max_ms'.split()))
    def percentile(q):return s[math.ceil(q*n)-1]/1000
    def low(denom):
        k=math.ceil(n/denom)
        return k*1e6/sum(s[-k:])
    return dict(r,fps=n*1e6/total,low1=low(100),low01=low(1000),p50_ms=percentile(.5),p95_ms=percentile(.95),p99_ms=percentile(.99),mean_ms=total/n/1000,
        gap_ms=total/n/1000-1000/60,excess_ms=sum(max(0,x*60-1000000) for x in s)/60000,
        stutters=sum(50000<x<=100000 for x in s),freezes=sum(x>100000 for x in s),max_ms=max(s)/1000)
def recalcul(root):
    with (root/'03_IMAGES_BRUTES/frames.csv').open(encoding='utf8',newline='') as f:
        rows=[r for r in csv.DictReader(f) if r['phase']=='jeu' and r['valid']=='1']
    return stats(int(r['duration_us']) for r in rows)
if __name__=='__main__':
    root=Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parents[1]
    print(json.dumps(recalcul(root),indent=2))