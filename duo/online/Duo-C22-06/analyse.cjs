// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const readline=require('node:readline');
const keys=new Map([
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
  ['C22 duo: creation requested','creation_demandee'],
  ['C22 duo: first pose applied','premiere_pose_appliquee'],
  ['C22 duo: retirement requested','retrait_demande'],
  ['C22 duo: retirement confirmed','retrait_confirme'],
  ['C22 duo: identity or removal unresolved, no reuse','blocage']
]);
function interpret(raw){
  const out=Object.fromEntries([...keys.values()].map(k=>[k,0]));
  for(const line of raw)for(const [msg,k] of keys)if(line.includes(msg))out[k]++;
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
      for(const [msg,k] of keys)if(line.includes(msg))result[k]++;
    }
    return result;
  }catch{return null;}
}
module.exports={interpret,inspectLog};
