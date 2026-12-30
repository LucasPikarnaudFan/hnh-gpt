// Le banc de « 0 fois n'importe quoi = 0 » : la meme multiplication ecrite de sept facons (FORME), et deux programmes.
// VERIFIER : ce que la carte rend pour des couples de nombres, dont 0 fois l'infini, lu ou calcule sur place.
// Sinon : beaucoup de multiplications a la suite, pour le temps.
// (Le moteur laisse « fast » sur la division qui fait l'infini ; ici « precise » l'enleve aussi, sauf aux formes 0 et 3.)
RWByteAddressBuffer lus : register(u0);
RWByteAddressBuffer ecrits : register(u1);
cbuffer Reglage : register(b0) { uint combien; };

float produit(float a, float b) {
#if FORME == 0 // ordinaire, drapeau « fast » : ce que le moteur ecrit d'office
    return a * b;
#elif FORME == 1 // ordinaire, sans le drapeau
    precise float p = a * b;
    return p;
#elif FORME == 2 // LARP_HNH_ZERO_SUR, deux tests
    precise float p = a * b;
    precise bool nul = (a == 0.0) | (b == 0.0);
    return nul ? 0.0 : p;
#elif FORME == 3 // LARP_SHADER_OPT=32511 : les memes tests, mais le produit porte « fast »
    float p = a * b;
    return ((a == 0.0) | (b == 0.0)) ? 0.0 : p;
#elif FORME == 4 // LARP_HNH_ZERO_SUR, un seul test
    precise float p = a * b;
    precise bool nul = a == 0.0;
    return nul ? 0.0 : p;
#elif FORME == 5 // les facteurs remis a zero avant : des pilotes la reconnaissent et n'en font qu'une instruction
    precise float p = ((b == 0.0) ? 0.0 : a) * ((a == 0.0) ? 0.0 : b);
    return p;
#else // un seul facteur remis a zero avant
    precise float p = a * ((a == 0.0) ? 0.0 : b);
    return p;
#endif
}

#define RACINE "UAV(u0), UAV(u1), RootConstants(num32BitConstants=1, b0)"

#ifdef VERIFIER
// Par couple (a, b, c) : a x b ; a x 1/c ; a borne entre 0 et 1, fois la racine inverse de c.
[RootSignature(RACINE)]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float3 e = asfloat(lus.Load3(id.x * 16));
    float3 s = float3(produit(e.x, e.y), produit(e.x, 1.0 / e.z), produit(saturate(e.x), rsqrt(e.z)));
    ecrits.Store3(id.x * 16, asuint(s));
}
#else
// Huit suites par point. Le bit change entre deux multiplications empeche d'en grouper plusieurs.
[RootSignature(RACINE)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float4 k0 = asfloat(lus.Load4((id.x & 1023) * 32));
    float4 k1 = asfloat(lus.Load4((id.x & 1023) * 32 + 16));
    float4 x0 = k1, x1 = k0;
    [loop] for (uint i = 0; i < combien; i++) {
        x0 = float4(produit(x0.x, k0.x), produit(x0.y, k0.y), produit(x0.z, k0.z), produit(x0.w, k0.w));
        x1 = float4(produit(x1.x, k1.x), produit(x1.y, k1.y), produit(x1.z, k1.z), produit(x1.w, k1.w));
        x0 = asfloat(asuint(x0) ^ 1u);
        x1 = asfloat(asuint(x1) ^ 1u);
    }
    float4 s = x0 + x1;
    if (s.x + s.y + s.z + s.w == 12345.0) ecrits.Store4((id.x & 1023) * 16, asuint(s));
}
#endif
