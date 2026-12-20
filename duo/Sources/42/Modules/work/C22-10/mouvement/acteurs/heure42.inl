// SPDX-License-Identifier: GPL-3.0-or-later
// Game time only, no wall clock, dates, mission state changes or remote commands.
namespace heure42 {
constexpr int decode(int hour,int minute,int second){
    return hour>=0&&hour<24&&minute>=0&&minute<60&&second>=0&&second<60?
        hour*3600+minute*60+second:-1;
}
constexpr int distance(int a,int b){
    const int d=a>b?a-b:b-a;
    return d>43200?86400-d:d;
}
constexpr bool accept(unsigned slot,bool free,const unsigned char* w){
    return slot==1&&free&&w&&w[116]==1&&w[117]==0&&w[118]==3&&w[119]==0&&
        decode(int(w[113])-1,w[114],w[115])>=0;
}
static_assert(decode(23,59,59)==86399&&decode(0,0,0)==0&&decode(24,0,0)<0&&decode(0,60,0)<0&&decode(0,0,60)<0);
static_assert(distance(86390,10)==20&&distance(0,43200)==43200&&distance(260,30)==230);
constexpr bool guard_test(){
    unsigned char w[120]={};
    w[116]=1;w[118]=3;w[113]=1;
    if(!accept(1,true,w)||accept(0,true,w)||accept(1,false,w))return false;
    w[117]=1;if(accept(1,true,w))return false;
    w[117]=0;w[118]=1;if(accept(1,true,w))return false;
    w[118]=3;w[113]=0;return !accept(1,true,w);
}
static_assert(guard_test());
}
class HeureDuo {
    bool readOK=shvi::native_exists("GET_CLOCK_HOURS")&&shvi::native_exists("GET_CLOCK_MINUTES")&&shvi::native_exists("GET_CLOCK_SECONDS");
    bool writeOK=shvi::native_exists("SET_CLOCK_TIME");
    Tick nextRead=0,nextSet=0,previousAt=0;
    int previous=-1,local=-1;
    bool advertised=false,checked=false,pending=false;
    static int read(){
        const int h=A::GET_CLOCK_HOURS(); if(!dispatched())return -1;
        const int m=A::GET_CLOCK_MINUTES(); if(!dispatched())return -1;
        const int s=A::GET_CLOCK_SECONDS(); if(!dispatched())return -1;
        const int m2=A::GET_CLOCK_MINUTES(); if(!dispatched()||m2!=m)return -1;
        return heure42::decode(h,m,s);
    }
public:
    void tick(unsigned slot,bool free,Tick now,const unsigned char* in,unsigned char* out){
        // The same local two-party agreement as shared damage. No authority
        // during loading, story, loss, rejoin, changed clone or withdrawal.
        if(!readOK||!free||!in||(slot&&(!writeOK||!heure42::accept(slot,free,in)))){
            local=previous=-1;nextRead=0;pending=false;return;
        }
        const bool poll=now>=nextRead;
        if(poll){local=read();nextRead=now+350;}
        if(local<0){previous=-1;return;}
        if(!slot){
            if(out[116]!=1||out[117]||out[118]!=3||out[119])return;
            out[113]=static_cast<unsigned char>(1+local/3600);
            out[114]=static_cast<unsigned char>(local/60%60);
            out[115]=static_cast<unsigned char>(local%60);
            if(!advertised){shvi::api()->log("C22 time: host sample ready");advertised=true;}
            return;
        }
        if(!poll)return;
        const int t=heure42::decode(int(in[113])-1,in[114],in[115]);
        const bool stable=previous>=0&&now>=previousAt&&now-previousAt<=1000&&heure42::distance(t,previous)<=90;
        previous=t;previousAt=now;
        if(!stable)return;
        if(heure42::distance(local,t)<=120){
            if(!checked&&pending){shvi::api()->log("C22 time: guest readback aligned");checked=true;}
            pending=false;return;
        }
        if(now<nextSet)return;
        // Guest only. Never freeze either simulation. At most one adjustment
        // per eight seconds, then require a fresh read before reporting success.
        nextSet=now+8000;
        A::SET_CLOCK_TIME(t/3600,(t/60)%60,t%60,false);
        pending=dispatched();
        shvi::api()->log(pending?"C22 time: guest adjustment requested":"C22 time: guest adjustment unavailable");
        if(!pending)writeOK=false;
    }
};
