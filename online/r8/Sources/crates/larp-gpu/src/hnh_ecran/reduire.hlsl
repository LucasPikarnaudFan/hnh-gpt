// HNH (`LARP_HNH_ECRAN_JUSTE`, hnh_ecran.rs) : l'image du jeu réduite à la taille de l'écran, en un dessin.
//
// Un Lanczos-3 élargi du rapport (LECTURES x LECTURES texels par point), avec deux différences sur celui de planes.rs :
// - il se fait en lumière (le carré de la valeur d'affichage, à deux centièmes près de la courbe d'un écran) : un point clair
//   sur deux donne la clarté que l'oeil en aurait, et pas une image plus sombre ;
// - le résultat est tenu entre les quatre texels voisins. Sans cela, ce filtre creuse un trait sombre autour de chaque lampe
//   (57 niveaux sur 255 au bord d'un aplat, calculé) ; avec, aucun halo, et aucune couleur que l'image n'a pas.
// LECTURES est posé devant ce texte par hnh_ecran.rs.
#define RACINE "DescriptorTable(SRV(t0), visibility = SHADER_VISIBILITY_PIXEL)," \
               "RootConstants(num32BitConstants = 4, b0, visibility = SHADER_VISIBILITY_PIXEL)"

Texture2D<float4> image : register(t0);
cbuffer Mots : register(b0) {
    float2 pas;    // texels de l'image par point de l'écran
    int2 dernier;  // le dernier texel de chaque sens
};

[RootSignature(RACINE)]
float4 coin(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, 1.0 - float(i >> 1) * 4.0, 0.0, 1.0);
}

float poids(float d) {
    d = abs(d);
    float p = 3.14159265 * max(d, 1e-3);
    return d < 3.0 ? 3.0 * sin(p) * sin(p / 3.0) / (p * p) : 0.0;
}

// Le texel, en lumière ; hors de l'image, son bord.
float4 lire(int2 ici) {
    float4 v = image.Load(int3(clamp(ici, int2(0, 0), dernier), 0));
    return float4(v.rgb * v.rgb, v.a);
}

[RootSignature(RACINE)]
float4 reduire(float4 ici : SV_Position) : SV_Target {
    float2 centre = ici.xy * pas;
    float2 large = max(pas, 1.0);
    int2 premier = int2(floor(centre - 3.0 * large + 0.5));
    float2 parts[LECTURES];
    float2 total = 0.0;
    [unroll] for (int k = 0; k < LECTURES; k++) {
        float2 d = (float2(premier + k) + 0.5 - centre) / large;
        parts[k] = float2(poids(d.x), poids(d.y));
        total += parts[k];
    }
    float4 somme = 0.0;
    [unroll] for (int y = 0; y < LECTURES; y++) {
        float4 ligne = 0.0;
        [unroll] for (int x = 0; x < LECTURES; x++) {
            ligne += parts[x].x * lire(premier + int2(x, y));
        }
        somme += parts[y].y * ligne;
    }
    somme /= total.x * total.y;
    int2 pres = int2(floor(centre - 0.5));
    float4 a = lire(pres), b = lire(pres + int2(1, 0)), c = lire(pres + int2(0, 1)), d = lire(pres + int2(1, 1));
    somme = clamp(somme, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
    return float4(sqrt(somme.rgb), somme.a);
}
