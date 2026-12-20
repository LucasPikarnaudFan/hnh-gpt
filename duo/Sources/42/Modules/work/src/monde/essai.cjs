// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const os=require('node:os'),fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {spawnSync}=require('node:child_process');
const {once}=require('node:events');
const {setTimeout:pause}=require('node:timers/promises');
const {Duo,prepareIdentity}=require('../../../../../Duo-C22-42/transport/duo.cjs');
const {watch}=require('./garde.cjs');
async function run(){
  os.setPriority(0,os.constants.priority.PRIORITY_LOW);
  const incoming=[];
  for await (const chunk of process.stdin) incoming.push(chunk);
  const credentials=Buffer.concat(incoming).toString('utf8').trim().split(String.fromCharCode(10));
  assert.equal(credentials.length,2);
  credentials.forEach((s,i)=>prepareIdentity(i,JSON.parse(s)));
  credentials.length=0;
  const a=new Duo(0),b=new Duo(1);
  const rows=[[],[]], off=[a,b].map((d,i)=>watch(d,i,line=>rows[i].push(line)));
  const pose={pos:[1,2,3],heading:1,speed:1,gait:1,flags:3};
  async function send(){
    const got=Promise.all([once(a,'state'),once(b,'state')]);
    assert(a.publish(pose)&&b.publish(pose));await got;
  }
  try{
    const port=await a.listen(b.invitation(),{host:'127.0.0.1'});
    const admit=()=>b.connect(a.invitation(),{host:'127.0.0.1',port});
    await admit();
    await send();await send();await send();
    const hidden=Promise.all([once(a,'stale'),once(b,'stale')]);
    a.clear();b.clear();await hidden;
    await send();
    const lost=once(a,'down');b.disconnect();await lost;
    await admit();await send();
    const end=once(b,'down');a.disconnect();await end;
    await pause(20);off.forEach(f=>f());
    const expected=['absent','foot','absent','foot','down','absent','foot','down'];
    const proofs=rows.map((lines,i)=>{
      assert.equal(lines.length,expected.length);
      const replay=spawnSync(path.join(__dirname,'garde.exe'),[String(i)],{
        windowsHide:true,timeout:2500,input:lines.join(''),encoding:'utf8'});
      assert.equal(replay.status,0);
      assert.deepEqual(replay.stdout.trim().split(/\r?\n/),expected.map(s=>'ok '+s));
      return {slot:i,transitions:expected};
    });
    const report={utc:new Date().toISOString(),loopback:true,real_Duo_events:true,
      synthetic_poses:true,replayed_locally:true,game:false,mission_commit:false,
      gameplay_commands_sent:0,saves_accessed:0,profiles:proofs};
    fs.writeFileSync(path.join(__dirname,'preuve.json'),JSON.stringify(report,null,2)+'\n');
    console.log('2 rôles, 16 transitions vérifiées par le garde local.');
  }finally{a.close();b.close();}
}
const guard=setTimeout(()=>process.exit(2),10000);
run().then(()=>clearTimeout(guard)).catch(e=>{
  console.error('Échec',e.name,e.stack?.match(/essai\.cjs:\d+:\d+/g)||[]);process.exit(1);
});
