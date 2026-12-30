// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : des noms clairs pour la garde-robe du jeu, a la place des numeros (inclus par hnh_look.hpp).
//
// Le jeu ne donne pas de nom aux pieces, mais il les etiquette : style, couleur, motif, teinte, homme ou femme. Chaque valeur est
// l'empreinte d'un mot anglais (missions\donnees-james\mots_trouves.txt) : la table garde donc le mot, pas l'empreinte. On en fait
// « Chino rose », « Sweat ras du cou crème », « Teinte rose 1 », « Coiffure rideau ». Un mot inconnu ne donne pas de nom.
#pragma once
#include "hnh_langue.hpp"

namespace trainer::hnh::garde {

struct Etiquette { std::uint32_t item = 0, type = 0, value = 0; };  // une etiquette d'un element, comme le noyau les rend
using Dites = std::vector<std::pair<std::uint32_t, std::uint32_t>>;  // (type, valeur) d'une seule piece
static_assert(sizeof(Etiquette) == 12);

inline constexpr std::uint32_t kStyle = 0xA9473AB4u, kCouleur = 0xE60617AEu, kMotif = 0x0D59B0CAu, kTeinte = 0xB28C2B3Fu, kQui = 0x3A57A0FCu;
// Les types demandes au noyau pour toute une partie (HNH_LOOK_PART_TAGS).
inline constexpr std::uint32_t kTypes[] = {kStyle, kCouleur, kMotif, kTeinte, kQui};
// Sur le corps porte : le sexe du personnage (Jason 1C2B2213, Lucia 6D155A1B).
inline constexpr std::uint32_t kSexe = 0xFA177698u, kHomme = 0x1C2B2213u, kFemme = 0x6D155A1Bu;

// L'accord de la couleur : masculin, feminin, pluriels ; « Rien » : pas de couleur (une coiffure prend celle de la teinte).
enum class Genre { M, F, MP, FP, Rien };
struct Style { const char* partie; const char* mot; const char* fr; const char* en; Genre genre; };
inline constexpr Style kStyles[] = {
    {"pants", "jeans", "Jean", "Jeans", Genre::M},
    {"pants", "dress", "Pantalon habillé", "Dress trousers", Genre::M},
    {"pants", "leggings", "Legging", "Leggings", Genre::M},
    {"pants", "chinos", "Chino", "Chinos", Genre::M},
    {"pants", "cropped", "Pantalon court", "Cropped trousers", Genre::M},
    {"pants", "work", "Pantalon de travail", "Work trousers", Genre::M},
    {"pants", "tactical", "Pantalon tactique", "Tactical trousers", Genre::M},
    {"shorts", "swim", "Short de bain", "Swim shorts", Genre::M},
    {"shorts", "jeans", "Short en jean", "Denim shorts", Genre::M},
    {"shorts", "sports", "Short de sport", "Sports shorts", Genre::M},
    {"shorts", "chinos", "Short chino", "Chino shorts", Genre::M},
    {"shorts", "casual", "Short", "Shorts", Genre::M},
    {"shorts", "work", "Short de travail", "Work shorts", Genre::M},
    {"shorts", "tactical", "Short tactique", "Tactical shorts", Genre::M},
    {"skirts", "pencil", "Jupe droite", "Pencil skirt", Genre::F},
    {"skirts", "boho", "Jupe longue", "Boho skirt", Genre::F},
    {"shirts", "casual", "Chemise", "Shirt", Genre::F},
    {"shirts", "dress", "Chemise habillée", "Dress shirt", Genre::F},
    {"shirts", "cuban", "Chemise à col cubain", "Cuban shirt", Genre::F},
    {"shirts", "crop", "Chemise courte", "Cropped shirt", Genre::F},
    {"shirts", "blouse", "Blouse", "Blouse", Genre::F},
    {"shirts", "tactical", "Chemise tactique", "Tactical shirt", Genre::F},
    {"shirts", "sports", "Maillot", "Sports shirt", Genre::M},
    {"tshirts", "crewneck", "T-shirt", "T-shirt", Genre::M},
    {"tshirts", "crop", "T-shirt court", "Cropped T-shirt", Genre::M},
    {"tshirts", "polo", "Polo", "Polo shirt", Genre::M},
    {"tshirts", "sports", "T-shirt de sport", "Sports T-shirt", Genre::M},
    {"tshirts", "vneck", "T-shirt col en V", "V-neck T-shirt", Genre::M},
    {"tshirts", "henley", "T-shirt à boutons", "Henley T-shirt", Genre::M},
    {"tshirts", "raglan", "T-shirt raglan", "Raglan T-shirt", Genre::M},
    {"tshirts", "offshoulder", "T-shirt épaule nue", "Off-shoulder T-shirt", Genre::M},
    {"tanktops", "casual", "Débardeur", "Tank top", Genre::M},
    {"tanktops", "cropped", "Débardeur court", "Cropped tank top", Genre::M},
    {"tanktops", "sports", "Débardeur de sport", "Sports tank top", Genre::M},
    {"tanktops", "police", "Débardeur de police", "Police tank top", Genre::M},
    {"sweatshirts", "crewneck", "Sweat ras du cou", "Crewneck sweatshirt", Genre::M},
    {"sweatshirts", "zipneck", "Sweat col zippé", "Zip-neck sweatshirt", Genre::M},
    {"sweatshirts", "vneck", "Sweat col en V", "V-neck sweatshirt", Genre::M},
    {"sweatshirts", "turtleneck", "Sweat col roulé", "Turtleneck sweatshirt", Genre::M},
    {"hoodies", "pullover", "Sweat à capuche", "Hoodie", Genre::M},
    {"hoodies", "zip", "Sweat à capuche zippé", "Zip hoodie", Genre::M},
    {"jackets", "denim", "Veste en jean", "Denim jacket", Genre::F},
    {"jackets", "suit", "Veste de costume", "Suit jacket", Genre::F},
    {"jackets", "blazer", "Blazer", "Blazer", Genre::M},
    {"jackets", "cardigan", "Gilet en laine", "Cardigan", Genre::M},
    {"jackets", "biker", "Blouson de motard", "Biker jacket", Genre::M},
    {"jackets", "baseball", "Blouson de baseball", "Baseball jacket", Genre::M},
    {"jackets", "robe", "Peignoir", "Robe", Genre::M},
    {"jackets", "fur", "Manteau de fourrure", "Fur coat", Genre::M},
    {"gilets", "casual", "Gilet sans manches", "Gilet", Genre::M},
    {"gilets", "tactical", "Gilet tactique", "Tactical vest", Genre::M},
    {"gilets", "biker", "Gilet de motard", "Biker vest", Genre::M},
    {"shoes", "sneakers", "Baskets", "Sneakers", Genre::FP},
    {"shoes", "flipflops", "Tongs", "Flip-flops", Genre::FP},
    {"shoes", "sandals", "Sandales", "Sandals", Genre::FP},
    {"shoes", "canvas", "Baskets en toile", "Canvas shoes", Genre::FP},
    {"shoes", "loafers", "Mocassins", "Loafers", Genre::MP},
    {"shoes", "clogs", "Sabots", "Clogs", Genre::MP},
    {"shoes", "moccasin", "Mocassins souples", "Moccasins", Genre::MP},
    {"shoes", "slippers", "Chaussons", "Slippers", Genre::MP},
    {"shoes", "oxford", "Chaussures de ville", "Oxford shoes", Genre::FP},
    {"shoes", "sports", "Chaussures de sport", "Sports shoes", Genre::FP},
    {"shoes", "tactical", "Chaussures tactiques", "Tactical shoes", Genre::FP},
    {"shoes", "flippers", "Palmes", "Flippers", Genre::FP},
    {"boots", "work", "Bottes de travail", "Work boots", Genre::FP},
    {"boots", "kneehigh", "Bottes hautes", "Knee-high boots", Genre::FP},
    {"boots", "tactical", "Bottes tactiques", "Tactical boots", Genre::FP},
    {"boots", "ankle", "Bottines", "Ankle boots", Genre::FP},
    {"boots", "casual", "Bottes", "Boots", Genre::FP},
    {"boots", "combat", "Bottes de combat", "Combat boots", Genre::FP},
    {"boots", "cowboy", "Bottes de cow-boy", "Cowboy boots", Genre::FP},
    {"boots", "long", "Bottes longues", "Long boots", Genre::FP},
    {"boots", "biker", "Bottes de motard", "Biker boots", Genre::FP},
    {"hats", "capcasual", "Casquette", "Cap", Genre::F},
    {"hats", "bucket", "Bob", "Bucket hat", Genre::M},
    {"hats", "visor", "Visière", "Visor", Genre::F},
    {"hats", "beanie", "Bonnet", "Beanie", Genre::M},
    {"hats", "fedora", "Chapeau fedora", "Fedora", Genre::M},
    {"hats", "cowboy", "Chapeau de cow-boy", "Cowboy hat", Genre::M},
    {"hats", "caparmy", "Casquette militaire", "Army cap", Genre::F},
    {"hats", "uniform", "Casquette d'uniforme", "Uniform cap", Genre::F},
    {"hats", "flatcap", "Casquette plate", "Flat cap", Genre::F},
    {"hats", "tophat", "Haut-de-forme", "Top hat", Genre::M},
    {"hair", "ponytail", "Queue-de-cheval", "Ponytail", Genre::Rien},
    {"hair", "buzzcut", "Cheveux rasés", "Buzz cut", Genre::Rien},
    {"hair", "bun", "Chignon", "Bun", Genre::Rien},
    {"hair", "flow", "Cheveux mi-longs", "Flow", Genre::Rien},
    {"hair", "bob", "Carré", "Bob", Genre::Rien},
    {"hair", "dreadlocks", "Dreadlocks", "Dreadlocks", Genre::Rien},
    {"hair", "quiff", "Coiffure banane", "Quiff", Genre::Rien},
    {"hair", "cornrows", "Tresses collées", "Cornrows", Genre::Rien},
    {"hair", "mullet", "Coupe mulet", "Mullet", Genre::Rien},
    {"hair", "pixie", "Coupe garçonne", "Pixie cut", Genre::Rien},
    {"hair", "afro", "Coupe afro", "Afro", Genre::Rien},
    {"hair", "topknot", "Chignon haut", "Top knot", Genre::Rien},
    {"hair", "caesar", "Coupe César", "Caesar cut", Genre::Rien},
    {"hair", "spiky", "Cheveux en pics", "Spiky hair", Genre::Rien},
    {"hair", "receding", "Front dégarni", "Receding hair", Genre::Rien},
    {"hair", "pompadour", "Coiffure pompadour", "Pompadour", Genre::Rien},
    {"hair", "pigtails", "Couettes", "Pigtails", Genre::Rien},
    {"hair", "crew", "Coupe en brosse", "Crew cut", Genre::Rien},
    {"hair", "mohawk", "Crête", "Mohawk", Genre::Rien},
    {"hair", "hightop", "Coupe haute", "High top", Genre::Rien},
    {"hair", "curtains", "Coiffure rideau", "Curtains haircut", Genre::Rien},
    {"hair", "lob", "Carré long", "Long bob", Genre::Rien},
    {"hair", "boxbraid", "Tresses libres", "Box braids", Genre::Rien},
    {"hair", "halfbun", "Demi-chignon", "Half bun", Genre::Rien},
    {"hair", "fingerwave", "Cheveux crantés", "Finger waves", Genre::Rien},
    {"brows", "flat", "Sourcils droits", "Straight eyebrows", Genre::Rien},
    {"brows", "round", "Sourcils arrondis", "Rounded eyebrows", Genre::Rien},
    {"brows", "angle", "Sourcils en angle", "Angled eyebrows", Genre::Rien},
    {"hair", "combover", "Mèche sur le côté", "Comb-over", Genre::Rien},
    {"hair", "flattop", "Coupe plate", "Flat top", Genre::Rien},
    {"beard", "full", "Barbe pleine", "Full beard", Genre::Rien},
    {"beard", "goatee", "Bouc", "Goatee", Genre::Rien},
    {"beard", "stubble", "Barbe de trois jours", "Stubble", Genre::Rien},
    {"beard", "pencil", "Barbe fine", "Pencil beard", Genre::Rien},
    {"necklaces", "pendant", "Collier à pendentif", "Pendant necklace", Genre::M},
    {"necklaces", "chain", "Chaîne", "Chain", Genre::F},
    {"necklaces", "bead", "Collier de perles", "Bead necklace", Genre::M},
    {"necklaces", "multi", "Plusieurs colliers", "Several necklaces", Genre::MP},
    {"bracelets", "chain", "Bracelet à chaîne", "Chain bracelet", Genre::M},
    {"bracelets", "bangle", "Bracelet jonc", "Bangle", Genre::M},
    {"bracelets", "beaded", "Bracelet de perles", "Beaded bracelet", Genre::M},
    {"bracelets", "diamond", "Bracelet de diamants", "Diamond bracelet", Genre::M},
    {"bracelets", "multi", "Plusieurs bracelets", "Several bracelets", Genre::MP},
    {"watches", "casual", "Montre", "Watch", Genre::F},
    {"watches", "smart", "Montre connectée", "Smartwatch", Genre::F},
    {"watches", "sports", "Montre de sport", "Sports watch", Genre::F},
    {"watches", "dress", "Montre habillée", "Dress watch", Genre::F},
    {"dress", "mini", "Robe courte", "Mini dress", Genre::F},
    {"dress", "jumpsuit", "Combinaison", "Jumpsuit", Genre::F},
    {"dress", "wrap", "Robe portefeuille", "Wrap dress", Genre::F},
    {"gloves", "sports", "Gants de sport", "Sports gloves", Genre::MP},
    {"gloves", "work", "Gants de travail", "Work gloves", Genre::MP},
    {"gloves", "casual", "Gants", "Gloves", Genre::MP},
    {"gloves", "tactical", "Gants tactiques", "Tactical gloves", Genre::MP},
    {"socks", "sports", "Chaussettes de sport", "Sports socks", Genre::FP},
    {"masks", "tactical", "Masque tactique", "Tactical mask", Genre::M},
    {"masks", "respirator", "Masque à gaz", "Respirator", Genre::M},
    {"helmets", "tactical", "Casque tactique", "Tactical helmet", Genre::M},
    {"helmets", "football", "Casque de football", "Football helmet", Genre::M},
};
struct Couleur { const char* mot; const char* fr[4]; const char* en; };  // fr : dans l'ordre de Genre
inline constexpr Couleur kCouleurs[] = {
    {"olive", {"olive", "olive", "olive", "olive"}, "olive"},
    {"black", {"noir", "noire", "noirs", "noires"}, "black"},
    {"blue", {"bleu", "bleue", "bleus", "bleues"}, "blue"},
    {"grey", {"gris", "grise", "gris", "grises"}, "grey"},
    {"yellow", {"jaune", "jaune", "jaunes", "jaunes"}, "yellow"},
    {"khaki", {"kaki", "kaki", "kaki", "kaki"}, "khaki"},
    {"white", {"blanc", "blanche", "blancs", "blanches"}, "white"},
    {"pink", {"rose", "rose", "roses", "roses"}, "pink"},
    {"brown", {"marron", "marron", "marron", "marron"}, "brown"},
    {"navy", {"bleu marine", "bleu marine", "bleu marine", "bleu marine"}, "navy"},
    {"cream", {"crème", "crème", "crème", "crème"}, "cream"},
    {"orange", {"orange", "orange", "orange", "orange"}, "orange"},
    {"green", {"vert", "verte", "verts", "vertes"}, "green"},
    {"red", {"rouge", "rouge", "rouges", "rouges"}, "red"},
    {"purple", {"violet", "violette", "violets", "violettes"}, "purple"},
    {"gold", {"doré", "dorée", "dorés", "dorées"}, "gold"},
    {"silver", {"argenté", "argentée", "argentés", "argentées"}, "silver"},
    {"multi_colored", {"de plusieurs couleurs", "de plusieurs couleurs", "de plusieurs couleurs", "de plusieurs couleurs"}, "multicoloured"},
    {"beige", {"beige", "beige", "beiges", "beiges"}, "beige"},
};
struct Motif { const char* mot; const char* fr; const char* en; };
inline constexpr Motif kMotifs[] = {
    {"branded", "à logo", "with a logo"},
    {"patterned", "à motifs", "patterned"},
    {"striped", "à rayures", "striped"},
    {"graphic", "à dessin", "with a drawing"},
    {"distressed", "effet usé", "distressed"},
};
// Les teintes de cheveux, de sourcils et de barbe : la famille, puis chaque empreinte avec son numero dans la famille. Leur nom entier
// commence par un mot qu'on n'a pas retrouve, d'ou l'empreinte.
struct Famille { const char* mot; const char* fr; const char* en; };
inline constexpr Famille kFamilles[] = {
    {"black_jet", "noire de jais", "black jet"},
    {"black_light", "noire claire", "black light"},
    {"black_natural", "noire naturelle", "black natural"},
    {"blonde_ash", "blonde cendrée", "blonde ash"},
    {"blonde_beige", "blonde beige", "blonde beige"},
    {"blonde_bleach", "blonde décolorée", "blonde bleach"},
    {"blonde_blue", "blonde bleutée", "blonde blue"},
    {"blonde_copper", "blonde cuivrée", "blonde copper"},
    {"blonde_dark", "blonde foncée", "blonde dark"},
    {"blonde_golden", "blonde dorée", "blonde golden"},
    {"blonde_light", "blonde claire", "blonde light"},
    {"blonde_peach", "blonde pêche", "blonde peach"},
    {"blonde_pink", "blonde rosée", "blonde pink"},
    {"blonde_rose", "blonde rose", "blonde rose"},
    {"blue", "bleue", "blue"},
    {"blue_indigo", "indigo", "blue indigo"},
    {"brown_ash", "brune cendrée", "brown ash"},
    {"brown_chestnut", "châtain", "brown chestnut"},
    {"brown_copper", "brune cuivrée", "brown copper"},
    {"brown_dark", "brune foncée", "brown dark"},
    {"brown_golden", "brune dorée", "brown golden"},
    {"brown_light", "brune claire", "brown light"},
    {"brown_medium", "brune", "brown medium"},
    {"gray_black", "gris-noir", "gray black"},
    {"gray_blonde", "gris-blond", "gray blonde"},
    {"gray_brown", "gris-brun", "gray brown"},
    {"gray_dark", "grise foncée", "gray dark"},
    {"gray_light", "grise claire", "gray light"},
    {"gray_medium", "grise", "gray medium"},
    {"gray_red", "gris-roux", "gray red"},
    {"gray_warm", "grise chaude", "gray warm"},
    {"gray_white", "gris-blanc", "gray white"},
    {"green", "verte", "green"},
    {"green_lime", "vert citron", "green lime"},
    {"green_neon", "vert fluo", "green neon"},
    {"grey_warm", "grise tiède", "grey warm"},
    {"lilac", "lilas", "lilac"},
    {"lime", "citron vert", "lime"},
    {"magenta", "magenta", "magenta"},
    {"neon_blue", "bleu fluo", "neon blue"},
    {"neon_magenta", "magenta fluo", "neon magenta"},
    {"neon_orange", "orange fluo", "neon orange"},
    {"neon_red", "rouge fluo", "neon red"},
    {"neon_teal", "turquoise fluo", "neon teal"},
    {"neon_yellow", "jaune fluo", "neon yellow"},
    {"orange", "orange", "orange"},
    {"pastel_blue", "bleu pastel", "pastel blue"},
    {"pink", "rose bonbon", "pink"},
    {"pink_rose", "rose mêlée", "pink rose"},
    {"platinum", "platine", "platinum"},
    {"platinum_rose", "platine rosée", "platinum rose"},
    {"platinum_violet", "platine violette", "platinum violet"},
    {"platinum_warm", "platine chaude", "platinum warm"},
    {"platinum_white", "platine blanche", "platinum white"},
    {"purple", "pourpre", "purple"},
    {"purple_light", "pourpre claire", "purple light"},
    {"red", "rouge", "red"},
    {"red_auburn", "auburn", "red auburn"},
    {"red_brown", "brun-roux", "red brown"},
    {"red_burgundy", "bordeaux", "red burgundy"},
    {"red_dark", "rouge foncée", "red dark"},
    {"red_light", "rouge claire", "red light"},
    {"rose", "rose", "rose"},
    {"violet_dark", "violette foncée", "violet dark"},
    {"violet_light", "violette claire", "violet light"},
    {"white_natural", "blanche naturelle", "white natural"},
    {"yellow", "jaune", "yellow"},
};
struct UneTeinte { std::uint32_t valeur; std::uint8_t famille, numero; };
inline constexpr UneTeinte kTeintes[] = {
    {0x00D1EDF7u, 28, 1}, {0x03CE4D49u, 26, 2}, {0x043C29CEu, 36, 2}, {0x06A0C6B8u, 11, 1}, {0x075A0806u, 50, 1}, {0x080F4654u, 42, 0},
    {0x09864665u, 10, 1}, {0x0AC7196Eu, 40, 0}, {0x0E79BEFFu, 19, 1}, {0x0F8DCBB4u, 0, 1}, {0x110B4422u, 19, 3}, {0x1303E678u, 45, 2},
    {0x1319D006u, 46, 0}, {0x13806077u, 11, 0}, {0x13E7598Bu, 30, 1}, {0x148EB242u, 62, 1}, {0x14B1E119u, 1, 0}, {0x16AF14ADu, 60, 1},
    {0x16DA4B7Au, 3, 1}, {0x172BD05Bu, 19, 0}, {0x19CEAC88u, 56, 3}, {0x1B88F4B0u, 32, 1}, {0x1C21E4B0u, 38, 0}, {0x1C50E9BAu, 14, 0},
    {0x2041E28Fu, 19, 2}, {0x20B86E09u, 0, 0}, {0x21268FEFu, 39, 0}, {0x21B583EBu, 45, 3}, {0x24202C82u, 66, 0}, {0x24517BFBu, 10, 2},
    {0x246A51F9u, 62, 0}, {0x249D6700u, 3, 0}, {0x25D4FD66u, 30, 0}, {0x2861D94Eu, 31, 0}, {0x286F043Au, 10, 4}, {0x28F3BD2Au, 22, 0},
    {0x291C4B23u, 56, 2}, {0x2C191EE4u, 9, 2}, {0x2C63D0ECu, 8, 5}, {0x2CEA4222u, 53, 0}, {0x2E098D2Fu, 14, 1}, {0x2EE36D5Eu, 44, 0},
    {0x2F94D443u, 0, 0}, {0x31018341u, 54, 0}, {0x331D0845u, 19, 5}, {0x334A2AF8u, 22, 1}, {0x3699ADB3u, 45, 0}, {0x387A6D1Du, 58, 0},
    {0x39E6BA7Fu, 9, 1}, {0x39FC490Fu, 8, 1}, {0x3A29262Au, 41, 0}, {0x3A397CFDu, 31, 1}, {0x3C2B2EC3u, 12, 1}, {0x3E9C2E54u, 14, 2},
    {0x3F54FB32u, 2, 0}, {0x3FFEBD9Bu, 32, 3}, {0x4196479Cu, 22, 0}, {0x42803290u, 61, 0}, {0x4326A858u, 19, 4}, {0x432C39B4u, 10, 3},
    {0x44CA4A14u, 45, 1}, {0x46613932u, 38, 1}, {0x46884379u, 12, 0}, {0x48252E0Fu, 3, 2}, {0x4C5CEDD0u, 8, 0}, {0x4F6D6C7Cu, 39, 1},
    {0x4F91E387u, 22, 3}, {0x519FF843u, 43, 0}, {0x52951DE0u, 56, 1}, {0x5347BE28u, 20, 1}, {0x54AC0D8Cu, 19, 1}, {0x556E174Au, 28, 3},
    {0x559C690Fu, 5, 5}, {0x568C1BFBu, 47, 0}, {0x5792396Fu, 27, 0}, {0x59A8E6ADu, 10, 5}, {0x5C25A6F5u, 33, 0}, {0x5D2A7089u, 42, 1},
    {0x5F5F7A51u, 18, 0}, {0x60BD5913u, 20, 0}, {0x616D73F6u, 14, 3}, {0x61B50A1Fu, 9, 3}, {0x655ED8A9u, 49, 0}, {0x69F1C2C6u, 47, 2},
    {0x6E56F47Bu, 25, 0}, {0x700E0A1Du, 47, 0}, {0x723D9BB0u, 24, 0}, {0x725C6CA9u, 1, 0}, {0x74232D5Eu, 10, 2}, {0x75E0A7B3u, 18, 1},
    {0x7724ACB2u, 51, 0}, {0x78474E6Au, 16, 1}, {0x789D310Fu, 18, 2}, {0x799A6C85u, 50, 0}, {0x7A15DC78u, 53, 1}, {0x7C3D675Du, 47, 1},
    {0x7CC52128u, 21, 0}, {0x7D48737Au, 56, 4}, {0x7F276ABCu, 28, 2}, {0x82EF241Du, 55, 0}, {0x853794BDu, 27, 1}, {0x864EEA79u, 16, 2},
    {0x882D570Bu, 9, 0}, {0x883778BBu, 53, 2}, {0x889C8960u, 8, 2}, {0x88ACE044u, 16, 0}, {0x898AD778u, 22, 2}, {0x8A59D488u, 18, 1},
    {0x8C24FF97u, 60, 0}, {0x8DFB59CCu, 5, 2}, {0x8E072109u, 52, 0}, {0x8FC78E6Du, 47, 4}, {0x926162CBu, 5, 0}, {0x929E4CDAu, 21, 1},
    {0x98275927u, 57, 0}, {0x9ADE43A7u, 49, 3}, {0x9B357440u, 5, 1}, {0x9C1FF814u, 18, 0}, {0x9EBC36C8u, 50, 2}, {0x9F7A2DD2u, 47, 3},
    {0x9F90F0DCu, 30, 3}, {0xA04BD40Eu, 38, 0}, {0xA5DF4FB1u, 23, 0}, {0xA8C2169Bu, 10, 0}, {0xADB95399u, 8, 0}, {0xADF7D53Fu, 50, 3},
    {0xB0F3EB99u, 59, 0}, {0xB22829FEu, 26, 3}, {0xB5B8A253u, 37, 0}, {0xBA6DFF29u, 27, 2}, {0xBABFF20Au, 2, 1}, {0xBB003B17u, 10, 1},
    {0xBE3DAE39u, 30, 5}, {0xBE4D0A88u, 49, 1}, {0xBF38BCA9u, 5, 1}, {0xC000179Fu, 20, 3}, {0xC0517957u, 56, 0}, {0xC0BB3F4Bu, 5, 3},
    {0xC2F7C38Fu, 32, 0}, {0xC3D8F03Fu, 65, 0}, {0xC765F108u, 48, 0}, {0xC8F7C3ADu, 30, 4}, {0xCB3BD4AFu, 5, 2}, {0xCBD47BDBu, 19, 0},
    {0xCCBA2762u, 49, 4}, {0xCDC594C2u, 15, 0}, {0xCE38B410u, 20, 2}, {0xD08C7B6Fu, 17, 0}, {0xD09A995Bu, 8, 3}, {0xD09B4FF6u, 13, 0},
    {0xD17A60C9u, 5, 4}, {0xD38F6249u, 4, 0}, {0xD5C4ECE4u, 35, 2}, {0xD65AF1CCu, 10, 3}, {0xD7C72EE5u, 64, 0}, {0xD8ED7012u, 5, 3},
    {0xDE61E59Fu, 57, 1}, {0xDF9B844Du, 10, 4}, {0xE0976285u, 36, 0}, {0xE2113C48u, 8, 4}, {0xE256E037u, 29, 0}, {0xE319F74Du, 14, 4},
    {0xE42B3101u, 53, 4}, {0xE5A51D09u, 6, 0}, {0xE622B82Fu, 7, 0}, {0xE7C1A49Bu, 8, 2}, {0xE8858F42u, 5, 4}, {0xE8B28F04u, 32, 2},
    {0xEA2699FAu, 26, 1}, {0xEC6C8F0Fu, 42, 2}, {0xED21697Au, 66, 1}, {0xEFE04BAAu, 7, 1}, {0xF017EE1Du, 49, 2}, {0xF0B88E0Au, 0, 3},
    {0xF10B4E6Au, 28, 0}, {0xF1D5A8C1u, 10, 5}, {0xF3D018B9u, 14, 5}, {0xF5FE8D53u, 36, 1}, {0xF6542ADFu, 5, 5}, {0xF6EDD686u, 53, 3},
    {0xF7006626u, 8, 1}, {0xF74ECC63u, 16, 0}, {0xFAE384FEu, 66, 0}, {0xFAFEA296u, 0, 2}, {0xFBD23D51u, 26, 0}, {0xFC6D6A23u, 34, 0},
    {0xFD66F6C9u, 63, 0}, {0xFDFF39D6u, 5, 0}, {0xFEB6D7C3u, 17, 1}, {0xFFC3B2E0u, 10, 0},
};

// L'empreinte d'un mot, faite une fois par table.
template <class T, std::size_t N> inline const T* Cherche(const T (&table)[N], std::uint32_t valeur) {
    static const std::vector<std::uint32_t> h = [&table] {
        std::vector<std::uint32_t> v;
        for (const T& x : table) v.push_back(HashName32(x.mot));
        return v;
    }();
    for (std::size_t k = 0; k < N; ++k)
        if (h[k] == valeur) return &table[k];
    return nullptr;
}
inline const Style* LeStyle(std::uint32_t partie, std::uint32_t valeur) {
    static const std::vector<std::pair<std::uint32_t, std::uint32_t>> h = [] {
        std::vector<std::pair<std::uint32_t, std::uint32_t>> v;
        for (const Style& s : kStyles) v.emplace_back(HashName32(s.partie), HashName32(s.mot));
        return v;
    }();
    for (std::size_t k = 0; k < h.size(); ++k)
        if (h[k].first == partie && h[k].second == valeur) return &kStyles[k];
    return nullptr;
}
inline const UneTeinte* LaTeinte(std::uint32_t valeur) {  // kTeintes est range par empreinte
    const auto* fin = kTeintes + std::size(kTeintes);
    const auto* t = std::lower_bound(kTeintes, fin, valeur, [](const UneTeinte& x, std::uint32_t v) { return x.valeur < v; });
    return t != fin && t->valeur == valeur ? t : nullptr;
}
inline std::uint32_t Valeur(const Dites& d, std::uint32_t type) {
    for (const auto& x : d) if (x.first == type) return x.second;
    return 0;
}
// Une piece de teinte porte deux valeurs : ce qu'elle colore (« hair », « brows », « beard »...), puis la teinte.
inline bool PartieDeTeinte(std::uint32_t partie) {
    static const std::uint32_t h[] = {HashName32("haircolor"), HashName32("beardcolor"), HashName32("mustachecolor"), HashName32("stubblecolor"), 0xBC5D1108u};
    return std::find(std::begin(h), std::end(h), partie) != std::end(h);
}
inline std::uint32_t Teinte(std::uint32_t partie, const Dites& d) {
    if (!PartieDeTeinte(partie)) return 0;
    static const std::uint32_t choses[] = {HashName32("hair"), HashName32("brows"), HashName32("beard"), HashName32("mustache"), HashName32("stubble")};
    for (const auto& x : d)
        if (x.first == kTeinte && std::find(std::begin(choses), std::end(choses), x.second) == std::end(choses)) return x.second;
    return 0;
}
// L'ordre des lignes de teinte. Les cheveux : les rouges sombres du dessin, les autres rouges, puis les roses. Les sourcils : les plus
// sombres. 99 : une autre teinte.
inline int RangDeTeinte(std::uint32_t partie, std::uint32_t teinte) {
    static constexpr std::string_view kCheveux[] = {"red_dark", "red_burgundy", "red", "red_brown", "red_auburn", "red_light", "neon_red",
                                                    "rose", "pink", "platinum_rose", "blonde_pink", "pink_rose", "blonde_rose"};
    static constexpr std::string_view kSourcils[] = {"black_jet", "black_natural", "black_light", "brown_dark", "brown_medium"};
    const UneTeinte* t = LaTeinte(teinte);
    if (!t) return 99;
    const auto rang = [mot = std::string_view(kFamilles[t->famille].mot)](const auto& l) {
        const auto* k = std::find(std::begin(l), std::end(l), mot);
        return k == std::end(l) ? 99 : static_cast<int>(k - std::begin(l));
    };
    return partie == 0xBC5D1108u ? rang(kSourcils) : rang(kCheveux);
}
// Le nom court d'une piece, ou vide : le style (ou, sans style, le nom de la teinte), puis la couleur accordee, puis le motif.
inline std::string Nom(std::uint32_t partie, const Dites& d) {
    if (const UneTeinte* t = LaTeinte(Teinte(partie, d))) {
        const Famille& f = kFamilles[t->famille];
        return std::string(Dit("Teinte ", "Tint: ")) + Dit(f.fr, f.en) + " " + std::to_string(t->numero + 1);
    }
    const Style* s = LeStyle(partie, Valeur(d, kStyle));
    if (!s) return {};
    std::string nom = Dit(s->fr, s->en);
    if (s->genre == Genre::Rien) return nom;
    const Couleur* c = Cherche(kCouleurs, Valeur(d, kCouleur));
    const Motif* m = Cherche(kMotifs, Valeur(d, kMotif));
    if (anglais) {  // « Pink chinos, striped »
        if (c) {
            const auto casse = [](char& x, char de, char a, char vers) { if (x >= de && x <= a) x = static_cast<char>(x - de + vers); };
            if (nom.size() > 1 && nom[1] != '-') casse(nom[0], 'A', 'Z', 'a');
            nom = std::string(c->en) + " " + nom;
            casse(nom[0], 'a', 'z', 'A');
        }
        return m ? nom + ", " + m->en : nom;
    }
    if (c) nom += std::string(" ") + c->fr[static_cast<int>(s->genre)];
    if (m) nom += std::string(" ") + m->fr;
    return nom;
}

}  // namespace trainer::hnh::garde
