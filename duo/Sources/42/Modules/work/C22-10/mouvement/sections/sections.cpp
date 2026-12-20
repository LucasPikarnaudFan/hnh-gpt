// SPDX-License-Identifier: GPL-3.0-or-later
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "../acteurs/slot_state.inc"
#include "auxiliary.hpp"
#include "../acteurs/duo_files.hpp"
#include "duo_section.hpp"
#include <iostream>
using namespace c22::duo;
static int nib(char c){return c>='0'&&c<='9'?c-'0':c>='a'&&c<='f'?c-'a'+10:-1;}
int main(){
    const auto c=config();
    if(!c)return 2;
    Mailbox page(*c,true);
    if(!page.good())return 3;
    // Per-session waitable timer only, no system-wide timer change or busy spin.
    // 0x2 corresponds to CREATE_WAITABLE_TIMER_HIGH_RESOLUTION on modern Windows.
    HANDLE timer=CreateWaitableTimerExW(nullptr,nullptr,0x2,TIMER_MODIFY_STATE|SYNCHRONIZE);
    char line[2*sizeof(Wide)+3];
    std::cout<<"ready"<<std::endl;
    while(std::cin.getline(line,sizeof(line))){
        if(std::strcmp(line,"quit")==0)break;
        if(line[0]=='@'){
            unsigned us=0;
            if(std::strlen(line)>6||!line[1])return 4;
            for(const char* x=line+1;*x;++x){
                if(*x<'0'||*x>'9')return 4;
                us=us*10+unsigned(*x-'0');
            }
            if(us<100||us>20000)return 4;
            LARGE_INTEGER due{};due.QuadPart=-10LL*us;
            const bool precise=timer&&SetWaitableTimer(timer,&due,0,nullptr,nullptr,FALSE)&&
                   WaitForSingleObject(timer,75)==WAIT_OBJECT_0;
            std::cout<<(precise?"tick":"fallback")<<std::endl;
            continue;
        }
        Wide in{},out{};
        if(std::strcmp(line,"-")!=0){
            if(std::strlen(line)!=2*out.size())return 4;
            for(std::size_t i=0;i<out.size();i++){
                const auto a=nib(line[2*i]),b=nib(line[2*i+1]);
                if(a<0||b<0)return 5;
                out[i]=static_cast<unsigned char>(a*16+b);
            }
            if(!extract(*c,out,1,GetTickCount64()))out={};
        }
        if(!page.swap(true,out,in)){std::cout<<"busy"<<std::endl;continue;}
        const auto now=GetTickCount64();
        std::cout<<now<<" ";
        if(!extract(*c,in,0,now))std::cout<<'-';
        else {
            // One buffered write per record instead of two insertions per byte.
            constexpr char h[]="0123456789abcdef";
            char encoded[2*sizeof(Wide)];
            auto* p=encoded;
            for(auto v:in){*p++=h[v>>4];*p++=h[v&15];}
            std::cout.write(encoded,sizeof(encoded));
        }
        std::cout<<std::endl;
    }
    if(timer)CloseHandle(timer);
    Wide ignored{};page.swap(true,Wide{},ignored);
    return 0;
}
