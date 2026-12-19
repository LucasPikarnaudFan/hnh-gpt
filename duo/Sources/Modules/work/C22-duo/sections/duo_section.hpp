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
class Mailbox {
    void* gate=nullptr;
    void* page=nullptr;
    unsigned char* slots=nullptr;
    static constexpr unsigned long size=104;
public:
    explicit Mailbox(const Config& cfg,bool owner) {
        if(!cfg.instance||cfg.local>1)return;
        auto name=std::wstring(L"Local\\HNH.C22.v1.")+std::to_wstring(cfg.instance)+L"."+std::to_wstring(cfg.local);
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
    bool swap(bool owner,const Bytes& out,Bytes& in){
        if(!good())return false;
        const auto status=WaitForSingleObject(gate,0);
        if(status!=0 && status!=128)return false;
        if(status==128)std::memset(slots,0,size);
        std::memcpy(slots+(owner?52:0),out.data(),52);
        std::memcpy(in.data(),slots+(owner?0:52),52);
        return ReleaseMutex(gate)!=0;
    }
};
class Section {
    Config cfg;
    Mailbox box;
    Tick local_seq=0,remote_seq=0,stamp=0,floor_stamp=0,next=0;
    std::optional<Record> saved;
public:
    explicit Section(const Config& c):cfg(c),box(c,false){}
    bool good()const{return box.good();}
    void reset(Tick now){
        Bytes sink{};
        box.swap(false,Bytes{},sink);
        saved.reset();floor_stamp=now;next=0;
    }
    std::optional<Pose> poll(const std::optional<Local>& local,Tick now){
        if(!good()||!local||local->participant!=cfg.local||local->pose.actor!=0||!valid(local->pose)){
            reset(now);return {};
        }
        if(now>=next){
            Bytes remote{};
            if(local_seq==UINT64_MAX){reset(now);return {};}
            const auto sent=encode(cfg,Record{local->pose,++local_seq,now});
            if(box.swap(false,sent,remote)){
                next=now+33;
                auto r=decode(cfg,remote,1,now);
                if(!r)saved.reset();
                else if(r->seq>remote_seq&&r->stamp>=stamp&&r->stamp>floor_stamp){
                    saved=r;remote_seq=r->seq;stamp=r->stamp;
                }
            }
        }
        if(saved&&fresh(now,saved->stamp))return saved->pose;
        saved.reset();return {};
    }
};
}
