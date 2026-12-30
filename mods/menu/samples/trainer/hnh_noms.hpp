// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les noms a montrer dans les listes de la fenetre. Le jeu ne connait que des mots a lui (« towtruck ») ou des numeros ; un
// numero sans nom connu reste un numero, jamais un nom invente. Les armes, les objets et les temps ont deja le leur.
#pragma once
#include "hnh_fr.hpp"
#include "hnh_langue.hpp"
#include "hnh_meteo.hpp"

#include <algorithm>
#include <cctype>
#include <string>
#include <string_view>
#include <vector>

namespace trainer::hnh {

struct NomDeListe { const char* option; const char* mot; const char* fr; const char* en; };  // option vide : dans n'importe quelle liste

inline constexpr NomDeListe kNomsDeListe[] = {
    {"", "(list is empty)", "(liste vide)", "(empty list)"}, {"", "(none)", "(aucun)", "(none)"}, {"", "(pas encore lu)", "(pas encore lu)", "(not read yet)"},
    // lots d'armes ; « LoadOut » est le nom de la famille, pas un lot
    {"weapon.collection", "LoadOut", "Aucun lot", "No set"}, {"weapon.collection", "loadout_default", "Lot habituel", "Usual set"},
    {"weapon.collection", "fists_or_knife", "Poings ou couteau", "Fists or knife"}, {"weapon.collection", "MELEE", "Corps à corps", "Melee"},
    {"weapon.collection", "Equip", "Équipement", "Equipment"}, {"weapon.collection", "DEFAULT", "Lot par défaut", "Default set"},
    // personnages
    {"spawn.character", "player_jason", "Jason", "Jason"}, {"spawn.character", "player_lucia", "Lucia", "Lucia"},
    // choix courts
    {"veh.lights", "Normal", "Normal", "Normal"}, {"veh.lights", "Off", "Éteints", "Off"}, {"veh.lights", "On", "Allumés", "On"},
    {"veh.locks", "None", "Normal", "Normal"}, {"veh.locks", "Unlocked", "Ouvert", "Unlocked"}, {"veh.locks", "Locked", "Fermé à clé", "Locked"},
    {"veh.locks", "Locked for player", "Fermé pour moi", "Locked for me"}, {"veh.locks", "Locked (player inside)", "Fermé, moi dedans", "Locked with me inside"},
    {"time.preset", "Dawn 06:00", "Aube, 6 h", "Dawn, 6:00"}, {"time.preset", "Morning 09:00", "Matin, 9 h", "Morning, 9:00"},
    {"time.preset", "Noon 12:00", "Midi", "Noon"}, {"time.preset", "Afternoon 16:00", "Après-midi, 16 h", "Afternoon, 16:00"},
    {"time.preset", "Dusk 19:30", "Crépuscule, 19 h 30", "Dusk, 19:30"}, {"time.preset", "Midnight 00:00", "Minuit", "Midnight"},
    {"world.gravity", "Normal", "Normale", "Normal"}, {"world.gravity", "Low", "Faible", "Low"}, {"world.gravity", "Very low", "Très faible", "Very low"},
    {"world.gravity", "None", "Aucune", "None"},
    // vehicules dont le mot du jeu se lit mal
    {"spawn.model", "airbus", "Bus d'aéroport", "Airport bus"}, {"spawn.model", "airtug", "Tracteur à bagages", "Baggage tug"},
    {"spawn.model", "baletrailer", "Remorque à foin", "Bale trailer"}, {"spawn.model", "bus2_dmg", "Bus 2 (abîmé)", "Bus 2 (damaged)"},
    {"spawn.model", "bus2_frag", "Bus 2 (épave)", "Bus 2 (wreck)"}, {"spawn.model", "carbonrs", "Carbon RS", "Carbon RS"},
    {"spawn.model", "coastguard", "Garde-côtes", "Coast guard"}, {"spawn.model", "cometretro", "Comet Retro", "Comet Retro"},
    {"spawn.model", "crane", "Grue", "Crane"}, {"spawn.model", "digger", "Pelleteuse", "Digger"},
    {"spawn.model", "dominatorbuggy", "Dominator Buggy", "Dominator Buggy"}, {"spawn.model", "dominatorclassic", "Dominator Classic", "Dominator Classic"},
    {"spawn.model", "dump", "Camion-benne géant", "Dump truck"}, {"spawn.model", "firetruk2", "Camion de pompiers 2", "Fire truck 2"},
    {"spawn.model", "forklift", "Chariot élévateur", "Forklift"}, {"spawn.model", "freight", "Train de marchandises", "Freight train"},
    {"spawn.model", "freightgrain", "Wagon à grain", "Grain wagon"}, {"spawn.model", "freighttrailer", "Remorque de fret", "Freight trailer"},
    {"spawn.model", "furrowtc2350", "Furrow TC 2350", "Furrow TC 2350"}, {"spawn.model", "golfcarthotrod", "Voiturette de golf hot rod", "Golf cart hot rod"},
    {"spawn.model", "gresleyxt", "Gresley XT", "Gresley XT"}, {"spawn.model", "guardiantx2", "Guardian TX 2", "Guardian TX 2"},
    {"spawn.model", "inflatableflamingo", "Flamant rose gonflable", "Inflatable flamingo"}, {"spawn.model", "italirsx", "Itali RSX", "Itali RSX"},
    {"spawn.model", "mambagt", "Mamba GT", "Mamba GT"}, {"spawn.model", "meritlx", "Merit LX", "Merit LX"},
    {"spawn.model", "metrotrain2", "Métro 2", "Metro train 2"}, {"spawn.model", "mobilityscooter", "Fauteuil électrique", "Mobility scooter"},
    {"spawn.model", "muckspreader", "Épandeur à fumier", "Muck spreader"}, {"spawn.model", "penumbraff", "Penumbra FF", "Penumbra FF"},
    {"spawn.model", "polmav", "Hélicoptère de police", "Police helicopter"}, {"spawn.model", "pontoon", "Bateau ponton", "Pontoon boat"},
    {"spawn.model", "pulsebike", "Pulse Bike", "Pulse Bike"}, {"spawn.model", "reblagts", "Rebla GTS", "Rebla GTS"},
    {"spawn.model", "reclaimerclassic", "Reclaimer Classic", "Reclaimer Classic"}, {"spawn.model", "rentalbus", "Navette de location", "Rental bus"},
    {"spawn.model", "riataclassic", "Riata Classic", "Riata Classic"}, {"spawn.model", "seacab", "Sea Cab", "Sea Cab"},
    {"spawn.model", "seaenchantress", "Sea Enchantress", "Sea Enchantress"}, {"spawn.model", "seasparrow", "Sea Sparrow", "Sea Sparrow"},
    {"spawn.model", "sentinelclassic2", "Sentinel Classic 2", "Sentinel Classic 2"}, {"spawn.model", "shuttle", "Navette", "Shuttle"},
    {"spawn.model", "sprayer", "Pulvérisateur", "Sprayer"}, {"spawn.model", "spreader", "Épandeur", "Spreader"},
    {"spawn.model", "taco", "Camion à tacos", "Taco van"}, {"spawn.model", "tankercar", "Wagon-citerne", "Tank car"},
    {"spawn.model", "telehandler", "Chariot télescopique", "Telehandler"}, {"spawn.model", "towtruck", "Dépanneuse", "Tow truck"},
    {"spawn.model", "tractor2", "Tracteur 2", "Tractor 2"}, {"spawn.model", "traileradvert", "Remorque publicitaire", "Advert trailer"},
    {"spawn.model", "trailerboats4", "Remorque à bateau 4", "Boat trailer 4"}, {"spawn.model", "trailerboats5", "Remorque à bateau 5", "Boat trailer 5"},
    {"spawn.model", "trailerfuel", "Remorque de carburant", "Fuel trailer"}, {"spawn.model", "trailergenerator", "Remorque à groupe électrogène", "Generator trailer"},
    {"spawn.model", "trailergooseneck", "Remorque col de cygne", "Gooseneck trailer"}, {"spawn.model", "trailerjetfuel", "Remorque de kérosène", "Jet fuel trailer"},
    {"spawn.model", "trailermotorbike", "Remorque à moto", "Motorbike trailer"}, {"spawn.model", "trailersmoker", "Remorque barbecue", "Smoker trailer"},
    {"spawn.model", "trailertip", "Remorque benne", "Tipper trailer"}, {"spawn.model", "trailerwyman", "Remorque Wyman", "Wyman trailer"},
    {"spawn.model", "traincar2", "Wagon 2", "Train car 2"}, {"spawn.model", "vstr", "V-STR", "V-STR"},
    {"spawn.model", "wymankitcar", "Wyman Kit Car", "Wyman Kit Car"}, {"spawn.model", "yougaxl", "Youga XL", "Youga XL"},
};

// Un mot du jeu rendu lisible : « banshee2 » -> « Banshee 2 », « apc » -> « APC ».
inline std::string Joli(std::string_view mot) {
    for (std::string_view sigle : {"apc", "fcr", "fr36", "pmp700", "sfb1000", "dzy200"})
        if (mot == sigle) {
            std::string s(mot);
            for (char& c : s) c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
            return s;
        }
    std::string s;
    for (std::size_t k = 0; k < mot.size(); ++k) {
        char c = mot[k] == '_' ? ' ' : mot[k];
        const bool chiffre = c >= '0' && c <= '9';
        if (chiffre && !s.empty() && s.back() != ' ' && !(s.back() >= '0' && s.back() <= '9')) s += ' ';
        if ((s.empty() || s.back() == ' ') && c >= 'a' && c <= 'z') c = static_cast<char>(c - 'a' + 'A');
        s += c;
    }
    return s;
}

// « towtruck  0x9A13… » -> « towtruck » ; « 0x9A13… » -> rien.
inline std::string_view SansCle(std::string_view choix) {
    if (choix.substr(0, 2) == "0x" || choix.substr(0, 2) == "0X") return {};
    const std::size_t k = choix.rfind(" 0x");
    std::string_view nom = k == std::string_view::npos ? choix : choix.substr(0, k);
    while (!nom.empty() && nom.back() == ' ') nom.remove_suffix(1);
    return nom;
}

// Les noms a montrer pour les choix d'une option, dans l'ordre. Un numero sans nom porte son rang parmi les siens.
inline std::vector<std::string> NomsDesChoix(std::string_view option, const std::vector<std::string>& choix) {
    std::vector<std::string> l;
    l.reserve(choix.size());
    if (option == "weather.type") {
        for (const Temps& t : kTemps) l.push_back(Dit(t.fr, t.en) + std::string(t.sur ? "" : Dit(" (à l'essai)", " (trial)")));
        return l;
    }
    if (option == "tool.pick" || option == "care.pick") {  // avec le nombre que le jeu permet d'en porter
        for (const std::string& c : choix)
            for (const Entree& e : kCatalogue)
                if (c == e.en) l.push_back(std::string(Dit(e.fr, e.en)) + " (max. " + std::to_string(e.auPlus) + ")");
        return l;
    }
    const char* sansNom = option == "spawn.model"         ? Dit("Sans nom n° ", "Unnamed no. ")
                          : option == "weapon.collection" ? Dit("Lot n° ", "Set no. ")
                          : option == "spawn.character"   ? Dit("Personnage n° ", "Character no. ")
                                                          : Dit("N° ", "No. ");
    int numero = 0;
    for (const std::string& c : choix) {
        const std::string_view mot = SansCle(c);
        if (mot.empty()) {
            l.push_back(sansNom + std::to_string(++numero));
            continue;
        }
        const NomDeListe* n = nullptr;
        for (const NomDeListe& x : kNomsDeListe)
            if (mot == x.mot && (!x.option[0] || option == x.option)) { n = &x; break; }
        if (n) l.emplace_back(Dit(n->fr, n->en));
        else if (option == "spawn.model" || option == "spawn.character") l.push_back(Joli(mot));
        else l.push_back(anglais ? std::string(mot) : Fr(std::string(mot)));
    }
    return l;
}

}  // namespace trainer::hnh
