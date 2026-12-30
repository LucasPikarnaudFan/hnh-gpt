// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les textes du menu en français, a l'affichage seulement (la source d'origine reste en anglais).
// tests/trainer_tests.cpp verifie que chaque page, section et ligne a le sien.
#pragma once
#include "hnh_catalogue.hpp"
#include "hnh_meteo.hpp"

#include <string>
#include <string_view>
#include <unordered_map>

namespace trainer::hnh {

struct Mot { const char* en; const char* fr; };
inline constexpr Mot kMots[] = {
    // pages
    {"VI TRAINER", "MODS SOLO"}, {"SETTINGS", "RÉGLAGES"}, {"Settings", "Réglages"},
    {"PLAYER", "JOUEUR"}, {"Player", "Joueur"}, {"MONEY AND ITEMS", "ARGENT ET OBJETS"}, {"Money and items", "Argent et objets"}, {"WEAPONS", "ARMES"}, {"Weapons", "Armes"},
    {"VEHICLE", "VÉHICULE"}, {"Vehicle", "Véhicule"}, {"SPAWN", "FAIRE APPARAÎTRE"}, {"Spawn", "Faire apparaître"},
    {"TELEPORT", "TÉLÉPORTATION"}, {"Teleport", "Téléportation"}, {"TIME", "HEURE"}, {"Time", "Heure"}, {"WEATHER", "MÉTÉO"},
    {"Weather", "Météo"}, {"WORLD", "MONDE"}, {"World", "Monde"}, {"MISC", "DIVERS"}, {"Misc", "Divers"},
    {"Health, wanted level, abilities, movement", "Santé, étoiles de police, capacités, déplacement"},
    {"Cash, key cloner and other tools, armor, ammo, unlocks", "Argent, cloneur de clés et autres outils, gilets, munitions, déblocages"},
    {"Ammo, weapon collections, equip", "Munitions, lots d'armes, arme en main"},
    {"The vehicle you are in: repair, handling, lights, doors", "Le véhicule où tu es : réparer, conduite, phares, portes"},
    {"Story characters, models, nearby entities", "Personnages de l'histoire, modèles, ce qui est autour"},
    {"Waypoint, slots, coordinates, no-clip", "Repère de la carte, positions gardées, coordonnées, vol libre"},
    {"Clock, presets, game speed", "Horloge, moments de la journée, vitesse du jeu"},
    {"Weather type, rain and wind", "Temps qu'il fait, pluie et vent"},
    {"Traffic, pedestrians, nearby actions, gravity", "Circulation, passants, ce qui est autour, gravité"},
    {"Camera, screen effects, radio, logging", "Caméra, effets d'écran, radio, journal"},
    {"Experimental features, re-apply interval, status line", "Fonctions à l'essai, rythme, ligne d'état"},
    {"BODY", "CORPS"}, {"Body", "Corps"}, {"LOOK", "APPARENCE"}, {"Look", "Apparence"},
    {"Build, muscles and fat, walk, mood, drunk, wet, dirty", "Carrure, muscles et graisse, démarche, humeur, ivresse, eau, saleté"},
    {"Hair, beard, clothes: every part the game lets you change", "Cheveux, barbe, vêtements : tout ce que le jeu laisse changer"},
    // sections
    {"Muscles and fat", "Muscles et graisse"}, {"Build", "Carrure"}, {"Way of being", "Allure"}, {"Endurance", "Endurance"}, {"One part", "Une partie"}, {"Everything", "Tout"},
    {"Money", "Argent"}, {"Tools", "Outils"}, {"Protection, care and ammo", "Protection, soins et munitions"}, {"Unlocks", "Déblocages"},
    {"Health", "Santé"}, {"Wanted level", "Étoiles de police"}, {"Abilities", "Capacités"}, {"Movement", "Déplacement"},
    {"Appearance", "Apparence"}, {"Story", "Histoire"}, {"Ammo", "Munitions"}, {"Condition", "État"}, {"Driving", "Conduite"},
    {"Lights and doors", "Phares et portes"}, {"Personal vehicle", "Véhicule personnel"}, {"Story characters", "Personnages de l'histoire"},
    {"Models", "Modèles"}, {"Clean up", "Nettoyer"}, {"Quick", "Rapide"}, {"Saved positions", "Positions gardées"},
    {"Coordinates", "Coordonnées"}, {"Population", "Habitants"}, {"Nearby", "Autour de toi"}, {"Physics", "Physique"},
    {"Screen and sound", "Écran et son"}, {"Logging", "Journal"}, {"More", "Autres"},
    // joueur
    {"Invincible", "Invincible"}, {"Bring the second character here", "Amener le second personnage ici"},
    {"Teleport to the second character", "Aller au second personnage"}, {"Heal", "Se soigner"}, {"Keep health full", "Santé toujours pleine"},
    {"Refill the body armor", "Remplir le gilet"}, {"Keep the body armor full", "Gilet toujours plein"},
    {"Which protection", "Numéro de la protection"}, {"Level of that protection (fraction of max)", "Niveau de cette protection (part du maximum)"},
    {"Max health", "Santé maximale"}, {"Health recharge multiplier", "Vitesse de récupération"}, {"Clear wanted level", "Enlever les étoiles"},
    {"Never wanted", "Jamais recherché"}, {"Set wanted level", "Mettre des étoiles"}, {"Max wanted level", "Étoiles au plus"},
    {"Disable wanted system", "Couper les étoiles"}, {"Everyone ignores player", "Tout le monde m'ignore"}, {"Police ignore player", "La police m'ignore"},
    {"Invisible", "Invisible"}, {"Opacity", "Opacité"}, {"No ragdoll", "Ne jamais tomber"}, {"Cannot be damaged", "Aucun dégât"},
    {"All damage proofs", "À l'épreuve de tout"}, {"Infinite stamina", "Endurance sans fin"}, {"Move rate", "Vitesse de course"},
    {"Hold move rate", "Garder cette vitesse"}, {"Freeze position", "Figer sur place"}, {"No gravity", "Sans gravité"},
    {"No collision", "Traverser les murs"}, {"Clean blood and water", "Nettoyer le sang et l'eau"},
    {"Stop current action (can crash in scripted scenes)", "Arrêter l'action en cours (risqué en mission)"}, {"Suicide", "Mourir"},
    {"Launch upwards", "Lancer en l'air"}, {"No gravity (entity)", "Sans gravité (autre façon)"}, {"Accuracy", "Précision au tir"}, {"Sweat", "Sueur"},
    {"Put out fire on player", "Éteindre le feu sur moi"}, {"Only damaged by player", "Blessé seulement par le joueur"},
    {"Change player model: model selected in SPAWN", "Changer de modèle : celui de « Faire apparaître »"},
    {"Unlimited breath underwater", "Respirer sous l'eau"}, {"Jump", "Sauter"}, {"Super jump", "Super saut"}, {"Super jump height (m)", "Hauteur du super saut (m)"}, {"Activate special ability", "Lancer la capacité spéciale"},
    {"Charge special ability", "Recharger la capacité spéciale"}, {"Keep special ability charged", "Capacité spéciale toujours pleine"},
    {"Reset special ability", "Remettre la capacité à zéro"}, {"Disable special ability", "Couper la capacité spéciale"},
    {"Auto-walk forward", "Avancer tout seul"},
    // corps et apparence
    {"Muscles (0 to 10)", "Muscles (0 à 10)"}, {"Fat (-10 to 10)", "Graisse (-10 à 10)"}, {"Freeze this body", "Figer ce corps"}, {"Body as before", "Corps d'avant"},
    {"Take this body", "Prendre ce corps"}, {"My own body back", "Retrouver mon corps d'avant"}, {"Read my body again", "Relire mon corps"},
    {"Way of walking", "Démarche"}, {"Mood", "Humeur"}, {"Drunk", "Ivresse"}, {"Wet", "Mouillé"}, {"Dirt and wounds (0 to 3)", "Saleté et blessures (0 à 3)"},
    {"Wash: no more dirt, blood or water", "Se laver : plus de saleté, de sang ni d'eau"}, {"Voice volume", "Volume de la voix"},
    {"Stamina comes back (times)", "L'endurance revient (fois)"}, {"Stamina goes down (times)", "L'endurance baisse (fois)"},
    {"Mine", "La mienne"}, {"Angry", "En colère"}, {"Sad", "Triste"}, {"Nervous", "Nerveux"}, {"Scared", "Apeuré"}, {"Injured", "Blessé"},
    {"Relaxed", "Détendu"}, {"Excited", "Excité"}, {"Depressed", "Abattu"}, {"Unenthusiastic", "Blasé"}, {"Charming", "Séducteur"},
    {"Panic", "Paniqué"}, {"Tipsy", "Un peu ivre"}, {"Quite drunk", "Ivre"}, {"Very drunk", "Ivre mort"},
    {"Part", "Partie"}, {"Which one", "Lequel"}, {"Variant", "Variante"}, {"Put it on", "Le mettre"}, {"Take this part off", "Enlever cette partie"},
    {"This part as before", "Cette partie comme avant"}, {"Everything as before", "Tout comme avant"},
    {"Read again what I wear", "Relire ce que je porte"},
    {"James Lee", "James Lee"}, {"Look like James Lee", "Prendre l'allure de James Lee"}, {"Always this look", "Toujours cette allure"},
    {"Haircut", "Coiffure"}, {"Hair tint", "Teinte des cheveux"}, {"Top", "Haut"}, {"Trousers", "Pantalon"}, {"Necklace", "Collier"}, {"Shoes", "Chaussures"},
    {"Face", "Visage"}, {"Save this look", "Garder ce look"}, {"Keep this face", "Garder ce visage"}, {"Eyebrows", "Sourcils"}, {"Eyebrow tint", "Teinte des sourcils"},
    // argent et objets (les noms des objets : hnh_catalogue.hpp)
    {"Show current cash", "Voir la somme actuelle"}, {"Give 1,000", "Donner 1 000"}, {"Give 10,000", "Donner 10 000"},
    {"Give 100,000", "Donner 100 000"}, {"Give 1,000,000", "Donner 1 000 000"}, {"Amount", "Montant"}, {"Add this amount", "Ajouter ce montant"},
    {"Take this amount away", "Enlever ce montant"}, {"Set my cash to this amount", "Mettre mon argent à ce montant"},
    {"Put this amount on the nearest person", "Mettre ce montant sur la personne la plus proche"},
    {"Where the money goes", "Où va l'argent"}, {"BuckMe", "BuckMe"}, {"My pocket", "En poche"},
    {"Wallet", "Portefeuille"}, {"No money limit", "Argent sans limite"}, {"Money always full", "Argent toujours plein"},
    {"Unlock every tool", "Débloquer tous les outils"}, {"Object to carry", "Objet à porter"}, {"Take this object with me", "Prendre cet objet sur moi"},
    {"Tool to take", "Outil à prendre"}, {"Take this tool", "Prendre cet outil"}, {"Take all of these tools", "Prendre tous ces outils"},
    {"Wear body armor", "Mettre un gilet pare-balles"}, {"Take the body armor off", "Enlever le gilet pare-balles"},
    {"Health item to take", "Soin à prendre"}, {"Take this health item", "Prendre ce soin"},
    {"Take every health item", "Prendre tous les soins"},
    {"Fill every kind of ammo", "Remplir toutes les munitions"}, {"Unlock the game's own cheat codes", "Débloquer les codes de triche du jeu"},
    {"Unlock the races", "Débloquer les courses"}, {"Put back as before", "Remettre comme avant"},
    {"Write what I carry to the log", "Écrire ce que je porte dans le journal"},
    // armes
    {"My weapons", "Mes armes"}, {"GTA-style inventory", "Inventaire à la GTA"}, {"Weapon slot", "Case d'armes"}, {"Weapon of this slot", "Arme de cette case"},
    {"Put the weapon away", "Ranger l'arme"}, {"Add every weapon of this slot", "Tout ajouter à cette case"}, {"Fill the ammo of this slot", "Remplir les munitions de cette case"},
    {"Key: next weapon", "Touche : arme suivante"}, {"Key: previous weapon", "Touche : arme précédente"}, {"Key: next slot", "Touche : case suivante"},
    {"Number keys 1 to 8", "Chiffres 1 à 8 : une case chacun"}, {"For whom", "Pour qui"},
    {"Infinite ammo (no reload)", "Munitions sans fin (sans recharger)"}, {"Refill current weapon", "Remplir l'arme en main"},
    {"Keep current weapon full", "Arme en main toujours pleine"}, {"Fill clip of best weapon", "Remplir le chargeur de la meilleure arme"},
    {"Give weapon collection", "Donner un lot d'armes (remplace les tiennes)"}, {"Give the largest weapon collection", "Donner le plus gros lot d'armes"},
    {"Equip weapon", "Arme choisie"}, {"Give: count", "Combien en donner"}, {"Give the weapon selected above", "Donner l'arme choisie"},
    {"Give every listed weapon", "Donner toutes les armes"}, {"Back to my earlier weapons", "Revenir à mes armes d'avant"}, {"Ammo type", "Sorte de munitions"},
    {"Raise ammo of that type to", "Monter ces munitions à"}, {"Drop current weapon", "Lâcher l'arme en main"},
    {"Remove all ammo", "Enlever toutes les munitions"}, {"Hide carried weapons", "Cacher les armes portées"},
    {"Keep weapons when dead", "Garder ses armes en mourant"},
    // véhicule
    {"Repair", "Réparer"}, {"Wash", "Laver"}, {"Indestructible", "Indestructible"}, {"Auto repair", "Réparer tout seul"},
    {"Engine off", "Couper le moteur"}, {"Boost speed (m/s)", "Vitesse du coup de turbo (m/s)"}, {"Boost", "Coup de turbo"},
    {"Speed (m/s)", "Vitesse (m/s)"}, {"Unlock nearby vehicles", "Déverrouiller les véhicules autour"},
    {"Damage", "Dégâts"}, {"Realistic damage", "Dégâts réalistes"}, {"Damage strength (%)", "Force des dégâts (%)"},
    {"Share of the body (%)", "Part de la carrosserie (%)"}, {"Share of the engine (%)", "Part du moteur (%)"}, {"Share of the wheels (%)", "Part des roues (%)"},
    {"Nearby cars too", "Aussi les voitures proches"},
    {"Stop dead", "Arrêt net"}, {"Set on wheels", "Remettre sur ses roues"}, {"Lights", "Phares"}, {"Door locks", "Verrouillage"},
    {"Open all doors", "Ouvrir toutes les portes"}, {"Close all doors", "Fermer toutes les portes"},
    {"Never fall off or fly out", "Ne jamais être éjecté"}, {"Invisible vehicle", "Véhicule invisible"}, {"Burst tyres", "Crever les pneus"},
    {"Enter nearest vehicle", "Monter dans le véhicule le plus proche"}, {"Explode", "Faire exploser"}, {"Delete", "Supprimer"},
    {"Handbrake", "Frein à main"}, {"Interior light", "Plafonnier"}, {"Full beam", "Pleins phares"}, {"Hazard lights", "Feux de détresse"},
    {"Alarm", "Alarme"}, {"Burnout", "Patiner sur place"}, {"Fix tyres", "Réparer les pneus"}, {"Break off doors", "Arracher les portes"},
    {"Engine power boost", "Puissance du moteur"}, {"Top speed limit (m/s)", "Vitesse maximale (m/s)"}, {"Steering bias", "Direction déviée"},
    {"Mark as owned, not stolen", "Dire qu'il est à moi, pas volé"}, {"Replace Jason's personal vehicle", "En faire la voiture personnelle de Jason"},
    {"Put out fire on vehicle", "Éteindre le feu du véhicule"},
    {"Call my last vehicle", "Appeler mon dernier véhicule"}, {"Spawn my favourite vehicle", "Faire venir mon véhicule préféré"},
    {"Keep this vehicle as my favourite", "Garder ce véhicule comme préféré"},
    {"Good as new: repair, wash, back on its wheels", "Comme neuf : réparé, lavé, sur ses roues"}, {"Back to where I was", "Revenir où j'étais"},
    // faire apparaître
    {"Vehicle category", "Catégorie de véhicule"}, {"Also list special models", "Montrer aussi les modèles spéciaux"},
    {"Model (shvi\\trainer_models.txt)", "Modèle"}, {"Distance ahead (m)", "Distance devant moi (m)"},
    {"Cars without a tracker", "Voitures sans traqueur"}, {"Also the ones I take in the street", "Aussi celles que je prends dans la rue"},
    {"Spawn vehicle: listed model", "Faire apparaître ce véhicule"}, {"Spawn vehicle: same model as mine or nearest", "Un véhicule comme le mien ou le plus proche"},
    {"Add nearby vehicle models to the list", "Ajouter les véhicules autour à la liste"}, {"Spawn ped: listed model", "Faire apparaître ce personnage"},
    {"Spawn ped: same model as nearest", "Un passant comme le plus proche"}, {"Story character", "Personnage de l'histoire"},
    {"Spawn that story character here", "Le faire apparaître ici"}, {"Log which story characters are available", "Écrire lesquels sont disponibles"},
    {"Log the spawned character", "Écrire où il est"}, {"Bring the spawned character here", "L'amener ici"},
    {"Despawn the spawned character", "Le faire disparaître"}, {"Spawn ped: same model as player", "Un double de moi"},
    {"Spawn object: listed model", "Faire apparaître cet objet"}, {"Spawn object: same model as nearest", "Un objet comme le plus proche"},
    {"Delete nearby peds", "Supprimer les passants autour"}, {"Delete nearby vehicles", "Supprimer les véhicules autour"},
    // téléportation
    {"To map waypoint", "Aller au repère de la carte"}, {"Remove map waypoint", "Enlever le repère"}, {"Step (m)", "Longueur d'un pas (m)"},
    {"Step forward", "Un pas en avant"}, {"Step up", "Un pas vers le haut"}, {"Step down", "Un pas vers le bas"}, {"Slot", "Emplacement"},
    {"Save position to slot", "Garder ma position ici"}, {"Go to slot", "Aller à cette position"}, {"X", "X"}, {"Y", "Y"}, {"Z", "Z"},
    {"Go to X Y Z", "Aller à X Y Z"}, {"Copy current position to X Y Z", "Recopier ma position dans X Y Z"},
    {"Go to X Y Z (engine teleport, loads the area)", "Aller à X Y Z (le jeu charge l'endroit)"}, {"Cancel engine teleport", "Annuler ce trajet"},
    {"Heading (degrees)", "Direction (degrés)"}, {"No-clip (walk direction, frozen)", "Vol libre"},
    {"No-clip speed (m/s)", "Vitesse du vol libre (m/s)"},
    // heure
    {"Hour", "Heure"}, {"Minute", "Minute"}, {"Forward one hour", "Une heure de plus"}, {"Back one hour", "Une heure de moins"},
    {"Preset", "Moment de la journée"}, {"Freeze clock", "Arrêter l'horloge"}, {"Game speed", "Vitesse du jeu"},
    {"Hold game speed", "Garder cette vitesse de jeu"}, {"Follow system clock", "À l'heure du PC"}, {"Clock speed (times)", "Vitesse de l'horloge (fois)"},
    // météo
    {"Hold selected weather", "Garder ce temps"}, {"Random weather", "Temps au hasard"}, {"Clear weather override", "Rendre la météo au jeu"},
    {"Change the weather gently", "Changer de temps en douceur"}, {"Freeze the sky", "Figer le ciel"},
    {"Weather changes (%)", "Changements de temps (%)"}, {"Rain and storms (%)", "Pluie et orages (%)"},
    {"Rain level", "Force de la pluie"}, {"Wind speed", "Force du vent"}, {"Wind direction", "Direction du vent"},
    // monde
    {"Traffic density", "Circulation"}, {"Apply traffic density", "Appliquer la circulation"}, {"Pedestrian density", "Passants"},
    {"Apply pedestrian density", "Appliquer les passants"}, {"Everyone flees from player", "Tout le monde me fuit"},
    {"Apply pedestrian density to ambient peds too", "Aussi pour les passants d'ambiance"}, {"Radius (m)", "Rayon (m)"}, {"Clear area", "Vider l'endroit"},
    {"Kill nearby pedestrians", "Tuer les passants autour"}, {"Delete nearby pedestrians", "Supprimer les passants autour"},
    {"Stop nearby pedestrians", "Arrêter les passants autour"}, {"Explode nearby vehicles", "Faire exploser les véhicules autour"},
    {"Repair nearby vehicles", "Réparer les véhicules autour"}, {"Launch nearby vehicles", "Lancer en l'air les véhicules autour"},
    {"Explosion type", "Sorte d'explosion"}, {"Explosion ahead", "Explosion devant moi"}, {"Gravity level", "Gravité"},
    {"Pause game", "Mettre le jeu en pause"}, {"Put out fires nearby", "Éteindre les feux autour"}, {"No random police", "Pas de police au hasard"},
    {"No random trains", "Pas de trains"}, {"No random boats", "Pas de bateaux"},
    // divers
    {"Camera shake", "Secouer la caméra"}, {"Stop camera shake", "Arrêter de secouer"}, {"Clear screen effects", "Enlever les effets d'écran"},
    {"Colour filter strength", "Force du filtre de couleurs"}, {"Skip the radio forward", "Avancer la radio"}, {"Log position", "Écrire ma position"},
    {"Log model of player and vehicle", "Écrire mon modèle et celui du véhicule"}, {"Log current character", "Écrire le personnage joué"},
    {"Log a read-only probe of the player", "Écrire l'état du joueur"}, {"Log entity counts", "Écrire combien d'objets"},
    // réglages
    {"Allow experimental features", "Permettre les fonctions à l'essai"},
    {"Runs features whose natives or arguments are not confirmed yet", "Elles peuvent ne rien faire, ou faire planter le jeu"},
    {"Re-apply interval (ms)", "Rythme de rappel (ms)"}, {"How often held toggles are applied again", "Tous les combien ce qui est allumé est redemandé"},
    {"Status line", "Ligne d'état"}, {"Position, heading and speed at the top left", "Position, direction et vitesse, menu ouvert"},
    {"Log feature availability", "Écrire la liste des fonctions"}, {"Writes every feature's state to shvi.log", "Dans le journal du menu"},
    // étiquettes et aides
    {"BLOCKED", "BLOQUÉ"}, {"N/A", "ABSENT"}, {"EXP", "ESSAI"}, {"LOCKED", "VERROU"}, {"NEW", "ESSAI"},
    {"Not available in this build", "Absent de cette version du jeu"},
    {"Off until you close the game: the game hit an error with it", "Arrêtée jusqu'à la fermeture du jeu : le jeu a fait une faute avec elle"},
    {"Experimental: allow it in Settings", "À l'essai : à permettre dans Réglages"},
    {"Experimental: an argument is assumed", "À l'essai : peut ne rien faire"},
    {"Experimental: native names are unconfirmed", "À l'essai : peut ne rien faire"},
    {"Never tried in the game: only on the copy of your save", "Jamais essayé en jeu : seulement sur la copie de ta sauvegarde"},
    {"Replacing Jason's vehicle can remove his previous car from the garage.", "Peut enlever du garage la voiture d'avant de Jason"},
    // messages
    {"Stay in the selected vehicle as Jason.", "Reste dans le véhicule, avec Jason."},
    {"Story vehicle service is unavailable.", "Le jeu n'est pas prêt pour ça."},
    {"Could not read Jason's equipped vehicle.", "La voiture de Jason ne se lit pas."},
    {"Could not read Jason's personal vehicle.", "La voiture personnelle de Jason ne se lit pas."},
    {"Jason's personal vehicle changed during registration.", "La voiture de Jason a changé entre-temps."},
    {"Game could not finish tracking the equipped vehicle.", "Le jeu n'a pas pu finir."},
    {"Game refused the personal vehicle swap.", "Le jeu a refusé l'échange."},
    {"Game did not confirm the personal vehicle swap.", "Le jeu n'a pas confirmé l'échange."},
    {"Jason's personal vehicle is now this vehicle.", "C'est maintenant la voiture de Jason."},
    {"This is already Jason's personal vehicle.", "C'est déjà la voiture de Jason."},
    {"Enter the vehicle you want to register as Jason.", "Monte d'abord dans le véhicule, avec Jason."},
    {"Checking Jason's personal vehicle...", "Je regarde la voiture de Jason…"},
};

// Le texte français, ou nul s'il n'y en a pas.
inline const char* Trouve(std::string_view en) {
    static const auto* const mots = [] {
        auto* m = new std::unordered_map<std::string_view, const char*>();
        for (const Mot& x : kMots) m->emplace(x.en, x.fr);
        for (const Entree& x : kCatalogue) m->emplace(x.en, x.fr);
        for (const Temps& x : kTemps) m->emplace(x.en, x.fr);
        return m;
    }();
    auto it = mots->find(en);
    return it == mots->end() ? nullptr : it->second;
}

// Le texte à montrer : en français quand il existe, tel quel sinon.
inline std::string Fr(const std::string& en) {
    if (const char* fr = Trouve(en)) return fr;
    constexpr std::string_view kNeeds = "Needs ", kBlocked = "Blocked: ";
    if (en.rfind(kNeeds, 0) == 0) return "Il manque " + en.substr(kNeeds.size());
    if (en.rfind(kBlocked, 0) == 0)
        return en.find("also stops this menu") != std::string::npos ? "Coupé : le menu s'arrêterait avec le jeu"
               : en.find("never reads it") != std::string::npos   ? "Coupé : le jeu n'en tient pas compte"
                                                                  : "Coupé : fait planter le jeu";
    return en;
}

}  // namespace trainer::hnh
