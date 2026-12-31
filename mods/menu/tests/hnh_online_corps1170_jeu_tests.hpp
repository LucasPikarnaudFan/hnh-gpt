// HNH en ligne (1.17, « corps ») : une personne a pied dans le jeu imite. Lu dans le programme, ou vu dans la partie (partage\faux-jeu-corps.md).
// Inclus par hnh_online_quatre_tests.hpp, juste avant les fonctions du jeu : le monde, ses gens et leurs poignees y sont deja.
#pragma once
#if __has_include("../samples/trainer/hnh_online_placement.hpp")
#define HNH_BANC_PLACE 1  // la 1.17 : tables::SePose, et ce qu'elle lit
#endif

// La hauteur de son bassin sur ce qui le porte : le sol, une voiture, ou quelqu'un. La capture du 31 decembre : un ami debout au-dessus d'un autre.
inline float Monde::Appui(std::uint64_t qui, const Etre& e, bool& porte) const {
    float la = terrain ? terrain(e.pos.x, e.pos.y) + 1 : e.base;
    porte = false;
    for (const auto& [id, o] : etres) {
        if (id == qui || o.dans || o.mort || std::hypot(o.pos.x - e.pos.x, o.pos.y - e.pos.y) > (o.voiture ? 1.2f : 0.35f) || e.pos.z < o.pos.z + 0.45f) continue;
        if (const float z = o.pos.z + (o.voiture ? 1.6f : 0.9f); z > la) la = z, porte = true;
    }
    return la;
}
// Ce qu'il fait vraiment pendant cette image, une fois son ordre de marche compte : il se tourne, il prend son allure, on le pousse, ou il est simplifie.
inline void Monde::Marcher(std::uint64_t id, Etre& e, const V3& vitesseAvant, std::uint32_t image, float s) {
    if (e.seTourne) {
        const float reste = std::remainder(e.versCap - e.cap, 6.2831853f), pas = 6.2831853f * s;
        e.cap += std::clamp(reste, -pas, pas), e.seTourne = !e.va && std::fabs(reste) > pas;
    }
    if (inertie) e.vit = ve::Plus(vitesseAvant, ve::Fois(ve::Moins(e.vit, vitesseAvant), std::min(1.0f, s / 0.25f))), e.vit.z = 0;
    if (e.pousseA && e.pousseA == image && !e.mort) e.vit = {e.vit.x + (e.poussee.x - e.vit.x) * tenue, e.vit.y + (e.poussee.y - e.vit.y) * tenue, 0};
    if (fige && fige(*this, id)) e.vit = {};
}
inline void Monde::Tomber(std::uint64_t id, Etre& e, const V3& etait, float s) {
    if (terrain && terrain(e.pos.x, e.pos.y) - terrain(etait.x, etait.y) > 0.6f && e.pos.z < terrain(e.pos.x, e.pos.y) + 0.4f) e.pos.x = etait.x, e.pos.y = etait.y;  // un mur
    if (e.dans || e.enLAir || (!terrain && !e.tombe) || e.EnTrain(kGFranchir, ms)) { e.chute = 0; return; }  // qui grimpe ne tombe pas
    bool porte = false;
    const float la = Appui(id, e, porte);
    if (e.pos.z > la + 0.02f) {
        e.chute += 9.8f * s;
        e.pos.z = std::max(la, e.pos.z - e.chute * s);
        if (e.pos.z > la + 0.02f) return;
    } else if (terrain && e.pos.z < la && la - e.pos.z < 0.7f) e.pos.z = la;  // une pente, une marche
    e.chute = 0;
    if (!porte) e.tombe = false;
}

// 1.17 : une personne deplacee, tournee ou poussee sans ordre de marche : jamais quelqu'un d'assis, ni de simplifie.
void QuiConque(Monde& m, const std::uint64_t* a, const char* quoi) {
    const Etre* e = E(m, a);
    if (!e || e->voiture || a[0] == Monde::moi || !hnh_online::ModeStable()) return;
    if (TropLoin(m, *e, a)) m.Faute(std::string("quelqu'un de simplifie est ") + quoi + " : le vrai jeu peut s'arreter");
    if (e->dans) m.Faute(std::string("quelqu'un d'assis est ") + quoi);
}
// Lu dans le programme (0x3c136d0, 0x1caad90) : sans sa premiere case, le jeu coupe ses taches et lit un morceau qui peut manquer ; et il attend, sans fin, un
// calcul d'animation demande mais pas lance. C'est la meme pile dans les deux arrets connus.
bool PoserQuelquun(Monde& m, const std::uint64_t* a) {
    Etre* e = E(m, a);
    if (!e || e->voiture || a[0] == Monde::moi || !hnh_online::ModeStable()) return false;
    QuiConque(m, a, "pose");
    if (!(a[4] & 0xFF)) m.Faute("une personne est posee en coupant ses taches : le vrai jeu peut s'arreter");
    if (m.Calcul(a[0])) m.Faute("une personne est posee pendant un calcul d'animation : le vrai jeu se fige");
    if (e->mort) m.Faute("un mort est pose");
#ifdef HNH_BANC_PLACE
    if (hnh_online::tables::Essai().sansPlace && hnh_online::tables::Essai().sansPlace(m.De(a[0]))) m.Faute("une place d'avant manque : le vrai jeu s'arrete");
#endif
    e->pos = Vec(a + 2);
    e->chute = 0;
    ++m.poses;
    return true;
}
// La pousser : pour l'image qui suit ; sa marche reprend apres.
bool PousserQuelquun(Monde& m, const std::uint64_t* a, Etre& e) {
    if (e.voiture || a[0] == Monde::moi) return false;
    QuiConque(m, a, "pousse");
    if (!(ve::Long(Vec(a + 2)) < 46)) m.Faute("une personne est lancee");
    e.poussee = Vec(a + 2), e.pousseA = m.ms;
    return true;
}
