// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les vehicules du menu, ranges par categorie (inclus par trainer.hpp).
//
// La categorie vient du jeu : _0x295D8BE7A3545C70(cle) rend la classe ecrite dans la fiche du modele (0x4AAC230 : octet +0x3DA, cinq bits),
// sans rien creer ; le programme donne le nom de chaque numero (table a 0x65023D0 du fichier, reprise dans kClasses). Notre table kVehicules
// sert avant sa reponse, et pour ce que ses classes melangent (remorques, engins, bus). Ce que personne ne connait va dans « Autres » : rien
// ne disparait. Les noms : ceux que le jeu affiche, retrouves par leur code (nativedb/db/1794606036/names/vehicles.tsv) ; ou le nom interne.
#pragma once
#include "hnh_langue.hpp"
#include "hnh_noms.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <iterator>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

namespace trainer::hnh::vehicules {

// Dans l'ordre du menu.
enum class Categorie : std::uint8_t {
    kSport, kSuper, kAncien, kBerline, kCompacte, kCoupe, kSuv, kToutTerrain, kUtilitaire, kCamion, kMoto, kVelo, kBateau, kAvion, kHelico, kPolice,
    kMilitaire, kChantier, kBus, kRemorque, kAutre, kCombien
};
struct NomDeCategorie { const char* fr; const char* en; };
inline constexpr NomDeCategorie kCategories[] = {
    {"Sportives", "Sports cars"}, {"Supersportives", "Supercars"}, {"Anciennes et muscle cars", "Classics and muscle cars"}, {"Berlines", "Sedans"},
    {"Compactes", "Compacts"}, {"Coupés", "Coupes"}, {"SUV", "SUVs"}, {"Tout-terrain et pick-up", "Off-road and pickups"},
    {"Utilitaires et camionnettes", "Utility and vans"}, {"Camions", "Trucks"}, {"Motos", "Motorcycles"}, {"Vélos", "Bicycles"}, {"Bateaux", "Boats"},
    {"Avions", "Planes"}, {"Hélicoptères", "Helicopters"}, {"Police et secours", "Police and rescue"}, {"Militaires", "Military"},
    {"Chantier et agricole", "Construction and farming"}, {"Bus et services", "Buses and services"}, {"Remorques", "Trailers"}, {"Autres", "Others"},
};
static_assert(std::size(kCategories) == static_cast<std::size_t>(Categorie::kCombien));

// Les classes du jeu, dans l'ordre de ses numeros. Le nom d'une seule manque.
struct Classe { const char* nom; Categorie categorie; };
inline constexpr Classe kClasses[] = {
    {"VC_COMPACT", Categorie::kCompacte}, {"VC_SEDAN", Categorie::kBerline}, {"VC_SUV", Categorie::kSuv}, {"VC_COUPE", Categorie::kCoupe},
    {"VC_MUSCLE", Categorie::kAncien}, {"VC_SPORT_CLASSIC", Categorie::kAncien}, {"VC_SPORT", Categorie::kSport}, {"VC_SUPER", Categorie::kSuper},
    {"VC_MOTORCYCLE", Categorie::kMoto}, {"VC_OFF_ROAD", Categorie::kToutTerrain}, {"VC_INDUSTRIAL", Categorie::kChantier},
    {"VC_UTILITY", Categorie::kUtilitaire}, {"VC_VAN", Categorie::kUtilitaire}, {"VC_CYCLE", Categorie::kVelo}, {"VC_BOAT", Categorie::kBateau},
    {"VC_HELICOPTER", Categorie::kHelico}, {"VC_PLANE", Categorie::kAvion}, {"VC_SERVICE", Categorie::kBus}, {"VC_EMERGENCY", Categorie::kPolice},
    {"VC_MILITARY", Categorie::kMilitaire}, {"VC_COMMERCIAL", Categorie::kCamion}, {"VC_RAIL", Categorie::kAutre}, {"VC_BUGGY", Categorie::kToutTerrain},
    {"VC_CART", Categorie::kAutre}, {"VC_CHUCKWAGON", Categorie::kAutre}, {"VC_STAGECOACH", Categorie::kAutre}, {"(26, sans nom)", Categorie::kAutre},
    {"VC_ARMORED_VEHICLE", Categorie::kAutre}, {"VC_INDUSTRIAL_VEHICLE", Categorie::kChantier}, {"VC_PICKUP", Categorie::kToutTerrain},
};
inline constexpr int kPasDeClasse = -1, kClasseVide = 0, kClasseRail = 21;  // zero : une compacte, ou une fiche laissee vide

struct FicheVehicule {
    std::uint64_t cle;
    const char* mot;  // son nom dans le jeu
    const char* fr;
    const char* en;   // nullptr : le meme
    Categorie categorie;
};
using C = Categorie;
inline constexpr FicheVehicule kVehicules[] = {
    // --- Sport
    {0x4892BE1F9E76DE37ull, "banshee", "Bravado Banshee", nullptr, C::kSport},
    {0x4A107770FE63D53Aull, "buffalo", "Bravado Buffalo (2007)", nullptr, C::kSport},
    {0x006FB8715D528CAEull, "buffalo6", "Bravado Buffalo (2019)", nullptr, C::kSport},
    {0xAB50F48174204E80ull, "carbonizzare", "Grotti Carbonizzare", nullptr, C::kSport},
    {0xF061C09618DF81F2ull, "comet7", "Pfister Comet S2", nullptr, C::kSport},
    {0xD13C87879EDBAE35ull, "cometretro", "Pfister Comet (1988)", nullptr, C::kSport},
    {0xEAAF21F38026627Dull, "coquette", "Invetero Coquette", nullptr, C::kSport},
    {0x96F79E5E3405B7E9ull, "coquette4", "Invetero Coquette D10", nullptr, C::kSport},
    {0x321B763D05866BADull, "cypher", "Übermacht Cypher", nullptr, C::kSport},
    {0x23C17EE8ED35894Aull, "drafter", "Obey 8F Drafter", nullptr, C::kSport},
    {0xD3A19CECE719C563ull, "elegy", "Annis Elegy (1990)", nullptr, C::kSport},
    {0x4C4015FEB328AF2Cull, "futo", "Karin Futo (1985)", nullptr, C::kSport},
    {0x45F41128D3E3CCE2ull, "growler", "Pfister Growler", nullptr, C::kSport},
    {0xFC18EF4CCE88602Dull, "italirsx", "Grotti Itali RSX", nullptr, C::kSport},
    {0x910B1F8191B0BE04ull, "jugular", "Ocelot Jugular", nullptr, C::kSport},
    {0xE37CF089BDAFE9F0ull, "neon", "Pfister Neon", nullptr, C::kSport},
    {0xD97CB42A0C5CC67Dull, "paragon", "Ascot Paragon", nullptr, C::kSport},
    {0xF213540D1A44A7F7ull, "penumbra", "Maibatsu Penumbra", nullptr, C::kSport},
    {0xAB82B7E169E2278Eull, "penumbraff", "Maibatsu Penumbra FF (1997)", nullptr, C::kSport},
    {0xF2126B1FE8E6E83Cull, "raiden", "Coil Raiden", nullptr, C::kSport},
    {0x503D4B6178ED53FFull, "schafter3", "Benefactor Schafter V12", nullptr, C::kSport},
    {0x4956E53AFB9AE09Aull, "sentinelclassic2", "Übermacht Sentinel (1985)", nullptr, C::kSport},
    {0x370BE17E0B6B7ED5ull, "sugoi", "Dinka Sugoi", nullptr, C::kSport},
    {0x17E47FD641C94862ull, "sultan", "Emperor Sultan", nullptr, C::kSport},
    {0x973E6181F0D879DDull, "tailgater2", "Obey Tailgater S", nullptr, C::kSport},
    {0xCAD62DB35E82D608ull, "vectre", "Emperor Vectre", nullptr, C::kSport},
    {0xFD47A5EC186F2E11ull, "vstr", "Albany V-STR", nullptr, C::kSport},
    // --- Super
    {0x9132B1FA6B156C7Cull, "emerus", "Progen Emerus", nullptr, C::kSuper},
    {0x53A3F4AE497E0C3Bull, "furia", "Piccia Furia", nullptr, C::kSuper},
    {0xC5DFEB180225A12Aull, "tempesta", "Pegassi Tempesta", nullptr, C::kSuper},
    {0x98616824B640027Aull, "thrax", "Truffade Thrax", nullptr, C::kSuper},
    {0xB6D4DCD1E5ACCBE0ull, "vitello", "Pegassi Vitello", nullptr, C::kSuper},
    {0xE2DB600C92AC9F01ull, "zorrusso", "Granforma Zorrusso", nullptr, C::kSuper},
    // --- Ancien
    {0x5E9E7A5F19DC7A1Aull, "buccaneer", "Albany Buccaneer (1965)", nullptr, C::kAncien},
    {0xA7F6AF9F0637077Cull, "cheetah2", "Grotti Cheetah (1995)", nullptr, C::kAncien},
    {0x6B51DDE796318472ull, "chino", "Dundreary Chino (1965)", nullptr, C::kAncien},
    {0xD71B36A1BD18A62Cull, "coquette2", "Invetero Coquette (1964)", nullptr, C::kAncien},
    {0xE0E74980BEB45423ull, "devanity", "Albany Devanity (1959)", nullptr, C::kAncien},
    {0xA6476A758597B199ull, "deviant", "Schyster Deviant (1972)", nullptr, C::kAncien},
    {0x01A1AE9AB2380F78ull, "dominator", "Vapid Dominator", nullptr, C::kAncien},
    {0xC9B18CF6B7CCF553ull, "dominator7", "Vapid Dominator ASP", nullptr, C::kAncien},
    {0x72D7BF7ED381CA0Cull, "dominator9", "Vapid Dominator GT", nullptr, C::kAncien},
    {0x5C47104599AA0B25ull, "dominatorclassic", "Vapid Dominator (1965)", nullptr, C::kAncien},
    {0x65A46D35B8A9CFADull, "ganado", "Vapid Ganado (1970)", nullptr, C::kAncien},
    {0x1E4C5B339626C217ull, "gauntlet4", "Bravado Gauntlet 4", nullptr, C::kAncien},
    {0x89A0FB6C8537830Eull, "gauntlet5", "Bravado Gauntlet Custom (1969)", nullptr, C::kAncien},
    {0xD15B07BA93B816BDull, "hermes", "Albany Hermes (1950)", nullptr, C::kAncien},
    {0x2F81C06CC0A606B0ull, "hustler", "Vapid Hustler (1932)", nullptr, C::kAncien},
    {0x263BED25BE0A4AFAull, "impaler6", "Declasse Impaler (1980)", nullptr, C::kAncien},
    {0x541613F9417C82BAull, "infernus2", "Pegassi Infernus (1996)", nullptr, C::kAncien},
    {0x7BC49229355A3150ull, "mambagt", "Declasse Mamba GT (1964)", nullptr, C::kAncien},
    {0x3FF96578A9E94CCEull, "manana", "Albany Manana (1977)", nullptr, C::kAncien},
    {0xB0BE6E84D970FC62ull, "parkland", "Declasse Parkland (1971)", nullptr, C::kAncien},
    {0x7D409A35DAD5745Bull, "phoenix", "Imponte Phoenix (1977)", nullptr, C::kAncien},
    {0x0BF60E4074345147ull, "picador", "Cheval Picador", nullptr, C::kAncien},
    {0xFD7543F31248CA3Aull, "ruiner", "Imponte Ruiner (1982)", nullptr, C::kAncien},
    {0xC5101D817A676095ull, "slamvan", "Vapid Slamvan", nullptr, C::kAncien},
    {0x48AE8B3AD2BCF538ull, "stallion", "Classique Stallion (1968)", nullptr, C::kAncien},
    {0xE5735C4129014981ull, "stanier55", "Vapid Stanier (1955)", nullptr, C::kAncien},
    {0x4491DD0C59FF2889ull, "sungrazer", "Sirius Sungrazer (1961)", nullptr, C::kAncien},
    {0x72439F02BA1A9AC3ull, "transgressor", "Transgressor (1967)", nullptr, C::kAncien},
    {0x3D45E1E69EC09232ull, "tulip", "Declasse Tulip (1972)", nullptr, C::kAncien},
    {0x606B327520962239ull, "tulip2", "Declasse Tulip M-100 (1978)", nullptr, C::kAncien},
    {0x4D2A4F546914F0A4ull, "vamos", "Declasse Vamos (1974)", nullptr, C::kAncien},
    {0x30034415462A23E1ull, "vigero3", "Declasse Vigero ZX Convertible", nullptr, C::kAncien},
    // --- Berline
    {0x6CA96923A869BA29ull, "arcturus", "Dundreary Arcturus (1993)", nullptr, C::kBerline},
    {0x3E06C57806FDECD2ull, "asterope2", "Karin Asterope GZ", nullptr, C::kBerline},
    {0x08B52B6B0C6D8F2Cull, "chavosxs", "Dinka Chavos XS", nullptr, C::kBerline},
    {0x8DB3B5E206EACA67ull, "emperor", "Albany Emperor (1985)", nullptr, C::kBerline},
    {0x096412BE222F408Bull, "feroci", "Karin Feroci (1998)", nullptr, C::kBerline},
    {0xA8F68CE7E46E0D83ull, "impaler5", "Declasse Impaler SZ (1995)", nullptr, C::kBerline},
    {0xF859BABFBA9680C7ull, "intruder", "Karin Intruder", nullptr, C::kBerline},
    {0xD955DFF62D34D472ull, "meritlx", "Declasse Impaler (2020)", nullptr, C::kBerline},
    {0x3907B800D6180FB1ull, "pmp700", "Schyster PMP 700", nullptr, C::kBerline},
    {0x334A71C4C0F2E29Eull, "primo", "Albany Primo", nullptr, C::kBerline},
    {0xFC18BB001EEEAB2Full, "schafters", "Benefactor Schafter S", nullptr, C::kBerline},
    {0x72373068D9E0599Eull, "stanier", "Vapid Stanier (1998)", nullptr, C::kBerline},
    {0xBF0A70C52349C98Full, "stanierg2", "Vapid Stanier G2", nullptr, C::kBerline},
    {0xB30F87FE30CA5AC0ull, "willard", "Willard", nullptr, C::kBerline},
    // --- Compacte
    {0x2C2AED8CDC208C27ull, "blista2", "Dinka Blista (1985)", nullptr, C::kCompacte},
    // --- Coupe
    {0xD8AD81C94214C243ull, "fr36", "Fathom FR36", nullptr, C::kCoupe},
    {0xE35F4C932B2E9C3Full, "windsor2", "Enus Windsor 2", nullptr, C::kCoupe},
    {0x460AE9E4BC7992D1ull, "zion2", "Übermacht Zion 2", nullptr, C::kCoupe},
    // --- Suv
    {0x96CED66C211414EDull, "aleutian", "Vapid Aleutian", nullptr, C::kSuv},
    {0xF6A2671DB763F034ull, "allander", "Karin Allander", nullptr, C::kSuv},
    {0x233129AD7F008CCFull, "astron", "Pfister Astron", nullptr, C::kSuv},
    {0xAC66DA55BED1EB5Full, "baller2", "Gallivanter Baller", nullptr, C::kSuv},
    {0x40992EE4E6B8203Dull, "baller8", "Gallivanter Baller ST-D", nullptr, C::kSuv},
    {0xE10EC77986103679ull, "cavalcade3", "Albany Cavalcade XL", nullptr, C::kSuv},
    {0x109C27150483CB0Full, "dorado", "Bravado Dorado", nullptr, C::kSuv},
    {0x2E0B7176D1978A5Cull, "dubsta", "Benefactor Dubsta", nullptr, C::kSuv},
    {0x1226EFAFEE3CCE80ull, "granger", "Declasse Granger", nullptr, C::kSuv},
    {0xEAA63C6E490A96D5ull, "granger3600lx", "Declasse Granger 3600LX", nullptr, C::kSuv},
    {0x879E06ECBD2569E2ull, "gresleyxt", "Bravado Gresley XT", nullptr, C::kSuv},
    {0xDFEDAFE6AF0544CAull, "jubilee", "Enus Jubilee", nullptr, C::kSuv},
    {0x0969E976D376E60Bull, "landstalker2", "Dundreary Landstalker XL", nullptr, C::kSuv},
    {0xAB8A9425D879B1C4ull, "montagne", "Vapid Montagne", nullptr, C::kSuv},
    {0xA50F1E0137DD851Full, "montagnexl", "Vapid Montagne XL", nullptr, C::kSuv},
    {0x98DF87F7F6F8963Dull, "reblagts", "Übermacht Rebla GTS", nullptr, C::kSuv},
    {0xA01897A6CC17886Aull, "toros", "Pegassi Toros", nullptr, C::kSuv},
    {0xBCAF15C845737BDDull, "vivanite", "Karin Vivanite", nullptr, C::kSuv},
    {0x4BAA0F622BBAB2ADull, "xls", "Benefactor XLS", nullptr, C::kSuv},
    // --- ToutTerrain
    {0xAE4C6DB4025AB2FEull, "bandito", "BF Bandito (1977)", nullptr, C::kToutTerrain},
    {0xE1548070616D0EAAull, "bfinjection4", "Injection (1973)", nullptr, C::kToutTerrain},
    {0x81BDC927EE9C8D03ull, "bison", "Bravado Bison", nullptr, C::kToutTerrain},
    {0x090032E09079F6FEull, "bison1800", "Bravado Bison 1800", nullptr, C::kToutTerrain},
    {0x8F3AF4A6D6096AE5ull, "bison3800", "Bravado Bison 3800", nullptr, C::kToutTerrain},
    {0x6034E585C058FD02ull, "bison4", "Bravado Bison 4", nullptr, C::kToutTerrain},
    {0x9F29DF31FB88898Full, "bison900", "Bravado Bison 900 (1995)", nullptr, C::kToutTerrain},
    {0xFDA9BEA1D416F987ull, "blast", "Mer-Can Blast", nullptr, C::kToutTerrain},
    {0xF72D33977C9E3BBBull, "blazer4", "Nagasaki Street Blazer", nullptr, C::kToutTerrain},
    {0x5003005B5D442414ull, "bobcatxl", "Declasse Bobcat XL (1984)", nullptr, C::kToutTerrain},
    {0x72FF33CB56CBAFCBull, "caracara4x4", "Vapid Caracara 4x4", nullptr, C::kToutTerrain},
    {0xDEAC79748CD8CB2Cull, "contender", "Vapid Contender", nullptr, C::kToutTerrain},
    {0xAEBBE86DFF3FAC68ull, "crawler", "Canis Crawler (1982)", nullptr, C::kToutTerrain},
    {0xB9B9435DF4F32CE5ull, "declasse500", "Declasse Bobcat 500 (1955)", nullptr, C::kToutTerrain},
    {0x10B562DEC1E138AAull, "dominatorbuggy", "Dominator Buggy (1967)", nullptr, C::kToutTerrain},
    {0xA3BA78A119B73731ull, "guardiantx2", "Vapid Guardian TX2", nullptr, C::kToutTerrain},
    {0xFDF0D712CD97F52Cull, "hellion", "Annis Hellion (1995)", nullptr, C::kToutTerrain},
    {0x42DC813EB4C33611ull, "kamacho", "Canis Kamacho", nullptr, C::kToutTerrain},
    {0x218ED6596DF2B209ull, "marshall", "Cheval Marshall", nullptr, C::kToutTerrain},
    {0xBFB1B6CF400D352Aull, "mesa", "Canis Mesa", nullptr, C::kToutTerrain},
    {0xF8725D4D916C3935ull, "montagnepu", "Vapid Montagne Pickup", nullptr, C::kToutTerrain},
    {0x047F7E807B407545ull, "outlaw", "Mer-Can Outlaw", nullptr, C::kToutTerrain},
    {0x4F973E5E23201EB3ull, "patriot3", "Mammoth Patriot (1992)", nullptr, C::kToutTerrain},
    {0xFDC2384703533C75ull, "rancher", "Declasse Rancher (1986)", nullptr, C::kToutTerrain},
    {0xE6D023B848F1A02Cull, "rebel", "Karin Rebel (1984)", nullptr, C::kToutTerrain},
    {0x1798B68C10F9C5D6ull, "riata", "Vapid Riata", nullptr, C::kToutTerrain},
    {0xFD9FB6022CD2E727ull, "riataclassic", "Vapid Riata (1970)", nullptr, C::kToutTerrain},
    {0x5414B212485DF7C9ull, "sandking_4dr", "Vapid Sandking XL", nullptr, C::kToutTerrain},
    {0x0BC314DB3E5FF14Full, "sandkingxt", "Vapid Sandking XT", nullptr, C::kToutTerrain},
    {0x4B82320CC5293143ull, "verus", "Dinka Verus", nullptr, C::kToutTerrain},
    {0xB74B3DC9EF39491Eull, "walton", "Declasse Walton (1981)", nullptr, C::kToutTerrain},
    {0x3A3B70BC9FAEDEE9ull, "yosemite", "Declasse Yosemite (1967)", nullptr, C::kToutTerrain},
    {0x896C98E9E590C2EBull, "yosemite1500", "Declasse Yosemite 1500", nullptr, C::kToutTerrain},
    // --- Utilitaire
    {0xF5CCDB992CA0BFD0ull, "airtug", "Tracteur à bagages HVY", "HVY baggage tug", C::kUtilitaire},
    {0xEFBDE46D13A6E565ull, "boxville", "Brute Boxville", nullptr, C::kUtilitaire},
    {0x6D2E53BDC0867BE1ull, "burrito", "Declasse Burrito", nullptr, C::kUtilitaire},
    {0x7859CDC26928CE2Dull, "caddy", "Maibatsu Caddy", nullptr, C::kUtilitaire},
    {0xB961DE72C18EDF77ull, "caddy2", "Maibatsu Caddy (1982)", nullptr, C::kUtilitaire},
    {0xB59FFDA014CF5C1Aull, "golfcarthotrod", "Voiturette de golf Vapid Golfer (1932)", "Vapid Golfer golf cart (1932)", C::kUtilitaire},
    {0x21D5061307A28EDCull, "journey", "Osprey Journey (1978)", nullptr, C::kUtilitaire},
    {0xAFB9906D03F76A66ull, "minivan", "Bravado Sojourn", nullptr, C::kUtilitaire},
    {0x61E7A0A5901B7F5Cull, "ripley", "Brute Ripley", nullptr, C::kUtilitaire},
    {0xF1F7FF01F23FE089ull, "rumpo", "Vapid Rumpo", nullptr, C::kUtilitaire},
    {0x72B512241F9BB986ull, "shifter", "Vapid Shifter", nullptr, C::kUtilitaire},
    {0xFBE64412FD712CE6ull, "speedo", "Vapid Speedo", nullptr, C::kUtilitaire},
    {0xCECE28CC3ED61D3Eull, "spritz", "Benefactor Spritz", nullptr, C::kUtilitaire},
    {0x17CBD2686317A450ull, "taco", "Camion à tacos Brute", "Brute taco van", C::kUtilitaire},
    {0x3F0D910B190DB6FCull, "towtruck", "Dépanneuse Interstate Yankee (1980)", "Interstate Yankee tow truck (1980)", C::kUtilitaire},
    {0x9694FFEC76339500ull, "youga2", "Bravado Youga (1974)", nullptr, C::kUtilitaire},
    {0x96E180FBD7265F71ull, "yougaxl", "Bravado Youga XL (1979)", nullptr, C::kUtilitaire},
    // --- Camion
    {0x36D5B35F2DB4DECFull, "airmule", "Airmule", nullptr, C::kCamion},
    {0xB1AABBE379E6C06Bull, "benson", "Vapid Benson", nullptr, C::kCamion},
    {0xDDEF8843112B2F92ull, "biff", "HVY Biff", nullptr, C::kCamion},
    {0xA2D98D0BFF75BABBull, "hauler", "Cartright Hauler", nullptr, C::kCamion},
    {0x449A8943A9DA8B26ull, "mb210", "JoBuilt MB2-10", nullptr, C::kCamion},
    {0x2E5F37F8732E594Full, "mule", "Maibatsu Mule", nullptr, C::kCamion},
    {0xD9DFB2A33DCC6CD0ull, "packer", "MTL Packer", nullptr, C::kCamion},
    {0xEFA16C1FC306C197ull, "phantom3", "JoBuilt Phantom 3", nullptr, C::kCamion},
    {0xBD6121AD56729DC4ull, "stockade", "Interstate Stockade (1999)", nullptr, C::kCamion},
    // --- Moto
    {0x94A0AD092C470C9Dull, "avarus", "LCC Avarus", nullptr, C::kMoto},
    {0x736D06980A834213ull, "carbonrs", "Nagasaki Carbon RS", nullptr, C::kMoto},
    {0x0664E3ECEF2012C2ull, "cliffhanger", "Western Cliffhanger (1972)", nullptr, C::kMoto},
    {0xBBE573F0B7DA49A8ull, "double", "Dinka Double-T", nullptr, C::kMoto},
    {0xC63881012176A9D4ull, "enduro", "Dinka Enduro (1972)", nullptr, C::kMoto},
    {0x87B6C9B709DD0B2Full, "esskey", "Principe Esskey", nullptr, C::kMoto},
    {0xC7F646CD87F9A2F4ull, "fcr", "Übermacht FCR 1000", nullptr, C::kMoto},
    {0x3E6C5CF47EB6609Dull, "lectro", "Principe Lectro", nullptr, C::kMoto},
    {0x502184DCCEADEC47ull, "manchez", "Maibatsu Manchez", nullptr, C::kMoto},
    {0xA31EFFE428B7274Cull, "nightblade2", "Western Nightblade", nullptr, C::kMoto},
    {0x5CC62112F58B4E42ull, "ragno", "Taci Ragno", nullptr, C::kMoto},
    {0x10D323D555AC74DBull, "sanchez", "Maibatsu Sanchez", nullptr, C::kMoto},
    {0x074C429DDE950BC5ull, "sfb1000", "Nagasaki SFB 1000", nullptr, C::kMoto},
    {0x9E726DFFC8D22DECull, "sovereign107", "Western Sovereign 107", nullptr, C::kMoto},
    {0xABC6A0AF403D7B74ull, "zombieb", "Western Zombie Bobber", nullptr, C::kMoto},
    // --- Velo
    {0x70D54E4D43616BCBull, "bmx", "Tuff BMX", nullptr, C::kVelo},
    {0xC90B5928E300DA7Full, "cruiser", "Walter Cruiser", nullptr, C::kVelo},
    {0x475005FA83394E3Eull, "crusher", "Walter Crusher", nullptr, C::kVelo},
    {0x80E3E11FE143AFD4ull, "erode", "Del Perro Erode", nullptr, C::kVelo},
    {0x51FE21298AB08763ull, "lombike", "Walter Lombike", nullptr, C::kVelo},
    {0xB8A9409BD69C586Cull, "scorcher", "Del Perro Scorcher", nullptr, C::kVelo},
    {0xC6886898E7AAE4AFull, "tribike", "Endurex Aerobike", nullptr, C::kVelo},
    // --- Bateau
    {0xA10BB1F7EDA7D841ull, "216cstreamer", "Streamer 216-C", nullptr, C::kBateau},
    {0x10880FEC5B245C35ull, "airgator", "Hydroglisseur Airgator 09", "Airgator airboat 09", C::kBateau},
    {0x56A1339AB42CC155ull, "azure", "Seashark Azure", nullptr, C::kBateau},
    {0xC82C4ABAAC7897A2ull, "bombora", "Bombora S23 CCS", nullptr, C::kBateau},
    {0x7929BE798B1D0469ull, "calder", "Calder", nullptr, C::kBateau},
    {0xEB823EA1DAEE0460ull, "cretacean", "Rugger Cretacean", nullptr, C::kBateau},
    {0x253F459366E7DC59ull, "dibnah", "Calder Dibnah", nullptr, C::kBateau},
    {0xCA0D7CD291657C2Aull, "dinghy", "Dingus Como", nullptr, C::kBateau},
    {0x14B868D41CBF2B96ull, "fortune", "Rugger Fortune", nullptr, C::kBateau},
    {0x743D62FABE07D567ull, "hemming", "Rugger Hemming", nullptr, C::kBateau},
    {0x3B2B126772B99471ull, "inflatableflamingo", "Flamant rose gonflable", "Inflatable flamingo", C::kBateau},
    {0xB65A13C589DAA389ull, "inflatabletowring", "Bouée gonflable", "Inflatable tow ring", C::kBateau},
    {0x590417B30B283C70ull, "kayak", "Kayak Crest", "Crest kayak", C::kBateau},
    {0x4788466D317AC90Cull, "lurepredator", "Lure Predator L35P", nullptr, C::kBateau},
    {0xBACEFD457E065833ull, "marquis", "Calder Marquis", nullptr, C::kBateau},
    {0x786497C08FD081F8ull, "pontoon", "Bateau ponton Hulls", "Hulls pontoon boat", C::kBateau},
    {0x9B5FFA9D722EF2D7ull, "rhode", "Rugger Rhode", nullptr, C::kBateau},
    {0x00408EADCA42BEF4ull, "seacab", "Hulls Seacab", nullptr, C::kBateau},
    {0x1D607A69053F1E1Dull, "seaenchantress", "Sea Enchantress", nullptr, C::kBateau},
    {0x22E9AE3CD4DC5EFFull, "seashark", "Seashark", nullptr, C::kBateau},
    {0x5C11A6E01395A464ull, "sedna", "Seashark Sedna", nullptr, C::kBateau},
    {0x59428F74A4FF74E6ull, "shasa", "Calder Shasa", nullptr, C::kBateau},
    {0xAF87F68524660D3Cull, "skivvy", "Lure Predator L20S", nullptr, C::kBateau},
    {0xEED924E131E0F119ull, "speeder700gt", "Speeder 700 GT", nullptr, C::kBateau},
    {0x1894B0C683E7E218ull, "squalo", "Shitzu Squalo", nullptr, C::kBateau},
    {0xFA7E8F53297907DCull, "tao", "Nagasaki Tao", nullptr, C::kBateau},
    {0x132AA45AE110FEDBull, "torlan", "Ambergris Torlan", nullptr, C::kBateau},
    {0x13BE53D008CE965Full, "yakuruna", "Calder Yakuruna", nullptr, C::kBateau},
    // --- Avion
    {0xAFBE251620DAF34Dull, "dodo", "Mammoth Dodo", nullptr, C::kAvion},
    {0xA44599A225B944EEull, "duster", "Bottcher Duster", nullptr, C::kAvion},
    {0x01707A893E970344ull, "duster2", "Lapwing 300-H", nullptr, C::kAvion},
    {0x719E595BD68E4625ull, "jet", "Bottcher 020", nullptr, C::kAvion},
    {0xC4B9356855245200ull, "jet2", "Bottcher 015A", nullptr, C::kAvion},
    {0x6C0088BE0B1440A1ull, "lazer", "Hauners P-996 LAZER", nullptr, C::kAvion},
    {0xF9C61F0E90752BEDull, "mallard", "Lapwing Mallard", nullptr, C::kAvion},
    {0x67A1CBFE0ADDFD54ull, "mammatus", "Lapwing Mammatus", nullptr, C::kAvion},
    {0xE083106878133705ull, "nimbus", "Buckingham Nimbus", nullptr, C::kAvion},
    {0xA12D0ADFB58E0BC1ull, "shamal", "Buckingham Shamal", nullptr, C::kAvion},
    // --- Helico
    {0x964E35F77D2E6F77ull, "buzzard", "Bottcher Buzzard", nullptr, C::kHelico},
    {0x27169B29EB40B641ull, "cargobob", "Hauners Cargobob", nullptr, C::kHelico},
    {0x7261F9EAA39B720Eull, "maverick", "Buckingham Maverick", nullptr, C::kHelico},
    {0xA71A14DE62ABC578ull, "seasparrow", "Nagasaki Sea Sparrow", nullptr, C::kHelico},
    {0x1B71D2901009EB57ull, "supervolito", "SuperVolito", nullptr, C::kHelico},
    {0x82DB2B6C2C21A79Aull, "swift", "Buckingham Swift", nullptr, C::kHelico},
    {0x8BE72B3190F3264Eull, "valkyrie", "Buckingham Valkyrie", nullptr, C::kHelico},
    {0xD1AC77F0E14DBC67ull, "volatus", "Buckingham Volatus", nullptr, C::kHelico},
    // --- Police
    {0x3B0670BEA7102573ull, "ambulance", "Ambulance Declasse", "Declasse ambulance", C::kPolice},
    {0x4987C27AFC041E6Dull, "ambulance2", "Ambulance 2", nullptr, C::kPolice},
    {0x12AD0BECCB5DE87Cull, "coastguard", "Dingus Garda, garde-côtes", "Dingus Garda, coast guard", C::kPolice},
    {0x9F174535F0776A5Bull, "firetruk2", "Camion de pompiers MTL", "MTL fire truck", C::kPolice},
    {0x58FC7079F9A30ABAull, "polmav", "Hélicoptère de police", "Police helicopter", C::kPolice},
    {0x0BB9FDEFC4BDE3DBull, "riot", "Fourgon anti-émeute Brute", "Brute police riot van", C::kPolice},
    // --- Militaire
    {0x3E44C05A19E2EBBDull, "apc", "Hauners APC", nullptr, C::kMilitaire},
    {0x813B4B530E463889ull, "brigade", "Hauners Brigade", nullptr, C::kMilitaire},
    {0x833F7939ECB6A4E3ull, "rhino", "Char Hauners Rhino", "Hauners Rhino tank", C::kMilitaire},
    {0x4F0A932DE35A0E73ull, "ridgway", "Hauners Ridgway", nullptr, C::kMilitaire},
    // --- Chantier
    {0xDB4399E43A1C19DEull, "bulldozer", "Bulldozer HVY", "HVY bulldozer", C::kChantier},
    {0xF93024C990FA5BEEull, "crane", "Grue MTL CR5013", "MTL CR5013 crane", C::kChantier},
    {0xC5D7B9CD1CA9D5DEull, "digger", "Pelleteuse B3000", "B3000 excavator", C::kChantier},
    {0x14A504B2366C4081ull, "dump", "Camion-benne géant", "Dump truck", C::kChantier},
    {0x1E24E10BAA8F013Aull, "forklift", "Chariot élévateur Lifta", "Lifta forklift", C::kChantier},
    {0xEF09B242B682B9A9ull, "furrowtc2350", "Tracteur Furrow TC 2350", "Furrow TC 2350 tractor", C::kChantier},
    {0xF3482F1C2BBA4F6Full, "muckspreader", "Épandeur à fumier", "Muck spreader", C::kChantier},
    {0xA8E5B3B75595F855ull, "rubble", "JoBuilt Rubble", nullptr, C::kChantier},
    {0x87B4C6DC5B0F23AEull, "sprayer", "Pulvérisateur", "Sprayer", C::kChantier},
    {0x93081C85322F5E40ull, "spreader", "Épandeur", "Spreader", C::kChantier},
    {0xE335F1738A073FEBull, "telehandler", "Chariot télescopique TH42", "TH42 telehandler", C::kChantier},
    {0x81641535832FBD74ull, "tiptruck", "Camion-benne", "Tipper truck", C::kChantier},
    {0x384976E3228FB145ull, "tractor2", "Tracteur Jack Sheepe Fieldmaster (1999)", "Jack Sheepe Fieldmaster tractor (1999)", C::kChantier},
    // --- Bus
    {0xEEBAE6AD3830E800ull, "airbus", "Bus d'aéroport", "Airport bus", C::kBus},
    {0x684A6B97B6B0AC27ull, "bus2", "Bus 2", nullptr, C::kBus},
    {0x04183F18C5BB63B7ull, "bus2_dmg", "Bus 2 (abîmé)", "Bus 2 (damaged)", C::kBus},
    {0x8B94586263CA99C1ull, "bus2_frag", "Bus 2 (épave)", "Bus 2 (wreck)", C::kBus},
    {0x49BCB0CD2D5CEE43ull, "coach", "Autocar", "Coach", C::kBus},
    {0x8FDCF2BD589C7CA0ull, "rentalbus", "Navette de location Brute", "Brute rental bus", C::kBus},
    {0xC38702A78B32861Bull, "shuttle", "Navette", "Shuttle", C::kBus},
    // --- Remorque
    {0x36A5593334CF0B3Aull, "baletrailer", "Remorque à foin", "Bale trailer", C::kRemorque},
    {0x1D8B67FC5923E749ull, "freighttrailer", "Remorque de fret", "Freight trailer", C::kRemorque},
    {0xE629C6719A92536Full, "graintrailer", "Remorque à grain", "Grain trailer", C::kRemorque},
    {0x2E6077A8514A5F6Cull, "quadtrailer", "Remorque à quad", "Quad trailer", C::kRemorque},
    {0x812159B63354BDF5ull, "traileradvert", "Remorque publicitaire", "Advert trailer", C::kRemorque},
    {0x95419D130DB9CFC8ull, "trailerbaggage1", "Chariot à bagages 1", "Baggage trailer 1", C::kRemorque},
    {0x5206C866C9A12887ull, "trailerbaggage2", "Chariot à bagages 2", "Baggage trailer 2", C::kRemorque},
    {0xC6046E50D9AAB079ull, "trailerboats1", "Remorque à bateau 1", "Boat trailer 1", C::kRemorque},
    {0xB237161F01B3A9ADull, "trailerboats2", "Remorque à bateau 2", "Boat trailer 2", C::kRemorque},
    {0x3D4C96A3B2BD14FEull, "trailerboats3", "Remorque à bateau 3", "Boat trailer 3", C::kRemorque},
    {0x5E5E5958D4AD69D2ull, "trailerboats4", "Remorque à bateau 4", "Boat trailer 4", C::kRemorque},
    {0xE9C20F736C4ECA84ull, "trailerboats5", "Remorque à bateau 5", "Boat trailer 5", C::kRemorque},
    {0x8AB3B730A31FA764ull, "trailerbox", "Remorque fermée", "Box trailer", C::kRemorque},
    {0x1AE7FB9402B19C09ull, "trailercar", "Remorque à voiture", "Car trailer", C::kRemorque},
    {0xC7D11853C8F8DDBDull, "trailerfood", "Remorque de restauration", "Food trailer", C::kRemorque},
    {0x4B07DB8965F39AB4ull, "trailerfuel", "Remorque de carburant", "Fuel trailer", C::kRemorque},
    {0x482842F930E9CB85ull, "trailergenerator", "Remorque à groupe électrogène", "Generator trailer", C::kRemorque},
    {0x524EE43F28963650ull, "trailergooseneck", "Remorque col de cygne", "Gooseneck trailer", C::kRemorque},
    {0xDB8CB92A4CBA3353ull, "trailerjetfuel", "Remorque de kérosène", "Jet fuel trailer", C::kRemorque},
    {0x590D9A862B150F3Bull, "trailerlivestock", "Remorque à bétail", "Livestock trailer", C::kRemorque},
    {0xDDAEB6DEB3F0CBDAull, "trailermotorbike", "Remorque à moto", "Motorbike trailer", C::kRemorque},
    {0xFE29572E616C25ADull, "trailers", "Remorque", "Trailer", C::kRemorque},
    {0x7D26ACDBD3BCB481ull, "trailersmall", "Petite remorque", "Small trailer", C::kRemorque},
    {0xFD51227D82ADB62Full, "trailersmoker", "Remorque barbecue", "Smoker trailer", C::kRemorque},
    {0x8FFF5E427EB5B1CEull, "trailertip", "Remorque benne", "Tipper trailer", C::kRemorque},
    {0x8970C692A0DAE75Cull, "traileruld1", "Remorque de fret aérien 1", "Air cargo trailer 1", C::kRemorque},
    {0x15A062E3FD993486ull, "traileruld2", "Remorque de fret aérien 2", "Air cargo trailer 2", C::kRemorque},
    {0x7B4E1D9F1CB85552ull, "trailerwyman", "Remorque Wyman", "Wyman trailer", C::kRemorque},
    // --- Autre
    {0x81C17FD1616D25F4ull, "akane", "Declasse Akane", nullptr, C::kAutre},
    {0x303FCE14BF767611ull, "alvinov1", "Alvino V1", nullptr, C::kAutre},
    {0xDA58F0E6EFC40711ull, "animus", "Animus", nullptr, C::kAutre},
    {0x64C00B97DCD65192ull, "aphid", "Bravado Aphid", nullptr, C::kAutre},
    {0x0AF5430C4343839Eull, "blade500", "Blade 500", nullptr, C::kAutre},
    {0xF2AE22B4FF884488ull, "bogan", "Bravado Bogan", nullptr, C::kAutre},
    {0xE8C66FF6F335D9C2ull, "clarion", "Clarion", nullptr, C::kAutre},
    {0x785D0AEFE4DFABBBull, "crake", "Decker Crake", nullptr, C::kAutre},
    {0xA63BAA8E11CBBCFFull, "dzy200", "DZY 200", nullptr, C::kAutre},
    {0x82626DC593D0A997ull, "dzy80", "DZY 80", nullptr, C::kAutre},
    {0x8EA8FC103C513F9Aull, "eboost", "Shift-E FAN-E", nullptr, C::kAutre},
    {0xC5BD523449A93C6Full, "flatdeck", "Flatdeck", nullptr, C::kAutre},
    {0x9C1EF98E53D915CFull, "freight", "Train de marchandises", "Freight train", C::kAutre},
    {0x9D6CE81487AAFE39ull, "freightcar", "Wagon de marchandises", "Freight car", C::kAutre},
    {0x64784D26585B4C19ull, "freightgrain", "Wagon à grain", "Grain wagon", C::kAutre},
    {0x1A57DBC37E9F7092ull, "greta", "BF Greta", nullptr, C::kAutre},
    {0xD9B8ECE077B55D68ull, "grouse", "Willard Grouse (1992)", nullptr, C::kAutre},
    {0x585D8E38D55ED8B4ull, "iota", "Maibatsu Iota", nullptr, C::kAutre},
    {0xEBFC100021CE01E2ull, "lasso", "Willard Lasso (1990)", nullptr, C::kAutre},
    {0xE72C86983FEF4C16ull, "lowline", "Vapid Lowline", nullptr, C::kAutre},
    {0xFC6D3606FCE5C4B4ull, "metromule", "Metromule", nullptr, C::kAutre},
    {0x0D9CA116D9C1B64Aull, "metrotrain2", "Métro", "Metro train", C::kAutre},
    {0x3CBD42C50F146E14ull, "mobilityscooter", "Fauteuil électrique Boomazoom", "Boomazoom mobility scooter", C::kAutre},
    {0x071F190F26C024CCull, "moocher", "Willard Moocher (1983)", nullptr, C::kAutre},
    {0x32C29D59D28ACF7Aull, "nepa", "Nepa", nullptr, C::kAutre},
    {0xA4E829B7E368EF47ull, "nimbe", "Nagasaki Nimbe", nullptr, C::kAutre},
    {0x036FE6FD0A3959A0ull, "pulsebike", "Pulsebike", nullptr, C::kAutre},
    {0x2C53994D504CB073ull, "reclaimer", "Vapid Reclaimer", nullptr, C::kAutre},
    {0x272CFEA2B47C0A26ull, "reclaimerclassic", "Vapid Reclaimer Classic", nullptr, C::kAutre},
    {0x2334AD44ED971FF4ull, "schutzen", "Benefactor Schutzen", nullptr, C::kAutre},
    {0x1064EA864C37F874ull, "swamp", "Swamp", nullptr, C::kAutre},
    {0xDDED95FD84DEC483ull, "tankercar", "Wagon-citerne", "Tank car", C::kAutre},
    {0xB93E52D4DD9036FFull, "train", "Train AML 205", "AML 205 train", C::kAutre},
    {0x2B33B0680B745963ull, "traincar2", "Wagon AML C2", "AML C2 train car", C::kAutre},
    {0x2559BA9E0E35B891ull, "trotter", "Willard Trotter (1995)", nullptr, C::kAutre},
    {0x2D3AD15FD56BCBC0ull, "voyager", "Voyager", nullptr, C::kAutre},
    {0x37BBC46694970469ull, "wastelander", "HVY Wastelander", nullptr, C::kAutre},
    {0x7F6580222551992Eull, "wheelchair", "Fauteuil roulant", "Wheelchair", C::kAutre},
    {0x78BDE0055076A5DEull, "woodland", "Schyster Woodland (1985)", nullptr, C::kAutre},
    {0x4D7D198C1208432Dull, "wymankitcar", "Reynolds Kit Car", nullptr, C::kAutre},
};
// Les fonctions sans nom du jeu, reconnues a leur code et a leur place : la classe d'un modele, et de quelle sorte il est (fiche +0x1DC).
inline constexpr const char* kLaClasse = "_0x295D8BE7A3545C70";
inline constexpr const char* kVoiture = "_0x53852E42645E00E9";   // 0
inline constexpr const char* kAvion = "_0x535078529427C5E3";     // 1
inline constexpr const char* kQuad = "_0xEAFCEB0E8164EABF";      // 2
inline constexpr const char* kHelico = "_0x6241EB3F464A92E9";    // 5
inline constexpr const char* kVelo = "_0xD7CA5AE9D45F5198";      // 8
inline constexpr const char* kDeuxRoues = "_0xDEDA33888CCE42E0"; // 7 et 8
inline constexpr const char* kBateau = "IS_THIS_MODEL_A_BOAT";   // 9 a 11

inline const FicheVehicule* FicheDe(ModelKey cle) {
    for (const FicheVehicule& f : kVehicules) if (f.cle == cle) return &f;
    return nullptr;
}
inline const FicheVehicule* FicheDuMot(std::string_view mot) {
    for (const FicheVehicule& f : kVehicules) if (mot == f.mot) return &f;
    return nullptr;
}

// Abime, en morceaux, vu de loin : rien qu'on veuille conduire. « sandking_4dr », lui, est une vraie voiture.
inline bool EstSpecial(std::string_view mot) {
    const std::size_t k = mot.rfind('_');
    if (k == std::string_view::npos) return false;
    std::string_view fin = mot.substr(k + 1);
    while (!fin.empty() && fin.back() >= '0' && fin.back() <= '9') fin.remove_suffix(1);
    for (const char* s : {"dmg", "damaged", "frag", "wreck", "wrecked", "debris", "part", "parts", "chassis", "shell", "lod", "hi", "proxy"}) if (fin == s) return true;
    return false;
}

// Pour ranger par ordre alphabetique : sans majuscules ni accents, et « 900 » avant « 1800 ».
inline std::string PourRanger(std::string_view nom) {
    std::string s;
    for (std::size_t k = 0; k < nom.size(); ++k) {
        const auto c = static_cast<unsigned char>(nom[k]);
        if (c >= '0' && c <= '9') {
            std::size_t n = k;
            while (n < nom.size() && nom[n] >= '0' && nom[n] <= '9') ++n;
            if (n - k < 8) s.append(8 - (n - k), '0');
            s.append(nom.substr(k, n - k));
            k = n - 1;
        } else if (c == 0xC3 && k + 1 < nom.size()) {
            static constexpr char kLettres[] = "aaaaaa?ceeeeiiii?nooooo?ouuuuy??";  // C3 80 a C3 9F, puis les memes en petit
            s += kLettres[static_cast<unsigned char>(nom[++k]) & 0x1F];
        } else s += static_cast<char>(c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c);
    }
    return s;
}

// Ou le menu le range. `classe` : celle du jeu, ou kPasDeClasse ; `sorte` : ce que le jeu dit d'une fiche sans classe, ou kAutre.
// Rend aussi qui a decide : vrai, le jeu.
inline std::pair<Categorie, bool> Ranger(int classe, Categorie sorte, const FicheVehicule* f) {
    const C nous = f ? f->categorie : C::kAutre;
    if (classe < 0 || classe >= static_cast<int>(std::size(kClasses))) return {nous, false};
    if (classe == kClasseVide) return nous == C::kAutre && sorte != C::kAutre ? std::pair{sorte, true} : std::pair{nous, false};
    const C jeu = kClasses[classe].categorie;
    // ce que le jeu met ensemble et que le menu separe
    const bool precise = nous == C::kRemorque || (jeu == C::kUtilitaire && (nous == C::kChantier || nous == C::kBus)) ||
                         (jeu == C::kChantier && nous == C::kCamion) || (jeu == C::kBus && nous == C::kUtilitaire) ||
                         (jeu == C::kAutre && classe != kClasseRail);
    return precise ? std::pair{nous, false} : std::pair{jeu, true};
}

// Tous les vehicules connus du menu, et ceux qu'il montre : une categorie, triee. Il se souvient du dernier choisi dans chacune.
class Parc {
public:
    struct Modele {
        ModelKey cle = 0;
        std::string ligne, mot;  // la ligne du fichier, et le nom qu'elle donne
        const FicheVehicule* fiche = nullptr;
        int numero = 0;          // parmi ceux qui n'ont pas de nom
        bool special = false, parLeJeu = false;
        int classe = kPasDeClasse;
        Categorie sorte = Categorie::kAutre;  // classe zero : ce que le jeu en dit quand meme
        Categorie categorie = Categorie::kAutre;
    };

    void Vider() { *this = Parc{}; }
    // Une ligne du fichier, telle quelle. Faux : ce vehicule y est deja ; un nom ecrit a la main pour lui l'emporte sur le notre.
    bool Ajouter(const std::string& ligne, ModelKey cle) {
        Modele m;
        m.ligne = ligne;
        m.mot = std::string(SansCle(ligne));
        m.fiche = FicheDe(cle);
        if (!m.fiche && !m.mot.empty() && cle <= 0xFFFFFFFFu) m.fiche = FicheDuMot(m.mot);  // son nom seul, sans la cle : on la connait
        m.cle = m.fiche ? m.fiche->cle : cle;
        for (Modele& d : modeles_)
            if (d.cle == m.cle) {
                if (m.mot.empty() || m.mot == d.mot || (m.fiche && m.mot == m.fiche->mot)) return false;
                d.ligne = m.ligne;
                d.mot = m.mot;
                d.numero = 0;
                change_ = true;
                return false;
            }
        if (!m.fiche && m.mot.empty()) m.numero = ++sansNom_;
        m.special = EstSpecial(m.fiche ? std::string_view(m.fiche->mot) : std::string_view(m.mot));
        m.categorie = Ranger(kPasDeClasse, Categorie::kAutre, m.fiche).first;
        modeles_.push_back(std::move(m));
        change_ = true;
        return true;
    }
    const std::vector<Modele>& Tous() const { return modeles_; }

    // Le joueur regarde la page : demander leur classe au jeu, quelques modeles par image. Vrai quand tous ont repondu.
    void Regarder() { regarde_ = true; }
    template <class Existe_>
    bool Avancer(int combien, const Existe_& existe) {
        if (!regarde_ || lus_ >= modeles_.size()) return false;
        for (; combien > 0 && lus_ < modeles_.size(); --combien) Lire(modeles_[lus_++], existe);
        if (lus_ < modeles_.size()) return false;
        JugerLeZero();
        change_ = true;
        return true;
    }

    // Ce que montrent les deux lignes. `categorie` et `modele` : les rangs choisis dans les listes de maintenant. Vrai : les listes ont change.
    bool Suivre(int categorie, int modele, bool speciaux) {
        if (modeles_.empty() && !change_) return false;
        if (modele >= 0 && modele < static_cast<int>(montres_.size())) choisi_[Rang(montree_)] = modeles_[montres_[static_cast<std::size_t>(modele)]].cle;
        const Categorie veut = categorie >= 0 && categorie < static_cast<int>(categories_.size()) ? categories_[static_cast<std::size_t>(categorie)].first : montree_;
        if (!change_ && veut == montree_ && speciaux == speciaux_ && en_ == anglais) return false;
        montree_ = veut;
        speciaux_ = speciaux;
        en_ = anglais;
        change_ = false;
        Refaire();
        return true;
    }
    std::vector<std::string> NomsDesCategories() const {
        std::vector<std::string> l;
        for (const auto& [c, n] : categories_) l.push_back(std::string(Dit(kCategories[Rang(c)].fr, kCategories[Rang(c)].en)) + " (" + std::to_string(n) + ")");
        return l;
    }
    std::vector<std::string> Noms() const {
        std::vector<std::string> l;
        for (const std::size_t k : montres_) l.push_back(Nom(modeles_[k]));
        return l;
    }
    std::vector<std::string> Lignes() const {
        std::vector<std::string> l;
        for (const std::size_t k : montres_) l.push_back(modeles_[k].ligne);
        return l;
    }
    std::vector<ModelKey> Cles() const {
        std::vector<ModelKey> l;
        for (const std::size_t k : montres_) l.push_back(modeles_[k].cle);
        return l;
    }
    int RangCategorie() const {
        for (std::size_t k = 0; k < categories_.size(); ++k) if (categories_[k].first == montree_) return static_cast<int>(k);
        return 0;
    }
    int RangModele() const {
        for (std::size_t k = 0; k < montres_.size(); ++k) if (modeles_[montres_[k]].cle == choisi_[Rang(montree_)]) return static_cast<int>(k);
        return 0;
    }
    const std::vector<std::pair<Categorie, int>>& Categories() const { return categories_; }

    static std::string Nom(const Modele& m) {
        if (m.fiche && (m.mot.empty() || m.mot == m.fiche->mot)) return Dit(m.fiche->fr, m.fiche->en ? m.fiche->en : m.fiche->fr);
        if (!m.mot.empty()) return Joli(m.mot);  // le nom que le joueur lui a donne dans le fichier
        return Dit("Modèle sans nom n° ", "Unnamed model no. ") + std::to_string(m.numero);
    }
    // Combien par le jeu, par notre table, dans « Autres » ; puis chaque classe et ses modeles, pour shvi.log.
    std::vector<std::string> Rapport() const {
        int jeu = 0, table = 0, autres = 0, speciaux = 0;
        std::vector<std::string> l(std::size(kClasses) + 2);
        for (const Modele& m : modeles_) {
            (m.parLeJeu ? jeu : m.categorie != Categorie::kAutre ? table : autres) += 1;
            speciaux += m.special;
            std::string& ou = l[m.classe < 0 || m.classe >= static_cast<int>(std::size(kClasses)) ? 1 : static_cast<std::size_t>(m.classe) + 2];
            ou += (ou.empty() ? "" : " ") + (m.fiche ? std::string(m.fiche->mot) : m.ligne);
        }
        l[0] = "trainer: vehicles: " + std::to_string(modeles_.size()) + " models, " + std::to_string(jeu) + " sorted by the game, " + std::to_string(table) +
               " by our table, " + std::to_string(autres) + " unknown to both, " + std::to_string(speciaux) + " special";
        if (!l[1].empty()) l[1] = "trainer: vehicles: no class: " + l[1];
        for (std::size_t k = 2; k < l.size(); ++k)
            if (!l[k].empty()) l[k] = "trainer: vehicles: class " + std::to_string(k - 2) + " " + kClasses[k - 2].nom + ": " + l[k];
        l.erase(std::remove(l.begin(), l.end(), std::string()), l.end());
        return l;
    }

private:
    static constexpr std::size_t Rang(Categorie c) { return static_cast<std::size_t>(c); }
    template <class Existe_>
    static void Lire(Modele& m, const Existe_& existe) {
        const auto oui = [&](const char* sorte) { return existe(sorte) && ModelQuery(sorte, m.cle); };
        if (!existe(kLaClasse) || !oui("IS_MODEL_A_VEHICLE")) return;  // sans fiche, la classe rendue est zero : ce n'est pas une reponse
        m.classe = static_cast<int>(shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash(kLaClasse), m.cle) & 0x1F);
        if (m.classe == kClasseVide) {
            static constexpr std::pair<const char*, C> kSortes[] = {{kVoiture, C::kCompacte}, {kAvion, C::kAvion}, {kHelico, C::kHelico}, {kBateau, C::kBateau},
                                                                    {kVelo, C::kVelo}, {kDeuxRoues, C::kMoto}, {kQuad, C::kToutTerrain}};
            for (const auto& x : kSortes)
                if (oui(x.first)) { m.sorte = x.second; break; }
        }
        std::tie(m.categorie, m.parLeJeu) = Ranger(m.classe, m.sorte, m.fiche);
    }
    // Zero : une compacte, ou une fiche que personne n'a remplie. Si des voitures que nous savons d'une autre sorte l'ont aussi, il ne dit rien.
    void JugerLeZero() {
        const auto voiture = [](const Modele& m) { return m.classe == kClasseVide && m.sorte == C::kCompacte; };
        const auto ailleurs = std::count_if(modeles_.begin(), modeles_.end(), [&](const Modele& m) {
            return voiture(m) && m.fiche && m.fiche->categorie != C::kCompacte && m.fiche->categorie != C::kAutre;
        });
        if (ailleurs <= 5) return;  // quelques avis differents : le jeu parle bien de compactes
        for (Modele& m : modeles_)
            if (voiture(m) && m.parLeJeu) {
                m.categorie = C::kAutre;
                m.parLeJeu = false;
            }
    }
    void Refaire() {
        std::array<int, std::size(kCategories)> n{};
        for (const Modele& m : modeles_) if (!m.special || speciaux_) ++n[Rang(m.categorie)];
        categories_.clear();
        for (std::size_t k = 0; k < n.size(); ++k) if (n[k]) categories_.emplace_back(static_cast<Categorie>(k), n[k]);
        if (!n[Rang(montree_)] && !categories_.empty()) montree_ = categories_.front().first;
        std::vector<std::pair<std::string, std::size_t>> l;
        for (std::size_t k = 0; k < modeles_.size(); ++k) {
            const Modele& m = modeles_[k];
            if (m.categorie == montree_ && (!m.special || speciaux_)) l.emplace_back((m.numero ? "~" : "") + PourRanger(Nom(m)), k);  // sans nom : a la fin
        }
        std::sort(l.begin(), l.end());
        montres_.clear();
        for (const auto& x : l) montres_.push_back(x.second);
    }

    std::vector<Modele> modeles_;
    std::vector<std::pair<Categorie, int>> categories_;  // celles qui ont quelque chose, et combien
    std::vector<std::size_t> montres_;                   // la categorie montree, triee : des rangs dans modeles_
    std::array<ModelKey, std::size(kCategories)> choisi_{};
    Categorie montree_ = Categorie::kSport;
    std::size_t lus_ = 0;
    int sansNom_ = 0;
    bool regarde_ = false, speciaux_ = false, en_ = false, change_ = false;
};

// Ou poser un vehicule qui a besoin de place.
enum class Milieu { kRoute, kEau, kAir, kPiste };  // un helicoptere se contente de peu, un avion veut une piste
template <class Existe_>
Milieu LeMilieu(ModelKey cle, const Existe_& existe) {
    const auto oui = [&](const char* sorte) { return existe(sorte) && ModelQuery(sorte, cle); };
    if (oui(kBateau)) return Milieu::kEau;
    if (oui(kAvion)) return Milieu::kPiste;
    if (oui(kHelico)) return Milieu::kAir;
    return Milieu::kRoute;
}

// La surface de l'eau au-dessus du fond, a cet endroit. Lu dans 0x4AA9EF0 : une hauteur a virgule (la bibliotheque y met un vecteur), et
// « vrai » seulement quand l'eau y depasse le sol qu'on trouve en descendant de `p`.
inline bool Eau(const Vec3& p, float& z) {
    alignas(16) float h[4] = {};
    if (!A::GET_WATER_HEIGHT_NO_WAVES(p, shvi_p2u(h)) || !std::isfinite(h[0]) || std::fabs(h[0]) > 5000.0f) return false;
    z = h[0];
    return true;
}
// Devant le joueur, de plus en plus loin et de plus en plus de cote : de l'eau, avec de l'eau encore derriere pour ne pas toucher le bord ;
// a defaut, de l'eau. Jamais sur un vehicule deja la (`pris`). Cinquante questions au jeu au plus, une seule fois.
inline bool SurLEau(const Vec3& moi, const Vec3& devant, float distance, const std::vector<Vec3>& pris, Vec3& ou) {
    bool trouve = false;
    for (const float angle : {0.0f, 0.5f, -0.5f, 1.0f, -1.0f})
        for (const float loin : {8.0f, 14.0f, 20.0f, 28.0f, 36.0f}) {
            const float c = std::cos(angle), s = std::sin(angle);
            const Vec3 vers = V(devant.x * c - devant.y * s, devant.x * s + devant.y * c, 0.0f);
            const Vec3 p = Add(moi, V(vers.x * std::max(loin, distance), vers.y * std::max(loin, distance), 3.0f));
            float z = 0, plusLoin = 0;
            if (std::any_of(pris.begin(), pris.end(), [&p](const Vec3& q) { return (p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y) < 100.0f; }) || !Eau(p, z)) continue;
            const bool large = Eau(Add(p, Mul(vers, 6.0f)), plusLoin);
            if (large || !trouve) ou = V(p.x, p.y, z + 0.5f);
            if (large) return true;
            trouve = true;
        }
    return trouve;
}
// Le sol sous ce point ou un peu plus haut que lui (une pente) : le vehicule a un metre au-dessus. Sans reponse : a la hauteur du joueur.
inline Vec3 AuDessusDuSol(const Vec3& p) {
    for (const float monte : {2.0f, 10.0f, 30.0f}) {
        alignas(16) float sol[4] = {}, pente[4] = {};
        if (A::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD(V(p.x, p.y, p.z + monte), shvi_p2u(sol), shvi_p2u(pente)) && std::isfinite(sol[0]) && std::fabs(sol[0]) < 5000.0f)
            return V(p.x, p.y, sol[0] + 1.0f);
    }
    return V(p.x, p.y, p.z + 1.0f);
}

}  // namespace trainer::hnh::vehicules
