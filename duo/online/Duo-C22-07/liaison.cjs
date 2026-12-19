// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const {spawn}=require('node:child_process');
const readline=require('node:readline');
const path=require('node:path');
const {performance}=require('node:perf_hooks');
const snap=require('./snapshots.cjs');
const {world}=require('./transport/states.cjs');
const {Duo}=require('./transport/duo.cjs');
class Rust {
  constructor(ctx) {
    this.pending=null;
    this.ready=ctx?new Promise((resolve,reject)=>{
      this.pending={resolve,reject,timer:setTimeout(()=>this.fail(),2000)};
    }):Promise.resolve('ready');
    this.process=spawn(ctx?path.join(__dirname,'sections','sections.exe'):path.join(__dirname,'poses','relais.exe'),[],{
      env:ctx?{...process.env,...ctx.env}:process.env,
      windowsHide:true,stdio:['pipe','pipe','ignore'],cwd:__dirname});
    this.process.once('error',()=>this.fail());
    this.process.once('exit',()=>this.fail());
    this.process.stdin.on('error',()=>this.fail());
    readline.createInterface({input:this.process.stdout,crlfDelay:Infinity}).on('line',s=>{
      const pending=this.pending;
      if(!pending||s.length>640)return this.fail();
      this.pending=null;clearTimeout(pending.timer);pending.resolve(s);
    });
  }
  fail(){
    if(this.closed)return;
    this.closed=true;
    if(this.pending){
      clearTimeout(this.pending.timer);this.pending.reject(Error('Relais arrêté'));this.pending=null;
    }
    this.process.stdin.destroy();
    if(this.process.exitCode===null)this.process.kill();
  }
  async ask(line){
    if(this.closed||this.pending||line.length>640||line.includes('\n'))throw Error('État du relais');
    return new Promise((resolve,reject)=>{
      this.pending={resolve,reject,timer:setTimeout(()=>this.fail(),1800)};
      this.process.stdin.write(line+'\n');
    });
  }
}
function ok(s){if(s!=='ok')throw Error('Réponse locale inattendue');}
function now(){return Math.trunc(performance.now()*1000);}
class Pair {
  constructor(ctx){
    this.ctx=ctx;this.transport=new Duo(ctx.slot,ctx.mode);this.rust=new Rust();this.io=new Rust(ctx);this.lastTick=0n;
    this.range='sans position';this.origin=null;
    this.output=0n;this.lastSeq=0n;this.lastStamp=0n;
    this.active=null;this.link=null;this.packet=null;this.visible=false;
    this.retrait=false;this.started=false;this.running=false;this.stop=false;this.revision=0;
    this.stats={story:0,enemy:0,damage:0,vehicle:0,combat:0,combatActive:0,mission:0,passenger:0,invalidWorld:0,openings:0,losses:0,tx:0,rx:0,written:0,removed:0,discarded:0,writeErrors:0,fatal:0};
    this.transport.on('up',link=>{
      this.reset(); this.link=link; this.stats.openings++;
    });
    this.transport.on('down',()=>{
      this.link=null; this.reset();this.stats.losses++;
    });
    this.transport.on('stale',()=>this.hide());
    this.transport.on('state',state=>{
      if(!this.link||state.session!==this.link.session||state.epoch!==this.link.epoch||
        state.slot!==1-this.ctx.slot)return;
      if(!state.flags)this.hide();
      this.packet={at:now(),frame:state.frame,flags:state.flags};
    });
  }
  hide(){
    this.range='sans position';
    this.revision++;this.world=null;this.packet=null;this.freshUntil=0;
    if(this.visible){this.stats.removed++;this.visible=false;}
    this.lastTick=0n;this.retrait=true;
  }
  reset(){
    this.hide();this.origin=null;this.lastSend=null;this.hadLocal=false;
  }
  async clock(){
    const t=await this.rust.ask('clock');
    if(!/^clock [0-9]+$/.test(t))throw Error('Horloge locale');
    return BigInt(t.slice(6));
  }
  async step(){
    const r=this.rust, link=this.link;
    if(this.retrait){
      const result=await this.io.ask('-');
      if(result==='busy')return;
      this.retrait=false;
    }
    if(!link&&!this.active)return;
    if(link!==this.active){
      ok(await r.ask('down'));
      this.active=null;
      if(!link||link!==this.link){await this.io.ask('-');return;}
      const t=await this.clock();
      this.since=t;
      ok(await r.ask(['open',this.ctx.slot,link.session,link.epoch].join(' ')));
      this.active=link;
    }
    if(!link||this.link!==link||this.stop)return;
    const pkt=this.packet, revision=this.revision;this.packet=null;
    if(pkt){
      if(now()-pkt.at>250000){this.stats.discarded++;this.hide();}
      else{
        const ans=await r.ask(['rx',now(),link.peer,pkt.frame.toString('hex',0,58)].join(' '));
        if(this.stop||link!==this.link||revision!==this.revision)return;
        if(ans==='ok'){
          this.world=pkt.flags?pkt.frame.subarray(58):null;
          if(this.world){
            if(this.world[116])this.stats.story++;
            if(this.world[148])this.stats.enemy++;
            if(this.world[196])this.stats.damage++;
            if(this.world[0])this.stats.vehicle++;
            if([2,4].includes(this.world[0]))this.stats.passenger++;
            if(this.world[48])this.stats.combat++;
            if(this.world[48]&&(this.world[49]&15))this.stats.combatActive++;
            if(this.world[80]&&this.world[81]>=1&&this.world[81]<=3)this.stats.mission++;
          }
          this.stats.rx++;
          this.freshUntil=pkt.flags?pkt.at+250000:0;
        }else{this.stats.discarded++;this.hide();}
      }
    }
    if(this.stop||link!==this.link)return;
    if(this.visible&&now()>=this.freshUntil)this.hide();
    // Sample before swapping the mailbox. Do not retain a queued transform
    // for the next timer tick. Keep the last native timestamp conservative.
    const rev=this.revision;
    const remote=await this.sampleNow(link,this.lastTick);
    if(link!==this.link||this.stop||rev!==this.revision)return;
    const send=(remote&&now()<this.freshUntil)?remote:'-';
    const exchange=await this.io.ask(send);
    if(link!==this.link||this.stop||exchange==='busy')return;
    if(!/^\d+ (?:-|[0-9a-f]{560})$/.test(exchange))throw Error('Échange local');
    const [ts,raw]=exchange.split(' ');
    const tick=BigInt(ts);
    if(rev!==this.revision)return;
    this.lastTick=tick;
    if(send!=='-'){this.visible=true;this.stats.written++;}
    let sample,localWorld;
    if(raw!=='-'){
      const record=Buffer.from(raw,'hex');
      if(record.readBigUInt64LE(16)>this.lastSeq){
        sample=snap.unpack(this.ctx,record.subarray(0,52),0,tick,this.lastSeq);
        localWorld=record.subarray(52);
        if(!world(localWorld,this.ctx.slot)){this.stats.invalidWorld++;localWorld.fill(0);}
      }
    }
    if(sample&&sample.t>=this.lastStamp&&sample.t>this.since&&tick-sample.t<=200n){
      const p=sample.pose;
      const sent=await r.ask(['tx',now(),...p.pos,p.heading,p.speed,p.gait].join(' '));
      if(link!==this.link||this.stop)return;
      if(/^frame [0-9a-f]{116}$/.test(sent)){
        if(!this.transport.publishFrame(Buffer.concat([Buffer.from(sent.slice(6),'hex'),localWorld],286)))throw Error('Pose locale refusée');
        this.origin=p.pos;this.lastSeq=sample.seq; this.lastStamp=sample.t;
        this.hadLocal=true; this.stats.tx++;
      }else if(sent!=='none')throw Error('Pose invalide');
    }
    if(!this.hadLocal||tick-this.lastStamp>230n){
      if(this.hadLocal){this.transport.clear();await r.ask('tx '+now()+' -');this.hadLocal=false;this.hide();}
      return;
    }
  }
  async sampleNow(link,tick){
    const r=this.rust;
    if(!this.hadLocal||!tick||now()>=this.freshUntil){if(this.visible)this.hide();return;}
    const current=this.revision;
    const result=await r.ask('sample '+now());
    if(current!==this.revision||link!==this.link||this.stop||now()>=this.freshUntil)return;
    if(result==='remove'){if(this.visible)this.hide();return;}
    const parts=result.split(' ');
    if(parts.length!==8||parts[0]!=='pose'||parts[7]!=='1')throw Error('Destinataire inattendu');
    const [x,y,z,heading,speed,gait]=parts.slice(1).map(Number);
    const pose={pos:[x,y,z],heading,speed,gait};
    if(this.origin){
      const [u,v,w]=this.origin;
      this.range=(Math.hypot(u-x,v-y)>60||Math.abs(w-z)>8)?'hors de portée':'à proximité';
    }
    if(!this.world){this.hide();return;}
    return snap.pack(this.ctx,1,++this.output,tick,pose).toString('hex')+this.world.toString('hex');
  }
  async poll(){
    if(this.running||this.stop)return;
    if(this.rust.closed||this.io.closed){this.stats.fatal++;this.close();return;}
    this.running=true;
    try{await this.step();}
    catch{if(!this.stop){this.stats.fatal++;this.close();}}
    finally{this.running=false;}
  }
  async start(){
    if(this.started)throw Error('Déjà en cours');
    this.started=true;if(await this.io.ready!=='ready')throw Error('Initialisation locale');await this.clock();
    this.timer=setInterval(()=>this.poll(),14);
  }
  report(){return {role:this.ctx.slot===0?'hote':'invite',...this.stats,transport:this.transport.report()};}
  close(){
    if(this.stop)return;
    this.stop=true;clearInterval(this.timer);
    this.transport.close();this.hide();this.rust.fail();this.io.fail();
  }
}
module.exports={Pair};
