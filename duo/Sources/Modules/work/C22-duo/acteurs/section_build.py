# SPDX-License-Identifier: GPL-3.0-or-later
import pathlib,os,subprocess as sp,sys
here=pathlib.Path(__file__).resolve().parent
os.chdir(here)
def read(n):return (here/n).read_text(encoding='utf8')
def write(n,s):(here/n).write_text(s,encoding='utf8',newline='\n')
def edit(s,a,b):
    if s.count(a)!=1:raise ValueError(a)
    return s.replace(a,b)
s=read('duo_test.cpp')
s=edit(s,'#include "duo_files.hpp"','#include "duo_files.hpp"\n#include "../sections/duo_section.hpp"')
s=edit(s,'    Snapshots files(cfg);','    Section files(cfg);\n    if(!files.good()){std::puts("section not ready");return 5;}')
s=s[:s.index('    if(argc!=2')]+'    return 2;\n}\n'
write('duo_section_test.cpp',s)
sp.run(['cl.exe','/nologo','/std:c++17','/EHsc','/permissive-','/W4','/WX','/utf-8','/MD','/I../../C22-reprise-19/A2','duo_section_test.cpp','/Fe:duo_section_test.exe','/link','/INCREMENTAL:NO'],check=True)
if '--test-only' in sys.argv:sys.exit(0)
s=read('duo_host.inl')
s=edit(s,'    c22::duo::Snapshots io(*cfg);','''    c22::duo::Section io(*cfg);
    if(!io.good()){api->log("C22 duo: local relay unavailable");return;}''')
s=edit(s,'    api->log("C22 duo: isolated on-foot source bridge started");','    api->log("C22 duo: isolated shared section active");')
write('duo_section_host.inl',s)
s=read('module.py')
s=s.replace('duo_host.inl','duo_section_host.inl').replace('story_duo.cpp','story_section.cpp').replace('story_duo.obj','story_section.obj').replace('C22Duo.test.dll','C22Duo.section.dll').replace('module.txt','section.txt').replace('module.sha256','section.sha256')
s=edit(s,'#include "duo_files.hpp"','#include "duo_files.hpp"\\n#include "../sections/duo_section.hpp"')
s=edit(s,"'Construire.ps1','module.py'","'Section.ps1','section_build.py','module.py','module_section.py','../sections/duo_section.hpp','duo_section_test.cpp','duo_section_test.exe'")
write('module_section.py',s)
sp.run([sys.executable,'-B','module_section.py'],check=True)
