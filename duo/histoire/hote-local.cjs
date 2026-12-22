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
// HNH C35. Keep the two PCs independent. Neither network packets nor the
// user's global environment can supply arbitrary keys, paths or driver flags.
const cpuNames=['CPU','GPU','IO','PSO','RANGES','DRAW'];
const reconstruct=[null,'dlss','fsr','xess','off'];
const scales=[null,'quality','balanced','performance','native','ultra quality','ultra performance'];
const sharp=[null,'off','0.2','0.35','0.5','0.65','0.8'];
function planPresent36(h) {
  if (!h || (h.serie !== 'X' && h.serie !== 'S') ||
      (h.mode !== 'auto' && h.mode !== 'latency')) return {};
  return {
    LARP_SUBMIT_AHEAD: '1',
    LARP_HNH_DEUX_ETAGES: 'reste',
    LARP_HNH_DIRECT_PRESENT: '1'
  };
}
function planPso36(h) {
  if (!h || (h.mode !== 'auto' && h.mode !== 'latency') ||
      (h.serie !== 'X' && h.serie !== 'S')) return {};
  const {logical:l, physical:p, performance:fast, ramMiB:ram, freeMiB:free} = h;
  if (!Number.isSafeInteger(l) || l < 1 || l > 4096) return {};
  const known = Number.isSafeInteger(ram) && Number.isSafeInteger(free) &&
                ram > 0 && free > 0 && free <= ram;
  const topology = Number.isSafeInteger(p) && p > 0 && p <= l;
  const constrained = topology && p < 6;
  const fewFast = topology && Number.isSafeInteger(fast) && fast > 0 && fast < 6 && fast < p;
  const pressure = !known || ram <= 20480 || free < 6144;
  // This is the background pool after the startup hold, never a global cap.
  // Keep one live worker on very small CPUs, two on a memory-constrained PC.
  let background = l < 6 || (topology && p < 3) ? 1 :
                   pressure || constrained || l < 12 ? 2 :
                   l < 16 || fewFast || h.mode === 'latency' ? 3 : 4;
  // A fourth slot for demand can replace the fourth background slot, but
  // only if the runtime also has a fitted worker and enough commit + RAM.
  const demand = known && ram >= 30720 && free >= 6144 && l >= 16 &&
                 background >= 3 && !fewFast;
  // No global override. The driver's hardware cap and live memory fitting
  // remain authoritative. Recovery ends with the original startup hold.
  const recover = h.mode === 'auto' && known && ram >= 30720 &&
                  free >= 8192 && l >= 12 && !constrained && !fewFast;
  return {
    LARP_IN_WORLD_PIPELINE_WORKERS: String(background),
    LARP_HNH_C34_AUTO: '1',
    LARP_HNH_C34_DEMAND: demand ? '1' : '0',
    LARP_PIPELINE_RECOVERY: recover ? '1' : '0'
  };
}
function planMemoire36(h) {
  if (!h || !['X','S'].includes(h.serie) || !['auto','latency'].includes(h.mode)) return {};
  const mib = x => Number.isSafeInteger(x) && x > 0 && x <= 16777216 ? x : 0;
  const ram = mib(h.ramMiB), available = mib(h.freeMiB);
  const free = ram > 0 && available > ram ? 0 : available;
  const physical = mib(h.vramMiB), reported = mib(h.budgetMiB), used = mib(h.usedMiB);
  // A local budget belongs to this process. Capacity alone does not give
  // free space. Usage can exceed the budget during memory pressure.
  const budget = reported && physical ? Math.min(reported,physical) : reported;
  const measured = budget > 0 && used > 0;
  const room = measured ? Math.max(0,budget-used) : 0;
  const critical = free > 0 && free < 3072;
  const tight = (ram > 0 && ram <= 20480) || (free > 0 && free < 6144);
  // The OS reports usable capacity (a nominal 32-GiB machine may be just below 32768).
  const roomy = ram >= 30720 && free >= 12288;
  const lowLocal = (measured && room <= 768) || (budget > 0 && budget < 8192)
    || (!budget && physical > 0 && physical < 8192);
  const highLocal = measured && budget >= 12288 && room >= 4096;
  const warm = roomy && (h.mode === 'latency' || (h.serie === 'S' && ram > 40960 && free >= 16384));
  // Engine-side rolling DXGI policy and fence checks remain authoritative.
  // Never fix a desktop budget, LOD, resolution or alias layout at startup.
  return {
    LARP_HNH_VRAM: lowLocal ? 'eco' : 'auto',
    LARP_HNH_MIPS: highLocal && !tight && ram >= 24576 && free >= 6144 ? 'reserve' : 'reemploi',
    LARP_HNH_C21_RESIDENCE: 'fifo',
    LARP_HNH_C33_STREAM: '1',
    LARP_ASYNC_RESIDENT: '1',
    LARP_HNH_C31_VRAM: '1',
    LARP_HNH_RAM_TAS: '1',
    LARP_HNH_FILES_RAM: '1',
    LARP_HNH_RESERVE_RAM: '1',
    LARP_HNH_C33_RAM: '1',
    LARP_ARENA_KEEP: critical ? '32' : tight ? '64' : warm ? '192' : '128',
    LARP_HNH_C35_GPU: tight || h.mode === 'auto' ? '1' : '0',
    LARP_UPLOAD_ARENA_SHARED: '1',
    LARP_UPLOAD_ARENA_AHEAD: critical ? '0' : '1',
    LARP_UPLOAD_HEAP_RETAIN: '1',
    LARP_HEAP_GROW_ONE: '1',
    LARP_HNH_C25_UPLOADS: '1',
    LARP_HNH_UNE_COPIE: '1',
    LARP_HNH_UNE_COPIE_MB: lowLocal ? '256' : highLocal && tight ? '768' : '512',
  };
}
function planCpu36(h) {
  if (!h || (h.mode !== 'auto' && h.mode !== 'latency') ||
      (h.serie !== 'X' && h.serie !== 'S')) return {};
  const {logical:l, physical:p, performance:fast} = h;
  if (!Number.isSafeInteger(l) || l < 1 || l > 4096) return {};
  // Keep the engine's half-logical rule on homogeneous 6C/12T and 8C/16T.
  // Avoid guessing the count of performance cores from logical processors.
  const baseline = Math.max(2, Math.min(8, Math.floor(l / 2)));
  const topology = Number.isSafeInteger(p) && p > 0 && p <= l;
  const hybrid = topology && Number.isSafeInteger(fast) && fast > 0 && fast < p;
  let translators = topology ? Math.min(baseline, Math.max(2, p)) : baseline;
  if (hybrid && fast < translators) {
    // Limit oversubscription, without binding a thread to an arbitrary core.
    // In latency mode leave more throughput available to the other queues.
    const extra = Math.floor((p - fast) / (h.mode === 'latency' ? 4 : 2));
    translators = Math.min(translators, Math.max(2, fast + extra));
  }
  return { LARP_THIN_THREADS: String(translators) };
}
function planStream36(h) {
  if (!h || (h.serie !== 'X' && h.serie !== 'S') ||
      (h.mode !== 'auto' && h.mode !== 'latency')) return {};
  const {ramMiB,freeMiB,logical,physical,performance} = h;
  if (!Number.isSafeInteger(ramMiB) || !Number.isSafeInteger(freeMiB) ||
      ramMiB <= 0 || freeMiB <= 0 || freeMiB > ramMiB) return {};
  // Keep the 1.9.42 launcher's existing small-memory classification.
  const reduced = ramMiB <= 20480 || freeMiB < 6144;
  // In latency mode also remove the staging copy on the small CPU tier
  // where dstorage::streaming_workers normally limits the pool to two.
  const fewWorkers = h.mode === 'latency' &&
    [logical,physical,performance].every(Number.isSafeInteger) &&
    performance > 0 && performance <= physical && physical <= logical &&
    logical <= 12 && physical - performance < 4;
  return reduced || fewWorkers ? { LARP_HNH_C21_MIP_READ: 'direct' } : {};
}
// C36 startup hints, resolved by this PC. Never accept a path, class,
// priority, or setting name from a peer. Refresh at the start of each game.
const scanSignature='72433a6b2dcf80448d0bfc53dfd3621977b9dbd8c8ab8e7f3bf50df5c1d74e57';
async function scanPc36(base){
 try{
  const d=plain(path.join(plain(path.dirname(base),true),'Outils'),true);
  if(fs.readdirSync(d).some(n=>/\.dll$/i.test(n)))return null;
  const tool=plain(path.join(d,'HNH-Config.exe'));
  if(fs.statSync(tool).size>1024*1024||require('./controle.cjs').hash(fs.readFileSync(tool))!==scanSignature)return null;
  const capture=await require('node:util').promisify(require('node:child_process').execFile)(tool,['--scan'],{
    cwd:d,env:{SystemRoot:process.env.SystemRoot,PATH:path.join(process.env.SystemRoot,'System32')},
    encoding:'utf8',windowsHide:true,maxBuffer:512,timeout:2500});
  return parsePc36(capture.stdout.trim());
 }catch{return null;}
}
function parsePc36(text){
 if(typeof text!=='string'||text.length>90||!/^(?:36)(?:-[0-9]{1,8}){8}$/.test(text))return null;
 const [,logical,physical,performance,ramMiB,freeMiB,vramMiB,budgetMiB]=text.split('-').map(Number);
 if(logical>64||physical>logical||performance>physical||!!logical!==!!physical||
   (!!physical!==!!performance)||ramMiB<1024||ramMiB>16777216||freeMiB>ramMiB||
   vramMiB>1048576||budgetMiB>1048576||(!vramMiB&&budgetMiB))return null;
 // DXGI.CurrentUsage is for the scanner, not for HNH. Never infer free VRAM
 // by subtracting it. Only the engine sees the game's live local residency.
 return {logical,physical,performance,ramMiB,freeMiB,vramMiB,
    budgetMiB:Math.min(budgetMiB,vramMiB),usedMiB:0};
}
function schedule36(policy,choice,probe,logical,ramMiB,freeMiB){
 const flags=policy.code.split('-')[1];
 const mode=flags==='111111'&&['auto','latency'].includes(choice)?choice:'fixed';
 const same=!!probe&&probe.logical>0&&logical===probe.logical;
 const h={serie:policy.serie,mode,logical,physical:same?probe.physical:0,performance:same?probe.performance:0,
    ramMiB,freeMiB,vramMiB:probe?.vramMiB||0,budgetMiB:probe?.budgetMiB||0,usedMiB:0};
 const delta={};
 if(mode!=='fixed'){
  Object.assign(delta,planCpu36(h),planPso36(h),planPresent36(h),planStream36(h),planMemoire36(h));
  // The six manual switches always win. C35_GPU is not disabled just
  // because latency was selected. Preserve the existing high-memory preset
  // if the budget hint is ample. Live pressure remains the engine's call.
  delete delta.LARP_HNH_C35_GPU;
  if(ramMiB>=24576&&freeMiB>=6144&&(!h.vramMiB||h.vramMiB>=12288)&&
      (!h.budgetMiB||h.budgetMiB>=12288))delete delta.LARP_HNH_MIPS;
 }
 // Only coarse capacities are written to the local summary. No machine IDs.
 return {mode,topology:same,logical,physical:h.physical,performance:h.performance,
   ramMiB,freeMiB,vramMiB:h.vramMiB,budgetHintMiB:h.budgetMiB,delta};
}
// The build derives the local-only table from the same catalogue as WPF.
const oldModes42=[["Présentation Vulkan",[["Selon le profil",{}],["Hybride + · image partagée",{}],["Hybride 1.9.18 · tampon, sans génération",{"HNH_GPT_1919_IMAGE":"0","HNH_GPT_C21_ROUTE":"vulkan","LARP_HNH_C22_VK_FSR":null,"LARP_HNH_C23_VK_SL":null}]]],["Rendu CPU · 1.9.1 à 1.9.5",[["Selon le profil",{}],["Direct · 8 fils",{"LARP_SUBRENDER_WORKERS":"8","LARP_THIN_LARGEST_FIRST":"0"}],["Calcul parallèle · 5 fils",{"LARP_SUBRENDER_WORKERS":"5","LARP_ASYNC_COMPUTE":"1"}],["Direct + tri · 8 fils",{"LARP_SUBRENDER_WORKERS":"8","LARP_THIN_LARGEST_FIRST":"1"}],["Témoin · sans optimisations 1.9.4/5",{"HNH_GPT_194_OWNERS":"0","HNH_GPT_195_WIDE":"0","HNH_GPT_195_COLD_UPLOAD":"0"}],["Mesures GPU · diagnostic",{"LARP_CARD_TIMES":"1","LARP_HNH_OS10":"1","LARP_SUBRENDER_WORKERS":"8"}]]],["Caméra et souris · 1.9.16",[["Selon le profil",{}],["Réactif",{"HNH_GPT_CAMERA_MODE":"direct","HNH_GPT_CAMERA_RESUME":"0","HNH_GPT_1916_RAW":"1","HNH_GPT_INPUT_WAKE":"reactif","HNH_GPT_PACING_CAMERA":"0","HNH_GPT_LATENCY_DUREES":"0","LARP_HNH_FEED_REVEIL":"hybride"}],["Fluide",{"HNH_GPT_CAMERA_MODE":"fluide","HNH_GPT_CAMERA_RESUME":"1","HNH_GPT_1916_RAW":"1","HNH_GPT_INPUT_WAKE":"reactif","HNH_GPT_PACING_CAMERA":"0","HNH_GPT_LATENCY_DUREES":"0","LARP_HNH_FEED_REVEIL":"hybride"}],["Témoin",{"HNH_GPT_CAMERA_MODE":"0","HNH_GPT_CAMERA_RESUME":"0","HNH_GPT_1916_RAW":"0","HNH_GPT_INPUT_WAKE":"0","HNH_GPT_PACING_CAMERA":"0","HNH_GPT_LATENCY_DUREES":"0","LARP_HNH_FEED_REVEIL":"mesure"}],["Mesures des commandes",{"HNH_GPT_CAMERA_MODE":"direct","HNH_GPT_CAMERA_RESUME":"0","HNH_GPT_1916_RAW":"1","HNH_GPT_INPUT_WAKE":"reactif","HNH_GPT_PACING_CAMERA":"1","HNH_GPT_LATENCY_DUREES":"1","LARP_HNH_FEED_REVEIL":"hybride"}]]],["Gâchettes · 1.9.24",[["Selon le profil",{}],["0 ms",{"LARP_HNH_TRIGGER_RAMP_MS":"0"}],["40 ms",{"LARP_HNH_TRIGGER_RAMP_MS":"40"}],["80 ms",{"LARP_HNH_TRIGGER_RAMP_MS":"80"}],["120 ms",{"LARP_HNH_TRIGGER_RAMP_MS":"120"}],["200 ms",{"LARP_HNH_TRIGGER_RAMP_MS":"200"}]]],["Lots GPU · 1.9.18/19",[["Selon le profil",{}],["Désactivés",{"HNH_GPT_1916_PACK":"0"}],["Activés",{"HNH_GPT_1916_PACK":"1"}]]],["Textures diffusées",[["Selon le profil",{}],["Complètes",{"LARP_TEXTURE_DETAIL":"0"}],["Un niveau en dessous",{"LARP_TEXTURE_DETAIL":"1"}],["Deux niveaux en dessous",{"LARP_TEXTURE_DETAIL":"2"}]]],["Envoi DX12 · 1.9.3 et 1.9.21",[["Selon le profil",{}],["Direct",{"LARP_HNH_DIRECT_PRESENT":"1","LARP_HNH_SL_PRESENT":null}],["Décalé",{"LARP_HNH_DIRECT_PRESENT":null,"LARP_HNH_SL_PRESENT":"1","LARP_HNH_DEUX_ETAGES":"1"}],["Présentation",{"LARP_HNH_DIRECT_PRESENT":null,"LARP_HNH_SL_PRESENT":"1","LARP_HNH_DEUX_ETAGES":"1","LARP_HNH_C21_PACING":"1"}],["Listes CPU",{"LARP_HNH_DIRECT_PRESENT":"1","LARP_HNH_SL_PRESENT":null,"LARP_HNH_C21_LISTES":"1"}],["Réemploi CPU",{"LARP_HNH_DIRECT_PRESENT":"1","LARP_HNH_SL_PRESENT":null,"LARP_HNH_C21_RECYCLAGE":"1"}],["Filtre DX12",{"LARP_HNH_DIRECT_PRESENT":"1","LARP_HNH_SL_PRESENT":null,"LARP_HNH_C21_DXGI_REUSE":"1"}],["Tri CPU",{"LARP_THIN_LARGEST_FIRST":"1"}]]],["Mémoire · 1.9.25",[["Selon le profil",{}],["Référence",{"HNH_GPT_1925_MEMORY":"off","LARP_HNH_C21_RESIDENCE":"0","LARP_HNH_C25_UPLOADS":"0"}],["Textures",{"HNH_GPT_1925_MEMORY":"fifo","LARP_HNH_C21_RESIDENCE":"fifo","LARP_HNH_C25_UPLOADS":"0"}],["Écritures",{"HNH_GPT_1925_MEMORY":"local","LARP_HNH_C21_RESIDENCE":"0","LARP_HNH_C25_UPLOADS":"1"}],["Les deux",{"HNH_GPT_1925_MEMORY":"both","LARP_HNH_C21_RESIDENCE":"fifo","LARP_HNH_C25_UPLOADS":"1"}]]],["Gestionnaires · 1.9.26 à 29",[["Selon le profil",{}],["Standard",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"off","LARP_HNH_C26_SUBMIT":"off"}],["CPU",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"cpu","LARP_HNH_C26_SUBMIT":"cpu"}],["Adaptatif",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"auto","LARP_HNH_C26_SUBMIT":"auto"}],["CPU · Traduction",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"reprise","LARP_HNH_C26_SUBMIT":"cpu","LARP_HNH_C27_THIN_DRAIN":"1"}],["CPU · Réveils",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"reveil","LARP_HNH_C26_SUBMIT":"cpu","LARP_HNH_C27_DRAIN":"filtre"}],["Adaptatif borné",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"borne","LARP_HNH_C26_SUBMIT":"auto","LARP_HNH_C27_BOUND":"1"}],["Pipelines",{"LARP_HNH_C29_PSO":"1","LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-pso","LARP_HNH_C26_SUBMIT":"cpu"}],["Traduction PC",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":"1","LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-thin","LARP_HNH_C26_SUBMIT":"cpu"}],["Mémoire PC",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":"1","LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-memory","LARP_HNH_C26_SUBMIT":"cpu"}],["Écritures GPU",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":"1","LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-feed","LARP_HNH_C26_SUBMIT":"cpu"}],["Décompression",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":"1","LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-io","LARP_HNH_C26_SUBMIT":"cpu"}],["Préparation",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":"1","LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-prep","LARP_HNH_C26_SUBMIT":"cpu"}],["File CPU",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":"1","LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-queue","LARP_HNH_C26_SUBMIT":"cpu"}],["File de pipelines",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":"1","LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-pipe","LARP_HNH_C26_SUBMIT":"cpu"}],["Cache zlib",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":"1","LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-cache","LARP_HNH_C26_SUBMIT":"cpu"}],["Index mémoire",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":"1","LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-index","LARP_HNH_C26_SUBMIT":"cpu"}],["Textures PC",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":"1","LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-stream","LARP_HNH_C26_SUBMIT":"cpu"}],["Envois GPU",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":"1","LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-upload","LARP_HNH_C26_SUBMIT":"cpu"}],["Retours CPU",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":"1","LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-return","LARP_HNH_C26_SUBMIT":"cpu"}],["Stockage",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":"1","LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-storage","LARP_HNH_C26_SUBMIT":"cpu"}],["Lots textures",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":"1","LARP_HNH_C29_FLOW":null,"HNH_GPT_1927_EXPERIMENT":"pc-dispatch","LARP_HNH_C26_SUBMIT":"cpu"}],["Les quatre",{"LARP_HNH_C29_PSO":null,"LARP_HNH_C29_THIN":null,"LARP_HNH_C29_MEMORY":null,"LARP_HNH_C29_FEED":null,"LARP_HNH_C29_IO":null,"LARP_HNH_C29_PREP":null,"LARP_HNH_C29_QUEUE":null,"LARP_HNH_C29_PIPE":null,"LARP_HNH_C29_CACHE":null,"LARP_HNH_C29_INDEX":null,"LARP_HNH_C29_STREAM":null,"LARP_HNH_C29_UPLOAD":null,"LARP_HNH_C29_RETURN":null,"LARP_HNH_C29_STORAGE":null,"LARP_HNH_C29_DISPATCH":null,"LARP_HNH_C29_FLOW":"1","HNH_GPT_1927_EXPERIMENT":"pc-flow","LARP_HNH_C26_SUBMIT":"cpu"}]]],["Traduction · 1.9.30 et 31",[["Selon le profil",{}],["Standard",{"LARP_HNH_C31_PSO":"0","LARP_HNH_C31_FINISH":"0","LARP_HNH_C31_RAM":"0","LARP_HNH_C31_VRAM":"0","HNH_GPT_1931_CONSTANTS":"0","HNH_GPT_1931_PARALLEL_READ":"0","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"0","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Direct",{"LARP_HNH_C31_PSO":"0","LARP_HNH_C31_FINISH":"0","LARP_HNH_C31_RAM":"0","LARP_HNH_C31_VRAM":"0","HNH_GPT_1931_CONSTANTS":"0","HNH_GPT_1931_PARALLEL_READ":"0","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Fluidité",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"1","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Réglages RC1",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Réglages RC2",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"0","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"0","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"1","LARP_HNH_C32_VRAM":"1","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"1","LARP_HNH_C32_LISTS":"1","LARP_HNH_C32_IO":"1","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Préparation",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"1","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Mémoire",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Textures",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["RAM",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["2 envois max",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"1","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"2","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["3 envois max",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"1","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"1","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"3","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["PC avancé",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"1","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"0","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"1","LARP_HNH_C32_SCHED":"1","LARP_HNH_C32_PIPE":"1","LARP_HNH_C32_VRAM":"1","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"1","LARP_HNH_C32_LISTS":"1","LARP_HNH_C32_IO":"1","LARP_HNH_C33_PREP":"1","LARP_HNH_C33_STREAM":"1","LARP_HNH_C33_RAM":"1","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}],["Repli RC2",{"LARP_HNH_C31_PSO":"1","LARP_HNH_C31_FINISH":"0","LARP_HNH_C31_RAM":"1","LARP_HNH_C31_VRAM":"1","HNH_GPT_1931_CONSTANTS":"0","HNH_GPT_1931_PARALLEL_READ":"1","LARP_HNH_C32_PC":"0","LARP_HNH_C32_SCHED":"0","LARP_HNH_C32_PIPE":"0","LARP_HNH_C32_VRAM":"0","LARP_HNH_C32_UPLOAD":"0","LARP_HNH_C32_BIND":"0","LARP_HNH_C32_LISTS":"0","LARP_HNH_C32_IO":"0","LARP_HNH_C33_PREP":"0","LARP_HNH_C33_STREAM":"0","LARP_HNH_C33_RAM":"0","LARP_HNH_C33_EARLY_CAP":"0","HNH_GPT_1930_RC2_EXTERNAL":"1","LARP_DEFER_LISTS":"1","LARP_THIN_TRACE_MS":"0","LARP_HNH_C34_AUTO":"0","LARP_HNH_C34_DEMAND":"0","LARP_HNH_C34_INDEX":"0"}]]],["Sortie Online · 1.9.19",[["Selon le profil",{}],["A · Réactif 1440p",{"HNH_GPT_1916_PACK":"0","LARP_RESOLUTION":"2560x1440","HNH_GPT_1917_DXIL":"0","HNH_GPT_1912_INLINE_MS":"0"}],["C · Lots GPU 1440p",{"HNH_GPT_1916_PACK":"1","LARP_RESOLUTION":"2560x1440","HNH_GPT_1917_DXIL":"0","HNH_GPT_1912_INLINE_MS":"0"}],["Écran 1080p",{"HNH_GPT_1916_PACK":"0","LARP_RESOLUTION":"1920x1080","HNH_GPT_1917_DXIL":"0","HNH_GPT_1912_INLINE_MS":"0"}],["Adaptatif 1080p",{"HNH_GPT_1916_PACK":"1","LARP_RESOLUTION":"1920x1080","HNH_GPT_1917_DXIL":"1","HNH_GPT_1912_INLINE_MS":"20"}]]],["Solo · CPU 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_CPU":"1"}],["Désactivé",{"LARP_HNH_C35_CPU":"0"}]]],["Solo · GPU 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_GPU":"1"}],["Désactivé",{"LARP_HNH_C35_GPU":"0"}]]],["Solo · Entrées et sorties 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_IO":"1"}],["Désactivé",{"LARP_HNH_C35_IO":"0"}]]],["Solo · Pipelines 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_PSO":"1"}],["Désactivé",{"LARP_HNH_C35_PSO":"0"}]]],["Solo · Plages mémoire 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_RANGES":"1"}],["Désactivé",{"LARP_HNH_C35_RANGES":"0"}]]],["Solo · Dessins 1.9.35",[["Selon le profil",{}],["Activé",{"LARP_HNH_C35_DRAW":"1"}],["Désactivé",{"LARP_HNH_C35_DRAW":"0"}]]],["Partenaire à pied · Online",[["Selon le profil",{}],["Lissé · environ 12 ms de plus",{"HNH_GPT_1942_REMOTE":"1"}],["Direct · sans filtre local",{"HNH_GPT_1942_REMOTE":"0"}]]],["Lissage des routes · X ×8 / S ×4",[["Selon le profil",{}],["Original",{"HNH_GPT_1942_ROAD":"0"}],["Éco · anisotrope ×4",{"HNH_GPT_1942_ROAD":"4"}],["Équilibré · anisotrope ×8",{"HNH_GPT_1942_ROAD":"8"}],["Renforcé · anisotrope ×16",{"HNH_GPT_1942_ROAD":"16"}]]]];
const visualOptions42=[["display_mode",["borderless","windowed"]],["hdr",["off","on"]],["upscaler_mode",["native","ultra quality","quality","balanced","performance","ultra performance"]],["upscaler_sharpening",["off","0.05","0.1","0.15","0.2","0.25","0.3","0.35","0.4","0.45","0.5","0.55","0.6","0.65","0.7","0.75","0.8","0.85","0.9","0.95","1"]],["upscaler_sharpener",["rcas","cas"]],["ray_reconstruction",["off","on"]],["reflex",["off","on","boost"]],["depth_of_field",["off","on"]],["first_person",["off","on"]],["first_person_fov",["70","71","72","73","74","75","76","77","78","79","80","81","82","83","84","85","86","87","88","89","90","91","92","93","94","95","96","97","98","99","100","101","102","103","104","105","106","107","108","109","110","111","112","113","114","115","116","117","118","119","120"]],["vignette",["off","on"]],["aim_vignette",["off","on"]],["dark_edges",["off","on"]],["heat_haze",["off","on"]],["draw_scale",["20%","30%","40%","50%","60%","70%","80%","90%","100%","125%","150%"]],["crowd_density",["0%","10%","25%","40%","50%","65%","75%","85%","100%","125%","150%"]],["traffic_density",["0%","10%","25%","40%","50%","65%","75%","85%","100%","125%","150%"]],["scaling_mode",["1/1","1/2","2/3","3/4","4/5","5/6","7/8","9/10","11/12","14/15","29/30"]],["taa",["0","1","2"]],["motion_blur",["off","on"]],["motion_blur_limit",["4","8","12","16","24","32"]],["motion_blur_scale",["0.25","0.5","0.75","1","1.5","2"]],["gamma",["0","1","2","3","4","5","6","7","8","9","10","11","12","13","14","15","16","17","18","19","20","21","22","23","24","25","26","27","28","29","30"]],["sync_interval",["1","2","3","4"]],["panel_scale",["75%","100%","125%","150%","200%"]],["directional_shadow_quality",["low","medium","high","ultra"]],["global_illumination_quality",["low","medium","high","ultra"]],["graphics_quality_preset",["0","1","2","3"]],["lighting_quality",["low","medium","high","ultra"]],["local_shadow_quality",["low","medium","high","ultra"]],["mirror_quality",["low","medium","high","ultra"]],["particle_quality",["low","medium","high","ultra"]],["reflection_quality",["low","medium","high","ultra"]],["subsurface_scatter_quality",["low","medium","high","ultra"]],["tessellation",["low","medium","high","ultra"]],["texture_quality",["low","medium","high","ultra"]],["volumetrics_quality",["low","medium","high","ultra"]],["water_quality",["low","medium","high","ultra"]],["async_compute_enabled",["off","on"]],["alpha_transmission",["low","medium","high","ultra"]],["bvh_quality",["low","medium","high","ultra"]],["damage_models_enabled",["off","on"]],["decal_quality",["low","medium","high","ultra"]],["decoration_resolution_shift",["0","1","2","3"]],["deepsurface_quality",["low","medium","high","ultra"]],["directional_screen_space_shadow_quality",["0","1","2","3"]],["fur_display_quality",["low","medium","high","ultra"]],["grass_lod",["0.25","0.5","0.75","1","1.5","2","4"]],["hair_gpu_memory_budget",["low","medium","high","ultra"]],["hair_simulation_quality",["low","medium","high","ultra"]],["lod_scale",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_global",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_mat_high",["0.0625","0.125","0.1875","0.25","0.375","0.5","1"]],["tex_lod_scale_mat_med",["0.125","0.25","0.375","0.5","0.75","1","2"]],["tex_lod_scale_mat_low",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_buildings",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_objects",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_hd",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_orphan_hd",["0.25","0.5","0.75","1","1.5","2","4"]],["tex_lod_scale_lod",["0.5","1","1.5","2","3","4","8"]],["tex_lod_scale_slod1",["1","2","3","4","6","8","16"]],["tex_lod_scale_slod2",["2","4","6","8","12","16","32"]],["tex_lod_scale_slod3",["4","8","12","16","24","32","64"]],["tex_lod_scale_slod4",["8","16","24","32","48","64","128"]],["small_cull_threshold",["0","0.5","1","2","4"]],["max_tex_upgrades_per_frame",["1","2","5","10","20","40"]],["texture_streaming_quality",["low","medium","high","ultra"]],["lens_flares_screen_res_div_exponent",["0","1","2","3","4"]],["ped_max_texture_quality",["low","medium","high","ultra"]],["ped_prop_max_texture_quality",["low","medium","high","ultra"]],["pom_quality",["low","medium","high","ultra"]],["rt_directional_shadows",["low","medium","high","ultra"]],["rt_local_shadows",["low","medium","high","ultra"]],["rt_lod_light_shadows",["off","on"]],["rt_dynamic_shadows",["off","on"]],["shadow_alpha_shadow_quality",["low","medium","high","ultra"]],["shadow_alpha_tinted_shadows",["off","on"]],["shadow_grass_shadows",["low","medium","high","ultra"]],["shadow_long_shadows",["off","on"]],["shadow_particle_shadows",["off","on"]],["shadow_soft_shadows",["low","medium","high","ultra"]],["sharpen_intensity",["0","0.25","0.5","0.75","1","1.25","1.5","2"]],["ssro_sample_count",["1","2","4","8"]],["transfer_queues_enabled",["off","on"]],["tree_quality",["low","medium","high","ultra"]],["tree_tessellation_enabled",["off","on"]],["imposter_quality",["low","medium","high","ultra"]],["vehicle_lod_bias",["-1","-0.5","0","0.5","1"]],["vehicle_max_texture_quality",["low","medium","high","ultra"]],["vehicle_hd_count",["0","1","2","3","4","6","8"]],["volumetrics_lighting_quality",["low","medium","high","ultra"]],["volumetrics_raymarch_resolution_unclamped",["off","on"]],["water_lighting_quality",["low","medium","high","ultra"]],["water_reflection_res_x",["256","512","1024","2048"]],["water_reflection_res_y",["128","256","512","1024"]],["water_reflection_ssr",["off","on"]],["water_simulation_quality",["low","medium","high","ultra"]],["water_surface_wave_sim_quality",["low","medium","high","ultra"]],["water_tessellation_quality",["low","medium","high","ultra"]],["weapon_max_texture_quality",["low","medium","high","ultra"]],["world_height_shadow_quality",["0","1","2","3"]],["map_msaa",["off","on"]],["vrs_enabled",["off","on"]],["timecycle_quality",["low","medium","high","ultra"]],["manual_mip_bias",["-2","-1","-0.5","0","0.5","1"]]];
function visualSettings42(code='v1'){
  if(typeof code!=='string'||code.length>1024||!/^v1(?:-\d{1,3}\.\d{1,2})*$/.test(code)||/[\r\n]/.test(code))throw Error('profil');
  const out={};let last=-1;
  for(const entry of code.split('-').slice(1)){
    const [index,value]=entry.split('.').map(Number);
    const item=visualOptions42[index];
    if(!item||index<=last||entry!==index+'.'+value||item[1][value]===undefined)throw Error('profil');
    out[item[0]]=item[1][value];last=index;
  }
  return out;
}
function modes42(raw,video,sl){
 const a=raw===undefined?oldModes42.map(()=>0):String(raw).split('-').slice(1).map(Number);
 if(a.length!==oldModes42.length||(raw!==undefined&&raw!=='m1-'+a.join('-')))throw Error('profil');
 const vk=video.startsWith('vkplus-'),fg=!video.endsWith('-off-off');
 const delta={};
 for(let i=0;i<a.length;i++){
   const choices=oldModes42[i][1],k=a[i];
   if(!Number.isInteger(k)||k<0||k>=choices.length||(i>10&&i<17&&k!==0))throw Error('profil');
   if(!k)continue;
   if(i===0&&(!vk||fg))continue;
   if(i===6&&(vk||fg||((k===2||k===3)&&!sl)))continue;
   if(i===9&&k>2&&a[8]&&a[8]!==22)throw Error('profil');
   Object.assign(delta,choices[k][1]);
 }
 if(a[4])delta.HNH_GPT_1916_PACK=String(a[4]-1);
 return delta;
}
function pcPolicy(serie,code=process.env.HNH_DUO_POLICY){
  consoleChoice(serie);
  // A missing entry from a direct invocation keeps the reference profile.
  if(code===undefined)code=serie+'-000000-0-0-0-0-60';
  if(typeof code!=='string'||code.length!==19||!/^([XS])-[01]{6}-[01]-[0-4]-[0-6]-[0-6]-(20|30|40|60)$/.test(code)||code[0]!==serie)throw Error('profil');
  const [,flags,lat,up,scale,edge,cap]=code.split('-');
  const settings={};
  if(reconstruct[up])settings.upscaler=reconstruct[up];
  if(up!=='4'&&scales[scale])settings.upscaler_mode=scales[scale];
  if(up!=='4'&&sharp[edge])settings.upscaler_sharpening=sharp[edge];
  const extra=visualSettings42(process.env.HNH_DUO_VISUEL);
  if(up==='4'){
    for(const k of ['upscaler_mode','upscaler_sharpener','upscaler_sharpening'])delete extra[k];
  }
  Object.assign(settings,extra);
  const video=process.env.HNH_DUO_VIDEO??'dxgi-off-off';
  if(!/^(?:(?:dxgi|vkplus)-(?:off-off|dlss-[234]x|fsr-2x)|dxgi-hnh-[34]x)$/.test(video)||/[\r\n]/.test(video))throw Error('profil');
  const [route,gen,level]=video.split('-');
  const vk=route==='vkplus';
  if(gen!=='off'&&up==='4')throw Error('profil');
  if(gen!=='off')settings.frame_generator=gen;
  settings.frame_generation=level;
  if(gen==='dlss'&&settings.reflex!=='boost')settings.reflex='on';
  const modes=process.env.HNH_DUO_MODES??('m1-' + oldModes42.map(()=>0).join('-'));
  const previous=modes42(modes,video,true);
  settings.frame_rate=cap;
  settings.texture_detail=['full','1 level down','2 levels down'][Number(previous.LARP_TEXTURE_DETAIL??(serie==='S'?1:0))];
  if(settings.ray_reconstruction==='on'&&settings.upscaler!=='dlss')throw Error('rayons');
  const options=Object.fromEntries(cpuNames.map((name,i)=>['LARP_HNH_C35_'+name,flags[i]]));
  return {serie,code,options,latence:lat==='1',settings,cap,video,vk,modes};
}
function pcSeed(ctx,policy){
  const ini=Object.entries(policy.settings).map(([k,v])=>k+'='+v+'\r\n').join('');
  if(ini){
    const prefs=path.join(plain(path.join(ctx.dir,'data'),true),'7952987A');
    fs.mkdirSync(prefs);
    fs.writeFileSync(path.join(prefs,'settings.ini'),ini,{flag:'wx'});
  }
  fs.writeFileSync(path.join(ctx.dir,'profil-pc.json'),JSON.stringify({
    version:'1.9.43',api:'D3D12',...policy,fg_depart:policy.settings.frame_generation!=='off'
  },null,2)+'\n',{flag:'wx'});
}
// Use the runtime's drawn-only replay, never skip on-demand compilation.
// A cold, incomplete or malformed index uses the normal full startup.
function warm43(root){
  try{
    const p=path.join(root,'pipelines');
    for(const dir of [root,p]){
      const st=fs.lstatSync(dir);
      if(!st.isDirectory()||st.isSymbolicLink())return false;
    }
    for(const name of ['created-pipelines.bin','created-shaders.bin','drawn-pipelines.txt']){
      const f=path.join(p,name);
      const st=fs.lstatSync(f);
      if(!st.isFile()||st.isSymbolicLink()||st.size<1024)return false;
      if(name==='drawn-pipelines.txt'){
        if(st.size>4*1024*1024)return false;
        const lines=fs.readFileSync(f,'utf8').trimEnd().split(/\r?\n/);
        if(lines.length<256||!lines.every(v=>/^[a-f0-9]{32}$/.test(v))||new Set(lines).size<256)return false;
      }
    }
    return true;
  }catch{return false;}
}

function envFor(ctx,base,title,plan=null){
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
    HNH_GPT_1942_ROAD:small?'4':'8',LARP_TEXTURE_DETAIL:small?'1':'0',LARP_RESOLUTION:small?'1920x1080':'2560x1440',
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
  const pc=pcPolicy(serie);
  Object.assign(profile,pc.options);
  if(pc.latence){
    profile.LARP_HNH_LATENCE='1';
    profile.LARP_HNH_C35_LATENCY='1';
    profile.LARP_HNH_LATENCE_CSV=path.join(ctx.dir,'latence.csv');
  }
  const sl=localKit();
  if(sl)profile.LARP_STREAMLINE_DIR=sl;
  if(pc.settings.frame_generator==='dlss'&&!sl)throw Error('generateur');
  if(pc.vk){
    profile.HNH_GPT_1918_VULKAN='1';profile.HNH_GPT_1919_IMAGE='1';
    profile.HNH_GPT_C21_ROUTE='vulkan-image';
    profile.LARP_HNH_C22_VK_FSR='1';
    if(sl)profile.LARP_HNH_C23_VK_SL='1';
  }
  if(ram>=24&&avail>=6)profile.LARP_HNH_MIPS='reserve';
  const tuning=schedule36(pc,process.env.HNH_DUO_SCHED,plan?.probe,threads,Math.floor(ram*1024),Math.floor(avail*1024));
  Object.assign(profile,tuning.delta);
  profile.LARP_HNH_C36_ORDERED=pc.options.LARP_HNH_C35_RANGES==='1' &&
    ['auto','latency'].includes(process.env.HNH_DUO_SCHED)?'1':'0';
  if(pc.vk)profile.LARP_HNH_DEUX_ETAGES='1';
  const override=modes42(pc.modes,pc.video,sl);
  for(const [k,v] of Object.entries(override)){
    if(v===null)delete profile[k];else profile[k]=v;
  }
  delete profile.LARP_TEXTURE_DETAIL;
  if(plan){
    plan.result={...tuning,effective:Object.fromEntries(['LARP_THIN_THREADS','LARP_IN_WORLD_PIPELINE_WORKERS',
      'LARP_HNH_DEUX_ETAGES','LARP_ARENA_KEEP','LARP_HNH_VRAM','LARP_HNH_MIPS','LARP_HNH_UNE_COPIE_MB',
      'LARP_HNH_C21_MIP_READ','LARP_PIPELINE_RECOVERY','LARP_HNH_C34_DEMAND','LARP_UPLOAD_ARENA_AHEAD']
      .map(k=>[k,profile[k]??null]))};
  }
  const warm=warm43(path.join(__dirname,'..','Duo-C22-05','sessions','cache-'+serie));
  if(plan?.result)plan.result.reprisePSO=warm;
  return {...env,...ctx.env,...profile,LARP_LAZY_PIPELINES:warm?'1':'0',LARP_LAZY_DRAWN_REPLAY:warm?'1':'0',LARP_HNH_PC43:'all',
    HNH_PC43_C23_LAZY:process.env.HNH_DUO_R3_OPTS?.[0]==='0'?'0':'1',
    LARP_HNH_R3_REVEILS:process.env.HNH_DUO_R3_OPTS?.[1]==='0'?'0':'1',HNH_GPT_1942_MODE:'duo',HNH_GPT_1942_MAP:process.env.HNH_GPT_1942_MAP==='0'?'0':'1',C22_DUO_SERIE:serie,LARP_GAME_DIR:path.dirname(title),LARP_DATA_DIR:path.join(ctx.dir,'data'),
    LARP_CACHE_DIR:path.join(__dirname,'..','Duo-C22-05','sessions','cache-'+serie),LARP_DLSS_PATH:path.join(bin,'dlss'),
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
  if(ctx.dir.length>200||ctx.dir!==ctx.env.C22_DUO_DIR||!ctx.campaign?.shared)throw Error('profil');
  ctx.campaign.validate();
  const alias=process.env.HNH_DUO_ALIAS|| (ctx.slot===0?'Joueur2':'Joueur1');
  if(!/^[A-Za-z0-9_-]{1,16}$/.test(alias)||/[\r\n]/.test(alias))throw Error('profil');
  const sharedCache=path.join(__dirname,'..','Duo-C22-05','sessions','cache-'+consoleChoice(ctx.serie));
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
  const pc=pcPolicy(ctx.serie);
  const active=pc.code.split('-')[1]==='111111'&&['auto','latency'].includes(process.env.HNH_DUO_SCHED);
  const plan={probe:active?await scanPc36(pkg):null};
  const env=envFor(ctx,pkg,title,plan);
  pcSeed(ctx,{...pc,schedule:plan.result});
  if(!ctx.campaign.shared)throw Error('histoire');
  fs.writeFileSync(path.join(ctx.dir,'pseudo-duo.txt'),alias,{encoding:'ascii',flag:'wx'});
  ctx.schedule=plan.result;
  // This subcommand never maps or executes a title. Run only the pinned HNH binary.
  try{
    const check=await require('node:util').promisify(require('node:child_process').execFile)(env.C22_RUN_EXE,['--hnh-duo-check'],{
      env,cwd:ctx.dir,timeout:8000,windowsHide:true,encoding:'utf8',maxBuffer:4096});
    if(check.stdout.trim()!=='HNH 1.9.42 DUO C22-07 ready')throw Error('moteur');
    const policy=await require('node:util').promisify(require('node:child_process').execFile)(env.C22_RUN_EXE,['--hnh-pc43-check'],{
      env,cwd:ctx.dir,timeout:8000,windowsHide:true,encoding:'utf8',maxBuffer:4096});
    if(policy.stdout.trim()!=='HNH PC43 policy 15')throw Error('moteur');
  }catch{throw Error('moteur');}
  return env;
}
async function start(ctx,active,onStarted=()=>{}){
  const serie=consoleChoice(ctx.serie);
  const request={...ctx,serie};
  const env=await prepare(request);
  ctx.schedule=request.schedule;
  const helper=plain(path.join(__dirname,'SessionDuo.exe'));
  if(!active())throw Error('interruption');
  // An old SessionDuo rejects all arguments instead of silently choosing X.
  const child=spawn(helper,[serie],{
    env,cwd:ctx.dir,stdio:'ignore',windowsHide:true});
  return new Promise((resolve,reject)=>{
    const marker=path.join(ctx.dir,'moteur-pret');
    let ready=false;
    const check=()=>{
      if(!ready&&fs.existsSync(marker)){
        ready=true;clearInterval(timer);onStarted();
      }
    };
    const timer=setInterval(check,200);
    child.once('error',()=>{clearInterval(timer);reject(Error('ouvrir'));});
    child.once('close',code=>{
      clearInterval(timer);check();
      if(code===0&&ready)resolve();
      else reject(Error(ready?'hote':code===41?'occupe':code===42?'session':'ouvrir'));
    });
  });
}
module.exports={modes42,visualSettings42,inspect,envFor,prepare,start,support,plugin,pcPolicy,pcSeed,scanPc36,parsePc36,schedule36};

module.exports.warm43=warm43;
