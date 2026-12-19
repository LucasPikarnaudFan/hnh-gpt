// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from A1/states.cjs. CM02 from mouvement.rs + HNHC v1 from wire.rs.
'use strict';
const SIZE=58, CM=Buffer.from('CM02'), HN=Buffer.from('HNHC');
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
    this.last=seq; this.lastMs=t_ms;
    this.state=state;
    return 'accepted';
  }
  clear(){this.state=null;this.last=0;this.lastMs=-1;this.session=0;this.epoch=0;this.peer=-1;}
}
// TCP may coalesce records or split any field. Never retain a socket chunk.
class Frames {
  constructor(){this.buf=Buffer.alloc(SIZE);this.used=0;}
  consume(chunk,receive) {
    for(let i=0;i<chunk.length;) {
      const n=Math.min(SIZE-this.used,chunk.length-i);
      chunk.copy(this.buf,this.used,i,i+n); this.used+=n; i+=n;
      if(this.used===SIZE) {
        this.used=0;
        if(receive(this.buf)===false) return;
      }
    }
  }
  clear(){this.buf.fill(0);this.used=0;}
}
module.exports={SIZE,valid,encode,Receiver,Frames};
