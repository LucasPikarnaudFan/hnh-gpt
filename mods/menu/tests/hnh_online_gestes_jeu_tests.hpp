// HNH en ligne, a quatre (1.16.1) : ce que le jeu imite sait des gestes d'un personnage a pied. Inclus au milieu de hnh_online_quatre_tests.hpp, dans son
// espace, juste avant Fonctions(). Tout ce qu'un vrai jeu ne pardonnerait pas est une faute, et tout nouvel ordre coupe le geste en cours (Interrompre).
#pragma once

constexpr std::uint32_t kDirect = 0x5A110001u, kCrochet = 0x5A110002u, kEcrase = 0x5A110003u;  // des coups de sa table ; le dernier : a quelqu'un par terre
bool UnCoup(std::uint32_t n) { return n == kDirect || n == kCrochet || n == kEcrase; }
constexpr std::uint64_t kTete = 12;  // le numero de l'os de sa tete
const std::unordered_map<std::uint64_t, Fait>& Fonctions();

// Un ordre de geste a une copie : a pied, vivante, entiere, a nous, qui ne monte nulle part. Jamais le joueur de ce PC.
Etre* CopieAPied(Monde& m, const std::uint64_t* a, const char* quoi, bool ordre = true) {
    Etre* e = E(m, a);
    if (!e || e->voiture || e->mort) return m.Faute(std::string(quoi) + " : a un absent, un mort ou une voiture"), nullptr;
    if (a[0] == Monde::moi || !e->aNous) return m.Faute(std::string(quoi) + " : force au joueur, ou a un personnage du jeu"), nullptr;
    if (e->dans || e->approche) return m.Faute(std::string(quoi) + " : il est assis, ou a une portiere"), nullptr;
    if (ordre) APied(m, a, quoi);
    else if (hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute(std::string(quoi) + " : cette copie est trop loin");
    return e;
}
bool EnChiffon(const Monde& m, const Etre& e) { return e.corps.chiffon && static_cast<std::int32_t>(e.corps.chiffon - m.ms) > 0; }
const Action* EnCoup(const Monde& m, const Etre& e) { const Action* a = e.EnTrain(kGPoing, m.ms); return a ? a : e.EnTrain(kGPied, m.ms); }
bool TombeDansLeVide(const Monde& m, const Etre& e) { return e.EnTrain(kGChute, m.ms) && !EnChiffon(m, e); }
bool g_armeTetue = false;  // l'arme demandee n'arrive jamais dans la main d'une copie

void FonctionsDesGestes(std::unordered_map<std::uint64_t, Fait>& t) {
    const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
    // ---- ce que le jeu repond
    // Mesure par VI:MP dans ce jeu : sur place, « il saute » reste faux, et il monte a 1,2 a 2,5 m/s. C'est pourquoi la 1.16.0 ne le voyait pas.
    n("IS_PED_JUMPING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) { const Action* s = e->EnTrain(kGSaut, m.ms); r[0] = s && !s->surPlace; } });
    n("GET_ENTITY_SPEED_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const Etre* e = E(m, a);
        if (!e) return;
        V3 v = e->vit;
        if (const Action* s = e->enLAir && !e->dans ? e->EnTrain(kGSaut, m.ms) : nullptr)
            v.z = (s->surPlace ? 1.6f : 2.4f) * (1 - 2 * static_cast<float>(m.ms - s->quand) / static_cast<float>(s->jusqua - s->quand)) * 1000.0f / static_cast<float>(s->jusqua - s->quand);
        else if (!e->voiture && !e->dans && TombeDansLeVide(m, *e)) v.z = -6;
        Rend(r, v);
    });
    n("IS_ENTITY_IN_AIR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->enLAir || TombeDansLeVide(m, *e); });
    n("IS_PED_FALLING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = TombeDansLeVide(m, *e); });
    n("IS_PED_RAGDOLL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = EnChiffon(m, *e); });
    n("IS_PED_CLIMBING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->EnTrain(kGFranchir, m.ms) != nullptr; });
    n("IS_PED_VAULTING", [](Monde&, const std::uint64_t*, std::uint64_t*) {});
    n("GET_PED_IS_DOING_COMBAT_ROLL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->EnTrain(kGRoulade, m.ms) != nullptr; });
    // Lu dans le programme (0x4be73c0) : le bit 15 veut dire « un coup quelconque », donne ou recu ; sinon, celui-la seulement.
    n("IS_PED_PERFORMING_MELEE_ACTION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const Etre* e = E(m, a);
        r[0] = e && EnCoup(m, *e) && (static_cast<std::uint32_t>(a[3]) ? static_cast<std::uint32_t>(a[3]) == e->corps.coup : (a[2] & 0x8000) != 0);
    });
    n("GET_MELEE_TARGET_FOR_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) Rend(r, m.De(e->corps.cible)); });
    n("GET_IS_TASK_ACTIVE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (const Etre* e = E(m, a)) r[0] = a[2] == 161 ? e->arracheA != 0 : a[2] == 413 && e->EnTrain(kGCouverture, m.ms);
    });
    static Fait os, place;  // ceux d'une arme en main, d'avant
    os = t.at(shvi::sdk::EngineHash("GET_ENTITY_BONE_INDEX_BY_NAME")), place = t.at(shvi::sdk::EngineHash("GET_WORLD_POSITION_OF_ENTITY_BONE"));
    n("GET_ENTITY_BONE_INDEX_BY_NAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (Arme(m, a)) return os(m, a, r);
        r[0] = E(m, a) && static_cast<std::uint32_t>(a[2]) == 0x34C53E77u ? kTete : ~0ull;
    });
    n("GET_WORLD_POSITION_OF_ENTITY_BONE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const Etre* e = E(m, a);
        if (Arme(m, a) || !e) return place(m, a, r);
        if (a[2] != kTete) return m.Faute("la place d'un os que ce corps n'a pas");
        Rend(r, ve::Plus(e->pos, {0.05f, 0, EnChiffon(m, *e) ? -0.3f : e->corps.bas ? 0.32f : 0.72f}));
    });
    n("_IS_WEAPON_THROWABLE", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kGrenade || a[0] == kMolotov; });
    n("GET_COORDS_OF_PROJECTILE_TYPE_WITHIN_DISTANCE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (a[4] % 16 || a[0] != Monde::moi) m.Faute("un projectile cherche ailleurs que chez le joueur, ou range a une mauvaise adresse");
        const auto sorte = static_cast<std::uint32_t>(a[2]);
        if ((sorte != kGrenade && sorte != kMolotov) || static_cast<std::int32_t>(m.lanceJusqua - m.ms) <= 0) return;
        Rend(&A<std::uint64_t>(a + 4), m.lance);
        r[0] = 1;
    });
    n("IS_EXPLOSION_IN_SPHERE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (static_cast<std::int32_t>(a[0]) < 0 || a[0] > 82) m.Faute("une sorte d'explosion que le jeu n'a pas");
        r[0] = m.eclatA && m.ms - m.eclatA < 350 && m.eclatSorte == static_cast<int>(a[0]) && ve::Long(ve::Moins(Vec(a + 1), m.eclat)) < shvi_u2f(a[3]);
    });
    // ---- ce qu'on lui demande
    // Le bloc de 0x54 octets (0x44dfc50) : qui, contre qui, « tout de suite », et le numero du coup. Un numero inconnu : rien ne se passe.
    n("TASK_PUT_PED_DIRECTLY_INTO_MELEE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        const auto* bloc = reinterpret_cast<const std::uint8_t*>(static_cast<std::uintptr_t>(a[0]));
        if (!bloc || a[0] % 16) return m.Faute("un coup demande sans son bloc, ou a une mauvaise adresse");
        std::uint64_t mots[4] = {};
        std::uint32_t numero = 0;
        std::memcpy(mots, bloc, sizeof(mots));
        std::memcpy(&numero, bloc + 0x24, 4);
        Etre* e = CopieAPied(m, mots, "un coup");
        if (!e) return;
        if (mots[2] || mots[3]) m.Faute("un coup avec une cible : si c'est le joueur, le jeu le retient");
        if (m.coupsDesPassants != 0) m.Faute("une copie frappe pour de vrai : le joueur serait blesse deux fois");
        if (bloc[0x21] != 1 || !UnCoup(numero) || (m.coupsSourds > 0 && m.coupsSourds--)) return;
        e->va = false;
        e->corps.coup = numero;
        e->corps.donnes.push_back(numero);
        m.Faire(*e, numero == kEcrase ? kGPied : kGPoing, 600);
    });
    const Fait reglage = [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        const float f = shvi_u2f(a[0]);
        if (!(f >= 0 && f <= 100)) return m.Faute("un reglage des coups hors de sens");
        // Un vrai coup, joue par le jeu. Un bras tendu par le menu (SET_IK_TARGET, soixante millisecondes redites) n'en est pas un : il ne blesse personne, a aucun reglage.
        const auto frappe = [&m](const Etre& e) { const Action* c = EnCoup(m, e); return c && c->jusqua - c->quand > 60; };
        for (const auto& [id, e] : m.etres) if (f > 0 && e.aNous && !e.voiture && frappe(e)) m.Faute("les coups des passants reviennent pendant qu'une copie frappe");
        m.coupsDesPassants = f;
    };
    n("SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", reglage);
    n("RESET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", [](Monde& m, const std::uint64_t*, std::uint64_t* r) {
        const std::uint64_t un[1] = {shvi_f2u(1.0f)};
        Fonctions().at(shvi::sdk::EngineHash("SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER"))(m, un, r);
    });
    n("_0xD1E1C64DF6DEA04F", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = CopieAPied(m, a, "accroupi", false);  // un etat, pas un ordre : il garde ce qu'il faisait
        if (!e) return;
        if (a[2] > 4) return m.Faute("un etat que cette fonction n'a pas");
        const bool bas = a[2] != 0;
        if (bas && !e->corps.bas) m.Faire(*e, kGAccroupi, 3600000);
        if (!bas) for (Action& x : e->actions) if (x.geste == kGAccroupi && static_cast<std::int32_t>(x.jusqua - m.ms) > 0) x.jusqua = m.ms;
        e->corps.bas = bas;
    });
    n("TASK_CLIMB", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (Etre* e = CopieAPied(m, a, "escalade")) m.Faire(*e, kGFranchir, 900), e->va = true, e->allure = 1.5f, e->but = ve::Plus(e->pos, {-std::sin(e->cap) * 1.3f, std::cos(e->cap) * 1.3f, 0});
    });
    n("TASK_KNOCKED_OUT", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = CopieAPied(m, a, "assomme");
        if (!e) return;
        if (static_cast<std::int32_t>(a[2]) <= 0 || (a[3] & 0xFF)) return m.Faute("assomme pour toujours");
        e->va = false;
        m.Faire(*e, kGChute, static_cast<std::uint32_t>(a[2]));
    });
    n("_TASK_KNOCKED_OUT_SET_DURATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = CopieAPied(m, a, "se relever", false);
        if (e) for (Action& x : e->actions) if (x.geste == kGChute && static_cast<std::int32_t>(x.jusqua - m.ms) > 0) x.jusqua = m.ms + static_cast<std::uint32_t>(a[2]) + 500;
    });
    n("TASK_PUT_PED_DIRECTLY_INTO_COVER", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = CopieAPied(m, a, "couverture");
        if (!e) return;
        const auto duree = static_cast<std::int32_t>(a[4]);
        if (duree != -1 && duree <= 0) return m.Faute("une couverture d'une duree que le jeu refuse");
        if (ve::Long(ve::Moins(Vec(a + 2), e->pos)) > 2) return;  // pas de mur a cet endroit
        e->va = false;
        m.Faire(*e, kGCouverture, 3600000);
    });
    // La cle d'une arme, ecrite par le jeu. Un nom d'arme a la place de cette cle fige le jeu (VI:MP).
    n("GET_PED_WEAPON_GUID_AT_ATTACH_POINT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const Etre* e = E(m, a);
        if (!a[2] || a[2] % 16 || a[3] || (a[4] & 0xFF)) return m.Faute("la cle d'une arme demandee de travers");
        r[0] = 0xCCCCCCCCCCCCCC00ull;  // seul le premier octet compte
        if (!e || e->arme == kPoing) return;
        std::uint64_t* cle = &A<std::uint64_t>(a + 2);
        cle[0] = 0xC1E0000000000000ull | a[0], cle[1] = e->arme;
        r[0] |= 1;
    });
    n("SET_AMMO_IN_CLIP", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        const std::uint64_t* cle = a[2] > 0xFFFFFFFFull ? &A<std::uint64_t>(a + 2) : nullptr;
        if (!cle || cle[0] != (0xC1E0000000000000ull | a[0])) return m.Faute("un chargeur designe autrement que par la cle du jeu : il se fige");
        if (Etre* e = CopieAPied(m, a, "chargeur", false)) e->corps.vide = a[3] == 0;
    });
    n("TASK_RELOAD_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = CopieAPied(m, a, "recharger");
        if (e && std::exchange(e->corps.vide, false)) m.Faire(*e, kGRecharge, 1500);  // un chargeur plein : rien a voir
    });
    n("ADD_EXPLOSION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (shvi_u2f(a[3]) != 0) m.Faute("une explosion montree blesse : une deuxieme fois");
        if (static_cast<std::int32_t>(a[2]) < 0 || a[2] > 82 || !(a[4] & 0xFF) || (a[5] & 0xFF)) m.Faute("une explosion inconnue, muette ou invisible");
        ++m.eclatsVus;
        m.eclatVu = Vec(a);
    });
    // Lever les mains, se recroqueviller : une copie, ou le joueur s'il vient de le choisir.
    const Fait choisi = [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = a[0] == Monde::moi ? E(m, a) : CopieAPied(m, a, "un geste choisi");
        if (!e || e->mort || e->dans) return m.Faute("un geste choisi pour un absent, un mort ou quelqu'un d'assis");
        if (static_cast<std::int32_t>(a[2]) <= 0 || a[2] > 10000 || a[3] || a[4]) m.Faute("un geste choisi sans fin, ou tourne vers quelqu'un");
        e->va = false;
        m.Faire(*e, kGChoisi, static_cast<std::uint32_t>(a[2]));
    };
    n("TASK_HANDS_UP", choisi);
    n("TASK_COWER", choisi);
    static Fait prendre;
    prendre = t.at(shvi::sdk::EngineHash("SET_CURRENT_PED_WEAPON"));
    n("SET_CURRENT_PED_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (!g_armeTetue || a[0] == Monde::moi) prendre(m, a, r); });
    // Une main au-dessus de l'epaule : un salut, ou une grenade qui part. Le coup de poing garde sa regle d'avant, au centimetre.
    static Fait main;
    main = t.at(shvi::sdk::EngineHash("SET_IK_TARGET"));
    n("SET_IK_TARGET", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        Etre* e = E(m, a);
        const V3 d = e ? ve::Moins(Vec(a + 6), e->pos) : V3{};
        if (!e || !(d.z > 0.47f)) return main(m, a, r);
        if (e->mort || e->dans || e->voiture || (a[0] == Monde::moi && !e->EnTrain(kGChoisi, m.ms))) return m.Faute("une main levee pour un mort, quelqu'un d'assis, ou le joueur sans qu'il l'ait choisi");
        if (a[2] != 4 || a[3] || a[4] || static_cast<std::int32_t>(a[5]) != -1 || a[8] || a[9] > 500 || a[10] > 500) m.Faute("une main levee autrement que prevu");
        if (!(std::hypot(d.x, d.y) < 0.65f) || d.z > 0.85f || -std::sin(e->cap) * d.x + std::cos(e->cap) * d.y < 0.05f) m.Faute("une main levee hors de portee, ou dans le dos");
        if (a[0] != Monde::moi) {
            if (hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute("une main levee : cette copie est trop loin");
            m.Faire(*e, kGLancer, 80);
        }
    });
}
