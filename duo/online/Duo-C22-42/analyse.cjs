// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const readline=require('node:readline');
const keys=new Map([
  ['C22 story: rendezvous confirmed by both players','rendez_vous_confirme'],
  ['C22 duo: original impact readback','impact_source_relu'],
  ['C22 duo: single impact replica readback','impact_replique_relu'],
  ['C22 duo: impact interrupted before shared confirmation','impact_interrompu'],
  ['C22 duo: waiting for player control','attente_controle'],
  ['C22 duo: waiting for player identity','attente_identite'],
  ['C22 duo: transition hold','transition'],
  ['C22 duo: waiting for gameplay camera','attente_camera'],
  ['C22 duo: player unavailable','joueur_indisponible'],
  ['C22 duo: valid local pose','position_locale'],
  ['C22 duo: remote pose received','position_recue'],
  ['C22 duo: remote pose in range','position_proche'],
  ['C22 duo: paired damage outcome uncertain','degats_incertains'],
  ['C22 duo: paired damage HUD unavailable','degats_hud_absent'],
  ['C22 story: unavailable','histoire_indisponible'],
  ['C22 story: compare objectives','histoire_proposee'],
  ['C22 story: manual agreement only','histoire_accord_manuel'],
  ['C22 story: disagreement','histoire_desaccord'],
  ['C22 story: suspended','histoire_suspendue'],
  ['C22 duel: target confirmed locally','cible_confirmee'],
  ['C22 duel: required capability unavailable','cible_indisponible'],
  ['C22 duo: paired damage shot observed','tir_observe'],
  ['C22 duo: paired damage local readback','degats_relus'],
  ['C22 duo: paired damage both confirmed','degats_confirmes'],
  ['C22 duo: paired damage suspended','degats_suspendus'],
  ['C22 duo: paired damage capability unavailable','degats_indisponibles'],
  ['C22 ride: driver offering front seat','offre_voiture'],
  ['C22 ride: both seats confirmed','deux_sieges'],
  ['C22 ride: clone released','sortie_voiture'],
  ['C22 ride: native unavailable','voiture_desactivee'],
  ['C22 duo: combat active state accepted','combat_actif'],
  ['C22 duo: combat badge submitted','indicateur_combat'],
  ['C22 rally: outbound','defi_aller'],['C22 rally: return','defi_retour'],
  ['C22 rally: success','defi_reussi'],['C22 rally: halted','defi_arrete'],
  ['C22 duo inactive: isolated profile or required host capabilities unavailable','indisponible'],
  ['C22 duo: local relay unavailable','relais_absent'],
  ['C22 duo: isolated section, pinned task mode','module_actif'],
  ['C22 PvP: both agreed','duel_accepte'],
  ['C22 PvP: point confirmed','duel_touche'],
  ['C22 PvP: round completed','duel_manche'],
  ['C22 PvP: interrupted','duel_interrompu'],
  ['C22 PvP: local opt-in control unavailable','duel_indisponible'],
  ['C22 time: host sample ready','heure_hote'],
  ['C22 time: guest adjustment requested','heure_demandee'],
  ['C22 time: guest adjustment unavailable','heure_indisponible'],
  ['C22 time: guest readback aligned','heure_relue'],
  ['C22 duo: creation requested','creation_demandee'],
  ['C22 duo: first pose applied','premiere_pose_appliquee'],
  ['C22 duo: retirement requested','retrait_demande'],
  ['C22 duo: retirement confirmed','retrait_confirme'],
  ['C22 duo: identity or removal unresolved, no reuse','blocage']
]);
function motionCounters(line,out){
  const found=/C22 (pose|view): ([a-zA-Z0-9= /]{1,512})/.exec(line);
  if(!found)return;
  const approved='ticks localMove fresh peerMove blank invalid busy repeat expired far level overlap applied blocked wait vehicle confirmed spawnFail lost refused probes actorMove drift overwritten hidden alpha0 drawable0 offscreen occluded unknown repair placed visibility gaitApi gait moving'.split(' ');
  for(const [,key,value,total] of found[2].matchAll(/\b([a-zA-Z0-9]+)=(\d{1,8})(?:\/(\d{1,8}))?\b/g)){
    if(!approved.includes(key))continue;
    const k=found[1]+'_'+key;out[k]=(out[k]||0)+Number(value);
    if(key==='moving'&&total)out.view_movementSamples=(out.view_movementSamples||0)+Number(total);
  }
}
function interpret(raw){
  const out=Object.fromEntries([...keys.values()].map(k=>[k,0]));
  for(const line of raw){motionCounters(line,out);for(const [msg,k] of keys)if(line.includes(msg))out[k]++;}
  return out;
}
async function inspectLog(dir){
  try{
    const p=path.join(dir,'runtime','shvi','shvi.log');
    const info=fs.lstatSync(p);
    if(!info.isFile()||info.isSymbolicLink()||info.size>32*1024*1024)return null;
    const input=fs.createReadStream(p,{encoding:'utf8'});
    const lines=readline.createInterface({input,crlfDelay:Infinity});
    const result=interpret([]);
    for await(const line of lines){
      if(!line.includes('C22 '))continue;
      motionCounters(line,result);
      for(const [msg,k] of keys)if(line.includes(msg))result[k]++;
    }
    return result;
  }catch{return null;}
}

// C35, local only. Read the bounded numeric traces after the engine closes.
// Generated presents are recorded once per window and never enter base FPS.
const to3=n=>Number.isFinite(n)?Number(n.toFixed(3)):null;
const nonneg=n=>Number.isSafeInteger(n)&&n>=0;
const imgCols='segment,frame,interval_us,window_first,window_frames,window_draws,window_prep_us,window_dropped,window_extra';
const refCols='wall_ms,frame,sim_start_us,pc_us,pc_from_input,sim_to_gpu_us,input_to_gpu_us,sim_to_input_us';
const pcCols='window,segment,window_first,interval_count,window_frames,window_draws,window_prep_us,window_dropped,window_extra,elapsed_us,image_w,image_h,output_w,output_h,gpu_wait_us,copy_us,copy_bytes,back_us,back_bytes,dxgi_age_us,local_budget_bytes,local_used_bytes,shared_budget_bytes,shared_used_bytes,c34_builds,c34_hits,c34_spans,process_lag_us,working_set_bytes,private_bytes,cpu_total_us,cpu_delta_us,sample_delta_us';
async function numericTrace(dir,name,columns,consume){
 const input=path.join(dir,name),stats={present:false,invalides:0,lignes:0};
 let file;
 try{
  const st=fs.lstatSync(input);
  if(!st.isFile()||st.isSymbolicLink()||st.size>96*1024*1024)return {...stats,refus:true};
  file=fs.createReadStream(input,{encoding:'utf8'});
  const lines=readline.createInterface({input:file,crlfDelay:Infinity});
  const fields=columns.split(',').length;
  for await (const line of lines){
   if(!stats.present){
    if(line.replace(/^\uFEFF/,'')!==columns)return {...stats,refus:true};
    stats.present=true;continue;
   }
   if(++stats.lignes>1200000){stats.tronque=true;break;}
   if(line.length>1100||!/^-?\d+(?:,-?\d+)*$/.test(line)){stats.invalides++;continue;}
   const row=line.split(',').map(Number);
   if(row.length!==fields||!row.every(Number.isSafeInteger)||!consume(row))stats.invalides++;
  }
 }catch(err){if(err.code!=='ENOENT')stats.erreur=true;}finally{file?.destroy();}
 return stats;
}
function pcStats(){
 const times=[],memory={ram_residente_mio:[],ram_privee_mio:[],vram_locale_mio:[],non_locale_mio:[]};
 let total=0,prep=0,frames=0,extra=0,dropped=0,windows=0,wait=0,matchedFrames=0;
 function add(w,r){
  windows++;extra+=w.extra;dropped+=w.dropped;prep+=w.prep;frames+=w.frames;
  for(const us of w.us){times.push(us);total+=us;}
  if(!r)return;
  if(r[14]>=0){wait+=r[14];matchedFrames+=w.frames;}
  for(const [key,i] of [['ram_residente_mio',28],['ram_privee_mio',29],['vram_locale_mio',21],['non_locale_mio',23]]){
   const fresh=i>=28?(nonneg(r[27])&&r[27]<=1000000):(nonneg(r[19])&&r[19]<=1000000);
   if(fresh&&nonneg(r[i]))memory[key].push(r[i]/1048576);
  }
 }
 function close(){
  const n=times.length;
  if(!n)return null;
  times.sort((a,b)=>a-b);
  function low(denom){
   if(n<denom)return null;
   const k=Math.ceil(n/denom);
   let sum=0;for(let i=n-k;i<n;i++)sum+=times[i];
   return to3(k*1e6/sum);
  }
  const metrics={};
  for(const [k,v] of Object.entries(memory)){
   metrics[k]=v.length?{n:v.length,moy:to3(v.reduce((a,b)=>a+b,0)/v.length),max:to3(v.reduce((a,b)=>Math.max(a,b)))}:null;
  }
  return {fenetres:windows,intervalles:n,duree_s:to3(total/1e6),fps_reels:to3(n*1e6/total),bas_1_pct:low(100),bas_01_pct:low(1000),
   p95_ms:to3(times[Math.ceil(n*.95)-1]/1000),p99_ms:to3(times[Math.ceil(n*.99)-1]/1000),
   budget_60_pct:to3(100*times.reduce((c,u)=>c+Number(u*60<=1e6),0)/n),
   pointes_50_ms:times.reduce((c,u)=>c+Number(u>=50000),0),gels_250_ms:times.reduce((c,u)=>c+Number(u>=250000),0),
   max_ms:to3(times[n-1]/1000),images_supplementaires:extra,compteur_dropped:dropped,
   preparation_ms:to3(prep/frames/1000),attente_cpu_gpu_ms:matchedFrames?to3(wait/matchedFrames/1000):null,
   ...metrics};
 }
 return {add,close};
}
async function pcSummary(dir){
 const appariement=[],rows=new Map(),seen=new Set(),modes=['toutes','faible_activite','jeu','dense','tres_dense','dense_sans_extra','dense_avec_extra'];
 const bins=Object.fromEntries(modes.map(k=>[k,pcStats()]));
 const traces={},mismatch={fenetres_incompletes:0,sans_compteurs:0,recouvrement:0,intervalles_manquants:0,segments_discontinus:0,compteurs_orphelins:0};
 traces.pc=await numericTrace(dir,'pc.csv',pcCols,r=>{
  if(r[1]===-1&&r[2]===-1)return true;
  if(!r.slice(0,9).every(nonneg)||r[3]<1||r[3]>4096||rows.size>=50000)return false;
  const key=r[1]+':'+r[2];
  if(rows.has(key)){rows.set(key,null);return false;}
  rows.set(key,r);return true;
 });
 let w=null,lastSegment=-1,next=0;
 function finish(){
  if(!w)return;
  const v=w;w=null;
  if(v.bad||v.us.length!==v.n){mismatch.fenetres_incompletes++;return;}
  if(v.seg<lastSegment||(v.seg===lastSegment&&v.start<next)){mismatch.recouvrement++;return;}
  if(lastSegment===v.seg&&v.start>next)mismatch.intervalles_manquants+=v.start-next;
  if(lastSegment!==v.seg){
   if(v.start)mismatch.intervalles_manquants+=v.start;
   if(lastSegment>=0&&v.seg!==lastSegment+1)mismatch.segments_discontinus++;
  }
  lastSegment=v.seg;next=v.start+v.n;
  let r=rows.get(v.key);rows.delete(v.key);
  if(!r||r[3]!==v.n||r[5]!==v.draws||r[6]!==v.prep||r[7]!==v.dropped||r[8]!==v.extra||
     (r[4]!==v.n&&!(v.start===0&&r[4]===v.n+1))){mismatch.sans_compteurs++;r=null;}
  // The very first sample can have one more frame than interval.
  v.frames=r?r[4]:v.n;
  const load=v.draws/v.frames;
  bins.toutes.add(v,r);
  if(load<1000)bins.faible_activite.add(v,r);else bins.jeu.add(v,r);
  if(load>=8000){
   bins.dense.add(v,r);
   if(!v.extra&&!v.dropped&&r&&r[4]===v.n&&v.n>=30&&appariement.length<600){
    const duration=v.us.reduce((a,b)=>a+b,0);
    if(duration>=3000000&&duration<=8000000&&r.slice(10,14).every(x=>x>0))
     appariement.push([v.n,v.draws,duration,v.prep,...r.slice(10,14)]);
   }
   bins[v.extra?'dense_avec_extra':'dense_sans_extra'].add(v,r);
   if(load>=9000)bins.tres_dense.add(v,r);
  }
 }
 traces.images=await numericTrace(dir,'images.csv',imgCols,a=>{
  const [seg,frame,us,start,n,draws,prep,dropped,extra]=a;
  if(!a.every(nonneg)||n<1||n>4096||us===0||us>0xffffffff)return false;
  const key=seg+':'+start;
  if(w?.key!==key){finish();w={key,seg,start,n,draws,prep,dropped,extra,us:[]};}
  if(frame!==w.start+w.us.length||w.us.length>=n||n!==w.n||draws!==w.draws||prep!==w.prep||dropped!==w.dropped||extra!==w.extra){w.bad=true;return false;}
  w.us.push(us);return true;
 });
 finish();
 const result=Object.fromEntries(modes.map(k=>[k,bins[k].close()]));
 const activityHeader='buffered,windows_lost,writer_error,io_seen,cpu_seen,small_blocks,full_blocks,tail_reuse,tail_bytes,pso_candidates,pso_locks,pso_grouped_savings,pso_submit_us';
 let activite=null;
 traces.activite=await numericTrace(dir,'activite-c35.csv',activityHeader,row=>{
  if(activite||!row.slice(0,5).every(nonneg))return false;
  activite=Object.fromEntries(activityHeader.split(',').map((name,i)=>[name,row[i]===-1?null:row[i]]));
  return true;
 });
 mismatch.compteurs_orphelins=rows.size;
 const invalid=t=>!t.present||!!(t.tronque||t.refus||t.erreur||t.invalides);
 const imagesPartielles=!activite||invalid(traces.activite)||!!(activite.writer_error||activite.windows_lost||mismatch.recouvrement||
      mismatch.fenetres_incompletes||mismatch.intervalles_manquants||mismatch.segments_discontinus||invalid(traces.images));
 const compteursPartiels=invalid(traces.pc)||!!(mismatch.sans_compteurs||mismatch.compteurs_orphelins);
 const partiel=imagesPartielles||compteursPartiels;
 const sim=[],input=[];
 traces.reflex=await numericTrace(dir,'latence-c35.csv',refCols,r=>{
  const [wall,frame,start,pc,fromInput,simulation,commands,before]=r;
  if(![wall,frame,start,pc,simulation].every(nonneg)||![0,1].includes(fromInput)||!simulation||
     !start||(fromInput===1?!(commands>0&&commands===pc&&nonneg(before)&&[0,1].includes(simulation-commands-before)):
      !(commands===-1&&before===-1&&simulation===pc)))return false;
  const key=frame+':'+start;
  if(seen.has(key))return false;
  seen.add(key);sim.push(simulation);
  if(fromInput===1)input.push(commands);
  return true;
 });
 function latency(list){
  if(!list.length)return null;
  list.sort((a,b)=>a-b);
  return {n:list.length,p50_ms:to3(list[Math.ceil(list.length/2)-1]/1000),p95_ms:to3(list[Math.ceil(.95*list.length)-1]/1000)};
 }
 return {schema:1,traces,partiel,couverture:{imagesPartielles,compteursPartiels,reflexIncomplet:invalid(traces.reflex)||!input.length},activite,appariement,anomalies:mismatch,...result,simulation_fin_gpu:latency(sim),lecture_fin_gpu:latency(input)};
}
function pcText(perf){
 if(!perf?.jeu)return ' Pas assez de données en jeu pour estimer les FPS réels.';
 const fmt=n=>n.toFixed(1).replace('.',',');
 const dense=perf.dense,ref=perf.lecture_fin_gpu;
 return (perf.partiel?' Trace partielle. ':' ')+fmt(perf.jeu.fps_reels)+' FPS réels en jeu.'+(dense?' Forte charge graphique · '+fmt(dense.fps_reels)+' FPS réels'+(dense.bas_1_pct?' · 1 % bas à '+fmt(dense.bas_1_pct):'')+' · '+dense.gels_250_ms+' intervalle(s) ≥ 250 ms.':'')+
  (ref?' Commandes → fin GPU · médiane '+fmt(ref.p50_ms)+' ms.':'');
}
// Compare paired windows of similar graphics load. This is an observation,
// not proof of the same location, camera, effective F10 state or cache warmth.
function pairedDense(a,b){
 if(!a||!b||a.partiel!==false||b.partiel!==false||typeof a.depart!=='string'||typeof b.depart!=='string')return null;
 const split=x=>/^[XS]-(000000|111111)-[01]-[0-4]-[0-6]-[0-6]-(20|30|40|60)$/.test(x)&&x.length===19?x.split('-'):null;
 if((a.visuel??'v1')!==(b.visuel??'v1')||a.video!==b.video||a.modes!==b.modes||
   (a.video!==undefined&&!['dxgi-off-off','vkplus-off-off'].includes(a.video)))return null;
 const x=split(a.depart),y=split(b.depart);
 if(!x||!y||x[0]!==y[0]||x.slice(2).join()!==y.slice(2).join())return null;
 const ma=a.mode_pc??'fixed',mb=b.mode_pc??'fixed';
 const oldPair=ma==='fixed'&&mb==='fixed'&&x[1]!==y[1];
 const pair36=x[1]==='111111'&&y[1]==='111111'&&
   ((ma==='fixed'&&['auto','latency'].includes(mb))||(mb==='fixed'&&['auto','latency'].includes(ma)));
 if(!oldPair&&!pair36)return null;
 const [opt,ref]=(oldPair?x[1]==='111111':ma!=='fixed')?[a,b]:[b,a];
 const valid=v=>Array.isArray(v)&&v.length===8&&v.every(nonneg)&&v[0]>=30&&v[0]<=4096&&
   v[1]>=8000*v[0]&&v[1]<=1000000*v[0]&&v[2]>=3000000&&v[2]<=8000000&&v[3]<=1e10&&v.slice(4).every(n=>n>0&&n<=16384);
 const windows=o=>Array.isArray(o.appariement)&&o.appariement.length<=600?o.appariement.filter(valid).slice().sort((i,j)=>i[1]/i[0]-j[1]/j[0]):[];
 const p=windows(opt),t=windows(ref),use=new Set(),pairs=[];
 for(const test of p){
  let at=-1,delta=250;
  for(let i=0;i<t.length;i++){
   if(use.has(i))continue;
   const control=t[i],gap=Math.abs(test[1]/test[0]-control[1]/control[0]);
   if(gap>delta||(at!==-1&&gap===delta)||!control.slice(4).every((n,j)=>n===test[j+4]))continue;
   delta=gap;at=i;
  }
  if(at!==-1){use.add(at);pairs.push([test,t[at]]);}
 }
 if(pairs.length<8)return null;
 function stats(k){
  const sum=i=>pairs.reduce((s,pair)=>s+pair[k][i],0),n=sum(0);
  return {fps:to3(n*1e6/sum(2)),ms:to3(sum(2)/n/1000),prep_ms:to3(sum(3)/n/1000),dessins:to3(sum(1)/n)};
 }
 const pc=stats(0),temoin=stats(1);
 return {paires:pairs.length,profil:opt.mode_pc??"fixed",pc,temoin,delta_fps:to3(pc.fps-temoin.fps),delta_ms:to3(pc.ms-temoin.ms),
   pc_devant:pairs.filter(([v,u])=>v[0]*u[2]>u[0]*v[2]).length};
}
async function recentComparison(dir,report){
 if(!report?.pc?.appariement?.length||report.pc.partiel||report.resultat!=='terminé')return null;
 const root=path.dirname(dir);
 const list=await fs.promises.readdir(root,{withFileTypes:true});
 const files=[];
 for(const item of list){
  if(!item.isDirectory()||item.isSymbolicLink()||!/^(invite|hote)-[a-zA-Z0-9]{6}$/.test(item.name)||item.name===path.basename(dir))continue;
  const file=path.join(root,item.name,'bilan.json');
  try{
   const st=await fs.promises.lstat(file);
   if(st.isFile()&&!st.isSymbolicLink()&&st.size<=131072)files.push({file,at:st.mtimeMs});
  }catch{}
 }
 for(const hit of files.sort((a,b)=>b.at-a.at).slice(0,20)){
  try{
   const v=JSON.parse(await fs.promises.readFile(hit.file,'utf8'));
   if(v.version!=='1.9.42'||v.resultat!=='terminé'||v.role!==report.role||v.mode!==report.mode||v.internet!==report.internet||v.lancementDemande!==true)continue;
   const result=pairedDense(report.pc,v.pc);
   if(result)return {...result,autre_fin_utc:new Date(v.fin).toISOString()};
  }catch{}
 }
 return null;
}
module.exports={interpret,inspectLog,pcSummary,pcText,pairedDense,recentComparison};
