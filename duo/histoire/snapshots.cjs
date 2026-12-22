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
  const dir=fs.mkdtempSync(path.join(fs.realpathSync.native(root),slot?'visite-':'hote-'));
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
// Live frames never contain saves. A distinct mutually opted-in checkpoint precedes the game on a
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
// Local only. Never accept a path or a save blob from the transport.
function safeDir43(root,...parts){
  let dir=directory42(root);
  for(const name of parts){
    dir=path.join(dir,name);
    let st;
    try{st=fs.lstatSync(dir);}catch(e){if(e.code==='ENOENT')return null;throw e;}
    check(st.isDirectory()&&!st.isSymbolicLink());
  }
  return dir;
}
function checkedSave43(root,dir){
  const saves=safeDir43(root,dir,'data','7952987A','saves');
  return saves&&native42(saves,()=>{})?saves:null;
}
// A settings container alone is not a story checkpoint. Check HNH's
// length-prefixed save metadata and the presence of committed blobs.
// Never parse the title's payload, accept a .new staging dir or send a save.
function story43(dir){
  const files=new Map();
  native42(dir,(file,stat)=>files.set(file,stat));
  let latest=null;
  for(const [file,stat] of files){
    if(path.basename(file)!=='manifest'||stat.size<12||stat.size>65536)continue;
    const version=path.dirname(file),container=path.basename(path.dirname(version));
    if(!/^v[1-9]\d{0,19}$/.test(path.basename(version))||!/^SARC\d{4}~[a-f0-9]{16}$/i.test(container))continue;
    const buf=fs.readFileSync(file);
    let at=0,fields=0,first='';
    while(at+4<=buf.length&&fields<2050){
      const size=buf.readUInt32LE(at);at+=4;
      if(at+size>buf.length){at=-1;break;}
      if(!fields)first=buf.toString('utf8',at,at+size);
      at+=size;fields++;
    }
    const n=fields-2;
    if(at!==buf.length||n<1||first!==container.split('~')[0])continue;
    const count=path.join(version,'blobs');
    if(files.has(count)&&(files.get(count).size!==4||fs.readFileSync(count).readUInt32LE(0)!==n))continue;
    let good=true;
    for(let i=0;i<n;i++)if(!files.get(path.join(version,String(i)))?.size){good=false;break;}
    if(good&&(!latest||stat.mtimeMs>latest.time))latest={time:stat.mtimeMs,files:n};
  }
  return latest;
}
module.exports.story43=story43;
// Keep a verified checkpoint outside the extracted portable folder. Only the
// local guest is eligible. No network field is ever used to choose this path.
function vault43(ctx,create=false){
  if(ctx.slot!==1||!['S','X'].includes(ctx.serie))return null;
  const kit=path.resolve(ctx.dir,'../../../..'),local=process.env.LOCALAPPDATA;
  if(!local||!/^[A-Za-z]:[\\/]/.test(local)||!process.env.HNH_DUO_KIT_BASE||
     path.resolve(process.env.HNH_DUO_KIT_BASE).toLowerCase()!==kit.toLowerCase()||
     !fs.existsSync(path.join(kit,'HNH-Duo-43.exe')))return null;
  const base=path.resolve(local);
  for(let f=base;;f=path.dirname(f)){
    directory42(f);
    if(path.dirname(f)===f)break;
  }
  let d=base;
  for(const name of ['HNH-Duo','Invite-43','Reprises','Series-'+ctx.serie]){
    d=path.join(d,name);
    if(!create&&!fs.existsSync(d))return null;
    directory42(d,create);
  }
  return d;
}
function signature43(root){
  const files=[];
  native42(root,f=>files.push(f));
  const sha=crypto.createHash('sha256');
  for(const f of files.sort()){
    const h=crypto.createHash('sha256').update(fs.readFileSync(f)).digest();
    sha.update(path.relative(root,f)).update('\0').update(h);
  }
  return sha.digest('hex');
}
function backup43(ctx){
  const vault=vault43(ctx);
  if(!vault)return null;
  const row=read42(path.join(vault,'dernier.json'),1024);
  if(!row)return null;
  check(row.version===1&&row.serie===ctx.serie&&typeof row.sha==='string'&&/^[a-f0-9]{64}$/.test(row.sha));
  const from=safeDir43(vault,row.sha);
  check(from&&story43(from)&&signature43(from)===row.sha);
  return {from,story:true,external:true,sha:row.sha};
}
function finishGuest43(c){
  trackGuest43(c);
  if(!c.localStory)return;
  try{
    const dest=vault43(c.ctx,true);
    if(!dest)return;
    check(story43(c.save));
    const sha=signature43(c.save);
    const final=path.join(dest,sha);
    if(!safeDir43(dest,sha)){
      const tmp=fs.mkdtempSync(path.join(dest,'.copie-'));
      const stage=path.join(tmp,'saves');
      check(restore42(c.save,stage)>0&&story43(stage)&&signature43(stage)===sha&&signature43(c.save)===sha);
      fs.renameSync(stage,final);
      fs.rmdirSync(tmp);
    }
    check(signature43(final)===sha);
    commit42(path.join(dest,'dernier.json'),{version:1,serie:c.ctx.serie,sha});
    c.protectedGuest=true;
  }catch{c.localError=true;}
}
function previous43(ctx,root,role){
  const prefix=role+'-';
  const matches=d=>typeof d==='string'&&d.startsWith(prefix)&&/^(hote|invite)-[a-zA-Z0-9_-]{6}$/.test(d);
  const series=ctx.serie;
  const roots=[root];
  const base=path.resolve(root,'../../..');
  const portable=fs.existsSync(path.join(base,'HNH-Duo-43.exe'));
  if(path.join(base,'online','Duo-C22-05','sessions')===root&&path.basename(base)==='Duo-43'&&!portable){
    for(const edition of ['42','07','06']){
      const p=safeDir43(path.dirname(base),'Duo-'+edition,'online','Duo-C22-05','sessions');
      if(p)roots.push(p);
    }
  }else if(path.join(base,'online','Duo-C22-05','sessions')===root&&portable){
    // Portable PC43 may be inside the preceding portable kit, or beside it.
    // Use fixed local directories only, with no paths supplied by the peer.
    const parent=directory42(path.dirname(base));
    const selected=process.env.HNH_DUO_SOURCE_43;
    const dirs=[parent,safeDir43(parent,'Duo42')];
    if(selected&&/^[a-zA-Z]:[\\/]/.test(selected)&&!selected.slice(3).includes(':')&&
       process.env.HNH_DUO_KIT_BASE?.toLowerCase()===base.toLowerCase()&&
       path.resolve(selected).toLowerCase()===selected.toLowerCase()){
      for(let f=selected;;f=path.dirname(f)){
        directory42(f);
        if(path.dirname(f)===f)break;
      }
      dirs.unshift(selected);
    }
    for(const dir of new Set(dirs)){
      if(!dir||dir===base)continue;
      if(!['HNH-Duo-43.exe','HNH-Duo-42.exe','HNH-Duo.exe'].some(f=>fs.existsSync(path.join(dir,f))))continue;
      const p=safeDir43(dir,'online','Duo-C22-05','sessions');
      if(p)roots.push(p);
    }
  }
  let guestProfile=null,missingCheckpoint=false;
  const candidates=[];
  for(const r of roots){
    if(r!==root&&role==='invite'&&!candidates.length){
      const backup=backup43(ctx);
      if(backup)return backup;
    }
    const campaign=safeDir43(r,'campagne-'+series);
    const index=campaign&&read42(path.join(campaign,role+'.json'),300000);
    if(index){
      check(index.version===1&&matches(index.dir));
      const from=checkedSave43(r,index.dir);
      // Older hosts could produce an empty index before the first save.
      if(role==='invite'){
        if(!from&&index.story!==true)throw Error('reprise');
        const story=from&&story43(from);
        if(story)return {from,index,external:r!==root,story:true};
        if(index.story===true||!from)missingCheckpoint=true;
        if(from&&!guestProfile)guestProfile={from,index,external:r!==root};
      }else if(from)return {from,index,external:r!==root};
      else if(index.native===true||index.revision>0)throw Error('reprise');
    }
    // PC42 never indexed guests. Only recover sessions with local proof
    // of the requested series and role. Skip blank and diagnostic sessions.
    const options=[];
    for(const name of fs.readdirSync(r)){
      if(!matches(name)||path.join(r,name)===ctx.dir)continue;
      const dir=safeDir43(r,name);
      if(!dir)continue;
      const pc=read42(path.join(dir,'profil-pc.json'),65536);
      const info=read42(path.join(dir,'bilan.json'),1024*1024);
      if((pc?.serie??info?.serieDemandee)!==series)continue;
      if(info&&(info.mode!=='partie'||info.role!==role||info.simulation||info.serieDemandee!==series))continue;
      if(!info&&(!pc||!fs.existsSync(path.join(dir,'moteur-pret'))))continue;
      const from=checkedSave43(r,name);
      if(!from)continue;
      if(role==='invite'){
        const story=story43(from);
        const record={from,external:r!==root,story:!!story,mtime:story?.time??0};
        if(story)candidates.push(record);
        else if(!guestProfile)guestProfile=record;
        continue;
      }
      let mtime=0;
      native42(from,(_,st)=>{mtime=Math.max(mtime,st.mtimeMs);});
      options.push({from,mtime,index:{version:1,dir:name,goals:0,earned:[],revision:0},external:r!==root});
    }
    if(options.length)return options.sort((a,b)=>b.mtime-a.mtime)[0];
  }
  if(candidates.length)return candidates.sort((a,b)=>b.mtime-a.mtime)[0];
  if(role==='invite'){
    const backup=backup43(ctx);
    if(backup)return backup;
  }
  if(missingCheckpoint)throw Error('reprise');
  return guestProfile;
}
function trackGuest43(c){
  try{
    let stamp='';
    const count=native42(c.save,(f,s)=>{stamp+=path.relative(c.save,f)+' '+s.size+' '+s.mtimeMs+';';});
    if(!count||stamp===c.guestStamp)return;
    if(!story43(c.save)){c.guestStamp=stamp;return;}
    const dir=path.basename(c.ctx.dir);
    check(/^invite-[a-zA-Z0-9_-]{6}$/.test(dir));
    commit42(c.index,{version:1,dir,native:true,story:true});
    c.guestStamp=stamp;c.localError=false;c.localStory=true;
  }catch{c.localError=true;}
}

class Campaign42 {
  constructor(ctx){
    check(['X','S'].includes(ctx.serie)&&ctx.mode==='partie');
    this.ctx=ctx;this.leader=ctx.slot===0;
    this.root=directory42(path.dirname(ctx.dir));
    this.path=directory42(path.join(this.root,'campagne-'+ctx.serie),true);
    this.index=path.join(this.path,this.leader?'hote.json':'invite.json');
    this.mirror=path.join(ctx.dir,'visite-bilan.json');
    this.save=path.join(ctx.dir,'data','7952987A','saves');
    this.earned=[];this.revision=0;this.completed=0;this.restored=0;this.goals=0;this.baseGoals=0;
    const saved=previous43(ctx,this.root,this.leader?'hote':'invite');
    if(!saved)return;
    this.from=saved.from;
    this.expectStory=!!saved.story;
    this.expectSignature=saved.sha;
    if(!this.leader)return;
    const record=saved.index;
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
    if(!this.from)return;
    try{
      this.restored=restore42(this.from,this.save);
      check(this.restored>0);
      if(!this.leader){
        this.localStory=!!story43(this.save);
        check(!this.expectStory||this.localStory);
        if(this.expectSignature)check(signature43(this.save)===this.expectSignature);
      }
    }catch{throw Error('reprise');}
  }
  store(){
    if(!this.leader||!this.started)return;
    const dir=path.basename(this.ctx.dir);
    const saveDir=this.restored||this.nativeSeen?dir:(this.previous||dir);
    if(!dir||(!this.nativeSeen&&!this.restored))return;
    commit42(this.index,{version:1,dir:saveDir,native:true,goals:this.goals,earned:this.earned,revision:this.revision});
  }
  start(){
    this.started=true;
    if(this.shared&&!this.leader)return;
    if(!this.leader){
      trackGuest43(this);
      this.timer=setInterval(()=>trackGuest43(this),3000);this.timer.unref();return;
    }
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
  stop(){clearInterval(this.timer);if(this.started){if(this.leader)this.poll(false);else if(!this.shared)finishGuest43(this);}}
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
    if(this.failed||this.localError)return ' · Écriture de la campagne à vérifier';
    if(!this.leader&&!this.received)return '';
    return ' · '+this.goals+' rendez-vous · '+this.completed+' contrats · '+(this.completed*100)+' pts chacun · sauvegarde hôte nº '+this.revision;
  }
}
module.exports.Campaign42=Campaign42;


// Shared checkpoint for PC43 R3 only. Both endpoints must select this mode.
// The receiver supplies ALL paths, container names and metadata locally.
// Opaque story records stay in a per-visit tree, never the personal index.
const STORY_MAX=8*1024*1024, STORY_HEADER=84;
const hashStory=b=>crypto.createHash('sha256').update(b).digest();
function same(a,b){return a.length===b.length && crypto.timingSafeEqual(a,b);}
function slotR3(root){
  check(root&&story43(root));
  const slots=[],files=new Map();
  native42(root,(f,s)=>files.set(f,s));
  for(const [f,st] of files){
    const rel=path.relative(root,f).split(path.sep);
    if(rel.length!==5||rel[4]!=='manifest'||!/^SARC\d{4}~[a-f0-9]{16}$/i.test(rel[2]))continue;
    if(!/^v[1-9]\d{0,18}$/.test(rel[3]))continue;
    check(/^[a-f0-9]{16}$/i.test(rel[0])&&/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(rel[1]));
    check(st.size<2048);
    const meta=fs.readFileSync(f),fields=[];
    let i=0;
    while(i<meta.length){
      check(fields.length<4&&i+4<=meta.length);
      const n=meta.readUInt32LE(i);i+=4;
      check(n>0&&n<=128&&i+n<=meta.length);
      fields.push(meta.toString('utf8',i,i+n));i+=n;
    }
    const name=rel[2].split('~')[0],dir=path.dirname(f);
    check(fields.length===4&&fields[0]===name&&fields[1]===name&&fields[2]!==fields[3]);
    const count=path.join(dir,'blobs');
    check(files.get(count)?.size===4&&fs.readFileSync(count).readUInt32LE(0)===2);
    for(const n of ['0','1']){
      const size=files.get(path.join(dir,n))?.size;check(size>0&&size<=STORY_MAX);
    }
    slots.push({dir,meta,name,root,owner:path.join(rel[0],rel[1]),container:rel[2],v:BigInt(rel[3].slice(1)),stamp:st.mtimeMs});
  }
  // Support the observed PC43 story slot only. Never infer a different slot.
  const autos=slots.filter(x=>x.name==='SARC0015');
  check(autos.length>0&&new Set(autos.map(s=>s.owner+'/'+s.container)).size===1);
  return autos.sort((a,b)=>a.v>b.v?-1:a.v<b.v?1:0)[0];
}
function packetR3(s,serie){
  check(serie==='X'||serie==='S');
  const a=fs.readFileSync(path.join(s.dir,'0')),b=fs.readFileSync(path.join(s.dir,'1'));
  check(a.length&&b.length&&a.length+b.length<=STORY_MAX);
  const h=Buffer.alloc(STORY_HEADER);
  h.write('HNHr3v01');h[8]=serie.charCodeAt(0);h.writeUInt32LE(a.length,12);h.writeUInt32LE(b.length,16);
  hashStory(s.meta).copy(h,20);
  hashStory(Buffer.concat([h.subarray(0,52),a,b])).copy(h,52);
  return Buffer.concat([h,a,b]);
}
function headerR3(h,s){
  check(h.length===STORY_HEADER&&h.toString('latin1',0,8)==='HNHr3v01'&&[83,88].includes(h[8])&&!h.subarray(9,12).some(Boolean));
  check(same(h.subarray(20,52),hashStory(s.meta)));
  const one=h.readUInt32LE(12),two=h.readUInt32LE(16);
  check(one&&two&&one+two<=STORY_MAX);
  return one+two;
}
function installR3(c,s,h,payload){
  check(!c.leader&&c.ctx.slot===1&&c.ctx.mode==='partie'&&/^visite-[a-zA-Z0-9_-]{6}$/.test(path.basename(c.ctx.dir)));
  check(payload.length===headerR3(h,s)&&same(hashStory(Buffer.concat([h.subarray(0,52),payload])),h.subarray(52)));
  const stage=fs.mkdtempSync(path.join(directory42(c.ctx.dir),'.histoire-'));
  const root=path.join(stage,'7952987A','saves'),parent=path.join(root,s.owner);
  const dest=path.join(parent,s.container,'v1');
  fs.mkdirSync(dest,{recursive:true});
  // Preserve the guest's own settings. Never import account or player files.
  const own=path.join(s.root,s.owner);
  for(const entry of fs.readdirSync(own)){
    if(/^(Player|SettingsProfileSettings)~[a-f0-9]{16}$/i.test(entry)){
      restore42(directory42(path.join(own,entry)),path.join(parent,entry));
    }
  }
  const split=h.readUInt32LE(12);
  for(const [leaf,buf] of [['0',payload.subarray(0,split)],['1',payload.subarray(split)],['blobs',Buffer.from([2,0,0,0])],['manifest',s.meta]]){
    fs.writeFileSync(path.join(dest,leaf),buf,{flag:'wx',flush:true});
  }
  const verify=packetR3(slotR3(root),String.fromCharCode(h[8]));
  check(same(verify.subarray(52,84),h.subarray(52)));
  const data=path.join(c.ctx.dir,'data');
  check(!fs.existsSync(data));
  fs.renameSync(stage,data);
  c.localStory=true;
}
function readR3(sock,n){
  check(n>0&&n<=STORY_MAX);
  return new Promise((ok,fail)=>{
    function done(){sock.off('readable',read);for(const ev of ['close','end','error'])sock.off(ev,stop);}
    function stop(){done();fail(Error('histoire'));}
    function read(){
      try{
        const buf=sock.read(n);
        if(buf){done();ok(buf);}
        else if(sock.destroyed||sock.readableEnded)stop();
      }catch{stop();}
    }
    for(const ev of ['close','end','error'])sock.once(ev,stop);
    sock.on('readable',read);read();
  });
}
function prepareR3(c){
  check(c.ctx.mode==='partie'&&c.ctx.share===true&&c.ctx.slot===(c.leader?0:1));
  check(c.from&&!c.started&&!c.exchange);
  const record=slotR3(c.from);
  const signature=signature43(c.from);
  let used=false;
  c.exchange=async sock=>{
    check(!used&&!c.started&&sock.authorized&&sock.alpnProtocol==='hnh-c22-duo/7-story-r3');
    used=true;
    const timeout=setTimeout(()=>sock.destroy(),30000);
    try{
      check(fs.readdirSync(directory42(c.ctx.dir)).length===0&&signature43(c.from)===signature);
      if(c.leader){
        c.resume();
        check(signature43(c.save)===signature);
        const packet=packetR3(slotR3(c.save),c.ctx.serie);
        sock.write(packet);
        const ack=await readR3(sock,36);
        check(ack.toString('latin1',0,4)==='HOK1'&&same(ack.subarray(4),packet.subarray(52,84)));
      }else{
        const header=await readR3(sock,STORY_HEADER);
        const body=await readR3(sock,headerR3(header,record));
        check(signature43(c.from)===signature);
        installR3(c,record,header,body);
        c.sourceSerie=String.fromCharCode(header[8]);
        c.seal=signature43(c.save);
        sock.write(Buffer.concat([Buffer.from('HOK1'),header.subarray(52)]));
      }
      if(c.leader)c.seal=signature;
      check(!!c.seal);c.shared=true;
    }finally{clearTimeout(timeout);}
  };
  c.validate=()=>{
    check(c.shared&&fs.readdirSync(directory42(c.ctx.dir)).join()==='data');
    directory42(path.join(c.ctx.dir,'data'));directory42(path.join(c.ctx.dir,'data','7952987A'));
    check(signature43(c.save)===c.seal&&story43(c.save));
  };
}
module.exports.prepareR3=prepareR3;

