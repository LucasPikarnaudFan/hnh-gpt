"""Contrôle structurel du dossier décompressé et cohérence des intervalles."""
from pathlib import Path
import hashlib,csv,json,sys
from recalcul import recalcul
def need(ok,why):
    if not ok:raise ValueError(why)
def digest(p):
    h=hashlib.sha256()
    with p.open('rb') as f:
        for x in iter(lambda:f.read(1048576),b''):h.update(x)
    return h.hexdigest()
def check(root):
    def rows(name):
        with (root/name).open(encoding='utf8',newline='') as f:yield from csv.DictReader(f)
    meta=json.loads((root/'12_ANALYSE/resume.json').read_text(encoding='utf8'))
    sums={};n=0
    for r in rows('03_IMAGES_BRUTES/frames.csv'):
        n+=1;need(int(r['frame_id'])==n,'ID image')
        totals=sums.setdefault(r['block_id'],[0,0]);totals[0]+=1;totals[1]+=int(r['duration_us'])
    for b in rows('03_IMAGES_BRUTES/chronologie.csv'):
        if b['valid']=='1':
            need(sums.get(b['block_id'])==[int(b['count']),int(b['total_us'])],'Durée ou effectif de bloc')
    for k,v in recalcul(root).items():need(meta[k]==v,'Résultat divergent '+k)
    need(n==meta['all_count'],'Nombre total')
    return n
def verify(root):
    for r in csv.DictReader((root/'18_CONTROLE/MANIFEST.csv').read_text(encoding='utf8').splitlines()):
        f=root/r['path'];need(root.resolve() in f.resolve().parents and not f.is_symlink() and f.stat().st_size==int(r['bytes']) and digest(f)==r['sha256'],r['path'])
    m=root/'18_CONTROLE/SHA256SUMS.txt'
    for l in m.read_text().splitlines():
        h,p=l.split('  ',1);need(root.resolve() in (root/p).resolve().parents and digest(root/p)==h,p)
    print('Intégrité et recalcul conformes, intervalles',check(root))
if __name__=='__main__':verify(Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parents[1])