// SPDX-License-Identifier: GPL-3.0-or-later
// HNH FG. Each dispatch evaluates one instant between two real, HUD-free frames.
// Motion in the title's reconstruction pass goes from current to previous.
Texture2D<float4> before : register(t0);
Texture2D<float4> after : register(t1);
Texture2D<float2> vectors : register(t2);
Texture2D<float> depthNow : register(t3);
Texture2D<float> depthOld : register(t4);
RWTexture2D<float4> result : register(u0);

cbuffer Parameters : register(b0) {
    uint2 size;
    uint2 motionSize;
    uint2 renderSize;
    float2 motionScale;
    float2 jitterDelta;
    uint reversedZ;
    float time;
};

int2 pixel(float2 uv, uint2 dims) {
    return clamp(int2(uv*dims), int2(0,0), int2(dims)-1);
}

float2 flow(float2 uv) {
    float2 d = vectors.Load(int3(pixel(uv,motionSize),0))*motionScale - jitterDelta;
    return all(abs(d)<0.48) ? d : 0;
}

float zNow(float2 uv) {
    float d = depthNow.Load(int3(pixel(uv,renderSize),0));
    return reversedZ ? 1-d : d;
}

// Explicit bilinear loads also work on typed formats without filtering support.
float4 readColor(Texture2D<float4> image, float2 uv) {
    float2 q = clamp(uv*size-0.5, 0.0, float2(size)-1);
    int2 p = int2(q);
    int2 r = min(p+1,int2(size)-1);
    float2 w = frac(q);
    float4 a = lerp(image.Load(int3(p,0)),image.Load(int3(r.x,p.y,0)),w.x);
    float4 b = lerp(image.Load(int3(p.x,r.y,0)),image.Load(int3(r,0)),w.x);
    return lerp(a,b,w.y);
}

[numthreads(8,8,1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=size)) return;
    float2 uv = (float2(id.xy)+0.5)/size;
    float back = 1-time;
    // Invert the backward motion field at the requested time. A second
    // candidate lets a moving foreground cross a stationary pixel.
    float2 v0 = flow(uv);
    float2 p = uv-back*v0;
    float2 v1 = flow(p);
    float2 q = uv-back*v1;
    float2 v2 = flow(q);
    float e0 = length((v0-v1)*size)*back;
    float e1 = length((v1-v2)*size)*back;
    bool useQ = e1+0.25<e0 || (e1<1.0 && zNow(q)<zNow(p));
    float2 end = useQ ? q : p;
    float2 begin = end+(useQ ? v1 : v0);
    float residual = useQ ? e1 : e0;
    bool inOld = all(begin>=0) && all(begin<1);
    bool inNew = all(end>=0) && all(end<1);
    if (!inNew || !inOld || residual>2.0) {
        result[id.xy] = time<0.5 ? before.Load(int3(id.xy,0)) : after.Load(int3(id.xy,0));
        return;
    }
    float4 a = readColor(before,begin);
    float4 b = readColor(after,end);
    float oldZ = depthOld.Load(int3(pixel(begin,renderSize),0));
    if (reversedZ) oldZ = 1-oldZ;
    float newZ = zNow(end);
    // Reject history on disocclusions. Compare relative distances from the
    // far plane, so the test retains sensitivity at reversed-Z precision.
    float disparity = abs(oldZ-newZ)/max(1e-5,1-min(oldZ,newZ));
    float disagreement = max(abs(a.r-b.r),max(abs(a.g-b.g),abs(a.b-b.b)));
    float reject = saturate((disparity-0.08)*4 + max(0.0,residual-0.5)*0.7);
    reject = max(reject,saturate((disagreement-0.30)*3));
    float weight = lerp(time,(float)(time>=0.5),reject);
    result[id.xy] = lerp(a,b,weight);
}
