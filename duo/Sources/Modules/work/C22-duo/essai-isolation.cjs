// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
// Prepare only the two disposable test directories. No executable is started.
const path=require('node:path');
const fs=require('node:fs');
const {fresh}=require('./snapshots.cjs');
const {prepare,support,plugin}=require('./hote-local.cjs');
const {plain}=require('./controle.cjs');
const assert=require('node:assert/strict');
async function dry(){
  const home=path.join(__dirname,'sessions'),paths=new Set();
  for(const slot of [0,1]){
    const ctx={...fresh(slot,home),mode:'partie'};
    const root=fs.realpathSync.native(home);
    assert.equal(path.dirname(ctx.dir),root);
    assert(!paths.has(ctx.dir));paths.add(ctx.dir);
    const env=await prepare(ctx);
    assert.equal(env.C22_DUO_LOCAL,String(slot));
    assert.equal(env.C22_DUO_INSTANCE,String(ctx.instance));
    assert.equal(env.VICTORY_SCRIPTHOOK_DIR,path.join(ctx.dir,'runtime'));
    assert.equal(env.LARP_DATA_DIR,path.join(ctx.dir,'data'));
    assert.equal(env.LARP_CACHE_DIR,path.join(ctx.dir,'cache'));
    assert.deepEqual(fs.readdirSync(env.LARP_DATA_DIR),[]);
    assert.deepEqual(fs.readdirSync(env.LARP_CACHE_DIR),[]);
    assert.deepEqual(fs.readdirSync(path.join(ctx.dir,'runtime/shvi/plugins')),['C22Duo.asi']);
    for(const dir of ['','runtime','runtime/shvi','runtime/shvi/natives','runtime/shvi/plugins','cache','data']){
      const p=plain(path.join(ctx.dir,dir),true);
      assert.equal(fs.realpathSync.native(p),p);
    }
    for(const f of [...support,plugin])fs.unlinkSync(plain(path.join(ctx.dir,f)));
    for(const d of ['runtime/shvi/plugins','runtime/shvi/natives','runtime/shvi','runtime','cache','data',''])fs.rmdirSync(plain(path.join(ctx.dir,d),true));
  }
  console.log('Deux profils isolés préparés, vérifiés et retirés. Aucun lancement, aucun accès aux sauvegardes.');
}
process.exitCode=1;dry().then(()=>{process.exitCode=0;},()=>console.error('Échec du contrôle des profils.'));
