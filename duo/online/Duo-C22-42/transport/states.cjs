// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from A1/states.cjs. CM02 from mouvement.rs + HNHC v1 from wire.rs.
'use strict';
const SIZE=286, CM=Buffer.from('CM02'), HN=Buffer.from('HNHC');
// 58 original CM02 bytes, 48 vehicle, 32 combat, 32 challenge, 4 status,
// 32 manual story coordination, 48 enemy match, 32 paired observations.
// All sizes are fixed. Every byte comes from the same authenticated sequence.
function world(b,slot,active=true) {
  if(!Buffer.isBuffer(b)||b.length!==228||(slot!==0&&slot!==1))return false;
  function zeros(i,j){for(;i<j;i++)if(b[i])return false;return true;}
  if(!active)return zeros(0,228);
  const u=i=>b.readUInt32LE(i), f=i=>b.readFloatLE(i);
  if(b[112]>1)return false;
  // 0,0,0 means absent. Only the free-roaming, attested host can send time of day.
  if(!zeros(113,116)&&(slot!==0||b[113]<1||b[113]>24||b[114]>59||b[115]>59||
     b[116]!==1||b[117]!==0||b[118]!==3||b[119]!==0))return false;
  if(b[0]){
    if(b[0]!==3&&!b[112])return false;
    if(!(slot===0?(b[0]===1||b[0]===4):(b[0]===2||b[0]===3))||
       !zeros(1,4)||!u(4)||!u(8)||!zeros(32,48)||
       !(Math.abs(f(12))<=30000&&Math.abs(f(16))<=30000&&Math.abs(f(20))<=30000&&
         Math.abs(f(24))<=6.2841&&f(28)>=0&&f(28)<=100))return false;
  }else if(!zeros(0,48))return false;
  if(b[48]){
    const flags=b[49],age=b.readUInt16LE(72);
    if(b[48]!==1||flags>127||b[50]>(flags&32?100:0)||b[51]||age>500||(!u(52)&&age!==500)||!zeros(74,80))return false;
    if(flags&64){
      const norm=f(60)**2+f(64)**2+f(68)**2;
      if(!(norm>=0.98&&norm<=1.02))return false;
    }else if(!zeros(60,72))return false;
  }else if(!zeros(48,80))return false;
  if(b[80]){
    if(b[80]!==1||b[81]>5||b[82]>15||b[83]||!u(84)||!u(88)||u(104)>180000||
      !zeros(108,112)||!(Math.abs(f(92))<=100000&&Math.abs(f(96))<=100000&&Math.abs(f(100))<=100000))return false;
    const moving=b[81]>=1&&b[81]<=3, bits=b[82];
    if(slot===0){
      if((bits&6)||((bits&8)&&![1,3,5].includes(b[81]))||moving!==(u(104)>0))return false;
    }else if(u(104)||(bits&8)||(!moving&&(bits&6))||((bits&2)&&(!(bits&1)||(bits&4))))return false;
  }else if(!zeros(80,112))return false;
  if(b[116]){
    const phase=b[117], flags=b[118], risk=b[119], event=flags&14;
    if(b[116]!==1||phase>5||flags>15||risk>127||!u(120)||!u(124)||u(128)>9999||
       (phase===0)!==(u(128)===0)||!!(flags&1)!==(risk===0))return false;
    const gx=b.readInt16LE(144), gy=b.readInt16LE(146), goal=gx!==0||gy!==0;
    if(Math.abs(gx)>30000||Math.abs(gy)>30000||(!phase&&goal))return false;
    for(let i=132;i<144;i+=4)if(!(Math.abs(f(i))<=100000)||(risk&&f(i)!==0))return false;
    if(event){
      if(!phase){if(event!==2||risk)return false;}
      else if(phase===2&&event===2){if(!goal||risk)return false;}
      else if(!slot)return false;
      else if(event===2){if(risk||(phase!==1&&phase!==5))return false;}
      else if((event!==4&&event!==8)||(phase!==1&&phase!==2))return false;
    }
  }else if(!zeros(116,148))return false;
  if(b[148]){
    const stage=b[148];
    if(b[112]||b[117]||b[118]!==3||stage>6||(stage&1)===slot||!zeros(149,152)||
       !u(152)||!u(156)||(stage===1)!==(u(172)===0))return false;
    const flags=b[192],hp=b.readUInt16LE(188),cap=b.readUInt16LE(190);
    if(flags>63||!zeros(193,196))return false;
    if((flags&1)?!(Math.abs(f(176))<=15&&Math.abs(f(180))<=15):!zeros(176,184))return false;
    if((flags&2)?!(Math.abs(f(184))<=Math.fround(3.142)):!zeros(184,188))return false;
    if((flags&4)?!(hp>0&&hp<=cap&&cap<=4095):(hp||cap))return false;
    for(let i=160;i<172;i+=4)if(!(Math.abs(f(i))<=30000))return false;
  }else if(!zeros(148,196))return false;
  if(b[196]){
    const step=b[197],before=b.readUInt16LE(208),after=b.readUInt16LE(210);
    const mask=b[198],edge=u(212),cap=b.readUInt16LE(216);
    if(b[148]!==5+slot||b[196]!==2||step<1||step>5||step===(slot?3:4)||
       b[199]||u(200)!==u(152)||!u(204)||!before||!after||before>cap||cap>4095||
       !zeros(218,228))return false;
    if(step===1){if(mask||edge||before!==after)return false;}
    else{
      const loss=before-after,next=before-loss*(mask===3?2:1);
      if(!mask||mask>3||(step===2&&mask!==(1<<slot))||!!edge!==(mask!==3)||
         loss<1||loss>32||loss*4>before||next*2<=cap||next<20)return false;
    }
  }else if(!zeros(196,228))return false;
  return true;
}
function valid(p) {
  return p && Array.isArray(p.pos) && p.pos.length===3 &&
    Number.isFinite(p.pos[0]) && Number.isFinite(p.pos[1]) && Number.isFinite(p.pos[2]) &&
    Number.isFinite(p.heading) && Number.isFinite(p.speed) && Number.isInteger(p.gait) &&
    Math.abs(p.pos[0])<=1e5 && Math.abs(p.pos[1])<=1e5 && Math.abs(p.pos[2])<=1e4 &&
    Math.abs(p.heading)<=7 && p.speed>=0 && p.speed<=100 && p.gait>=0 && p.gait<=3 &&
    (p.flags===3 || (p.flags===0 && p.gait===0 && p.speed===0 && p.heading===0 &&
                    p.pos[0]===0 && p.pos[1]===0 && p.pos[2]===0));
}
function encode(slot,session,epoch,seq,t_ms,p) {
  if(!valid(p)) throw Error('pose');
  const b=Buffer.alloc(SIZE);
  CM.copy(b); b.writeBigUInt64LE(BigInt(epoch),4); HN.copy(b,12);
  b[16]=1; b[17]=3; b[18]=b[19]=slot;
  b.writeUInt32LE(session,24); b.writeUInt32LE(seq,28); b.writeUInt32LE(t_ms,32);
  b.writeFloatLE(p.pos[0],36); b.writeFloatLE(p.pos[1],40); b.writeFloatLE(p.pos[2],44);
  b.writeFloatLE(p.heading,48); b.writeFloatLE(p.speed,52);
  b[56]=p.gait; b[57]=p.flags; return b;
}
class Receiver {
  constructor(peer,session,epoch) {
    this.peer=peer; this.session=session; this.epoch=epoch; this.last=0; this.lastMs=-1;
    this.state=null;
  }
  apply(b) {
    if(!Buffer.isBuffer(b)||b.length!==SIZE) return 'length';
    if(!b.subarray(0,4).equals(CM) || !b.subarray(12,16).equals(HN) || b[16]!==1) return 'version';
    if(b[17]!==3 || b.readUInt32LE(20)!==0) return 'type';
    if(b[18]!==this.peer || b[19]!==this.peer) return 'role';
    if(!this.session || b.readUInt32LE(24)!==this.session) return 'session';
    if(!this.epoch || b.readBigUInt64LE(4)!==BigInt(this.epoch)) return 'epoch';
    const seq=b.readUInt32LE(28),t_ms=b.readUInt32LE(32);
    if(seq<=this.last) return seq===this.last?'duplicate':'late';
    if(t_ms<=this.lastMs) return 'late';
    const state={slot:this.peer,session:this.session,epoch:this.epoch,seq,t_ms,
      pos:[b.readFloatLE(36),b.readFloatLE(40),b.readFloatLE(44)],heading:b.readFloatLE(48),
      speed:b.readFloatLE(52),gait:b[56],flags:b[57]};
    if(!valid(state)) return 'value';
    if(!world(b.subarray(58),this.peer,state.flags!==0))return 'world';
    this.last=seq; this.lastMs=t_ms;
    this.state=state;
    return 'accepted';
  }
  clear(){this.state=null;this.last=0;this.lastMs=-1;this.session=0;this.epoch=0;this.peer=-1;}
}
// TCP may coalesce records or split any field. Never retain a socket chunk.
// /6 appends 64 bytes to every record. No variable-sized fields, filenames,
// handles or executable instructions. The authenticated channel supplies the role.
function extension(ext,slot,frame){
  if(!Buffer.isBuffer(ext)||ext.length!==64||!Buffer.isBuffer(frame)||frame.length!==SIZE)return false;
  const empty=(a,z)=>!ext.subarray(a,z).some(Boolean);
  if(empty(0,64))return true;
  if(frame[57]!==3||ext[48]!==1||ext[49]||ext.readUInt16LE(50)>(slot?0:9999))return false;
  const w=frame.subarray(58);
  if(!empty(0,16)){
    const state=ext[1],a=ext[2],b=ext[3];
    if(ext[0]!==1||!(slot===0?[1,3,4]:[2,3]).includes(state)||a>4||b>4||
       !ext.readUInt32LE(4)||(state===4?(a&&b):(!a||!b))||
       (state<3&&(a!==4||b!==4))||(state!==3&&!empty(8,16)))return false;
  }
  if(!empty(16,32)){
    const code=ext[17];
    if(ext[16]!==1||code<1||code>6||!empty(18,20)||!ext.readBigUInt64LE(20)||
       !ext.readUInt32LE(28)||ext.readUInt32LE(28)!==w.readUInt32LE(84)||
       w[80]!==1||w[81]!==[0,1,2,3,3,4,4][code])return false;
  }
  let end=false;
  for(const x of ext.subarray(32,48)){
    if(x===0){end=true;continue;}
    if(end||!(x===45||x===95||x>=48&&x<=57||x>=65&&x<=90||x>=97&&x<=122))return false;
  }
  if(slot===1)return empty(52,64);
  const completed=ext.readUInt32LE(52);
  return completed<=10000&&ext.readUInt32LE(56)===completed*100&&ext.readUInt32LE(60)<=1000000;
}
class Frames {
  constructor(extra=false){this.buf=Buffer.alloc(SIZE+(extra?64:0));this.used=0;}
  consume(chunk,receive) {
    for(let i=0;i<chunk.length;) {
      const n=Math.min(this.buf.length-this.used,chunk.length-i);
      chunk.copy(this.buf,this.used,i,i+n); this.used+=n; i+=n;
      if(this.used===this.buf.length) {
        this.used=0;
        if(receive(this.buf)===false) return;
      }
    }
  }
  clear(){this.buf.fill(0);this.used=0;}
}
module.exports={extension,world,SIZE,valid,encode,Receiver,Frames};
