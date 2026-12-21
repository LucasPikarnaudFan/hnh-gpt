"""Signal local pour le profil B. Pas de socket ni de processus auxiliaire."""
import ctypes as c,ctypes.wintypes as wt, re, csv, tempfile
class Gate:
    def __init__(self,slug):
        if not re.fullmatch(r'\d{8}-\d{6}-[a-f0-9]{10}',slug):raise ValueError('Session courte invalide')
        k=self.api=c.WinDLL('kernel32',use_last_error=True)
        k.CreateEventW.argtypes=[c.c_void_p,wt.BOOL,wt.BOOL,wt.LPCWSTR]
        k.CreateEventW.restype=wt.HANDLE
        for fn in (k.SetEvent,k.CloseHandle,k.ResetEvent):fn.argtypes=[wt.HANDLE]
        c.set_last_error(0)
        self.handle=k.CreateEventW(None,False,False,'Local\\HNH-C23R2-'+slug)
        if not self.handle:raise OSError(c.get_last_error())
        if c.get_last_error()==183:
            self.api.CloseHandle(self.handle);self.handle=None;raise FileExistsError('session en cours')
    def send(self):
        if not self.handle or not self.api.SetEvent(self.handle):raise OSError('Signal de mesure')
    def pause(self):
        if self.handle:self.api.ResetEvent(self.handle)
    def close(self):
        if self.handle:self.pause();self.api.CloseHandle(self.handle);self.handle=None

def spool(tr):
    from decode_chain import COLUMNS
    tr.chain_spool=tempfile.TemporaryFile(mode='w+',encoding='utf8',newline='')
    tr.chain_writer=csv.DictWriter(tr.chain_spool,fieldnames=COLUMNS,lineterminator='\n')
    tr.chain_writer.writeheader();tr.chain_count=0;tr.chain_gap=0
def flush(tr):
    if not hasattr(tr,'chain_spool'):return
    rows=tr.tables.pop('cpu_chaine',[])
    if not rows:return
    free=max(0,2000000-tr.chain_count)
    tr.chain_writer.writerows(rows[:free])
    tr.chain_count+=min(len(rows),free)
    if len(rows)>free:tr.lost['troncature_chaine']+=len(rows)-free
    tr.chain_gap=max(tr.chain_gap,max((r['pertes']+r['manquants']for r in rows),default=0))