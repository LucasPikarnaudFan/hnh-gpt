// HNH (`LARP_HNH_NETTETE`, hnh_nettete.rs) : relever le détail fin sans liseré, et laisser en paix ce qui est déjà net.
//
// Un point est comparé à ses quatre voisins (et, si l'image doit encore être réduite, aux quatre d'après). L'écart est relevé, puis :
// - il est tenu entre ses voisins ; seul un vrai sommet ou un vrai creux (ses deux voisins opposés du même côté) les dépasse un peu,
//   à la mesure de son plus petit flanc. À côté d'un contour l'un des deux flancs est nul : pas de liseré, à aucune force ;
// - trop peu de contraste (ciel, aplat, grain ; peau, un peu plus tôt) : rien ;
// - déjà beaucoup de contraste (contour, reflet qui scintille, dents du relief des sols) : le bord se redresse un peu, le sommet
//   et le creux ne bougent plus.
// La couleur garde sa teinte : seule la clarté change.
//
// Posés devant ce texte par hnh_nettete.rs :
// - LUMIERE : 1, l'image sort du DLSS, en lumière ; 0, elle est à la taille de l'écran, telle qu'il la montrera ;
// - DESSIN : 1, un dessin (la chaîne d'images ne s'écrit pas autrement) ; 0, un calcul.

#define TABLE "RootConstants(num32BitConstants = 8, b0), DescriptorTable(SRV(t0, numDescriptors = 2), UAV(u0))"
#define TABLE_DU_DESSIN "RootConstants(num32BitConstants = 8, b0), DescriptorTable(SRV(t0, numDescriptors = 2), visibility = SHADER_VISIBILITY_PIXEL)"

cbuffer Reglage : register(b0) {
    int2 taille;
    float force;   // de 0 à 1, celle de F10
    float libre;
    float2 vers;   // d'un point de l'image à son vecteur de mouvement
    float2 points; // d'un vecteur à des points de l'image
};
Texture2D<float4> image : register(t0);
Texture2D<float2> vecteurs : register(t1);

static const float3 POIDS = float3(0.25, 0.60, 0.15);
static const float GAIN = 1.0;     // à force 1
static const float SOL = 0.06;     // sous cette clarté, un écart ne compte presque plus
static const float SEUIL = 0.012;  // en dessous, rien ; au double, tout
static const float SEUIL_PEAU = 0.04;
static const float DOUX = 0.12;    // contraste jusqu'où le renfort est entier
static const float DUR = 0.32;     // contraste à partir duquel l'image est déjà nette
static const float RESTE = 0.4;    // ce qui reste du renfort sur un bord déjà net
static const float MARGE = 0.4;    // la part de son plus petit flanc dont un sommet peut dépasser
static const float LOIN = 0.5;     // avant une réduction : la part des voisins à deux points

// Une valeur cassée ne passe pas aux voisins : `max` rend l'autre nombre quand l'un n'en est pas un.
float3 saine(float3 c) {
    return min(max(c, 0.0), 65000.0);
}

float3 lire(int2 p) {
    return saine(image.Load(int3(clamp(p, int2(0, 0), taille - 1), 0)).rgb);
}

// x : la clarté d'un point, entre 0 et 1, avec le même pas pour l'œil dans le sombre et dans le clair ; y : son canal le plus fort.
float2 clarte(float3 c) {
#if LUMIERE
    float m = max(c.r, max(c.g, c.b));
    return float2(dot(c, POIDS) * rsqrt(max(m * (1.0 + m), 1e-12)), m);
#else
    return float2(dot(c, POIDS), 0.0);
#endif
}

// 1 sur une teinte de peau, claire ou foncée. Une brique y ressemble : seul le seuil change, pas la force.
float peau(float3 c) {
    float2 q = c.gb / max(c.r, 1e-4);
#if LUMIERE
    q = sqrt(q);
#endif
    return saturate(1.6 - abs(q.x - 0.76) * 10.0) * saturate(1.6 - abs(q.y - 0.60) * 7.0);
}

struct Autour {
    float bas;
    float haut;
    float fort;
    float bosse;
    float creux;
};

// Quatre voisins opposés deux à deux, à `pas` et à `pas` tourné d'un quart de tour : leur moyenne.
float regarder(inout Autour a, int2 p, int2 pas, float ici) {
    float2 v0 = clarte(lire(p - pas));
    float2 v1 = clarte(lire(p + pas));
    float2 v2 = clarte(lire(p + int2(-pas.y, pas.x)));
    float2 v3 = clarte(lire(p + int2(pas.y, -pas.x)));
    a.bas = min(a.bas, min(min(v0.x, v1.x), min(v2.x, v3.x)));
    a.haut = max(a.haut, max(max(v0.x, v1.x), max(v2.x, v3.x)));
    a.fort = max(a.fort, max(max(v0.y, v1.y), max(v2.y, v3.y)));
    float4 flancs = ici - float4(v0.x, v1.x, v2.x, v3.x);
    a.bosse = max(a.bosse, max(min(flancs.x, flancs.y), min(flancs.z, flancs.w)));
    a.creux = max(a.creux, max(min(-flancs.x, -flancs.y), min(-flancs.z, -flancs.w)));
    return 0.25 * (v0.x + v1.x + v2.x + v3.x);
}

float3 affiner(int2 p, float3 couleur) {
    float2 ici = clarte(couleur);
    Autour a;
    a.bas = ici.x;
    a.haut = ici.x;
    a.fort = ici.y;
    a.bosse = 0.0;
    a.creux = 0.0;
    float moyenne = regarder(a, p, int2(1, 0), ici.x);
#if LUMIERE
    // La réduction qui suit efface surtout les détails de deux à quatre points : c'est eux qu'on relève, pas ceux d'un seul.
    moyenne = lerp(moyenne, regarder(a, p, int2(2, 0), ici.x), LOIN);
#else
    regarder(a, p, int2(1, 1), ici.x);
#endif
    float contraste = (a.haut - a.bas) / (a.haut + a.bas + SOL);
    float detail = saturate(contraste / lerp(SEUIL, SEUIL_PEAU, peau(couleur)) - 1.0);
    float calme = 1.0 - smoothstep(DOUX, DUR, contraste);
    float gain = saturate(force) * GAIN * detail * lerp(RESTE, 1.0, calme);
#if LUMIERE
    // Ce qui file vite se lit mal et sort plus grenu du DLSS : on y touche moins.
    float2 v = vecteurs.Load(int3(int2((p + 0.5) * vers), 0)) * points;
    gain *= 1.0 - 0.6 * smoothstep(8.0, 48.0, length(v));
#endif
    float marge = MARGE * calme;
    float voulu = clamp(ici.x + gain * (ici.x - moyenne), a.bas - marge * a.creux, a.haut + marge * a.bosse);
    float k = ici.x > 1e-4 ? max(voulu, 0.0) / ici.x : 1.0;
#if LUMIERE
    // Le même rapport, rendu à la lumière (clarté² = m / (1 + m)), jamais au-delà du plus clair des voisins et d'un quart.
    k *= k;
    float rendu = k / max(1.0 + ici.y * (1.0 - k), 1e-3);
    return couleur * min(rendu, (a.fort * 1.25 + 0.25) / max(ici.y, 1e-6));
#else
    return saturate(couleur * k);
#endif
}

#if DESSIN
[RootSignature(TABLE_DU_DESSIN)]
float4 coin(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, 1.0 - float(i >> 1) * 4.0, 0.0, 1.0);
}

[RootSignature(TABLE_DU_DESSIN)]
float4 dessiner(float4 ici : SV_Position) : SV_Target {
    int2 p = int2(ici.xy);
    return float4(affiner(p, lire(p)), 1.0);
}
#else
RWTexture2D<float4> sortie : register(u0);

[RootSignature(TABLE)]
[numthreads(8, 8, 1)]
void calculer(uint3 id : SV_DispatchThreadID) {
    int2 p = int2(id.xy);
    if (any(p >= taille)) {
        return;
    }
    float4 ici = image.Load(int3(p, 0));
    sortie[p] = float4(affiner(p, saine(ici.rgb)), ici.a);
}
#endif
