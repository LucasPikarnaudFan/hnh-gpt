import bisect,math
def bucket(d):return bisect.bisect_right([4000,6000,8000,10000],d)
def optimum(recent,old):
    # Graphe de flot unitaire. Les arcs résiduels de coût inverse autorisent les réaffectations.
    edges={}
    for r,x in recent.items():
        for h,y in old.items():
            ratio=max(x['d'],y['d'])/min(x['d'],y['d'])
            if ratio<=1.01 and x['des']==y['des'] and abs(x['dt']-y['dt'])<=500000:
                edges[(r,-h)]=math.log(ratio)
    pairs={}
    while True:
        unseen=set(pairs.values());dist={x:0. for x in recent if x not in pairs}
        parent={}
        arcs=[(r,h,w) if pairs.get(r)!=h else (h,r,-w) for (r,h),w in edges.items()]
        for _ in range(len(recent)*2+1):
            changed=False
            for i,j,w in arcs:
                if i in dist and dist.get(j,math.inf)>dist[i]+w+1e-14:
                    dist[j]=dist[i]+w;parent[j]=i;changed=True
            if not changed:break
        else: raise AssertionError('cycle négatif')
        candidates=[(v,k) for k,v in dist.items() if k<0 and k not in unseen]
        if not candidates:break
        _,target=min(candidates)
        while True:
            i=parent[target];pairs[i]=target
            if i not in parent:break
            target=parent[i]
        assert len(set(pairs.values()))==len(pairs)
    return [(r,-h,edges[(r,h)]) for r,h in sorted(pairs.items())]
def stats(label,source,bs):
    ds=sorted(x for b in bs for x in b['ds']);n=len(ds)
    k=math.ceil(n/100);l=math.ceil(n/1000)
    return dict(selection=label,session=source,blocs=len(bs),n=n,seconds=sum(ds)*1e-6,fps=n*1e6/sum(ds),
       bas1=k*1e6/sum(ds[-k:]),bas01=l*1e6/sum(ds[-l:]),p99_ms=ds[math.ceil(n*.99)-1]/1000,
       saccades=sum(50000<x<=100000 for x in ds),gels=sum(x>100000 for x in ds),au_budget=sum(3*x<=50000 for x in ds),
       fictif_50=n*3e6/sum(3*x if x<=50000 else 50000 for x in ds))
