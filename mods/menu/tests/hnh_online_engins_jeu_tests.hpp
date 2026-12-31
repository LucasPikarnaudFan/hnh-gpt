// HNH en ligne (1.17, « voitures ») : les motos, les velos et les bateaux du jeu imite, et l'eau. Inclus par hnh_online_quatre_tests.hpp, apres Monde. Rien ici ne
// touche aux autres modeles, ni a personne tant qu'un essai n'a pas mis d'eau.
//
// Prouve (programme du jeu) : KNOCK_PED_OFF_VEHICLE fait tomber celui qui est en selle, et ne fait rien pour un autre ; un contact filtre n'existe pas.
// Hypotheses : un deux-roues mene par sa seule vitesse revient droit ; percute sans filtre, son pilote tombe ; un bateau amarre reste au quai jusqu'a ce que le
// joueur prenne la barre, ou que l'on leve son ancre ; debout sur un pont, c'est la coque qui porte ; dans l'eau, on nage a la surface.
#pragma once

float Surface(const Monde& m) { return 29.0f + 0.2f * std::sin(static_cast<float>(m.ms % 4398) / 700.0f + static_cast<float>(m.sorte & 3) * 1.3f); }  // chacun a ses vagues
bool Mouille(const Monde& m, const V3& p) { return m.mer != 0 && p.y > m.mer; }
void DeSelle(Monde& m, std::uint64_t qui) {  // il tombe : par terre deux secondes et demie, et l'engin se couche
    Etre& e = m.etres[qui];
    const auto engin = m.etres.find(e.dans);
    if (e.mort || engin == m.etres.end() || !UnDeuxRoues(engin->second.modele)) return;
    engin->second.couche = true;
    m.Descendre(qui);
    m.Faire(e, kGChute, 2500), e.corps.chiffon = m.ms + 2500;
    ++m.chutes;
}
// Une voiture lancee touche un deux-roues ou quelqu'un est en selle : il tombe, sauf si le menu vient de filtrer leur contact.
void Bousculer(Monde& m, std::uint64_t id, const Etre& v, std::uint32_t image, float s) {
    if (v.mort) return;
    const Mesures a = MesuresDe(v.modele);
    std::vector<std::uint64_t> tombent;
    for (const auto& [autre, x] : m.etres) {
        if (autre == id || !x.voiture || !UnDeuxRoues(x.modele) || ve::Long(ve::Moins(v.vit, x.vit)) < 3) continue;
        const V3 d = ve::Moins(x.pos, ve::Plus(v.pos, ve::Fois(v.vit, s)));
        const Mesures b = MesuresDe(x.modele);
        if (std::fabs(d.z) > 1.5f || std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) > a.large + b.large || std::fabs(std::cos(v.cap) * d.y - std::sin(v.cap) * d.x) > a.longue + b.longue) continue;
        const auto f = m.ecartes.find({id, autre}), g = m.ecartes.find({autre, id});
        if ((f != m.ecartes.end() && f->second == image) || (g != m.ecartes.end() && g->second == image)) continue;
        for (const auto& [qui, e] : m.etres) if (!e.voiture && e.dans == autre && !e.mort) tombent.push_back(qui);
    }
    for (const std::uint64_t qui : tombent) DeSelle(m, qui);
}
void AvantDeRouler(Monde& m, std::uint64_t id, Etre& e, std::uint32_t image, float s) {
    const std::uint64_t pilote = m.Assis(id, ve::kVolant);
    if (UnDeuxRoues(e.modele)) {
        const bool vrai = m.DuJeu(pilote);
        if (pilote) e.couche = false;
        const float veut = vrai ? -std::atan(ve::Long({e.vit.x, e.vit.y, 0}) * e.lacet / 9.81f) : pilote ? 0.0f : e.couche ? 1.2f : 0.17f;  // vide : sur sa bequille
        e.roulis += (veut - e.roulis) * std::min(1.0f, s / (vrai ? 0.12f : 0.15f));
    }
    if (e.modele == kUnBateau && e.ancre) { if (m.DuJeu(pilote)) e.ancre = false; else e.vit = {}, e.lacet = 0; }
    if (ve::Long(e.vit) >= 3) Bousculer(m, id, e, image, s);
}
void Flotter(Monde& m, Etre& e, float s) {  // sa hauteur ne se donne pas : c'est l'eau qui la fait, et elle bouge sans arret
    if (e.modele != kUnBateau || !Mouille(m, e.pos)) return;
    const float la = Surface(m);
    e.vit.z = s > 0 ? std::clamp((la - e.pos.z) / s, -1.0f, 1.0f) : 0.0f;
    e.pos.z = la, e.tangage = (la - 29.0f) * 0.2f, e.roulis = (la - 29.0f) * 0.3f;
}
// Quelqu'un a pied au-dessus de l'eau : un pont le porte et l'emmene, sinon il nage.
void DansLEau(Monde& m, std::uint64_t id, Etre& e, std::uint32_t image, float s) {
    const bool nageait = std::exchange(e.nage, false);
    if (e.dans || e.enLAir || !Mouille(m, e.pos)) return;
    for (const auto& [b, v] : m.etres) {
        if (!v.voiture || v.modele != kUnBateau) continue;
        const V3 d = ve::Moins(e.pos, v.pos);
        const Mesures g = MesuresDe(v.modele);
        if (std::fabs(d.z) > 2 || std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) > g.large || std::fabs(std::cos(v.cap) * d.y - std::sin(v.cap) * d.x) > g.longue) continue;
        if (const auto f = m.ecartes.find({id, b}); f != m.ecartes.end() && f->second == image) { m.traverses += !nageait; break; }
        e.pos.x += v.vit.x * s, e.pos.y += v.vit.y * s, e.pos.z = v.pos.z + 1;
        return;
    }
    e.nage = true, e.pos.z = Surface(m) - 0.3f;
}
template <class Table> void FonctionsDesEngins(Table& t) {
    const auto n = [&t](const char* nom, auto f) { t[shvi::sdk::EngineHash(nom)] = f; };
    n("_0xDEDA33888CCE42E0", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = UnDeuxRoues(a[0]); });   // un deux-roues ? (0x213BE40)
    n("_0xD7CA5AE9D45F5198", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kUnVelo; });     // un velo ? (0x213BE90)
    n("IS_THIS_MODEL_A_BOAT", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kUnBateau; });  // (0x213BDF0)
    n("IS_PED_SWIMMING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->nage; });
    n("SET_BOAT_ANCHOR", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* v = E(m, a);
        if (!v || v->modele != kUnBateau) return m.Faute("une ancre a ce qui n'est pas un bateau");
        if (a[2]) return m.Faute("le bateau d'un ami est amarre");
        v->ancre = false;
    });
    n("KNOCK_PED_OFF_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (a[0] != Monde::moi) return m.Faute("un autre que le joueur est desarconne : il l'est par son propre jeu");
        const auto v = m.etres.find(m.Moi().dans);
        if (v == m.etres.end() || !UnDeuxRoues(v->second.modele)) return m.Faute("quelqu'un est desarconne sans etre en selle");
        DeSelle(m, Monde::moi);
    });
    // Une voiture penche, et le menu la penche. Le jeu plat d'avant ne lisait que le cap.
    n("GET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) Rend(r, V3{e->tangage, e->roulis, std::remainder(e->cap, 6.2831853f)}); });
    n("GET_ENTITY_FORWARD_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (const Etre* e = E(m, a)) Rend(r, V3{-std::sin(e->cap) * std::cos(e->tangage), std::cos(e->cap) * std::cos(e->tangage), std::sin(e->tangage)});
    });
    static const auto tourner = t[shvi::sdk::EngineHash("SET_ENTITY_ROTATION")];
    n("SET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        tourner(m, a, r);
        if (Etre* e = E(m, a); e && e->voiture) e->tangage = Vec(a + 2).x, e->roulis = Vec(a + 2).y;
    });
}
