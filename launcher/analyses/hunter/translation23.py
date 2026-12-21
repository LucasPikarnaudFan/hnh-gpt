"""C23. Décodage passif de mesures PC43, sans journal brut ni contenu de commandes."""
from __future__ import annotations

import re
from collections import Counter


ROOT = "06_TRADUCTION/"
PRESENT = "10_IMAGE_LATENCE/"
CIRCUIT = ROOT + "intervalles_soumission.csv"
SPLIT = ROOT + "lots_commandes.csv"
RANK = ROOT + "rangs.csv"
WORKER = ROOT + "cout_traduction.csv"
LAYER = PRESENT + "presentation.csv"
PREP = ROOT + "commandes.csv"
THIN = ROOT + "dependances.csv"
SLOW = PRESENT + "presentation_lente.csv"
SEND = ROOT + "listes_graphiques.csv"
POLICY = ROOT + "politique.csv"
WAKE = ROOT + "attentes_ecriture.csv"
RUNS = ROOT + "fil_envoi.csv"
SENSORS = ROOT + "capteurs.csv"
TABLES = (CIRCUIT, SPLIT, RANK, WORKER, LAYER, PREP, THIN, SLOW, SEND, POLICY, WAKE, RUNS, SENSORS)
STAGES = ("lock plan blocked sweep begin pages steps preludes flush snapshots pieces textures "
          "small before_card execute after sync heap objects cut signal tiles pool").split()
KINDS = ("thin_wait thin_self thin_rest take full_line prepare held drain_present drain_other "
         "host_present present_before call_rest external fence_wait settle frame_clock").split()
POLICIES = frozenset("off cpu auto reprise reveil borne custom".split())
_MAX = (1 << 64) - 1
_NUMBER = re.compile(r"[0-9]{1,20}(?:\.[0-9]{1,6})?")
_VALUES = re.compile(r"\b([a-z][a-z0-9_]*)=(\[[0-9 ,]+\]|[^\s;]+)")
_PAIRS = re.compile(r"([a-z_]+)=([0-9]+\.[0-9]{3})/([0-9]+\.[0-9])")
_AHEAD = re.compile(
    r"([0-9]+) frames: ([0-9.]+) title submissions \(([0-9.]+) lists\) and ([0-9.]+) "
    r"signals and waits behind them; on the title's threads ([0-9.]+) ms taking the lists, "
    r"([0-9.]+) ms waiting at present \(([0-9.]+)\), ([0-9.]+) at a fence \(([0-9.]+)\), "
    r"([0-9.]+) at queue release \(([0-9.]+)\), ([0-9.]+) elsewhere \(([0-9.]+)\), "
    r"([0-9.]+) for room in a full line \(([0-9.]+)\); on larp-submit-ahead "
    r"([0-9.]+) ms running them, begun ([0-9.]+) ms after enqueue on average and "
    r"([0-9.]+) at most, ([0-9]+) runs over 8 ms late; at most ([0-9]+) calls waiting")
_AHEAD_FIELDS = ("frames submissions_per_frame lists_per_frame signals_waits_per_frame "
                 "take_us_per_frame drain_present_us_per_frame drain_present_calls_per_frame "
                 "fence_us_per_frame fence_calls_per_frame release_us_per_frame release_calls_per_frame "
                 "other_us_per_frame other_calls_per_frame full_us_per_frame full_calls_per_frame "
                 "worker_us_per_frame lag_us max_lag_us runs_over_8ms peak_queued").split()
_SPLIT_KEYS = ("end_us frames calls rejected missing invalid wall_us present_us before_us inside_us "
               "between_us after_us over60 over30 ge100 peak_us max_between_us max_call_us stream")
_CIRCUIT_KEYS = "frames calls missing invalid ge100 present_us gap_us span_us tail_us max_gap_us"
_RULES = {
    "hnh c30 circuit ": CIRCUIT, "hnh c30 split end_us=": SPLIT,
    "hnh gpt194 worker ": RUNS, "hnh gpt1911 present ": SLOW,
    "hnh c27 prep submission=": PREP, "hnh c27 thin frame=": THIN,
    "hnh c26 submission cumulative ": POLICY, "hnh feed reveil (": WAKE,
    "send as prepared (LARP_SEND_AS_PREPARED=1)": SEND,
    "submit ahead (LARP_SUBMIT_AHEAD), a frame over ": WORKER,
    "deux etages (HNH, LARP_HNH_DEUX_ETAGES), over ": LAYER,
}


def _check(ok):
    if not ok:
        raise ValueError


def _uint(s):
    _check(0 < len(s) <= 20 and s.isascii() and s.isdecimal())
    v = int(s)
    _check(v <= _MAX)
    return v


def _number(s):
    _check(_NUMBER.fullmatch(s))
    return _uint(s) if "." not in s else float(s)


def _us(s):
    # PC43 écrit de 1 à 3 décimales de ms. Conserver les µs sans troncature binaire.
    ms, _, rest = s.partition(".")
    _check(len(rest) <= 3)
    return _uint(ms) * 1000 + _uint(rest.ljust(3, "0"))


def _extract(v, names):
    return {name: _uint(v[name]) for name in names.split()}


def _array(v, key, n):
    s = v[key]
    _check(s.startswith("[") and s.endswith("]"))
    a = [_uint(x.strip()) for x in s[1:-1].split(",")]
    _check(len(a) == n)
    return a


def _layer(line):
    head, rest = line.split("; as ms/calls a frame: ", 1)
    title, rest = rest.split("; not the layer's: ", 1)
    waits, rest = rest.split("; the title's other threads ", 1)
    other, rest = rest.split("; larp-submit-ahead ", 1)
    worker, _ = rest.split("; frames by time ", 1)
    p = _NUMBER.findall(re.sub(r"\bp(?:50|95|99)\b", "", head))
    _check(len(p) == 10)
    row = dict(frames=_uint(p[0]), window_s=_number(p[1]), layer_us_per_frame=_us(p[2]))
    row.update(zip(("layer_p50_us", "layer_p95_us", "layer_p99_us", "layer_max_us",
                    "cycle_p50_us", "cycle_p99_us", "cycle_max_us"), map(_us, p[3:]), strict=True))
    for prefix, section in (("", title+" "+waits), ("worker_", worker), ("other_", other)):
        if prefix:
            mean, section = section.split(" ms a frame: ", 1)
            row[prefix+"layer_us_per_frame"] = _us(mean)
        pairs = {}
        for key, ms, calls in _PAIRS.findall(section):
            _check(key in KINDS and key not in pairs)
            pairs[key] = _us(ms), _number(calls)
        _check(prefix or len(pairs) == len(KINDS))
        for kind in KINDS:
            us, count = pairs.get(kind, (None, None))
            row[prefix+kind+"_us_per_frame"] = us
            row[prefix+kind+"_calls_per_frame"] = count
    return row


def _worker(line):
    m = _AHEAD.fullmatch(line)
    _check(m)
    return {k: _us(v) if "_us" in k else _number(v)
            for k, v in zip(_AHEAD_FIELDS, m.groups(), strict=True)}


def _message(line):
    # Le collecteur peut fournir la ligne de tracing entière ou son seul message.
    if "larp_gpu::" in line:
        return line.partition("larp_gpu::")[2].partition(": ")[2].strip()
    return line.strip()


class Translation:
    def __init__(self):
        self.rejected = Counter()
        self.accepted = Counter()
        self._queues = {}
        self._policy = None
        self._requested = None
        self._mask = None
        self._last = None
        self._index = 0

    def feed(self, line: str, timestamp_us: int) -> dict[str, list[dict]]:
        if not isinstance(line, str) or len(line) > 16384:
            return {}
        msg = _message(line)
        if not msg.startswith(("hnh ", "send as prepared ", "submit ahead ", "deux etages ", "deferred lists:")):
            return {}
        name = None
        try:
            _check(type(timestamp_us) is int and abs(timestamp_us) <= _MAX)
            if msg.startswith("hnh c27 applied="):
                mode = msg.rsplit("=", 1)[1]
                _check(mode in POLICIES)
                self._policy = mode
                return {}
            if msg.startswith("hnh c26 submission policy="):
                mode = msg.rsplit("=", 1)[1]
                _check(mode in {"off", "auto", "cpu"})
                self._requested = mode
                return {}
            if msg.startswith("hnh c27 controls "):
                mask = _uint(dict(_VALUES.findall(msg))["cpu_mask"])
                _check(mask <= 63)
                self._mask = mask
                return {}
            if msg.startswith("hnh c27 prep invalid "):
                self.rejected[PREP] += 1
                return {}
            info = None
            if msg.startswith(("hnh c30 timing enabled=", "hnh c30 split enabled=")):
                info = msg.split()[2], {"false": 0, "true": 1}[msg.split("=")[1]]
            elif msg.startswith("deferred lists:"):
                info = "translation_threads", _uint(dict(_VALUES.findall(msg))["threads"])
            elif msg.startswith("hnh c27 prep sampling "):
                info = "prep_rate", _uint(dict(_VALUES.findall(msg))["rate"])
            if info:
                self.accepted[SENSORS] += 1
                return {SENSORS: [dict(timestamp_us=timestamp_us, sensor=info[0], value=info[1])]}
            for pattern, name in _RULES.items():
                if msg.startswith(pattern):
                    break
            else:
                return {}
            if name == SEND and "last " not in msg:
                return {}
            if name == WORKER:
                row = _worker(msg[len(pattern):])
            elif name == LAYER:
                row = _layer(msg[len(pattern):])
            else:
                fields = _VALUES.findall(msg)
                v = dict(fields)
                _check(len(v) == len(fields))
                if name == SPLIT:
                    rows = self._split(timestamp_us, v)
                    for table, records in rows.items():
                        self.accepted[table] += len(records)
                    return rows
                row = self._numeric(name, timestamp_us, v)
            self.accepted[name] += 1
            return {name: [dict(timestamp_us=timestamp_us, **row)]}
        except (ValueError, KeyError, IndexError, TypeError, OverflowError):
            self.rejected[name or SENSORS] += 1
            if name in (CIRCUIT, SPLIT):
                self._last = None
            return {}

    def _numeric(self, name, stamp, v):
        if name == CIRCUIT:
            r = _extract(v, _CIRCUIT_KEYS)
            _check(r["calls"] >= r["frames"] >= r["ge100"] and r["max_gap_us"] <= r["gap_us"])
            self._index += 1
            r["window_id"] = self._index
            self._last = (stamp, r.copy())
            return r
        if name == RUNS:
            return _extract(v, "frames presents present_us other_us total_us runs")
        if name == WAKE:
            _check(v["mode"] in ("Notify", "Measure", "Hybrid"))
            return dict(mode=v["mode"], frames=_number(v["frames"]),
                        **_extract(v, "waits wait_ns max_ns over_300us timeout_or_fallback"))
        if name == SLOW:
            r = _extract(v, "frame outer ns")
            a = _array(v, "stages", 12)
            _check(r["ns"] >= 8000000 and r["ns"] == sum(a) and r["outer"] in (0, 1))
            r["present_id"] = r.pop("frame")
            r.update({f"stage{i}_ns": t for i, t in enumerate(a)})
            return r
        if name == PREP:
            r = _extract(v, "submission queue fence ticket from_us to_us lists elapsed_ns settled_ns net_ns")
            a = _array(v, "stages_ns", len(STAGES))
            _check(sum(a) == r["elapsed_ns"] == r["settled_ns"] + r["net_ns"])
            _check(r["from_us"] > 0 and r["to_us"] >= r["from_us"])
            _check(abs((r["to_us"]-r["from_us"])*1000 - r["elapsed_ns"]) < 1000)
            _check(not any(a[i] for i in (0, 1, 2, 3, 14, 15, 16)))
            q = r.pop("queue")
            _check(q in self._queues or len(self._queues) < 4096)
            r["queue_id"] = self._queues.setdefault(q, len(self._queues)+1)
            r["submission_id"] = r.pop("submission")
            r["ticket"] = r["ticket"] or None
            r.update({k+"_ns": n for k, n in zip(STAGES, a, strict=True)})
            return r
        if name == THIN:
            r = _extract(v, "frame first last from_us drain_us pending deps_max timeouts max_delay_us "
                         "ready_max_us peak_ticket peak_us workers outside_slice last_free_age_us missing "
                         "truncated dropped_total producer_close_us c29_pruned_slots c29_skipped_promotions")
            _check(0 < r["first"] <= r["last"] and r["from_us"] > 0)
            r["presented_observed"] = r.pop("frame")
            if r["last_free_age_us"] == _MAX:
                r["last_free_age_us"] = None
            task = _array(v, "task_us", 3)
            overlap = _array(v, "drain_overlap_us", 3)
            _check(all(a <= b for a,b in zip(overlap, task)) and sum(overlap) <= r["drain_us"])
            calls = _array(v, "calls", 3)
            for i, kind in enumerate(("first", "more", "dependency")):
                r["task_"+kind+"_us"] = task[i]
                r["overlap_"+kind+"_us"] = overlap[i]
                r["calls_"+kind] = calls[i]
            r["unclassified_us"] = (None if r["missing"] or r["truncated"]
                                    else r["drain_us"]-sum(overlap))
            return r
        if name == POLICY:
            return dict(requested=self._requested, applied=self._policy, cpu_mask=self._mask,
                        **_extract(v, "eligible joined lag_us"))
        if name == SEND:
            r = _extract(v, "frames calls split_calls small_calls submissions later_groups_waited_for_flights "
                         "unmatched named_twice run title_write read_refresh read_fill read_host read_copy "
                         "targets_missed readback order_violations sent_with_unsent_dependency")
            r.update(groups_per_frame=_number(v["groups_per_frame"]),
                     sent_early_per_frame=_number(v["sent_early_per_frame"]),
                     lead_us_per_frame=_us(v["ms_gained_per_frame"]),
                     outside_steps_us_per_submission=_us(v["outside_steps_ms_per_submission"]),
                     plan_check_us_per_frame=_us(v["plan_check_ms_per_frame"]))
            return r
        raise ValueError

    def _split(self, stamp, v):
        t = _extract(v, _SPLIT_KEYS)
        counts, work, gaps = (_array(v, k, 9) for k in ("ranks", "work", "gaps"))
        _check(counts[0] == t["frames"] and sum(counts) == t["calls"])
        _check(sum(work) == t["inside_us"] and sum(gaps) == t["between_us"])
        _check(t["wall_us"] == sum(t[k+"_us"] for k in ("present", "before", "inside", "between", "after")))
        _check(t["frames"] >= t["over60"] >= t["over30"] >= t["ge100"])
        _check(t["peak_us"] <= t["wall_us"] and t["max_between_us"] <= t["between_us"]
               and t["max_call_us"] <= t["inside_us"])
        # Les fenêtres C30 sont adjacentes dans la trace mais peuvent être émises
        # par plusieurs fils. N'apparier que des totaux équivalents, sans rejet.
        pair, self._last = self._last, None
        t.update(window_id=None, pre_last_calls_us=None, last_call_us=None)
        if pair and 0 <= stamp-pair[0] <= 150000 and not t["rejected"]:
            c = pair[1]
            keys = ("frames", "calls", "missing", "invalid", "ge100", "present_us")
            if (all(c[k] == t[k] for k in keys) and c["gap_us"] == t["before_us"]
                    and c["span_us"] + c["tail_us"] == t["inside_us"] + t["between_us"] + t["after_us"]
                    and t["between_us"] <= c["span_us"] <= t["between_us"] + t["inside_us"]):
                t["window_id"] = c["window_id"]
                t["pre_last_calls_us"] = c["span_us"] - t["between_us"]
                t["last_call_us"] = c["tail_us"] - t["after_us"]
        rows = {SPLIT: [dict(timestamp_us=stamp, **t)]}
        ranks = [dict(timestamp_us=stamp, end_us=t["end_us"], stream=t["stream"], rank=i+1,
                      calls=n, work_us=work[i], gap_after_us=gaps[i],
                      gaps=counts[i+1] if i < 7 else None) for i, n in enumerate(counts) if n]
        if ranks:
            rows[RANK] = ranks
        return rows

    def finish(self) -> dict[str, list[dict]]:
        self._last = None
        return {}
