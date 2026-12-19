// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {spawn}=require('node:child_process');
const {verify,original,plain,file,moduleFile,gameTitle}=require('./controle.cjs');
function root(){
  const given=process.env.HNH_DUO_INSTALL||path.join(process.env.USERPROFILE,'Documents','Codex','HNH-GPT-local');
  if(!/^[a-zA-Z]:[\\/]/.test(given))throw Error('chemin');
  return plain(path.resolve(given),true);
}
// Both profiles use the original 4PlayersCoop package. Only the title
// configuration and the local host's console flag depend on this choice.
function consoleChoice(serie='X'){
  if(serie!=='X'&&serie!=='S')throw Error('serie');
  return serie;
}
async function inspect(value){
  const serie=consoleChoice(value),base=root();
  const profile=serie==='S'?plain(path.join(base,'Series-S'),true):base;
  plain(path.join(profile,'outil'),true);
  plain(path.join(profile,'outil','hnh-vodka'),true);
  const verified=await verify(true);
  const pkg=await original(base);
  return {...pkg,title:gameTitle(profile),verified};
}
function envFor(ctx,base,title){
  const env={};
  for(const [k,v] of Object.entries(process.env)){
    if(!/^(?:C22_|HNH_|LARP_|VICTORY_|NODE_|PSMODULEPATH$)/i.test(k))env[k]=v;
  }
  const bin=path.join(base,'bin');
  return {...env,...ctx.env,LARP_GAME_DIR:path.dirname(title),LARP_DATA_DIR:path.join(ctx.dir,'data'),
    LARP_CACHE_DIR:path.join(ctx.dir,'cache'),LARP_FRAME_RATE:'60',LARP_DLSS_PATH:path.join(bin,'dlss'),
    LARP_FSR_PATH:path.join(bin,'fsr'),LARP_SHADER_REPLACE:path.join(bin,'shader-replace'),
    LARP_DS_TRIGGERS:'1',LARP_PROMPTS:'auto',LARP_CONTROLS:'auto',LARP_NO_MODS:'1',
    VICTORY_SCRIPTHOOK:'1',VICTORY_SCRIPTHOOK_DIR:path.join(ctx.dir,'runtime'),
    C22_RUN_TITLE:title,C22_RUN_EXE:path.join(bin,'larp-coop.exe')};
}
const support=['runtime/shvi/shvi_core.dll','runtime/shvi/natives/1794606036.json','runtime/shvi/coop.ini'];
const plugin='runtime/shvi/plugins/C22Duo.asi';
async function prepare(ctx){
  if(ctx.mode!=='partie'&&ctx.mode!=='temoin')throw Error('mode');
  const {root:pkg,title,known,verified}=await inspect(ctx.serie);
  if(ctx.dir.length>200||ctx.dir!==ctx.env.C22_DUO_DIR||fs.readdirSync(plain(ctx.dir,true)).length)throw Error('profil');
  for(const name of ['data','cache','runtime/shvi/natives','runtime/shvi/plugins']){
    fs.mkdirSync(path.join(ctx.dir,name),{recursive:true});
  }
  for(const name of [...support,plugin]){
    const target=path.join(ctx.dir,name);
    fs.copyFileSync(name===plugin?path.join(__dirname,moduleFile):path.join(pkg,name),target,fs.constants.COPYFILE_EXCL);
    if(await file(plain(target))!==(name===plugin?verified[moduleFile]:known.get(name)))throw Error('copie');
  }
  const mods=fs.readdirSync(path.join(ctx.dir,'runtime/shvi/plugins'));
  if(mods.length!==1||mods[0]!=='C22Duo.asi')throw Error('module');
  return envFor(ctx,pkg,title);
}
async function start(ctx,active){
  const serie=consoleChoice(ctx.serie);
  const env=await prepare({...ctx,serie});
  const helper=plain(path.join(__dirname,'SessionDuo.exe'));
  if(!active())throw Error('interruption');
  // An old SessionDuo rejects all arguments instead of silently choosing X.
  const child=spawn(helper,[serie],{
    env,cwd:ctx.dir,stdio:'ignore',windowsHide:true});
  return new Promise((resolve,reject)=>{
    child.once('error',()=>reject(Error('hote')));
    child.once('close',code=>code===0?resolve():reject(Error(code===41?'occupe':'hote')));
  });
}
module.exports={inspect,envFor,prepare,start,support,plugin};
