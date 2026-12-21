"""C23. Capteurs externes en lecture seule et décodeur PC43 sans accès au moteur."""
import ctypes as c
import math
import re
from collections import defaultdict
from time import perf_counter_ns

U, P, Q = c.c_uint32, c.c_void_p, c.c_uint64


class _Value(c.Structure):
    _fields_ = [('status', U), ('value', c.c_double)]


class _Counter(c.Structure):
    _fields_ = [('instance', c.c_wchar_p), ('data', _Value)]


def _engine(row, pid, name, status, value):
    # Un maximum par type, jamais la somme de moteurs simultanés.
    if status not in (0, 1) or not 0 <= value <= 100:
        return
    if not name.startswith(f'pid_{pid}_') or '_engtype_' not in name:
        return
    kind = name.split('_engtype_', 1)[1].split('#', 1)[0].lower()
    kind = ('3d' if kind == '3d' else 'copy' if 'copy' in kind else
            'compute' if 'compute' in kind else 'other')
    key = f'hnh_{kind}_pct'
    row[key] = max(row.get(key) or 0, value)


class _Pdh:
    def __init__(self):
        self.q, self.counter = P(), P()
        self.buf = None
        try:
            self.dll = c.WinDLL('pdh.dll', winmode=0x800)
            if self.dll.PdhOpenQueryW(None, None, c.byref(self.q)):
                self.q = P()
                return
            if (self.dll.PdhAddEnglishCounterW(self.q, r'\GPU Engine(*)\Utilization Percentage',
                                              None, c.byref(self.counter))
                    or self.dll.PdhCollectQueryData(self.q)):
                self.close()
        except (AttributeError, OSError):
            self.close()

    def read(self, pid):
        if not self.q or not pid or self.dll.PdhCollectQueryData(self.q):
            return {}
        n = U()
        for _ in range(2):
            size = U(c.sizeof(self.buf) if self.buf is not None else 0)
            status = self.dll.PdhGetFormattedCounterArrayW(
                self.counter, 0x200, c.byref(size), c.byref(n), self.buf) & 0xFFFFFFFF
            if status == 0x800007D2 and 0 < size.value < 16 * 1024**2:  # PDH_MORE_DATA
                self.buf = c.create_string_buffer(size.value + 16384)
                continue
            if status or self.buf is None or n.value * c.sizeof(_Counter) > c.sizeof(self.buf):
                return {}
            entries = c.cast(self.buf, c.POINTER(_Counter))
            out = {}
            for i in range(n.value):
                item = entries[i]
                _engine(out, pid, item.instance or '', item.data.status, item.data.value)
            if out:
                return {f'hnh_{k}_pct': out.get(f'hnh_{k}_pct') for k in ('3d', 'copy', 'compute', 'other')}
            return {}
        return {}

    def close(self):
        if self.q:
            self.dll.PdhCloseQuery(self.q)
            self.q = P()


class _Nvml:
    def __init__(self):
        self.active = False
        self.device = P()
        try:
            self.lib = c.WinDLL('nvml.dll', winmode=0x800)
            self.active = self.lib.nvmlInit_v2() == 0
            if self.active and self.lib.nvmlDeviceGetHandleByIndex_v2(0, c.byref(self.device)):
                self.device = P()
        except (AttributeError, OSError):
            self.close()

    def close(self):
        if self.active:
            self.lib.nvmlShutdown()
            self.active = False
        self.device = P()

    def get(self, op, *args, dtype=U):
        if not self.device:
            return None
        func = getattr(self.lib, 'nvmlDeviceGet' + op, None)
        obj = dtype()
        if func and not func(self.device, *args, c.byref(obj)):
            if isinstance(obj, c.Array):
                return tuple(obj)
            return obj.value
        return None

    def info(self):
        result = dict(nvml=bool(self.device), gpu_model=None, driver=None, gpu_count=None,
                      vram_total_B=None, bar1_total_B=None, power_limit_mW=None)
        if not self.device:
            return result
        count, name, driver = U(), c.create_string_buffer(128), c.create_string_buffer(96)
        if not self.lib.nvmlDeviceGetCount_v2(c.byref(count)):
            result['gpu_count'] = count.value
        if not self.lib.nvmlDeviceGetName(self.device, name, len(name)):
            model = name.value.decode('ascii', 'replace')
            if re.fullmatch(r'NVIDIA (?:GeForce )?(?:RTX|GTX) [0-9]{3,4}(?: Ti)?(?: SUPER)?(?: Laptop GPU)?', model):
                result['gpu_model'] = model
            else:
                result['gpu_model'] = 'NVIDIA'
        if not self.lib.nvmlSystemGetDriverVersion(driver, len(driver)):
            version = driver.value.decode('ascii', 'replace')
            if re.fullmatch(r'[0-9]{1,4}(?:\.[0-9]{1,4}){1,2}', version):
                result['driver'] = version
        mem = self.get('MemoryInfo', dtype=Q * 3)
        bar = self.get('BAR1MemoryInfo', dtype=Q * 3)
        result.update(vram_total_B=mem[0] if mem else None, bar1_total_B=bar[0] if bar else None,
                      power_limit_mW=self.get('EnforcedPowerLimit'))
        return result

    def read(self, detail):
        if not self.device:
            return {}
        util = self.get('UtilizationRates', dtype=U * 2)
        mem = self.get('MemoryInfo', dtype=Q * 3)
        flags = self.get('CurrentClocksEventReasons', dtype=Q)
        if flags is None:
            flags = self.get('CurrentClocksThrottleReasons', dtype=Q)
        row = dict(util_gpu_pct=util[0] if util and util[0] <= 100 else None,
                   util_mem_pct=util[1] if util and util[1] <= 100 else None,
                   clock_MHz=self.get('ClockInfo', 0), mem_MHz=self.get('ClockInfo', 2),
                   power_mW=self.get('PowerUsage'), temp_C=self.get('Temperature', 0),
                   vram_board_B=mem[2] if mem else None, vram_free_B=mem[1] if mem else None,
                   limit_mask=flags, thermal_limit=int(bool(flags & 0x60)) if flags is not None else None,
                   power_limit=int(bool(flags & 0x84)) if flags is not None else None,
                   tx_KBs=self.get('PcieThroughput', 0) if detail else None,
                   rx_KBs=self.get('PcieThroughput', 1) if detail else None)
        return row if any(v is not None for v in row.values()) else {}


def config():
    probe = _Nvml()
    try:
        return probe.info()
    finally:
        probe.close()


class Gpu:
    def __init__(self):
        self.nv, self.pdh = _Nvml(), _Pdh()
        self.errors = {'gpu_global': 0, 'gpu_moteurs': 0}

    def sample(self, pid: int, timestamp_us: int, detail: bool) -> dict[str, list[dict]]:
        out = {}
        for key, read, arg in (('gpu_global', self.nv.read, detail), ('gpu_moteurs', self.pdh.read, pid)):
            start = perf_counter_ns()
            try:
                row = read(arg)
            except (OSError, ValueError, AttributeError, c.ArgumentError):
                row = {}
            if row:
                out[key] = [dict(timestamp_us=timestamp_us, read_ns=perf_counter_ns() - start, **row)]
            else:
                self.errors[key] += 1
        return out

    def close(self):
        try:
            self.pdh.close()
        finally:
            self.nv.close()


_SUMMARY = re.compile(
    r"per frame over ([0-9]+) frames: graphics queue ([0-9.]+) ms in ([0-9]+) kinds, "
    r"compute queue ([0-9.]+) ms in ([0-9]+) kinds, ([0-9.]+) marks not taken .*?longest stretch in ms\): "
    r"(.*?); the draws of all pipelines by their last stage")
_SAMPLE = re.compile(
    r"echantillon:([0-9]+), HNH\): ([0-9]+) frames measured of ([0-9]+) presented .*?"
    r"measured ones ([0-9]+) times on the graphics queue and ([0-9]+) on the compute queue")
_PASS = re.compile(r"(.+) ([0-9.]+) \(([0-9.]+), ([0-9.]+)\)")
_QUEUES = ('graphics', 'compute')
_STAGES = 'before fifo worker entry pre_prepare prepare ready'.split()
_FAMILIES = {
    'layer: DLSS upscale': 'dlss',
    'layer: DLSS Ray Reconstruction': 'dlss_rr',
    "layer: the present's copy": 'present_copy',
    "layer: title's waits for earlier work, recorded again": 'replayed_waits',
    "layer: title's barriers": 'barriers',
    'layer: texture uploads': 'texture_uploads',
    'layer: uploads into texture objects': 'texture_uploads',
    'layer: ray-tracing structure builds': 'rt_as',
    'list start, before a draw or dispatch': 'list_start',
    'between lists': 'all_gaps',
    'between lists: lists of one submission': 'same_submit',
    'between lists: a submission not yet sent': 'unsent',
    'between lists: a submission sent and not begun': 'sent',
    'between lists: when a submission was sent not read': 'send_unknown',
}


def _family(label):
    if label in _FAMILIES:
        return _FAMILIES[label]
    if label.startswith('between lists:'):
        for marker, category in (('after ', 'after_list'), ('read-backs', 'readback_estimate'),
                                 ('no wait put', 'sent_no_wait'), ('copy queue', 'sent_copy_wait'),
                                 ('other queue', 'sent_other_wait'), ('relay', 'sent_relay_wait'),
                                 ('several kinds', 'sent_multiple_waits')):
            if marker in label:
                return category
        return 'gap_other'
    if label.startswith('draws'):
        return 'draw'
    if label == 'dispatches' or label.startswith('compute ') or '[compute ' in label:
        return 'dispatch'
    if label.startswith('layer: '):
        if 'RCAS' in label:
            return 'rcas'
        if 'copies' in label or 'copy' in label:
            return 'copy'
        return 'layer'
    return 'unknown'


def _number(value):
    v = float(value)
    if not 0 <= v < 1e12:
        raise ValueError
    return v


def _c21(line, peak):
    integers = {k: int(v) for k, v in re.findall(r'\b([a-z_]+)=([0-9]{1,20})\b', line)}
    queue, hz = integers['queue'], integers['hz']
    if queue not in (0, 1) or not 0 <= hz <= 2**64 - 1:
        raise ValueError
    def vector(key):
        match = re.search(r'\b' + key + r'=\[([0-9, ]{1,160})\]', line)
        if not match:
            raise ValueError
        seq = list(map(int, match[1].split(',')))
        if len(seq) != 7:
            raise ValueError
        return seq
    ticks = vector('phase_ticks')
    row = dict(queue=_QUEUES[queue], hz=hz or None)
    row.update({s+'_ticks': t for s, t in zip(_STAGES, ticks)})
    if not peak:
        keys = 'candidates joins chain_cuts tail_excluded unmatched_ticks dropped_global'
        row.update({k: integers[k] for k in keys.split()})
        if row['joins'] + row['tail_excluded'] > row['candidates']:
            raise ValueError
        row['joined_unsent_us'] = sum(ticks) * 1e6 / hz if hz else None
        return row
    keys = ('window presents_at_entry runs lists boundaries wait_mask reach sent gpu_start gpu_end '
            'bracket_ns unsent_ticks')
    row.update({k: integers[k] for k in keys.split()})
    a, b = row['gpu_start'], row['gpu_end']
    gap = min(a, row['sent']) - row['reach']
    if not hz or b < a or gap <= 0 or gap != row['unsent_ticks'] or gap != sum(ticks):
        raise ValueError
    ages = vector('ages_ns')
    if ages[-1] or ages != sorted(ages, reverse=True):
        raise ValueError
    row.update({s+'_age_ns': t for s, t in zip(_STAGES, ages)})
    row.update(duration_us=(b-a)*1e6/hz, unsent_us=gap*1e6/hz,
               sent_pending_us=max(0, a-row['sent'])*1e6/hz)
    return row


class GpuLog:
    """Une instance par processus, une ligne complète par appel, sans persistance des libellés."""
    def __init__(self):
        self.report_id = self.frames = self.rejected = 0
        self._ids = {}
        self._stats = defaultdict(list)

    def feed(self, line: str | bytes, timestamp_us: int) -> dict[str, list[dict]]:
        if isinstance(line, bytes):
            if b'cardzones' not in line and b'LARP_CARD_TIMES' not in line and b'hnh c21 GPU' not in line:
                return {}
            line = line.decode('utf-8', 'replace')
        try:
            if len(line) > 65536:
                if 'cardzones' in line:
                    self.rejected += 1
                return {}
            if 'hnh c21 GPU gap v1' in line or 'hnh c21 GPU unsent v1' in line:
                peak = 'hnh c21 GPU gap v1' in line
                row = _c21(line, peak)
                # Meter::report précède la synthèse de la même fenêtre.
                row.update(timestamp_us=timestamp_us, report_id=self.report_id + 1)
                return {'gpu_timestamps' if peak else 'gpu_couverture': [row]}
            if "the card's time by what ran (LARP_CARD_TIMES)" in line:
                self.report_id += 1
                return self._summary(line, timestamp_us)
            if "the card's time sampled (LARP_CARD_TIMES=" in line:
                m = _SAMPLE.search(line)
                if not m or not self.report_id:
                    raise ValueError
                every, frames, presented, graphics, compute = map(int, m.groups())
                return {'gpu_echantillons': [dict(timestamp_us=timestamp_us, report_id=self.report_id,
                    every=every, frames=frames, presented=presented, graphics_cuts=graphics, compute_cuts=compute)]}
        except (ValueError, KeyError, OverflowError):
            self.rejected += 1
        return {}

    def _summary(self, line, stamp):
        m = _SUMMARY.search(line)
        if not m or not 0 < int(m[1]) <= 10_000_000:
            raise ValueError
        frames = int(m[1])
        parts = m[7].split('; ') if m[7] else []
        if len(parts) > 40:
            raise ValueError
        base = dict(timestamp_us=stamp, report_id=self.report_id, frames=frames)
        out = defaultdict(list)
        for queue, duration, kinds in zip(_QUEUES, (m[2], m[4]), (int(m[3]), int(m[5]))):
            out['gpu_queues'].append(dict(**base, queue=queue, kinds=kinds,
                ms_per_frame=_number(duration) if kinds else None, missed_marks_per_frame=_number(m[6])))
        tag = ' (compute queue)'
        for part in parts:
            p = _PASS.fullmatch(part)
            if not p:
                raise ValueError
            queue = _QUEUES[int(p[1].endswith(tag))]
            label = p[1].removesuffix(tag)
            if len(label) > 2048:
                raise ValueError
            family = _family(label)
            batch = self._ids.setdefault(label, len(self._ids)+1)
            key = 'gpu_temps_non_attribues' if label.startswith('between lists') else 'gpu_passes'
            out[key].append(dict(**base, queue=queue, batch_id=batch, family=family,
                ms_per_frame=_number(p[2]), stretches_per_frame=_number(p[3]), max_ms=_number(p[4])))
        self.frames += frames
        for r in out.get('gpu_passes', ()):
            self._stats[r['queue'], r['family'], r['batch_id']].append(
                (r['ms_per_frame'], frames, r['max_ms'], r['stretches_per_frame']))
        return dict(out)

    def finish(self):
        rows = []
        for (queue, family, batch), values in self._stats.items():
            total = math.fsum(d*n for d,n,_,_ in values)
            count = sum(n for _,n,_,_ in values)
            stretches = math.fsum(s*n for _,n,_,s in values)
            ms = sorted(v[0] for v in values)
            rows.append(dict(queue=queue, family=family, batch_id=batch, total_ms=total,
                observed_windows=len(ms), all_windows=self.report_id, observed_frames=count,
                all_frames=self.frames, mean_observed_ms=total/count, max_ms=max(v[2] for v in values),
                estimated_stretches=stretches, estimated_ms_per_stretch=total/stretches if stretches else None,
                p95_window_ms=ms[math.ceil(.95*len(ms))-1], p99_window_ms=ms[math.ceil(.99*len(ms))-1]))
        rows.sort(key=lambda r: (-r['total_ms'], r['batch_id'], r['queue']))
        return {'gpu_pipelines_couteux': [dict(rank=i, **r) for i,r in enumerate(rows[:50], 1)]} if rows else {}
