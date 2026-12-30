// HNH : les couleurs de la scene (hnh_couleurs.rs dit pourquoi et quand). Le meme calcul est refait au processeur, point par
// point, par `regle::etalonner` : les essais comparent les deux. Un changement ici se fait la-bas aussi.
//
// Trois programmes en sortent. Sans rien : les styles d'origine (Naturel, Vif, Cinema), une lecture par point. VOISINS = 1 : les
// memes, avec l'eclat des lampes pris dans la petite image de halo.hlsl. REALISTE = 1 en plus : le style Realiste.
// Et deux de plus avec AMBIANCE = 1 (VOISINS aussi) : ces deux derniers, puis l'ambiance du temps qu'il fait (ambiance.rs).
#ifndef VOISINS
#define VOISINS 0
#endif
#ifndef REALISTE
#define REALISTE 0
#endif
#ifndef AMBIANCE
#define AMBIANCE 0
#endif

#if AMBIANCE
#define RS "RootConstants(num32BitConstants = 44, b0), DescriptorTable(SRV(t0), UAV(u0, numDescriptors = 2), SRV(t1, numDescriptors = 2)), " \
    "StaticSampler(s0, filter = FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU = TEXTURE_ADDRESS_CLAMP, addressV = TEXTURE_ADDRESS_CLAMP)"
#elif VOISINS
#define RS "RootConstants(num32BitConstants = 28, b0), DescriptorTable(SRV(t0), UAV(u0, numDescriptors = 2), SRV(t1, numDescriptors = 2)), " \
    "StaticSampler(s0, filter = FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU = TEXTURE_ADDRESS_CLAMP, addressV = TEXTURE_ADDRESS_CLAMP)"
#else
#define RS "RootConstants(num32BitConstants = 16, b0), DescriptorTable(SRV(t0), UAV(u0, numDescriptors = 2))"
#endif

cbuffer Reglage : register(b0) {
    uint2 taille;     // l'image, en points
    uint image;       // son numero : le bruit change a chaque image, la mesure en lit un quart
    float bruit;      // un pas de la sortie (1/255 en 8 bits)
    float voile;      // ce qu'on retire au plus d'un point clair, en lumiere
    float voile_inv;  // 1 / le voile mesure (0 : pas de voile)
    float contraste;
    float pivot;      // la clarte qui ne bouge pas
    float clairs;
    float ternes;
    float vifs;
    float blancs;
    float froid;
    float chaud;
    float bruit_poids; // 1 / (2 pas) : le bruit s'eteint au noir et au blanc
    float libre;
#if VOISINS
    float2 petite_inv; // 1 / la taille de la petite image
    float halo;        // la lumiere que les lampes repandent autour d'elles
    float relief;      // le contraste des matieres, sans toucher aux bords
    float nuit;        // les tons bas et moyens descendent quand la scene est sombre
    float corps;       // les tons clairs tenus un peu sous le blanc : le ciel et les nuages gardent leurs nuances
    float densite;     // une couleur forte est plus dense, pas plus claire
    float retenue;     // une couleur tres vive est ramenee en douceur
    float eteint;      // la nuit, les ombres perdent un peu de couleur
    float3 libres;
#endif
#if AMBIANCE
    // Des ecarts : tout a zero, l'image ne change pas.
    float a_contraste; // la pente autour de a_pivot ; sous zero, une lumiere douce
    float a_pivot;
    float a_bas;       // les tons bas, plus clairs ou plus sombres
    float a_couleur;   // les couleurs, plus fortes ou plus ternes
    float3 a_ombres;   // la couleur de la lumiere dans les ombres...
    float a_trainee;   // lu par `mouiller` de halo.hlsl seulement
    float3 a_lumieres; // ... et la ou il fait clair
    float a_libre;
    float3 a_air;      // la lumiere que l'air ajoute devant le decor
    float a_libre2;
#endif
};

Texture2D<float4> scene : register(t0);
RWTexture2D<float4> sortie : register(u0);
// 64 cases du canal le plus fort, puis 64 du plus faible. Jamais remises a zero : le processeur fait les differences.
RWByteAddressBuffer comptes : register(u1);
#if VOISINS
Texture2D<float4> petite : register(t1);
Texture2D<float4> carres : register(t2); // sa premiere marche : un point pour 8 x 8, rien d'etale
SamplerState lisse : register(s0);
#endif

static const float TIERS = 1.0 / 3.0;

float3 vers_lumiere(float3 e) {
    return e <= 0.04045 ? e / 12.92 : pow(abs(e + 0.055) / 1.055, 2.4);
}

float3 vers_ecran(float3 l) {
    return l <= 0.0031308 ? l * 12.92 : 1.055 * pow(abs(l), 1.0 / 2.4) - 0.055;
}

// Rend une lumiere, entre 0 et 1. `autour` : la clarte moyenne des voisins (le style Realiste seulement).
float3 etalonner(float3 e, float autour) {
    float3 l = vers_lumiere(e);
#if REALISTE
    float ecart = pow(abs(max(l.r, max(l.g, l.b))), TIERS) - autour;
#endif

    // Le voile : une part de la lumiere la plus faible du point, tant qu'elle ne depasse pas le voile mesure sur l'image.
    // Le noir reste noir, le blanc reste blanc.
    float bas = min(l.r, min(l.g, l.b));
    l -= voile * (1.0 - exp(-bas * voile_inv)) * (1.0 - l);

    // Le contraste, calcule sur le canal le plus fort et applique aux trois : la teinte et la saturation ne bougent pas, et
    // rien ne depasse le blanc.
    float m = pow(abs(max(l.r, max(l.g, l.b))), TIERS);
#if REALISTE
    // Un petit ecart avec les voisins est une matiere : il grandit. Un grand est un bord : il ne bouge pas, donc pas de halo.
    float r = 1.0 + (1.0 - m) * (contraste * (m - pivot) + relief * ecart * exp(-60.0 * ecart * ecart)
        - nuit * (1.0 - m) - corps * m * m);
#else
    float r = 1.0 + (1.0 - m) * (contraste * (m - pivot) + clairs * m * m);
#endif
    l *= r * r * r;

    // Les couleurs, dans Oklab : L la clarte telle que l'oeil la voit, ab la couleur.
    float3 o = pow(abs(float3(
        dot(l, float3(0.4122214708, 0.5363325363, 0.0514459929)),
        dot(l, float3(0.2119034982, 0.6806995451, 0.1073969566)),
        dot(l, float3(0.0883024619, 0.2817188376, 0.6299787005)))), TIERS);
    float L = dot(o, float3(0.2104542553, 0.7936177850, -0.0040720468));
    float2 ab = float2(
        dot(o, float3(1.9779984951, -2.4285922050, 0.4505937099)),
        dot(o, float3(0.0259040371, 0.7827717662, -0.8086757660)));
    float c = length(ab) + 1e-6;
    float2 sens = ab / c;
    // La peau, claire ou foncee : un orange peu sature (50 degres). On n'y touche presque pas.
    float peau = smoothstep(0.70, 0.92, dot(sens, float2(0.6427876097, 0.7660444431)))
        * smoothstep(0.02, 0.045, c) * (1.0 - smoothstep(0.15, 0.21, c));
    float terne = smoothstep(0.004, 0.03, c) * (1.0 - smoothstep(0.10, 0.22, c));
    // Le blanc un peu jaune (85 degres), clair et presque gris.
    float jaune = smoothstep(0.55, 0.95, dot(sens, float2(0.0871557427, 0.9961946981)))
        * smoothstep(0.68, 0.85, L) * (1.0 - smoothstep(0.03, 0.06, c));
#if REALISTE
    float vive = c * (1.0 + ternes * terne * (1.0 - 0.85 * peau)) * (1.0 - blancs * jaune)
        * (1.0 - eteint * (1.0 - smoothstep(0.15, 0.50, L)));
    // Une couleur tres vive est ramenee, d'autant plus qu'elle l'est : elle garde ses nuances au lieu de saturer.
    float trop = max(vive - 0.13, 0.0);
    vive -= trop - trop / (1.0 + 6.0 * retenue * trop);
    ab = sens * vive;
    L *= 1.0 - densite * smoothstep(0.05, 0.22, vive) * (1.0 - peau);
#else
    ab *= (1.0 + (ternes * terne + vifs) * (1.0 - 0.85 * peau)) * (1.0 - blancs * jaune);
#endif
    float milieu = 4.0 * L * (1.0 - L);
    ab += milieu * (1.0 - smoothstep(0.15, 0.60, L)) * froid * float2(-0.60, -0.80)
        + milieu * smoothstep(0.45, 0.80, L) * chaud * float2(0.30, 0.95);
    o = float3(
        L + dot(ab, float2(0.3963377774, 0.2158037573)),
        L + dot(ab, float2(-0.1055613458, -0.0638541728)),
        L + dot(ab, float2(-0.0894841775, -1.2914855480)));
    o = o * o * o;
    l = float3(
        dot(o, float3(4.0767416621, -3.3077115913, 0.2309699292)),
        dot(o, float3(-1.2684380046, 2.6097574011, -0.3413193965)),
        dot(o, float3(-0.0041960863, -0.7034186147, 1.7076147010)));

    // Ce qui sortirait de l'ecran revient vers le gris de meme clarte, juste ce qu'il faut.
    float gris = saturate(L);
    gris = gris * gris * gris;
    float haut = max(l.r, max(l.g, l.b));
    bas = min(l.r, min(l.g, l.b));
    float part = min(haut > 1.0 ? (1.0 - gris) / (haut - gris) : 1.0, bas < 0.0 ? gris / (gris - bas) : 1.0);
    return saturate(gris + part * (l - gris));
}

#if AMBIANCE
// L'ambiance du temps qu'il fait, sur une lumiere entre 0 et 1 : le contraste, la force des couleurs, puis la couleur de la
// lumiere elle-meme (une multiplication, comme un vrai ciel change ce qu'il eclaire). Le noir reste noir, le blanc reste blanc.
float3 ambiance(float3 l) {
    float m = pow(abs(max(l.r, max(l.g, l.b))), TIERS);
    float r = 1.0 + (1.0 - m) * (a_contraste * (m - a_pivot) + a_bas * (1.0 - m));
    l *= r * r * r;
    m *= r;
    float garde = m * m * m;
    garde = 1.0 - garde * garde;
    l = max(l + garde * a_couleur * (l - dot(l, float3(0.2126, 0.7152, 0.0722))), 0.0);
    return saturate(l * (1.0 + garde * lerp(a_ombres, a_lumieres, smoothstep(0.35, 0.75, m))));
}
#endif

#if VOISINS
// Les voisins du point `p` (en points de la petite image) : l'eclat des lampes, et la clarte moyenne. Une courbe B en quatre
// lectures : une seule laisserait voir des losanges autour des petites lampes.
float4 voisins(float2 p) {
    float2 i = floor(p - 0.5);
    float2 f = p - 0.5 - i;
    float2 f2 = f * f, f3 = f2 * f;
    float2 w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    float2 w3 = f3 / 6.0;
    float2 g0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0 + w1;
    float2 g1 = 1.0 - g0;
    float2 a = (i - 0.5 + w1 / g0) * petite_inv;
    float2 b = (i + 1.5 + w3 / g1) * petite_inv;
    return g0.y * (g0.x * petite.SampleLevel(lisse, a, 0) + g1.x * petite.SampleLevel(lisse, float2(b.x, a.y), 0))
        + g1.y * (g0.x * petite.SampleLevel(lisse, float2(a.x, b.y), 0) + g1.x * petite.SampleLevel(lisse, b, 0));
}

// Un point noir est-il dans une bande noire de cinematique ? Oui si la rangee de carres d'apres, vers le bord de l'image, est noire
// d'un cote a l'autre. L'eclat n'entre pas dans ces bandes.
bool dans_une_bande(uint y) {
    uint2 n = (taille + 7) / 8;
    uint rangee = min(y / 8, n.y - 1);
    rangee = 2 * y < taille.y ? max(rangee, 1) - 1 : min(rangee + 1, n.y - 1);
    float fort = 0.0;
    [loop] for (uint k = 0; k < 32 && fort == 0.0; k++) fort = carres.Load(int3((2 * k + 1) * n.x / 64, rangee, 0)).a;
    return fort == 0.0;
}
#endif

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID, uint3 groupe : SV_GroupID, uint rang : SV_GroupIndex) {
    if (any(id.xy >= taille)) return;
    float4 lu = scene.Load(int3(id.xy, 0));
    float3 e = saturate(lu.rgb);

    // La mesure : un point par carre de 8, un carre sur quatre a chaque image. Le noir pur (les bandes) ne compte pas.
    if (rang == 36 && ((groupe.x & 1) | (groupe.y & 1) << 1) == (image & 3)) {
        uint fort = (uint)(max(e.r, max(e.g, e.b)) * 255.0 + 0.5);
        uint faible = (uint)(min(e.r, min(e.g, e.b)) * 255.0 + 0.5);
        if (fort != 0) {
            comptes.InterlockedAdd(4 * min(fort >> 2, 63), 1);
            comptes.InterlockedAdd(256 + 4 * min(faible, 63), 1);
        }
    }

#if VOISINS
    float4 v = voisins((float2(id.xy) + 0.5) * 0.125);
    float3 l = etalonner(e, v.a);
    // L'eclat s'ajoute comme de la lumiere, sans jamais depasser le blanc.
    float3 g = halo * v.rgb;
#if AMBIANCE
    l = ambiance(l);
    // L'air brille d'autant plus que ce qui est autour est clair : une nuit n'est pas voilee.
    g += a_air * v.a * v.a * v.a;
#endif
    [branch] if (!any(e) && dans_une_bande(id.y)) g = 0.0;
    g /= 1.0 + max(g.r, max(g.g, g.b));
    float3 s = vers_ecran(l + g * (1.0 - l));
#else
    float3 s = vers_ecran(etalonner(e, 0.0));
#endif

    // Un bruit d'un pas au plus, le meme pour les trois canaux (un gris reste un gris), contre les bandes dans le ciel.
    float2 ou = float2(id.xy) + 5.588238 * float(image & 63);
    float n = 2.0 * frac(52.9829189 * frac(dot(ou, float2(0.06711056, 0.00583715)))) - 1.0;
    n = n < 0.0 ? sqrt(1.0 + n) - 1.0 : 1.0 - sqrt(1.0 - n);
#if VOISINS && !REALISTE
    // Les lampes seules : ou rien n'a change, pas de bruit non plus.
    float3 change = abs(s - e);
    n *= saturate(2.0 * bruit_poids * max(change.r, max(change.g, change.b)));
#endif
    s += n * bruit * saturate(min(s, 1.0 - s) * bruit_poids);

    sortie[id.xy] = float4(s, lu.a);
}
