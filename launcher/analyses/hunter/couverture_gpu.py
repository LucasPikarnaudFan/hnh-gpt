"""Contrôle d'export R2. Familles en ticks, affichage des 40 premières lignes, couverture séparée."""
from collections import defaultdict, Counter

_TABLE = "gpu_avant_classement"
_QUEUES = ("graphics", "compute")
_LABELS = {
    "draw": "dessins", "dispatch": "calculs", "list_start": "début de liste",
    "dlss": "DLSS", "dlss_rr": "reconstruction de rayons", "present_copy": "copie de présentation",
    "replayed_waits": "attentes rejouées", "barriers": "barrières", "texture_uploads": "envois de textures",
    "rt_as": "structures de lancer de rayons", "rcas": "netteté", "copy": "copies",
    "layer": "autres traitements de la couche", "unknown": "famille inconnue",
}


def _key(r):
    return r.get("report_id"), r.get("queue")


def _one(index, key):
    rows = index.get(key, ())
    return rows[0] if len(rows) == 1 else None


def _index(rows, key=_key):
    out = defaultdict(list)
    for r in rows:
        out[key(r)].append(r)
    return out


def _pct(n, d):
    return 100 * n / d if d else None


def _queue_row(q, report, control, family, sample, shown):
    base = dict(timestamp_us=control.get("timestamp_us"), report_id=control["report_id"], queue=q,
                frames=control.get("frames"), hz=control.get("hz"), status=control.get("status"),
                sample_timestamp_us=sample.get("timestamp_us") if sample else None,
                chain_cuts=sample.get(q+"_cuts") if sample else None,
                missed_marks_global_per_frame=control.get("missed_marks_per_frame"),
                missing_duration_ms=None, detail_status="inconnu", coverage="inconnue")
    if not report or not sample or not isinstance(base["chain_cuts"], int) or base["chain_cuts"] < 0:
        base["detail_status"]="metadonnees_absentes"
        return base
    if base["status"] == "non_mesure" and report.get("kinds") == 0 and not family and not shown:
        base["detail_status"]="file_non_mesuree"
        return base
    if base["status"]!="concordant":
        return base
    try:
        # Deux files indépendantes, une seule horloge locale pour le total d'une file.
        frames, hz = control["frames"], control["hz"]
        if not (frames == report["frames"] == sample["frames"] > 0 and hz > 0
                and report["timestamp_us"] == control["timestamp_us"]
                and report["kinds"] == control["kinds"] > 0
                and control["missed_marks_per_frame"] == report["missed_marks_per_frame"]
                and len({r["family"] for r in family}) == len(family)
                and all(r["family"] in _LABELS and r["hz"]==hz and r["frames"]==frames
                        and r["timestamp_us"]==control["timestamp_us"] for r in family)):
            raise ValueError()
        for k in ("kinds", "stretches", "ticks"):
            if not (control[k] == sum(r[k] for r in family)
                    and control["visible_"+k] == sum(r["visible_"+k] for r in family)
                    and control["omitted_"+k] == sum(r["omitted_"+k] for r in family)
                    and all(0 <= r["visible_"+k] <= r[k] and r["visible_"+k]+r["omitted_"+k]==r[k] for r in family)
                    and control["unknown_"+k]==sum(r[k] for r in family if r["family"]=="unknown")):
                raise ValueError()
        den=frames*hz
        if not (control["visible_kinds"] == len(shown)
                and control["reconciliation_ticks"]==0
                and abs(round(report["ms_per_frame"]*1000)*den-control["ticks"]*1_000_000)<=5*den
                and abs(sum(round(r["ms_per_frame"]*1000) for r in shown)*den
                        - control["visible_ticks"]*1_000_000)*2<=len(shown)*den):
            raise ValueError()
        for prefix in ("", "visible_", "omitted_", "unknown_"):
            for name in ("kinds","stretches","ticks"):
                base[prefix+name]=control[prefix+name]
            base[prefix+"ms_per_frame"]=control[prefix+"ticks"]*1000/den
        base["families"]=len(family)
        base["reconciliation_ticks"]=control["reconciliation_ticks"]
        base["unknown_pct"]=_pct(control["unknown_ticks"],control["ticks"])
        base["omitted_pct"]=_pct(control["omitted_ticks"],control["ticks"])
        base["detail_status"]="verifie"
        base["coverage"]=("marques_manquantes_ou_coupures" if base["chain_cuts"] or
                           base["missed_marks_global_per_frame"] else "aucune_perte_signalee")
    except (ValueError,TypeError,KeyError,OverflowError,ZeroDivisionError):
        base["detail_status"]="incoherent"
    return base


def enrich(t):
    """Une ligne par file du rapport armé, y compris les files sans mesure. Modification idempotente."""
    controls=t.get("gpu_familles_controle", ())
    if not controls:
        t.pop(_TABLE,None)
        return []
    reports=_index(t.get("gpu_queues", ()))
    samples=_index(t.get("gpu_echantillons", ()),lambda r:r.get("report_id"))
    visible=_index(t.get("gpu_passes", ()))
    families=_index(r for r in t.get("gpu_familles",()) if r.get("scope")=="segment")
    rows=[]
    for c in controls:
        key=_key(c)
        rows.append(_queue_row(key[1],_one(reports,key),c,families.get(key,()),
                               _one(samples,key[0]),visible.get(key,())))
    t[_TABLE]=rows
    return rows


def valid(t):
    """Critère GPU B. Le lanceur vérifie séparément durée, jeu au premier plan et chaîne CPU."""
    rows=enrich(t)
    keys=Counter(_key(r) for r in rows)
    ids={k[0] for k in keys}
    if not ids or any(type(i)!=int or i<1 for i in ids) or max(ids)-min(ids)+1!=len(ids):
        return False
    if len(keys)!=2*len(ids) or any(keys[(i,q)]!=1 for i in ids for q in _QUEUES):
        return False
    if any(_key(r) not in keys for r in t.get("gpu_familles",())):
        return False
    return all(r["detail_status"]=="verifie" or
               (r["queue"]=="compute" and r["detail_status"]=="file_non_mesuree") for r in rows)


def _fmt(n):
    return "inconnue" if n is None else f"{n:.3f}".replace(".",",")


def describe(t):
    """Texte pour RAPPORT_COMPLET.md et sa page HTML, sans identifiant de ressource."""
    rows=enrich(t)
    header="\n\n## Ventilation GPU avant le classement des 40 entrées\n\n"
    if not rows:
        return header+("La ventilation avant classement est absente. La liste visible partage ses 40 places "
                       "avec les intervalles et les deux files. La famille des durées omises reste inconnue.")
    parts=[]
    if not valid(t):
        parts.append("Contrôle GPU incomplet. Les résultats disponibles restent exploratoires.")
    for q,title in zip(_QUEUES,("File graphique","File de calcul")):
        rr=[r for r in rows if r["queue"]==q]
        good=[r for r in rr if r["detail_status"]=="verifie"]
        if not good:
            parts.append(title+" · aucune mesure ventilée vérifiable.")
            continue
        ids={r["report_id"] for r in good}
        images=sum(r["frames"] for r in good)
        def mean(field):
            return sum(r[field]*r["frames"] for r in good)/images
        kinds=sum(r["kinds"] for r in good)
        shown=sum(r["visible_kinds"] for r in good)
        count=sum(r["stretches"] for r in good)
        cuts=sum(r["chain_cuts"] for r in good)
        alerts=sum(bool(r["missed_marks_global_per_frame"]) for r in good)
        total=mean("ms_per_frame")
        unknown=mean("unknown_ms_per_frame")
        omitted=mean("omitted_ms_per_frame")
        parts.append(f"{title} · {len(good)}/{len(rr)} rapports vérifiés sur {images} images échantillonnées. "
                     f"{count} segments et {kinds} catégories comptées par rapport, dont {shown} visibles et {kinds-shown} omises. "
                     f"{_fmt(total)} ms par image mesurée, dont {_fmt(omitted)} ms hors classement et "
                     f"{_fmt(unknown)} ms dans la famille inconnue. Ces deux sous-ensembles peuvent se recouper. "
                     f"{cuts} ruptures de chaîne et {alerts} rapports avec des marques manquantes "
                     "signalées globalement. La durée du travail sans marque reste inconnue.")
        totals=defaultdict(float)
        for f in t.get("gpu_familles",()):
            if f["queue"]==q and f["report_id"] in ids and f["scope"]=="segment":
                totals[f["family"]]+=1000*f["ticks"]/f["hz"]
        parts.append("Familles disjointes en ms par image mesurée, tous rapports vérifiés de cette file confondus\n"+
                     "\n".join(f"{_LABELS[k]} · {_fmt(v/images)}" for k,v in sorted(totals.items(),key=lambda x:-x[1])))
    parts.append("Consulter gpu_avant_classement.csv et gpu_familles.csv dans 05_GPU. "
                 "Les intervalles entre listes et leurs ventilations sont indépendants du total des segments. "
                 "Ne pas soustraire les intervalles, additionner les files ou déduire un gain récupérable.")
    return header+"\n\n".join(parts)