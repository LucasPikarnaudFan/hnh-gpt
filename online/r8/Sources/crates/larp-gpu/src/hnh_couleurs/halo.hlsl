// HNH : la petite image des voisins, pour shader.hlsl (VOISINS = 1). Un point pour 8 x 8 de la scene, puis pour 16, 32, 64 et 128 :
// l'eclat des lampes (rvb) et la clarte moyenne (a), etales de plus en plus large, puis reunis en remontant. Autour d'une lampe la
// lumiere tombe ainsi comme dans un objectif : vive tout pres, tres faible et large au loin.
#define RS "RootConstants(num32BitConstants = 8, b0), DescriptorTable(SRV(t0)), DescriptorTable(SRV(t1)), DescriptorTable(UAV(u0)), " \
    "StaticSampler(s0, filter = FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU = TEXTURE_ADDRESS_CLAMP, addressV = TEXTURE_ADDRESS_CLAMP)"

cbuffer Etage : register(b0) {
    float2 lue;        // 1 / la taille de l'image lue (t0 ; en remontant : t1, la plus petite)
    float2 ecrite;     // 1 / la taille de l'image ecrite
    float part_eclat;  // en remontant : la part de l'etage du dessous, pour l'eclat et pour la clarte ; sol mouille : ce qu'il renvoie
    float part_clarte;
    float limite;      // en descendant : une grande surface claire (le ciel) n'est pas une lampe
    float seuil;       // la lumiere a partir de laquelle un point eclaire ses voisins
};

Texture2D<float4> source : register(t0);
Texture2D<float4> dessous : register(t1);
RWTexture2D<float4> etage : register(u0);
SamplerState lisse : register(s0);

// La meme que celle de shader.hlsl, exacte : le relief compare a cette clarte un point de la scene.
float3 vers_lumiere(float3 e) {
    return e <= 0.04045 ? e / 12.92 : pow(abs(e + 0.055) / 1.055, 2.4);
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void reduire(uint3 id : SV_DispatchThreadID) {
    float3 eclat = 0.0;
    float clarte = 0.0;
    [unroll] for (uint y = 0; y < 4; y++) {
        [unroll] for (uint x = 0; x < 4; x++) {
            // Quatre points de la scene par lecture.
            float3 e = source.SampleLevel(lisse, (float2(id.xy) * 8.0 + float2(x, y) * 2.0 + 1.0) * lue, 0).rgb;
            float3 l = vers_lumiere(e);
            float fort = max(l.r, max(l.g, l.b));
            clarte += pow(abs(fort), 1.0 / 3.0);
            // La courbe du jeu a tasse les lampes pres du blanc : elles y valent bien plus que ce blanc.
            float k = saturate((fort - seuil) / (1.0 - seuil));
            k *= k;
            // Et presque blanches : leur vraie couleur est bien plus franche que celle qui en reste, d'autant plus que le point
            // est pres du blanc. Un jaune d'ecran est en vrai un orange (une lampe de rue, une fenetre) : un peu moins de vert.
            float3 t = l / max(fort, 1e-4);
            float3 t2 = t * t;
            t = lerp(t2, t2 * t2 * t2, min(t.r, min(t.g, t.b)));
            t.g *= 1.0 - 0.5 * t.r * (1.0 - t.b);
            eclat += t * k * (1.0 + 5.0 * k);
        }
    }
    etage[id.xy] = float4(eclat, clarte) / 16.0;
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void descendre(uint3 id : SV_DispatchThreadID) {
    float2 ou = (float2(id.xy) + 0.5) * ecrite;
    float2 d = lue;
    float4 s = 4.0 * source.SampleLevel(lisse, ou, 0);
    s += source.SampleLevel(lisse, ou - d, 0) + source.SampleLevel(lisse, ou + d, 0);
    s += source.SampleLevel(lisse, ou + float2(d.x, -d.y), 0) + source.SampleLevel(lisse, ou + float2(-d.x, d.y), 0);
    s /= 8.0;
    s.rgb /= 1.0 + limite * max(s.r, max(s.g, s.b));
    etage[id.xy] = s;
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void remonter(uint3 id : SV_DispatchThreadID) {
    float2 ou = (float2(id.xy) + 0.5) * ecrite;
    float2 d = 0.5 * lue;
    float4 s = dessous.SampleLevel(lisse, ou + float2(-2.0 * d.x, 0.0), 0) + dessous.SampleLevel(lisse, ou + float2(2.0 * d.x, 0.0), 0)
        + dessous.SampleLevel(lisse, ou + float2(0.0, -2.0 * d.y), 0) + dessous.SampleLevel(lisse, ou + float2(0.0, 2.0 * d.y), 0);
    s += 2.0 * (dessous.SampleLevel(lisse, ou - d, 0) + dessous.SampleLevel(lisse, ou + d, 0)
        + dessous.SampleLevel(lisse, ou + float2(d.x, -d.y), 0) + dessous.SampleLevel(lisse, ou + float2(-d.x, d.y), 0));
    s /= 12.0;
    float4 ici = source.Load(int3(id.xy, 0));
    etage[id.xy] = float4(lerp(ici.rgb, s.rgb, part_eclat), lerp(ici.a, s.a, part_clarte));
}

// Un sol mouille renvoie les lampes en longueur : leur eclat, etire vers le bas. Rien dans la moitie haute de l'image, ou il n'y a
// presque jamais de sol. La clarte ne change pas. L'ambiance de la pluie et de l'orage seulement (ambiance.rs).
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void mouiller(uint3 id : SV_DispatchThreadID) {
    float2 ou = (float2(id.xy) + 0.5) * ecrite;
    float4 ici = source.Load(int3(id.xy, 0));
    float3 s = 0.0;
    // Jusqu'a un quart de la hauteur de l'image, de plus en plus faible : le meme dessin a toutes les tailles, sans trou entre deux
    // lectures et sans fin nette.
    [loop] for (uint k = 0; k < 24; k++) {
        float loin = (k + 0.5) / 24.0;
        float p = 1.0 - loin;
        s += p * p * p * source.SampleLevel(lisse, ou - float2(0.0, 0.25 * loin), 0).rgb;
    }
    s /= 1.0 + max(s.r, max(s.g, s.b));
    etage[id.xy] = float4(ici.rgb + part_eclat * smoothstep(0.52, 0.80, ou.y) * s, ici.a);
}
