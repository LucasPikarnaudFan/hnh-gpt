"""HNH C23, sondes CPU Windows x64. Appeler depuis un seul fil secondaire."""
from __future__ import annotations

import ctypes as c
import re
import struct
import winreg

SCHEMAS = {
    "cpu_global": ("timestamp_us wall_us system_pct p_pct e_pct process_cpu_us "
                   "process_user_us process_kernel_us process_cores process_pct "
                   "thread_count active_threads context_switches top_thread_pct detail status").split(),
    "cpu_par_coeur": ("timestamp_us wall_us group_id logical_id core_id core_type "
                      "efficiency_class busy_pct busy_100ns total_100ns mhz max_mhz limit_mhz").split(),
    "cpu_par_fil": ("timestamp_us wall_us thread_id role cpu_us user_us kernel_us cpu_pct "
                    "context_switches state wait_reason priority affinity_group affinity_mask").split(),
}

_U32, _P = c.c_uint32, c.c_void_p
_k = c.WinDLL("kernel32")
_nt = c.WinDLL("ntdll")
_powr = c.WinDLL("powrprof")


def _bind(lib, name, result, *args):
    func = getattr(lib, name)
    func.restype, func.argtypes = result, args
    return func


_query = _bind(_nt, "NtQuerySystemInformation", _U32, _U32, _P, _U32, _P)
_power = _bind(_powr, "CallNtPowerInformation", _U32, _U32, _P, _U32, _P, _U32)
_cpusets = _bind(_k, "GetSystemCpuSetInformation", c.c_int, _P, _U32, _P, _P, _U32)
_groups = _bind(_k, "GetActiveProcessorGroupCount", c.c_ushort)
_count = _bind(_k, "GetActiveProcessorCount", _U32, c.c_ushort)
_open = _bind(_k, "OpenThread", _P, _U32, c.c_int, _U32)
_owner = _bind(_k, "GetProcessIdOfThread", _U32, _P)
_desc = _bind(_k, "GetThreadDescription", c.c_int32, _P, _P)
_affinity = _bind(_k, "GetThreadGroupAffinity", c.c_int, _P, _P)
_release = _bind(_k, "LocalFree", _P, _P)
_close = _bind(_k, "CloseHandle", c.c_int, _P)


def _topology():
    # SYSTEM_CPU_SET_INFORMATION: index local au groupe, classe Windows.
    size = _U32()
    _cpusets(None, 0, c.byref(size), None, 0)
    if not 0 < size.value <= 4_194_304:
        return {}
    buf = c.create_string_buffer(size.value)
    if not _cpusets(buf, len(buf), c.byref(size), None, 0):
        return {}
    topo = {}
    i = 0
    while i + 8 <= size.value:
        step, kind = struct.unpack_from("<II", buf, i)
        if step < 8 or i + step > size.value:
            return {}
        if kind == 0 and step >= 20:
            group, logical, core, level = struct.unpack_from("<HBB2xB", buf, i + 12)
            topo[group, logical] = (core, level)
        i += step
    if len(topo) != _count(0xffff):
        return {}
    levels = sorted({level for core, level in topo.values()})
    labels = dict(zip(levels, ("E", "P"))) if len(levels) == 2 else {}
    return {key: (core, level, labels.get(level, "U"))
            for key, (core, level) in topo.items()}


def config() -> dict:
    """Uniquement modèle générique normalisé et dénombrements, sans numéro de série."""
    vendor = model = None
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,
                             r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
            vendor = {"GenuineIntel": "Intel", "AuthenticAMD": "AMD"}.get(
                winreg.QueryValueEx(key, "VendorIdentifier")[0])
            desc = winreg.QueryValueEx(key, "ProcessorNameString")[0]
            m = re.search(r"\b(i[3579]-[0-9]{4,5}[A-Z]{0,3}|Ryzen [3579] [0-9]{4}[A-Z0-9]{0,4}|"
                          r"Ultra [579] [0-9]{3}[A-Z]{0,3})\b", desc)
            model = m.group() if m else None
    except OSError:
        pass
    topo = _topology()
    physical = {(g, core, label) for (g, _), (core, _, label) in topo.items()}
    levels = sorted({v[1] for v in topo.values()})
    return dict(model=model, vendor=vendor, logical_cpus=_count(0xffff) or None,
                physical_cores=len(physical) or None, groups=_groups() or None,
                p_cores=sum(t == "P" for _, _, t in physical) if len(levels) == 2 else None,
                e_cores=sum(t == "E" for _, _, t in physical) if len(levels) == 2 else None,
                efficiency_classes=levels)


# Noms de fils confirmés dans la couche HNH. Ne jamais renvoyer le texte source.
_ROLES = {
    "title-main": "principal", "larp-submit-ahead": "soumission",
    "larp-frame-pacer": "cadence", "hnh-dxgi": "dxgi",
    "larp-land": "fin_gpu", "larp-late-wait": "attente_differee",
    "larp-relay": "relais", "larp-value-wait": "attente_valeur",
    "dstorage store": "stockage", "larp-detile": "detuilage",
    "larp-textures": "textures", "hnh load ring": "chargement",
    "larp-upload-arenas": "transfert", "larp-upload-heaps": "transfert",
    "larp-upload-release": "liberation", "larp-memory-map": "memoire",
    "hnh-cold-ram": "memoire", "larp-driver-cache": "cache_pilote",
    "hnh-dxil-verify": "verification_shader", "larp-audio-timing": "audio",
    "larp-list-#": "traduction", "larp-pipelines-#": "pipelines",
    "larp-pipeline-blobs-#": "cache_pipeline", "hnh-pso-scan-#": "scan_pso",
    "larp XMA decoder #": "audio",
}


def _metadata(pid, tid):
    role, group, mask = "inconnu", None, None
    handle = _open(0x0800, 0, tid)  # THREAD_QUERY_LIMITED_INFORMATION
    if handle:
        try:
            if _owner(handle) == pid:
                aff = c.create_string_buffer(16)
                if _affinity(handle, aff):
                    mask, group = struct.unpack_from("<QH", aff)
                name = _P()
                if _desc(handle, c.byref(name)) >= 0 and name.value:
                    try:
                        normalized = re.sub("[0-9]+$", "#", c.wstring_at(name.value))
                        role = _ROLES.get(normalized, role)
                    finally:
                        _release(name)
        finally:
            _close(handle)
    return role, group, mask


def _load(rows, label=None):
    selected = [r for r in rows if label is None or r["core_type"] == label]
    if not selected or any(r["total_100ns"] is None for r in selected):
        return None
    return 100 * sum(r["busy_100ns"] for r in selected) / sum(r["total_100ns"] for r in selected)


def _delta(new, old):
    if old is not None and new[0] >= old[0] and new[1] >= old[1]:
        kernel, user = (new[0] - old[0]) / 10, (new[1] - old[1]) / 10
        return kernel, user, kernel + user
    return None, None, None


def _extract(buf, size, pid):
    """SYSTEM_PROCESS_INFORMATION + SYSTEM_THREAD_INFORMATION x64.

    Valider les limites, le PID propriétaire et le format avant toute utilisation.
    Les champs contenant des noms, chemins et adresses ne sont jamais décodés.
    """
    if c.sizeof(_P) != 8 or size > len(buf):
        return None
    i = 0
    while i + 256 <= size:
        step, count = struct.unpack_from("<II", buf, i)
        end = i + step if step else size
        if end > size or end < i + 256:
            return None
        if struct.unpack_from("<Q", buf, i + 80)[0] == pid:
            if i + 256 + 80 * count > end:
                return None
            birth, user, kernel = struct.unpack_from("<qqq", buf, i + 32)
            threads = {}
            for j in range(i + 256, i + 256 + 80 * count, 80):
                k, u, b, owner, tid, priority, switches, state, reason = struct.unpack_from(
                    "<qqq16xQQi4xIII", buf, j)
                if owner != pid or not 0 < tid <= 0xffffffff or min(k, u, b) < 0:
                    return None
                threads[tid, b] = (k, u, switches, state, reason, priority)
            if len(threads) != count or min(birth, kernel, user) < 0:
                return None
            return (pid, birth), (kernel, user), threads
        if step == 0:
            break
        i = end
    return None


class Cpu:
    """Le collecteur fournit un horodatage monotone en µs à chaque appel."""
    def __init__(self):
        self._topo = _topology()
        self._n = _count(0xffff)
        self._single = _groups() == 1 and 0 < self._n <= 64
        self._buf = c.create_string_buffer(1 << 20)
        self._prev_core = self._proc = self._key = self._last = None
        self._prev = {}
        self._ordinal = 0

    def close(self):
        self._buf = self._prev_core = self._proc = self._key = self._last = None
        self._prev.clear()

    def _snapshot(self, pid):
        if not 0 < pid <= 0xffffffff:
            return None
        length = _U32()
        for _ in range(3):
            buf = self._buf
            try:
                status = _query(5, buf, len(buf), c.byref(length))
                if status == 0:
                    return _extract(buf, length.value, pid)
                if status != 0xc0000004:  # STATUS_INFO_LENGTH_MISMATCH
                    return None
                new = max(len(buf) * 2, length.value + 65536)
                if new > 32 << 20:
                    return None
                self._buf = c.create_string_buffer(new)
            finally:
                # Ne conserver en mémoire aucune entrée d'un processus tiers.
                c.memset(buf, 0, len(buf))
        return None

    def _cores(self, ts, wall):
        if not self._single:
            return []
        length = _U32()
        perf = c.create_string_buffer(48 * self._n)
        current = None
        if not _query(8, perf, len(perf), c.byref(length)) and length.value == len(perf):
            current = [struct.unpack_from("<qqq", perf, 48 * i) for i in range(self._n)]
        p = c.create_string_buffer(24 * self._n)
        hz = {}
        if not _power(11, None, 0, p, len(p)):
            for idx, high, mhz, limit in struct.iter_unpack("<IIII8x", p):
                hz[idx] = (mhz or None, high or None, limit or None)
        rows = []
        if current or hz:
            for i in range(self._n):
                core, level, label = self._topo.get((0, i), (None, None, "U"))
                busy = total = pct = None
                if current and self._prev_core and wall:
                    idle, kernel, user = (a - b for a, b in zip(current[i], self._prev_core[i]))
                    if kernel >= idle >= 0 and user >= 0 and kernel + user > 0:
                        total = kernel + user
                        busy = total - idle
                        pct = 100 * busy / total
                mhz, high, limit = hz.get(i, (None, None, None))
                rows.append(dict(timestamp_us=ts, wall_us=wall, group_id=0, logical_id=i,
                                 core_id=core, core_type=label, efficiency_class=level,
                                 busy_pct=pct, busy_100ns=busy, total_100ns=total,
                                 mhz=mhz, max_mhz=high, limit_mhz=limit))
        self._prev_core = current
        return rows

    def sample(self, pid: int, timestamp_us: int, detail: bool) -> dict[str, list[dict]]:
        if self._buf is None:
            raise RuntimeError("Cpu fermé")
        ts = timestamp_us
        wall = ts - self._last if self._last is not None and ts > self._last else None
        self._last = ts
        data = self._snapshot(pid)
        cores = self._cores(ts, wall)
        g = dict.fromkeys(SCHEMAS["cpu_global"])
        g.update(timestamp_us=ts, wall_us=wall, system_pct=_load(cores),
                 p_pct=_load(cores, "P"), e_pct=_load(cores, "E"), detail=int(detail),
                 status="unavailable")
        rows = []
        if data:
            key, proc, threads = data
            continuity = bool(key == self._key and wall)
            kernel, user, cpu = _delta(proc, self._proc if continuity else None)
            equiv = cpu / wall if cpu is not None else None
            g.update(process_cpu_us=cpu, process_user_us=user, process_kernel_us=kernel,
                     process_cores=equiv, thread_count=len(threads),
                     process_pct=100 * equiv / self._n if equiv is not None and self._n else None,
                     status="ok" if cpu is not None else "baseline")
            prev = self._prev if key == self._key else {}
            self._key, self._proc, self._prev = key, proc, {}
            for identity, counters in threads.items():
                tid, _ = identity
                _, _, switches, state, reason, priority = counters
                prior = prev.get(identity)
                if prior:
                    ordinal, metadata, old = prior
                else:
                    self._ordinal += 1
                    ordinal, old = self._ordinal, None
                if not prior or detail:
                    metadata = _metadata(pid, tid)
                self._prev[identity] = ordinal, metadata, counters
                role, group, mask = metadata
                k, u, cpu = _delta(counters, old if continuity else None)
                cs = switches - old[2] if continuity and old and switches >= old[2] else None
                rows.append(dict(timestamp_us=ts, wall_us=wall, thread_id=ordinal, role=role,
                                 cpu_us=cpu, user_us=u, kernel_us=k,
                                 cpu_pct=100 * cpu / wall if cpu is not None else None,
                                 context_switches=cs, state=state,
                                 wait_reason=reason if state == 5 else None, priority=priority,
                                 affinity_group=group, affinity_mask=mask))
            valid = [r["cpu_pct"] for r in rows if r["cpu_pct"] is not None]
            if valid:
                g.update(active_threads=sum(v > 0 for v in valid), top_thread_pct=max(valid))
            changes = [r["context_switches"] for r in rows if r["context_switches"] is not None]
            if changes:
                g["context_switches"] = sum(changes)
        else:
            self._key = self._proc = None
            self._prev.clear()
        return dict(cpu_global=[g], cpu_par_coeur=cores, cpu_par_fil=rows)

