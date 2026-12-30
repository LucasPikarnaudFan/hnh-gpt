// Banc des lectures du traducteur (hnh_lectures_banc.rs) : la meme lecture ecrite de plusieurs facons (FORME).
// 0 a 2 : les trois mots d'un element de douze octets. 3 et 4 : huit rangees de constantes. 5 et 6 : quatre tampons.
// VERIFIER : ce que chaque facon rend, mot par mot, pour les index du tampon `brutes`.
ByteAddressBuffer vue : register(t0);     // une vue bornee, comme celles des tables du jeu
ByteAddressBuffer vue1 : register(t1);
ByteAddressBuffer vue2 : register(t2);
ByteAddressBuffer vue3 : register(t3);
ByteAddressBuffer brutes : register(t4);  // a la racine, sans borne : t128 et la suite chez nous
ByteAddressBuffer table : register(t5);   // a la racine : t252 chez nous
RWByteAddressBuffer ecrits : register(u0);
cbuffer Constantes : register(b0) { float4 rangees[64]; };
cbuffer Reglage : register(b1) { uint combien; uint masque; uint decal; uint pas; };

#define RACINE "RootFlags(CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED), CBV(b0), SRV(t4), SRV(t5), DescriptorTable(SRV(t0, numDescriptors = 4)), UAV(u0), RootConstants(num32BitConstants = 4, b1)"
#define BORNE 0x7fffffc0u

// L'adresse d'une lecture comme le traducteur l'ecrit : bornee, plus le decalage de la vue.
uint borner(uint a) { uint s = (decal >> 28) & 12; return min(a, BORNE - s) + s; }

uint3 element(uint i) {
    uint a = i * 12;
#if FORME == 0 // aujourd'hui : un mot a la fois, chacun sa borne
    return uint3(vue.Load(borner(a)), vue.Load(borner(a + 4)), vue.Load(borner(a + 8)));
#elif FORME == 1 // LARP_HNH_LECTURES_JOINTES
    return vue.Load3(borner(a));
#else // un mot a la fois, sans borne : ce que le compilateur de la carte sait reunir seul
    uint s = (decal >> 28) & 12;
    return uint3(vue.Load(a + s), vue.Load(a + 4 + s), vue.Load(a + 8 + s));
#endif
}

#ifdef VERIFIER
[RootSignature(RACINE)]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    ecrits.Store4(id.x * 16, uint4(element(brutes.Load(id.x * 4)), 1));
}
#elif FORME <= 2
[RootSignature(RACINE)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float3 s = 0;
    [loop] for (uint k = 0; k < combien; k++) s += asfloat(element((id.x * pas + k * 61) & masque));
    if (s.x + s.y + s.z == 12345.0) ecrits.Store3((id.x & 1023) * 16, asuint(s));
}
#else
float4 rangee(uint r) {
#if FORME == 3 // aujourd'hui : des constantes de structure lues en brut
    return asfloat(brutes.Load4(r * 16 + ((decal >> 4) & 12)));
#else // les memes en tampon de constantes
    return rangees[r];
#endif
}
#if FORME == 5 // aujourd'hui : le mot de t252, son drapeau, le tas
uint par_la_table(uint entree, uint a) {
    uint mot = table.Load((((decal >> 5) & 0xffff) << 2) + entree);
    bool dans_le_tas = (int)mot < 0;
    ByteAddressBuffer b = ResourceDescriptorHeap[dans_le_tas ? 1 : (mot & 268435455)];
    uint s = dans_le_tas ? mot << 4 : (mot >> 26) & 12;
    return b.Load(min(max(a, a + s), BORNE));
}
#endif
[RootSignature(RACINE)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float x = (id.x & 15) + 1;
#if FORME <= 4
    float4 s = rangee(1) * x + rangee(5);
    s = s * rangee(9) + rangee(14);
    s = s * rangee(22) + rangee(31);
    s = s * rangee(40) + rangee(55);
#else
    uint a = (id.x & masque) * 16;
#if FORME == 5
    float4 s = asfloat(uint4(par_la_table(20, a), par_la_table(40, a), par_la_table(64, a), par_la_table(88, a)));
#else
    float4 s = asfloat(uint4(vue.Load(borner(a)), vue1.Load(borner(a)), vue2.Load(borner(a)), vue3.Load(borner(a))));
#endif
#endif
    if (s.x + s.y + s.z + s.w == 12345.0) ecrits.Store4((id.x & 1023) * 16, asuint(s));
}
#endif
