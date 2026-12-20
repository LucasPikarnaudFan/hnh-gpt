// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const states = require('../../../Duo-C22-42/transport/states.cjs');
// The current wire appends a world block. This relay owns only the 58-byte CM02 slice.
const encode=(...args)=>states.encode(...args).subarray(0,58);
const exe=process.argv[2] || require('node:path').join(__dirname,'relais.exe');
for (const local of [0,1]) {
  const other=1-local, session=0xfffffff1, epoch=0xfffffff0;
  const on={pos:[-3,1.25,7],heading:0.875,speed:2.5,gait:2,flags:3};
  const hide={pos:[0,0,0],heading:0,speed:0,gait:0,flags:0};
  const incoming=encode(other,session,epoch,1,0,on).toString('hex');
  const stop=encode(other,session,epoch,2,120,hide).toString('hex');
  const cmds=['clock','x'.repeat(1024),'open '+local+' '+session+' '+epoch,
    'tx 0 -3 1.25 7 0.875 2.5 2','tx 1000 -', 'tx 2000 -3 1.25 7 0.875 2.5 2',
    'rx 3000 '+other+' '+incoming,'sample 103000','rx 110000 '+other+' '+incoming,
    'rx 123000 '+other+' '+stop,'sample 123000','tx 150000 -','down',
    'sample 151000','restart '+session+' '+epoch,'restart 18 2',
    'rx 180000 '+other+' '+incoming,'quit'];
  const result=spawnSync(exe, [],{encoding:'utf8',input:cmds.join('\n')+'\n',timeout:3000,windowsHide:true});
  assert.equal(result.status,0);
  const out=result.stdout.trim().split(/\r?\n/);
  assert.equal(out.length,cmds.length);
  assert.match(out[0],/^clock \d+$/);
  for(const [idx,expected] of [[1,'err line'],[2,'ok'],[4,'none'],[5,'none'],[6,'ok'],
    [7,'pose -3 1.25 7 0.875 2.5 2 1'],[8,'err Stale'],[9,'ok'],[10,'remove'],
    [12,'ok'],[13,'disconnected'],[14,'err Admission'],[15,'ok'],[16,'err InvalidFrame'],[17,'bye']])
    assert.equal(out[idx],expected);
  const rx=new states.Receiver(local,session,epoch);
  for(const [idx,seq,t,p] of [[3,1,0,on],[11,2,150,hide]]) {
    assert.match(out[idx],/^frame [0-9a-f]{116}$/);
    const bytes=Buffer.from(out[idx].slice(6),'hex');
    assert.deepEqual(bytes,encode(local,session,epoch,seq,t,p));
    assert.equal(rx.apply(Buffer.concat([bytes,Buffer.alloc(228)])),'accepted');
    assert.equal(rx.state.flags,p.flags);
  }
  console.log('OK slot '+local+' Rust <-> Node, CM02 58 bytes exact, pause/retrait, ancien canal refuse');
}
