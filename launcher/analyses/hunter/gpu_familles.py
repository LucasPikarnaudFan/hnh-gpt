"""C23 A2 v1. Une instance par processus, même ordre d'entrée que GpuLog.
Aucun accès fichier, pilote ou réseau. Les identifiants L… n'ont de sens que dans la session.
"""
from collections import defaultdict
import re

_MARK = "hnh c23 families v1 "
_LEGACY = "the card's time by what ran (LARP_CARD_TIMES)"
_SUMMARY = re.compile(
    r"per frame over ([0-9]{1,8}) frames: graphics queue ([0-9]{1,12}\.[0-9]{2}) ms in ([0-9]{1,6}) kinds, "
    r"compute queue ([0-9]{1,12}\.[0-9]{2}) ms in ([0-9]{1,6}) kinds, "
    r"([0-9]{1,12}\.[0-9]) marks not taken .*?longest stretch in ms\): "
    r"(.*?); the draws of all pipelines by their last stage")
_ITEM = re.compile(r"(.{1,2048}) ([0-9]{1,12}\.[0-9]{3}) \([0-9]{1,16}\.[0-9], [0-9]{1,12}\.[0-9]{3}\)")
_Q = ("graphics", "compute")
_NAMES = (
    "draw", "dispatch", "list_start", "dlss", "dlss_rr", "present_copy", "replayed_waits",
    "barriers", "texture_uploads", "rt_as", "rcas", "copy", "layer", "unknown",
    "all_gaps", "same_submit", "unsent", "sent", "send_unknown", "sent_no_wait",
    "sent_copy_wait", "sent_other_wait", "sent_relay_wait", "sent_multiple_waits",
    "after_list", "readback_estimate",
)
_SCOPE = (("segment",)*14 + ("interval_total",) + ("interval_part",)*4
          + ("interval_subtotal",)*6 + ("readback_estimate",))
_EMPTY = (0, 0, 0, 0, 0, 0)
_ERROR = {1: "plafond_sonde", 2: "source_absente", 3: "perimetre_incoherent"}
_CONTROL = "gpu_familles_controle"
_HOT = "gpu_familles_couteux"
_ROWS = "gpu_familles"
_CONTROL_FIELDS = (
    "hz missed_marks_per_frame kinds stretches ticks visible_kinds visible_stretches visible_ticks "
    "omitted_kinds omitted_stretches omitted_ticks unknown_kinds unknown_stretches unknown_ticks "
    "reconciliation_ticks ms_per_frame visible_ms_per_frame omitted_ms_per_frame unknown_ms_per_frame "
    "legacy_rounding_ms visible_rounding_ms family_rounding_ms"
).split()


def _check(ok):
    if not ok:
        raise ValueError("Relevé de familles incomplet ou incohérent")


def _ints(parts, count):
    _check(len(parts) == count and all(0 < len(s) <= 20 and s.isascii() and s.isdecimal() for s in parts))
    nums = tuple(map(int, parts))
    _check(max(nums) < 2**64)
    return nums


def _valid_counts(k, n, ticks):
    _check(0 <= k <= 8192 and k <= n and (k > 0 or n == ticks == 0))


def _legacy(line, frames):
    match = _SUMMARY.search(line)
    _check(match and int(match[1]) == frames)
    parts = match[7].split("; ") if match[7] else []
    _check(len(parts) <= 40)
    seen = [[0, 0, 0], [0, 0, 0]]  # nombres de segments, microsecondes arrondies, autres lignes
    for part in parts:
        row = _ITEM.fullmatch(part)
        _check(row)
        counts = seen[int(row[1].endswith(" (compute queue)"))]
        if row[1].startswith("between lists"):
            counts[2] += 1
        else:
            counts[0] += 1
            counts[1] += int(row[2].replace(".", ""))
    return [(int(match[i]), int(match[i-1].replace(".", ""))*10, float(match[6]), *seen[q])
            for q, i in enumerate((3, 5))]


def _aggregate(fields, indices):
    return tuple(sum(fields.get(f, _EMPTY)[i] for f in indices) for i in range(6))


def _control(base, status, **values):
    return dict(**base, status=status, **{k: values.get(k) for k in _CONTROL_FIELDS})


def _decode_queue(base, head, fields, hot, legacy, out):
    hz, kinds, stretches, ticks = head
    n, rounded_us, missed, shown, shown_us, gaps_shown = legacy
    _valid_counts(kinds, stretches, ticks)
    _check(kinds == n)
    if not kinds:
        _check(not fields and not hot and not (rounded_us or shown or gaps_shown))
        out[_CONTROL].append(_control(base, "non_mesure", hz=hz or None, kinds=0,
                                      missed_marks_per_frame=missed))
        return
    _check(hz > 0)
    den = hz*base["frames"]
    segments = _aggregate(fields, range(14))
    vk, vn, vt = segments[3:]
    _check(segments[:3] == (kinds, stretches, ticks) and shown == vk)
    _check(gaps_shown == _aggregate(fields, range(14, 26))[3])
    # La synthèse PC43 arrondit le total à 0,01 ms et chaque entrée visible à 0,001 ms.
    _check(abs(rounded_us*den - ticks*1_000_000) <= 5*den)
    _check(2*abs(shown_us*den - vt*1_000_000) <= vk*den)
    _check(fields.get(14, _EMPTY)[2] == _aggregate(fields, range(15, 19))[2])
    _check(fields.get(17, _EMPTY)[1:3] == _aggregate(fields, range(19, 24))[1:3])
    _check(fields.get(24, _EMPTY)[1:3] == _aggregate(fields, (15, 17))[1:3])
    unknown = fields.get(13, _EMPTY)
    ms = ticks*1000/den
    vis = vt*1000/den
    family_round = sum(round(values[2]*1000/den, 3) for f, values in fields.items() if f < 14)
    out[_CONTROL].append(_control(
        base, "concordant", hz=hz, missed_marks_per_frame=missed, kinds=kinds, stretches=stretches,
        ticks=ticks, visible_kinds=vk, visible_stretches=vn, visible_ticks=vt,
        omitted_kinds=kinds-vk, omitted_stretches=stretches-vn, omitted_ticks=ticks-vt,
        unknown_kinds=unknown[0], unknown_stretches=unknown[1], unknown_ticks=unknown[2],
        reconciliation_ticks=segments[2]-ticks, ms_per_frame=ms, visible_ms_per_frame=vis,
        omitted_ms_per_frame=(ticks-vt)*1000/den, unknown_ms_per_frame=unknown[2]*1000/den,
        legacy_rounding_ms=rounded_us/1000-ms, visible_rounding_ms=shown_us/1000-vis,
        family_rounding_ms=family_round-ms))
    for f, (k, count, t, sk, sn, st) in sorted(fields.items()):
        out[_ROWS].append(dict(
            **base, hz=hz, scope=_SCOPE[f], family=_NAMES[f], kinds=k, stretches=count, ticks=t,
            visible_kinds=sk, visible_stretches=sn, visible_ticks=st, omitted_kinds=k-sk,
            omitted_stretches=count-sn, omitted_ticks=t-st, total_ms=t*1000/hz,
            ms_per_frame=t*1000/den, ms_per_stretch=t*1000/(hz*count),
            visible_ms_per_frame=st*1000/den, omitted_ms_per_frame=(t-st)*1000/den))
    _check(len(hot) == 2*min(kinds, 4))
    ids = {}
    for mode, field in enumerate(("total", "unit")):
        seen = set()
        previous = None
        for rank in range(1, min(kinds, 4)+1):
            row = hot[mode, rank]
            f, uid, count, t, longest, visible = row
            _check(f < 14 and uid not in seen and visible in (0, 1))
            _check(0 < count <= fields[f][1] and longest <= t <= fields[f][2] and t <= count*longest)
            _check(0 < (fields[f][3] if visible else fields[f][0]-fields[f][3]))
            _check(ids.setdefault(uid, row) == row)
            seen.add(uid)
            weight = count if mode else 1
            if previous:
                _check(previous[0]*weight >= t*previous[1])
            previous = t, weight
            out[_HOT].append(dict(
                **base, hz=hz, ranking=field, rank=rank, local_id=f"L{uid:016x}", family=_NAMES[f],
                visible=visible, stretches=count, ticks=t, total_ms=t*1000/hz, ms_per_frame=t*1000/den,
                ms_per_stretch=t*1000/(hz*count), max_ms=longest*1000/hz))
    # Les deux classements se recoupent, le même identifiant ne compte qu'une fois.
    for family in {r[0] for r in ids.values()}:
        for visible in (0, 1):
            records = [r for r in ids.values() if r[0] == family and r[5] == visible]
            k, count, t, sk, sn, st = fields[family]
            room = (sk, sn, st) if visible else (k-sk, count-sn, t-st)
            _valid_counts(room[0]-len(records), room[1]-sum(r[2] for r in records),
                          room[2]-sum(r[3] for r in records))
            _check(sum(r[3] for r in records) <= room[2])


def _decode(payload, legacy, report_id, stamp):
    _check(len(payload) <= 16384)
    records = payload.split("|")
    _check(len(records) <= 71)
    seq, frames, status = _ints(records.pop(0).split(","), 3)
    _check(0 < seq == report_id <= 2000000 and 0 < frames <= 10_000_000)
    # La limite porte sur les rapports après armement, le rang absolu peut dépasser 128.
    summary = _legacy(legacy, frames)
    base = dict(timestamp_us=stamp, report_id=seq, frames=frames)
    if status:
        _check(not records and status in _ERROR)
        return {_CONTROL: [_control(dict(**base, queue=q), _ERROR[status]) for q in _Q]}
    queues = {}
    families = [{}, {}]
    hot = [{}, {}]
    for record in records:
        tag, *nums = record.split(",")
        values = _ints(nums, {"q": 5, "f": 8, "h": 9}[tag])
        q = values[0]
        _check(q in (0, 1))
        if tag == "q":
            _check(q not in queues)
            queues[q] = values[1:]
        elif tag == "f":
            _, f, k, n, t, sk, sn, st = values
            _check(f < len(_NAMES) and f not in families[q] and k > 0 and st <= t)
            _valid_counts(k, n, t)
            _valid_counts(sk, sn, st)
            _valid_counts(k-sk, n-sn, t-st)
            families[q][f] = values[2:]
        else:
            pair = values[1:3]
            _check(pair not in hot[q])
            hot[q][pair] = values[3:]
    out = defaultdict(list)
    for q, name in enumerate(_Q):
        _decode_queue(dict(**base, queue=name), queues[q], families[q], hot[q], summary[q], out)
    return dict(out)


class GpuFamilles:
    """Même contrat que GpuLog. Validation du rapport au suivant ou lors de finish()."""
    def __init__(self):
        self.report_id = self.rejected = 0
        self._legacy = self._payload = None
        self._active = False
        self._stamp = 0

    def feed(self, line: str | bytes, timestamp_us: int) -> dict[str, list[dict]]:
        if isinstance(line, bytes):
            if b"hnh c23 families" not in line and b"LARP_CARD_TIMES" not in line:
                return {}
            line = line.decode("utf-8", "replace")
        if _LEGACY in line:
            rows = self._flush()
            self.report_id += 1
            self._legacy = line if len(line) <= 65536 else ""
            self._stamp = timestamp_us
            return rows
        if _MARK in line:
            if self._legacy is None:
                self.rejected += 1
            else:
                self._active = True
                self._payload = (line.partition(_MARK)[2].rstrip("\r\n")
                                 if len(line) <= 65536 and self._payload is None else "")
        return {}

    def _flush(self):
        old, data = self._legacy, self._payload
        self._legacy = self._payload = None
        if old is None or not self._active:
            return {}
        try:
            _check(data is not None)
            rows = _decode(data, old, self.report_id, self._stamp)
            if rows[_CONTROL][0]["status"] == "plafond_sonde":
                self._active = False
            if rows[_CONTROL][0]["status"] in _ERROR.values():
                self.rejected += 1
            return rows
        except (ValueError, KeyError, OverflowError):
            self.rejected += 1
            status = "absent" if data is None else "perimetre_incoherent"
            return {_CONTROL: [_control(dict(timestamp_us=self._stamp, report_id=self.report_id,
                                             frames=None, queue=q), status) for q in _Q]}

    def finish(self) -> dict[str, list[dict]]:
        return self._flush()
