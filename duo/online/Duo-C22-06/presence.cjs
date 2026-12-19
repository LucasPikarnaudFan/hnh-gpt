// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const {spawn}=require('node:child_process');
const path=require('node:path');
const readline=require('node:readline');
const {watch}=require('./monde/garde.cjs');
const {Duo}=require('./transport/duo.cjs');
function guard(pair){
  const child=spawn(path.join(__dirname,'monde/garde.exe'),[String(pair.ctx.slot)],{
    cwd:pair.ctx.dir,windowsHide:true,stdio:['pipe','pipe','ignore']});
  let done=false,sent=0,accepted=0,failed=false,pending;
  const fail=()=>{
    if(done)return;
    failed=true;
    setImmediate(()=>{if(!done)pair.close();});
  };
  child.once('error',fail);child.once('exit',fail);
  child.stdin.on('error',fail);
  const inputs=[];
  readline.createInterface({input:child.stdout}).on('line',line=>{
    if(!inputs.length||line!=='ok '+inputs.shift())return fail();
    accepted++;if(!inputs.length)clearTimeout(pending);
  });
  const stop=watch(pair.transport,pair.ctx.slot,line=>{
    if(failed||inputs.length>=16)return fail();
    const event=line.split(' ')[0];
    if(!inputs.length)pending=setTimeout(fail,2500);
    inputs.push(event==='seen'?'foot':event==='down'?'down':'absent');
    sent++;if(!child.stdin.write(line))fail();
  });
  return {status:()=>({sent,accepted,failed}),close:async()=>{
    stop();done=true;clearTimeout(pending);
    await new Promise(resolve=>{
      if(child.exitCode!==null||child.signalCode)return resolve();
      const timeout=setTimeout(()=>{child.kill();resolve();},750);
      child.once('close',()=>{clearTimeout(timeout);resolve();});
      child.stdin.end();
    });
    if(sent!==accepted)failed=true;
  }};
}
// Local witness moves within 3 m of the observed on-foot position. It sends
// nothing until the primary player is available. Each 24s cycle has a gap.
function follower(state,age){
  if(!state.flags||age<0||age%24000>=18000)return null;
  const [x,y,z]=state.pos;
  const phase=age%24000;
  const movement=Math.min(phase,6000)/6000;
  const dx=1.5+movement;
  return {pos:[x+dx,y+1,z],heading:state.heading,speed:phase<6000?1/6:0,gait:phase<6000?1:0,flags:3};
}
async function witness(pair){
  const d=pair.transport,sim=new Duo(1,'temoin');
  let start,shown=false;
  const stats={cycles:0,hide:0,states:0};
  function hide(){
    if(shown){stats.hide++;sim.clear();shown=false;}
  }
  sim.on('stale',()=>{hide();start=undefined;});
  sim.on('state',state=>{
    if(!state.flags){hide();start=undefined;return;}
    const now=performance.now();
    start??=now;
    const pose=follower(state,now-start);
    if(!pose){hide();return;}
    if(sim.publish(pose)){
      if(!shown)stats.cycles++;
      stats.states++;shown=true;
    }else hide();
  });
  try{
    const port=await d.listen(sim.invitation(),{host:'127.0.0.1',port:0});
    await sim.connect(d.invitation(),{host:'127.0.0.1',port});
    return {stats,close:()=>sim.close()};
  }catch(e){sim.close();throw e;}
}
function simulator(ctx,ms){
  if(!Number.isInteger(ms)||ms<500||ms>120000)throw Error('duree');
  const app=spawn(path.join(__dirname,'acteurs/duo_section_test.exe'),['--simulate',String(ms)],{
    env:{...process.env,...ctx.env},cwd:ctx.dir,windowsHide:true,stdio:['ignore','pipe','ignore']});
  let line='';
  app.stdout.on('data',b=>{if(line.length<320)line+=b;});
  const result=new Promise((resolve,reject)=>{
    app.once('error',()=>reject(Error('simulation')));
    app.once('close',code=>{
      const m=line.trim().match(/^synthetic local=(\d+) samples=(\d+) fresh=(\d+) arrivals=(\d+) retired=(\d+)$/);
      if(!m||code!==0||Number(m[1])!==ctx.slot||Number(m[3])<=0)return reject(Error('simulation'));
      const [,slot,samples,fresh,arrivals,retired]=m.map(Number);
      resolve({slot,samples,fresh,arrivals,retired});
    });
  });
  return {result,stop:()=>{if(app.exitCode===null)app.kill();}};
}
module.exports={guard,follower,witness,simulator};
