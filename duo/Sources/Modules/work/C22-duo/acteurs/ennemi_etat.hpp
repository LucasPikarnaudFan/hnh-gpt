// SPDX-License-Identifier: GPL-3.0-or-later
// C22-06. Only facts about a locally selected hostile, never pool indices,
// handles, input state, hit points or commands from another machine.
#pragma once
namespace cible06 {
using U32=std::uint32_t;
using Ms=std::uint64_t;
struct Mark {
    unsigned char stage=0;
    U32 round=0,model=0;
    float x=0,y=0,z=0;
    U32 ticket=0;

    bool validPoint() const {
        return std::abs(x)<=30000.f&&std::abs(y)<=30000.f&&std::abs(z)<=30000.f;
    }
    bool sane(unsigned sender) const {
        return sender<2&&stage>=1&&stage<=6&&(stage%2u)!=(sender%2u)&&round&&model&&
            ((stage==1)==(ticket==0))&&validPoint();
    }
    float d2(const Mark& b) const {
        const float dx=x-b.x,dy=y-b.y,dz=z-b.z;
        return dx*dx+dy*dy+dz*dz;
    }
    bool matches(const Mark& b,bool locked) const {
        return model==b.model && round==b.round && d2(b)<=(locked?9.f:4.f)
            && std::abs(z-b.z)<=(locked?1.8f:1.2f);
    }
    static bool decode(unsigned sender,const unsigned char* in,Mark& r){
        static_assert(sizeof(float)==4&&sizeof(U32)==4);
        r={};
        if(!in||sender>1)return false;
        if(!in[0]){
            for(int i=1;i<48;++i)if(in[i])return false;
            return true;
        }
        if(in[1]||in[2]||in[3])return false;
        for(int i=28;i<48;++i)if(in[i])return false;
        r.stage=in[0];
        std::memcpy(&r.round,in+4,4);
        std::memcpy(&r.model,in+8,4);
        std::memcpy(&r.x,in+12,4);
        std::memcpy(&r.y,in+16,4);
        std::memcpy(&r.z,in+20,4);
        std::memcpy(&r.ticket,in+24,4);
        return r.sane(sender);
    }
    void encode(unsigned char* out) const {
        std::memset(out,0,48);
        out[0]=stage;
        std::memcpy(out+4,&round,4);
        std::memcpy(out+8,&model,4);
        std::memcpy(out+12,&x,4);
        std::memcpy(out+16,&y,4);
        std::memcpy(out+20,&z,4);
        std::memcpy(out+24,&ticket,4);
    }
};

// One host offer, one local choice per side. The two acknowledgements bind
// a locally issued ticket and the host's monotone round into this duel.
// An invitation does not confer authority over an actor.
struct Duel {
    U32 issued=0,closed=0;
    Mark sent{},received{};
    bool paired=false;
    Ms deadline=0;
    void close(){
        if(sent.round>closed)closed=sent.round;
        sent={};received={};paired=false;deadline=0;
    }
    bool start(unsigned slot,Mark captured,const Mark& peer,Ms now){
        if(sent.stage||issued==UINT32_MAX||slot>1||!captured.model||!captured.validPoint())return false;
        if(slot==0){
            captured.round=++issued;captured.stage=1;captured.ticket=0;
        }else{
            if(peer.stage!=1||peer.round<=closed)return false;
            captured.round=peer.round;
            if(!captured.matches(peer,false))return false;
            captured.stage=2;captured.ticket=++issued;
        }
        sent=captured;deadline=now+12000;paired=false;received=peer;return true;
    }
    bool step(unsigned slot,const Mark& p,Ms now){
        if(!sent.sane(slot)||now>=deadline)return false;
        if(!p.stage)return !slot&&sent.stage==1;
        if(!p.sane(slot^1))return false;
        if(sent.stage==1&&p.round<sent.round)return true; // stale response cannot claim a new offer
        if(!sent.matches(p,paired))return false;
        if(p.stage>=2&&sent.stage>=2&&p.ticket!=sent.ticket)return false;
        if(!slot){
            if(sent.stage==1&&p.stage==2){sent.ticket=p.ticket;sent.stage=3;}
            else if(sent.stage==3&&p.stage==4)sent.stage=5;
            else if(sent.stage==5&&p.stage==6){if(!paired)deadline=now+20000;paired=true;}
            else if(!((sent.stage==3&&p.stage==2)||(sent.stage==5&&p.stage==4&&!paired)))return false;
        }else{
            if(sent.stage==2&&p.stage==3)sent.stage=4;
            else if(sent.stage==4&&p.stage==5){sent.stage=6;deadline=now+20000;paired=true;}
            else if(!((sent.stage==2&&p.stage==1)||(sent.stage==4&&p.stage==3)||(sent.stage==6&&p.stage==5)))return false;
        }
        received=p;
        return true;
    }
};
} // namespace cible06
