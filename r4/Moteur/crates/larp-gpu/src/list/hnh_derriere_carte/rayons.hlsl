// HNH, essais seulement : huit rayons par instance, vers le bas, deux par carreau (un par triangle).
// Le programme compilé est rangé à côté (rayons.dxil) ; pour le refaire :
//   dxc -T cs_6_5 -E main -O3 -Qstrip_debug -Qstrip_reflect -Fo rayons.dxil rayons.hlsl
cbuffer C : register(b0) { uint combien; uint tableau; uint sortie; uint carreaux; };
RaytracingAccelerationStructure scene : register(t0);
// La réserve des positions (`crate::rt`), que les programmes du jeu lisent aussi.
RWByteAddressBuffer places : register(u0);
RWByteAddressBuffer touches : register(u1);

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint par = 2u * carreaux;
    if (id.x >= combien * par) return;
    uint instance = id.x / par;
    uint reste = id.x % par;
    float dans = (reste & 1u) != 0u ? 0.55 : 0.2;
    RayDesc r;
    r.Origin = float3(16.0 * (instance % 16u) + (reste >> 1u) + dans, 2.0 * (instance / 16u) + dans, 32.0);
    r.Direction = float3(0.0, 0.0, -1.0);
    r.TMin = 0.0;
    r.TMax = 64.0;
    RayQuery<RAY_FLAG_FORCE_OPAQUE> q;
    q.TraceRayInline(scene, RAY_FLAG_NONE, 0xFF, r);
    while (q.Proceed()) {}
    uint4 vu = uint4(~0u, ~0u, 0u, 0u);
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT) {
        vu.x = q.CommittedInstanceIndex();
        vu.y = q.CommittedPrimitiveIndex();
        vu.z = asuint(q.CommittedRayT());
        uint copie = places.Load(tableau + 4u * vu.x);
        vu.w = 0xFFFFFFFFu;
        if (copie != 0xFFFFFFFFu) {
            // Le triangle touché, dans la copie de ses positions : la hauteur de ses trois sommets.
            uint geometries = places.Load(copie);
            uint premier = places.Load(copie + 4u + 4u * q.CommittedGeometryIndex());
            uint t = copie + 4u * (geometries + 2u) + 36u * (premier + vu.y);
            vu.w = asuint(asfloat(places.Load(t + 8u)) + asfloat(places.Load(t + 20u)) + asfloat(places.Load(t + 32u)));
        }
    }
    touches.Store4(sortie + 16u * id.x, vu);
}
