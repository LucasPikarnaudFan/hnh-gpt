// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, 1.17 : « Pour : moi, tout le monde, un ami », en haut des pages de F4 quand je suis l'hote d'une partie et que je n'y suis pas seul. Ce que
// je touche ensuite vaut pour ce choix, et la fenetre montre l'etat de celui que j'ai choisi. Trois sortes de lignes :
//   - sur un joueur : les listes fermees de hnh_online_effets.hpp, et les treize actions ; elles partent pour celui qui est choisi ;
//   - sur le monde (l'heure, le ciel, la rue) : elles valent deja pour tous, le choix n'y change rien ;
//   - le reste (l'argent, l'allure, les endroits, mon ecran) ne se regle que chez soi : la fenetre le dit, et rien ne part.
//
// Lu au milieu de la classe PageEnLigne (hnh_online_page.hpp), apres « Actions de l'hôte » : il lui faut Cible, Ordonner, Cocher, Calmer et Demandee1.
#pragma once

public:
    // La rangee « Pour ». Vide hors d'une partie, ou seul : F4 est alors comme avant.
    std::string LignePour(std::string_view page) {
        namespace po = hnh_online::pouvoirs;
        const hnh_online::Contexte& c = partie_.Ici();
        if (!po::PourTous() || !HoteAutorise() || !po::LesAutres(c) || page == "reglages") return {};
        const std::string id = std::string(kHote) + "pour." + std::string(page), titre = Section(Dit("Pour qui", "For whom"));
        if (page == "meteo")
            return titre + Rangee(id, "i", Dit("tout le monde", "everyone"), Dit("L'heure et le temps", "Time and weather"),
                                  Dit("L'heure et le ciel que tu choisis valent pour toute la partie. Pluie, vent, ralenti et caméra : pour toi seulement.", "The time and the sky you choose are for the whole game. Rain, wind, slow motion and the camera: only for you."), "");
        std::vector<std::string> noms{Dit("Moi", "Me"), Dit("Tout le monde", "Everyone")};
        pourListe_ = {HNH_JOUEURS, kTous};
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (p != c.ma_place && (c.presents >> p & 1u)) pourListe_.push_back(p), noms.push_back(Joueur(p));
        return titre + Choix(id, noms, static_cast<std::size_t>(std::find(pourListe_.begin(), pourListe_.end(), PourQui()) - pourListe_.begin()), "", Dit("Pour", "For"),
                             Dit("Ce que tu touches ensuite est pour ce choix. Ce qui ne se règle que chez soi te le dit.", "What you touch next is for this choice. What only works for yourself says so."));
    }
    // Un interrupteur de F4, tel qu'il est pour celui que j'ai choisi. Tout le monde : allume chez chacun, moi compris.
    bool Montree(const Feature& f) const {
        namespace po = hnh_online::pouvoirs;
        const std::uint32_t qui = PourQui();
        const std::size_t k = po::RangTenue(f.id);
        if (qui == HNH_JOUEURS || k == po::kBits || po::kTenues[k].monde) return f.on;
        const std::uint64_t bits = k == po::kBitDieu || k == po::kBitBlesse ? po::kInvincibles : po::Un(k);
        const auto un = [&](std::uint32_t p) { return (po::VouluPour(po::M(), p, 0) & bits) == bits; };
        if (qui != kTous) return un(qui);
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) if ((po::LesAutres(partie_.Ici()) >> p & 1u) && !un(p)) return false;
        return f.on || k == po::kBitGel || k == po::kBitPoids;
    }
    // De meme pour un nombre, dans l'unite de la fenetre.
    double Nombre(const Feature& f, double mien, double facteur) const {
        namespace po = hnh_online::pouvoirs;
        const std::uint32_t qui = PourQui();
        if (qui >= HNH_JOUEURS) return mien;
        if (f.id == "player.health") return std::max(1.0, partie_.Ici().etat[qui].sante * static_cast<double>(f.imax) / 1000.0);  // la sienne, telle qu'il la dit
        if (f.id == "player.setwanted") return 0;
        const std::size_t k = po::RangNombre(f.id);
        if (k == po::kNombres.size() || po::kNombres[k].monde) return mien;
        const float* const v = po::NombrePour(po::M(), qui, k, 0);
        return static_cast<double>(v ? *v : Dorigine(f)) * facteur;
    }

private:
    struct ClicPourMoi {  // le temps d'un clic que la fenetre fait pour moi
        bool& oui;
        explicit ClicPourMoi(bool& b) : oui(b) { oui = true; }
        ~ClicPourMoi() { oui = false; }
        ClicPourMoi(const ClicPourMoi&) = delete;
        ClicPourMoi& operator=(const ClicPourMoi&) = delete;
    };
    static float Dorigine(const Feature& f) { return f.kind == Kind::Float ? f.f0 : static_cast<float>(f.i0); }
    // HNH_JOUEURS : moi. Le choix ne vaut que fenetre ouverte : une touche, elle, reste la mienne.
    std::uint32_t PourQui() const { return pourMoi_ || passe_ || !hnh_online::pouvoirs::PourTous() || !HoteAutorise() ? HNH_JOUEURS : Cible(); }
    void RevenirAMoi() {  // celui que j'avais choisi n'est plus la
        if (pourMoi_ || Cible() != HNH_JOUEURS) return;
        pourMoi_ = true;
        f_.Dire(F::Info, Dit("Ton ami est parti : ce que tu touches est de nouveau pour toi.", "Your friend has left: what you touch is for you again."));
    }
    void ChoisirPour(double v) {
        if (!(v >= 0) || !(v < static_cast<double>(pourListe_.size()))) return;
        const std::uint32_t qui = pourListe_[static_cast<std::size_t>(v)];
        pourMoi_ = qui == HNH_JOUEURS;
        if (!pourMoi_) hotePour_ = qui;
        f_.Dire(F::Info, Dit("Ce que tu touches est pour ", "What you touch is for ") + (pourMoi_ ? std::string(Dit("toi", "you")) : qui == kTous ? std::string(Dit("tout le monde", "everyone")) : Joueur(qui)) + ".",
                qui >= HNH_JOUEURS || !Nomme(qui));
    }

    bool PourLeMonde(std::string_view id) const {
        namespace po = hnh_online::pouvoirs;
        if (!po::PourTous() || !HoteAutorise() || !po::LesAutres(partie_.Ici())) return false;
        const std::size_t k = po::RangTenue(id), n = po::RangNombre(id);
        if (k < po::kBits ? po::kTenues[k].monde : n < po::kNombres.size() && po::kNombres[n].monde) return true;
        for (const std::string_view x : {"time.hour", "time.minute", "time.plus1", "time.minus1", "time.preset", "time.sync", "weather.type", "weather.random"}) if (id == x) return true;
        return false;  // l'heure et le ciel de l'hote sont deja a tous (hnh_online_combat.hpp)
    }
    // Un clic de F4. Vrai : il etait pour quelqu'un d'autre, ou pour tous, et c'est fait d'ici.
    bool PourUnAutre(const std::string& id, double v, bool agir) {
        namespace po = hnh_online::pouvoirs;
        if (passe_ || !std::isfinite(v)) return false;
        if (PourLeMonde(id)) {  // deja pour tous, quel que soit le choix : la phrase le dit
            {
                const ClicPourMoi p(passe_);
                agir ? f_.Agir(id) : f_.Regler(id, v);
            }
            if (f_.ton_ != F::Non) f_.Dire(f_.ton_, f_.texte_ + Dit(" Pour tout le monde.", " For everyone."), false);
            return true;
        }
        const std::uint32_t qui = f_.Ouverte() ? PourQui() : HNH_JOUEURS;
        Feature* const f = f_.t_.Find(id);
        if (qui == HNH_JOUEURS) {  // allume pour tous, il l'eteint chez lui : son choix passe devant
            const std::size_t k = f && f->kind == Kind::Toggle && f->on && (agir || v == 0) ? po::RangTenue(id) : po::kBits;
            auto& e = po::M().effets;
            if (k < po::kBits && po::JeSuisLHote(partie_.Ici())) e.moiSauf |= e.tous & (po::Un(k) & po::kInvincibles ? po::kInvincibles : po::Un(k));
            return false;
        }
        if (!f) return Garage::ANous(id) && PourMoiSeul(qui, id, v, agir, f_.Nom(id));
        for (const std::string_view debut : {"world.", "time.", "weather."}) if (id.starts_with(debut)) return false;                        // deja pour tous
        for (const std::string_view liste : {"spawn.category", "spawn.model", "spawn.special"}) if (id == liste) return false;               // quelle voiture : rien de plus
        const std::string nom = f_.Nom(id);
        if (f->kind == Kind::Toggle) {
            const bool oui = agir ? !Montree(*f) : v != 0;
            const std::size_t k = po::RangTenue(id);
            if (k == po::kBits) return PourMoiSeul(qui, id, v, agir, nom);
            if (k == po::kBitPolice) Calmer(oui);
            else if (k <= po::kBitGel) Cocher(kCases[k == po::kBitDieu || k == po::kBitBlesse ? 0 : k == po::kBitSaut ? 1 : k == po::kBitCourse ? 2 : 3], oui);
            else Allumer(qui, k, oui, nom);
            if (qui == kTous && !oui && !(po::M().effets.tous & po::Un(k)))  // ce que j'avais allume moi-meme aussi
                for (const std::string_view mien : {std::string_view(id), std::string_view(k == po::kBitDieu ? "player.nodamage" : k == po::kBitBlesse ? "player.god" : "")})
                    if (const Feature* const g = mien.empty() ? nullptr : f_.t_.Find(std::string(mien)); g && g->on && !g->accordee) f_.t_.Set(g->id, false);
            return true;
        }
        if (id == "player.setwanted" && !agir) {
            const auto n = static_cast<std::uint64_t>(std::clamp(v, 0.0, 5.0) + 0.5);
            if (n && Laisse(qui)) return f_.Dire(F::Info, Dit("« Jamais recherché » est allumé : décoche-le d'abord.", "“Never wanted” is on: untick it first.")), true;
            return Ordonner(qui, Pa::kRecherche, n, nom + " " + std::to_string(n)), true;
        }
        if (const std::size_t k = po::RangNombre(id); k < po::kNombres.size() && !agir) return ReglerPour(qui, *f, k, v, nom);
        if (f->kind != Kind::Action) return PourMoiSeul(qui, id, v, agir, nom);
        struct Meme { std::string_view id; Pa action; std::uint64_t valeur; };
        static constexpr Meme kMemes[] = {{"player.heal", Pa::kSoigner, 0}, {"player.vitals", Pa::kGilet, 0}, {"care.armor", Pa::kGilet, 0},
                                          {"weapon.giveall", Pa::kArmes, 0}, {"ammo.all", Pa::kArmes, 1},     {"player.clearwanted", Pa::kRecherche, 0}};
        for (const Meme& m : kMemes) if (id == m.id) return Ordonner(qui, m.action, m.valeur, nom), true;
        if (id == "veh.repair") return Reparer(), true;
        if (id == "spawn.vehicle") return ActionHote(std::string(kHote) + "modele"), true;
        const std::size_t k = po::RangCoup(id);
        if (k == po::kCoups.size()) return PourMoiSeul(qui, id, v, agir, nom);
        if (qui < HNH_JOUEURS && !po::kCoups[k].mission && (partie_.Ici().etat[qui].drapeaux & HNH_EN_MISSION))
            return DitAuJoueur(qui, " est en mission : attends la fin.", " is in a mission: wait for it to end."), true;
        if (!Appui()) return true;
        if (qui == kTous) {
            const ClicPourMoi p(passe_);
            f_.Agir(id);
        }
        const std::int32_t r = po::Demander(partie_.Ici(), qui, Pa::kCoup, k);
        Parti(r, nom, qui);
        if (!r) Demandee1(nom, qui, 0, true);
        return true;
    }
    void Allumer(std::uint32_t qui, std::size_t k, bool oui, const std::string& nom) {
        namespace po = hnh_online::pouvoirs;
        po::Souhaiter(qui, po::Un(k), oui);  // l'etat part tout seul, au plus dix fois par seconde (DireLesEtats) : on peut cliquer vite
        ++po::M().effets.compte.demandes;
        const std::string quoi = nom + (oui ? Dit(", activé", ", on") : Dit(", arrêté", ", off"));
        Parti(0, quoi, qui);
        Demandee1(quoi, qui, po::Un(k), oui);
    }
    // Un nombre. A sa valeur d'origine, il est rendu. Celui qui allume un interrupteur dans F4 l'allume aussi chez l'autre.
    bool ReglerPour(std::uint32_t qui, Feature& f, std::size_t k, double v, const std::string& nom) {
        namespace po = hnh_online::pouvoirs;
        const Fiche* const x = f_.LaFiche(f.id);
        if (!x) return false;
        const auto b = F::LesBornes(f, *x);
        const float jeu = std::clamp(static_cast<float>(std::clamp(v, b.min, std::max(b.min, b.max)) / static_cast<double>(x->facteur)), po::kNombres[k].min, po::kNombres[k].max);
        const bool neutre = std::fabs(jeu - Dorigine(f)) < 0.001f;
        if (qui == kTous) {
            const ClicPourMoi p(passe_);
            f_.Regler(f.id, v);
        }
        po::SouhaiterNombre(qui, k, neutre ? nullptr : &jeu);
        if (const std::size_t lien = po::RangTenue(x->lien); lien < po::kBits) po::Souhaiter(qui, po::Un(lien), !(x->neutre && neutre));
        ++po::M().effets.compte.demandes;
        const std::string quoi = nom + " " + Mesure(static_cast<double>(jeu) * static_cast<double>(x->facteur), x->decimales, x->unite);
        Parti(0, quoi, qui);
        Demandee1(quoi, qui, 0, !neutre, k);
        return true;
    }
    // Ce qui ne se regle que chez soi : jamais en silence. Pour tout le monde, c'est quand meme fait chez moi.
    bool PourMoiSeul(std::uint32_t qui, const std::string& id, double v, bool agir, const std::string& nom) {
        if (qui == kTous) {
            {
                const ClicPourMoi p(passe_);
                agir ? f_.Agir(id) : f_.Regler(id, v);
            }
            if (f_.ton_ != F::Non) f_.Dire(F::Info, nom + Dit(" : pour toi seulement, ça ne se règle pas chez les autres.", ": only for you, it cannot be set for the others."));
            return true;
        }
        struct Mieux { std::string_view debut; const char *fr, *en; };
        static constexpr Mieux kMieux[] = {{"player.policeignore", "Prends « Jamais recherché ».", "Use “Never wanted”."}, {"player.wantedoff", "Prends « Jamais recherché ».", "Use “Never wanted”."},
                                           {"player.ignored", "Prends « Jamais recherché ».", "Use “Never wanted”."},      {"player.maxwanted", "Prends « Jamais recherché ».", "Use “Never wanted”."},
                                           {"player.health", "Prends « Soigner ».", "Use “Heal”."},                       {"player.proofs", "Prends « God mode ».", "Use “God mode”."},
                                           {"player.entitygravity", "Prends « Sans gravité ».", "Use “No gravity”."},     {"veh.neuf", "Prends « Réparer le véhicule ».", "Use “Repair the vehicle”."},
                                           {"weapon.setammo", "Prends « Toutes les munitions ».", "Use “All ammo”."},     {"weapon.ammotype", "Prends « Toutes les munitions ».", "Use “All ammo”."},
                                           {"arme.munitions", "Prends « Toutes les munitions ».", "Use “All ammo”."},     {"weapon.give", "Prends « Toutes les armes ».", "Use “Every weapon”."},
                                           {"weapon.equip", "Prends « Toutes les armes ».", "Use “Every weapon”."},       {"arme.", "Prends « Toutes les armes ».", "Use “Every weapon”."},
                                           {"tp.", "« Amener » est dans « Actions de l'hôte ».", "“Bring” is in “Host actions”."}};
        const char* mieux = Dit("Choisis « Moi » pour t'en servir.", "Choose “Me” to use it.");
        for (const Mieux& m : kMieux) if (id.starts_with(m.debut)) { mieux = Dit(m.fr, m.en); break; }
        f_.Dire(F::Info, nom + Dit(" : ça ne se règle pas chez un autre. ", ": it cannot be set for someone else. ") + mieux);
        return true;
    }

    // Chez l'hote : son nombre a lui, pour ceux qui valent pour tous (l'heure qui passe plus vite). Pas un nombre : il n'y a pas touche.
    float LeMien(std::size_t k) const {
        const Feature* const f = f_.t_.Find(std::string(hnh_online::pouvoirs::kNombres[k].id));
        return f && f->available && f->change && !f->accordee ? (f->kind == Kind::Float ? f->f : static_cast<float>(f->i)) : std::nanf("");
    }
    // Chez celui qui recoit : un nombre vient de changer. La vitesse de l'heure est a tous : elle ne se dit pas.
    void NombreChange(std::size_t k, bool oui) {
        namespace po = hnh_online::pouvoirs;
        const std::string id(po::kNombres[k].id);
        const Feature* const f = f_.t_.Find(id);
        const Fiche* const x = f_.LaFiche(id);
        if (po::kNombres[k].monde || !f || !x) return;
        if (Depasser()) return Effet(EnCours());
        Effet(f_.Nom(id) + Dit(" : ", ": ") + (oui ? f_.Ecrit(*f, *x) : std::string(Dit("comme avant", "as before"))) + ".");
    }

    bool pourMoi_ = true, passe_ = false;
    std::vector<std::uint32_t> pourListe_;  // ce que la liste « Pour » montrait
    static_assert([] {  // ce que l'hote peut demander, le menu doit savoir le faire : les memes noms des deux cotes
        for (const auto& t : hnh_online::pouvoirs::kTenues) if (!t.id.empty() && std::find(std::begin(Trainer::kTenus), std::end(Trainer::kTenus), t.id) == std::end(Trainer::kTenus)) return false;
        for (const auto& t : hnh_online::pouvoirs::kNombres) if (std::find(std::begin(Trainer::kRegles), std::end(Trainer::kRegles), t.id) == std::end(Trainer::kRegles)) return false;
        for (const auto& t : hnh_online::pouvoirs::kCoups) if (std::find(std::begin(Trainer::kDonnes), std::end(Trainer::kDonnes), t.id) == std::end(Trainer::kDonnes)) return false;
        return true;
    }());
