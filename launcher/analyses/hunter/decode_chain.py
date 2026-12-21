"""A3. Décodage strict, intégré au collecteur ou utilisable sur un journal local."""
from __future__ import annotations

import csv
import json
import re
from collections import defaultdict
from pathlib import Path

# Le paquet Rust est borné à 8 événements de 12 entiers. La source emploie
# des ns, les colonnes publiées sont en µs entières. 0 signifie absent pour
# l'origine des horloges, jamais pour la file graphique ou une durée.
FIELDS = {
    1: ("mise_en_file", "lot en_file_us"),
    2: ("prise", "en_file_us"),
    3: ("fin_fifo", "publie_us"),
    4: ("vidange", "motif premier_ticket dernier_ticket entree_us appels"),
    5: ("cycle", "cycle_moteur borne_avant borne_apres"),
    6: ("attente", "liste entree_us retour_us signale fini restants limite_us rang"),
    7: ("liste", "liste position producteur debut_liste_us fermeture demande_us traducteur publication_us"),
    8: ("volume", "liste position commandes mots64 fragments"),
    9: ("partie", "liste liste_hote position rang"),
    10: ("resolution", "debut_lot_us fermeture_us resolution_us listes incompletes attentes detail"),
    11: ("dependance", "submission_id file source_file fence motif"),
    12: ("envoi", "submission_id file fence pret_us emis_us interne listes prepare_us"),
    13: ("preparation", "submission_id verrou_us debut_prep_us apres_graphique apres_calcul"),
    14: ("execution", "submission_id rang liste_hote liste"),
    15: ("retour_gpu", "submission_id file fence constate_us"),
}
COLUMNS = tuple(dict.fromkeys(("timestamp_us session packet ligne pertes manquants evenement horloge_us fil ticket "
                              + " ".join(fields for _, fields in FIELDS.values())).split()))
CLOCKS = frozenset(k for k in COLUMNS if k.endswith("_us") and k not in ("limite_us", "timestamp_us"))
PREFIX = "hnh c23 chain "
FORMAT = re.compile(r"v=1 session=([0-9]{1,20}) packet=([0-9]{1,20}) lost=([0-9]{1,20}) rows=(\[.*\])")
MAX = (1 << 64)-1


def check(ok):
    if not ok:
        raise ValueError("Événement C23 incohérent")


def row(raw, meta):
    check(type(raw) is list and len(raw) == 12 and all(type(v) is int and 0 <= v <= MAX for v in raw))
    kind, ns, fil, ticket, *data = raw
    check(ns and fil and kind in FIELDS)
    event, s = FIELDS[kind]
    fields = s.split()
    check(not any(data[len(fields):]))
    r = dict(meta, evenement=event, horloge_us=ns//1000, fil=fil, ticket=ticket or None)
    for k, v in zip(fields, data):
        if k in CLOCKS:
            check(k == "fermeture_us" or v <= ns)
            v = v//1000 if v or k == "fermeture_us" else None
        if k in {"signale", "fini", "interne", "detail", "file"}:
            check(v in (0, 1))
        if k == "source_file":
            check(v in (0, 1, 2) and v != r["file"])
        if kind == 6 and k == "liste" and not v:
            # F6 peut arriver après la création d'une liste. L'attente a
            # bien eu lieu, mais ce ticket ne permet pas de nommer la liste.
            v = None
        elif k in {"liste", "liste_hote", "lot", "premier_ticket", "cycle_moteur", "fence"}:
            check(v)
        if k == "submission_id" and not v:
            check(kind == 11)
            v = None
        r[k] = v
    if kind in (2, 3):
        check(ticket)
    if kind == 4:
        check(data[0] <= 4 and data[1] <= data[2] and data[4])
    if kind == 5:
        check(data[1] <= data[2])
    if kind == 6:
        check(0 < data[1] <= data[2] and data[5] and data[7])
    if kind == 7:
        check(data[2] and data[4] and data[6] and 0 < data[3] <= data[5] <= data[7])
    if kind == 10:
        check(data[4] <= data[3] and data[2])
    if kind == 12:
        check(data[7] <= data[3] <= data[4] and data[3])
    if kind == 13:
        check(data[1] <= data[2])
    return r


class CpuSonde:
    def __init__(self):
        self.rejected = self.accepted = self.packet = self.lost = self.missing = 0
        self.session = None

    def feed(self, line: str, timestamp_us: int) -> dict[str, list[dict]]:
        if PREFIX not in line:
            return {}
        try:
            token = line.partition(PREFIX)[2].strip()
            check(len(token) < 4096 and type(timestamp_us) is int and 0 <= timestamp_us <= MAX)
            m = FORMAT.fullmatch(token)
            check(m and re.fullmatch(r"[0-9,\[\] ]+", m[4]) and m[4].count("[") <= 9)
            sess, seq, lost = map(int, m.groups()[:3])
            check(0 < sess <= MAX and self.session in (None, sess))
            check(self.packet < seq <= MAX and self.lost <= lost <= MAX)
            raw = json.loads(m[4])
            check(type(raw) is list and 1 <= len(raw) <= 8)
            gap = self.missing + seq-self.packet-1
            base = dict(timestamp_us=timestamp_us, session=sess, packet=seq, pertes=lost, manquants=gap)
            rows = [row(r, dict(base, ligne=i)) for i, r in enumerate(raw)]
        except (ValueError, KeyError, TypeError, RecursionError, OverflowError):
            self.rejected += 1
            return {}
        self.session, self.packet, self.lost, self.missing = sess, seq, lost, gap
        self.accepted += len(rows)
        return {"cpu_chaine": rows}

    def finish(self) -> dict:
        return {}


class Chain:
    """Rapproche par identifiants locaux, sans supposer la contiguïté des lignes."""
    def __init__(self):
        self.events = defaultdict(dict)
        self.waits = defaultdict(dict)
        self.lists = defaultdict(dict)
        self.runs = defaultdict(dict)
        self.owners = defaultdict(set)
        self.parts = defaultdict(set)
        self.volumes = {}
        self.drains = {}
        self.invalid = 0

    def add(self, r):
        e, t = r["evenement"], r.get("ticket")
        if e == "mise_en_file":
            key, table = r["lot"], self.events[e]
        elif e == "cycle":
            key, table = r["cycle_moteur"], self.events[e]
        elif e == "vidange" and r["motif"] == 0:
            key, table = r["dernier_ticket"], self.drains
        elif e in ("prise", "fin_fifo", "resolution") and t:
            key, table = t, self.events[e]
        elif e == "attente" and t:
            key, table = r["rang"], self.waits[t]
        elif e == "liste" and t:
            key, table = r["position"], self.lists[t]
        elif e == "volume" and t:
            key, table = (t, r["position"]), self.volumes
        elif e == "partie" and t:
            self.owners[r["liste_hote"], r["liste"]].add(t)
            self.parts[t, r["liste"]].add(r["liste_hote"])
            return
        elif e == "execution":
            key, table = r["rang"], self.runs[r["submission_id"]]
        elif e in ("envoi", "retour_gpu", "preparation"):
            key, table = r["submission_id"], self.events[e]
        else:
            return
        if key in table:
            self.invalid += 1
            table[key] = None
        else:
            table[key] = r

    def cycles(self):
        # Une frontière FIFO qui a changé pendant le drain est ambiguë.
        # Sans borne précédente connue, ne pas inventer le début du cycle.
        frames = self.events["cycle"]
        assigned = {}
        for i, r in sorted(frames.items()):
            prev = frames.get(i-1)
            if not r or not prev or any(f["borne_avant"] != f["borne_apres"] for f in (r, prev)):
                continue
            start, end = prev["borne_apres"], r["borne_apres"]
            if not 0 <= end-start <= len(self.events["prise"]):
                continue
            for t in range(start+1, end+1):
                assigned[t] = i if t not in assigned else None
        return assigned

    def batches(self, complete):
        cycles = self.cycles()
        for ticket, b in sorted(self.events["resolution"].items()):
            if b is None:
                continue
            queued = self.events["mise_en_file"].get(ticket)
            take = self.events["prise"].get(ticket)
            end = self.events["fin_fifo"].get(ticket)
            waits = self.waits.get(ticket, {})
            n = b["attentes"]
            duration = last = producer = translator = None
            reason = "aucun_appel" if not n else "incomplet"
            order = (complete and take and queued and end and queued["en_file_us"] is not None
                     and queued["en_file_us"] == take["en_file_us"]
                     and take["horloge_us"] <= b["resolution_us"] <= b["horloge_us"] <= end["publie_us"])
            if order and len(waits) == n and all(waits.get(k) for k in range(1, n+1)):
                prior = b["resolution_us"]
                span = 0
                for rank in range(1, n+1):
                    w = waits[rank]
                    if not prior <= w["entree_us"] <= w["retour_us"] <= b["horloge_us"]:
                        break
                    prior = w["retour_us"]
                    span += prior-w["entree_us"]
                else:
                    duration = span
                    if n:
                        w = waits[n]
                        members = [r for r in self.lists[ticket].values() if r and r["liste"] == w["liste"]]
                        reason = "retour_non_confirme"
                        if w["fini"] and w["signale"] and len(members)==1:
                            r = members[0]
                            if w["entree_us"] < r["publication_us"] <= w["retour_us"]:
                                last = w["liste"]
                                producer, translator = r["producteur"], r["traducteur"]
                                reason = "derniere_attente_confirmee"
            if not order:
                reason = "incomplet"
            frame = cycles.get(ticket) if order else None
            dr = self.drains.get(ticket) if frame else None
            target = int(bool(dr and dr["fil"] == self.events["cycle"][frame]["fil"]
                              and dr["entree_us"] <= end["publie_us"] <= dr["horloge_us"])) if frame else None
            yield dict(ticket=ticket, cycle_moteur=frame, cible_vidange=target, listes=b["listes"],
                       file_us=take["horloge_us"]-take["en_file_us"] if order else None,
                       attente_murale_us=duration, appels=n, derniere_liste=last, producteur=producer,
                       traducteur=translator, statut=reason, blocage_us=None, ordonnancement_us=None)

    def submissions(self, c27, complete):
        for sid, s in sorted(self.events["envoi"].items()):
            if not s:
                continue
            t, fence = s["ticket"], s["fence"]
            gpu = self.events["retour_gpu"].get(sid)
            observed = gpu["constate_us"] if (gpu and (gpu["file"], gpu["fence"]) == (s["file"], fence)
                       and gpu["constate_us"] is not None and gpu["constate_us"] >= s["emis_us"]) else None
            prep = c27.get((sid, fence))
            matched = bool(complete and t and prep and prep["ticket"] == t and s["listes"] == prep["lists"])
            runs = self.runs.get(sid, {})
            origins = set()
            count = 0
            commands = words = None
            valid = True
            for index, r in runs.items():
                if not r or index >= s["listes"]:
                    valid = False
                    continue
                owners = self.owners[r["liste_hote"], r["liste"]]
                if len(owners) == 1:
                    origins.update(owners)
                    count += 1
            # Rattacher les volumes uniquement aux enregistrements complets.
            # Une commande d'une liste scindée ne peut être imputée à chaque partie.
            if complete and valid and count == s["listes"] and count and len(origins) == 1:
                origin, = origins
                seen = defaultdict(set)
                for r in runs.values():
                    seen[r["liste"]].add(r["liste_hote"])
                volumes = {}
                for position, m in self.lists[origin].items():
                    v = self.volumes.get((origin, position))
                    if m and v and m["liste"] == v["liste"] and m["liste"] in seen:
                        volumes[m["liste"]] = v
                if (set(volumes) == set(seen) and sum(map(len, seen.values())) == count and
                        all(self.parts[origin, rec] == ids for rec, ids in seen.items())):
                    commands = sum(v["commandes"] for v in volumes.values())
                    words = sum(v["mots64"] for v in volumes.values())
            else:
                origin = None
            yield dict(submission_id=sid, fence=fence, file=s["file"], ticket=t, ticket_origine=origin,
                       listes_hote=s["listes"], rattachees=count, commandes=commands, octets_flux=None if words is None else 8*words,
                       preparation_c27_us=prep["prep_us"] if matched else None, pret_us=s["pret_us"],
                       emis_us=s["emis_us"], fin_observee_avant_us=observed, fin_gpu_exacte_us=None)


def load_c27(path):
    out = {}
    if path:
        with Path(path).open(encoding="utf-8-sig", newline="") as fp:
            for r in csv.DictReader(fp):
                key = (int(r["submission_id"]), int(r["fence"]))
                check(key not in out and min(key) > 0)
                n, ticket, elapsed = int(r["lists"]), int(r["ticket"] or 0), int(r["elapsed_ns"])
                check(min(n, ticket, elapsed) >= 0)
                out[key] = dict(ticket=ticket or None, lists=n, prep_us=elapsed/1000)
    return out


def run(log: Path, out: Path, commandes: Path | None = None):
    """Décodage autonome. Le journal et commandes doivent venir d'une seule capture."""
    parser = CpuSonde()
    chain = Chain()
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    with Path(log).open(encoding="utf-8", errors="replace") as f, \
            (out/"cpu_chaine.csv").open("w", encoding="utf-8", newline="") as dest:
        writer = csv.DictWriter(dest, fieldnames=COLUMNS, lineterminator="\n")
        writer.writeheader()
        for line in f:
            for r in parser.feed(line, 0).get("cpu_chaine", ()):
                # Sans horloge du collecteur, l'horloge de la sonde seule fait foi.
                r["timestamp_us"] = None
                writer.writerow(r)
                chain.add(r)
    complete = not (parser.missing or parser.rejected or parser.lost or chain.invalid)
    metrics = dict(releves=parser.accepted, rejetes=parser.rejected, pertes=parser.lost,
                   paquets_absents=parser.missing, doublons=chain.invalid,
                   statut="non mesuré" if not parser.accepted else "partiel" if not complete else "paquets reçus sans écart détecté")
    for name, rows in (("lots", chain.batches(complete)),
                       ("soumissions", chain.submissions(load_c27(commandes), complete))):
        with (out/f"cpu_chaine_{name}.csv").open("w", encoding="utf-8", newline="") as fp:
            writer = None
            metrics[name] = 0
            for row_data in rows:
                if writer is None:
                    writer = csv.DictWriter(fp, fieldnames=("session", *row_data.keys()), lineterminator="\n")
                    writer.writeheader()
                writer.writerow(dict(session=parser.session, **row_data))
                metrics[name] += 1
    (out/"cpu_chaine.json").write_text(json.dumps(metrics, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    return metrics


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--commandes", type=Path)
    args = parser.parse_args()
    run(args.log, args.out, args.commandes)
