// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const readline=require('node:readline');
const keys=new Map([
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
      if(!line.includes('C22 duo'))continue;
      for(const [msg,k] of keys)if(line.includes(msg))result[k]++;
    }
    return result;
  }catch{return null;}
}
module.exports={interpret,inspectLog};
