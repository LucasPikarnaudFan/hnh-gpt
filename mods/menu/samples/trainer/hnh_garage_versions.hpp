// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les noms que le jeu donne aux versions toutes faites de ses vehicules (nativedb/db/1794606036/names/vehicle_presets.tsv), pour
// la page « Garage ». Rangees par empreinte. Les memes en francais et en anglais : ce sont des noms propres.
#pragma once
#include <algorithm>
#include <cstdint>
#include <iterator>

namespace trainer::hnh::garage {

struct NomDeVersion { std::uint32_t version; const char* nom; };
inline constexpr NomDeVersion kVersions[] = {
    {0x018CB956, "Booty FCR 1000"}, {0x037446BA, "Allegiance Dorado"}, {0x03FE242C, "Love Buggy Outlaw"}, {0x044A4C13, "Independence Boomazoom"},
    {0x045E00FA, "Avalanche Supervolito"}, {0x05695C09, "Revenant Gauntlet"}, {0x062F893B, "Narcos Cavalcade"}, {0x069139F3, "Oxygen Zombie Bobber"},
    {0x0816BAF4, "Jackals Caracara"}, {0x094D3020, "Dolce Vita RSX"}, {0x099B081E, "Will O' The Wisp Airboat"}, {0x0A5E975A, "Preacher's Moocher"},
    {0x0B360851, "Jackals Sanchez"}, {0x0BD5F6B7, "Flipside Enduro"}, {0x0DDAC988, "Freddie's Dubsta"}, {0x0E48C701, "Big Shot Baller-STD"},
    {0x0E5CEF56, "Axanthic Transgressor"}, {0x0ECD7E0D, "Lowrider Boomazoom"}, {0x0FD3CE15, "Vice Vinyl Coquette"}, {0x10AE2625, "Black Dragon Mallard"},
    {0x10C74479, "Beer Buggy Bandito"}, {0x13BBF564, "Black Moth Kamacho"}, {0x16238411, "Donk Caddy"}, {0x18032F0F, "Pink Champagne Caddy"},
    {0x19D2340D, "Rainbow Ripple L20S"}, {0x19FDB62C, "Raul's Tempesta"}, {0x1A685B97, "Valiant Tempesta"}, {0x1CBC0434, "Love Fist Youga"},
    {0x1E4E69FA, "Old Glory Caracara"}, {0x1E5F29DD, "Lustrous Toros"}, {0x1E6617AD, "Berserker Sanchez"}, {0x1F2C2272, "Princess Jubilee"},
    {0x21DE78C4, "Big Game Airboat"}, {0x2202E671, "Lipgloss Vitello"}, {0x230ECC8D, "Enforcer Coquette"}, {0x25047C34, "Thirsty Grouse"}, {0x255B1CCD, "1776 Phantom"},
    {0x298D53DC, "DriveShaft Hustler"}, {0x2A62BCD3, "Apocalypse Stallion"}, {0x2ED87C6A, "Peppermint Stanier"}, {0x2EF0FA20, "Blazin' Phoenix"},
    {0x2F046A07, "DriveShaft Sovereign"}, {0x2F6C8B92, "Bubblegum Growler"}, {0x312775E1, "DriveShaft Journey"}, {0x314067EA, "Pink Sunset Baller"},
    {0x36D6ADBB, "Kinetic Dominator"}, {0x36E73A73, "Beer Nuts Yosemite"}, {0x37A43DAF, "Sweet Land Caddy"}, {0x37B4D614, "Hornet Growler"},
    {0x38DB3490, "Erotic Journey"}, {0x38DBF713, "Status RSX"}, {0x3CB4BA66, "Kyle's Mallard"}, {0x3F2A0CF3, "Dr Sheehan's Airboat"}, {0x3F707695, "Bareback Cypher"},
    {0x3F82B740, "Celebration Caddy"}, {0x3FDAE70E, "Yesteryear Boomazoom"}, {0x403B6182, "Queen Bee Paragon"}, {0x418215C2, "Seaspray Emerus"},
    {0x421C7C91, "Beer Monster Marshall"}, {0x45CAC0F8, "Bogskimmer Sea Sparrow"}, {0x46D98AA4, "Cultist Nightblade"}, {0x46DFA44F, "Hellraiser Avarus"},
    {0x46F03F68, "Cellerica Shamal"}, {0x490C0408, "Trippin' Picador"}, {0x4A48C34C, "Survivor Riata"}, {0x4C11961C, "Burnished Alvino"},
    {0x4E34A0D5, "Royal Ruby Emerus"}, {0x4EBCB975, "Broken Oak Bobcat"}, {0x50883601, "Mosaic Dibnah"}, {0x5146CDE3, "Cold Case L35P"},
    {0x51F511DC, "Red Apple Orchard Rancher"}, {0x526C57B9, "Turbo Ruiner"}, {0x534C361A, "Brimstone Golfer"}, {0x537EE853, "Big Cat Furia"},
    {0x53F706EB, "Swampy Sal's Caddy"}, {0x55D2367E, "Gold Rush Tempesta"}, {0x568917C0, "Ambergris Torlan"}, {0x56CEFBB3, "Buttermilk Comet Retro"},
    {0x5BA71C65, "Black Dragon Maverick"}, {0x5C1E5464, "Trash Rebel"}, {0x619D1F5C, "Gravekeeper Walton"}, {0x61B99994, "Double T"}, {0x632F5612, "Black Widow Emerus"},
    {0x63A09D9A, "Lacewing Maverick"}, {0x65AC24F1, "Thicc Esskey"}, {0x65EF5216, "King of Swing Youga"}, {0x669D46BC, "Springtime Sungrazer"},
    {0x6A8F503D, "Shining Sea Squalo"}, {0x6D2F22DC, "Camo Caddy"}, {0x6D686ADE, "Seashell Boomazoom"}, {0x6E42F79B, "Emilio's Lectro"},
    {0x6F1EFBD7, "DriveShaft Marshall"}, {0x70DF9E28, "DriveShaft Devanity"}, {0x712B218C, "Love Fist Shamal"}, {0x72C66294, "Rampant Stallion"},
    {0x735EC08D, "Glamor Caddy"}, {0x74FC6096, "Lagoon Schafter"}, {0x770C2153, "Atlantic Volatus"}, {0x77B518F2, "Twinstripe Vigero"},
    {0x79CBF7C9, "Spec Ops Boomazoom"}, {0x7A73E6EA, "Sunset Sanchez"}, {0x7B053F0A, "Chrome Street Blazer"}, {0x7B889598, "Blazing Mallard"},
    {0x7BAD172A, "Murica Dominator"}, {0x7E7C4236, "Henshaw Rhode"}, {0x7EC36336, "Dogfight FCR"}, {0x7F3252B7, "Kowaachobee Airboat"}, {0x7FF6B297, "Pacific Manchez"},
    {0x80255E69, "Gilded Dubsta"}, {0x82271314, "Red Queen Dubsta"}, {0x837E43B6, "Diamond Jubilee"}, {0x867E1133, "Tactical Caddy"}, {0x8749544A, "DriveShaft Youga"},
    {0x8765A4A1, "Smush! Ganado"}, {0x8A5430CF, "Cheshire Rebel"}, {0x8C15816F, "Azalea Street Blazer"}, {0x8E6ABBBE, "She's All That Blista"},
    {0x8F842006, "Dirt Rocket Zombie Bobber"}, {0x9129D639, "Burning Cypher"}, {0x92772724, "Honeycomb Emerus"}, {0x9789190A, "Fatstaks Dubsta"},
    {0x9BF8F077, "Donk Boomazoom"}, {0x9CFD1970, "Ocean Pearl CB69"}, {0x9D2D2556, "Dante's Vitello"}, {0x9FBB8D0F, "Cotton Candy Devanity"},
    {0xA01E3B91, "Fruit Outlet Walton"}, {0xA1613B42, "Blue Drake Penumbra"}, {0xA1FA81F9, "Meteor Duster"}, {0xA5FC669A, "Oubliette Coquette"},
    {0xA6678999, "Cherry Popper Boxville"}, {0xA8AFBECF, "Gold Scarab Windsor"}, {0xAA2412B9, "Shrimp and Save Shifter"}, {0xAA87C1C9, "Rudolph Tao"},
    {0xABDC7B7B, "Muckspreader Bandito"}, {0xAE2F6D34, "Finns Reclaimer"}, {0xAF71F266, "Immortal BMX"}, {0xB1315F87, "Pussycat Mammatus"},
    {0xB18F7182, "Punk Putter Caddy"}, {0xB28A4ECB, "Anarchist Dominator"}, {0xB5185308, "Speedy Boomazoom"}, {0xB5E2A933, "Sunrise Emperor"},
    {0xB637068F, "Revolutionary Azure"}, {0xB7C942F8, "GILF Windsor"}, {0xB7EF1A57, "Westbound Azure"}, {0xB852DC90, "Naughty Boy Airboat"},
    {0xB8530947, "Blood Fever Sovereign"}, {0xBA8C8E0E, "Peacock Sovereign"}, {0xBF432176, "Chameleon Elegy"}, {0xC1642D0E, "Drifter Elegy"},
    {0xC1C1E7E8, "Third Eye Youga"}, {0xC1C2B33A, "Venomous Marshall"}, {0xC2F60698, "Nugget Boomazoom"}, {0xC4513279, "Flamingo Bobcat"}, {0xC46ACF92, "Lowrider Caddy"},
    {0xC55A915D, "Sandblasted Cliffhanger"}, {0xC5C83D4D, "Blue Silk Walton"}, {0xC60D5F39, "Hung Carbon RS"}, {0xC67F51F8, "Cousin Carlo's Akane"},
    {0xC6B07AF5, "Pink Licorice Astron"}, {0xC7833A34, "Monster Futo"}, {0xC7F161B9, "Silver Bullet Mallard"}, {0xC80B936B, "Seafoam Picador"},
    {0xC83E9FC3, "Donk Verus"}, {0xC9FF270B, "Street Art Squalo"}, {0xCA7BC3D0, "Candyman Scorcher"}, {0xCB3A9FD8, "Booty Bang Cavalcade"}, {0xCD3A5D4B, "Glacier Erode"},
    {0xD0A2E0E5, "Alpha Bison"}, {0xD4E77E1F, "Battler Picador"}, {0xD50F585E, "Soaring Phoenix"}, {0xD693412E, "Gator Shack Bison"}, {0xD7C5BF8C, "Cellerica Caddy"},
    {0xD8FB92DF, "Dot Matrix Dibnah"}, {0xD915651A, "Pop Art Cypher"}, {0xDCE8433F, "Acid Youga"}, {0xE1A4F886, "Ghost Cruiser"}, {0xE1FF54EC, "Blood Moon Bandito"},
    {0xE3229CE3, "Mojito Tempesta"}, {0xE45B9E4D, "Royal Sanchez"}, {0xE4A8586C, "Booty Bang Nimbus"}, {0xE5F6CD18, "Partytime Caddy"}, {0xE911179B, "Rocket Slamvan"},
    {0xE95C6021, "Bullion Gauntlet"}, {0xEB5090FA, "DIY Chavos"}, {0xEB73D48F, "Dragonfly Volatus"}, {0xEC6DD54A, "Millionaire BMX"}, {0xEE05B1A1, "Pharaoh Sanchez"},
    {0xF13A3748, "Citrus Ganado"}, {0xF3939953, "Getaway Grouse"}, {0xF47383D1, "Party Girl Penumbra"}, {0xF55DB7A2, "Darkling Dominator"},
    {0xF6A84189, "Tormentor Street Blazer"}, {0xF8B13F4B, "Flower Child Woodland"}, {0xFABA755B, "DriveShaft Gauntlet"}, {0xFB625129, "Tap-Tap Walton"},
    {0xFBC312FD, "Vapid Dominator Buggy"}, {0xFD08FDF5, "Emerald Zombie Bobber"}, {0xFD0D78A2, "Glitterbomb APOC"}, {0xFDC63D86, "Venturas BLVD Elegy"},
    {0xFEF736ED, "DriveShaft Banshee"}, {0xFF57B260, "Stolen Valor 300-H"}, {0xFFF5C79A, "Mud Crasher Rancher"},
};
// Son nom, ou rien.
inline const char* NomDeLaVersion(std::uint32_t version) {
    const auto* it = std::lower_bound(std::begin(kVersions), std::end(kVersions), version, [](const NomDeVersion& a, std::uint32_t b) { return a.version < b; });
    return it != std::end(kVersions) && it->version == version ? it->nom : nullptr;
}

}  // namespace trainer::hnh::garage
