// SPDX-License-Identifier: GPL-3.0-or-later
// C22 two-seat transport. Ephemeral mutual TLS based on A1/a1.cjs.
// No logging, networking at import, player command interface or general file transfer.
'use strict';
const tls=require('node:tls');
const {isIP}=require('node:net');
const {EventEmitter}=require('node:events');
const {createPrivateKey}=require('node:crypto');
const {X509Certificate,randomInt,randomBytes,timingSafeEqual}=require('node:crypto');
const {SIZE,valid,encode,Receiver,Frames,extension}=require('./states.cjs');
const ALPN='hnh-c22-duo/5',NAMES=['hnh-p1.local','hnh-p2.local'];
const BASE={minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ALPNProtocols:[ALPN],rejectUnauthorized:true};
const DEAD=4500,STALE=250,PERIOD=1000/30,now=()=>performance.now();
// WPF passes only fresh per-session credentials over the anonymous input pipe.
const ephemeral=new Map();
function prepareIdentity(slot,record){
  if((slot!==0&&slot!==1)||ephemeral.has(slot)||!record||
    typeof record.cert!=='string'||typeof record.key!=='string'||
    record.cert.length>1100||record.key.length>512)throw Error('identity');
  const raw=Buffer.from(record.key,'base64');
  try{
    const cert=new X509Certificate(Buffer.from(record.cert,'base64'));
    const priv=createPrivateKey({key:raw,format:'der',type:'pkcs8'});
    if(!cert.checkHost(NAMES[slot])||cert.ca||!cert.verify(cert.publicKey)||!cert.checkPrivateKey(priv))throw Error();
    const key=Buffer.from(priv.export({type:'pkcs8',format:'pem'}));
    ephemeral.set(slot,{key,cert:cert.toString(),ticket:'CM02.2.'+slot+'.'+cert.raw.toString('base64url')});
  }catch{throw Error('identity');}
  finally{raw.fill(0);record.key='';}
}
function identity(slot){
  const out=ephemeral.get(slot);ephemeral.delete(slot);
  if(!out)throw Error('identity');
  return out;
}
function parse(ticket,peer) {
  try {
    if(typeof ticket!=='string' || ticket.length>2048 ||
       !ticket.startsWith('CM02.2.'+peer+'.')) throw Error();
    const raw=Buffer.from(ticket.slice(9),'base64url'), c=new X509Certificate(raw);
    if(c.raw.toString('base64url')!==ticket.slice(9) || !c.checkHost(NAMES[peer]) ||
       c.ca || !c.verify(c.publicKey) || c.validFromDate.getTime()>Date.now() ||
       c.validToDate.getTime()<=Date.now()) throw Error();
    return c;
  } catch {throw Error('invitation');}
}
function address(options={},listen=false) {
  const {host='127.0.0.1',port=0,allowRemote=false}=options;
  if(typeof host!=='string' || !isIP(host) || host.includes('%') ||
     !Number.isInteger(port) || port<(listen?0:1) || port>65535) throw Error('endpoint');
  const local=host==='127.0.0.1'||host==='::1';
  if(!local && allowRemote!==true) throw Error('remote_disabled');
  if(isIP(host)===4) {
    const a=+host.split('.')[0];
    if(!a || a>=224) throw Error('endpoint');
  } else {
    const canonical=new URL('http://['+host+']/').hostname;
    if(canonical==='[::]' || canonical.startsWith('[ff') || canonical.startsWith('[::ffff:')) throw Error('endpoint');
  }
  return {host,port,local};
}
function verified(s,cert,alpn){
  return s.authorized && s.encrypted && s.getProtocol()==='TLSv1.3' &&
    s.alpnProtocol===alpn && s.getPeerCertificate()?.raw?.equals(cert.raw);
}
// One-way invitation for the optional graphical front end. The first, pinned
// TLS channel carries only a one-use nonce and a public client certificate.
// Poses stay on the original, mutually authenticated second channel.
const ROOM_MS=120000;
// C36 invitations transport exactly the same fields as HNH9/HNH10. Only
// compress the *public* certificate. Neither the 32-byte admission secret
// nor the iroh identity is compressed or shortened. No persistent lookup.
// Dictionary v1 consists of public ASN.1 tags and names used by DuoIdentity.
// Keep it stable. Different certificates also round-trip without a template.
const {deflateRawSync,inflateRawSync,crc32}=require('node:zlib');
const certificateDictionary=Buffer.concat([
  Buffer.from('3082010030820100a0030201020208','hex'),
  Buffer.from('300a06082a8648ce3d0403023017311530130603550403130c','hex'),
  Buffer.from('hnh-p1.local'),
  Buffer.from('301e170d','hex'),
  Buffer.from('30173115301306035504030c0c','hex'),
  Buffer.from('hnh-p1.local'),
  Buffer.from('3059301306072a8648ce3d020106082a8648ce3d03010703420004','hex'),
  Buffer.from('a34f304d30170603551d110410300e820c','hex'),
  Buffer.from('hnh-p1.local'),
  Buffer.from('300c0603551d130101ff04023000300e0603551d0f0101ff040403020780','hex'),
  Buffer.from('30130603551d25040c300a06082b06010505070301300a06082a8648ce3d04030203480030450220','hex'),
]);
const relays=['use1-1','usw1-1','euc1-1','aps1-1'];
const endings=['','/','.','./'];
const relayAddress=(region,suffix)=>'https://'+relays[region]+'.relay.n0.iroh.link'+endings[suffix];
function compactInvitation(code){
  if(typeof code!=='string'||code.length>1800)throw Error('invitation');
  const parts=code.split('.');
  const online=parts[0]==='HNH10';
  if(parts.length!==7||(!online&&parts[0]!=='HNH9'))throw Error('invitation');
  const mode=parts[online?3:1];
  const expires=Number(parts[4]),nonce=Buffer.from(parts[5],'base64url'),der=Buffer.from(parts[6],'base64url');
  if(!['partie','diagnostic'].includes(mode)||!/^\d{13}$/.test(parts[4])||
     nonce.length!==32||!der.length||der.length>1024)throw Error('invitation');
  // version c: flags, exact expiry in ms, nonce, route, deflated public DER,
  // CRC32 for accidental transcription errors. TLS still verifies the full DER.
  const header=Buffer.alloc(online?71:45);
  header[0]=(online?128:0)|(mode==='diagnostic'?64:0);
  header.writeUIntBE(expires,1,6);
  nonce.copy(header,7);
  if(online){
    const relay=Buffer.from(parts[2],'base64url').toString('utf8');
    const region=relays.findIndex(name=>relay.startsWith('https://'+name+'.'));
    const suffix=endings.findIndex((_,i)=>relay===relayAddress(region,i));
    if(region<0||suffix<0||!/^[a-f0-9]{64}$/.test(parts[1]))throw Error('invitation');
    header[0]|=region*4+suffix;
    Buffer.from(parts[1],'hex').copy(header,39);
  }else{
    const host=Buffer.from(parts[2],'base64url').toString('utf8'),port=Number(parts[3]);
    roomAddress(host,port,true);
    Buffer.from(host.split('.').map(Number)).copy(header,39);
    header.writeUInt16BE(port,43);
  }
  const cert=deflateRawSync(der,{dictionary:certificateDictionary,level:9});
  const payload=Buffer.concat([header,cert,Buffer.alloc(4)]);
  payload.writeUInt32BE(crc32(payload.subarray(0,-4)),payload.length-4);
  const out=parts[0]+'.c.'+payload.toString('base64url');
  // Never publish something that cannot reproduce the legacy invitation.
  if(legacyInvitation(out)!==code)throw Error('invitation');
  return out.length<code.length?out:code;
}
function legacyInvitation(code){
  if(typeof code!=='string'||code.length>1800)throw Error('invitation');
  if(!code.startsWith('HNH9.c.')&&!code.startsWith('HNH10.c.'))return code;
  try{
    const online=code.startsWith('HNH10.'),start=online?71:45;
    const raw=code.slice(online?8:7),packet=Buffer.from(raw,'base64url');
    if(packet.length<start+6||packet.toString('base64url')!==raw||
       Boolean(packet[0]&128)!==online||(packet[0]&(online?48:63))!==0||
       crc32(packet.subarray(0,-4))!==packet.readUInt32BE(packet.length-4))throw Error();
    const mode=packet[0]&64?'diagnostic':'partie';
    const expires=packet.readUIntBE(1,6),nonce=packet.subarray(7,39).toString('base64url');
    const compressed=packet.subarray(start,-4);
    const expanded=inflateRawSync(compressed,{dictionary:certificateDictionary,maxOutputLength:1024,info:true});
    if(!expanded.buffer.length||expanded.engine.bytesWritten!==compressed.length)throw Error();
    const der=expanded.buffer.toString('base64url');
    const route=online
      ?['HNH10',packet.subarray(39,71).toString('hex'),
        Buffer.from(relayAddress((packet[0]>>2)&3,packet[0]&3)).toString('base64url'),mode]
      :['HNH9',mode,Buffer.from(packet.subarray(39,43).join('.')).toString('base64url'),packet.readUInt16BE(43)];
    const restored=[...route,expires,nonce,der].join('.');
    if(restored.length>(online?1800:1500))throw Error();
    // roomDecode and unpack perform the existing endpoint/relay, expiry
    // and certificate checks after decoding, before any network operation.
    return restored;
  }catch{throw Error('invitation');}
}
function roomAddress(host,port,allowRemote,opening=false) {
  if(isIP(host)!==4)throw Error('endpoint');
  const [a,b]=host.split('.').map(Number);
  const local=host==='127.0.0.1';
  if(!local && !(a===10 || a===172&&b>=16&&b<=31 ||
      a===192&&b===168 || a===100&&b>=64&&b<=127))throw Error('endpoint');
  if(!(local&&opening&&port===0) && port<1024)throw Error('endpoint');
  address({host,port,allowRemote},opening);
  return {host,port,allowRemote:!local};
}
function roomDecode(code) {
  if(typeof code!=='string'||code.length>1500||!/^[A-Za-z0-9._-]+$/.test(code))throw Error('invitation');
  code=legacyInvitation(code);
  const fields=code.split('.');
  const [prefix,mode,rawHost,rawPort,until,nonce,der]=fields;
  if(fields.length!==7 || prefix!=='HNH9'||!['diagnostic','partie'].includes(mode)||
     !/^\d{4,5}$/.test(rawPort)||!/^\d{13}$/.test(until)||nonce.length!==43)throw Error('invitation');
  const host=Buffer.from(rawHost,'base64url').toString('utf8'),port=Number(rawPort),expires=Number(until);
  if(Buffer.from(host).toString('base64url')!==rawHost||String(port)!==rawPort||
     Buffer.from(nonce,'base64url').toString('base64url')!==nonce)throw Error('invitation');
  roomAddress(host,port,true);
  const remaining=expires-Date.now();
  if(remaining<=0||remaining>ROOM_MS+15000)throw Error('admission');
  const ticket='CM02.2.0.'+der,cert=parse(ticket,0);
  if(cert.raw.toString('base64url')!==der)throw Error('invitation');
  return {host,port,mode,expires,nonce,ticket,cert};
}
function previewSalon(code) {
  const {host,port,mode,expires}=roomDecode(code);
  return {host,port,mode,expires};
}
function checkDigits(socket) {
  // TLS exporter is bound to this handshake. Display only, never persisted.
  const bytes=socket.exportKeyingMaterial(4,'EXPORTER-HNH-C22-PAIR-1');
  return String(bytes.readUInt32BE(0)%1000000).padStart(6,'0');
}
// Each authenticated TLS record stream consists of fixed-size app frames.
// Controls carry only a versioned type and the current session identifiers.
function control(tag,session,epoch) {
  const f=Buffer.alloc(SIZE);f.write(tag);f.writeUInt32LE(session,4);f.writeUInt32LE(epoch,8);return f;
}
class Duo extends EventEmitter {
  #slot; #peer; #id; #server=null; #sockets=new Set(); #link=null; #closed=false;
  #local=true; #pin=null; #previous=null; #pendingGuest=null; #seen=new Set();
  #stats={admissions:0,denied:0,disconnects:0,timeouts:0,accepted:0,sent:0,
          rejected:0,localRejected:0,coalesced:0,expired:0,partialBytes:0,stale:0};
  #alpn; #mode; #gate=null; #resume=null;
  #exchange; #opening=null;
  constructor(slot,mode='diagnostic',exchange) {
    if(!['diagnostic','partie','temoin'].includes(mode)) throw Error('mode');
    super();
    if(mode!=='partie'||typeof exchange!=='function')throw Error('histoire');
    this.#exchange=exchange;
    this.#mode=mode;this.#alpn=mode==='diagnostic'?ALPN:ALPN+'-'+mode;
    if(slot!==0 && slot!==1) throw Error('role');
    this.#slot=slot; this.#peer=slot^1; this.#id=identity(slot);
  }
  invitation(){if(this.#closed) throw Error('closed');return this.#id.ticket;}
  get connected(){return this.#link?.ready===true;}
  report(){return {transport:'TLSv1.3',protocol:'C22-07',mutual:true,slot:this.#slot,
      local_only:this.#local,connected:this.connected,...this.#stats};}
  // The game clock is optional. Old clients negotiate the unchanged /5 link.
  #protocols(){return ['hnh-c22-duo/7-story-r3'];}
  #options(cert){return {...BASE,ALPNProtocols:this.#protocols(),key:this.#id.key,cert:this.#id.cert,ca:[cert.toString()]};}
  #roomReady(slot) {
    if(this.#mode==='temoin')throw Error('mode');
    if(this.#slot!==slot||this.#gate||this.#closed||this.#server||this.#pendingGuest||
       this.#link||this.#previous||this.#pin)throw Error('role_or_busy');
  }
  #roomFlow(expires,begin) {
    return new Promise((resolve,reject)=>{
      const sockets=new Set();
      const gate={active:true,sockets,server:null,admitted:null};
      const finish=(error,result)=>{
        if(!gate.active)return;
        gate.active=false;
        this.#gate=null;
        clearTimeout(deadline);
        if(gate.admitted)this.off('up',gate.admitted);
        if(gate.server?.listening)gate.server.close();
        for(const s of sockets)s.destroy();
        sockets.clear();
        if(error){this.close();reject(Error(error));}else resolve(result);
      };
      gate.stop=()=>finish('closed');gate.failed=()=>finish('histoire');
      const deadline=setTimeout(()=>finish('admission'),Math.max(1,Math.min(ROOM_MS,expires-Date.now())));
      this.#gate=gate;
      try{begin(gate,finish);}catch{finish('identity');}
    });
  }
  async hostSalon({host='127.0.0.1',port=0,allowRemote=false,onCode,confirm}={}) {
    this.#roomReady(0);
    if(typeof onCode!=='function'||typeof confirm!=='function')throw Error('refused');
    const opts=roomAddress(host,port,allowRemote,true);
    const expires=Date.now()+ROOM_MS,nonce=randomBytes(32);
    const alpn='hnh-c22-pair/7-story-r3-'+this.#mode;
    return this.#roomFlow(expires,(gate,finish)=>{
      let claimed=false,attempts=0;
      const server=gate.server=tls.createServer({...BASE,ALPNProtocols:[alpn],
        cert:this.#id.cert,key:this.#id.key,handshakeTimeout:DEAD,requestCert:false});
      server.maxConnections=4;
      server.on('connection',raw=>{
        if(!gate.active||claimed){raw.destroy();return;}
        gate.sockets.add(raw);raw.once('close',()=>gate.sockets.delete(raw));
        if(++attempts>8)finish('refused');
      });
      server.on('error',()=>finish('listen'));
      server.on('secureConnection',s=>{
        s.on('error',()=>s.destroy());
        if(!gate.active||claimed||s.getProtocol()!=='TLSv1.3'||s.alpnProtocol!==alpn){s.destroy();return;}
        const timer=setTimeout(()=>s.destroy(),DEAD);
        let line='',chosen=false,handedOff=false;
        s.once('close',()=>{clearTimeout(timer);if(chosen&&!handedOff)finish('connect');});
        s.on('data',async chunk=>{
          if(!gate.active||claimed||line.length+chunk.length>2100){s.destroy();return;}
          line+=chunk.toString('latin1');
          if(!line.includes('\n'))return;
          clearTimeout(timer);
          const nonceField=line.slice(0,43);
          const ticket=line.slice(44,-1);
          if(line[43]!==' '||!line.endsWith('\n')||!/^[A-Za-z0-9._-]+$/.test(ticket)||
             !/^[A-Za-z0-9_-]{43}$/.test(nonceField)||
             !timingSafeEqual(Buffer.from(nonceField),Buffer.from(nonce.toString('base64url')))) {
            this.#stats.denied++;s.destroy();return;
          }
          try{parse(ticket,1);}catch{this.#stats.denied++;s.destroy();return;}
          if(Date.now()>=expires){finish('admission');return;}
          chosen=claimed=true;nonce.fill(0);
          server.close();
          try{
            const pin=checkDigits(s);
            s.write('PIN\n');
            const accepted=await confirm(pin);
            if(!gate.active)return;
            if(Date.now()>=expires){finish('admission');return;}
            if(accepted!==true){
              handedOff=true;
              s.end('NO\n',()=>finish('refused'));
              return;
            }
            gate.admitted=result=>finish(null,result);
            this.once('up',gate.admitted);
            await this.listen(ticket,opts);
            if(!gate.active)return;
            handedOff=true;
            s.end('GO\n');
          }catch(e){finish(e.message==='listen'?'listen':'refused');}
        });
      });
      server.listen({host,port,exclusive:true},()=>{
        if(!gate.active){server.close();return;}
        opts.port=server.address().port;
        const code=['HNH9',this.#mode,Buffer.from(host).toString('base64url'),opts.port,
          expires,nonce.toString('base64url'),this.invitation().slice(9)].join('.');
        try{onCode(compactInvitation(code));}catch{finish('refused');}
      });
    });
  }
  async joinSalon(code,{allowRemote=false,onPin}={}) {
    this.#roomReady(1);
    if(typeof onPin!=='function')throw Error('refused');
    const {host,port,mode,expires,nonce,ticket,cert}=roomDecode(code);
    if(mode!==this.#mode)throw Error('mode');
    const opts=roomAddress(host,port,allowRemote);
    const alpn='hnh-c22-pair/7-story-r3-'+mode;
    return this.#roomFlow(expires,(gate,finish)=>{
      const s=tls.connect({...BASE,ALPNProtocols:[alpn],ca:[cert.toString()],host,port,servername:NAMES[0]});
      gate.sockets.add(s);
      let handedOff=false,verifiedHost=false,prompted=false,data='';
      const timer=setTimeout(()=>s.destroy(),DEAD);
      s.on('error',()=>s.destroy());
      s.once('close',()=>{clearTimeout(timer);if(!handedOff)finish('connect');});
      s.once('secureConnect',()=>{
        if(!gate.active||!verified(s,cert,alpn)){s.destroy();return;}
        verifiedHost=true;
        s.write(nonce+' '+this.invitation()+'\n');
      });
      s.on('data',chunk=>{
        if(!gate.active||!verifiedHost||handedOff||data.length+chunk.length>7){s.destroy();return;}
        data+=chunk.toString('latin1');
        if(!prompted){
          if(data.length<4)return;
          if(!data.startsWith('PIN\n')){finish('refused');return;}
          clearTimeout(timer);prompted=true;data=data.slice(4);
          try{onPin(checkDigits(s));}catch{finish('refused');return;}
        }
        if(!gate.active||data.length<3)return;
        if(data!=='GO\n'){finish('refused');return;}
        if(Date.now()>=expires){finish('admission');return;}
        handedOff=true;s.end();
        this.connect(ticket,opts).then(result=>{
          if(!gate.active)return;
          this.#resume={ticket,opts};
          finish(null,result);
        },()=>finish('connect'));
      });
    });
  }
  async rejoinSalon() {
    if(!this.#resume||this.#closed)throw Error('closed');
    return this.connect(this.#resume.ticket,this.#resume.opts);
  }
  async listen(ticket,options) {
    if(this.#closed || this.#slot!==0 || this.#server) throw Error('role_or_busy');
    const {host,port,local}=address(options,true);
    const cert=parse(ticket,1);
    let server;
    try {
      server=tls.createServer({...this.#options(cert),requestCert:true,handshakeTimeout:DEAD});
    } catch {throw Error('identity');}
    this.#server=server;this.#local=local;
    server.maxConnections=4;
    server.on('connection',s=>{this.#sockets.add(s);s.on('close',()=>this.#sockets.delete(s));});
    server.on('tlsClientError',()=>{this.#stats.denied++;});
    server.on('secureConnection',s=>{
      s.on('error',()=>{});
      if(this.#closed || this.#link || !this.#protocols().some(protocol=>verified(s,cert,protocol))) {
        this.#stats.denied++;s.destroy();return;
      }
      this.#bind(s);
    });
    return new Promise((resolve,reject)=>{
      let done=false;
      server.on('error',()=>{
        if(this.#server===server) this.#server=null;
        if(!done) reject(Error('listen'));
        else this.close();
      });
      server.once('close',()=>{if(!done) reject(Error('closed'));});
      server.listen({host,port,exclusive:true},()=>{
        if(this.#closed) {server.close();reject(Error('closed'));return;}
        done=true;resolve(server.address().port);
      });
    });
  }
  async connect(ticket,options) {
    if(this.#closed || this.#slot!==1 || this.#link || this.#pendingGuest) throw Error('role_or_busy');
    const {host,port,local}=address(options,false);
    const cert=parse(ticket,0);
    if(this.#pin && this.#pin!==ticket) throw Error('invitation');
    this.#pin=ticket;this.#local=local;
    return new Promise((resolve,reject)=>{
      let s;
      try{s=tls.connect({...this.#options(cert),host,port,servername:NAMES[0]});}
      catch {reject(Error('connect'));return;}
      this.#pendingGuest=s;
      const timeout=setTimeout(()=>s.destroy(),DEAD);
      s.on('error',()=>s.destroy());
      s.once('close',()=>{
        clearTimeout(timeout);
        if(this.#pendingGuest===s) {this.#pendingGuest=null; this.#stats.denied++;reject(Error('connect'));}
      });
      s.once('secureConnect',()=>{
        clearTimeout(timeout);
        if(this.#pendingGuest!==s || this.#closed || !this.#protocols().some(protocol=>verified(s,cert,protocol))) {s.destroy();return;}
        this.#pendingGuest=null;
        this.#bind(s,resolve,reject);
      });
    });
  }
  #bind(s,resolve,reject) {
    if(this.#opening||this.#closed){s.destroy();reject?.(Error('histoire'));return;}
    if(this.#previous){this.#beginFrames(s,resolve,reject);return;}
    this.#opening=s;s.pause();
    this.#exchange(s).then(()=>{
      if(this.#closed||this.#opening!==s||s.destroyed)throw Error('histoire');
      this.#opening=null;
      this.#beginFrames(s,resolve,reject);
      s.resume();
    }).catch(()=>{
      this.#opening=null;s.destroy();reject?.(Error('histoire'));this.#gate?.failed();
    });
  }
  #beginFrames(s,resolve,reject) {
    s.setNoDelay(true);
    const t=now();
    const extended=s.alpnProtocol==='hnh-c22-duo/7-story-r3';
    const link={s,resolve,reject,extended,ready:false,visible:false,frames:new Frames(extended),rx:null,tx:null,
      session:0,epoch:0,lastRx:t,lastTx:t,rateAt:t,rate:0,lastSend:-Infinity,
      mode:null,pending:null,seq:0,origin:null,blocked:false,hide:false};
    this.#link=link;
    s.on('error',()=>this.#drop(link));
    s.once('close',()=>this.#drop(link));
    s.once('end',()=>this.#drop(link));
    s.on('drain',()=>{if(link===this.#link){link.blocked=false;this.#send(link);}});
    s.on('data',chunk=>{
      if(this.#link!==link) return;
      link.frames.consume(chunk,b=>{
        const current=now();
        if(current-link.rateAt>=1000){link.rate=0;link.rateAt=current;}
        if(++link.rate>120) {this.#stats.rejected++;this.#drop(link);return false;}
        this.#receive(link,b,current);
        return this.#link===link;
      });
    });
    link.watch=setInterval(()=>{
      if(link!==this.#link) return;
      const at=now();
      if(at-link.lastRx>=DEAD) {this.#stats.timeouts++;this.#drop(link);return;}
      if(link.ready && !link.blocked && at-link.lastTx>=1000) this.#write(link,link.ping);
    },500);
    if(!this.#slot) {
      if(this.#seen.size>=4096) {this.#drop(link);return;}
      do {link.session=randomInt(1,0x100000000);} while(this.#seen.has(link.session));
      do {link.epoch=randomInt(1,0x100000000);} while(link.epoch===this.#previous?.epoch);
      this.#write(link,control('H2UP',link.session,link.epoch));
    }
  }
  #receive(l,record,t) {
    const b=record.subarray(0,SIZE),extra=l.extended?record.subarray(SIZE):null;
    if(extra&&(b.toString('latin1',0,4)!=='CM02'?extra.some(Boolean):!extension(extra,this.#peer,b))){
      this.#stats.rejected++;return;
    }
    if(!l.ready) {
      if(this.#slot && !l.session) {
        const session=b.readUInt32LE(4),epoch=b.readUInt32LE(8);
        if(!session || !epoch || !b.equals(control('H2UP',session,epoch)) ||
           this.#seen.size>=4096 || this.#seen.has(session) || epoch===this.#previous?.epoch) {this.#drop(l);return;}
        l.session=session;l.epoch=epoch;this.#write(l,control('H2OK',session,epoch));return;
      }
      if(!b.equals(control(this.#slot?'H2GO':'H2OK',l.session,l.epoch))) {this.#drop(l);return;}
      if(!this.#slot) this.#write(l,control('H2GO',l.session,l.epoch));
      this.#previous={session:l.session,epoch:l.epoch};
      this.#seen.add(l.session);
      l.rx=new Receiver(this.#peer,l.session,l.epoch);
      l.tx=new Receiver(this.#slot,l.session,l.epoch);
      l.ping=control('H2KA',l.session,l.epoch);l.clear=control('H2XX',l.session,l.epoch);
      l.ready=true;l.lastRx=t;this.#stats.admissions++;
      const info={slot:this.#slot,peer:this.#peer,session:l.session,epoch:l.epoch,
         clock42:l.s.alpnProtocol==='hnh-c22-duo/7-story-r3'};
      l.resolve?.(info);this.emit('up',info);return;
    }
    if(b.equals(l.ping)) {l.lastRx=t;return;}
    if(b.equals(l.clear)) {l.lastRx=t;this.#hide(l);return;}
    if(b[58+113]&&l.s.alpnProtocol!=='hnh-c22-duo/7-story-r3'){this.#stats.rejected++;return;}
    const verdict=l.rx.apply(b);
    if(verdict!=='accepted') {this.#stats.rejected++;return;}
    l.lastRx=t;
    const state=l.rx.state;
    const offset=t-state.t_ms;
    // Do not surface a stream of old positions when TCP catches up after a stall.
    // Drift allowance capped at 250 ppm for continuous valid samples.
    // Timeouts, replayed packets and stalls never create extra freshness.
    const delta=Math.min(100,Math.max(0,t-(l.lastGood??t)));
    l.best=Math.min((l.best??offset)+delta/4000,offset);
    if(offset-l.best>STALE) {this.#stats.expired++;this.#hide(l);return;}
    l.lastGood=t;
    if(!state.flags) this.#hide(l);
    else {
      l.visible=true;
      if(l.age) l.age.refresh();
      else l.age=setTimeout(()=>this.#hide(l),STALE);
    }
    if(this.#link!==l) return;
    this.#stats.accepted++;this.emit('state',{...state,frame:Buffer.from(b),extra:extra?Buffer.from(extra):null});
  }
  #hide(l) {
    if(l!==this.#link) return;
    clearTimeout(l.age);l.age=null;l.rx.state=null;
    if(l.visible){l.visible=false;this.#stats.stale++;this.emit('stale',{peer:this.#peer});}
  }
  #write(l,b) {
    l.lastTx=now();
    if(l.extended&&b.length===SIZE)b=Buffer.concat([b,Buffer.alloc(64)]);
    if(!l.s.write(b)) l.blocked=true;
  }
  #queue(l,item,mode) {
    l.mode=mode;
    if(l.pending) this.#stats.coalesced++;
    l.pending=item;l.queued=now();this.#send(l);
    return true;
  }
  publish(p) {
    const l=this.#link;
    if(!l?.ready || l.mode==='raw' || !valid(p)) {this.#stats.localRejected++;return false;}
    return this.#queue(l,{pos:p.pos.slice(),heading:p.heading,speed:p.speed,gait:p.gait,flags:p.flags},'pose');
  }
  publishFrame(frame,extra=null) {
    const l=this.#link;
    if(!l?.ready || l.mode==='pose' || (extra&&(!l.extended||!extension(extra,this.#slot,frame))) || l.tx.apply(frame)!=='accepted') {this.#stats.localRejected++;return false;}
    return this.#queue(l,extra?Buffer.concat([frame,extra]):Buffer.from(frame),'raw');
  }
  #send(l) {
    if(this.#link!==l || !l.ready || l.blocked || l.timer) return;
    if(l.hide) {this.#write(l,l.clear);l.hide=false;if(l.blocked) return;}
    if(!l.pending) return;
    const t=now(),wait=PERIOD-(t-l.lastSend);
    if(wait>0) {
      l.timer=setTimeout(()=>{l.timer=null;this.#send(l);},Math.ceil(wait));
      return;
    }
    const p=l.pending;l.pending=null;
    if(t-l.queued>STALE) {this.#stats.expired++;return;}
    l.origin??=t;
    const elapsed=Math.floor(t-l.origin);
    if(elapsed>0xffffffff || l.seq>=0xffffffff){this.#drop(l);return;}
    const b=l.mode==='raw'?p:encode(this.#slot,l.session,l.epoch,++l.seq,elapsed,p);
    l.lastSend=t;this.#write(l,b);this.#stats.sent++;
  }
  clear() {
    const l=this.#link;
    if(!l?.ready) return;
    clearTimeout(l.timer);l.timer=null;l.pending=null;l.hide=true;
    this.#send(l);
  }
  #drop(l) {
    if(l!==this.#link) return;
    this.#link=null;
    this.#stats.partialBytes+=l.frames.used;
    clearInterval(l.watch);clearTimeout(l.timer);clearTimeout(l.age);
    l.pending=null;l.frames.clear();l.rx?.clear();l.tx?.clear();l.s.destroy();
    if(l.ready){l.ready=false;this.#stats.disconnects++;this.emit('down',{peer:this.#peer});}
    else {this.#stats.denied++;l.reject?.(Error('admission'));}
  }
  disconnect(){
    this.#opening?.destroy();this.#pendingGuest?.destroy();
    if(this.#link) this.#drop(this.#link);
  }
  close(){
    if(this.#closed)return;
    this.#closed=true;this.#gate?.stop();this.#resume=null;this.disconnect();this.#server?.close();
    for(const s of this.#sockets) s.destroy();
    this.#id.key.fill(0);this.#id=null;this.#pin=null;
  }
}
module.exports={Duo,previewSalon,prepareIdentity,compactInvitation,legacyInvitation};
