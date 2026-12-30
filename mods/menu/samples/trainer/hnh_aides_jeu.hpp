// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les petites aides de la page « Favoris », cote jeu : rappeler son dernier vehicule, garder un vehicule prefere, le remettre a
// neuf d'un seul coup, revenir d'ou l'on s'est teleporte. Uniquement des fonctions du jeu dont le menu se servait deja. Lu a la fin de
// trainer.hpp : ce sont des morceaux de la classe Trainer. Le reste des aides : hnh_aides.hpp.
#pragma once
#include "hnh_noms.hpp"
#include "hnh_vehicules.hpp"

namespace trainer {

// A chaque image, fenetre ouverte ou fermee : quelques comparaisons quand il n'y a rien a suivre.
inline void Trainer::SuivreAides() {
    if (Valid(aides.fige) && ctx_.nowMs - aides.figeA >= 1500) {  // l'endroit a eu le temps d'arriver
        if ((!exists_("DOES_ENTITY_EXIST") || Existe(aides.fige)) && !Find("tp.noclip")->on && !Find("player.freeze")->on) A::FREEZE_ENTITY_POSITION(aides.fige, false);
        aides.fige = Ref{};
    }
    if (!Valid(ctx_.ped)) return;
    if (ctx_.inVehicle && !Same(ctx_.veh, aides.vu)) {
        aides.vu = ctx_.veh;
        aides.dernier = exists_("GET_ENTITY_MODEL") ? ModelOf(ctx_.veh) : 0;
    }
    if (aides.guette && ctx_.nowMs - aides.guetteA >= 250) {  // une teleportation vient d'etre demandee : a-t-elle eu lieu ?
        const bool parti = Dist2(A::GET_ENTITY_COORDS(ctx_.Target(), true), aides.avant.ou) > 25.0f * 25.0f;
        if (parti) aides.depart = aides.avant;
        if (parti || ctx_.nowMs - aides.guetteA >= 5000) aides.guette = false;
    }
}

// Ou est le joueur. Le milieu d'une voiture est plus bas que celui d'un homme : repris a pied, il aurait les pieds dans le sol (comme tp.save).
inline Trainer::Endroit Trainer::Ici() const {
    Endroit e{A::GET_ENTITY_COORDS(ctx_.Target(), true), A::GET_ENTITY_HEADING(ctx_.Target()), true};
    if (ctx_.inVehicle) e.ou.z += 0.5f;
    return e;
}

// Juste avant une teleportation. Un refus (pas de point sur la carte, un endroit libre) ne fait pas oublier le depart d'avant.
inline void Trainer::NoterDepart(const std::string& id) {
    const Feature* f = Find(id);
    if (!f || f->kind != Kind::Action || id == "tp.retour" || id == "tp.save" || id == "tp.fill" || !Valid(ctx_.ped) || !exists_("GET_ENTITY_COORDS") || !exists_("GET_ENTITY_HEADING")) return;
    aides.avant = Ici();
    aides.guette = true;
    aides.guetteA = ctx_.nowMs;
}

// A combien de metres d'ici ; -1 : on ne sait pas.
inline float Trainer::Loin(const Vec3& p) const {
    return Valid(ctx_.ped) && exists_("GET_ENTITY_COORDS") ? std::sqrt(Dist2(A::GET_ENTITY_COORDS(ctx_.Target(), true), p)) : -1.0f;
}

// Le nom d'un modele de vehicule, mot pour mot celui de la liste des vehicules (toutes categories) ; vide sans modele.
inline std::string Trainer::NomDuModele(ModelKey m) {
    namespace v = hnh::vehicules;
    if (!m) return {};
    for (const v::Parc::Modele& x : parc_.Tous())
        if (x.cle == m) return v::Parc::Nom(x);
    if (const v::FicheVehicule* f = v::FicheDe(m)) return hnh::Dit(f->fr, f->en ? f->en : f->fr);  // connu, mais pas dans la liste du joueur
    return hnh::Dit("Gardé (sans nom connu)", "Kept (no known name)");
}

inline void Trainer::AidesDuJeu() {
    using C = Category;
    using hnh::Dit;
    // Un vehicule de ce modele devant soi. L'apparition, son tour dans la file et ses reponses sont celles de la page « Véhicules ».
    const auto pareil = [this](ModelKey m) {
        const Feature* s = Find("spawn.vehicle");
        if (!s->available || (s->blocked && !settings.runBlocked)) return Notify(Dit("Cette version du jeu ne sait pas faire apparaître de véhicule : rien n'est venu.", "This version of the game cannot spawn a vehicle: nothing came."));
        Creer({SHVI_ENTITY_VEHICLE, m});
    };
    const std::vector<const char*> bouger = {"SET_ENTITY_COORDS_NO_OFFSET", "SET_ENTITY_HEADING", "GET_ENTITY_COORDS", "GET_ENTITY_HEADING", "GET_ENTITY_FORWARD_VECTOR"};

    Action(C::Vehicle, "veh.appeler", "Call my last vehicle", bouger, [this, pareil](Ctx& c, Feature&) {
        if (c.inVehicle) return Notify(Dit("Tu es déjà dans un véhicule : descends d'abord.", "You are already in a vehicle: get out first."));
        if (!aides.dernier && !Existe(aides.vu)) return Notify(Dit("Monte d'abord une fois dans un véhicule : c'est lui qui viendra.", "Get in a vehicle once first: that is the one that will come."));
        const bool la = Existe(aides.vu) && !(exists_("IS_ENTITY_DEAD") && A::IS_ENTITY_DEAD(aides.vu));
        if (!la) return pareil(aides.dernier);  // le jeu l'a enleve, ou il a brule : un pareil
        Vec3 ou = Place(c, SHVI_ENTITY_VEHICLE);
        if (!PlaceDuVehicule(c, aides.dernier, ou)) return;  // un bateau : il faut de l'eau devant, et c'est dit
        A::SET_ENTITY_COORDS_NO_OFFSET(aides.vu, ou, false, false, false, -1.0f);
        A::SET_ENTITY_HEADING(aides.vu, A::GET_ENTITY_HEADING(c.ped));
        const bool flotte = hnh::vehicules::LeMilieu(aides.dernier, exists_) == hnh::vehicules::Milieu::kEau;
        if (!flotte && exists_("SET_VEHICLE_ON_GROUND_PROPERLY")) A::SET_VEHICLE_ON_GROUND_PROPERLY(aides.vu, true, 0, false);
        Notify(Dit("Ton dernier véhicule est devant toi.", "Your last vehicle is in front of you."));
    }).fresh = true;

    Action(C::Vehicle, "veh.preferee", "Spawn my favourite vehicle", {"VI_CREATE_VEHICLE_ASYNC", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"}, [this, pareil](Ctx&, Feature&) {
        if (!aides.preferee) return Notify(Dit("Garde d'abord un véhicule : monte dedans, puis « Garder celui-ci ».", "Keep a vehicle first: get in, then \"Keep this one\"."));
        pareil(aides.preferee);
    }).fresh = true;
    Action(C::Vehicle, "veh.garderpreferee", "Keep this vehicle as my favourite", {"GET_ENTITY_MODEL"}, [this](Ctx& c, Feature&) {
        const ModelKey m = c.inVehicle ? ModelOf(c.veh) : aides.dernier;
        if (!m) return Notify(Dit("Monte d'abord dans le véhicule que tu veux garder.", "Get in the vehicle you want to keep first."));
        aides.preferee = m;
        Notify(Dit("Véhicule préféré : ", "Favourite vehicle: ") + NomDuModele(m) + ".");
    }).fresh = true;

    // Reparer, laver, remettre sur ses roues : les trois lignes de la page « Véhicules », l'une apres l'autre. A pied aussi, pour le
    // vehicule d'a cote : celui dont on vient de sortir parce qu'il est sur le toit.
    Action(C::Vehicle, "veh.neuf", "Good as new: repair, wash, back on its wheels", {"SET_VEHICLE_FIXED", "SET_VEHICLE_DIRT_LEVEL", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
        Ctx v = c;
        if (!c.inVehicle && Existe(aides.vu) && Dist2(A::GET_ENTITY_COORDS(aides.vu, false), A::GET_ENTITY_COORDS(c.ped, true)) <= 40.0f * 40.0f) {
            v.veh = aides.vu;
            v.inVehicle = true;
        }
        if (!v.inVehicle) return Notify(Dit("Monte d'abord dans un véhicule, ou approche-toi du dernier que tu as pris.", "Get in a vehicle first, or get close to the last one you took."));
        const bool droit = exists_("GET_ENTITY_UPRIGHT_VALUE") && A::GET_ENTITY_UPRIGHT_VALUE(v.veh) > 0.7f;
        const bool roule = exists_("GET_ENTITY_SPEED") && A::GET_ENTITY_SPEED(v.veh) > 3.0f;
        for (const char* id : {"veh.repair", "veh.clean", "veh.flip"}) {
            Feature* f = Find(id);
            if (!f->available || (f->id == "veh.flip" && (droit || roule))) continue;  // en route, ou deja sur ses roues : ne pas le secouer
            f->run(v, *f);
        }
        Notify(Dit("Véhicule comme neuf : réparé et lavé", "Vehicle good as new: repaired and washed") + std::string(droit || roule ? "." : Dit(", sur ses roues.", ", on its wheels.")));
    }).fresh = true;

    Action(C::Teleport, "tp.retour", "Back to where I was", bouger, [this](Ctx& c, Feature&) {
        if (!aides.depart.su) return Notify(Dit("Téléporte-toi d'abord : ce bouton te ramène d'où tu viens.", "Teleport first: this button takes you back to where you came from."));
        const Endroit ici = Ici(), la = aides.depart;
        const float loin = std::sqrt(Dist2(ici.ou, la.ou));
        ground_.active = false;  // un point GPS cherchait encore son sol
        MoveExact(c, la.ou);
        A::SET_ENTITY_HEADING(c.Target(), la.cap);
        if (exists_("FREEZE_ENTITY_POSITION")) {  // loin, le decor n'est pas encore la : tenu en place le temps qu'il arrive
            aides.fige = c.Target();
            aides.figeA = loin > 150.0f ? c.nowMs : c.nowMs - 1500;
            if (loin > 150.0f) A::FREEZE_ENTITY_POSITION(aides.fige, true);
        }
        aides.depart = ici;  // le meme bouton refait le chemin dans l'autre sens
        aides.guette = false;
        Notify(Dit("Te revoilà, ", "Back you are, ") + hnh::Mesure(std::round(loin), 0, "m") + Dit(" plus loin. Le même bouton refait le chemin.", " away. The same button takes you the other way."));
    }).fresh = true;
}

}  // namespace trainer
