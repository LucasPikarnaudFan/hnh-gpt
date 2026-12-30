// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la page « Garage » du menu (incluse par trainer.hpp) : changer les pieces de la voiture sur place, sans aller au garage.
//
// Dans ce jeu une voiture porte des PIECES, rangees par EMPLACEMENT (pare-chocs, capot, freins, motif...), toutes designees par une
// empreinte. Le menu n'en invente aucune : ce que CETTE voiture accepte est lu dans les tables du jeu (HNH_GARAGE_PARTS,
// src/games/gta6/hnh_garage.h), et seules ces pieces-la, ou celle d'origine, peuvent partir. Lire la piece montee, monter et enlever
// se font par les trois fonctions dont les scripts du jeu se servent. Le jeu change la piece un peu plus tard : on relit, et on ne dit
// « c'est fait » que s'il l'a fait.
//
// La COULEUR est une piece aussi : sa peinture. La ligne « Couleur » montre les peintures qui se montent a l'endroit de celle que la
// voiture porte (HNH_GARAGE_PAINTS), et les pose comme les autres pieces. Les VERSIONS toutes faites du modele (« Chameleon Elegy »,
// « Lowrider Caddy »...) changent couleurs et pieces ensemble : le menu les traite comme un emplacement de plus.
//
// Un emplacement que le jeu designe par un mot connu a un vrai nom ; un autre est « Piece speciale 1 », et son empreinte va au
// journal, pour pouvoir lui donner un nom plus tard. Les rangees changent avec la voiture : elles ne sont pas dans hnh_textes.hpp.
#pragma once
#include "hnh_garage_versions.hpp"
#include "hnh_langue.hpp"

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <functional>
#include <map>
#include <string>
#include <utility>
#include <vector>

namespace trainer::hnh {

namespace garage {

// Une piece acceptee : la meme que dans src/games/gta6/hnh_garage.h (un essai les compare).
struct Piece { std::uint32_t emplacement = 0, piece = 0, sorte = 0, nom = 0, ligne = 0; };
// Une peinture qui irait sur cette voiture, et sa couleur (0 : pas lue). La meme que dans hnh_garage.h.
struct Peinture { std::uint32_t emplacement = 0, piece = 0, couleur = 0; };

enum class Rayonnage { Performance, Carrosserie, Roues, Peinture, Vitres, Lumieres, Plaque, Interieur, Klaxon, Equipement, Autres, kCombien };
struct NomDeRayon { const char* fr; const char* en; };
inline constexpr NomDeRayon kRayons[] = {
    {"Performance", "Performance"}, {"Carrosserie", "Bodywork"}, {"Roues", "Wheels"}, {"Peinture et motifs", "Paint and liveries"}, {"Vitres", "Windows"},
    {"Lumières", "Lights"}, {"Plaque", "Number plate"}, {"Intérieur", "Interior"}, {"Klaxon", "Horn"}, {"Équipement", "Equipment"}, {"Autres pièces", "Other parts"}};
static_assert(std::size(kRayons) == static_cast<std::size_t>(Rayonnage::kCombien));

// Le mot du jeu (son empreinte est celle de l'emplacement), son nom, et ce qu'on peut en faire.
enum : unsigned { kNiveaux = 1,  // les pieces se suivent par niveau
                  kSans = 2,     // peut rester vide : enlever ne laisse pas un trou dans la voiture
                  kKit = 4,      // du meme rang que les autres d'un kit, au hasard
                  kTirage = 8 }; // « au hasard » y touche
struct Emplacement { const char* mot; Rayonnage ou; const char* fr; const char* en; unsigned quoi; };
inline constexpr Emplacement kEmplacements[] = {
    {"engine", Rayonnage::Performance, "Moteur", "Engine", kNiveaux}, {"engines", Rayonnage::Performance, "Moteur", "Engine", kNiveaux},
    {"brake", Rayonnage::Performance, "Freins", "Brakes", kNiveaux}, {"brakes", Rayonnage::Performance, "Freins", "Brakes", kNiveaux},
    {"transmission", Rayonnage::Performance, "Transmission", "Transmission", kNiveaux}, {"gearbox", Rayonnage::Performance, "Boîte de vitesses", "Gearbox", kNiveaux},
    {"drivetrain", Rayonnage::Performance, "Transmission", "Drivetrain", kNiveaux}, {"clutch", Rayonnage::Performance, "Embrayage", "Clutch", kNiveaux},
    {"suspension", Rayonnage::Performance, "Suspension", "Suspension", 0},
    {"boost", Rayonnage::Performance, "Turbo", "Turbo", kNiveaux}, {"turbo", Rayonnage::Performance, "Turbo", "Turbo", kNiveaux},
    {"nitrous", Rayonnage::Performance, "Nitro", "Nitrous", kNiveaux}, {"nitro", Rayonnage::Performance, "Nitro", "Nitrous", kNiveaux},
    {"armor", Rayonnage::Performance, "Blindage", "Armour", kNiveaux}, {"armour", Rayonnage::Performance, "Blindage", "Armour", kNiveaux},
    {"body_armour", Rayonnage::Performance, "Blindage", "Armour", kNiveaux | kSans}, {"tyre_armour", Rayonnage::Performance, "Pneus blindés", "Armoured tyres", kNiveaux | kSans},
    {"body_kit", Rayonnage::Carrosserie, "Kit de carrosserie", "Body kit", kSans},
    {"bumper_f", Rayonnage::Carrosserie, "Pare-chocs avant", "Front bumper", kKit | kTirage}, {"bumper_r", Rayonnage::Carrosserie, "Pare-chocs arrière", "Rear bumper", kKit | kTirage},
    {"bumper", Rayonnage::Carrosserie, "Pare-chocs", "Bumper", kKit | kTirage}, {"skirts", Rayonnage::Carrosserie, "Bas de caisse", "Side skirts", kKit | kTirage},
    {"skirt", Rayonnage::Carrosserie, "Bas de caisse", "Side skirts", kKit | kTirage}, {"sideskirts", Rayonnage::Carrosserie, "Bas de caisse", "Side skirts", kKit | kTirage},
    {"spoiler", Rayonnage::Carrosserie, "Aileron", "Spoiler", kSans | kTirage}, {"spoilers", Rayonnage::Carrosserie, "Aileron", "Spoiler", kSans | kTirage},
    {"bonnet", Rayonnage::Carrosserie, "Capot", "Bonnet", kKit | kTirage}, {"hood", Rayonnage::Carrosserie, "Capot", "Bonnet", kKit | kTirage},
    {"roof", Rayonnage::Carrosserie, "Toit", "Roof", kTirage}, {"roof_spoiler", Rayonnage::Carrosserie, "Aileron de toit", "Roof spoiler", kSans},
    {"spoiler_tips", Rayonnage::Carrosserie, "Bouts d'aileron", "Spoiler tips", kSans}, {"skirt_splitter", Rayonnage::Carrosserie, "Lames de bas de caisse", "Skirt splitters", kSans | kKit | kTirage},
    {"wing_l", Rayonnage::Carrosserie, "Aile gauche", "Left wing", 0}, {"wing_r", Rayonnage::Carrosserie, "Aile droite", "Right wing", 0}, {"wings", Rayonnage::Carrosserie, "Ailes", "Wings", 0},
    {"doors_front", Rayonnage::Carrosserie, "Portes avant", "Front doors", 0}, {"doors_rear", Rayonnage::Carrosserie, "Portes arrière", "Rear doors", 0},
    {"wing_mirrors", Rayonnage::Carrosserie, "Rétroviseurs", "Mirrors", 0}, {"grill", Rayonnage::Carrosserie, "Calandre", "Grille", kKit | kTirage},
    {"grille", Rayonnage::Carrosserie, "Calandre", "Grille", kKit | kTirage}, {"exhaust", Rayonnage::Carrosserie, "Échappement", "Exhaust", kTirage},
    {"exhausts", Rayonnage::Carrosserie, "Échappement", "Exhaust", kTirage}, {"boot", Rayonnage::Carrosserie, "Coffre", "Boot", kKit | kTirage},
    {"trunk", Rayonnage::Carrosserie, "Coffre", "Boot", kKit | kTirage}, {"mirror", Rayonnage::Carrosserie, "Rétroviseurs", "Mirrors", kTirage},
    {"mirrors", Rayonnage::Carrosserie, "Rétroviseurs", "Mirrors", kTirage}, {"fender", Rayonnage::Carrosserie, "Ailes", "Fenders", kKit | kTirage},
    {"fenders", Rayonnage::Carrosserie, "Ailes", "Fenders", kKit | kTirage}, {"fender_f", Rayonnage::Carrosserie, "Ailes avant", "Front fenders", kKit | kTirage},
    {"fender_r", Rayonnage::Carrosserie, "Ailes arrière", "Rear fenders", kKit | kTirage}, {"arch_covers", Rayonnage::Carrosserie, "Passages de roue", "Wheel arches", kKit | kTirage},
    {"splitter", Rayonnage::Carrosserie, "Lame avant", "Splitter", kSans | kKit | kTirage}, {"diffuser", Rayonnage::Carrosserie, "Diffuseur", "Diffuser", kSans | kKit | kTirage},
    {"canards", Rayonnage::Carrosserie, "Déflecteurs", "Canards", kSans | kKit | kTirage}, {"bullbar", Rayonnage::Carrosserie, "Pare-buffle", "Bull bar", kSans},
    {"snorkel", Rayonnage::Carrosserie, "Prise d'air haute", "Snorkel", kSans}, {"doors", Rayonnage::Carrosserie, "Portes", "Doors", 0},
    {"chassis", Rayonnage::Carrosserie, "Châssis", "Chassis", 0}, {"body", Rayonnage::Carrosserie, "Carrosserie", "Body", 0}, {"bodykit", Rayonnage::Carrosserie, "Kit complet", "Body kit", kTirage},
    {"sidesteps", Rayonnage::Carrosserie, "Marchepieds", "Side steps", kSans}, {"sidestep_l", Rayonnage::Carrosserie, "Marchepied gauche", "Left side step", kSans},
    {"sidestep_r", Rayonnage::Carrosserie, "Marchepied droit", "Right side step", kSans}, {"mudflaps_f", Rayonnage::Carrosserie, "Bavettes avant", "Front mud flaps", kSans},
    {"mudflaps_r", Rayonnage::Carrosserie, "Bavettes arrière", "Rear mud flaps", kSans}, {"aerial_mounts", Rayonnage::Carrosserie, "Antennes", "Aerials", kSans},
    {"badges", Rayonnage::Carrosserie, "Logos", "Badges", kSans}, {"exhaust_audio", Rayonnage::Carrosserie, "Son de l'échappement", "Exhaust sound", 0},
    {"roof_accessories", Rayonnage::Carrosserie, "Accessoires de toit", "Roof accessories", kSans}, {"roof_extras", Rayonnage::Carrosserie, "Équipement de toit", "Roof equipment", kSans},
    {"boot_accessories", Rayonnage::Carrosserie, "Accessoires de coffre", "Boot accessories", kSans}, {"bonnet_accessories", Rayonnage::Carrosserie, "Accessoires de capot", "Bonnet accessories", kSans},
    {"bumper_f_accessories", Rayonnage::Carrosserie, "Accessoires de pare-chocs avant", "Front bumper accessories", kSans},
    {"bumper_r_accessories", Rayonnage::Carrosserie, "Accessoires de pare-chocs arrière", "Rear bumper accessories", kSans}, {"bullbar_extras", Rayonnage::Carrosserie, "Accessoires de pare-buffle", "Bull bar accessories", kSans},
    {"truckbed_accessories", Rayonnage::Carrosserie, "Accessoires de benne", "Truck bed accessories", kSans}, {"truckbed_extras", Rayonnage::Carrosserie, "Équipement de benne", "Truck bed equipment", kSans},
    {"toolbox_l", Rayonnage::Carrosserie, "Coffre à outils gauche", "Left toolbox", kSans}, {"toolbox_r", Rayonnage::Carrosserie, "Coffre à outils droit", "Right toolbox", kSans},
    {"cargo_container", Rayonnage::Carrosserie, "Conteneur", "Container", kSans},
    {"bike_mudguard_f", Rayonnage::Carrosserie, "Garde-boue avant", "Front mudguard", 0}, {"bike_mudguard_r", Rayonnage::Carrosserie, "Garde-boue arrière", "Rear mudguard", 0},
    {"bike_forks", Rayonnage::Carrosserie, "Fourche", "Forks", 0}, {"bike_handlebars", Rayonnage::Carrosserie, "Guidon", "Handlebars", 0}, {"bike_windshield", Rayonnage::Carrosserie, "Bulle", "Windshield", kSans},
    {"bike_sissybar", Rayonnage::Carrosserie, "Dossier de selle", "Sissy bar", kSans}, {"bike_rear_extras", Rayonnage::Carrosserie, "Arrière de la moto", "Rear of the bike", kSans},
    {"bike_fairing_front", Rayonnage::Carrosserie, "Carénage avant", "Front fairing", 0}, {"bike_fairing_rear", Rayonnage::Carrosserie, "Carénage arrière", "Rear fairing", 0},
    {"rollcage", Rayonnage::Interieur, "Arceau", "Roll cage", kSans}, {"trim", Rayonnage::Carrosserie, "Finitions", "Trim", kTirage},
    {"truckbed", Rayonnage::Carrosserie, "Benne", "Truck bed", 0}, {"accessories", Rayonnage::Carrosserie, "Accessoires", "Accessories", kSans},
    {"propset_exterior", Rayonnage::Carrosserie, "Décoration extérieure", "Outside decoration", kSans}, {"cargo", Rayonnage::Carrosserie, "Chargement", "Cargo", kSans},
    {"rims", Rayonnage::Roues, "Jantes", "Rims", kTirage}, {"rim", Rayonnage::Roues, "Jantes", "Rims", kTirage}, {"wheel", Rayonnage::Roues, "Roues", "Wheels", kTirage},
    {"wheels", Rayonnage::Roues, "Roues", "Wheels", kTirage}, {"wheel_f", Rayonnage::Roues, "Roues avant", "Front wheels", 0}, {"wheel_r", Rayonnage::Roues, "Roues arrière", "Rear wheels", 0},
    {"tyre", Rayonnage::Roues, "Pneus", "Tyres", 0}, {"tyres", Rayonnage::Roues, "Pneus", "Tyres", 0}, {"tire", Rayonnage::Roues, "Pneus", "Tyres", 0}, {"tires", Rayonnage::Roues, "Pneus", "Tyres", 0},
    {"rims_front", Rayonnage::Roues, "Jantes avant", "Front rims", kSans}, {"rims_rear", Rayonnage::Roues, "Jantes arrière", "Rear rims", kSans}, {"tyres_rear", Rayonnage::Roues, "Pneus arrière", "Rear tyres", kSans},
    {"tyres_tread", Rayonnage::Roues, "Dessin des pneus", "Tyre tread", 0}, {"tyres_tread_rear", Rayonnage::Roues, "Dessin des pneus arrière", "Rear tyre tread", kSans},
    {"tyres_sidewall_sticker", Rayonnage::Roues, "Marque sur les pneus", "Tyre lettering", kSans}, {"tyres_tread_sticker", Rayonnage::Roues, "Bande de couleur des pneus", "Tyre colour band", kSans},
    {"spare_wheels", Rayonnage::Roues, "Roue de secours", "Spare wheel", kSans}, {"calipers", Rayonnage::Roues, "Étriers avant", "Front calipers", 0}, {"calipers_front", Rayonnage::Roues, "Étriers", "Calipers", 0},
    {"calipers_rear", Rayonnage::Roues, "Étriers arrière", "Rear calipers", 0}, {"calipers_sticker", Rayonnage::Roues, "Marque sur les étriers", "Caliper lettering", kSans},
    {"hubcap", Rayonnage::Roues, "Enjoliveurs", "Hubcaps", kSans | kTirage}, {"smoke", Rayonnage::Roues, "Fumée des pneus", "Tyre smoke", 0},
    {"livery", Rayonnage::Peinture, "Motif", "Livery", kSans | kTirage}, {"wrap", Rayonnage::Peinture, "Habillage", "Wrap", kSans | kTirage},
    {"paint", Rayonnage::Peinture, "Peinture", "Paint", kTirage}, {"paintjob", Rayonnage::Peinture, "Peinture", "Paint job", kTirage}, {"respray", Rayonnage::Peinture, "Peinture", "Respray", kTirage},
    {"color", Rayonnage::Peinture, "Couleur", "Colour", kTirage}, {"colour", Rayonnage::Peinture, "Couleur", "Colour", kTirage}, {"tint", Rayonnage::Peinture, "Teinte", "Tint", kTirage},
    {"color_primary", Rayonnage::Peinture, "Couleur principale", "Main colour", kTirage}, {"color_secondary", Rayonnage::Peinture, "Deuxième couleur", "Second colour", kTirage},
    {"primary", Rayonnage::Peinture, "Couleur principale", "Main colour", kTirage}, {"secondary", Rayonnage::Peinture, "Deuxième couleur", "Second colour", kTirage},
    {"finish", Rayonnage::Peinture, "Matière", "Finish", kTirage}, {"decal", Rayonnage::Peinture, "Autocollants", "Decals", kSans | kTirage},
    {"decals", Rayonnage::Peinture, "Autocollants", "Decals", kSans | kTirage}, {"livery_roof", Rayonnage::Peinture, "Motif du toit", "Roof livery", kSans},
    {"livery_bumper_f", Rayonnage::Peinture, "Motif du pare-chocs avant", "Front bumper livery", kSans}, {"livery_bumper_r", Rayonnage::Peinture, "Motif du pare-chocs arrière", "Rear bumper livery", kSans},
    {"sticker", Rayonnage::Peinture, "Autocollant", "Sticker", kSans}, {"badges_sticker", Rayonnage::Peinture, "Logo autocollant", "Badge sticker", kSans},
    {"stickers_windscreen_front", Rayonnage::Peinture, "Bandeau de pare-brise", "Windscreen banner", kSans}, {"stickers_windscreen_rear", Rayonnage::Peinture, "Autocollants de lunette arrière", "Rear window stickers", kSans},
    {"stickers_windows_side", Rayonnage::Peinture, "Autocollants de vitres", "Side window stickers", kSans}, {"stickers_bumper_front", Rayonnage::Peinture, "Autocollants de pare-chocs avant", "Front bumper stickers", kSans},
    {"stickers_bumper_rear", Rayonnage::Peinture, "Autocollants de pare-chocs arrière", "Rear bumper stickers", kSans}, {"stickers_tailgate", Rayonnage::Peinture, "Autocollants de hayon", "Tailgate stickers", kSans},
    {"stickers_headlight", Rayonnage::Peinture, "Autocollants de phares", "Headlight stickers", kSans}, {"spoiler_stickers", Rayonnage::Peinture, "Autocollants d'aileron", "Spoiler stickers", kSans},
    {"mudflaps_stickers", Rayonnage::Peinture, "Autocollants de bavettes", "Mud flap stickers", kSans}, {"stickers_graffiti", Rayonnage::Peinture, "Graffitis", "Graffiti", kSans},
    {"stickers_outboard", Rayonnage::Peinture, "Autocollants de moteur hors-bord", "Outboard motor stickers", kSans}, {"dirt", Rayonnage::Peinture, "Saleté", "Dirt", kSans}, {"wear", Rayonnage::Peinture, "Usure", "Wear", kSans},
    {"window", Rayonnage::Vitres, "Vitres", "Windows", 0}, {"windows", Rayonnage::Vitres, "Vitres", "Windows", 0}, {"windscreen", Rayonnage::Vitres, "Pare-brise", "Windscreen", 0},
    {"window_tint", Rayonnage::Vitres, "Vitres teintées", "Tinted windows", kSans | kTirage}, {"windowtint", Rayonnage::Vitres, "Vitres teintées", "Tinted windows", kSans | kTirage},
    {"headlight", Rayonnage::Lumieres, "Phares", "Headlights", kTirage}, {"headlights", Rayonnage::Lumieres, "Phares", "Headlights", kTirage}, {"lights", Rayonnage::Lumieres, "Phares", "Lights", kTirage},
    {"xenon", Rayonnage::Lumieres, "Phares xénon", "Xenon lights", kSans | kTirage}, {"taillight", Rayonnage::Lumieres, "Feux arrière", "Tail lights", kTirage},
    {"taillights", Rayonnage::Lumieres, "Feux arrière", "Tail lights", kTirage}, {"neon", Rayonnage::Lumieres, "Néons", "Neons", kSans | kTirage}, {"neons", Rayonnage::Lumieres, "Néons", "Neons", kSans | kTirage},
    {"underglow", Rayonnage::Lumieres, "Néons", "Underglow", kSans | kTirage}, {"lightbar", Rayonnage::Lumieres, "Barre de feux", "Light bar", kSans}, {"foglights", Rayonnage::Lumieres, "Antibrouillards", "Fog lights", kSans},
    {"lights_front", Rayonnage::Lumieres, "Phares en plus à l'avant", "Extra front lights", kSans}, {"lights_roof", Rayonnage::Lumieres, "Phares de toit", "Roof lights", kSans},
    {"lights_truckbed", Rayonnage::Lumieres, "Phares de benne", "Truck bed lights", kSans}, {"lights_rims", Rayonnage::Lumieres, "Lumières des jantes", "Rim lights", kSans},
    {"light_tint_front", Rayonnage::Lumieres, "Teinte des phares", "Headlight tint", kSans}, {"light_tint_rear", Rayonnage::Lumieres, "Teinte des feux arrière", "Tail light tint", kSans},
    {"indicator_tint_front", Rayonnage::Lumieres, "Teinte des clignotants avant", "Front indicator tint", kSans}, {"indicator_tint_rear", Rayonnage::Lumieres, "Teinte des clignotants arrière", "Rear indicator tint", kSans},
    {"searchlight", Rayonnage::Lumieres, "Projecteur", "Searchlight", kSans},
    {"plate", Rayonnage::Plaque, "Plaque", "Number plate", 0}, {"plates", Rayonnage::Plaque, "Plaques", "Number plates", 0}, {"license_plate", Rayonnage::Plaque, "Plaque", "Number plate", 0},
    {"licenseplate", Rayonnage::Plaque, "Plaque", "Number plate", 0}, {"plate_frame", Rayonnage::Plaque, "Cadre de plaque", "Plate frame", kSans},
    {"plate_front_rear", Rayonnage::Plaque, "Modèle de plaque", "Plate design", 0}, {"plate_base", Rayonnage::Plaque, "Support de plaque", "Plate holder", 0}, {"plate_front", Rayonnage::Plaque, "Plaque avant", "Front plate", kSans},
    {"interior", Rayonnage::Interieur, "Intérieur", "Interior", 0}, {"seat", Rayonnage::Interieur, "Sièges", "Seats", 0}, {"seats", Rayonnage::Interieur, "Sièges", "Seats", 0},
    {"seat_lf", Rayonnage::Interieur, "Siège avant gauche", "Front left seat", 0}, {"seat_rf", Rayonnage::Interieur, "Siège avant droit", "Front right seat", 0},
    {"steering_wheel", Rayonnage::Interieur, "Volant", "Steering wheel", 0}, {"steering", Rayonnage::Interieur, "Volant", "Steering wheel", 0}, {"steering_stickers", Rayonnage::Interieur, "Autocollants du volant", "Steering wheel stickers", kSans},
    {"interior_rollcage", Rayonnage::Interieur, "Arceau", "Roll cage", kSans}, {"interior_accessories", Rayonnage::Interieur, "Accessoires", "Accessories", kSans}, {"interior_extras", Rayonnage::Interieur, "Équipement intérieur", "Inside equipment", kSans},
    {"interior_boot", Rayonnage::Interieur, "Intérieur du coffre", "Inside of the boot", kSans}, {"interior_dashcam", Rayonnage::Interieur, "Caméra de bord", "Dashcam", kSans},
    {"speakers", Rayonnage::Interieur, "Haut-parleurs", "Speakers", kSans}, {"dashboard", Rayonnage::Interieur, "Tableau de bord", "Dashboard", 0},
    {"propset_interior", Rayonnage::Interieur, "Décoration intérieure", "Inside decoration", kSans}, {"stereo", Rayonnage::Interieur, "Autoradio", "Stereo", 0},
    {"horn", Rayonnage::Klaxon, "Klaxon", "Horn", 0},
    {"alarm", Rayonnage::Equipement, "Alarme", "Alarm", kSans}, {"tracker", Rayonnage::Equipement, "Traqueur", "Tracker", kSans},
    {"integrated_tracker", Rayonnage::Equipement, "Traqueur intégré", "Built-in tracker", kSans}, {"advanced_tracker", Rayonnage::Equipement, "Traqueur avancé", "Advanced tracker", kSans},
    {"hydraulics", Rayonnage::Equipement, "Vérins", "Hydraulics", 0}, {"winch", Rayonnage::Equipement, "Treuil", "Winch", kSans},
};
// Celui-ci n'a pas de mot trouve, mais ses pieces sont des textes de plaque : leur seul effet (sorte 48) porte huit lettres.
inline constexpr std::uint32_t kNumeroDePlaque = 0xA622A940u;
inline constexpr Emplacement kLeNumeroDePlaque{"(numero de plaque)", Rayonnage::Plaque, "Numéro de plaque", "Plate number", 0};
inline const Emplacement* Connu(std::uint32_t cle) {
    static const auto* const connus = [] {
        auto* m = new std::map<std::uint32_t, const Emplacement*>();
        for (const Emplacement& e : kEmplacements) m->emplace(HashName32(e.mot), &e);
        m->emplace(kNumeroDePlaque, &kLeNumeroDePlaque);
        return m;
    }();
    const auto it = connus->find(cle);
    return it == connus->end() ? nullptr : it->second;
}

// Le nom d'une couleur : rouge dans l'octet bas, puis vert, puis bleu, et FF dans l'octet haut. Toute autre valeur : elle n'a pas ete
// lue (-1), et le choix garde son numero. Le rang rendu range les couleurs de la meme famille ensemble.
struct Famille { const char* fr; const char* en; const char* suite; };  // `suite` : le nom anglais apres « Dark » ou « Light »
inline constexpr Famille kFamilles[] = {
    {"Noir", "Black", "black"}, {"Gris", "Grey", "grey"}, {"Blanc", "White", "white"}, {"Rouge", "Red", "red"}, {"Orange", "Orange", "orange"}, {"Marron", "Brown", "brown"},
    {"Beige", "Beige", "beige"}, {"Jaune", "Yellow", "yellow"}, {"Vert", "Green", "green"}, {"Turquoise", "Turquoise", "turquoise"}, {"Bleu", "Blue", "blue"},
    {"Violet", "Purple", "purple"}, {"Rose", "Pink", "pink"}};
enum : int { kNoir, kGris, kBlanc, kRouge, kOrange, kMarron, kBeige, kJaune, kVert, kTurquoise, kBleu, kViolet, kRose };
inline int TeinteDe(std::uint32_t c) {
    if (c >> 24 != 0xFF) return -1;
    const int r = static_cast<int>(c & 0xFF), v = static_cast<int>(c >> 8 & 0xFF), b = static_cast<int>(c >> 16 & 0xFF);
    const int haut = std::max({r, v, b}), bas = std::min({r, v, b}), ecart = haut - bas;
    const auto nom = [](int famille, int ton) { return famille * 3 + ton; };  // ton : 0 fonce, 1 le nom seul, 2 clair
    if (haut < 32) return nom(kNoir, 1);
    if (ecart * 100 < haut * 12) return haut >= 230 ? nom(kBlanc, 1) : nom(kGris, haut < 90 ? 0 : haut < 170 ? 1 : 2);
    int angle = haut == r ? 60 * (v - b) / ecart : haut == v ? 120 + 60 * (b - r) / ecart : 240 + 60 * (r - v) / ecart;
    if (angle < 0) angle += 360;
    const int ton = haut < 110 ? 0 : bas > 120 ? 2 : 1;
    if (angle >= 15 && angle < 65 && ecart * 100 < haut * 45 && haut >= 150) return nom(kBeige, 1);
    if (angle < 15 || angle >= 345) return nom(kRouge, ton);
    if (angle < 42) return haut < 160 ? nom(kMarron, haut < 90 ? 0 : 1) : nom(kOrange, ton);
    if (angle < 68) return nom(kJaune, ton);
    if (angle < 160) return nom(kVert, ton);
    if (angle < 195) return nom(kTurquoise, ton);
    if (angle < 255) return nom(kBleu, ton);
    return angle < 290 ? nom(kViolet, ton) : nom(kRose, ton);
}
inline std::string NomDeTeinte(int teinte) {
    const Famille& f = kFamilles[teinte / 3];
    if (teinte % 3 == 1) return Dit(f.fr, f.en);
    return anglais ? std::string(teinte % 3 ? "Light " : "Dark ") + f.suite : f.fr + std::string(teinte % 3 ? " clair" : " foncé");
}

// Les fonctions du jeu et du noyau, telles quelles.
inline constexpr const char* kLireLaPiece = "_0x5F92584040AFFA8B";  // (vehicule, emplacement) -> la piece montee ; 0 : aucune ; -1 : pas un vehicule
inline constexpr const char* kMonter = "_0xF8D9720AB9633C40";       // (vehicule, piece) : la monte, a la place de celle du meme emplacement
inline constexpr const char* kEnlever = "_0xBAF45734DD937C4E";      // (vehicule, piece) : l'enleve, si elle est montee
// Trois facons de demander sa collection : celle dont l'atelier se sert, puis deux autres noms du vehicule. Seule la premiere est
// necessaire ; la table du jeu dit laquelle est la bonne.
inline constexpr const char* kCollections[] = {"_0x987CB4E695EEC1BF", "_0xB64AF11F02C23FA3", "_0x0B586D9EFBE0BE69"};

inline constexpr const char* kPoserVersion = "_0x6641A3E95C5A9BCF";  // (vehicule, version) : la pose si elle est de ce modele, sinon celle d'usine
inline constexpr std::uint32_t kVersion = 0xFFFFFFFEu;                 // l'emplacement de la version, pour ce menu

inline std::uint32_t Montee(const Ref& v, std::uint32_t emplacement) {
    if (emplacement == kVersion) return shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("HNH_GARAGE_VERSION"), v.lo, v.hi);
    const auto p = shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash(kLireLaPiece), v.lo, v.hi, emplacement);
    return p == 0xFFFFFFFFu ? 0 : p;
}
inline void Monter(const Ref& v, std::uint32_t piece) { shvi::invoke<void>(shvi::sdk::EngineHash(kMonter), v.lo, v.hi, piece); }
inline void Enlever(const Ref& v, std::uint32_t piece) { shvi::invoke<void>(shvi::sdk::EngineHash(kEnlever), v.lo, v.hi, piece); }
inline void PoserVersion(const Ref& v, std::uint32_t version) { shvi::invoke<void>(shvi::sdk::EngineHash(kPoserVersion), v.lo, v.hi, version); }
inline std::int32_t Versions(std::uint64_t modele, std::vector<std::uint32_t>& l) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GARAGE_VERSIONS"), modele, reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
}
inline std::int32_t Peintures(const Ref& v, std::vector<Peinture>& l) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GARAGE_PAINTS"), v.lo, v.hi, reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
}
// Toutes celles que ce vehicule accepte, par sa fiche d'usine (src/games/gta6/hnh_pieces.h) : aux emplacements que le menu sait nommer, et a
// tous ceux ou il en a une a lui. `ligne` : le groupe d'ou elle vient ; 0 : une piece a lui.
inline std::int32_t Acceptees(const Ref& v, std::vector<Piece>& l) {
    static const auto* const connus = [] {
        auto* c = new std::vector<std::uint32_t>();
        for (const Emplacement& e : kEmplacements) c->push_back(HashName32(e.mot));
        return c;
    }();
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GARAGE_FITS"), v.lo, v.hi, reinterpret_cast<std::uintptr_t>(connus->data()), static_cast<std::int32_t>(connus->size()),
                                      reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
}
inline std::uint32_t Collection(const char* nom, const Ref& v) { return shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash(nom), v.lo, v.hi); }
inline std::int32_t Liste(std::uint32_t collection, std::vector<Piece>& l) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GARAGE_PARTS"), collection, reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
}

// Ce que la fenetre montre : des rangees, dans des sections.
struct Rangee {
    std::string id;
    const char* genre;  // b bouton, t oui/non, c choix, i a lire
    std::string valeur, nom, aide;
    std::vector<std::string> choix;
};
struct Rayon { std::string nom; std::vector<Rangee> rangees; };

}  // namespace garage

class Garage {
public:
    // Une demande a la fois, relue jusqu'a trois secondes ; une voiture gardee reprend ses pieces une seconde et demie apres y etre monte.
    static constexpr std::uint32_t kEntreDeux = 60, kRelire = 200, kPatience = 3000, kAvantRemise = 1500, kRelireListe = 2000, kApresVersion = 1000;
    static constexpr std::size_t kVoitures = 8, kPieces = 4096, kModeles = 64, kVersionsAuPlus = 100, kPeintures = 4096, kCouleursAuPlus = 100, kNiveauxAuPlus = 8;

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;     // une fonction du jeu ou du noyau est-elle la ?
    std::function<bool()> occupe;                // un chargement, une cinematique
    std::function<bool(const Ref&)> vivante;     // ce vehicule existe-t-il encore ?
    std::uint32_t graine = 0;                    // du hasard ; les essais la fixent

    bool Pret() const {
        if (!existe) return false;
        for (const char* n : {"HNH_GARAGE_PARTS", garage::kLireLaPiece, garage::kMonter, garage::kEnlever, garage::kCollections[0]})
            if (!existe(n)) return false;
        return true;
    }

    // Pour ce qui part tout seul (hnh_traqueur.hpp) : au moindre doute, une mission est en cours. Le drapeau est relu chaque seconde par Suite.
    bool PeutEtreEnMission() const { return mission_ != 0; }

    // A chaque image. `permis` : la page est a l'essai, le joueur peut la cacher ; plus rien ne part alors.
    void Suite(const Ref& veh, bool dedans, std::uint32_t maintenant, bool permis) {
        now_ = maintenant;
        permis_ = permis && Pret();
        if (!permis_) { Oublier(); assis_ = Ref{}; return; }
        if (!dedans) assis_ = Ref{};
        else if (!Meme(veh, assis_)) { assis_ = veh; assisA_ = now_; }
        if (dedans) derniere_ = veh;
        if (now_ - missionA_ >= 1000) EnMission();
        Rendre();
        Envoyer();
        Verifier();
        if (aEcrire_ && now_ - aEcrireA_ >= 1000) Ecrire();
    }

    // ------------------------------------------------------------ montrer
    std::vector<garage::Rayon> Page() {
        using garage::Rangee;
        std::vector<garage::Rayon> page;
        if (!permis_) return page;
        page.push_back({Dit("Cette voiture", "This car"), {}});
        const auto dit = [&](std::string valeur, std::string aide) {
            page[0].rangees.push_back(Rangee{"garage.voiture", "i", std::move(valeur), Dit("Voiture", "Car"), std::move(aide), {}});
        };
        Voiture* v = Courante();
        if (!v) {
            dit(Dit("aucune", "none"), Dit("Monte dans une voiture : la page montre alors toutes les pièces qu'elle accepte.", "Get in a car: the page then shows every part it accepts."));
            return page;
        }
        if (v->places.empty()) {
            dit(Dit("rien à changer", "nothing to change"), v->code == -2 ? Dit("Le jeu n'a pas fini de charger ses pièces. Attends un peu.", "The game is still loading its parts. Wait a little.")
                                                                         : Dit("Ce véhicule n'accepte aucune pièce : l'atelier du jeu n'en a pas pour lui.", "This vehicle accepts no part: the game's workshop has none for it."));
            return page;
        }
        const std::string non = Empeche();
        std::size_t pieces = 0;
        for (const Place& p : v->places) pieces += p.pieces.size();
        dit(std::to_string(pieces) + Dit(" pièces, ", " parts, ") + std::to_string(v->places.size()) + Dit(" emplacements", " places"),
            !non.empty() ? non : Dit("Tout ce que cette voiture accepte. Un choix se monte tout de suite, sans aller au garage.", "Everything this car accepts. A choice is fitted at once, without going to a garage."));
        page[0].rangees.push_back(Rangee{"garage.max", "b", Dit("Monter", "Fit"), Dit("Tout au maximum", "Everything to the maximum"),
                                         Dit("Moteur, freins, boîte, turbo, blindage : la dernière pièce de chaque série.", "Engine, brakes, gearbox, turbo, armour: the last part of each series."), {}});
        page[0].rangees.push_back(Rangee{"garage.avant", "b", Dit("Remettre", "Put back"), Dit("Remettre comme avant", "Put it back as before"),
                                         Dit("Toutes les pièces qu'elle avait quand la page l'a vue pour la première fois.", "Every part it had when the page first saw it."), {}});
        page[0].rangees.push_back(Rangee{"garage.hasard", "b", Dit("Surprise", "Surprise me"), Dit("Au hasard, mais joli", "Random, but nice"),
                                         Dit("Un kit assorti, une couleur, des roues et un motif au hasard. Le moteur ne change pas.", "A matching kit, a random colour, wheels and livery. The engine does not change."), {}});
        page[0].rangees.push_back(Rangee{"garage.garder", "t", Souvenir(v->modele) ? "1" : "0", Dit("Garder cette voiture", "Keep this car"),
                                         Dit("Ses pièces reviennent toutes seules quand tu montes dans le même modèle, même à la prochaine partie.",
                                             "Its parts come back by themselves when you get in the same model, even next time you play."), {}});
        if (const std::vector<std::uint32_t> c = Versions(*v); c.size() > 1) {
            Rangee x{"garage.version", "c", {}, "Version", {}, {}};
            const auto rang = std::find(c.begin(), c.end(), Voulue(garage::kVersion));
            x.valeur = std::to_string(rang == c.end() ? 0 : rang - c.begin());
            x.aide = std::to_string(c.size()) + Dit(" choix faits par le jeu : couleurs et pièces changent ensemble.", " choices made by the game: colours and parts change together.");
            for (std::size_t k = 0; k < c.size(); ++k) x.choix.push_back(NomDeVersion(c, k));
            page.push_back({Dit("Peinture : versions toutes faites", "Paint: ready-made versions"), {std::move(x)}});
        }
        for (std::size_t r = 0; r < std::size(garage::kRayons); ++r) {
            garage::Rayon rayon{Dit(garage::kRayons[r].fr, garage::kRayons[r].en), {}};
            for (const Place& p : v->places) {
                if (static_cast<std::size_t>(p.ou) != r) continue;
                const std::vector<std::uint32_t> c = Choix(p);
                Rangee x{"garage.p." + Code(p.cle), "c", {}, Nom(p), {}, {}};
                const auto rang = std::find(c.begin(), c.end(), Voulue(p.cle));
                x.valeur = std::to_string(rang == c.end() ? 0 : rang - c.begin());
                x.aide = std::to_string(c.size()) + Dit(" choix. Il se monte tout de suite.", " choices. It is fitted at once.");
                for (std::size_t k = 0; k < c.size(); ++k) x.choix.push_back(NomDuChoix(p, c, k));
                rayon.rangees.push_back(std::move(x));
            }
            if (!rayon.rangees.empty()) page.push_back(std::move(rayon));
        }
        return page;
    }

    // -------------------------------------------------------------- faire
    static bool ANous(const std::string& id) { return id.rfind("garage.", 0) == 0; }
    void Agir(const std::string& id) {
        if (!permis_ || id == "garage.voiture") return;  // une page cachee ; une ligne a lire
        if (id == "garage.garder") return Garder(!(Courante() && Souvenir(Courante()->modele)));
        Voiture* v = Possible();
        if (!v) return;
        if (id == "garage.max") return Maximum(*v);
        if (id == "garage.avant") return Avant(*v);
        if (id == "garage.hasard") return Hasard(*v);
        noter("trainer: garage : ligne inconnue « " + id.substr(0, 40) + " »");
    }
    void Regler(const std::string& id, double valeur) {
        if (!permis_) return;
        if (id == "garage.garder") return Garder(valeur != 0);
        const bool version = id == "garage.version";
        if (!version && id.rfind("garage.p.", 0) != 0) return Agir(id);
        Voiture* v = Possible();
        if (!v) return;
        if (version) {
            const std::vector<std::uint32_t> c = Versions(*v);
            if (!(valeur >= 0) || valeur + 1 > static_cast<double>(c.size())) return dire(Dit("Version : ce choix n'est pas dans la liste.", "Version: that choice is not in the list."));
            const auto k = static_cast<std::size_t>(valeur + 0.5);
            const std::string nom = Dit("Version : ", "Version: ") + NomDeVersion(c, k);
            if (Voulue(garage::kVersion) == c[k]) return dire(nom + Dit(". Elle l'a déjà.", ". Already there."));
            return Lancer(*v, nom, {{garage::kVersion, c[k]}}, true);
        }
        char* fin = nullptr;
        const auto cle = static_cast<std::uint32_t>(std::strtoul(id.c_str() + 9, &fin, 16));
        const Place* p = fin && !*fin ? LaPlace(*v, cle) : nullptr;
        if (!p) return dire(Dit("Cette voiture n'a pas cet emplacement.", "This car does not have that place."));
        const std::vector<std::uint32_t> c = Choix(*p);
        if (!(valeur >= 0) || valeur > static_cast<double>(c.size() - 1)) return dire(Nom(*p) + Dit(" : ce choix n'est pas dans la liste.", ": that choice is not in the list."));
        const auto k = static_cast<std::size_t>(valeur + 0.5);
        const std::string nom = Nom(*p) + Dit(" : ", ": ") + NomDuChoix(*p, c, k);
        if (Voulue(cle) == c[k] && garage::Montee(v->ref, cle) == c[k]) return dire(nom + Dit(". Elle l'a déjà.", ". Already there."));
        Lancer(*v, nom, {{cle, c[k]}}, true);
    }

    // Les voitures gardees : une ligne par modele, « modele emplacement:piece ... ». Une ligne absurde est laissee.
    void Dossier(const std::string& dossier) {
        fichier_ = dossier + "hnh_garage.txt";
        gardees_.clear();
        std::FILE* f = std::fopen(fichier_.c_str(), "rb");
        if (!f) return;
        static char l[8192];
        while (gardees_.size() < kModeles && std::fgets(l, sizeof(l), f)) {
            char* fin = nullptr;
            Gardee g;
            g.modele = std::strtoull(l, &fin, 16);
            if (!g.modele || fin == l) continue;
            for (char* ici = fin; g.pieces.size() < 256;) {
                const auto place = static_cast<std::uint32_t>(std::strtoul(ici, &fin, 16));
                if (fin == ici || *fin != ':' || !place) break;
                ici = fin + 1;
                const auto piece = static_cast<std::uint32_t>(std::strtoul(ici, &fin, 16));
                if (fin == ici) break;
                g.pieces.push_back({place, piece});
                ici = fin;
            }
            gardees_.push_back(std::move(g));
        }
        std::fclose(f);
    }
    bool Attend() const { return !file_.empty() || !attendus_.empty(); }

private:
    struct Demande { std::uint32_t emplacement = 0, piece = 0; };
    struct Gardee { std::uint64_t modele = 0; std::vector<Demande> pieces; };
    struct Place {
        std::uint32_t cle = 0;
        const garage::Emplacement* connu = nullptr;
        garage::Rayonnage ou = garage::Rayonnage::Autres;
        int numero = 0;                     // deux emplacements du meme nom, ou une piece speciale : lequel
        std::vector<std::uint32_t> pieces;  // celles qu'elle accepte, sans celle d'origine
        std::uint32_t origine = 0;          // montee quand le menu l'a vue pour la premiere fois ; 0 : aucune
        std::vector<std::uint32_t> niveaux;  // la serie que monte « Tout au maximum », du premier niveau au dernier ; vide : il n'y touche pas
        bool peinture = false;              // la peinture de la voiture : la ligne « Couleur »
        std::map<std::uint32_t, int> teintes;  // le nom de la couleur de chacune, quand elle se lit
    };
    struct Voiture {
        Ref ref{};
        std::uint64_t modele = 0;
        std::int32_t code = 0;  // combien de pieces, ou le code du noyau
        std::uint32_t lueA = 0;
        bool remise = false;    // « Garder » a deja fait son travail
        bool versionRemise = false;
        std::vector<Place> places;
        std::map<std::uint32_t, std::uint32_t> origines;  // chaque emplacement, vu pour la premiere fois
        std::vector<Demande> depart;                      // la voiture entiere, vue pour la premiere fois
        bool complete = false;                            // `depart` a toutes ses pieces, pas seulement sa peinture
        std::vector<garage::Peinture> peintures;          // les choix de couleur, gardes : c'est toute la table des pieces qu'on lit
        std::int32_t codePeintures = 1;                   // pourquoi il n'y en a pas, dit une fois au journal
        std::vector<std::uint32_t> versions;              // les autres versions du modele
        std::uint32_t version0 = 0;                       // celle qu'elle portait ; 0 : aucune, celle d'usine revient
    };

    static bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
    static std::string Nom(const Place& p) {
        if (p.peinture) return Dit("Couleur", "Colour");
        const std::string n = p.connu ? Dit(p.connu->fr, p.connu->en) : Dit("Pièce spéciale", "Special part");
        return p.numero > 1 || !p.connu ? n + " " + std::to_string(std::max(1, p.numero)) : n;
    }
    static unsigned Quoi(const Place& p) { return p.peinture ? garage::kTirage : p.connu ? p.connu->quoi : 0u; }
    // Celle d'origine d'abord, puis les autres dans l'ordre du jeu, puis « Sans » la ou un vide ne se voit pas.
    static std::vector<std::uint32_t> Choix(const Place& p) {
        std::vector<std::uint32_t> c{p.origine};
        c.insert(c.end(), p.pieces.begin(), p.pieces.end());
        if ((Quoi(p) & garage::kSans) && p.origine) c.push_back(0);
        return c;
    }
    static std::string NomDuChoix(const Place& p, const std::vector<std::uint32_t>& c, std::size_t k) {
        if (k == 0) return p.origine ? Dit("D'origine", "Original") : Dit("D'origine (rien)", "Original (none)");
        if (c[k] == 0) return Dit("Sans", "None");
        if (const auto t = p.teintes.find(c[k]); t != p.teintes.end()) {  // sa couleur, avec un numero si plusieurs ont la meme
            int rang = 0, combien = 0;
            for (std::size_t j = 1; j < c.size(); ++j)
                if (const auto u = p.teintes.find(c[j]); u != p.teintes.end() && u->second == t->second) {
                    ++combien;
                    if (j <= k) ++rang;
                }
            return garage::NomDeTeinte(t->second) + (combien > 1 ? " " + std::to_string(rang) : "");
        }
        return (std::find(p.niveaux.begin(), p.niveaux.end(), c[k]) != p.niveaux.end() ? Dit("Niveau ", "Level ") : Dit("N° ", "No. ")) + std::to_string(k);
    }
    static std::vector<std::uint32_t> Versions(const Voiture& v) {
        std::vector<std::uint32_t> c{v.version0};
        c.insert(c.end(), v.versions.begin(), v.versions.end());
        return c;
    }
    static std::string NomDeVersion(const std::vector<std::uint32_t>& c, std::size_t k) {
        const char* nom = garage::NomDeLaVersion(c[k]);
        if (k == 0) return nom ? Dit("D'origine : ", "Original: ") + std::string(nom) : Dit("D'origine", "Original");
        return nom ? nom : "Version " + std::to_string(k);
    }
    static Place* LaPlace(Voiture& v, std::uint32_t cle) {
        for (Place& p : v.places) if (p.cle == cle) return &p;
        return nullptr;
    }
    // La piece montree : celle qui est demandee tant qu'elle attend, sinon celle que le jeu a.
    std::uint32_t Voulue(std::uint32_t cle) const {
        if (Meme(cible_, derniere_)) {
            for (const auto* l : {&file_, &attendus_})
                for (const Demande& d : *l) if (d.emplacement == cle) return d.piece;
        }
        return garage::Montee(derniere_, cle);
    }

    // ------------------------------------------------------- la voiture
    Voiture* Courante() { return Valid(derniere_) && vivante && vivante(derniere_) ? Voir(derniere_) : nullptr; }
    Voiture* Voir(const Ref& ref) {
        const std::uint64_t modele = ModelOf(ref);
        for (Voiture& v : vues_)
            if (Meme(v.ref, ref) && v.modele == modele) {
                if (v.code <= 0 && now_ - v.lueA >= kRelireListe) Lire(v);
                return &v;
            }
        if (vues_.size() >= kVoitures) vues_.erase(vues_.begin());
        vues_.push_back({});
        vues_.back().ref = ref;
        vues_.back().modele = modele;
        Lire(vues_.back());
        return &vues_.back();
    }
    void Lire(Voiture& v) {
        const bool premiere = v.lueA == 0;
        v.lueA = now_ ? now_ : 1;
        v.places.clear();
        v.code = 0;
        std::vector<garage::Piece> l(kPieces);
        std::string essayees;
        const bool fiche = existe("HNH_GARAGE_FITS") && (v.code = garage::Acceptees(v.ref, l)) > 0;
        if (fiche) essayees = " (sa fiche)";
        for (const char* nom : garage::kCollections) {
            if (fiche) break;
            const std::uint32_t c = existe(nom) ? garage::Collection(nom, v.ref) : 0;
            essayees += " " + Code(c);
            if (!c) continue;
            const std::int32_t n = garage::Liste(c, l);
            if (n > 0 || !v.code) v.code = n;
            if (n > 0) break;
        }
        l.resize(static_cast<std::size_t>(std::clamp(v.code, 0, static_cast<std::int32_t>(l.size()))));
        int autres = 0;
        ChargerPeintures(v);
        const std::uint32_t couleur = fiche && !v.peintures.empty() ? v.peintures.front().emplacement : 0;
        for (const garage::Piece& x : l) {
            if (couleur && x.emplacement == couleur && x.ligne) continue;  // « Couleur » en montre une de chaque teinte (LirePeintures), pas les cent premieres
            Place* p = LaPlace(v, x.emplacement);
            if (!p) {
                v.places.push_back({});
                p = &v.places.back();
                p->cle = x.emplacement;
                p->connu = garage::Connu(x.emplacement);
                p->ou = p->connu ? p->connu->ou : garage::Rayonnage::Autres;
                p->origine = v.origines.try_emplace(x.emplacement, garage::Montee(v.ref, x.emplacement)).first->second;
                if (p->connu) p->numero = 1 + static_cast<int>(std::count_if(v.places.begin(), v.places.end(), [&](const Place& q) { return &q != p && q.connu && q.connu->fr == std::string(p->connu->fr); }));
            }
            if (x.piece && x.piece != p->origine && std::find(p->pieces.begin(), p->pieces.end(), x.piece) == p->pieces.end()) p->pieces.push_back(x.piece);
        }
        for (Place& p : v.places) {
            if (!(Quoi(p) & garage::kNiveaux)) continue;
            p.niveaux = Niveaux(p.cle, l);
            std::stable_partition(p.pieces.begin(), p.pieces.end(), [&p](std::uint32_t x) { return std::find(p.niveaux.begin(), p.niveaux.end(), x) != p.niveaux.end(); });
        }
        LirePeintures(v);
        for (Place& p : v.places) {  // la piece qu'une version apporte n'est pas toujours dans la liste : elle devient le premier choix
            const std::uint32_t la = garage::Montee(v.ref, p.cle);
            if (la && la != p.origine && std::find(p.pieces.begin(), p.pieces.end(), la) == p.pieces.end()) p.pieces.insert(p.pieces.begin(), la);
        }
        for (Place& p : v.places) if (!p.connu && !p.peinture) p.numero = ++autres;
        if (!v.complete) {  // sans liste du jeu, il n'y a que la peinture
            for (const Place& p : v.places)
                if (std::none_of(v.depart.begin(), v.depart.end(), [&p](const Demande& d) { return d.emplacement == p.cle; })) v.depart.push_back({p.cle, p.origine});
            if (v.code > 0) {
                v.complete = true;
                LireVersions(v);
            }
        }
        if (premiere || v.code > 0) Noter(v, essayees, l, fiche);
        std::erase_if(v.places, [](const Place& p) { return p.pieces.empty() && !((Quoi(p) & garage::kSans) && p.origine); });  // rien a y choisir
        std::stable_sort(v.places.begin(), v.places.end(), [](const Place& a, const Place& b) { return a.peinture != b.peinture ? a.peinture : a.connu && b.connu ? a.connu < b.connu : a.connu && !b.connu; });
    }
    // La serie de niveaux d'un emplacement : la liste la plus proche de la voiture (la sienne, un groupe de sa fiche, un groupe partage) qui a
    // de deux a huit pieces ; une piece toute seule fait l'affaire si l'emplacement n'a qu'elle. Une longue liste est un choix, pas des
    // niveaux. Que la derniere soit la meilleure est deduit (les versions preparees du jeu portent les dernieres), pas verifie.
    static std::vector<std::uint32_t> Niveaux(std::uint32_t cle, const std::vector<garage::Piece>& l) {
        std::vector<std::pair<std::uint32_t, std::vector<std::uint32_t>>> listes;
        for (const garage::Piece& x : l) {
            if (x.emplacement != cle) continue;
            const auto it = std::find_if(listes.begin(), listes.end(), [&x](const auto& s) { return s.first == x.ligne; });
            if (it == listes.end()) listes.push_back({x.ligne, {x.piece}});
            else it->second.push_back(x.piece);
        }
        for (const auto& s : listes) if (s.second.size() >= 2 && s.second.size() <= kNiveauxAuPlus) return s.second;
        return listes.size() == 1 && listes.front().second.size() == 1 ? listes.front().second : std::vector<std::uint32_t>{};
    }
    // Les peintures qui vont a l'endroit de la sienne : celles que le jeu dit accepter, puis une par couleur, puis les autres ; cent au
    // plus, rangees par couleur, celles dont la couleur ne se lit pas a la fin.
    void ChargerPeintures(Voiture& v) const {
        if (!existe("HNH_GARAGE_PAINTS") || !v.peintures.empty()) return;
        std::vector<garage::Peinture> l(kPeintures);
        const std::int32_t n = garage::Peintures(v.ref, l);
        l.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<std::int32_t>(l.size()))));
        if (l.empty()) {
            if (n != v.codePeintures) noter("trainer: garage : aucune peinture a proposer (" + std::to_string(n) + ")");
            v.codePeintures = n;
            return;
        }
        const std::uint32_t place = l.front().emplacement;
        std::erase_if(l, [place](const garage::Peinture& x) { return !x.piece || x.emplacement != place; });
        std::string s;
        for (std::size_t k = 0; k < l.size() && k < 12; ++k) s += " " + Code(l[k].piece) + "/" + Code(l[k].couleur);
        noter("trainer: garage : peintures : " + std::to_string(n) + ", emplacement " + Code(place) + ", pieces/couleurs" + s);
        std::map<std::uint32_t, int> vues;
        std::vector<garage::Peinture> memes;
        for (const garage::Peinture& x : l) (vues[x.couleur]++ == 0 ? v.peintures : memes).push_back(x);
        v.peintures.insert(v.peintures.end(), memes.begin(), memes.end());
    }
    void LirePeintures(Voiture& v) const {
        if (!existe("HNH_GARAGE_PAINTS") || v.peintures.empty()) return;
        const std::uint32_t cle = v.peintures.front().emplacement;
        Place* p = LaPlace(v, cle);
        if (!p) {
            v.places.push_back({});
            p = &v.places.back();
            p->cle = cle;
            p->origine = v.origines.try_emplace(cle, garage::Montee(v.ref, cle)).first->second;
        }
        p->peinture = true;
        p->ou = garage::Rayonnage::Peinture;
        for (const garage::Peinture& x : v.peintures) {
            if (const int t = garage::TeinteDe(x.couleur); t >= 0) p->teintes[x.piece] = t;
            if (p->pieces.size() < kCouleursAuPlus && x.piece != p->origine && std::find(p->pieces.begin(), p->pieces.end(), x.piece) == p->pieces.end()) p->pieces.push_back(x.piece);
        }
        if (p->pieces.size() > kCouleursAuPlus) p->pieces.resize(kCouleursAuPlus);
        const auto teinte = [p](std::uint32_t piece) { const auto t = p->teintes.find(piece); return t == p->teintes.end() ? static_cast<int>(std::size(garage::kFamilles)) * 3 : t->second; };
        std::stable_sort(p->pieces.begin(), p->pieces.end(), [&](std::uint32_t a, std::uint32_t b) { return teinte(a) < teinte(b); });
    }
    // Les versions du modele, celles qui ont un nom d'abord. Une seule fois : c'est le modele qui les donne.
    void LireVersions(Voiture& v) const {
        for (const char* n : {"HNH_GARAGE_VERSIONS", "HNH_GARAGE_VERSION", garage::kPoserVersion}) if (!existe(n)) return;
        std::vector<std::uint32_t> l(1024);
        const std::int32_t n = garage::Versions(v.modele, l);
        l.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<std::int32_t>(l.size()))));
        v.version0 = garage::Montee(v.ref, garage::kVersion);
        for (const std::uint32_t x : l) if (x && x != v.version0 && std::find(v.versions.begin(), v.versions.end(), x) == v.versions.end()) v.versions.push_back(x);
        std::stable_partition(v.versions.begin(), v.versions.end(), [](std::uint32_t x) { return garage::NomDeLaVersion(x) != nullptr; });
        if (v.versions.size() > kVersionsAuPlus) v.versions.resize(kVersionsAuPlus);
        noter("trainer: garage : versions du modele : " + std::to_string(n) + ", portee " + Code(v.version0));
    }
    // Une fois par voiture : les emplacements et leurs empreintes. C'est ce qui dira, apres une partie, comment nommer les inconnus.
    void Noter(const Voiture& v, const std::string& essayees, const std::vector<garage::Piece>& l, bool fiche) const {
        char modele[24];
        std::snprintf(modele, sizeof(modele), "%016llX", static_cast<unsigned long long>(v.modele));
        noter("trainer: garage : modele " + std::string(modele) + ", collections" + essayees + " : " +
              (v.code < 0 ? "pas de piece pour elle dans la table du jeu (code " + std::to_string(v.code) + "), " : std::to_string(v.code) + " piece(s), ") + std::to_string(v.places.size()) + " emplacement(s)");
        for (const Place& p : v.places) {
            if (fiche && (p.connu || p.peinture) && p.niveaux.empty()) continue;  // par la fiche il y en a quatre-vingts : les inconnus et les series suffisent
            std::string s = "trainer: garage :   " + Code(p.cle) + " (" + (p.peinture ? "peinture" : p.connu ? p.connu->mot : "inconnu") + ") : montee " + Code(p.origine) + " ;";
            int n = 0;
            for (const garage::Piece& x : l) {
                if (x.emplacement != p.cle) continue;
                if (n++ == 0) s += " rangee sous " + Code(x.ligne) + ", sorte " + Code(x.sorte) + ", pieces";
                if (n <= 12) s += " " + Code(x.piece) + "/" + Code(x.nom);
            }
            noter(s + (n > 12 ? " ... (" + std::to_string(n) + ")" : ""));
        }
    }

    // Vide : on peut changer une piece. Sinon, la raison a dire.
    std::string Empeche() {
        if (!Valid(derniere_) || !vivante || !vivante(derniere_)) return Dit("Monte d'abord dans une voiture.", "Get in a car first.");
        if (occupe && occupe()) return Dit("Pas maintenant : attends d'abord la fin du chargement ou de la scène.", "Not now: wait for the loading or the scene to end first.");
        return EnMission() ? Mission() : std::string();
    }
    static std::string Mission() {
        return Dit("Une mission est en cours et peut se servir de cette voiture. Finis-la d'abord.", "A mission is running and may be using this car. Finish it first.");
    }
    // Le drapeau du jeu n'est cru que s'il a deja dit une fois « pas en mission » : jamais verifie en partie, il ne doit pas tout
    // bloquer pour toujours.
    bool EnMission() {
        const std::int32_t m = existe("HNH_GARAGE_MISSION") ? shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GARAGE_MISSION")) : 0;
        missionA_ = now_;
        if (m == 0) libre_ = true;
        if (m != mission_) noter("trainer: garage : drapeau de mission " + std::to_string(mission_) + " -> " + std::to_string(m));
        mission_ = m;
        return m == 1 && libre_;
    }
    Voiture* Possible() {
        const std::string non = Empeche();
        if (!non.empty()) { dire(non); return nullptr; }
        Voiture* v = Courante();
        if (v && !v->places.empty()) return v;
        dire(Dit("Ce véhicule n'a pas de pièce à changer.", "This vehicle has no part to change."));
        return nullptr;
    }

    // ------------------------------------------------------ les demandes
    void Oublier() { file_.clear(); attendus_.clear(); version_ = false; pause_ = kEntreDeux; }
    std::string NomDeLaDemande(Voiture& v, std::uint32_t cle) const {
        const Place* p = LaPlace(v, cle);
        return cle == garage::kVersion ? "Version" : p ? Nom(*p) : Dit("Pièce spéciale", "Special part");
    }
    void Lancer(Voiture& v, const std::string& nom, const std::vector<Demande>& d, bool seule) {
        if (!Meme(cible_, v.ref) || d.front().emplacement == garage::kVersion) Oublier();  // une version remplacera les pieces qui attendaient
        cible_ = v.ref;
        remet_ = false;
        for (const Demande& x : d) {  // le dernier souhait l'emporte sur celui qui attendait au meme endroit
            const auto place = [&x](const Demande& y) { return y.emplacement == x.emplacement; };
            std::erase_if(file_, place);
            std::erase_if(attendus_, place);
            file_.push_back(x);
        }
        nom_ = nom;
        seule_ = seule;
        if (!version_) envoiA_ = now_ - pause_;
        depuis_ = now_;
        dire(seule ? nom + "…" : nom + Dit(" : ", ": ") + std::to_string(d.size()) + Dit(d.size() > 1 ? " pièces demandées…" : " pièce demandée…", d.size() > 1 ? " parts asked…" : " part asked…"));
    }
    void Partie() {
        Oublier();
        dire(Dit("La voiture n'est plus là : rien d'autre ne sera monté.", "The car is gone: nothing else will be fitted."));
    }
    void Envoyer() {
        if (file_.empty() || now_ - envoiA_ < pause_) return;
        if (!vivante(cible_)) return Partie();
        if (occupe && occupe()) return;  // apres la scene
        if (EnMission()) {
            Oublier();
            return dire(Mission());
        }
        if (version_ && !Posee(attendus_.back())) {  // les pieces d'une version qui n'est pas venue n'ont plus de sens
            Oublier();
            return dire(nom_ + Dit(" : la version a été refusée par le jeu.", ": the version was refused by the game."));
        }
        version_ = false;
        pause_ = kEntreDeux;
        const Demande d = file_.front();
        file_.erase(file_.begin());
        envoiA_ = depuis_ = now_;
        const std::uint32_t la = garage::Montee(cible_, d.emplacement);
        if (la != d.piece) {
            noter("trainer: garage : " + Code(d.emplacement) + " : " + Code(la) + " -> " + Code(d.piece));
            if (d.emplacement == garage::kVersion) {  // elle change toutes les pieces : le reste attend qu'elle soit posee
                garage::PoserVersion(cible_, d.piece);
                version_ = true;
                pause_ = kApresVersion;
            } else if (d.piece) garage::Monter(cible_, d.piece);
            else garage::Enlever(cible_, la);
        }
        attendus_.push_back(d);
    }
    // Le jeu a-t-il fait ce qui etait demande ? « Celle d'usine » (0) n'a pas de numero connu : n'importe laquelle convient.
    bool Posee(const Demande& d) const {
        const std::uint32_t la = garage::Montee(cible_, d.emplacement);
        return la == d.piece || (d.emplacement == garage::kVersion && !d.piece && la);
    }
    void Verifier() {
        if (!file_.empty() || attendus_.empty() || now_ - depuis_ < (version_ ? kApresVersion : kRelire) || now_ - luA_ < kRelire) return;
        luA_ = now_;
        if (!vivante(cible_)) return Partie();
        Voiture* v = Voir(cible_);
        std::string refus;
        std::size_t bien = 0;
        bool version = false;
        for (const Demande& d : attendus_) {
            version = version || d.emplacement == garage::kVersion;
            if (Posee(d)) { ++bien; continue; }
            refus += (refus.empty() ? "" : ", ") + NomDeLaDemande(*v, d.emplacement);
        }
        if (!refus.empty() && now_ - depuis_ < kPatience) return;
        const std::size_t tous = attendus_.size();
        attendus_.clear();
        version_ = false;
        pause_ = kEntreDeux;
        if (version) {  // une autre version peut accepter d'autres pieces, et porter une autre sorte de peinture
            v->peintures.clear();
            Lire(*v);
        }
        if (!refus.empty()) noter("trainer: garage : le jeu n'a pas pris : " + refus);
        if (!remet_) Memoriser(*v);  // une voiture gardee qui revient : ce qui est ecrit ne change pas
        if (seule_ && tous == 1) return dire(refus.empty() ? nom_ + Dit(". C'est fait.", ". Done.") : nom_ + Dit(". Le jeu a refusé.", ". Refused by the game."));
        const std::string tete = nom_ + Dit(" : ", ": ") + std::to_string(bien);
        dire(refus.empty() ? tete + Dit(bien > 1 ? " pièces, c'est fait." : " pièce, c'est fait.", bien > 1 ? " parts, done." : " part, done.")
                           : tete + Dit(" sur ", " of ") + std::to_string(tous) + Dit(". Le jeu a refusé : ", ". Refused by the game: ") + refus + ".");
    }

    // ------------------------------------------------------ les boutons
    void Lot(Voiture& v, const std::string& nom, std::vector<Demande> d, const char* rienFr, const char* rienEn) {
        const bool version = !d.empty() && d.front().emplacement == garage::kVersion;  // elle remplacera aussi ce qui est deja bon
        std::erase_if(d, [&](const Demande& x) { return !version && !Attend() && garage::Montee(v.ref, x.emplacement) == x.piece; });
        if (d.empty()) return dire(nom + Dit(" : ", ": ") + Dit(rienFr, rienEn));
        Lancer(v, nom, d, false);
    }
    void Maximum(Voiture& v) {
        std::vector<Demande> d;
        for (const Place& p : v.places)
            if (!p.niveaux.empty()) d.push_back({p.cle, p.niveaux.back()});
        const bool aucune = d.empty();
        Lot(v, Dit("Tout au maximum", "Everything to the maximum"), std::move(d), aucune ? "cette voiture n'a pas de pièce de performance." : "elle l'est déjà.",
            aucune ? "this car has no performance part." : "it already is.");
    }
    void Avant(Voiture& v) {
        std::vector<Demande> d = v.depart;
        if (!v.versions.empty() && garage::Montee(v.ref, garage::kVersion) != v.version0 && (v.version0 || Versionnee(v))) d.insert(d.begin(), {garage::kVersion, v.version0});
        Lot(v, Dit("Comme avant", "As before"), std::move(d), "elle l'est déjà.", "it already is.");
    }
    // Sans version au depart, celle d'usine n'est redemandee que si une autre a ete posee depuis.
    static bool Versionnee(const Voiture& v) {
        const std::uint32_t la = garage::Montee(v.ref, garage::kVersion);
        return la && std::find(v.versions.begin(), v.versions.end(), la) != v.versions.end();
    }
    std::uint32_t De() {  // un tirage tout simple : il ne sert qu'a decorer
        if (!graine) graine = now_ * 2654435761u | 1u;
        graine ^= graine << 13;
        graine ^= graine >> 17;
        graine ^= graine << 5;
        return graine;
    }
    void Hasard(Voiture& v) {
        const std::uint32_t kit = De() >> 3;  // les pieces d'un meme kit ont souvent le meme rang dans leurs listes
        std::vector<Demande> d;
        for (const Place& p : v.places) {
            const unsigned q = Quoi(p);
            if (!(q & garage::kTirage) || p.pieces.empty()) continue;
            const std::uint32_t tirage = De() >> 3;
            if (!(q & garage::kKit) && tirage % 4 == 0) { d.push_back({p.cle, p.origine}); continue; }  // une fois sur quatre, celle d'origine
            d.push_back({p.cle, p.pieces[((q & garage::kKit) ? kit : tirage / 4) % p.pieces.size()]});
        }
        const bool aucune = d.empty();
        Lot(v, Dit("Au hasard", "Random"), std::move(d), aucune ? "cette voiture n'a pas de pièce à tirer." : "le tirage a redonné la même. Recommence.",
            aucune ? "this car has no part to draw." : "same result as before. Try again.");
    }

    // ------------------------------------------------ garder la voiture
    Gardee* Souvenir(std::uint64_t modele) {
        for (Gardee& g : gardees_) if (g.modele == modele) return &g;
        return nullptr;
    }
    void Garder(bool oui) {
        const std::string nom = Dit("Garder cette voiture", "Keep this car");
        Voiture* v = Courante();
        if (!v || v->places.empty() || !v->modele) return dire(Dit("Monte d'abord dans une voiture qui accepte des pièces.", "Get in a car that accepts parts first."));
        if (!oui) {
            std::erase_if(gardees_, [&](const Gardee& g) { return g.modele == v->modele; });
            AEcrire();
            return dire(nom + Dit(" : désactivé. Ses pièces restent montées.", ": off. Its parts stay fitted."));
        }
        if (!Souvenir(v->modele)) {
            if (gardees_.size() >= kModeles) gardees_.erase(gardees_.begin());
            gardees_.push_back({v->modele, {}});
        }
        v->remise = true;
        Memoriser(*v);
        AEcrire();
        dire(nom + Dit(" : activé. Pièces gardées : ", ": on. Parts kept: ") + std::to_string(Souvenir(v->modele)->pieces.size()) + ".");
    }
    // Ce qui differe de l'origine. Une piece deja gardee reste gardee tant qu'elle est montee : a la partie d'apres, c'est elle
    // qui est « d'origine ».
    void Memoriser(const Voiture& v) {
        Gardee* g = Souvenir(v.modele);
        if (!g) return;
        const auto un = [&](std::uint32_t cle, std::uint32_t origine) {
            const std::uint32_t la = garage::Montee(v.ref, cle);
            const auto it = std::find_if(g->pieces.begin(), g->pieces.end(), [&](const Demande& d) { return d.emplacement == cle; });
            if (it != g->pieces.end() && it->piece == la) return;
            if (it != g->pieces.end()) g->pieces.erase(it);
            if (la != origine) g->pieces.push_back({cle, la});
        };
        if (!v.versions.empty()) un(garage::kVersion, v.version0);
        for (const Place& p : v.places) un(p.cle, p.origine);
        AEcrire();
    }
    void Rendre() {
        if (gardees_.empty() || !Valid(assis_) || now_ - assisA_ < kAvantRemise || Attend() || Meme(assis_, regardee_)) return;
        const Gardee* g = Souvenir(ModelOf(assis_));
        if (!g || g->pieces.empty()) { regardee_ = assis_; return; }
        if ((occupe && occupe()) || EnMission()) return;  // plus tard, si elle est encore la
        Voiture* v = Voir(assis_);
        if (v->code <= 0 && (v->code == -2 || v->places.empty())) return;  // ses pieces ne sont pas encore lisibles : Voir() reessaie
        if (v->versionRemise && !v->remise && now_ - depuis_ < kApresVersion) return;
        regardee_ = assis_;
        if (v->remise) return;
        const std::string nom = Dit("Ta voiture gardée", "Your kept car");
        for (const Demande& x : g->pieces) {  // sa version d'abord : c'est elle qui dit quelles pieces vont dessus
            if (x.emplacement != garage::kVersion || v->versionRemise) continue;
            v->versionRemise = true;
            if (garage::Montee(v->ref, x.emplacement) == x.piece || std::find(v->versions.begin(), v->versions.end(), x.piece) == v->versions.end()) break;
            regardee_ = Ref{};  // et ses pieces au tour suivant
            Lancer(*v, nom, {x}, false);
            remet_ = true;
            return;
        }
        v->remise = true;
        std::vector<Demande> d;
        for (const Demande& x : g->pieces) {
            const Place* p = LaPlace(*v, x.emplacement);
            if (!p || garage::Montee(v->ref, x.emplacement) == x.piece) continue;
            const std::vector<std::uint32_t> c = Choix(*p);  // rien qu'elle n'accepte pas, meme ecrit dans le fichier
            if (std::find(c.begin(), c.end(), x.piece) != c.end()) d.push_back(x);
        }
        if (d.empty()) return;
        Lancer(*v, nom, d, false);
        remet_ = true;
    }
    void AEcrire() { aEcrire_ = true; aEcrireA_ = now_; }
    void Ecrire() {
        aEcrire_ = false;
        if (fichier_.empty()) return;
        std::FILE* f = std::fopen(fichier_.c_str(), "wb");
        if (!f) return noter("trainer: garage : impossible d'ecrire " + fichier_);
        for (const Gardee& g : gardees_) {
            std::fprintf(f, "%016llX", static_cast<unsigned long long>(g.modele));
            for (const Demande& d : g.pieces) std::fprintf(f, " %08X:%08X", d.emplacement, d.piece);
            std::fputc('\n', f);
        }
        std::fclose(f);
    }

    std::vector<Voiture> vues_;          // les dernieres voitures : leur premier etat est « comme avant »
    std::vector<Gardee> gardees_;
    std::vector<Demande> file_, attendus_;  // pas encore parties ; parties, a relire
    Ref derniere_{}, assis_{}, cible_{}, regardee_{};
    std::string nom_, fichier_;
    std::uint32_t now_ = 0, assisA_ = 0, envoiA_ = 0, depuis_ = 0, luA_ = 0, aEcrireA_ = 0, missionA_ = 0;
    std::uint32_t pause_ = kEntreDeux;  // avant la demande suivante
    std::int32_t mission_ = 0;
    bool version_ = false;              // la derniere partie etait une version
    bool remet_ = false;                // c'est « Garder » qui demande, pas le joueur
    bool permis_ = false, seule_ = false, libre_ = false, aEcrire_ = false;
};

}  // namespace trainer::hnh
