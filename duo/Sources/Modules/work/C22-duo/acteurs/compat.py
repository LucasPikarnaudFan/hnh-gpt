# SPDX-License-Identifier: GPL-3.0-or-later
# Optional scheduling advice mirrors 4PlayersCoop 1.1.0 at story_probe.cpp
# lines 3071-3072 and 4481. No modification to the host, SDK or launcher.
from pathlib import Path
import os,subprocess as sp,sys
here=Path(__file__).resolve().parent
os.chdir(here)
def read(n):return (here/n).read_text(encoding='utf-8-sig')
def write(n,s):(here/n).write_text(s,encoding='utf8',newline='\n')
def edit(s,a,b):
    if s.count(a)!=1:raise ValueError(a)
    return s.replace(a,b)

host=read('duo_host.inl')
host=edit(host,'    c22::duo::Snapshots io(*cfg);','''    c22::duo::Section io(*cfg);
    if(!io.good()){api->log("C22 duo: local relay unavailable");return;}''')
host=edit(host,'    api->log("C22 duo: isolated on-foot source bridge started");','    api->log("C22 duo: isolated section, pinned task mode");')
host=edit(host,'"VI_COOP_REQUEST_PED_REMOVAL_CONTEXT","VI_COOP_REQUEST_PED_OWNER"','"VI_COOP_REQUEST_PED_REMOVAL_CONTEXT"')
host=edit(host,'        if(!shvi::invoke<std::int32_t>(shvi_engine_hash("VI_COOP_REQUEST_PED_OWNER"))||!dispatched())return 0;', '''        // As in the original 1.1.0 script, this is a scheduling hint
        // offered by some hosts. If advertised, denial or dispatch failure
        // blocks creation. The required pin and all ownership checks stay.
        const auto request=shvi_engine_hash("VI_COOP_REQUEST_PED_OWNER");
        if(shvi::api()->native_exists(request) &&
           (!shvi::invoke<std::int32_t>(request)||!dispatched()))return 0;''')
host=edit(host,'void run_duo(){','''// These messages observe adapter results only. A failed creation can also
// return Empty, so confirmation requires an explicit retirement request.
class CycleJournal {
    bool first_pending=false, retirement_pending=false;
public:
    void observe(c22::Result result) {
        switch(result){
        case c22::Result::Requested:
            first_pending=true;
            retirement_pending=false;
            shvi::api()->log("C22 duo: creation requested");
            break;
        case c22::Result::Applied:
            if(first_pending){
                first_pending=false;
                shvi::api()->log("C22 duo: first pose applied");
            }
            break;
        case c22::Result::Removing:
            first_pending=false;
            if(!retirement_pending){
                retirement_pending=true;
                shvi::api()->log("C22 duo: retirement requested");
            }
            break;
        case c22::Result::Empty:
            first_pending=false;
            if(retirement_pending){
                retirement_pending=false;
                shvi::api()->log("C22 duo: retirement confirmed");
            }
            break;
        case c22::Result::Waiting:
        case c22::Result::Blocked:
            break;
        }
    }
};

void run_duo(){''')
host=edit(host,'    bool stopping=false,reported=false;','    CycleJournal journal;\n    bool stopping=false,reported=false;')
host=edit(host,'''        if(r==c22::Result::Requested)api->log("C22 duo: creation requested");
        if(r==c22::Result::Removing)api->log("C22 duo: retirement requested");''','''        journal.observe(r);''')
write('duo_compat_host.inl',host)
s=read('module.py')
s=s.replace('duo_host.inl','duo_compat_host.inl').replace('story_duo.cpp','story_compat.cpp').replace('story_duo.obj','story_compat.obj').replace('C22Duo.test.dll','C22Duo.compat.dll').replace('module.txt','compat.txt').replace('module.sha256','compat.sha256')
s=edit(s,'#include "duo_files.hpp"','#include "duo_files.hpp"\\n#include "../sections/duo_section.hpp"')
s=edit(s,"'Construire.ps1','module.py'","'Compat.ps1','compat.py','module.py','module_compat.py','../sections/duo_section.hpp','duo_host.inl'")
write('module_compat.py',s)
if '--sources-only' not in sys.argv:
    sp.run([sys.executable,'-B','module_compat.py'],check=True)
