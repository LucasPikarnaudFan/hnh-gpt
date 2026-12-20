// SPDX-License-Identifier: GPL-3.0-or-later
// Independent C++17 checks. Pure math and an in-memory marker backend only.
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <limits>
#include <string_view>
#include "repere.hpp"
namespace {
using namespace repere10;
constexpr std::int32_t ticket=23;
struct Fake {
    bool ok=true,existing=false,attached=false,failMove=false,failErase=false,noRead=false;
    int creates=0,writes=0,erases=0,proved=0;
    Point at{};
    bool available(){return ok;}
    void ready(){++proved;}
    void fallback(){ok=false;}
    std::int32_t create(const Point& point){
        assert(!existing&&ok);at=point;existing=true;++creates;return ticket;
    }
    Check check(std::int32_t id,const Point& p){
        assert(id==ticket);
        if(noRead)return Check::Unavailable;
        if(!existing)return Check::Gone;
        if(attached||!nearPoint(at,p))return Check::Conflict;
        return Check::Ours;
    }
    bool erase(std::int32_t id){
        assert(id==ticket&&existing&&!attached);++erases;
        if(failErase)return false;
        existing=false;return true;
    }
    bool move(std::int32_t id,const Point& point){
        assert(ok&&existing&&id==ticket&&!attached);++writes;
        if(failMove)return false;
        at=point;return true;
    }
};
}
int main(){
    using namespace repere10;
    constexpr Point origin{},start{3,4,0},end{42,3,2};
    using Slot=Marker<Fake>;
    static_assert(shared("ABCDEFGHIJKLMNOP")=="ABCDEFGHIJKLMNOP");
    static_assert(shared("J-1234_c98-AA8Dy")=="J-1234_c98-AA8Dy");
    static_assert(shared("Joueur1").empty()&&shared("ABCDEFGHIJKLMNOPQ").empty());
    std::array<char,16> alias{};
    auto text=[&]{return shared({alias.data(),alias.size()});};
    assert(text().empty());
    alias[0]='A';assert(text()=="A");alias[2]='X';assert(text().empty());
    alias.fill(0);
    for(int i=1;i<=255;++i){
        alias[0]=static_cast<char>(i);
        const bool ok=(i>='A'&&i<='Z')||(i>='a'&&i<='z')||(i>='0'&&i<='9')||i=='_'||i=='-';
        assert(!text().empty()==ok);
    }
    Reading r{};
    assert(read(origin,{120,0,0},0,1,r)&&r.x==1&&r.y==0&&r.metres==120);
    assert(std::string_view(r.compass)=="E");
    assert(read(origin,start,0,1,r)&&r.metres==5&&std::string_view(r.compass)=="NE");
    assert(read(origin,{0,0,9},0,1,r)&&std::string_view(r.bearing)=="Au-dessus");
    assert(!read(origin,start,0,0,r));
    Fake off;off.ok=false;Slot disabled(off);disabled.update(start,1);assert(!off.creates);
    Fake model;Slot map(model);map.update(start,1);map.update(end,20);
    assert(model.creates==1&&model.proved==1&&!model.writes);
    map.update(end,35);assert(model.writes==1&&model.at==end);
    map.update(end,90);assert(model.writes==1);
    map.hide();map.hide();assert(model.erases==1&&!model.existing);
    map.update(start,96);assert(model.creates==2);
    map.update({std::numeric_limits<float>::quiet_NaN(),0,1},97);
    assert(!model.existing&&model.erases==2);
    for(int k=0;k<4;++k){
        Fake f;Slot gate(f);gate.update(start,1);
        if(k==0)f.attached=true;
        if(k==1)f.at=origin;
        if(k==2)f.existing=false;
        if(k==3)f.noRead=true;
        gate.update(end,40);gate.hide();gate.hide();gate.update(end,150);
        assert(!f.erases&&!f.writes&&f.creates==1&&!f.ok);
    }
    Fake reject;Slot motion(reject);motion.update(start,10);reject.failMove=true;
    motion.update(end,50);assert(!reject.ok&&reject.erases==1&&!reject.existing);
    Fake busy;Slot retry(busy);retry.update(start,1);busy.failErase=true;retry.hide();
    busy.failErase=false;retry.update(end,50);assert(busy.erases==2&&!busy.existing&&!busy.writes);
    Fake lost;Slot cap(lost);cap.update(start,1);lost.failErase=true;
    for(int i=0;i<20;i++)cap.hide();
    assert(lost.erases==3&&!lost.ok);
    std::puts("PASS aliases, compass, age, capabilities, lifecycle, recycling, bounded cleanup");
}
