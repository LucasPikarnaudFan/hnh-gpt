// HNH en ligne, la foule partagee : un ami, un corps (1.16.1). Inclus par hnh_online_monde_tests.hpp, juste avant Tout.
#pragma once

namespace foule {

// Dans la rue de l'hote marchent deux personnes qui ont le visage d'un joueur : le sien, et celui de l'ami. Decrites comme des passants, elles
// apparaissaient chez l'ami : un second hote, et un second lui-meme. Un corps deja retire, qui n'est pas encore parti, n'est decrit a personne non plus.
void VisagesDeJoueurs() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    for (int i = 0; i < 2; ++i) {
        const V3 ici{96.0f + 8 * static_cast<float>(i), 84, 30};
        n.Gens(0, 250 + static_cast<unsigned>(i), quatre::kModeles[i], ici, {ici.x, ici.y + 20, ici.z}, 1);
    }
    n.Commencer({1}, 0);
    int doubles = 0;
    for (int k = 0; k < 600; ++k) {
        n.Passe(100);
        int hotes = 0, moi = 0;
        for (const auto& [id, e] : s.P(1).monde.etres) if (id != Monde::moi && e.aNous && e.visible) hotes += e.modele == quatre::kModeles[0], moi += e.modele == quatre::kModeles[1];
        doubles += hotes > 1 || moi > 0;
    }
    if (doubles) std::printf("  la foule, le visage d'un joueur : %d fois sur 600, un second hote ou un second lui-meme\n", doubles);
    CHECK(!doubles && n.Copies(1, false) >= 18);
    s.Quitter(1);
    n.Passe(6000);
    CHECK(n.Vide(1, "le visage d'un joueur") && n.Fautes("le visage d'un joueur"));
}

// Il quitte et revient une a trois secondes apres, une fois sur deux avec un autre personnage, puis il en change sans quitter, pendant que la foule se
// partage. Son ancien corps vient d'etre efface chez le maitre ; sa liste de passants en gardait la derniere lecture, et le decrivait une fois : tous les
// autres le refaisaient naitre.
void RevenirVite() {
    Nuit n;
    Soiree& s = n.s;
    constexpr std::uint64_t kSesVisages[] = {quatre::kModeles[2], quatre::kModeles[3]};  // aucun passant de la ville ne les a, et le quatrieme ne joue pas
    std::array<std::set<std::uint64_t>, 2> denous;  // nes de nous, meme rendus au jeu depuis : le joueur, lui, ne fait pas la difference
    const auto vus = [&](int k) {
        int combien = 0;
        for (const auto& [id, e] : s.P(k).monde.etres) {
            if (e.aNous) denous[static_cast<std::size_t>(k)].insert(id);
            combien += denous[static_cast<std::size_t>(k)].contains(id) && e.visible && e.alpha && !e.voiture && (e.modele == kSesVisages[0] || e.modele == kSesVisages[1]);
        }
        return combien;
    };
    for (int k : {0, 1}) s.P(k).monde.rangement = 25000;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1, 2}, 0);
    int fantomes = 0, doubles = 0, pire = 0;
    std::uint32_t parti = 0;
    const auto passe = [&](std::uint32_t duree) {
        for (std::uint32_t t = 0; t < duree; ++t) {
            const int avant = s.images;
            n.Passe(1);
            if (s.images == avant) continue;
            for (int k : {0, 1}) {
                const int la = vus(k);
                pire = std::max(pire, la);
                doubles += la > 1;
                fantomes += la > 0 && parti && s.cable.ms - parti > 700;  // il n'est plus dans la partie : son corps non plus
            }
        }
    };
    passe(45000);
    CHECK(n.Copies(1, false) >= 12);
    for (int k = 0; k < 14; ++k) {
        s.Quitter(2);
        parti = s.cable.ms;
        if (k % 2) s.Joueur(2).modele = kSesVisages[k / 2 % 2 ? 0 : 1];
        passe(900 + 170 * static_cast<std::uint32_t>(k));
        CHECK(s.Rejoindre(2));
        parti = 0;
        passe(5000 + 37 * static_cast<std::uint32_t>(k));
        for (int j : {0, 1}) CHECK(vus(j) == 1);
    }
    if (doubles || fantomes) std::printf("  la foule, il revient tout de suite : %d images avec deux corps de lui (%d au pire), %d ou il etait encore la, une fois parti\n", doubles, pire, fantomes);
    CHECK(!doubles && !fantomes);
    for (int k = 0; k < 20; ++k) {
        s.Joueur(2).modele = s.Joueur(2).modele == kSesVisages[0] ? kSesVisages[1] : kSesVisages[0];
        passe(4000 + 53 * static_cast<std::uint32_t>(k));
        for (int j : {0, 1}) CHECK(vus(j) == 1);
    }
    if (doubles) std::printf("  la foule, il change de personnage : %d images avec deux corps de lui (%d au pire)\n", doubles, pire);
    CHECK(!doubles);
    s.Quitter(2);
    passe(6000);
    CHECK(!vus(0) && !vus(1));
    CHECK(n.Fautes("il revient tout de suite"));
}

// Il prend le visage d'un passant ordinaire de la ville. Les copies qui l'avaient deja s'en vont ; rendues au jeu sous nos yeux, elles restaient dans la
// rue, a cote de lui, aussi longtemps que le jeu le voulait.
void VisageDePassant() {
    Nuit n;
    Soiree& s = n.s;
    Monde& ici = s.P(1).monde;
    ici.rangement = 25000;
    std::set<std::uint64_t> denous;  // nes de nous, meme rendus au jeu depuis : le joueur, lui, ne fait pas la difference
    const auto vus = [&](std::uint64_t modele) {
        int combien = 0;
        for (const auto& [id, e] : ici.etres) {
            if (e.aNous) denous.insert(id);
            combien += denous.contains(id) && e.visible && e.alpha && !e.voiture && !e.dans && e.modele == modele;
        }
        return combien;
    };
    n.Ville(0, {100, 95, 30});
    n.Commencer({1, 2}, 45000);
    int avant = 0, doubles = 0, pire = 0;
    for (const std::uint64_t son : quatre::kModeles) {
        const std::uint64_t modele = son ^ 0xFFFF;  // la ville en est pleine
        avant += vus(modele);
        s.Joueur(2).modele = modele;
        s.P(1).tourne = 0;  // il s'arrete, et regarde son ami : ce qu'on rend au jeu sous ses yeux y reste
        n.Passe(5000);
        for (int k = 0; k < 100; ++k) {
            n.Passe(100);
            const int la = vus(modele);
            doubles += la > 1;
            pire = std::max(pire, la);
        }
        CHECK(vus(modele) == 1);
        s.P(1).tourne = 0.7f;
        n.Passe(1700);
    }
    if (doubles) std::printf("  la foule, le visage d'un passant : %d fois sur 400, encore quelqu'un avec son visage a cote de lui (%d au pire, %d copies avant)\n", doubles, pire, avant);
    CHECK(!doubles && avant >= 6);
    CHECK(n.Fautes("le visage d'un passant"));
}

}  // namespace foule
