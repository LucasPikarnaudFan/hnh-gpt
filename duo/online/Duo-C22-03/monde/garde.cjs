// SPDX-License-Identifier: GPL-3.0-or-later
// Observe only authenticated Duo events. The callback is local and never receives
// coordinates, free text, identities, or commands. No worker is started here.
'use strict';
const u32=n=>Number.isSafeInteger(n)&&n>=1&&n<=0xffffffff;
function watch(d,slot,write){
  if(slot!==0&&slot!==1)throw Error('role');
  if(typeof write!=='function'||d.connected)throw Error('bind before admission');
  let link=null,last=0,visible=false;
  const peer=1-slot;
  const emit=(kind,seq)=>write(kind+' '+peer+' '+link.session+' '+link.epoch+' '+seq+'\n');
  const handlers={
    up:e=>{
      if(link||e.slot!==slot||e.peer!==peer||!u32(e.session)||!u32(e.epoch))return;
      link={session:e.session,epoch:e.epoch};last=0;visible=false;
      emit('up',0);
    },
    state:e=>{
      if(!link||e.session!==link.session||e.epoch!==link.epoch||e.slot!==peer||
         !u32(e.seq)||e.seq<=last||(e.flags!==0&&e.flags!==3))return;
      last=e.seq;
      if(visible===(e.flags===3))return;
      visible=e.flags===3;
      emit(visible?'seen':'hide',last);
    },
    stale:e=>{
      if(!link||e.peer!==peer||!visible)return;
      visible=false;emit('hide',last);
    },
    down:e=>{
      if(!link||e.peer!==peer)return;
      emit('down',0);visible=false;link=null;
    },
  };
  for(const [name,fn] of Object.entries(handlers))d.on(name,fn);
  return ()=>{
    for(const [name,fn] of Object.entries(handlers))d.off(name,fn);
    handlers.down({peer});
  };
}
module.exports={watch};
