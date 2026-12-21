// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {createHash}=require('node:crypto');
const hash=x=>createHash('sha256').update(x).digest('hex');
const file=async p=>{
  const h=createHash('sha256');
  for await (const part of fs.createReadStream(p,{highWaterMark:1024*1024}))h.update(part);
  return h.digest('hex');
};
function plain(p,dir=false){
  const st=fs.lstatSync(p);
  if(st.isSymbolicLink()||!(dir?st.isDirectory():st.isFile()))throw Error('chemin');
  return p;
}
const names=['sections/sections.exe','poses/relais.exe','monde/garde.exe','acteurs/duo_section_test.exe'];
const moduleFile='acteurs/C22Duo.compat.dll';
async function inventory(game=false){
  const result={};
  for(const name of (game?[...names,moduleFile]:names)){
    plain(path.join(__dirname,path.dirname(name)),true);
    result[name]=await file(plain(path.join(__dirname,name)));
  }
  return result;
}
async function verify(game=false){
  const known=JSON.parse(fs.readFileSync(plain(path.join(__dirname,'compilation.json')),'utf8'));
  const check=await inventory(game);
  if(!Object.entries(check).every(([k,v])=>v===known[k]))throw Error('compilation');
  return check;
}
// Exact HNH RC3 engine, matching graphics files and the local mod runtime.
const REFS=["fff80f0cb247cd94ff3c513c9be42f9357d2fc3a60b60bb6f180dfa9c1a31ad1", "e0f4cd9bab31a4043bb461f80c8247736af66d26970ea901661e01985bc6e04b"];
async function original(base){
  const root=plain(path.join(base,'Moteur-HNH'),true);
  const known=new Map();
  async function visit(name){
    const p=path.join(root,name),info=fs.lstatSync(p);
    if(info.isSymbolicLink()||name.length>200)throw Error('chemin');
    if(info.isDirectory()){
      for(const child of fs.readdirSync(p))await visit(name+'/'+child);
    }else{
      const k=name.toLowerCase();
      if(!info.isFile()||known.has(k)||known.size>=179)throw Error('paquet');
      known.set(k,await file(plain(p)));
    }
  }
  for(const name of fs.readdirSync(root))await visit(name);
  if(known.size!==179||!REFS.includes(hash([...known].map(([n,h])=>h+'  '+n).sort().join('\n'))))throw Error('paquet');
  return {root,known};
}
function gameTitle(base){
  const p=plain(path.join(base,'outil','hnh-vodka','game-dir.txt'));
  const folder=fs.readFileSync(p,'utf8').replace(/^\uFEFF/,'').split(/\r?\n/)[0].trim();
  if(!/^[a-zA-Z]:[\\/]/.test(folder))throw Error('jeu');
  const title=plain(path.join(plain(folder,true),'game_scarlett_master.exe'));
  const fd=fs.openSync(title,'r');
  try{
    const hdr=Buffer.alloc(64);
    if(fs.readSync(fd,hdr,0,64,0)!==64||hdr.readUInt16LE(0)!==0x5a4d)throw Error('version');
    const off=hdr.readUInt32LE(60);
    if(off<64||fs.readSync(fd,hdr,0,12,off)!==12||hdr.readUInt32LE(0)!==0x4550||
       hdr.readUInt16LE(4)!==0x8664||hdr.readUInt32LE(8)!==1794606036)throw Error('version');
    return title;
  }finally{fs.closeSync(fd);}
}
module.exports={hash,file,plain,inventory,verify,moduleFile,original,gameTitle};
if(require.main===module){
  const cmd=process.argv[2];
  (async()=>{
    if(cmd==='references'||cmd==='references-jeu'){
      const records=await inventory(cmd==='references-jeu');
      fs.writeFileSync(path.join(__dirname,'compilation.json'),JSON.stringify(records,null,2)+'\n');
      console.log('Inventaire local des modules issus de cette compilation enregistré.');
    }else if(cmd==='paquet'){
      const x=await original(path.resolve(__dirname,'..','..'));
      console.log('Fichiers du mod local vérifiés',x.known.size);
    }else throw Error('usage');
  })().catch(()=>{console.error('Vérification locale incomplète.');process.exitCode=1;});
}
