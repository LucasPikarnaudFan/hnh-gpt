// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {spawn}=require('node:child_process');
const net=require('node:net');
const {once}=require('node:events');
const {createInterface}=require('node:readline');
const {Duo}=require('./transport/duo.cjs');
const {witness,follower}=require('./presence.cjs');
const {config}=require('./duo.cjs');
const {envFor}=require('./hote-local.cjs');
const wait=require('node:timers/promises').setTimeout;
async function test(){
  const {interpret}=require('./analyse.cjs');
  const log=interpret(['[Hote] C22 duo: first pose applied','ignore','C22 duo: retirement requested','C22 duo: retirement confirmed','C22 duo: creation requested']);
  assert(log.premiere_pose_appliquee===1&&log.retrait_confirme===1&&log.retrait_demande===1&&log.creation_demandee===1);
  assert(!log.blocage&&!log.module_actif);
  const pos={pos:[1,2,3],heading:0.1,gait:1,flags:3,speed:1};
  assert.throws(()=>config('192.0.2.1',40000,''));
  assert.throws(()=>config('localhost',40000,''));
  assert.throws(()=>config('',0,''));
  assert.equal(config('127.0.0.1',41000,'').allowRemote,false);
  assert.equal(config('192.0.2.1',41000,'RESEAU').allowRemote,true);
  const a=envFor({dir:'C:\\test\\a',env:{}},'C:\\test\\coop','C:\\jeu\\title');
  const b=envFor({dir:'C:\\test\\b',env:{}},'C:\\test\\coop','C:\\jeu\\title');
  for(const name of ['LARP_DATA_DIR','LARP_CACHE_DIR','VICTORY_SCRIPTHOOK_DIR']){
    assert.notEqual(a[name],b[name]);assert(a[name].startsWith('C:\\test\\a\\'));assert(b[name].startsWith('C:\\test\\b\\'));
  }
  assert.equal(follower(pos,18000),null);assert.equal(follower(pos,23999),null);
  assert.equal(follower(pos,24000).pos[0],2.5);
  assert.equal(follower({...pos,flags:0},1),null);
  const h=new Duo(0,'temoin'),wrong=new Duo(1,'partie');
  try{
    const port=await h.listen(wrong.invitation(),{host:'127.0.0.1',port:0});
    await assert.rejects(wrong.connect(h.invitation(),{host:'127.0.0.1',port}));
    assert(!h.connected&&!wrong.connected);
  }finally{h.close();wrong.close();}
  const transport=new Duo(0,'temoin');
  let bot;
  try{
    bot=await witness({transport});
    const ready=once(transport,'state',{signal:AbortSignal.timeout(2500)});
    assert(transport.publish(pos));
    const [frame]=await ready;
    assert.equal(frame.slot,1);assert.deepEqual(frame.pos,[2.5,3,3]);
    const hidden=once(transport,'stale',{signal:AbortSignal.timeout(2000)});
    transport.clear();await hidden;await wait(60);assert(bot.stats.hide===1);
    const again=once(transport,'state',{signal:AbortSignal.timeout(2000)});
    assert(transport.publish(pos));await again;assert(bot.stats.cycles===2);
  }finally{bot?.close();transport.close();}
  const server=net.createServer();server.listen(0,'127.0.0.1');await once(server,'listening');
  const port=server.address().port;await new Promise(r=>server.close(r));
  const child=[],tickets=[],jobs=[],proof=[];
  let started=false;
  try{
    for(const [slot,role] of ['hote','invite'].entries()){
      const x=spawn(process.execPath,[path.join(__dirname,'duo.cjs'),role,'diagnostic','--court'],{
        cwd:__dirname,windowsHide:true,stdio:['pipe','pipe','pipe']});
      child.push(x);
      x.stdin.on('error',()=>{});
      const lines=createInterface({input:x.stdout,crlfDelay:Infinity});
      x.stderr.resume();
      let ticket=false,folder;
      lines.on('line',line=>{
        if(line.startsWith('Adresse IP'))x.stdin.write('\n');
        if(line.startsWith('Port TCP'))x.stdin.write(port+'\n');
        if(line.startsWith('diagnostic-CM02.')){
          tickets[slot]=line;ticket=true;
          if(tickets[0]&&tickets[1]&&!started){started=true;child[0].stdin.write(tickets[1]+'\n');}
        }
        if(line.startsWith('En écoute'))child[1].stdin.write(tickets[0]+'\n');
        const match=/^Bilan local dans sessions\/((?:hote|invite)-[A-Za-z0-9_-]+)\/bilan.json$/.exec(line);
        if(match)folder=match[1];
      });
      jobs.push((async()=>{
        const [code]=await once(x,'close',{signal:AbortSignal.timeout(21000)});
        assert(ticket&&folder&&code===0,'Échec du profil '+slot+', code '+code);
        const raw=fs.readFileSync(path.join(__dirname,'sessions',folder,'bilan.json'),'utf8');
        assert(!/CM02\.2\.|BEGIN |127\.0\.0|C:\\|invite-|hote-|PRIVATE KEY|heading|\.exe|\.dll|\.asi/.test(raw));
        const s=JSON.parse(raw);
        assert.equal(s.cpp.slot,slot);assert(s.cpp.fresh>=15&&s.cpp.arrivals>=1);
        assert(s.relais.transport.local_only&&s.relais.rx>10&&s.relais.written>10&&s.presence.accepted>=3);
        assert(!s.presence.failed&&!s.jeuLance);
        proof[slot]=s;
      })());
    }
    await Promise.all(jobs);
  }finally{for(const x of child)if(x.exitCode===null)x.kill();}
  const result={utc:new Date().toISOString(),mode:'boucle locale',jeu:false,profil_independant:true,
      temoin_deux_apparitions_reseau:true,entre_modes:'refus',resultats:proof};
  fs.writeFileSync(path.join(__dirname,'preuve-profils.json'),JSON.stringify(result,null,2)+'\n');
  console.log('OK',proof.map(p=>[p.cpp.slot,p.cpp.fresh,p.relais.rx,p.presence.accepted]));
}
process.exitCode=1;test().then(()=>{process.exitCode=0;},e=>{console.error(e.message);});
