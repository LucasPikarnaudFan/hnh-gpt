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

// Shared progression contains HNH activity receipts and a save revision only.
// Native saves never enter a packet. Keep each run intact and resume via a
// checked direct child of the host's session store, never from a guest path.
function directory42(f,create=false){
  if(create&&!fs.existsSync(f))fs.mkdirSync(f);
  const a=fs.lstatSync(f);check(a.isDirectory()&&!a.isSymbolicLink());
  return f;
}
function read42(file,cap){
  if(!fs.existsSync(file))return null;
  const st=fs.lstatSync(file);
  check(!st.isSymbolicLink()&&st.isFile()&&st.size<=cap);
  return JSON.parse(fs.readFileSync(file,'utf8'));
}
function commit42(file,x){
  const temp=file+'.'+crypto.randomBytes(8).toString('hex')+'.tmp';
  if(fs.existsSync(file))check(!fs.lstatSync(file).isSymbolicLink());
  fs.writeFileSync(temp,JSON.stringify(x)+'\n',{encoding:'utf8',flag:'wx',flush:true});
  fs.renameSync(temp,file);
}
function native42(root,visit){
  if(!fs.existsSync(root))return 0;
  let files=0,bytes=0,nodes=0;
  function walk(dir,depth){
    directory42(dir);
    for(const entry of fs.readdirSync(dir)){
      check(++nodes<=3072&&depth<6&&/^[a-zA-Z0-9._~-]{1,128}$/.test(entry)&&!entry.endsWith('.')&&!/^(aux|con|prn|nul|lpt\d|com\d)(\.|$)/i.test(entry));
      const f=path.join(dir,entry),st=fs.lstatSync(f);
      check(!st.isSymbolicLink());
      if(st.isDirectory()){walk(f,depth+1);continue;}
      check(st.isFile()&&st.nlink===1&&/^(?:\d+|blobs|manifest)$/.test(entry)&&
         ++files<=2048&&st.size<=32*1024*1024&&(bytes+=st.size)<=180*1024*1024);
      visit(f,st);
    }
  }
  walk(root,0);return files;
}
function restore42(from,to){
  check(!fs.existsSync(to));
  const hash=f=>crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex');
  return native42(from,file=>{
    const dst=path.join(to,path.relative(from,file));
    fs.mkdirSync(path.dirname(dst),{recursive:true});
    const before=hash(file);
    fs.copyFileSync(file,dst,fs.constants.COPYFILE_EXCL);
    check(hash(dst)===before&&hash(file)===before);
  });
}
class Campaign42 {
  constructor(ctx){
    check(['X','S'].includes(ctx.serie)&&ctx.mode==='partie');
    this.ctx=ctx;this.leader=ctx.slot===0;
    this.root=directory42(path.dirname(ctx.dir));
    this.path=directory42(path.join(this.root,'campagne-'+ctx.serie),true);
    this.index=path.join(this.path,'hote.json');
    this.mirror=path.join(this.path,'dernier-salon.json');
    this.save=path.join(ctx.dir,'data','7952987A','saves');
    this.earned=[];this.revision=0;this.completed=0;this.restored=0;this.goals=0;this.baseGoals=0;
    if(!this.leader)return;
    const record=read42(this.index,300000);
    if(!record)return;
    check(record.version===1&&Array.isArray(record.earned)&&record.earned.length<=10000&&
      record.earned.every(x=>typeof x==='string'&&/^[0-9a-f]{16}$/.test(x))&&new Set(record.earned).size===record.earned.length&&
      Number.isSafeInteger(record.revision)&&record.revision>=0&&record.revision<=1000000&&
      typeof record.dir==='string'&&/^hote-[A-Za-z0-9_-]{6}$/.test(record.dir));
    this.revision=record.revision;this.earned=record.earned;this.completed=this.earned.length;
    this.previous=record.dir;
    this.goals=this.baseGoals=record.goals??0;
    check(Number.isSafeInteger(this.goals)&&this.goals>=0&&this.goals<=9999);
  }
  resume(){
    if(!this.leader||!this.previous)return;
    const prev=directory42(path.join(this.root,this.previous));
    check(prev!==this.ctx.dir);
    const parent=directory42(path.join(directory42(path.join(prev,'data')),'7952987A'));
    this.restored=restore42(path.join(parent,'saves'),this.save);
  }
  store(){
    if(!this.leader||!this.started)return;
    const dir=path.basename(this.ctx.dir);
    const saveDir=this.restored||this.nativeSeen?dir:(this.previous||dir);
    if(!dir)return;
    commit42(this.index,{version:1,dir:saveDir,goals:this.goals,earned:this.earned,revision:this.revision});
  }
  start(){
    this.started=true;
    if(!this.leader)return;
    this.poll(true);
    this.timer=setInterval(()=>this.poll(false),3000);this.timer.unref();
  }
  poll(first){
    try{
      let signature='';
      const count=native42(this.save,(file,s)=>{signature+=s.size+' '+s.mtimeMs+';';});
      if(!count)return;
      if(first&&this.restored)this.signature=signature;
      if(this.signature!==signature){
        this.revision=Math.min(1000000,this.revision+1);this.signature=signature;
      }else if(!first&&!this.failed)return;
      this.nativeSeen=true;this.store();this.failed=false;
    }catch{this.failed=true;}
  }
  stop(){clearInterval(this.timer);if(this.leader&&this.started)this.poll(false);}
  award(local){
    if(!this.leader||!this.started||local.length!==64)return;
    const goals=Math.min(9999,this.baseGoals+local.readUInt16LE(50));
    if(goals>this.goals&&goals-this.goals<=3){
      this.goals=goals;try{this.store();}catch{this.failed=true;}
    }
    if(local[48]!==2||local.readUInt32LE(60)!==100)return;
    const id=local.readBigUInt64LE(52);
    if(!id||this.completed>=10000)return;
    const key=id.toString(16).padStart(16,'0');
    if(this.earned.includes(key))return;
    this.earned.push(key);this.completed=this.earned.length;
    try{this.store();}catch{this.failed=true;}
  }
  share(extra){
    if(!this.leader)return;
    extra.writeUInt16LE(this.goals,50);extra.writeUInt32LE(this.completed,52);extra.writeUInt32LE(this.completed*100,56);
    extra.writeUInt32LE(this.revision,60);
  }
  observe(extra){
    if(this.leader||!extra||extra[48]!==1||!this.started)return;
    const completed=extra.readUInt32LE(52),revision=extra.readUInt32LE(60),goals=extra.readUInt16LE(50);
    if(completed>10000||extra.readUInt32LE(56)!==completed*100||revision>1000000)return;
    if(goals>9999||this.received&&(completed<this.completed||revision<this.revision||goals<this.goals))return;
    if(!this.failed&&this.received&&completed===this.completed&&revision===this.revision&&goals===this.goals)return;
    this.completed=completed;this.revision=revision;this.goals=goals;this.received=true;
    // Coalesce mirrored receipts. Peers cannot choose the path, content or size.
    this.dirty=true;
    if(!this.flushTimer)this.flushTimer=setTimeout(()=>this.flush(),1500);
  }
  flush(){
    clearTimeout(this.flushTimer);this.flushTimer=null;
    if(this.leader||!this.dirty)return;
    try{commit42(this.mirror,{version:1,goals:this.goals,completed:this.completed,points:this.completed*100,revision:this.revision});
      this.failed=false;this.dirty=false;}catch{this.failed=true;}
  }
  label(){
    if(this.failed)return ' · Écriture de la campagne à vérifier';
    if(!this.leader&&!this.received)return '';
    return ' · '+this.goals+' rendez-vous · '+this.completed+' contrats · '+(this.completed*100)+' pts chacun · sauvegarde hôte nº '+this.revision;
  }
}
module.exports.Campaign42=Campaign42;
