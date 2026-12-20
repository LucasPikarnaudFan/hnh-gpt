// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No handle or command is derived from these values.
#pragma once
namespace repere10 {
constexpr bool admitted(std::string_view text) noexcept {
    if(text.empty()||text.size()>16)return false;
    for(char c:text){
        if(!((c>='A'&&c<='Z')||(c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='-'||c=='_'))return false;
    }
    return true;
}
// Exactly 16 bytes, never a C string. Reject a hidden suffix after a zero.
constexpr std::string_view shared(std::string_view field) noexcept {
    if(field.size()!=16)return {};
    std::size_t n=0;
    while(n<16&&field[n])++n;
    for(auto i=n;i<16;++i)if(field[i])return {};
    const auto alias=field.substr(0,n);
    return admitted(alias)?alias:std::string_view{};
}
constexpr bool fresh(std::uint64_t t,std::uint64_t now) noexcept {
    return t&&now>=t&&now-t<=250;
}
struct Reading {
    float x,y,metres; // right and forward, clamped to radar range
    const char* bearing;
    const char* compass;
};
constexpr const char* wind(float x,float y) noexcept {
    const float h=x<0?-x:x,v=y<0?-y:y;
    if(h*h+v*v<1.f)return "";
    if(h<.41421356f*v)return y>0?"N":"S";
    if(v<.41421356f*h)return x>0?"E":"O";
    return y>0?(x>0?"NE":"NO"):(x>0?"SE":"SO");
}
constexpr const char* bearing(float right,float front) noexcept {
    const float h=right<0?-right:right, v=front<0?-front:front;
    if(h*h+v*v<1.0f)return "Ici";
    if(h<.41421356f*v)return front>=0?"Devant":"Derrière";
    if(v<.41421356f*h)return right>=0?"Droite":"Gauche";
    if(front>=0)return right>=0?"Avant D":"Avant G";
    return right>=0?"Arrière D":"Arrière G";
}
inline bool read(const std::array<float,3>& here,const std::array<float,3>& there,
                 float fx,float fy,Reading& out) noexcept {
    const float length=std::hypot(fx,fy);
    if(!std::isfinite(length)||length<.0001f)return false;
    const float dx=there[0]-here[0],dy=there[1]-here[1],dz=there[2]-here[2];
    const float range=std::hypot(dx,dy),metres=std::hypot(range,dz);
    if(!std::isfinite(metres)||metres>300000.f)return false;
    fx/=length;fy/=length;
    const float right=fy*dx-fx*dy, front=fx*dx+fy*dy;
    const float scale=1.f/std::max(60.f,range);
    const char* text=range<1.f&&std::abs(dz)>=2.f?(dz>0?"Au-dessus":"En bas"):bearing(right,front);
    out={right*scale,front*scale,metres,text,wind(dx,dy)};
    return true;
}
// Coordinate-only local map marker. No actor, GPS, waypoint or command from
// the wire. Retire only a handle created here whose last coordinates match.
using Point=std::array<float,3>;
enum class Check { Ours, Gone, Conflict, Unavailable };
inline bool nearPoint(const Point& a,const Point& b) noexcept {
    return std::abs(a[0]-b[0])<=.04f&&std::abs(a[1]-b[1])<=.04f&&std::abs(a[2]-b[2])<=.04f;
}
template<class Backend> class Marker {
    Backend& api;
    std::int32_t id=0;
    Point last{};
    std::uint64_t next=0;
    unsigned failures=0;
    bool enabled=false,retiring=false;
    // Unknown or recycled handles are not ours. A rejected operation cannot
    // result in repeated creation, or deletion of another script's marker.
    void abandon(){
        id=0;enabled=false;retiring=false;
        api.fallback();
    }
    void cleanup(){
        if(!id)return;
        retiring=true;
        const auto status=api.check(id,last);
        if(status==Check::Gone||(status==Check::Ours&&api.erase(id))){
            id=0;retiring=false;failures=0;next=0;return;
        }
        if(status==Check::Conflict||++failures>=3)abandon();
    }
public:
    explicit Marker(Backend& backend):api(backend),enabled(api.available()){}
    Marker(const Marker&)=delete;
    Marker& operator=(const Marker&)=delete;
    void hide(){cleanup();}
    void update(const Point& at,std::uint64_t now){
        if(retiring){cleanup();return;}
        if(!enabled)return;
        if(!(std::abs(at[0])<=100000.f&&std::abs(at[1])<=100000.f&&
             std::abs(at[2])<=10000.f)){cleanup();return;}
        if(now<next)return;
        next=now+34;
        if(!id){
            id=api.create(at);
            if(!id){abandon();return;}
            last=at;
            if(api.check(id,last)!=Check::Ours){
                enabled=false;api.fallback();cleanup();return;
            }
            api.ready();return;
        }
        const auto status=api.check(id,last);
        if(status!=Check::Ours){
            if(status==Check::Unavailable){enabled=false;api.fallback();cleanup();}
            else abandon();
            return;
        }
        if(nearPoint(at,last))return;
        if(api.move(id,at)){last=at;return;}
        // A backend may apply a move yet return false. A second proof is
        // required before deleting in either case. Never recreate blindly.
        if(api.check(id,at)==Check::Ours)last=at;
        enabled=false;api.fallback();cleanup();
    }
};
// Basic gates also run with the normal plugin build, without a test process.
static_assert(admitted("aAZz-0_123456789")&&!admitted("")&&!admitted("aAZz-0_1234567890"));
static_assert(!admitted("x/y")&&!admitted("~r~")&&!admitted("%s")&&!admitted("a\nb")&&
              !admitted(std::string_view("x\0y",3))&&!admitted("\xC3\xA9"));
static_assert(fresh(1,251)&&!fresh(1,252)&&!fresh(2,1)&&!fresh(0,0));
static_assert(bearing(0,2)[0]=='D'&&bearing(2,0)[1]=='r'&&bearing(-2,0)[0]=='G'&&
              bearing(0,-2)[1]=='e'&&bearing(1,-1)[0]=='A'&&bearing(0,0)[0]=='I');
} // namespace repere10
