"""C23 A4. Read-only Windows observations and numeric, allow-listed PC43 logs."""
from __future__ import annotations

import ctypes as c
import math
import os
import re
from ctypes import byref, sizeof

Tables = dict[str, list[dict]]
TABLES = {
    name: path for path, names in {
        '07_MEMOIRE': ('ram pagination vram_pools memoire_hote reserves allocations '
                       'transferts_directs routes_buffers copies_directes attentes_maj'),
        '08_STREAMING': ('stockage lectures requetes config_streaming chargements '
                         'decompression textures mipmaps'),
        '09_SHADERS_PIPELINES': ('statistiques_shaders statistiques_pipelines compilations '
                                 'pso_manquants blocages_pso cache_pilote variantes'),
    }.items() for name in names.split()
}
U32, U64, Size, Ptr = c.c_uint32, c.c_uint64, c.c_size_t, c.c_void_p


class _Perf(c.Structure):
    _fields_ = ([('cb', U32)] + [(n, Size) for n in
                 'commit limit peak total available cache kernel paged nonpaged page'.split()]
                + [(n, U32) for n in 'handles processes threads'.split()])


class _Mem(c.Structure):
    _fields_ = [('cb', U32), ('faults', U32)] + [(n, Size) for n in
                'peak working pp_peak pp np_peak np pagefile pagefile_peak private'.split()]


class _Mem2(_Mem):
    _fields_ = [('private_ws', Size), ('shared_commit', U64)]


class _Vm(c.Structure):
    # Optional native VM_COUNTERS_EX. Only publish values after validating the ABI.
    _fields_ = [('peak_virtual', Size), ('virtual', Size), ('faults', U32)] + [
        (n, Size) for n in 'peak working pp_peak pp np_peak np pagefile pagefile_peak private'.split()]


class _Io(c.Structure):
    _fields_ = [(n, U64) for n in 'read_ops write_ops other_ops read_B write_B other_B'.split()]


class _Double(c.Structure):
    _fields_ = [('status', U32), ('value', c.c_double)]


def _bind(lib, name, returns, *args):
    f = getattr(lib, name)
    f.argtypes, f.restype = args, returns
    return f


_windows = os.name == 'nt'
if _windows:
    _win = c.WinDLL('kernel32.dll', use_last_error=True)
    _open = _bind(_win, 'OpenProcess', Ptr, U32, U32, U32)
    _close = _bind(_win, 'CloseHandle', U32, Ptr)
    _perf = _bind(_win, 'K32GetPerformanceInfo', U32, Ptr, U32)
    _memory = _bind(_win, 'K32GetProcessMemoryInfo', U32, Ptr, Ptr, U32)
    _io = _bind(_win, 'GetProcessIoCounters', U32, Ptr, Ptr)
    _exit = _bind(_win, 'GetExitCodeProcess', U32, Ptr, Ptr)
    try:
        _vm = _bind(c.WinDLL('ntdll.dll'), 'NtQueryInformationProcess', c.c_int32,
                    Ptr, U32, Ptr, U32, Ptr)
    except (AttributeError, OSError):
        _vm = None


def _physical():
    v = _Perf()
    if not _windows or not _perf(byref(v), sizeof(v)) or not v.page:
        return {}
    return dict(total_B=v.total*v.page, available_B=v.available*v.page,
                commit_free_B=(v.limit-v.commit)*v.page,
                commit_B=v.commit*v.page, commit_limit_B=v.limit*v.page,
                commit_peak_B=v.peak*v.page, system_cache_B=v.cache*v.page,
                kernel_paged_B=v.paged*v.page, kernel_nonpaged_B=v.nonpaged*v.page,
                page_B=v.page)


def config() -> dict:
    """Snapshot of the collector host at call time. No PID, drive label or path."""
    return dict(**_physical(), source='K32GetPerformanceInfo' if _windows else None,
                process='K32GetProcessMemoryInfo, GetProcessIoCounters',
                io_scope='processus, tous types, cache inclus',
                disk_scope='PDH PhysicalDisk _Total, machine entière',
                paging_scope='PDH Memory, machine entière',
                virtual_source='ProcessVmCounters si compatible',
                missing=['résidence par ressource', 'évictions WDDM', 'fragmentation du processus',
                         'chronologie des allocations individuelles', 'durée de compilation pure',
                         'latence physique par fichier', 'décompression par requête'])


_COUNTERS = {
    'pages_in_s': r'\Memory\Pages Input/sec',
    'pages_out_s': r'\Memory\Pages Output/sec',
    'page_reads_s': r'\Memory\Page Reads/sec',
    'page_writes_s': r'\Memory\Page Writes/sec',
    'page_file_pct': r'\Paging File(_Total)\% Usage',
    'disk_read_Bps': r'\PhysicalDisk(_Total)\Disk Read Bytes/sec',
    'disk_write_Bps': r'\PhysicalDisk(_Total)\Disk Write Bytes/sec',
    'disk_reads_s': r'\PhysicalDisk(_Total)\Disk Reads/sec',
    'disk_writes_s': r'\PhysicalDisk(_Total)\Disk Writes/sec',
    'disk_read_s': r'\PhysicalDisk(_Total)\Avg. Disk sec/Read',
    'disk_write_s': r'\PhysicalDisk(_Total)\Avg. Disk sec/Write',
    'disk_queue': r'\PhysicalDisk(_Total)\Current Disk Queue Length',
    'disk_avg_queue': r'\PhysicalDisk(_Total)\Avg. Disk Queue Length',
}


class _Pdh:
    """System counters kept separate from process totals and never interpolated."""
    def __init__(self):
        self.q, self.handles, self.last = Ptr(), {}, None
        lib = c.WinDLL('pdh.dll')
        create = _bind(lib, 'PdhOpenQueryW', U32, Ptr, Size, Ptr)
        add = _bind(lib, 'PdhAddEnglishCounterW', U32, Ptr, c.c_wchar_p, Size, Ptr)
        self.collect = _bind(lib, 'PdhCollectQueryData', U32, Ptr)
        self.value = _bind(lib, 'PdhGetFormattedCounterValue', U32, Ptr, U32, Ptr, Ptr)
        self.release = _bind(lib, 'PdhCloseQuery', U32, Ptr)
        if create(None, 0, byref(self.q)) == 0:
            for name, path in _COUNTERS.items():
                h = Ptr()
                if add(self.q, path, 0, byref(h)) == 0:
                    self.handles[name] = h

    def close(self):
        if self.q:
            self.release(self.q)
            self.q = Ptr()

    def sample(self, t, detail):
        if not self.q or not self.handles:
            return {}
        gap = t - self.last if self.last is not None else None
        if gap is not None and 0 <= gap < (1_000_000 if detail else 2_000_000):
            return {}
        if self.collect(self.q):
            self.last = None
            return {}
        self.last = t
        if gap is None or gap <= 0:
            return {}
        result = {}
        value = _Double()
        for key, h in self.handles.items():
            # PDH_FMT_DOUBLE | PDH_FMT_NOCAP100. Only VALID_DATA or NEW_DATA.
            if not self.value(h, 0x8200, None, byref(value)) and value.status in (0, 1):
                if math.isfinite(value.value) and value.value >= 0:
                    result[key] = value.value
        for side in ('read', 'write'):
            if not result.get('disk_'+side+'s_s'):
                result.pop('disk_'+side+'_s', None)
        out = {}
        for table, disk in (('lectures', True), ('pagination', False)):
            row = {k: v for k, v in result.items() if k.startswith('disk_') == disk}
            if row:
                out[table] = [dict(timestamp_us=t, start_us=t-gap, interval_us=gap, **row)]
        return out


def _process(h):
    v = _Mem2()
    extra = _memory(h, byref(v), sizeof(v)) and v.cb == sizeof(v)
    if not extra:
        v = _Mem()
        if not _memory(h, byref(v), sizeof(v)):
            return {}
    result = dict(working_B=v.working, working_peak_B=v.peak, private_B=v.private,
                  private_peak_B=v.pagefile_peak, page_faults_total=v.faults)
    if extra:
        result.update(private_working_B=v.private_ws, shared_commit_B=v.shared_commit)
    if _vm and sizeof(Ptr) == 8:
        vm, returned = _Vm(), U32()
        if (_vm(h, 3, byref(vm), sizeof(vm), byref(returned)) == 0 and
                returned.value == sizeof(vm) and vm.peak_virtual >= vm.virtual >= vm.private > 0):
            result.update(virtual_B=vm.virtual, virtual_peak_B=vm.peak_virtual)
    return result


def _io_row(t, raw, previous):
    row = dict(timestamp_us=t)
    gap = t-previous[0] if previous else 0
    valid = gap > 0 and all(raw[n] >= previous[1][n] for n in raw)
    for key, val in raw.items():
        kind, unit = key.split('_')
        row[kind+'_total_'+unit] = val
        if valid:
            row[key] = val - previous[1][key]
    if valid:
        row.update(start_us=t-gap, interval_us=gap)
        for kind in ('read', 'write', 'other'):
            n = row[kind+'_ops']
            size = row[kind+'_B']
            row[kind+'_Bps'] = size*1_000_000/gap
            if n:
                row[kind+'_mean_B'] = size/n
    return row


class Memory:
    """One instance per session. No log access, process writes or GPU calls."""
    def __init__(self):
        self._pdh = self._pid = self._h = self._prev_io = self._prev_ram = None
        self._workers = {}
        self._groups = {}

    def prepare(self):
        """Call before launching the game to move one-off PDH setup off the timeline."""
        if self._pdh is None and _windows:
            try:
                self._pdh = _Pdh()
            except (OSError, AttributeError):
                self._pdh = False

    def _release_process(self):
        if self._h:
            _close(self._h)
        self._pid = self._h = self._prev_io = self._prev_ram = None

    def close(self):
        self._release_process()
        self._workers.clear()
        self._groups.clear()
        if self._pdh:
            self._pdh.close()
        self._pdh = None

    def sample(self, pid: int, timestamp_us: int, detail: bool) -> Tables:
        if not _windows:
            return {}
        if pid != self._pid:
            self._release_process()
            self._pid = pid
        if not self._h and 0 < pid < (1 << 32):
            # PROCESS_QUERY_INFORMATION, then QUERY_LIMITED_INFORMATION. No VM_READ.
            self._h = _open(0x0400, 0, pid) or _open(0x1000, 0, pid)
        t = timestamp_us
        result = {}
        ram = _physical()
        state = U32()
        if self._h and _exit(self._h, byref(state)) and state.value == 259:
            proc = _process(self._h)
            if proc:
                if self._prev_ram and t > self._prev_ram[0]:
                    prev, faults = self._prev_ram
                    if proc['page_faults_total'] >= faults:
                        proc.update(page_faults=proc['page_faults_total']-faults,
                                    fault_interval_us=t-prev)
                self._prev_ram = (t, proc['page_faults_total'])
                ram.update(proc)
            io = _Io()
            if _io(self._h, byref(io)):
                raw = {name: getattr(io, name) for name, _ in _Io._fields_}
                result['stockage'] = [_io_row(t, raw, self._prev_io)]
                self._prev_io = t, raw
        if ram:
            result['ram'] = [dict(timestamp_us=t, **ram)]
        self.prepare()
        if self._pdh:
            result.update(self._pdh.sample(t, detail))
        return result

    def feed(self, line: str, timestamp_us: int) -> Tables:
        m = _EVENT.match(line)
        if not m:
            return {}
        mod, body = m.groups()
        if mod == 'hnh_chargements':
            return _g0(body, timestamp_us, self._workers)
        if mod == 'pipeline::make' and body.startswith('pipeline: stall on draw/dispatch '):
            return _stall(body, timestamp_us, self._groups)
        return _parse(mod, body, timestamp_us)

    def finish(self) -> Tables:
        # All rows are emitted immediately. No synthetic tail in a partial log.
        return {}


_EVENT = re.compile(r'^(?:[0-9TZ:.-]+\s+(?:INFO|WARN|ERROR|DEBUG)\s+)?'
                    r'(?:larp_gpu|larp_hle::modules)::([a-z0-9_:]+): (.*)')
_FIELD = re.compile(r'(?<!\S)([a-z][a-z0-9_]*)=(?:Some\((-?[0-9]{1,20})\)|'
                    r'(-?[0-9]{1,20}(?:\.[0-9]{1,10})?|true|false))(?=\s|$)')


def _fields(text, allowed):
    names = set(allowed.split())
    out = {}
    for k, maybe, value in _FIELD.findall(text):
        if k not in names:
            continue
        v = maybe or value
        if v in ('true', 'false'):
            out[k] = int(v == 'true')
        elif '.' in v:
            out[k] = float(v)
        else:
            out[k] = int(v)
    return out


def _emit(table, t, row, event=None):
    if not row:
        return {}
    return {table: [dict(timestamp_us=t, **({'event': event} if event else {}), **row)]}


# The first listed field is required. Event names are constants, never free text.
_RULES = {
    'hnh_mips': [
        ('hnh mip cache ', 'mipmaps', None,
         'requests reuse hit_shown hit_kept promoted hit_promoted hit_kept_bytes reserve '
         'lod_down lod_up lost_levels gained_levels return_12 return_cached evicted evicted_bytes')],
    'heapfeed::direct': [
        ('hnh feed reveil ', 'attentes_maj', None,
         'frames waits wait_ns max_ns over_300us timeout_or_fallback')],
    'une_copie': [
        ('hnh buffer routes ', 'routes_buffers', None,
         'uploaded owned fed mirrored small large no_bar no_budget map_failed mapped')],
    'cardmem': [
        ('hnh c33 memory cumulative ', 'allocations', 'ram_hote',
         'pc_total_mib stream_requested ram_requested deferred allowed low_ticks cold_retired_mib '
         'pc_free_mib pc_upload_mib pc_readback_mib pc_copies_mib pc_geometry_mib pc_bind_mib'),
        ('streaming pressure: ', 'textures', 'pression', 'level pool_mb budget_mb refused shortage card_over')],
    'poolheap': [
        ('hnh alias pool ', 'allocations', 'alias',
         'layouts share_off share_on last_members last_own_mib last_heaps_mib textures buffers '
         'late unlike refused tiles busy no_heap')],
    'heaps': [
        ('hnh c35 gpu cumulative ', 'allocations', 'c35', 'starter full tails tail_bytes'),
        ('hnh c31 vram cumulative ', 'allocations', 'c31', 'exact smaller')],
    'xmem': [
        ('xmem: reserved low address space ', 'allocations', 'reservation_basse', 'mb'),
        ('XMemVirtualAlloc: reserved 32-bit title placeholder ', 'allocations', 'reservation', 'size')],
    'mips::c29_stream': [
        ('hnh c29 stream cumulative ', 'textures', 'preparation',
         'scans calm busy skipped_heap_visits prepared prepared_bytes')],
    'texevents': [
        ('textures: views start at the first level ', 'textures', 'premier_niveau_rempli', 'on')],
    'mip_bias': [('hnh 1942 repeating surface filter applied ', 'textures', 'filtre', 'tier')],
    'dstorage': [
        ('hnh pc43 streaming budget ', 'config_streaming', 'budget', 'baseline selected retained_mib'),
        ('dstorage: workers ', 'config_streaming', 'ouvriers', 'workers requested'),
        ('hnh c21 mip cumulative ', 'textures', 'destinations',
         'complete failed eligible direct retry saved_copy_bytes raw_dest_b zlib_dest_b bc_dest_b '
         'both_dest_b started queue_max_us queue_p95_hi_us')],
    'dstorage::c35_io': [
        ('hnh c35 io reader leases enabled ', 'config_streaming', 'lecteurs', 'slots')],
    'dstorage::store': [
        ('dstorage store: new ', 'config_streaming', 'cache_neuf', 'emptied_mb'),
        ('dstorage store: read ', 'config_streaming', 'cache_existant',
         'entries mb cap_gb bad_records torn_index_bytes unindexed_data_bytes')],
    'dstorage::inflate_cache': [
        ('dstorage: decoded zlib working set ', 'config_streaming', 'cache_zlib', 'mb'),
        ('dstorage: zlib reuse ', 'config_streaming', 'reutilisation', 'requests memory hits reused_mb')],
    'dstorage::scratch': [
        ('hnh c31 ram worker cumulative ', 'config_streaming', 'memoire_ouvrier',
         'loans served_bytes largest_growth_bytes')],
    'pipeline::make::gpt196': [
        ('hnh c31 pso ', 'compilations', None,
         'local_count enabled no_color mesh local_us other_count other_us'),
        ('hnh gpt1919 unavailable pipeline lookups ', 'pso_manquants', None,
         'terminal compute variant geometry zero_targets other')],
    'pipeline::make': [
        ('host pipeline workers: in-world ', 'statistiques_pipelines', 'plafond', 'in_world_cap logical'),
        ('host pipeline workers: started ', 'statistiques_pipelines', 'ouvriers',
         'workers while_held logical ram_gib avail_phys_mb'),
        ('hnh pc43 parallel replay filter ', 'statistiques_pipelines', 'filtre',
         'records workers kept scan_us'),
        ('hnh c31 startup ', 'statistiques_pipelines', 'liste', 'records listed_us containers'),
        ('hnh c35 pso startup ', 'statistiques_pipelines', 'soumission',
         'candidates accepted locks grouped_savings single_guard filtered synchronous submit_us'),
        ("pipelines: those of the title's creations ", 'statistiques_pipelines', 'prechargement',
         'listed drawn_only selected stored_shaders queued quad_mask_variants drawn_preloads '
         'their_target_sets without_a_stored_shader ms'),
        ('pipelines: startup queue drained', 'statistiques_pipelines', 'file_videe',
         'made skipped_with_blob manifest_skipped kept_compute kept_preloaded preload_ram_skipped'),
        ("pipelines: the title's render phases are built", 'statistiques_pipelines', 'phases',
         'queued_at_its_start ms skipped_with_blob manifest_skipped kept_compute kept_preloaded preload_ram_skipped'),
        ('pipelines: briefly deferring ', 'statistiques_pipelines', 'pression_ram', 'physical_mb')],
    'pipeline': [
        ('shader translations: shed DXIL blobs ', 'statistiques_shaders', 'liberation', 'count freed_mb')],
    'shader_replace': [
        ('shader replacements: folder read ', 'variantes', 'inventaire',
         'usable with_structure_views with_interface refused')],
    'drivercache': [
        ('driver shader cache: startup RAM pressure check finished ', 'cache_pilote', 'pression',
         'look retried before_commit_physical_mb after_commit_physical_mb elapsed_ms')],
}


_POOLS = {
    'Streamed': 'streamed textures', 'Textures': 'texture objects', 'Copies': 'title memory copies',
    'FedHeap': 'fed graphics heap', 'Geometry': 'geometry pieces', 'RayTracing': 'ray tracing',
    'Bind': 'bind scratch, tables', 'FrameGen': 'frame generation', 'Sharpen': 'sharpening',
    'RayReconstruction': 'ray reconstruction', 'Upload': 'upload, staging', 'ReadBack': 'read-backs',
    'Diagnostics': 'diagnostics', 'AliasPool': 'alias pool, shared',
}
_POOL = re.compile(r'\b(' + '|'.join(_POOLS) + r') ([0-9]{1,20})\b')
_LANES = ('card', 'upload', 'readback', 'shared', 'tiles')
_ARRAY = re.compile(r'\b(mib|idle|waits|us)=\[([0-9]{1,20}(?:, [0-9]{1,20}){4})\]')


def _parse(mod, line, t):
    for prefix, table, event, allowed in _RULES.get(mod, ()):
        if line.startswith(prefix):
            row = _fields(line, allowed)
            return _emit(table, t, row, event) if allowed.split(' ', 1)[0] in row else {}
    if mod == 'dstorage::inflate_cache' and line.startswith('hnh zlib cache '):
        row = _fields(line, 'requests hits held_bytes target_mib free_mib')
        if 'requests' in row and 'hits' in row:
            if row['requests'] >= row['hits'] >= 0:
                row['misses'] = row['requests']-row['hits']
                if row['requests']:
                    row['hit_pct'] = 100*row['hits']/row['requests']
            return _emit('requetes', t, row)
    if mod == 'dstorage' and line.startswith('dstorage: zlib streams inflated with libdeflate '):
        return _emit('config_streaming', t, {'libdeflate': 1}, 'decodeur')
    if mod == 'heaps' and line.startswith('hnh memory lanes '):
        row = _fields(line, 'split gates direct fallback transfer_empty_mib shared_heap_mib')
        for field, array in _ARRAY.findall(line):
            for lane, value in zip(_LANES, array.split(', ')):
                unit = {'idle': 'idle_mib', 'us': 'wait_us'}.get(field, field)
                row[lane+'_'+unit] = int(value)
        if 'card_mib' in row:
            return _emit('reserves', t, row)
    if mod == 'cardmem' and line.startswith('card memory summary '):
        row = _fields(line, 'free_in_layer_heaps_mb card_mb budget_mb target_mb budget_samples '
                            'over_target_samples at_budget_samples min_headroom_mb window_refused '
                            'heaps_mb taken_mb kept_mb moved moved_mb dropped no_room pool_mb '
                            'pool_budget_mb refused level pipelines')
        if 'card_mb' not in row:
            return {}
        row.update({name.lower()+'_mib': int(n) for name, n in _POOL.findall(line)})
        if 'taken_mb' in row and row.get('heaps_mb', -1) >= row['taken_mb']:
            row['heap_free_mib'] = row['heaps_mb']-row['taken_mb']
        return _emit('vram_pools', t, row)
    if mod == 'pipeline::blobs' and line.startswith(('pipelines: startup cache reuse ',
                                                    'pipelines: render phases cache reuse ')):
        event = 'demarrage' if line.startswith('pipelines: startup') else 'phases'
        row = _fields(line, 'shader_hits shader_misses shader_store_failures loaded_with_blob '
                            'made_without no_entry damaged refused written pending_writes write_failed '
                            'no_blob_from_host not_kept_no_room gpt193_pipe uncopied_payload_bytes')
        for name, a, b in (('shader_hit_pct', 'shader_hits', 'shader_misses'),
                           ('blob_use_pct', 'loaded_with_blob', 'made_without')):
            if a in row and b in row and row[a]+row[b] > 0:
                row[name] = 100*row[a]/(row[a]+row[b])
        return _emit('statistiques_shaders', t, row, event)
    if mod == 'shader_replace' and line.startswith('shader replaced '):
        # Stage is a fixed category. Do not retain a path, identifier, payload or shader hash.
        stage = re.search(r' stage="(compute|pixel|vertex|mesh|domain|hull|geometry|amplification)"', line)
        row = _fields(line, 'size heap_structures')
        if stage:
            row['stage'] = stage[1]
        return _emit('variantes', t, row, 'substitution')
    if mod == 'hostmem':
        return _hostmem(line, t)
    if mod in ('heapfeed::direct', 'shadow::objdirect', 'une_copie', 'drivercache'):
        return _sentences(mod, line, t)
    return {}


_NUMBER = re.compile(r'\b[0-9]{1,20}(?:\.[0-9]{1,10})?\b')
_CACHE = re.compile(
    r'driver shader cache \(LARP_DRIVER_CACHE_TRIM\), look ([0-9]+) of ([0-9]+): '
    r'([0-9]+) views of ([0-9]+) MB mapped; new views ([0-9]+) (.{1,140}?); '
    r'pieces skipped as the range was no longer that view ([0-9]+) \(must be 0\); ([0-9]+) ms')


def _sentences(mod, line, t):
    if mod == 'drivercache':
        m = _CACHE.match(line[:512])
        if m and all(len(m[i]) <= 20 for i in (1, 2, 3, 4, 5, 7, 8)):
            row = dict(look=int(m[1]), checks=int(m[2]), views=int(m[3]), mapped_mib=int(m[4]),
                       new_views=int(m[5]), skipped=int(m[7]), elapsed_ms=int(m[8]))
            if m[6] in ('trimmed from working set', 'already trimmed'):
                row['trimmed'] = 1
            elif m[6].startswith('with '):
                row['trimmed'] = 0
            return _emit('cache_pilote', t, row, 'vues')
    if mod == 'une_copie' and line.startswith('one copy (HNH M1, LARP_HNH_UNE_COPIE=1): '):
        names = 'mapped_mib made swapped refused shader_ranges absent again'.split()
        vals = _NUMBER.findall(line.split(': ', 1)[1])
        if len(vals) == len(names) and all(v.isdigit() for v in vals):
            return _emit('copies_directes', t, dict(zip(names, map(int, vals))))
    if mod == 'heapfeed::direct' and line.startswith('the fed graphics heap written in place '):
        names = 'direct_n direct_MB pending_n pending_MB in_flight_n in_flight_MB direct_pct'
        event = 'tas'
    elif mod == 'shadow::objdirect' and line.startswith('buffer objects written in place '):
        names = 'direct_n direct_MB queued_n queued_MB direct_pct'
        event = 'objet'
    else:
        return {}
    values = _NUMBER.findall(line.partition('per frame: ')[2])
    if len(values) == len(names.split()) and '% in place' in line:
        return _emit('transferts_directs', t, dict(zip(names.split(), map(float, values))), event)
    return {}


def _stall(line, t, groups):
    row = _fields(line, 'ms rts frame made_here being_made')
    if 'ms' not in row:
        return {}
    if 'frame' in row:
        row['source_frame'] = row.pop('frame')
    kind = re.search(r' kind="(graphics_depth|graphics_no_depth|compute|bake)"', line)
    if kind:
        row['kind'] = kind[1]
    shaders = re.search(r' shaders=\[([a-z0-9, ]{1,512})\]', line)
    if shaders:
        # A shader combination can describe many PSOs. Its ordinal is not a pipeline ID.
        key = shaders[1]
        row['shader_group'] = groups.setdefault(key, len(groups)+1)
    return _emit('blocages_pso', t, row)


_G0_FIELDS = (
    'dt_ms duree_s images demarrage lu_mo lu_ms ds_lu_mo ds_lu_ms fic_lu_mo fic_lu_ms fic_n '
    'inflate_ms bcpack_ms requetes ouvriers_ms lots lot_moy_ms lot_max_ms attente_ds_ms '
    'sondages attente_pleine_ms attente_fermeture_ms attente_jeu_ms attente_jeu_max_ms '
    'attente_image_ms file_max en_cours_max')
_G0_ROLES = re.compile(r'([PESFWQ]{0,6})\.([0-9]{1,10}):(.+)')
_G0_WORK = 'dslu dsms fic ficmo ficms inf bcp req reqms ads apl afe son'


def _g0(line, t, workers):
    if not line.startswith(('hnh chargement image ', 'hnh chargement 5s ')):
        return {}
    scope = 'image' if line.startswith('hnh chargement image ') else '5s'
    head, _, parts = line.partition(' fils=')
    row = _fields(head, _G0_FIELDS)
    if ('dt_ms' if scope == 'image' else 'duree_s') not in row:
        return {}
    row['scope'] = scope
    if 'duree_s' in row and row['duree_s'] > 0 and 'lu_mo' in row:
        row['read_MBps'] = row['lu_mo']/row['duree_s']
    if row.get('fic_n', 0) > 0 and 'fic_lu_ms' in row:
        row['fic_avg_ms'] = row['fic_lu_ms']/row['fic_n']
    out = _emit('chargements', t, row)
    for data in parts.split('|', 64)[:64]:
        m = _G0_ROLES.fullmatch(data)
        if not m:
            continue
        rec = _fields(m[3].replace(',', ' '), _G0_WORK)
        if not rec:
            continue
        i = workers.setdefault(m[2], len(workers)+1) if m[2] != '0' else 0
        out.setdefault('decompression', []).append(dict(
            timestamp_us=t, scope=scope, worker_id=i, roles=m[1], **rec))
    return out


_HOST = re.compile(
    r"the layer's memory on the host device, MB(, as the card's use passes its budget)?: "
    r"on the card ([0-9]{1,20}): ([^;]*); free in the layer's heaps there ([0-9]{1,20}) "
    r"\(of it in the streamed textures' heaps ([0-9]{1,20})\); in the PC's memory "
    r"([0-9]{1,20}): ([^;]*); free in the layer's heaps there ([0-9]{1,20}); ")
_HOST_FIELDS = [
    (r'kept mip textures (\d+)', 'kept_mib'),
    (r"own memory in use (\d+) of a budget of (\d+), the PC's shared with the card in use (\d+) of (\d+)",
     'local_mib local_budget_mib shared_mib shared_budget_mib'),
    (r'in no pool \([^)]*\): (-?\d+)', 'unattributed_mib'),
    (r"write-combined heap: (\d+) of (\d+) handed out, its largest allocation (\d+)",
     'wc_used_mib wc_size_mib wc_largest_mib'),
    (r'committed for it (\d+) \(at most (\d+)\), (\d+) pages committed for an access outside an '
     r'allocation, (\d+) commits refused, ([0-9.]+) commits \(([0-9.]+) ms\) and '
     r'([0-9.]+) decommits \(([0-9.]+) ms\) a frame',
     'wc_commit_mib wc_peak_mib wc_outside_pages wc_refused commits_frame commit_ms_frame '
     'decommits_frame decommit_ms_frame'),
    (r"by class: cache (\d+), placeable (\d+), the title's streaming (\d+), required (\d+)",
     'cache_mib placeable_mib streaming_mib required_mib'),
    (r"streamed textures' heaps: (\d+) blocks \((\d+) MB pooled, (\d+) MB of them taken\), "
     r"(\d+) MB in heaps of one texture", 'blocks pooled_mib taken_mib dedicated_mib'),
    (r'since the last line: (\d+) of (\d+) looks over the target, (\d+) kept textures dropped for '
     r'it \((\d+) MB\), (\d+) textures placed in a heap made past it, (\d+) given a heap of their '
     r'own; of (\d+) streamed textures placed (\d+) on 4 KiB, (\d+) MB less than at 64 KiB',
     'over_target checks dropped dropped_mib past_target individual placed placed_small saved_mib'),
    (r'(\d+) objects not counted', 'objects_untracked'),
]


def _hostmem(line, t):
    m = _HOST.match(line)
    if not m:
        return {}
    row = dict(crossing=int(bool(m[1])), card_mib=int(m[2]), card_free_mib=int(m[4]),
               stream_free_mib=int(m[5]), pc_mib=int(m[6]), pc_free_mib=int(m[8]))
    for segment, pools in (('card_', m[3]), ('pc_', m[7])):
        for key, name in _POOLS.items():
            amount = re.search(r'\b'+re.escape(name)+r' ([0-9]{1,20})\b', pools)
            if amount:
                row[segment+key.lower()+'_mib'] = int(amount[1])
    for pattern, names in _HOST_FIELDS:
        match = re.search(pattern, line, re.ASCII)
        if match and all(re.fullmatch(r'-?[0-9]{1,20}(?:\.[0-9]{1,10})?', v) for v in match.groups()):
            row.update(zip(names.split(), (float(v) if '.' in v else int(v) for v in match.groups())))
    return _emit('memoire_hote', t, row)
