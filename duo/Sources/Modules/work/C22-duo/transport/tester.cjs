// SPDX-License-Identifier: GPL-3.0-or-later
// Loopback only. No transport destination or credential accepted on the command line.
'use strict';
const fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const assert=require('node:assert/strict');
const {fork}=require('node:child_process');
const {once}=require('node:events');
const {setTimeout:pause}=require('node:timers/promises');
const {Duo}=require('./duo.cjs');
const {Receiver,encode,Frames}=require('./states.cjs');
const IP='127.0.0.1';
function pose(slot,x) {return {pos:[x,slot*10,3],heading:slot?-1:1,speed:2.5,gait:1,flags:3};}
const neutral={pos:[0,0,0],heading:0,speed:0,gait:0,flags:0};
function check(frame,context,slot,x){
  assert.equal(frame.slot,slot);
  assert.equal(frame.session,context.session);assert.equal(frame.epoch,context.epoch);
  assert.equal(frame.pos[0],x);
  assert(frame.frame.equals(encode(slot,context.session,context.epoch,frame.seq,frame.t_ms,
    frame.flags?pose(slot,x):neutral)));
}
function unit(){
  const rx=new Receiver(1,111,12),good=encode(1,111,12,1,0,pose(1,1));
  assert.equal(rx.apply(good),'accepted');const prev=rx.state;
  const cases={version:b=>b[16]=2,role:b=>b[18]=0,session:b=>b[24]=12,
    epoch:b=>b[4]=13,type:b=>b[17]=2,value:b=>b.writeFloatLE(NaN,36)};
  for(const [kind,f] of Object.entries(cases)){
    const b=encode(1,111,12,2,34,pose(1,2));f(b);
    assert.equal(rx.apply(b),kind);assert.equal(rx.state,prev);
  }
  assert.equal(rx.apply(good.subarray(0,9)),'length');
  assert.equal(rx.apply(good),'duplicate');
  assert.equal(rx.apply(encode(1,111,12,2,0,pose(1,1))),'late');
  assert.equal(rx.apply(encode(1,111,12,3,200,pose(1,3))),'accepted');
  assert.equal(rx.apply(encode(1,111,12,2,34,pose(1,2))),'late');
  const chunks=Buffer.concat([good,good,good.subarray(0,9)]);
  for(let n=1;n<chunks.length;n++){
    const parser=new Frames();let count=0;
    const take=b=>{assert(b.equals(good));count++;};
    parser.consume(chunks.subarray(0,n),take);parser.consume(chunks.subarray(n),take);
    assert.equal(count,2);assert.equal(parser.used,9);parser.clear();assert.equal(parser.used,0);
  }
  return {invalid_frames:10,split_points:chunks.length-1,partial_bytes:9};
}
async function guest(){
  const d=new Duo(1);
  let link,down=0,old=null,received=[],stale=0;
  d.on('up',ev=>{assert.equal(ev.slot,1);assert.equal(ev.peer,0);link=ev;});
  d.on('state',ev=>received.push(ev));
  d.on('stale',ev=>{assert.equal(ev.peer,0);stale++;});
  d.on('down',ev=>{assert.equal(ev.peer,0);down++;link=null;received=[];});
  process.on('disconnect',()=>d.close());
  process.on('message',async msg=>{
    try {
      if(msg.cmd==='connect'){
        const admitted=await d.connect(msg.host,{host:IP,port:msg.port});
        assert.equal(admitted,link);
        if(old) {
          assert.notEqual(old.epoch,link.epoch);assert.notEqual(old.session,link.session);
          assert.equal(d.publishFrame(old.frame),false);
        }
      } else if(msg.cmd==='emit') {
        const f=encode(1,link.session,link.epoch,1,0,pose(1,24));
        assert(d.publishFrame(f));assert(!d.publishFrame(f));old={...link,frame:f};
      } else if(msg.cmd==='verify'){
        for(let i=0;i<60 && received.length<msg.n;i++)await pause(15);
        assert.equal(received.length,msg.n);
        check(received.at(-1),link,0,msg.x);
      } else if(msg.cmd==='expired'){
        for(let i=0;i<60 && stale<msg.n;i++) await pause(15);
        assert.equal(stale,msg.n);assert(d.connected);
      } else if(msg.cmd==='cut'){
        d.disconnect();assert(!d.connected);assert.equal(down,1);assert(!d.publish(pose(1,77)));
      } else if(msg.cmd==='ready'){
        assert.equal(received.length,0);assert(d.connected);
      } else if(msg.cmd==='silent'){
        // Sleep only the guest process, with a live TCP connection.
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,5500);
        for(let i=0;i<60 && d.connected;i++)await pause(15);
        assert(!d.connected);
      } else if(msg.cmd==='report'){
        d.close();assert.equal(down,2);
        process.send({ok:true,report:d.report()},()=>process.disconnect());return;
      } else throw Error('command');
      process.send({ok:true});
    } catch {process.exit(3);}
  });
  process.send({invitation:d.invitation()});
}
async function main(){
  const parserTests=unit();
  const h=new Duo(0),other=new Duo(1);
  const c=fork(__filename,['guest'],{silent:true,windowsHide:true});
  const done=once(c,'exit');
  let output=0;c.stdout.on('data',b=>output+=b.length);c.stderr.on('data',b=>output+=b.length);
  const ask=async(cmd,params={})=>{
    const reply=once(c,'message');
    c.send({cmd,...params});
    const [msg]=await reply;assert(msg.ok);return msg;
  };
  let link,stale=0,down=0;
  h.on('up',ctx=>{link=ctx;assert.equal(ctx.slot,0);assert.equal(ctx.peer,1);});
  h.on('stale',()=>stale++);h.on('down',()=>{down++;link=null;});
  try {
    const [{invitation}]=await once(c,'message');
    assert.notEqual(process.pid,c.pid);
    assert(!invitation.includes('PRIVATE'));
    await assert.rejects(h.listen(h.invitation()),/invitation/);
    await assert.rejects(h.listen(invitation.slice(0,-10)),/invitation/);
    await assert.rejects(h.listen(invitation,{host:'0.0.0.0'}),/remote_disabled/);
    await assert.rejects(h.listen(invitation,{host:'0.0.0.0',allowRemote:true}),/endpoint/);
    await assert.rejects(h.listen(invitation,{host:'::',allowRemote:true}),/endpoint/);
    await assert.rejects(other.listen(invitation),/role_or_busy/);
    const port=await h.listen(invitation,{host:IP,port:0});
    await assert.rejects(other.connect(h.invitation(),{host:IP,port}));
    other.close();assert(!h.connected);
    const admit=()=>ask('connect',{host:h.invitation(),port});
    await admit();assert(h.connected);assert(h.report().denied>0);
    const first=link;
    const next=once(h,'state');
    await ask('emit');const [got]=await next;check(got,first,1,24);
    assert.equal(h.publish({...pose(0,1),flags:0}),false);
    assert.equal(h.publish({...pose(0,1),heading:Infinity}),false);
    for(let i=1;i<=200;i++)assert(h.publish(pose(0,i)));
    await ask('verify',{n:2,x:200});
    await ask('expired',{n:1});
    await pause(60);assert.equal(stale,1);
    assert(h.publish(pose(0,201)));await ask('verify',{n:3,x:201});
    h.clear();await ask('expired',{n:2});
    const cut=once(h,'down');
    await ask('cut');await cut;assert.equal(down,1);assert(!h.connected);
    assert(!h.publish(pose(0,909)));
    await admit();assert.notEqual(first.session,link.session);assert.notEqual(first.epoch,link.epoch);
    await pause(120);await ask('ready');
    const again=once(h,'state');await ask('emit');check((await again)[0],link,1,24);
    h.publish(pose(0,202));await ask('verify',{n:1,x:202});
    await pause(1100);assert(h.connected);await ask('expired',{n:3});
    const last=once(h,'down');
    const silence=ask('silent');
    await last;assert.equal(h.report().timeouts,1);await silence;
    const guest=(await ask('report')).report;
    assert.equal(down,2);h.close();
    const [exit]=await done;assert.equal(exit,0);assert.equal(output,0);
    const host=h.report();assert.equal(host.accepted,2);assert.equal(guest.accepted,4);
    assert.equal(host.coalesced,198);
    for(const result of [host,guest]){
      assert.equal(result.admissions,2);assert.equal(result.disconnects,2);
      assert(result.local_only);assert.equal(result.connected,false);
    }
    const proof={utc:new Date().toISOString(),node:process.version,scope:'loopback',
      independent_processes:2,game:false,synthetic:true,video:false,audio:false,
      uninvited_denied:true,reconnected:true,context_rotated:true,expired_hidden:true,
      no_retransmit:true,no_child_logs:true,silent_loss_detected:true,unit:parserTests,host,guest};
    const json=JSON.stringify(proof,null,2);
    assert(!/BEGIN |CM02\.2\.|[a-z]:\\|\b(?:\d+\.){3}\d+\b|password|token|secret|certificat|pseudo|pid\b/i.test(json));
    fs.writeFileSync(path.join(__dirname,'preuve.json'),json+'\n',{encoding:'utf8'});
    console.log(json);
  } finally {other.close();h.close();if(c.exitCode===null)c.kill();}
}
os.setPriority(0,os.constants.priority.PRIORITY_LOW);
const guard=setTimeout(()=>{process.exit(2);},16000);
(process.argv[2]==='guest'?guest():main()).then(()=>clearTimeout(guard)).catch(e=>{
  console.error('Échec du test',e.name,e.stack?.match(/tester\.cjs:\d+:\d+/g)||[]);
  process.exit(1);
});
