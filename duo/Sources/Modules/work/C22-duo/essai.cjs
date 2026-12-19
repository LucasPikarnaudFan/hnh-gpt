// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {spawn,fork}=require('node:child_process');
const {once}=require('node:events');
const wait=require('node:timers/promises').setTimeout;
const snap=require('./snapshots.cjs'),{Pair}=require('./liaison.cjs');
async function side(slot){
  const ctx=snap.fresh(slot,path.join(__dirname,'sessions')), pair=new Pair(ctx), d=pair.transport;
  let mock;
  const close=()=>{pair.close();if(mock&&mock.exitCode===null)mock.kill();};
  process.on('disconnect',close);
  process.on('message',async msg=>{
    try{
      switch(msg.type){
        case 'listen':process.send({port:await d.listen(msg.invitation,{host:'127.0.0.1',port:0})});break;
        case 'connect':await d.connect(msg.invitation,{host:'127.0.0.1',port:msg.port});process.send({ok:true});break;
        case 'simulate':{
          mock=spawn(path.join(__dirname,'acteurs','duo_section_test.exe'),['--simulate','5500'],{cwd:ctx.dir,env:{...process.env,...ctx.env},windowsHide:true,stdio:['ignore','pipe','ignore']});
          let out='';mock.stdout.on('data',data=>out+=data);
          mock.once('close',code=>{
            if(!process.connected)return;
            const m=out.match(/synthetic local=(\d+) samples=(\d+) fresh=(\d+) arrivals=(\d+) retired=(\d+)/);
            process.send({code,cpp:m?m.slice(1).map(Number):[],proof:pair.report()});
          });break;
        }
        case 'disconnect':d.disconnect();process.send({ok:true});break;
        case 'check':process.send({gone:!pair.visible && pair.next==='-',admitted:d.connected});break;
        case 'end':close();process.disconnect();break;
      }
    }catch{process.send({error:msg.type});}
  });
  await pair.start();
  process.send({invitation:d.invitation()});
}
async function test(){
  const children=[];
  const request=(child,msg)=>{
    const p=once(child,'message',{signal:AbortSignal.timeout(10500)}).then(([data])=>{
      assert(!data.error,'phase '+data.error);return data;
    });
    if(msg)child.send(msg);
    return p;
  };
  try{
    const pending=[0,1].map(slot=>{
      const c=fork(__filename,['side',String(slot)],{cwd:__dirname,windowsHide:true,stdio:['ignore','ignore','pipe','ipc']});
      c.stderr.on("data",line=>{if(process.env.C22_TEST_EVIDENCE && /^write [A-Z]+ \w+/m.test(String(line)))process.stderr.write(String(line).match(/write [A-Z]+ \w+/)[0]+"\n")});children.push(c);return request(c);
    });
    const [a,b]=children,[ia,ib]=await Promise.all(pending);
    const {port}=await request(a,{type:'listen',invitation:ib.invitation});
    const connect={type:'connect',invitation:ia.invitation,port};
    await request(b,connect);
    const ends=children.map(c=>new Promise((resolve,reject)=>{
      function check(data){if(data.cpp){c.off('message',check);resolve(data);}}
      c.on('message',check);c.send({type:'simulate'});
      setTimeout(()=>reject(Error('Délai du simulateur')),8500).unref();
    }));
    await wait(1900);
    await request(b,{type:'disconnect'});
    await wait(930);
    const gone=await Promise.all(children.map(c=>request(c,{type:'check'})));
    assert(gone.every(x=>x.gone&&!x.admitted),'Pose non retirée');
    await request(b,connect);
    const results=await Promise.all(ends);
    for(const [i,d] of results.entries()){
      const [slot,samples,fresh,arrivals,retires]=d.cpp;
      assert(d.code===0&&slot===i&&samples>=40&&fresh>10&&arrivals===2&&retires===1,'Simulateur '+JSON.stringify([d.code,...d.cpp,d.proof]));
      assert(d.proof.openings===2&&d.proof.losses===1&&!d.proof.fatal&&d.proof.rx>0&&d.proof.written>0&&!d.proof.writeErrors);
    }
    await wait(720);
    const expired=await Promise.all(children.map(c=>request(c,{type:'check'})));
    assert(expired.every(x=>x.gone&&x.admitted),'Expiration');
    const proof={utc:new Date().toISOString(),portee:'boucle locale',jeu:false,video:false,processus_par_cote:4,
       champs_cpp:['local','samples','fresh','arrivals','retired'],retrait_sur_perte:true,expiration:true,resultats:results};
    fs.writeFileSync(path.join(__dirname,'preuve-duo.json'),JSON.stringify(proof,null,2));
    console.log(JSON.stringify(proof));
  }finally{for(const child of children){if(child.connected)child.send({type:'end'});}}
}
if(process.argv[2]==='side'&&process.send)side(Number(process.argv[3])).catch(()=>process.exit(1));
else {process.exitCode=1;test().then(()=>{process.exitCode=0;},e=>{console.error(e.message);});}
