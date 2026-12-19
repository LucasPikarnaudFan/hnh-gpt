// SPDX-License-Identifier: GPL-3.0-or-later
// Include after the original coop_menu declarations and A2 auxiliary.hpp.
#pragma once
#include <array>
#include <cstdint>
#include <cstring>
#include <optional>
#include <string>
#include <limits>
#include <cmath>

#ifndef _WINDOWS_
struct _SECURITY_ATTRIBUTES;
struct _OVERLAPPED;
extern "C" {
__declspec(dllimport) unsigned long long __stdcall GetTickCount64();
__declspec(dllimport) unsigned long __stdcall GetEnvironmentVariableW(const wchar_t*, wchar_t*, unsigned long);
__declspec(dllimport) unsigned int __stdcall GetDriveTypeW(const wchar_t*);
__declspec(dllimport) unsigned long __stdcall GetFileAttributesW(const wchar_t*);
__declspec(dllimport) void* __stdcall CreateFileW(const wchar_t*,unsigned long,unsigned long,_SECURITY_ATTRIBUTES*,unsigned long,unsigned long,void*);
__declspec(dllimport) int __stdcall ReadFile(void*,void*,unsigned long,unsigned long*,_OVERLAPPED*);
__declspec(dllimport) int __stdcall WriteFile(void*,const void*,unsigned long,unsigned long*,_OVERLAPPED*);
__declspec(dllimport) int __stdcall CloseHandle(void*);
__declspec(dllimport) int __stdcall MoveFileExW(const wchar_t*,const wchar_t*,unsigned long);
__declspec(dllimport) int __stdcall DeleteFileW(const wchar_t*);
}
#endif

namespace c22::duo {
static_assert(sizeof(float)==4 && std::numeric_limits<float>::is_iec559);
using Bytes=std::array<std::uint8_t,52>;
using Tick=std::uint64_t;
struct Config{std::wstring dir; Session local; Tick instance;};
struct Record{Pose pose; Tick seq,stamp;};
constexpr Tick max_age=350;
inline bool fresh(Tick now,Tick stamp){return stamp<=now && now-stamp<=max_age;}
inline bool local_dir(const std::wstring& dir){
    if(dir.size()<4||dir.size()>230||dir[1]!=L':'||dir[2]!=L'\\'
        ||!((dir[0]>=L'A'&&dir[0]<=L'Z')||(dir[0]>=L'a'&&dir[0]<=L'z'))
        ||dir.find_first_of(L"/:*?\"<>|",3)!=std::wstring::npos)return false;
    if(GetDriveTypeW(dir.substr(0,3).c_str())!=3)return false; // fixed local drive only
    for(std::size_t i=3;i<=dir.size();){
        auto end=dir.find(L'\\',i);if(end==std::wstring::npos)end=dir.size();
        if(end<=i || dir[end-1]==L'.' || dir[end-1]==L' ')return false;
        const auto attr=GetFileAttributesW(dir.substr(0,end).c_str());
        if(attr==0xffffffffu || !(attr&0x10u) || attr&0x400u)return false;
        i=end+1;
    }
    return true;
}
inline std::optional<Config> config(){
    wchar_t d[244]{},s[22]{},role[3]{};
    const auto n=GetEnvironmentVariableW(L"C22_DUO_DIR",d,244);
    const auto m=GetEnvironmentVariableW(L"C22_DUO_INSTANCE",s,22);
    if(!n||n>230||!m||m>20||GetEnvironmentVariableW(L"C22_DUO_LOCAL",role,3)!=1||
       (role[0]!=L'0'&&role[0]!=L'1')||!local_dir(d))return {};
    Tick id=0;
    for(unsigned long i=0;i<m;++i){
        if(s[i]<L'0'||s[i]>L'9')return {};
        const auto digit=static_cast<Tick>(s[i]-L'0');
        if(id>(UINT64_MAX-digit)/10)return {};
        id=id*10+digit;
    }
    if(!id)return {};
    return Config{d,static_cast<Session>(role[0]-L'0'),id};
}
inline Bytes encode(const Config& cfg,const Record& r){
    Bytes b{'C','2','P','1',cfg.local,static_cast<Session>(cfg.local^1),r.pose.actor,r.pose.gait};
    // x64 Windows uses little-endian integers and IEEE-754 binary32.
    std::memcpy(&b[8],&cfg.instance,8);std::memcpy(&b[16],&r.seq,8);
    std::memcpy(&b[24],&r.stamp,8);std::memcpy(&b[32],r.pose.pos.data(),12);
    std::memcpy(&b[44],&r.pose.heading,4);std::memcpy(&b[48],&r.pose.speed,4);
    return b;
}
inline std::optional<Record> decode(const Config& cfg,const Bytes& b,Session actor,Tick now){
    if(cfg.local>1||actor>1||!cfg.instance||std::memcmp(b.data(),"C2P1",4)!=0
        ||b[4]!=cfg.local||b[5]!=(cfg.local^1)||b[6]!=actor)return {};
    Record r{};Tick id=0;
    std::memcpy(&id,&b[8],8);std::memcpy(&r.seq,&b[16],8);std::memcpy(&r.stamp,&b[24],8);
    std::memcpy(r.pose.pos.data(),&b[32],12);std::memcpy(&r.pose.heading,&b[44],4);
    std::memcpy(&r.pose.speed,&b[48],4);r.pose.actor=b[6];r.pose.gait=b[7];
    if(id!=cfg.instance||!r.seq||!fresh(now,r.stamp)||!valid(r.pose))return {};
    return r;
}
inline bool publish(const std::wstring& file,const Bytes& bytes){
    const auto tmp=file+L".c22part";
    // CREATE_NEW cannot overwrite an existing temporary or a link.
    auto h=CreateFileW(tmp.c_str(),0x40000000u,0,nullptr,1,0x80u,nullptr);
    if(h==reinterpret_cast<void*>(-1))return false;
    unsigned long count=0;
    const bool ok=WriteFile(h,bytes.data(),52,&count,nullptr)&&count==52;
    const bool closed=CloseHandle(h)!=0;
    if(!ok||!closed||!MoveFileExW(tmp.c_str(),file.c_str(),1)){
        DeleteFileW(tmp.c_str());return false;
    }
    return true;
}
inline std::optional<Bytes> read_exact(const std::wstring& file){
    const auto attr=GetFileAttributesW(file.c_str());
    if(attr==0xffffffffu||attr&(0x400u|0x10u))return {};
    auto h=CreateFileW(file.c_str(),0x80000000u,5,nullptr,3,0x00200000u,nullptr);
    if(h==reinterpret_cast<void*>(-1))return {};
    std::array<std::uint8_t,53> raw{};unsigned long count=0;
    const bool ok=ReadFile(h,raw.data(),53,&count,nullptr)&&count==52;
    CloseHandle(h);if(!ok)return {};
    Bytes out{};std::memcpy(out.data(),raw.data(),52);return out;
}
class Snapshots{
    Config cfg;
    std::wstring local_path,remote_path;
    Tick out_seq=0,last_seq=0,last_stamp=0,next_io=0,floor_stamp=0;
    std::optional<Record> incoming;
public:
    explicit Snapshots(const Config& c):cfg(c),local_path(c.dir+L"\\local.bin"),remote_path(c.dir+L"\\distant.bin"){}
    void reset(Tick now){incoming.reset();floor_stamp=now;next_io=0;}
    bool accept(const Bytes& b, Tick now){
        auto r=decode(cfg,b,1,now);
        if(!r||r->seq<=last_seq||r->stamp<last_stamp||r->stamp<=floor_stamp)return false;
        incoming=r;last_seq=r->seq;last_stamp=r->stamp;return true;
    }
    std::optional<Pose> current(Tick now) const{
        if(!incoming||!fresh(now,incoming->stamp))return {};
        return incoming->pose;
    }
    std::optional<Pose> poll(const std::optional<Local>& local,Tick now){
        if(!local||local->participant!=cfg.local||local->pose.actor!=0||!valid(local->pose)){
            reset(now);return {};
        }
        if(now>=next_io){
            next_io=now+50;
            if(out_seq==UINT64_MAX||!publish(local_path,encode(cfg,Record{local->pose,++out_seq,now}))){
                incoming.reset();floor_stamp=now;return {};
            }
            const auto bytes=read_exact(remote_path);
            if(bytes)accept(*bytes,now);
        }
        return current(now);
    }
};
}
