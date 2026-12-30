// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les objets que le menu sait donner, ranges, avec un nom clair en anglais et en français. Rien que des donnees : le menu en
// fait ses lignes, hnh_fr.hpp ses traductions, hnh_objets.hpp ce qu'elles font.
//
// Les noms viennent des scripts et des textes du jeu (nativedb/db/1794606036/names), ou d'un nom retrouve par son code (marque
// « retrouve » plus bas : le code correspond, le texte du jeu manque). Rien ici n'est un objet d'edition payante : le revolver
// 796A1F2A, que son texte dit reserve a l'edition Ultimate, et les habillages offerts sont laisses de cote.
//
// Les outils, les soins et leurs maximums ont ete lus dans la partie le 29 decembre 2026 : le code d'un objet est aussi celui de son
// nom affiche, donc le nom français est celui du jeu ; l'anglais est traduit ici. Un objet sans nom garde sa sorte et son numero.
// Le gilet n'est pas la : pour ce jeu c'est un vetement (hnh_gilet.hpp). La nourriture non plus : elle se consomme sur place, le jeu
// n'en laisse aucune dans le sac.
#pragma once
#include <cstddef>
#include <cstdint>
#include <vector>

namespace trainer::hnh {

enum class Rang : std::uint8_t { kArgent, kOutils, kSoins, kMunitions, kArmes };
// Par ou il se donne : objet d'inventaire (HNH_ITEM_*), deblocage (HNH_UNLOCK_*), arme (HNH_GIVE_ITEM), munitions
// (SET_PED_AMMO_BY_TYPE, verifie en jeu : monte seulement, s'arrete au maximum de la sorte).
enum class Voie : std::uint8_t { kObjet, kDeblocage, kArme, kMunitions };

struct Entree {
    Rang rang;
    Voie voie;
    std::uint32_t cle;  // joaat du nom que lui donne le jeu
    const char* en;
    const char* fr;
    bool essai = true;  // jamais essaye en jeu
    std::int16_t auPlus = 0;  // combien il peut en porter, lu dans le jeu (0 : pas un objet du sac)
    bool sur = true;    // faux : on ne sait pas ce que c'est, jamais dans « Tout prendre »
};

inline constexpr Entree kCatalogue[] = {
    {Rang::kArgent, Voie::kObjet, 0x7C407083u, "Cash", "Argent"},  // currency_cash
    // --- outils : des deblocages
    {Rang::kOutils, Voie::kDeblocage, 0x80718941u, "Key cloner", "Cloneur de clés"},                                         // tool_key_cloner
    {Rang::kOutils, Voie::kDeblocage, 0xEE916660u, "Lock pick gun", "Pistolet à crocheter"},                                 // tool_snap_gun
    {Rang::kOutils, Voie::kDeblocage, 0xB1A3C751u, "Slim jim (opens car doors)", "Tige pour ouvrir les portières"},          // tool_slim_jim
    {Rang::kOutils, Voie::kDeblocage, 0x4585125Au, "Cut-off saw", "Disqueuse"},                                              // tool_cutoff_tool
    {Rang::kOutils, Voie::kDeblocage, 0x8642D967u, "Dye pack jammer", "Brouilleur de sachets d'encre"},                      // tool_dyepack_jammer
    // --- outils : ranges par le jeu avec les armes
    {Rang::kOutils, Voie::kArme, 0xA120AF7Bu, "Binoculars", "Jumelles"},                    // retrouve : weaponspec_tool_binoculars_hightech
    {Rang::kOutils, Voie::kArme, 0xA6023444u, "Camera", "Appareil photo"},                  // retrouve : weaponspec_tool_camera_default
    {Rang::kOutils, Voie::kArme, 0xEBA4BBDEu, "Flashlight", "Lampe torche"},                // retrouve : weaponspec_tool_flashlight_default
    {Rang::kOutils, Voie::kArme, 0xD39BACD9u, "Crowbar", "Pied-de-biche"},                  // retrouve : weaponspec_melee_crowbar_01a
    {Rang::kOutils, Voie::kArme, 0xD17E2826u, "Metal detector", "Détecteur de métaux"},
    // --- outils : des objets du sac
    {Rang::kOutils, Voie::kObjet, 0x02874CE7u, "Parachute", "Parachute", true, 3},
    {Rang::kOutils, Voie::kObjet, 0x54E65FBAu, "Lock pick", "Rossignol", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x7F0AF9FEu, "Pry bar", "Pince-monseigneur", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x291F11D3u, "Wire cutters", "Pince coupante", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xC7B2D735u, "Screwdriver", "Tournevis", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xCBBC1170u, "Police scanner", "Scanner de la police", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x2DEC0628u, "Plate changer", "Changeur de plaque", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x311B5B76u, "Tracker jammer", "Brouilleur de traceur", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x00829E1Bu, "Improved jammer", "Brouilleur amélioré", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xA15E194Bu, "Relay box", "Boîtier relais", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xAD4C3FAFu, "Zip tie", "Collier de serrage", true, 10},
    {Rang::kOutils, Voie::kObjet, 0xDDFAAE18u, "USB stick", "Clé USB", true, 5},
    {Rang::kOutils, Voie::kObjet, 0xFDFF976Au, "Freshwater lure, small", "Leurre d'eau douce, petit", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xD6BB7C59u, "Freshwater lure, medium", "Leurre d'eau douce, moyen", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x0FD29421u, "Saltwater lure, small", "Leurre d'eau salée, petit", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x7ADE4A3Fu, "Saltwater lure, medium", "Leurre d'eau salée, moyen", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x145128D1u, "Saltwater lure, large", "Leurre d'eau salée, grand", true, 1},
    {Rang::kOutils, Voie::kObjet, 0x4FFA2A05u, "Candy cane lure", "Leurre sucre d'orge", true, 1},
    {Rang::kOutils, Voie::kObjet, 0xE065DBFBu, "Tool E065DBFB", "Outil E065DBFB", true, 1, false},
    // --- soins : des objets du sac
    {Rang::kSoins, Voie::kObjet, 0x5D2BDB2Eu, "Health kit", "Trousse de soin", true, 10},
    {Rang::kSoins, Voie::kObjet, 0xD2801C3Fu, "First aid kit", "Trousse de secours", true, 10},
    {Rang::kSoins, Voie::kObjet, 0x2D06662Eu, "Zombix", "Zombix", true, 5},                              // son texte : la sante pleine
    {Rang::kSoins, Voie::kObjet, 0x11B52F05u, "Adrenaline", "Adrénaline", true, 3},                      // son texte : moins de degats un moment
    {Rang::kSoins, Voie::kObjet, 0x71368DCFu, "Energy bar", "Barre énergétique", true, 10},
    {Rang::kSoins, Voie::kObjet, 0x06210773u, "Manifestick Vitality", "Manifestick Vitality", true, 10},
    {Rang::kSoins, Voie::kObjet, 0x38586BE1u, "Manifestick Pure", "Manifestick pur", true, 10},
    // --- munitions
    {Rang::kMunitions, Voie::kMunitions, 0x743D4F54u, "Pistol ammo", "Munitions de pistolet", false},
    {Rang::kMunitions, Voie::kMunitions, 0x64356159u, "Revolver ammo", "Munitions de revolver", false},
    {Rang::kMunitions, Voie::kMunitions, 0x6C7D23B8u, "SMG ammo", "Munitions de mitraillette", false},
    {Rang::kMunitions, Voie::kMunitions, 0x0D05319Fu, "Rifle ammo", "Munitions de fusil d'assaut", false},
    {Rang::kMunitions, Voie::kMunitions, 0x7BCB8955u, "Tactical rifle ammo", "Munitions de fusil tactique", false},
    {Rang::kMunitions, Voie::kMunitions, 0x90083D3Bu, "Shotgun shells", "Cartouches de fusil à pompe", false},
    {Rang::kMunitions, Voie::kMunitions, 0x4C98087Bu, "Sniper ammo", "Munitions de précision", false},
    {Rang::kMunitions, Voie::kMunitions, 0x8328416Bu, "Sniper darts (harmless)", "Fléchettes de précision (sans danger)", false},  // retrouve : ammo_sniper_non_lethal
    {Rang::kMunitions, Voie::kMunitions, 0x6AA1343Fu, "Machine gun ammo", "Munitions de mitrailleuse", false},                  // retrouve : ammo_mg
    {Rang::kMunitions, Voie::kMunitions, 0x9FC5C882u, "Minigun ammo", "Munitions de minigun", false},
    {Rang::kMunitions, Voie::kMunitions, 0x57BD498Fu, "Launcher grenades", "Grenades de lance-grenades", false},                // retrouve : ammo_launched_grenade
    {Rang::kMunitions, Voie::kMunitions, 0x2144350Eu, "Frag grenades", "Grenades à main", false},                               // retrouve : ammo_thrown_grenade
    {Rang::kMunitions, Voie::kMunitions, 0x9AAA64ACu, "Flash grenades", "Grenades aveuglantes", false},                         // retrouve : ammo_thrown_flashbang
    {Rang::kMunitions, Voie::kMunitions, 0xF84B15C2u, "Sticky bombs", "Bombes collantes", false},                               // retrouve : ammo_thrown_bomb
    {Rang::kMunitions, Voie::kMunitions, 0x5633F9D5u, "Molotovs", "Cocktails Molotov", false},
    {Rang::kMunitions, Voie::kMunitions, 0x785B097Bu, "Spears", "Harpons", false},
    {Rang::kMunitions, Voie::kMunitions, 0x7EE6CAA1u, "Stun gun charges", "Charges de pistolet électrique", false},
    {Rang::kMunitions, Voie::kMunitions, 0x6D3194F3u, "Golf balls", "Balles de golf", false},                                   // retrouve : ammo_sports_golf_ball
    {Rang::kMunitions, Voie::kMunitions, 0x96A68870u, "Rockets", "Munitions de lance-roquettes"},
    {Rang::kMunitions, Voie::kMunitions, 0x67E45803u, "Missiles", "Munitions de lance-missiles"},
    {Rang::kMunitions, Voie::kMunitions, 0x171F0CF9u, "Flares", "Munitions de pistolet de détresse"},
    {Rang::kMunitions, Voie::kMunitions, 0x0FBFDA6Fu, "Small game rifle ammo", "Munitions de fusil à petit gibier"},
    {Rang::kMunitions, Voie::kMunitions, 0xC2A7045Au, "Rubber pistol ammo", "Munitions de pistolet en caoutchouc"},
    {Rang::kMunitions, Voie::kMunitions, 0x30240037u, "Rubber rifle ammo", "Munitions de fusil d'assaut en caoutchouc"},
    {Rang::kMunitions, Voie::kMunitions, 0x03B11851u, "Tennis balls", "Balles de tennis"},
    // --- armes : pistolets, revolvers
    {Rang::kArmes, Voie::kArme, 0x5875B5DCu, "Klose K17 (pistol)", "Pistolet Klose K17"},
    {Rang::kArmes, Voie::kArme, 0x58A6DAA2u, "Klose K17 MCD (automatic pistol)", "Pistolet automatique Klose K17 MCD"},
    {Rang::kArmes, Voie::kArme, 0x362C337Eu, "Girardi ES9 (pistol)", "Pistolet Girardi ES9"},
    {Rang::kArmes, Voie::kArme, 0xB46F4EFEu, "Girardi ES18 (burst pistol)", "Pistolet à rafales Girardi ES18"},
    {Rang::kArmes, Voie::kArme, 0xA0F6D6A7u, "Scorpio Nipper .38 (small pistol)", "Petit pistolet Scorpio Nipper .38"},
    {Rang::kArmes, Voie::kArme, 0x63701876u, "Duke 1922 (pistol)", "Pistolet Duke 1922"},
    {Rang::kArmes, Voie::kArme, 0x9FCAD864u, "Schlamm DRX (pistol)", "Pistolet Schlamm DRX"},
    {Rang::kArmes, Voie::kArme, 0x29EB8AE0u, "Fairview Kalinga .50 (heavy pistol)", "Gros pistolet Fairview Kalinga .50"},
    {Rang::kArmes, Voie::kArme, 0xB0942FB7u, "Hawk & Little .38 (revolver)", "Revolver Hawk & Little .38"},
    {Rang::kArmes, Voie::kArme, 0x40C2BFB8u, "Wortham WCR1 (small revolver)", "Petit revolver Wortham WCR1"},
    {Rang::kArmes, Voie::kArme, 0x63900E61u, "Duke Mustang .357 (revolver)", "Revolver Duke Mustang .357"},
    {Rang::kArmes, Voie::kArme, 0xA96D4140u, "Scorpio Akulus (heavy revolver)", "Gros revolver Scorpio Akulus"},
    // --- armes : mitraillettes
    {Rang::kArmes, Voie::kArme, 0x9B877501u, "Vom Feuer VF5 (SMG)", "Mitraillette Vom Feuer VF5"},
    {Rang::kArmes, Voie::kArme, 0xEDDA1BF8u, "Vom Feuer VF5C (short SMG)", "Mitraillette courte Vom Feuer VF5C"},
    {Rang::kArmes, Voie::kArme, 0x241C85A2u, "Wortham W-10 (small SMG)", "Petite mitraillette Wortham W-10"},
    {Rang::kArmes, Voie::kArme, 0x817F229Bu, "Zhang Wu Type 9 (small SMG)", "Petite mitraillette Zhang Wu Type 9"},
    {Rang::kArmes, Voie::kArme, 0x42A2194Au, "Schlamm DW-9 (SMG)", "Mitraillette Schlamm DW-9"},
    {Rang::kArmes, Voie::kArme, 0x78F78BADu, "AdB PD-90 (SMG)", "Mitraillette AdB PD-90"},
    {Rang::kArmes, Voie::kArme, 0x3B209582u, "Deever Tech DSG (SMG)", "Mitraillette Deever Tech DSG"},
    {Rang::kArmes, Voie::kArme, 0x5EA6E528u, "BZI Vatra (SMG)", "Mitraillette BZI Vatra"},
    // --- armes : fusils
    {Rang::kArmes, Voie::kArme, 0x298D4E30u, "Duke 556 (rifle)", "Fusil d'assaut Duke 556"},
    {Rang::kArmes, Voie::kArme, 0x5DD5E66Du, "Kozlov KZ-59 (rifle)", "Fusil d'assaut Kozlov KZ-59"},
    {Rang::kArmes, Voie::kArme, 0x01B42DD9u, "Kozlov Hind (short rifle)", "Fusil d'assaut court Kozlov Hind"},
    {Rang::kArmes, Voie::kArme, 0xD20C3144u, "AdB FRA (rifle)", "Fusil d'assaut AdB FRA"},
    {Rang::kArmes, Voie::kArme, 0x1CDD313Eu, "Hillinger Heathen (rifle)", "Fusil d'assaut Hillinger Heathen"},
    {Rang::kArmes, Voie::kArme, 0xB371B958u, "Vom Feuer VF-G1 (rifle)", "Fusil d'assaut Vom Feuer VF-G1"},
    {Rang::kArmes, Voie::kArme, 0xE685E32Fu, "Hawk & Little Mediator (tactical rifle)", "Fusil tactique Hawk & Little Mediator"},
    {Rang::kArmes, Voie::kArme, 0x77080F3Eu, "Wortham W-14 (tactical rifle)", "Fusil tactique Wortham W-14"},
    {Rang::kArmes, Voie::kArme, 0x5694B416u, "Wortham W-22 (tactical rifle)", "Fusil tactique Wortham W-22"},
    {Rang::kArmes, Voie::kArme, 0xACBF3E81u, "Hillinger M306 (tactical rifle)", "Fusil tactique Hillinger M306"},
    {Rang::kArmes, Voie::kArme, 0xCF339C0Du, "Hillinger M306 TMR (tactical rifle)", "Fusil tactique Hillinger M306 TMR"},
    // --- armes : fusils a pompe et a deux canons
    {Rang::kArmes, Voie::kArme, 0xF238661Cu, "Fortune & Son Moreland 850 (shotgun)", "Fusil à pompe Fortune & Son Moreland 850"},
    {Rang::kArmes, Voie::kArme, 0x73C0E6BDu, "Fortune & Son Gorse 425 (short shotgun)", "Fusil à pompe court Fortune & Son Gorse 425"},
    {Rang::kArmes, Voie::kArme, 0x2E40179Cu, "Girardi AZ1200 (shotgun)", "Fusil à pompe Girardi AZ1200"},
    {Rang::kArmes, Voie::kArme, 0x218CBD7Du, "Girardi Verro (short shotgun)", "Fusil à pompe court Girardi Verro"},
    {Rang::kArmes, Voie::kArme, 0xA4C51AAEu, "Girardi Super400 (shotgun)", "Fusil à pompe Girardi Super400"},
    {Rang::kArmes, Voie::kArme, 0x8A47693Cu, "Goodwin Comshot 12 (shotgun)", "Fusil à pompe Goodwin Comshot 12"},
    {Rang::kArmes, Voie::kArme, 0x62315124u, "Kozlov KVGA-12 (automatic shotgun)", "Fusil à pompe automatique Kozlov KVGA-12"},
    {Rang::kArmes, Voie::kArme, 0x6EE185ACu, "Mason & Keen Longshot (double barrel)", "Fusil à deux canons Mason & Keen Longshot"},
    {Rang::kArmes, Voie::kArme, 0xDD26FA33u, "Mason & Keen Shortstraw (sawed-off)", "Canons sciés Mason & Keen Shortstraw"},
    {Rang::kArmes, Voie::kArme, 0x3A7F4DE1u, "Shrewsbury Drifter (double barrel)", "Fusil à deux canons Shrewsbury Drifter"},
    {Rang::kArmes, Voie::kArme, 0xF6A49C8Cu, "Shrewsbury Hobo (sawed-off)", "Canons sciés Shrewsbury Hobo"},
    // --- armes : precision
    {Rang::kArmes, Voie::kArme, 0x13A8DC79u, "Fortune & Son Laird 350 (sniper rifle)", "Fusil de précision Fortune & Son Laird 350"},
    {Rang::kArmes, Voie::kArme, 0x3DB03763u, "Shrewsbury SM-69 (sniper rifle)", "Fusil de précision Shrewsbury SM-69"},
    {Rang::kArmes, Voie::kArme, 0xC4E9D4EDu, "Shrewsbury SMS-01 (sniper rifle)", "Fusil de précision Shrewsbury SMS-01"},
    {Rang::kArmes, Voie::kArme, 0x2F824957u, "Fairview FF-SR (sniper rifle)", "Fusil de précision Fairview FF-SR"},
    {Rang::kArmes, Voie::kArme, 0xF6F083A9u, "Fairview FF-50 (heavy sniper)", "Gros fusil de précision Fairview FF-50"},
    // --- armes : lourdes et a part
    {Rang::kArmes, Voie::kArme, 0xD1882243u, "AdB M350 (machine gun)", "Mitrailleuse AdB M350"},
    {Rang::kArmes, Voie::kArme, 0xF2FB85F4u, "Goodwin LMG 6 (machine gun)", "Mitrailleuse Goodwin LMG 6"},
    {Rang::kArmes, Voie::kArme, 0x9A605B86u, "Hillinger Boomer (grenade launcher)", "Lance-grenades Hillinger Boomer"},
    {Rang::kArmes, Voie::kArme, 0x7115D13Au, "Deever Tech GLR40 (grenade launcher)", "Lance-grenades Deever Tech GLR40"},
    {Rang::kArmes, Voie::kArme, 0x1FEF3CBDu, "Hauners H-AT (rocket launcher)", "Lance-roquettes Hauners H-AT"},
    {Rang::kArmes, Voie::kArme, 0x5DDF8E20u, "Homing rocket launcher", "Lance-roquettes à tête chercheuse"},
    {Rang::kArmes, Voie::kArme, 0xF591E1D5u, "Stun gun", "Pistolet électrique"},              // retrouve : weaponspec_special_stungun_default
    {Rang::kArmes, Voie::kArme, 0xCECD88ABu, "Flare gun", "Pistolet de détresse"},            // retrouve : weaponspec_special_flaregun_default
    {Rang::kArmes, Voie::kArme, 0x9C7767FEu, "Spear gun", "Fusil-harpon"},                    // retrouve : weaponspec_launched_speargun_default
    // --- armes : a lancer
    {Rang::kArmes, Voie::kArme, 0xC24E18BFu, "Frag grenade", "Grenade à main"},
    {Rang::kArmes, Voie::kArme, 0x82ACE2D4u, "Flash grenade", "Grenade aveuglante"},
    {Rang::kArmes, Voie::kArme, 0x25EAE03Cu, "Sticky bomb", "Bombe collante"},
    {Rang::kArmes, Voie::kArme, 0x517AB3F0u, "Molotov", "Cocktail Molotov"},
    // --- armes : au corps a corps
    {Rang::kArmes, Voie::kArme, 0x29E48687u, "Baseball bat", "Batte de baseball"},
    {Rang::kArmes, Voie::kArme, 0xA856495Au, "Aluminum bat", "Batte en aluminium"},
    {Rang::kArmes, Voie::kArme, 0xE9578D10u, "Brass knuckles", "Poing américain"},
    {Rang::kArmes, Voie::kArme, 0xED6E6008u, "Machete", "Machette"},
    {Rang::kArmes, Voie::kArme, 0xD5B28DE0u, "Cleaver", "Hachoir"},
    {Rang::kArmes, Voie::kArme, 0x4969611Cu, "Combat knife", "Couteau de combat"},
    {Rang::kArmes, Voie::kArme, 0x6B992EEEu, "Hunting knife", "Couteau de chasse"},
    {Rang::kArmes, Voie::kArme, 0xA17B7528u, "Survival knife", "Couteau de survie"},
    {Rang::kArmes, Voie::kArme, 0xEC26DA4Au, "Diving knife", "Couteau de plongée"},
    {Rang::kArmes, Voie::kArme, 0x8D6185FCu, "Bushcraft knife", "Couteau de camp"},
    {Rang::kArmes, Voie::kArme, 0xBB98E9A9u, "Pocket knife", "Couteau de poche"},
    {Rang::kArmes, Voie::kArme, 0x3DEF9F33u, "Switchblade", "Couteau à cran d'arrêt"},
    {Rang::kArmes, Voie::kArme, 0x1F1A340Cu, "Fillet knife", "Couteau à filet"},              // retrouve : weaponspec_melee_knife_fillet
    {Rang::kArmes, Voie::kArme, 0xF59F9D17u, "Claw hammer", "Marteau"},
    {Rang::kArmes, Voie::kArme, 0x92B24A47u, "Club hammer", "Massette"},
    {Rang::kArmes, Voie::kArme, 0x72E7B75Cu, "Mallet", "Maillet"},
    {Rang::kArmes, Voie::kArme, 0x2EDAFB4Bu, "Pipe", "Tuyau"},
    {Rang::kArmes, Voie::kArme, 0xDC972F17u, "Pipe wrench", "Clé à tuyau"},
    {Rang::kArmes, Voie::kArme, 0x6531E559u, "Wrench", "Clé plate"},
    {Rang::kArmes, Voie::kArme, 0xC64CC482u, "Torque wrench", "Clé dynamométrique"},
    {Rang::kArmes, Voie::kArme, 0x44B3E022u, "Spade", "Pelle"},
    {Rang::kArmes, Voie::kArme, 0x25DCBACCu, "Pool cue", "Queue de billard"},
    {Rang::kArmes, Voie::kArme, 0x0208AC5Fu, "Golf club (driver)", "Club de golf (driver)"},
    {Rang::kArmes, Voie::kArme, 0x2B14D923u, "Golf club (iron)", "Club de golf (fer)"},
    {Rang::kArmes, Voie::kArme, 0x6D3C24F6u, "Golf club (wedge)", "Club de golf (wedge)"},
    {Rang::kArmes, Voie::kArme, 0x1D1EABBBu, "Golf club (putter)", "Club de golf (putter)"},
    {Rang::kArmes, Voie::kArme, 0x74FBF8D2u, "Golf club (minigolf putter)", "Club de golf (putter de minigolf)"},
};

// Les entrees d'un rang qui passent par une voie, dans l'ordre : l'indice d'un choix du menu y mene.
inline std::vector<const Entree*> Choix(Rang rang, Voie voie) {
    std::vector<const Entree*> out;
    for (const Entree& e : kCatalogue)
        if (e.rang == rang && e.voie == voie) out.push_back(&e);
    return out;
}
// Ce que « Tout prendre » prend : tout le rang, sauf ce qu'on ne sait pas nommer.
inline std::vector<const Entree*> Surs(Rang rang, Voie voie) {
    std::vector<const Entree*> out;
    for (const Entree* e : Choix(rang, voie))
        if (e->sur) out.push_back(e);
    return out;
}
inline const Entree* Connu(std::uint32_t cle) {
    for (const Entree& e : kCatalogue)
        if (e.cle == cle) return &e;
    return nullptr;
}

// Les codes de triche du jeu lui-meme (unlock_cheat_*) : le jeu ne les accepte qu'une fois debloques.
inline constexpr std::uint32_t kTriches[] = {
    // le joueur
    0x008ED056u, 0x19129EC4u, 0x1DBF68A3u, 0x3ADB11E6u, 0x469E81ECu, 0x64957D65u, 0x65F55E03u, 0x6C8E9CD4u, 0x6F326B08u, 0x7F287FC1u, 0x813BB5B8u, 0x9DEE5781u,
    0xAA4633E9u, 0xB4D6E48Eu, 0xC8EBD173u, 0xF57F51BFu,
    // les vehicules
    0x04D370A8u, 0x0E0AC767u, 0x139E9B12u, 0x17F89863u, 0x1E0527B4u, 0x2429A411u, 0x26404EC9u, 0x2891BFCCu, 0x298F1645u, 0x2F1E4968u, 0x474DB6D9u, 0x6A5DE5C5u,
    0x8D026B8Au, 0x9CD9EBEFu, 0xA7AD0FDAu, 0xAFBB1143u, 0xB92C5887u, 0xBB1B89C4u, 0xC6D9590Bu, 0xD0A22D4Cu, 0xD6B40416u, 0xE13DE1D8u, 0xF0623E2Au, 0xFDE0F9EEu,
    // le monde et l'image
    0x56BB6E7Cu, 0x5B080184u, 0x5B9E0288u, 0x6CD2A519u, 0x7EC5C8FFu, 0x8053CBF3u, 0x853F816Fu, 0x90676C42u, 0x91E96F1Eu, 0x92817186u, 0x980126F2u, 0x9B194B6Fu,
    0xA43F93F2u, 0xA8D04890u, 0xB5FE376Fu, 0xBB75EDDFu, 0xBB7EEDEDu, 0xD32171B5u, 0xD5998D92u, 0xE117791Cu, 0xF1BBDA66u,
};
// Les courses et les defis de course (unlock_racing_*, unlock_race_challenge_*).
inline constexpr std::uint32_t kCourses[] = {
    0x00FD99BFu, 0x11158C72u, 0x3AF74D50u, 0x7EFB3C56u, 0xEEDFADAFu, 0xF02A9431u,
    0x13663CA8u, 0x7877AD26u, 0x7A771ECCu, 0x9A77AD5Eu, 0x9F5AF4B9u, 0xA6FC9164u, 0xC1C5AE31u, 0xC52E4FBEu, 0xC74BE3E7u, 0xCE7D6D3Eu, 0xF11C2F33u,
};

}  // namespace trainer::hnh
