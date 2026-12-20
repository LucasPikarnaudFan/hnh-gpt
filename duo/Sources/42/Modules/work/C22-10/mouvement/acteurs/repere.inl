// SPDX-License-Identifier: GPL-3.0-or-later
// HNH C22. Each frame draws only the admitted partner's current reading.
// No entity manipulation, waypoint or control interception.
#include "repere.hpp"
namespace repere10 {
class LocalMap {
    // Supplied 4PlayersCoop 1.1.0 Corresponding Source, ScriptHook VI
    // nativedb/db/1794606036/names/script_hashes.tsv links this style to
    // BLIP_ADD_FOR_COORDS. The entity-specific friendly style is not used.
    static constexpr auto style=static_cast<std::uint32_t>(shvi::sdk::EngineHash("blip_style_objective"));
    static_assert(style==0x1857A152u,"unexpected ScriptHook style key");
    bool logged=false;
    static void event(const char* line){if(shvi::api()&&shvi::api()->log)shvi::api()->log(line);}
    static Vec3 vec(const Point& p){return Vec3{p[0],p[1],p[2]};}
public:
    bool available()const {
        wchar_t setting[2]{};
        const auto n=GetEnvironmentVariableW(L"HNH_GPT_1942_MAP",setting,2);
        if(n&&(n!=1||setting[0]!=L'1'))return false;
        for(const char* key:{"BLIP_ADD_FOR_COORDS","SET_BLIP_COORDS","DOES_BLIP_EXIST",
                             "_IS_BLIP_ATTACHED_TO_ANY_ENTITY","GET_BLIP_COORDS","REMOVE_BLIP"}){
            if(!shvi::native_exists(key)){event("C22 duo: map unavailable, independent radar");return false;}
        }
        return true;
    }
    void fallback()const{event("C22 duo: map proof unavailable, independent radar");}
    void ready(){
        if(!logged){event("C22 duo: local coordinate marker verified");logged=true;}
    }
    std::int32_t create(const Point& at)const{
        const auto id=A::BLIP_ADD_FOR_COORDS(style,vec(at));
        return dispatched()&&id>0?id:0;
    }
    Check check(std::int32_t id,const Point& expected)const{
        const bool exists=A::DOES_BLIP_EXIST(id);
        if(!dispatched())return Check::Unavailable;
        if(!exists)return Check::Gone;
        const bool attached=A::_IS_BLIP_ATTACHED_TO_ANY_ENTITY(id);
        if(!dispatched())return Check::Unavailable;
        if(attached)return Check::Conflict;
        const auto p=A::GET_BLIP_COORDS(id);
        if(!dispatched()||!finite(p))return Check::Unavailable;
        return nearPoint(Point{p.x,p.y,p.z},expected)?Check::Ours:Check::Conflict;
    }
    bool move(std::int32_t id,const Point& at)const{
        const bool result=A::SET_BLIP_COORDS(id,vec(at));
        return dispatched()&&result;
    }
    bool erase(std::int32_t id)const{
        std::uint64_t token=static_cast<std::uint32_t>(id);
        A::REMOVE_BLIP(shvi_p2u(&token));
        if(!dispatched())return false;
        const bool exists=A::DOES_BLIP_EXIST(id);
        return dispatched()&&!exists;
    }
};
}
class Repere {
    using Cmd=shvi::ui::DrawCmd;
    using Color=shvi::ui::Color;
    using Config=c22::duo::Config;
    using Record=c22::duo::Record;
    shvi::vi::EngineBackend draw;
    repere10::LocalMap map;
    repere10::Marker<repere10::LocalMap> marker{map};
    std::string fallback;
    Cmd name{},range{},tag{},box{};
    const bool hud=shvi::native_exists("UI_DRAW_RECT")&&shvi::native_exists("UI_DRAW_TEXT");
    const bool cam=shvi::native_exists("GET_GAMEPLAY_CAM_ROT");
    const bool project=shvi::native_exists("GET_SCREEN_COORD_FROM_WORLD_COORD")&&
        shvi::native_exists("IS_ENTITY_VISIBLE")&&shvi::native_exists("IS_ENTITY_OCCLUDED");
    Tick nextLoad=0;
    bool seen=false,named=false;
    float width=.08f;
    static constexpr Color mint{104,247,218,255},peach{255,192,153,255},white{245,249,255,255};

    static bool nickname(const Config& cfg,std::string& value){
        // Fixed private session path. Like duo_files.hpp, never follow a
        // reparse point. Allow ASCII alone or one line ending, no BOM.
        if(!c22::duo::local_dir(cfg.dir))return false;
        const auto path=cfg.dir+L"\\pseudo-duo.txt";
        const auto attr=GetFileAttributesW(path.c_str());
        if(attr==0xffffffffu||(attr&(0x400u|0x10u)))return false;
        auto h=CreateFileW(path.c_str(),0x80000000u,5,nullptr,3,0x00200000u,nullptr);
        if(h==reinterpret_cast<void*>(-1))return false;
        char data[19]{};
        unsigned long bytes=0;
        const bool ok=ReadFile(h,data,19,&bytes,nullptr)!=0;
        CloseHandle(h);
        if(!ok||!bytes||bytes>=19)return false;
        if(data[bytes-1]=='\n'){
            --bytes;
            if(bytes&&data[bytes-1]=='\r')--bytes;
        }
        if(!repere10::admitted(std::string_view(data,bytes)))return false;
        value.assign(data,bytes);
        return true;
    }
    void reset(){
        marker.hide();
        if(!seen)return;
        fallback.clear();name.text.clear();range.text.clear();tag.text.clear();seen=named=false;
    }
    void sizeName(){
        tag.text=name.text;
        const shvi::ui::Style style{};
        const float span=shvi::ui::TextWidth(tag.text,1.f,tag.font,style);
        name.scale=std::min(.34f,.134f/std::max(.01f,span));
        width=.015f+span*tag.scale;
    }
    void rect(float x,float y,float w,float h,Color c){
        box.x=x;box.y=y;box.w=w;box.h=h;box.color=c;
        draw.Draw(box);
    }
    void label(Ref owned){
        // Only a visible, already ownership-checked auxiliary can get a name
        // plate. Anchor it to the same position as the existing combat strip.
        if(!project||!valid(owned)||!A::IS_ENTITY_VISIBLE(owned)||!dispatched()||
           A::IS_ENTITY_OCCLUDED(owned)||!dispatched())return;
        const auto p=A::GET_ENTITY_COORDS(owned,true);
        if(!dispatched()||!finite(p))return;
        float x=0,y=0;
        if(!A::GET_SCREEN_COORD_FROM_WORLD_COORD(Vec3{p.x,p.y,p.z+1.10f},
             shvi_p2u(&x),shvi_p2u(&y))||!dispatched()||
             !(x>.09f&&x<.91f&&y>.118f&&y<.946f))return;
        if((x>.185f&&x<.815f&&y<.40f)||(x<.285f&&y>.75f))return;
        tag.x=x;tag.y=y-.067f;
        rect(x-width*.5f,tag.y-.002f,width,.029f,{8,16,29,206});
        draw.Draw(tag);
    }
public:
    Repere(){
        box.kind=Cmd::Rect;
        name.kind=range.kind=tag.kind=Cmd::Text;
        name.font=tag.font=shvi::ui::font::Bold;
        name.scale=.34f;range.scale=.30f;tag.scale=.29f;
        name.color=tag.color=peach;range.color=white;
        name.x=range.x=.066f;name.y=.740f;range.y=.772f;
        tag.align=shvi::ui::Align::Center;
        name.text.reserve(16);tag.text.reserve(16);fallback.reserve(16);range.text.reserve(48);
    }
    void tick(const Config& cfg,const c22::Capture* local,const Record* peer,Tick now,
              Ref owned={},const unsigned char* alias=nullptr){
        if(!local||!peer||!peer->seq||cfg.local>1||peer->pose.actor!=1||
           !repere10::fresh(peer->stamp,now)||!c22::valid(peer->pose)){
            reset();return;
        }
        const auto& p=peer->pose.pos;
        marker.update(p,now);
        if(!hud)return;
        // Camera-relative radar, falling back to the local player basis.
        float fx=local->forward_x,fy=local->forward_y;
        if(cam){
            const auto view=A::GET_GAMEPLAY_CAM_ROT(2);
            if(dispatched()&&finite(view)&&std::abs(view.x)<=1.58f&&std::abs(view.z)<=6.29f){
                fx=-std::sin(view.z);fy=std::cos(view.z);
            }
        }
        repere10::Reading info{};
        if(!repere10::read(local->pos,p,fx,fy,info)){reset();return;}
        if(!seen){seen=true;fallback=cfg.local?"Joueur1":"Joueur2";}
        auto display=alias?repere10::shared(std::string_view(reinterpret_cast<const char*>(alias),16))
                          :std::string_view{};
        if(display.empty()&&!named&&now>=nextLoad){
            named=nickname(cfg,fallback);
            nextLoad=now+2000;
        }
        if(display.empty())display=fallback;
        if(std::string_view(name.text)!=display){
            name.text.assign(display.data(),display.size());
            sizeName();
        }
        char line[48]{};
        if(info.metres>=1000.f)
            std::snprintf(line,sizeof line,"%.1f km   %s   %s",double(info.metres)*.001,info.bearing,info.compass);
        else std::snprintf(line,sizeof line,"%u m   %s   %s",unsigned(info.metres+.5f),info.bearing,info.compass);
        range.text=line;
        rect(.018f,.735f,.192f,.073f,{9,16,30,219});
        rect(.018f,.735f,.0016f,.073f,mint);
        rect(.022f,.740f,.036f,.063f,{33,54,69,235});
        rect(.03955f,.744f,.0009f,.055f,{97,129,151,154});
        rect(.024f,.7707f,.032f,.0016f,{97,129,151,154});
        rect(.0381f,.7682f,.0038f,.0066f,white);
        // Radius 60 m. Beyond the streaming bubble clamp to its edge.
        const float u=.040f+.0135f*info.x,v=.7715f-.024f*info.y;
        rect(u-.0031f,v-.0055f,.0062f,.0110f,{5,12,24,250});
        rect(u-.0023f,v-.0041f,.0046f,.0082f,mint);
        draw.Draw(name);draw.Draw(range);
        if(info.metres<=60.f&&std::abs(p[2]-local->pos[2])<=8.f)label(owned);
    }
};
