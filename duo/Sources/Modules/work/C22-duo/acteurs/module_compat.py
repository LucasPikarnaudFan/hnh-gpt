# SPDX-License-Identifier: GPL-3.0-or-later
# Read only the original GPL mod and SDK headers required for the existing plugin API.
from pathlib import Path
import tempfile,hashlib,zipfile,subprocess as sp,os,sys,re
here=Path(__file__).resolve().parent
os.chdir(here)
origin=Path.home()/'Downloads/4PlayersCoop-v1.1.0-Corresponding-Source.zip'
digest=hashlib.sha256(origin.read_bytes()).hexdigest().upper()
if digest!='EC066C88432460F7BDAD643D4012C275E16D980A36BFCEBDEB80CE75AB67FF91':
    raise ValueError('4PlayersCoop 1.1.0 corresponding-source checksum mismatch')
with tempfile.TemporaryDirectory(dir=here) as d, zipfile.ZipFile(origin) as z:
    stage=Path(d)
    source=z.read('probe/story_probe.cpp').decode('utf-8-sig').splitlines()
    def lines(a,b):return '\n'.join(source[a-1:b])+'\n'
    assert 'struct CloneSlot' in lines(314,314) and 'start_spawn' in lines(1232,1232)
    assert 'shvi_plugin_load' in lines(5613,5613) and 'script_register' in lines(5625,5625)
    pieces=[(1,1),(3,3),(5,18),(119,125),(128,140),(297,370),(616,618),(628,632),(954,985),
            (996,999),(1014,1126),(1196,1221),(1232,1251)]
    dep=['probe/coop_menu.h','probe/coop_health.h','source/scripthook-vi/samples/trainer/trainer.hpp','source/scripthook-vi/samples/trainer/trainer_data.inc']
    dep+=['source/scripthook-vi/sdk/include/shvi/'+n for n in ('natives_full.hpp','natives_meta.inc','natives_vi.hpp','platform.h','shvi.h','shvi.hpp','ui.hpp','vi_ui.hpp')]
    hashes=[digest+'  4PlayersCoop-v1.1.0-Corresponding-Source.zip']
    for name in dep:
        dst=stage/(('shvi/'+Path(name).name) if '/include/shvi/' in name else Path(name).name)
        body=z.read(name)
        dst.parent.mkdir(parents=True,exist_ok=True)
        dst.write_bytes(body)
        hashes.append(hashlib.sha256(body).hexdigest()+'  '+name)
    body='// 4PlayersCoop 1.1.0 GPL-3.0-or-later, selected definitions only.\n'
    for a,b in pieces:
        body+=lines(a,b)
        if b==18:body+='#include "auxiliary.hpp"\n#include "duo_files.hpp"\n#include "../sections/duo_section.hpp"\n'
    # No per-position logging. The original task pin and activation stay intact.
    body=body.replace('    log_pos(tag, A::GET_ENTITY_COORDS(player, true));','    (void)tag; (void)player;')
    body+='#include "duo_compat_host.inl"\nvoid run(void*) { hnh_duo::run_duo(); }\n'
    # Reuse the same plugin entry and the existing run callback only.
    # Omit the original keyboard subscription and demo flag entirely.
    body+=lines(5611,5617)+lines(5625,5626)
    for forbidden in ('keyboard_register','inputBridge','LoadLibrary','GetAsyncKeyState','coopCam','g_demoEnabled','log_pos('):
        assert forbidden not in body
    (stage/'story_compat.cpp').write_text(body,encoding='utf8')
    (here/'story_compat.cpp').write_text(body,encoding='utf8')
    for f in ('duo_compat_host.inl','duo_files.hpp','story_compat.cpp','../../C22-reprise-19/A2/auxiliary.hpp','Compat.ps1','compat.py','module.py','module_compat.py','../sections/duo_section.hpp','duo_host.inl'):
        hashes.append(hashlib.sha256((here/f).read_bytes()).hexdigest()+'  '+f)
    env=dict(os.environ,TMP=str(stage),TEMP=str(stage))
    flags=['cl.exe','/nologo','/std:c++17','/EHsc','/permissive-','/W3','/utf-8','/MD','/Gy','/Gw','/Od','/c','/I'+str(stage),'/I'+str(here),'/I'+str(here.parent.parent/'C22-reprise-19/A2'),'story_compat.cpp','/Fo:story_compat.obj']
    sp.run(flags,check=True,env=env)
    sp.run(['link.exe','/nologo','/DLL','/INCREMENTAL:NO','/OPT:REF','/OPT:ICF','/DYNAMICBASE','/NXCOMPAT','/OUT:C22Duo.compat.dll','/IMPLIB:'+str(stage/'test.lib'),'story_compat.obj'],check=True,env=env)
    def dump(mode):
        return sp.check_output(['dumpbin.exe','/nologo','/'+mode,'C22Duo.compat.dll'],env=env).decode('utf-8',errors='replace')
    deps=dump('dependents')
    exports=dump('exports')
    imports=dump('imports')
    names=[v.strip() for v in deps.splitlines() if v.lower().strip().endswith('.dll') and len(v.strip().split())==1]
    assert names and all(re.fullmatch(r'(?:KERNEL32|MSVCP140(?:_\d+)?|VCRUNTIME140(?:_\d+)?|api-ms-win-crt-[0-9a-z-]+)\.dll',n,re.I) for n in names),names
    forbidden=('CreateRemoteThread','VirtualProtect','WriteProcessMemory','SetWindowsHookEx','GetAsyncKeyState','XInputGetState','LoadLibrary','WSAStartup','connect','WinHttpOpen','ShellExecute','CreateProcess')
    for name in forbidden:assert not re.search(r'\b'+name+r'\w*\b',imports),name
    assert 'shvi_plugin_load' in exports
    listing=[x.strip() for x in exports.splitlines() if 'shvi_plugin_load' in x]
    report=['mod 4PlayersCoop 1.1.0 checked','selected lines '+str(pieces)+' 5611-5617 5625-5626','deps '+', '.join(names),'export '+str(listing),'no network, keyboard, injection or loader imports from denylist','object built, test DLL linked, no load performed']
    for result in ('C22Duo.compat.dll','story_compat.obj'):
        hashes.append(hashlib.sha256((here/result).read_bytes()).hexdigest()+'  '+result)
    (here/'compat.txt').write_text('\n'.join(report)+'\n',encoding='utf8')
    (here/'compat.sha256').write_text('\n'.join(hashes)+'\n',encoding='utf8')
    print('\n'.join(report))
