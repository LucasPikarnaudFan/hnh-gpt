// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const assert=require('node:assert/strict');
for(const dir of ['online/Duo-C22-43r3',...(process.argv[2]?[process.argv[2]]:[])]){
const {pcPolicy}=require(require('node:path').resolve(__dirname,'../../duo',dir,'hote-local.cjs'));
for(const serie of ['S','X']){
  const policy=(route,up='1')=>{
    process.env.HNH_DUO_VIDEO=route;
    return pcPolicy(serie,serie+'-111111-1-'+up+'-1-3-60').settings;
  };
  for(const n of ['3x','4x']){
    for(const up of ['1','2']){
      const settings=policy('dxgi-hnh-'+n,up);
      assert.equal(settings.frame_generator,'hnh');
      assert.equal(settings.frame_generation,n);
      assert.equal(settings.upscaler,up==='1'?'dlss':'fsr');
    }
    assert.throws(()=>policy('vkplus-hnh-'+n));
    assert.throws(()=>policy('dxgi-hnh-'+n,'4'));
  }
  assert.throws(()=>policy('dxgi-hnh-5x'));
  assert.equal(policy('dxgi-dlss-2x').frame_generator,'dlss');
  assert.equal(policy('vkplus-fsr-2x').frame_generator,'fsr');
}
console.log('Duo X/S, HNH 3x et 4x, DLSS/FSR, refus Vulkan et limites OK.');
}
