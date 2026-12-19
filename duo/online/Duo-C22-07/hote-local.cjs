// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {spawn}=require('node:child_process');
const {verify,original,plain,file,moduleFile,gameTitle}=require('./controle.cjs');
function root(){
  const given=process.env.HNH_DUO_INSTALL||'';
  if(!/^[a-zA-Z]:[\\/]/.test(given))throw Error('chemin');
  return plain(path.resolve(given),true);
}
// Both profiles use the same HNH RC3 executable. Only the title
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
  const pkg=await original(plain(path.resolve(__dirname,'..','..'),true));
  return {...pkg,title:gameTitle(profile),verified};
}
// A local Streamline installation is optional. Only the six verified
// 2.14.16 files are eligible. No network path or DLL supplied by a peer.
function localKit(){
  try{
    const root=process.env.HNH_DUO_KIT_BASE;
    if(!root||!/^[A-Za-z]:[\\/]/.test(root))return;
    const base=plain(path.resolve(root),true);
    const dir=plain(path.join(plain(path.join(base,'modules'),true),'streamline-2.14.16'),true);
    const refs={
  "nvngx_dlssg.dll": "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
  "sl.common.dll": "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75",
  "sl.dlss_g.dll": "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f",
  "sl.interposer.dll": "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf",
  "sl.pcl.dll": "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770",
  "sl.reflex.dll": "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122"
};
    if(fs.readdirSync(dir).length!==Object.keys(refs).length)return;
    const {hash}=require('./controle.cjs');
    for(const [name,want] of Object.entries(refs)){
      const p=plain(path.join(dir,name));
      if(fs.statSync(p).size>16*1024*1024||hash(fs.readFileSync(p))!==want)return;
    }
    return dir;
  }catch{return;}
}
function envFor(ctx,base,title){
  const env={};
  for(const [k,v] of Object.entries(process.env)){
    if(!/^(?:C22_|HNH_|LARP_|VICTORY_|NODE_|PSMODULEPATH$)/i.test(k))env[k]=v;
  }
  const bin=base;
  const serie=consoleChoice(ctx.serie);
  const physical=require('node:os');
  const threads=physical.availableParallelism(),small=serie==='S',gib=1024**3;
  const ram=physical.totalmem()/gib,avail=physical.freemem()/gib;
  const reduced=ram<=20||avail<6,group=Math.max(2,Math.min(8,Math.floor(threads/2)));
  const profile={...{
    "LARP_RT": "hardware",
    "LARP_OPT_RELEASE_HELD": "1",
    "LARP_OPT_VIEW_MIRROR": "1",
    "LARP_HEAP_DIRECT": "1",
    "LARP_OBJECT_DIRECT": "1",
    "LARP_SUBMIT_AHEAD": "1",
    "LARP_HNH_DEUX_ETAGES": "1",
    "LARP_HNH_ENVOI_COUPE": "1",
    "LARP_HNH_DIRECT_PRESENT": "1",
    "LARP_HNH_FLIP": "1",
    "LARP_HNH_PLAFOND": "1",
    "LARP_NO_TEARING": "1",
    "LARP_LAZY_PIPELINES": "0",
    "LARP_PRELOAD_NO_DEPTH": "drawn",
    "LARP_BG_ECORES": "1",
    "LARP_ASYNC_COMPUTE": "1",
    "LARP_THIN_LARGEST_FIRST": "0",
    "LARP_HNH_THIN_ACTIVE": "1",
    "LARP_HNH_FEED_REVEIL": "hybride",
    "LARP_HNH_FENETRE": "1",
    "LARP_HNH_PREP_INDEX": "1",
    "LARP_HNH_FLIGHT_INDEX": "1",
    "LARP_HEAP_SCATTER": "0",
    "LARP_HNH_VRAM": "auto",
    "LARP_HNH_RAM_ZLIB": "eco",
    "LARP_HNH_RAM_TAS": "1",
    "LARP_HNH_FILES_RAM": "1",
    "LARP_HNH_RESERVE_RAM": "1",
    "LARP_HNH_RAM_URGENCE": "1",
    "LARP_HNH_UNE_COPIE": "1",
    "LARP_HNH_UNE_COPIE_MB": "512",
    "HNH_GPT_EXP_WATCH_REUSE": "1",
    "HNH_GPT_EXP_PLAN_REUSE": "1",
    "HNH_GPT_EXP_THIN_REFS": "1",
    "HNH_GPT_EXP_WINDOW": "1",
    "HNH_GPT_193_FIFO": "1",
    "HNH_GPT_193_HOST": "1",
    "HNH_GPT_193_PIPE": "1",
    "HNH_GPT_193_THIN": "1",
    "HNH_GPT_194_OWNERS": "1",
    "HNH_GPT_195_WIDE": "1",
    "HNH_GPT_195_COLD_UPLOAD": "1",
    "HNH_GPT_C21_SCHEMA": "1",
    "LARP_MNK": "1",
    "LARP_MOUSE_RAW_THREAD": "1",
    "LARP_HNH_TRIGGER_RAMP_MS": "40",
    "LARP_CONTROLS": "auto",
    "LARP_PROMPTS": "auto",
    "LARP_DS_TRIGGERS": "1",
    "HNH_GPT_CAMERA_MODE": "direct",
    "HNH_GPT_CAMERA_RESUME": "0",
    "HNH_GPT_1916_RAW": "1",
    "HNH_GPT_INPUT_WAKE": "reactif",
    "HNH_GPT_PACING_CAMERA": "0",
    "HNH_GPT_LATENCY_DUREES": "0"
},
    HNH_GPT_SERIE:serie,HNH_GPT_1918_VULKAN:'0',HNH_GPT_1919_IMAGE:'0',HNH_GPT_C21_ROUTE:'dxgi',
    HNH_GPT_1916_PACK:small?'1':'0',HNH_GPT_1912_INLINE_MS:small?'20':'0',HNH_GPT_1917_DXIL:small?'1':'0',
    LARP_TEXTURE_DETAIL:small?'1':'0',LARP_RESOLUTION:small?'1920x1080':'2560x1440',
    LARP_SUBRENDER_WORKERS:String(Math.max(5,group)),LARP_THIN_THREADS:String(group),
    LARP_IN_WORLD_PIPELINE_WORKERS:String(reduced?2:Math.max(2,Math.floor(group/2))),
    LARP_ARENA_KEEP:reduced?'64':small&&ram>40&&avail>=16?'192':'128',
    LARP_LOG:'info',
    HNH_GPT_1925_MEMORY:'both',LARP_HNH_C21_RESIDENCE:'fifo',LARP_HNH_C25_UPLOADS:'1',
    HNH_GPT_1927_EXPERIMENT:'pc-flow',LARP_HNH_C26_SUBMIT:'cpu',LARP_HNH_C29_FLOW:'1',
    HNH_GPT_1930_RC2_EXTERNAL:'1',LARP_DEFER_LISTS:'1',LARP_THIN_TRACE_MS:'0',
    LARP_HNH_C31_PSO:'1',LARP_HNH_C31_FINISH:'1',LARP_HNH_C31_RAM:'1',LARP_HNH_C31_VRAM:'1',
    HNH_GPT_1931_CONSTANTS:'1',HNH_GPT_1931_PARALLEL_READ:'1',
    LARP_HNH_C32_PC:'1',LARP_HNH_C32_SCHED:'1',LARP_HNH_C32_PIPE:'0',LARP_HNH_C32_VRAM:'0',
    LARP_HNH_C32_UPLOAD:'0',LARP_HNH_C32_BIND:'0',LARP_HNH_C32_LISTS:'0',LARP_HNH_C32_IO:'0',
    LARP_HNH_C34_AUTO:'1',LARP_HNH_C34_DEMAND:'1',LARP_HNH_C34_INDEX:'1',LARP_HNH_C33_PREP:'1',LARP_HNH_C33_STREAM:'1',LARP_HNH_C33_RAM:'1',LARP_HNH_C33_EARLY_CAP:'0',
    /* F10 controls generation. Default is off in a fresh Duo session. */ LARP_MNK_BINDINGS:path.join(ctx.dir,'data','bindings.ini'),
  };
  const sl=localKit();
  if(sl)profile.LARP_STREAMLINE_DIR=sl;
  if(ram>=24&&avail>=6)profile.LARP_HNH_MIPS='reserve';
  return {...env,...ctx.env,...profile,C22_DUO_SERIE:serie,LARP_GAME_DIR:path.dirname(title),LARP_DATA_DIR:path.join(ctx.dir,'data'),
    LARP_CACHE_DIR:path.join(__dirname,'sessions','cache-'+serie),LARP_FRAME_RATE:'60',LARP_DLSS_PATH:path.join(bin,'dlss'),
    LARP_FSR_PATH:path.join(bin,'fsr'),LARP_SHADER_REPLACE:path.join(bin,'shader-replace'),
    LARP_DS_TRIGGERS:'1',LARP_PROMPTS:'auto',LARP_CONTROLS:'auto',LARP_NO_MODS:'1',
    VICTORY_SCRIPTHOOK:'1',VICTORY_SCRIPTHOOK_DIR:path.join(ctx.dir,'runtime'),
    C22_RUN_TITLE:title,C22_RUN_EXE:path.join(bin,'vodka.exe')};
}
const support=['runtime/shvi/shvi_core.dll','runtime/shvi/natives/1794606036.json','runtime/shvi/coop.ini'];
const plugin='runtime/shvi/plugins/C22Duo.asi';
async function prepare(ctx){
  if(ctx.mode!=='partie'&&ctx.mode!=='temoin')throw Error('mode');
  const {root:pkg,title,known,verified}=await inspect(ctx.serie);
  if(ctx.dir.length>200||ctx.dir!==ctx.env.C22_DUO_DIR||fs.readdirSync(plain(ctx.dir,true)).length)throw Error('profil');
  const sharedCache=path.join(__dirname,'sessions','cache-'+consoleChoice(ctx.serie));
  if(!fs.existsSync(sharedCache))fs.mkdirSync(sharedCache);
  plain(sharedCache,true);
  for(const name of ['data','runtime/shvi/natives','runtime/shvi/plugins']){
    fs.mkdirSync(path.join(ctx.dir,name),{recursive:true});
  }
  for(const name of [...support,plugin]){
    const target=path.join(ctx.dir,name);
    fs.copyFileSync(name===plugin?path.join(__dirname,moduleFile):path.join(pkg,name),target,fs.constants.COPYFILE_EXCL);
    if(await file(plain(target))!==(name===plugin?verified[moduleFile]:known.get(name)))throw Error('copie');
  }
  const mods=fs.readdirSync(path.join(ctx.dir,'runtime/shvi/plugins'));
  if(mods.length!==1||mods[0]!=='C22Duo.asi')throw Error('module');
  const env=envFor(ctx,pkg,title);
  // This subcommand never maps or executes a title. Run only the pinned HNH binary.
  const check=require('node:child_process').spawnSync(env.C22_RUN_EXE,['--hnh-duo-check'],{
    env,cwd:ctx.dir,timeout:8000,windowsHide:true,encoding:'utf8',maxBuffer:4096});
  if(check.status!==0||check.stdout.trim()!=='HNH 1.9.31 RC3 DUO C22-07 ready')throw Error('moteur');
  return env;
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
