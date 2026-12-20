// SPDX-License-Identifier: GPL-3.0-or-later
// Optional, explicitly requested Internet route. Pairing, pin verification,
// pose transport and restart stay inside Duo's original TLS sessions.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {spawn}=require('node:child_process');
const {previewSalon,compactInvitation,legacyInvitation}=require('./duo.cjs');
const LOOP='127.0.0.1',HOST64=Buffer.from(LOOP).toString('base64url');
const PROGRAM=path.join(__dirname,'hnh-reseau.exe');
function validPort(n){return Number.isSafeInteger(n)&&n>=1024&&n<=65535;}
function route(id,relay){
  if(typeof id!=='string'||!/^[a-f0-9]{64}$/.test(id)||/^0+$/.test(id)||
     typeof relay!=='string'||relay.length>260||
     !/^https:\/\/(?:use1-1|usw1-1|euc1-1|aps1-1)\.relay\.n0\.iroh\.link\.?\/?$/.test(relay))
    throw Error('invitation');
  // The Rust helper independently restricts the URL to its built-in relays
  // before performing any network operation. Node never dials this URL.
  return {id,relay};
}
function unpack(code){
  if(typeof code!=='string'||code.length>1800||!/^HNH10\.[A-Za-z0-9._-]+$/.test(code))
    throw Error('invitation');
  code=legacyInvitation(code);
  const fields=code.split('.');
  if(fields.length!==7)throw Error('invitation');
  const [,id,relay64,mode,expires,nonce,der]=fields;
  const relay=Buffer.from(relay64,'base64url').toString('utf8');
  if(Buffer.from(relay).toString('base64url')!==relay64)throw Error('invitation');
  route(id,relay);
  const localCode=port=>{
    if(!validPort(port))throw Error('internet');
    return ['HNH9',mode,HOST64,port,expires,nonce,der].join('.');
  };
  // Parse locally. The port here is a placeholder for certificate, format
  // and expiry checks only. The guest later uses the helper's chosen port.
  const checked=previewSalon(localCode(42622));
  return {id,relay,localCode,mode:checked.mode,expires:checked.expires};
}
function previewInternet(code){
  const {mode,expires}=unpack(code);
  return {mode,expires,internet:true};
}
function wrap(code,response){
  code=legacyInvitation(code);
  const view=previewSalon(code);
  if(view.host!==LOOP)throw Error('internet');
  const {id,relay}=route(response.id,response.relay);
  const [,mode,,,expires,nonce,der]=code.split('.');
  const result=['HNH10',id,Buffer.from(relay).toString('base64url'),mode,expires,nonce,der].join('.');
  previewInternet(result);
  return compactInvitation(result);
}
class Internet {
  #stop; #child; #closed=false; #exit; #abort;
  constructor(onLost){
    if(typeof onLost!=='function')throw Error('internet');
    this.#stop=onLost;
  }
  async #start(request){
    if(this.#child||this.#closed)throw Error('internet');
    try{
      const file=fs.lstatSync(PROGRAM);
      if(!file.isFile()||file.isSymbolicLink()||fs.lstatSync(__dirname).isSymbolicLink())throw Error();
    }catch{throw Error('internet_absent');}
    let child;
    try{
      child=spawn(PROGRAM,[],{cwd:__dirname,windowsHide:true,shell:false,stdio:['pipe','pipe','ignore']});
    }catch{throw Error('internet_absent');}
    this.#child=child;
    this.#exit=new Promise(resolve=>child.once('close',resolve));
    return new Promise((resolve,reject)=>{
      let output='',ready=false,failed=false;
      const fail=()=>{
        if(failed)return;
        failed=true;clearTimeout(timer);
        const error=Error('internet');
        if(!ready)reject(error);
        else if(!this.#closed)this.#stop(error);
      };
      this.#abort=fail;
      const timer=setTimeout(fail,30000);
      child.on('error',fail);child.stdin.on('error',fail);child.stdout.on('error',fail);
      child.once('close',fail);
      child.stdout.on('data',chunk=>{
        if(failed||this.#closed)return;
        if(ready||output.length+chunk.length>2048){fail();return;}
        output+=chunk.toString('latin1');
        if(!output.includes('\n'))return;
        try{
          if(!/^[\x20-\x7e]+\r?\n$/.test(output))throw Error();
          const msg=JSON.parse(output);
          if(!msg||msg.event!=='pret')throw Error();
          const host=request.action==='hote';
          if(host)route(msg.id,msg.relay);else if(!validPort(msg.port))throw Error();
          output='';clearTimeout(timer);ready=true;
          resolve(host?{id:msg.id,relay:msg.relay}:{port:msg.port});
        }catch{fail();}
      });
      child.stdin.write(JSON.stringify(request)+'\n');
    });
  }
  async host(d,{internet,confirm,onCode}){
    if(internet!==true||typeof confirm!=='function'||typeof onCode!=='function')throw Error('liaison');
    const tunnel=Promise.withResolvers();
    const openHost=code=>{
      const view=previewSalon(code);
      if(view.host!==LOOP||!validPort(view.port))throw Error('internet');
      this.#start({action:'hote',port:view.port}).then(info=>{
        if(!this.#closed)onCode(wrap(code,info),view.expires);
      }).catch(tunnel.reject);
    };
    return Promise.race([tunnel.promise,d.hostSalon({host:LOOP,port:0,allowRemote:false,
      confirm,onCode:openHost})]);
  }
  async join(d,code,{internet,mode,onPin}){
    if(internet!==true||typeof onPin!=='function')throw Error('liaison');
    const info=unpack(code);
    if(info.mode!==mode)throw Error('mode');
    const {port}=await this.#start({action:'invite',id:info.id,relay:info.relay});
    if(this.#closed)throw Error('closed');
    return d.joinSalon(info.localCode(port),{allowRemote:false,onPin});
  }
  async close(){
    if(this.#closed)return;
    this.#closed=true;
    this.#abort?.();
    if(!this.#child)return;
    const child=this.#child;
    if(!child.stdin.destroyed)child.stdin.end();
    let timer;
    await Promise.race([this.#exit,new Promise(done=>{
      timer=setTimeout(()=>{
        // Only our dedicated transport child. Never terminate the engine.
        if(child.exitCode===null&&child.signalCode===null)child.kill();
        done();
      },2500);
    })]);
    clearTimeout(timer);
  }
}
module.exports={Internet,previewInternet};
