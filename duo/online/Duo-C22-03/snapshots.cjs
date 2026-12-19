// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');
const {valid}=require('./transport/states.cjs');
const MAX_AGE=350n;
function check(value){if(!value)throw Error('Instantané incompatible');}
function fresh(slot,root) {
  check(slot===0||slot===1);
  fs.mkdirSync(root,{recursive:true});
  check(!fs.lstatSync(root).isSymbolicLink());
  const dir=fs.mkdtempSync(path.join(fs.realpathSync.native(root),slot?'invite-':'hote-'));
  const instance=crypto.randomBytes(8).readBigUInt64LE()||1n;
  const env={C22_DUO_INSTANCE:String(instance),C22_DUO_LOCAL:String(slot),C22_DUO_DIR:dir};
  return {dir,instance,slot,env};
}
function pack(ctx,actor,seq,clock,pose) {
  check(valid({...pose,flags:3})&&[0,1].includes(actor)&&seq>0n&&clock>0n);
  const x=Buffer.alloc(52);
  x.write('C2P1',0,4,'ascii');x[4]=ctx.slot;x[5]=1-ctx.slot;x[6]=actor;x[7]=pose.gait;
  x.writeBigUInt64LE(ctx.instance,8);x.writeBigUInt64LE(seq,16);x.writeBigUInt64LE(clock,24);
  [...pose.pos,pose.heading,pose.speed].forEach((value,i)=>x.writeFloatLE(value,32+4*i));
  return x;
}
function unpack(ctx,buf,actor,clock,last) {
  check(buf.length===52&&buf.toString('latin1',0,4)==='C2P1'&&buf[4]===ctx.slot&&buf[5]===1-ctx.slot&&buf[6]===actor);
  const seq=buf.readBigUInt64LE(16), t=buf.readBigUInt64LE(24);
  check(ctx.instance>0n&&buf.readBigUInt64LE(8)===ctx.instance&&seq>last);
  check(t>0n&&t<=clock+16n&&clock-t<=MAX_AGE);
  const [x,y,z,heading,speed]=[32,36,40,44,48].map(j=>buf.readFloatLE(j));
  const pose={pos:[x,y,z],heading,speed,gait:buf[7],flags:3};
  check(valid(pose));
  return {seq,t,pose};
}
module.exports={fresh,pack,unpack};
