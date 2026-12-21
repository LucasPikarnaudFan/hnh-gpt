from pathlib import Path
import sys,ctypes,traceback
ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(),0x40)
p=Path(sys.argv[0]).resolve().parent
try:
    import runtime23
    if sys.argv[1]=='probe':sys.exit(runtime23.probe(p,*sys.argv[2:]))
    if sys.argv[1]=='capture':
        mode,secs,key,series,api=sys.argv[2:]
        runtime23.capture(p,mode,int(secs),int(key),series,api)
    elif sys.argv[1]=='replay':
        from export23 import export
        t=runtime23.historical(Path(sys.argv[2]),Path(sys.argv[3]))
        export(t,dict(replay=True,target_s=1800,mode='archives',series='X',api='dx12',fin='archives'),p)
    else:raise ValueError()
except Exception as error:
    (p/'erreur.txt').write_text('Collecte interrompue. Données locales conservées. '+type(error).__name__,encoding='utf8')
    (p/'diagnostic-local.txt').write_text(traceback.format_exc(),encoding='utf8')
    raise