// SPDX-License-Identifier: GPL-3.0-or-later
// Private IPC for the cooperating local simulator and its own relay. No file I/O.
// Include after duo_files.hpp. Two fixed records, no object handles in either record.
#pragma once
#ifndef _WINDOWS_
extern "C" {
__declspec(dllimport) void* __stdcall CreateFileMappingW(void*,_SECURITY_ATTRIBUTES*,unsigned long,unsigned long,unsigned long,const wchar_t*);
__declspec(dllimport) void* __stdcall OpenFileMappingW(unsigned long,int,const wchar_t*);
__declspec(dllimport) void* __stdcall MapViewOfFile(void*,unsigned long,unsigned long,unsigned long,std::size_t);
__declspec(dllimport) int __stdcall UnmapViewOfFile(const void*);
__declspec(dllimport) void* __stdcall CreateMutexW(_SECURITY_ATTRIBUTES*,int,const wchar_t*);
__declspec(dllimport) void* __stdcall OpenMutexW(unsigned long,int,const wchar_t*);
__declspec(dllimport) unsigned long __stdcall WaitForSingleObject(void*,unsigned long);
__declspec(dllimport) int __stdcall ReleaseMutex(void*);
__declspec(dllimport) unsigned long __stdcall GetLastError();
}
#endif
namespace c22::duo {
using World=std::array<std::uint8_t,292>;
using Wide=std::array<std::uint8_t,344>;
static_assert(sizeof(Wide)==sizeof(Bytes)+sizeof(World));
inline std::optional<Record> extract(const Config& cfg,const Wide& block,Session actor,Tick now){
    Bytes b{};
    std::memcpy(b.data(),block.data(),b.size());
    return decode(cfg,b,actor,now);
}
class Mailbox {
    void* gate=nullptr;
    void* page=nullptr;
    unsigned char* slots=nullptr;
    static constexpr unsigned long size=2*sizeof(Wide);
public:
    explicit Mailbox(const Config& cfg,bool owner) {
        if(!cfg.instance||cfg.local>1)return;
        auto name=std::wstring(L"Local\\HNH.C22.v7.")+std::to_wstring(cfg.instance)+L"."+std::to_wstring(cfg.local);
        const auto mutex=name+L".gate";
        if(owner){
            gate=CreateMutexW(nullptr,0,mutex.c_str());
            if(!gate||GetLastError()==183)return;
            page=CreateFileMappingW(reinterpret_cast<void*>(-1),nullptr,4,0,size,name.c_str());
            if(!page||GetLastError()==183)return;
        }else{
            gate=OpenMutexW(0x00100001,0,mutex.c_str());
            if(!gate)return;
            page=OpenFileMappingW(6,0,name.c_str());
            if(!page)return;
        }
        slots=static_cast<unsigned char*>(MapViewOfFile(page,6,0,0,size));
    }
    Mailbox(const Mailbox&)=delete;
    Mailbox& operator=(const Mailbox&)=delete;
    ~Mailbox(){
        if(slots)UnmapViewOfFile(slots);
        if(page)CloseHandle(page);
        if(gate)CloseHandle(gate);
    }
    bool good() const {return slots!=nullptr;}
    bool transmit(bool owner,const Wide* out,Wide* in){
        if(!good())return false;
        const auto status=WaitForSingleObject(gate,0);
        if(status!=0 && status!=128)return false;
        if(status==128)std::memset(slots,0,size);
        if(out)std::memcpy(slots+(owner?sizeof(Wide):0),out->data(),sizeof(Wide));
        if(in)std::memcpy(in->data(),slots+(owner?0:sizeof(Wide)),sizeof(Wide));
        return ReleaseMutex(gate)!=0;
    }
    bool swap(bool owner,const Wide& out,Wide& in){
        return transmit(owner,&out,&in);
    }
};
enum class Feed { NoLocal, Busy, Blank, Invalid, Repeat, Fresh, Expired };
class Section {
    Config cfg;
    Mailbox box;
    Feed status=Feed::NoLocal;
    Tick local_seq=0,remote_seq=0,stamp=0,floor_stamp=0,next=0;
    std::optional<Record> saved;
    World incoming{};
public:
    explicit Section(const Config& c):cfg(c),box(c,false){}
    bool good()const{return box.good();}
    Feed feed()const{return status;}
    const World* state()const{return saved?&incoming:nullptr;}
    // Same accepted local record as state(). No extra read of the mailbox
    // and no new timestamp or extension to the wire format.
    const Record* accepted()const{return saved?&*saved:nullptr;}
    void reset(Tick now){
        Wide sink{};
        box.swap(false,Wide{},sink);
        saved.reset();floor_stamp=now;next=0;status=Feed::NoLocal;
    }
    // Two short, non-blocking copies. Never hold the IPC gate across a
    // native call. A shot or seat change can leave in this simulation tick.
    std::optional<Pose> receive(const std::optional<Local>& local,Tick now){
        if(!good()||!local||local->participant!=cfg.local||local->pose.actor!=0||!valid(local->pose)){
            reset(now);return {};
        }
        Wide remote{};
        status=Feed::Busy;
        if(box.transmit(false,nullptr,&remote)){
            const auto r=extract(cfg,remote,1,now);
            if(!r){
                status=remote[0]==0?Feed::Blank:Feed::Invalid;
                saved.reset();
            }
            else if(r->seq>remote_seq&&r->stamp>=stamp&&r->stamp>floor_stamp){
                std::memcpy(incoming.data(),remote.data()+sizeof(Bytes),incoming.size());
                saved=r;remote_seq=r->seq;stamp=r->stamp;status=Feed::Fresh;
            }else status=Feed::Repeat;
        }
        if(saved&&now>=saved->stamp&&now-saved->stamp<=250)return saved->pose;
        if(saved)status=Feed::Expired;
        saved.reset();return {};
    }
    void send(const std::optional<Local>& local,Tick now,const World& world){
        if(!good()||!local||local->participant!=cfg.local||local->pose.actor!=0||
           !valid(local->pose)||now<next||local_seq==UINT64_MAX)return;
        const auto sent=encode(cfg,Record{local->pose,++local_seq,now});
        Wide payload{};
        std::memcpy(payload.data(),sent.data(),sent.size());
        std::memcpy(payload.data()+sent.size(),world.data(),world.size());
        if(box.transmit(false,&payload,nullptr))next=now+15; // latest local sample only, network still limited to 30 Hz
    }
    std::optional<Pose> poll(const std::optional<Local>& local,Tick now,const World& world={}){
        const auto p=receive(local,now);
        send(local,now,world);
        return p;
    }
};
}
