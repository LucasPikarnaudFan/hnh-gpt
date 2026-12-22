// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const {spawn}=require('node:child_process');
const readline=require('node:readline');
const path=require('node:path');
const {performance}=require('node:perf_hooks');
const snap=require('./snapshots.cjs');
const {world,extension}=require('./transport/states.cjs');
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
      if(!pending||s.length>760)return this.fail();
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
    if(this.closed||this.pending||line.length>760||line.includes('\n'))throw Error('État du relais');
    return new Promise((resolve,reject)=>{
      this.pending={resolve,reject,timer:setTimeout(()=>this.fail(),1800)};
      this.process.stdin.write(line+'\n');
    });
  }
}
function ok(s){if(s!=='ok')throw Error('Réponse locale inattendue');}
function now(){return Math.trunc(performance.now()*1000);}
// Rust's immutable sender budget is 30 slots/s. Polling every 14 ms
// without a deadline misses the third slot boundary (14, 28, 42 ms).
// Use a ceiling, never two sends closer together than the Rust guard.
const SEND_US=Math.ceil(1e6/30);
// One outstanding callback and one pending wakeup,
// even if several remote states arrive during an asynchronous native call.
// Only the latency preset allows a validated peer state to wake us early.
class StateClock36 {
  constructor(poll,counters,clock=now,schedule=setTimeout,cancel=clearTimeout){
    this.poll=poll;this.stats=counters;this.clock=clock;this.schedule=schedule;this.cancel=cancel;
    this.last=clock();this.running=false;this.pending=false;this.closed=false;
    this.timer=null;this.due=Infinity;this.nextSend=Infinity;
  }
  sent(at){this.nextSend=at+SEND_US;}
  arm(){
    if(this.closed||this.running||this.sleeping)return;
    let at=this.last+(this.pending?8000:14000);
    // Fit the last heartbeat before the sender deadline, preserving the
    // 8 ms lower bound. If a call stalls, never replay missed timer ticks.
    if(this.nextSend<=this.last+14000)at=Math.max(this.last+8000,this.nextSend);
    else if(this.nextSend-at<8000)at=Math.max(this.last+8000,this.nextSend-8000);
    if(this.timer!==null&&this.due<=at)return;
    if(this.timer!==null)this.cancel(this.timer);
    this.due=at;
    if(this.precise){
      const wait=Math.max(100,Math.min(14500,Math.ceil(at-this.clock())));
      // One outstanding mailbox operation. Frames received while asleep
      // overwrite the pending point. No extra polling thread or catch-up burst.
      this.sleeping=true;
      this.precise(wait).then(answer=>{
        this.sleeping=false;
        if(this.closed)return;
        if(answer!=='tick'){this.precise=null;this.stats.timerFallback++;this.arm();return;}
        this.stats.preciseWaits++;this.fire();
      },()=>{this.sleeping=false;this.precise=null;this.arm();});
      return;
    }
    this.timer=this.schedule(()=>this.fire(),Math.max(1,Math.ceil((at-this.clock())/1000)));
  }
  wake(){
    if(this.closed)return;
    if(this.pending)this.stats.wakeMerged++;
    this.pending=true;this.arm();
  }
  async fire(){
    if(this.closed||this.running)return;
    this.timer=null;
    const t=this.clock();
    if(t<this.due){this.arm();return;}
    if(this.pending&&t-this.last<14000)this.stats.wakeEarly++;
    if(t>=this.nextSend)this.nextSend=Infinity;
    this.last=t;this.pending=false;this.running=true;
    try{await this.poll();}
    finally{this.running=false;this.arm();}
  }
  close(){
    this.closed=true;
    if(this.timer!==null)this.cancel(this.timer);
    this.timer=null;
  }
}
function shifted(a,b){return Math.hypot(a[0]-b[0],a[1]-b[1],a[2]-b[2])>0.001;}
class Pair {
  constructor(ctx){
    this.extendedIPC=true;
    this.nick=ctx.mode==='partie'?process.env.HNH_DUO_NICK||'':'';
    if(!/^[A-Za-z0-9_-]{0,16}$/.test(this.nick)||/[\n\r]/.test(this.nick))throw Error('profil');
    this.ctx=ctx;this.transport=new Duo(ctx.slot,ctx.mode,ctx.campaign?.exchange);this.rust=new Rust();this.io=new Rust(ctx);this.lastTick=0n;
    this.range='sans position';this.origin=null;
    this.output=0n;this.lastSeq=0n;this.lastStamp=0n;
    this.active=null;this.link=null;this.packet=null;this.visible=false;
    this.retrait=false;this.started=false;this.running=false;this.stop=false;this.revision=0;
    this.stats={preciseWaits:0,timerFallback:0,oldSample:0,lateSample:0,refusedSample:0,hostClock:0,changed:0,rawChanges:0,localChanges:0,wakeEarly:0,wakeMerged:0,story:0,enemy:0,damage:0,vehicle:0,combat:0,combatActive:0,mission:0,passenger:0,invalidWorld:0,openings:0,losses:0,tx:0,rx:0,written:0,removed:0,discarded:0,writeErrors:0,fatal:0};
    this.transport.on('up',link=>{
      this.reset(); this.link=link; this.stats.openings++;
    });
    this.transport.on('down',()=>{
      this.link=null; this.reset();this.stats.losses++;
    });
    this.transport.on('stale',()=>this.hide());
    this.transport.on('state',state=>this.receive(state));
  }
  receive(state){
    if(this.stop||!this.link||state.session!==this.link.session||state.epoch!==this.link.epoch||
      state.slot!==1-this.ctx.slot)return;
    if(!state.flags)this.hide();
    // Rust adapts its interpolation delay to arrivals in live play. Preserve
    // up to two points from a coalesced read for that path only. Never
    // queue side effects, extend freshness or play old world states.
    this.older=this.previous;this.previous=this.packet;
    this.packet={at:now(),frame:state.frame,extra:state.extra,flags:state.flags};
    this.quick?.wake();
  }
  presence(){
    if(!this.link)return 'Lien interrompu · en attente de ton ami';
    if(!this.hadLocal)return 'En attente de ton personnage · chargement ou transition';
    if(!this.visible||!this.nearby||now()>=this.freshUntil)return 'Pas de position récente de ton ami';
    const p=this.nearby;
    return p.horizontal+' m · dénivelé '+p.vertical+' m · '+this.range+
      ' · '+(now()-p.moved<900000?'déplacement reçu':'position stable')+
      (this.link.clock42?(this.ctx.campaign?.label()||''):' · horaires indépendants');
  }
  hide(){
    this.nearby=null;this.lastRaw=null;this.peerExtra=null;
    this.range='sans position';
    this.revision++;this.world=null;this.older=this.previous=this.packet=null;this.freshUntil=0;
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
    const pkt=this.packet, prior=this.previous, oldest=this.older, revision=this.revision;
    this.older=this.previous=this.packet=null;
    if(pkt){
      if(now()-pkt.at>250000){this.stats.discarded++;this.hide();}
      else{
        if(prior){
          for(const point of [oldest,prior]){
            if(!point||now()-point.at>=100000)continue;
            // The first active packet establishes Rust's clock anchor.
            // Anchor to the newest instead of backdating a new connection.
            if(point.flags&&(!this.freshUntil||now()>=this.freshUntil))continue;
            const result=await r.ask(['rx',point.at,link.peer,point.frame.toString('hex',0,58)].join(' '));
            if(this.stop||link!==this.link||revision!==this.revision)return;
            if(result!=='ok'){
              this.stats.discarded++;this.stats.oldSample++;
              if(result==='err Stale'&&point.flags)continue;
              this.hide();return;
            }
            this.stats.rx++;
          }
          if(now()-pkt.at>250000){this.stats.discarded++;this.hide();return;}
        }
        const ans=await r.ask(['rx',pkt.at,link.peer,pkt.frame.toString('hex',0,58)].join(' '));
        if(this.stop||link!==this.link||revision!==this.revision)return;
        if(ans==='ok'){
          this.world=pkt.flags?pkt.frame.subarray(58):null;
          this.peerExtra=this.world&&link.clock42?pkt.extra:null;
          if(this.peerExtra)this.ctx.campaign?.observe(this.peerExtra);
          if(this.world){
            if(this.world[113])this.stats.hostClock++;
            const raw=[36,40,44].map(i=>pkt.frame.readFloatLE(i));
            if(this.lastRaw&&shifted(this.lastRaw,raw))this.stats.rawChanges++;
            this.lastRaw=raw;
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
        }else{
          this.stats.discarded++;
          if(ans==='err Stale'&&pkt.flags){
            this.stats.lateSample++;
            // Keep only the previously accepted pose within its *original*
            // deadline. Never refresh it or the event state on rejection.
            if(now()>=this.freshUntil)this.hide();
          }else{this.stats.refusedSample++;this.hide();}
        }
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
    if(!(this.extendedIPC?/^\d+ (?:-|[0-9a-f]{688})$/:/^\d+ (?:-|[0-9a-f]{560})$/).test(exchange))throw Error('Échange local');
    const [ts,raw]=exchange.split(' ');
    const tick=BigInt(ts);
    if(rev!==this.revision)return;
    this.lastTick=tick;
    if(send!=='-'){this.visible=true;this.stats.written++;}
    let sample,localWorld,extra=null;
    if(raw!=='-'){
      const record=Buffer.from(raw,'hex');
      if(record.readBigUInt64LE(16)>this.lastSeq){
        sample=snap.unpack(this.ctx,record.subarray(0,52),0,tick,this.lastSeq);
        localWorld=record.subarray(52,280);
        if(this.extendedIPC&&link.clock42&&this.ctx.mode==='partie'){
          const local=record.subarray(280);extra=Buffer.alloc(64);
          local.copy(extra,0,0,32);extra.write(this.nick,32,16,'ascii');extra[48]=1;
          this.ctx.campaign?.award(local);this.ctx.campaign?.share(extra);
        }
        if(!link.clock42)localWorld.fill(0,113,116);
        if(!world(localWorld,this.ctx.slot)){this.stats.invalidWorld++;localWorld.fill(0);}
      }
    }
    const txTime=now();
    if(sample&&sample.t>=this.lastStamp&&sample.t>this.since&&tick-sample.t<=200n&&
       (this.lastSend==null||txTime-this.lastSend>=SEND_US)){
      const p=sample.pose;
      const sent=await r.ask(['tx',txTime,...p.pos,p.heading,p.speed,p.gait].join(' '));
      if(link!==this.link||this.stop)return;
      if(/^frame [0-9a-f]{116}$/.test(sent)){
        const frame=Buffer.concat([Buffer.from(sent.slice(6),'hex'),localWorld],286);
        if(extra&&!extension(extra,this.ctx.slot,frame)){
          this.stats.invalidWorld++;extra=null;
        }
        if(!this.transport.publishFrame(frame,extra))throw Error('Pose locale refusée');
        this.lastSend=txTime;this.cadence?.sent(txTime);
        if(this.origin&&shifted(this.origin,p.pos))this.stats.localChanges++;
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
    const result=await r.ask((this.ctx.mode==='partie'?'live ':'sample ')+now());
    if(current!==this.revision||link!==this.link||this.stop||now()>=this.freshUntil)return;
    if(result==='remove'){if(this.visible)this.hide();return;}
    const parts=result.split(' ');
    if(parts.length!==8||parts[0]!=='pose'||parts[7]!=='1')throw Error('Destinataire inattendu');
    const [x,y,z,heading,speed,gait]=parts.slice(1).map(Number);
    const pose={pos:[x,y,z],heading,speed,gait};
    if(this.origin){
      const [u,v,w]=this.origin;
      const horizontal=Math.hypot(u-x,v-y),vertical=Math.abs(w-z),old=this.nearby;
      const moved=old&&shifted(old.pos,pose.pos);
      if(moved)this.stats.changed++;
      this.nearby={horizontal:Math.round(horizontal),vertical:Math.round(vertical),pos:pose.pos,moved:moved?now():(old?.moved??-Infinity)};
      this.range=(horizontal>60||vertical>8)?'hors de portée':'à proximité';
    }
    if(!this.world){this.hide();return;}
    const base=snap.pack(this.ctx,1,++this.output,tick,pose).toString('hex')+this.world.toString('hex');
    if(!this.extendedIPC)return base;
    const data=this.peerExtra?Buffer.from(this.peerExtra):Buffer.alloc(64);
    if(data[48]===1)this.ctx.campaign?.share(data);
    return base+data.toString('hex');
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
    this.cadence=new StateClock36(()=>this.poll(),this.stats);
    if(this.ctx.mode==='partie'&&process.env.HNH_DUO_TIMER!=='0')this.cadence.precise=us=>this.io.ask('@'+us);
    if(this.ctx.quick===true)this.quick=this.cadence;
    this.cadence.arm();
  }
  report(){return {role:this.ctx.slot===0?'hote':'invite',...this.stats,transport:this.transport.report()};}
  close(){
    if(this.stop)return;
    this.stop=true;this.cadence?.close();
    this.transport.close();this.hide();this.rust.fail();this.io.fail();
  }
}
module.exports={Pair,StateClock36};
