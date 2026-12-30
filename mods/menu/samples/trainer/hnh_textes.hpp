// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : ce que montre la fenetre du menu : ses pages, leurs sections, chaque option avec son nom et une phrase d'aide, en
// français et en anglais. L'identifiant d'une option est celui de la fonction (trainer.hpp) : il ne change jamais, l'appli s'en
// sert aussi. tests/trainer_tests.cpp verifie que chaque fonction du menu y est, une seule fois, avec tous ses mots.
#pragma once
#include <string>
#include <utility>
#include <vector>

namespace trainer::hnh {

struct Bouton { const char* id; const char* fr; const char* en; };

// Une rangee de la fenetre.
struct Fiche {
    const char* id = "";
    const char* fr = "";    // son nom
    const char* en = "";
    const char* aide = "";  // une phrase
    const char* help = "";
    const char* verbe = "";  // une action : ce qui est ecrit sur son bouton
    const char* verb = "";
    const char* unite = "";
    float facteur = 1.0f;     // montre = valeur du jeu x facteur
    int decimales = 0;
    double min = 0, max = 0, pas = 0;  // en valeur montree ; tout a zero : ceux de la fonction
    std::vector<Bouton> boutons;       // d'autres fonctions, a droite de celle-ci
    const char* lien = "";    // l'interrupteur que cette valeur allume quand on la change
    bool direct = false;      // s'applique pendant qu'on glisse
    bool sansCurseur = false;
    bool vehicule = false;    // il faut etre dans un vehicule
    bool neutre = false;      // « Tout eteindre » la remet a sa valeur de depart

    Fiche(const char* i, const char* f, const char* e, const char* a, const char* h) : id(i), fr(f), en(e), aide(a), help(h) {}
    Fiche&& Verbe(const char* f, const char* e) && { verbe = f; verb = e; return std::move(*this); }
    Fiche&& Unite(const char* u, float x = 1.0f, int d = 0) && { unite = u; facteur = x; decimales = d; return std::move(*this); }
    Fiche&& Bornes(double a, double b, double p) && { min = a; max = b; pas = p; return std::move(*this); }
    Fiche&& Avec(const char* i, const char* f, const char* e) && { boutons.push_back({i, f, e}); return std::move(*this); }
    Fiche&& Allume(const char* i) && { lien = i; return std::move(*this); }
    Fiche&& Direct() && { direct = true; return std::move(*this); }
    Fiche&& SansCurseur() && { sansCurseur = true; return std::move(*this); }
    Fiche&& AuVolant() && { vehicule = true; return std::move(*this); }
    Fiche&& Neutre() && { neutre = true; return std::move(*this); }
};

struct Rayon {
    const char* fr;
    const char* en;
    bool avance;  // replie sous « Options avancees »
    std::vector<Fiche> fiches;
};

struct Volet {
    const char* id;
    const char* icone;
    const char* fr;
    const char* en;
    const char* resume;
    const char* summary;
    std::vector<Rayon> rayons;
};

inline const std::vector<Volet>& LesVolets() {
    using F = Fiche;
    static const std::vector<Volet> volets = {
#include "hnh_aides_textes.inc"
        {"joueur", "joueur", "Joueur", "Player", "Ta vie, tes déplacements, ta capacité spéciale.", "Your health, how you move, your special ability.", {
            {"Vie", "Health", false, {
                F("player.god", "God mode (invincible)", "God mode (invincible)", "Rien ne te blesse : ni les balles, ni les chutes, ni les explosions.",
                  "Nothing hurts you: no bullets, no falls, no explosions."),
                F("player.health", "Santé", "Health", "Ta santé en ce moment. Glisse le curseur ou clique le nombre pour le taper.",
                  "Your health right now. Drag the slider, or click the number to type it.")
                    .Avec("player.heal", "Soigner", "Heal"),
                F("player.autoheal", "Santé toujours pleine", "Always full health", "Ta santé remonte au maximum dès qu'elle baisse.",
                  "Your health goes back to full as soon as it drops."),
                F("player.keepvitals", "Gilet toujours plein", "Body armour always full", "Ta protection remonte au maximum dès qu'elle baisse. Il faut porter un gilet.",
                  "Your protection goes back to full as soon as it drops. You need to wear body armour."),
                F("player.vitals", "Remplir le gilet", "Refill the body armour", "Une seule fois. Tu n'en portes pas ? « Gilet pare-balles » t'en met un.",
                  "Just once. Not wearing any? \"Body armour\" puts one on.")
                    .Verbe("Remplir", "Fill"),
                F("player.maxhealth", "Santé maximale", "Maximum health", "Jusqu'où ta santé peut monter. Elle est remplie en même temps.",
                  "How high your health can go. It is filled at the same time.")
                    .Bornes(100, 1000, 50),
                F("player.regen", "Vitesse de guérison", "Healing speed", "1 : normale. 5 : cinq fois plus vite. 0 : tu ne guéris plus tout seul.",
                  "1: normal. 5: five times faster. 0: you no longer heal by yourself.")
                    .Unite("×", 1, 1).Neutre(),
            }},
            {"Déplacement", "Movement", false, {
                F("player.fastrun", "Courir plus vite", "Run faster", "Allume la vitesse de course choisie juste en dessous.",
                  "Turns on the running speed chosen just below."),
                F("player.moverate", "Vitesse de course", "Running speed", "1 : normale. 2 : deux fois plus vite. 5 : très vite. La changer allume « Courir plus vite ».",
                  "1: normal. 2: twice as fast. 5: very fast. Changing it turns on \"Run faster\".")
                    .Unite("×", 1, 1).Allume("player.fastrun").Neutre(),
                F("player.superjump", "Super saut", "Super jump", "Saute comme d'habitude : tu montes à la hauteur choisie en dessous. Retomber fait mal : allume « God mode ».",
                  "Jump as usual: you go up to the height chosen below. Landing hurts: turn on God mode."),
                F("player.jumpheight", "Hauteur du super saut", "Super jump height", "10 mètres : à peu près trois étages. La changer allume « Super saut ».",
                  "10 metres: about three floors. Changing it turns on \"Super jump\".")
                    .Unite("m").Allume("player.superjump"),
                F("player.stamina", "Endurance infinie", "Infinite stamina", "Tu cours et tu nages sans jamais te fatiguer.",
                  "Run and swim without ever getting tired."),
                F("player.breath", "Respirer sous l'eau", "Breathe underwater", "Tu restes sous l'eau aussi longtemps que tu veux.",
                  "Stay underwater for as long as you like."),
                F("player.noragdoll", "Ne jamais tomber", "Never fall over", "Tu restes debout quand on te pousse ou qu'on te percute.",
                  "You stay on your feet when pushed or hit."),
                F("tp.noclip", "Noclip (voler à travers les murs)", "Noclip (fly through walls)",
                  "Vole où tu regardes avec tes touches pour marcher. Espace : monter. Ctrl : descendre. Maj : plus vite.",
                  "Fly where you look with your walking keys. Space: up. Ctrl: down. Shift: faster."),
                F("tp.noclipspeed", "Vitesse du noclip", "Noclip speed", "À quelle vitesse tu voles. Maj la multiplie par quatre.",
                  "How fast you fly. Shift makes it four times faster.")
                    .Unite("km/h", 3.6f).Bornes(10, 720, 10).Direct(),
                F("player.jump", "Sauter", "Jump", "Ton personnage saute une fois.", "Your character jumps once.").Verbe("Sauter", "Jump"),
                F("player.launch", "Se lancer en l'air", "Launch into the air", "Te projette très haut. Allume d'abord « God mode » : la chute fait mal.",
                  "Throws you high up. Turn on God mode first: the fall hurts.")
                    .Verbe("Lancer", "Launch"),
                F("player.autowalk", "Avancer tout seul", "Walk on its own", "Ton personnage marche droit devant sans toucher au clavier.",
                  "Your character walks straight ahead, hands off the keyboard."),
            }},
            {"Capacité spéciale", "Special ability", false, {
                F("player.abilityfull", "Capacité toujours prête", "Ability always ready", "La jauge de ta capacité spéciale reste pleine.",
                  "Your special ability meter stays full."),
                F("player.ability", "Lancer la capacité", "Use the ability", "Déclenche tout de suite la capacité spéciale du personnage.",
                  "Triggers your character's special ability right away.")
                    .Verbe("Lancer", "Use"),
                F("player.abilitycharge", "Remplir la jauge", "Fill the meter", "Recharge la capacité spéciale une fois.", "Recharges the special ability once.")
                    .Verbe("Remplir", "Fill"),
                F("player.abilityreset", "Vider la jauge", "Empty the meter", "Remet la capacité spéciale à zéro.", "Sets the special ability back to zero.")
                    .Verbe("Vider", "Empty"),
                F("player.abilityoff", "Couper la capacité", "Turn the ability off", "La capacité spéciale ne se déclenche plus.",
                  "The special ability no longer triggers."),
            }},
            {"Autres protections", "Other protections", true, {
                F("player.nodamage", "Aucun dégât", "No damage", "Une autre façon d'être protégé, si « God mode » ne suffit pas.",
                  "Another way to be protected, if God mode is not enough."),
                F("player.proofs", "À l'épreuve de tout", "Proof against everything", "Balles, feu, explosions et chocs n'ont plus d'effet.",
                  "Bullets, fire, explosions and crashes have no effect."),
                F("player.onlyplayerdamage", "Blessé seulement par toi-même", "Only hurt by yourself", "Les autres personnages ne peuvent plus te blesser.",
                  "Other characters can no longer hurt you."),
                F("player.extinguish", "Éteindre le feu sur moi", "Put out the fire on me", "Si tu brûles, le feu s'arrête.", "If you are burning, the fire stops.")
                    .Verbe("Éteindre", "Put out"),
                F("player.vitalindex", "Quelle protection", "Which protection", "0 : la tête. 1 : le torse, donc le gilet. 2 et 3 : les bras. 4 et 5 : les jambes.",
                  "0: the head. 1: the torso, so body armour. 2 and 3: the arms. 4 and 5: the legs.")
                    .SansCurseur(),
                F("player.vitalvalue", "Niveau de cette protection", "Level of that protection", "100 % : pleine. 0 % : vide.", "100%: full. 0%: empty.")
                    .Unite("%", 100),
                F("body.staminaup", "L'endurance revient", "Stamina comes back", "1 : normal. 5 : cinq fois plus vite.", "1: normal. 5: five times faster.")
                    .Unite("×", 1, 1).Neutre(),
                F("body.staminadown", "L'endurance baisse", "Stamina goes down", "1 : normal. 0 : elle ne baisse plus.", "1: normal. 0: it no longer goes down.")
                    .Unite("×", 1, 2).Neutre(),
            }},
            {"Corps et gravité", "Body and gravity", true, {
                F("player.freeze", "Figer sur place", "Freeze in place", "Ton personnage ne bouge plus du tout.", "Your character no longer moves at all."),
                F("player.nogravity", "Sans gravité", "No gravity", "Ton personnage ne retombe plus.", "Your character no longer falls back down."),
                F("player.entitygravity", "Sans gravité (autre façon)", "No gravity (another way)", "À essayer si la ligne au-dessus ne fait rien.",
                  "Try it if the line above does nothing."),
                F("player.nocollision", "Traverser les objets", "Walk through things", "Plus rien ne t'arrête. Attention : tu peux passer sous le sol.",
                  "Nothing stops you any more. Careful: you can fall through the ground."),
            }},
            {"Dépannage", "Troubleshooting", true, {
                F("player.bringsecond", "Faire venir l'autre héros", "Bring the other hero", "Jason ou Lucia, celui que tu ne joues pas, arrive devant toi.",
                  "Jason or Lucia, whichever you are not playing, appears in front of you.")
                    .Verbe("Faire venir", "Bring"),
                F("player.stoptasks", "Arrêter l'action en cours", "Stop the current action",
                  "Débloque un personnage coincé. Risqué pendant une mission : le jeu peut se fermer.",
                  "Frees a stuck character. Risky during a mission: the game can close.")
                    .Verbe("Arrêter", "Stop"),
                F("player.suicide", "Mourir", "Die", "Ton personnage meurt et repart comme après n'importe quelle mort.",
                  "Your character dies and comes back as after any death.")
                    .Verbe("Mourir", "Die"),
            }},
        }},
        {"police", "police", "Police et passants", "Police and people", "Les étoiles, la foule, la circulation, et ce qui est autour de toi.",
         "Stars, crowds, traffic, and what is around you.", {
            {"Étoiles de recherche", "Wanted stars", false, {
                F("player.neverwanted", "Jamais recherché", "Never wanted",
                  "Ni étoile, ni recherche, ni témoin qui appelle. Si une mission impose la police, elle garde la main et le menu le dit.",
                  "No stars, no search, no witness calling. If a mission forces the police on you, it keeps control and the menu says so."),
                F("player.setwanted", "Étoiles", "Stars", "Choisis de 0 à 5 étoiles. Sans effet tant que « Jamais recherché » est allumé.",
                  "Pick 0 to 5 stars. No effect while \"Never wanted\" is on.")
                    .Avec("player.clearwanted", "Effacer", "Clear"),
                F("player.maxwanted", "Étoiles au maximum", "Most stars", "La police ne dépassera pas ce nombre d'étoiles. 6 : normal.",
                  "The police will not go above this number of stars. 6: normal.")
                    .Neutre(),
                F("player.policeignore", "La police m'ignore", "Police ignore me", "Les policiers ne réagissent plus à ce que tu fais.",
                  "Officers no longer react to what you do."),
                F("world.nocops", "Pas de patrouilles", "No patrols", "Plus de policiers qui passent au hasard dans les rues.",
                  "No more officers passing by at random in the streets."),
                F("player.wantedoff", "Couper les recherches", "Turn the wanted system off", "Tes délits ne sont plus retenus, mais une recherche en cours continue. « Jamais recherché » fait déjà ça.",
                  "Your crimes no longer count, but a search under way goes on. \"Never wanted\" already does this."),
            }},
            {"Foule et circulation", "Crowds and traffic", false, {
                F("player.ignored", "Tout le monde m'ignore", "Everyone ignores me", "Les passants ne réagissent plus à toi.", "People no longer react to you."),
                F("world.flee", "Tout le monde me fuit", "Everyone runs from me", "Les passants s'enfuient en te voyant.", "People run away when they see you."),
                F("world.holdtraffic", "Changer la circulation", "Change the traffic", "Allume la quantité de voitures choisie juste en dessous.",
                  "Turns on the amount of cars chosen just below."),
                F("world.traffic", "Voitures", "Cars", "0 : aucune. 1 : normal. 3 : trois fois plus, le jeu ralentit.",
                  "0: none. 1: normal. 3: three times more, the game slows down.")
                    .Unite("×", 1, 1).Allume("world.holdtraffic").Neutre(),
                F("world.holdpeds", "Changer la foule", "Change the crowd", "Allume la quantité de passants choisie juste en dessous.",
                  "Turns on the amount of people chosen just below."),
                F("world.peds", "Passants", "People", "0 : personne. 1 : normal. Au-dessus : plus de gens qui marchent dans la rue, le jeu ralentit.",
                  "0: nobody. 1: normal. Above: more people walking in the street, the game slows down.")
                    .Unite("×", 1, 1).Allume("world.holdpeds").Neutre(),
                F("world.holdambient", "Aussi la foule d'ambiance", "Background crowd too", "Réduit aussi les gens du décor. Ne peut pas en ajouter.",
                  "Also reduces background people. Cannot add any."),
                F("world.notrains", "Pas de trains", "No trains", "Plus de trains qui passent au hasard.", "No more trains passing at random."),
                F("world.noboats", "Pas de bateaux", "No boats", "Plus de bateaux qui passent au hasard.", "No more boats passing at random."),
            }},
            {"Autour de moi", "Around me", false, {
                F("world.radius", "Jusqu'où", "How far", "La distance pour toutes les actions de cette partie.", "The distance for every action in this part.").Unite("m"),
                F("world.killpeds", "Tuer les passants", "Kill people", "Tous ceux qui sont autour de toi, sauf l'autre héros.", "Everyone around you, except the other hero.").Verbe("Tuer", "Kill"),
                F("world.freezepeds", "Arrêter les passants", "Stop people", "Ils abandonnent ce qu'ils faisaient, sauf l'autre héros.",
                  "They drop whatever they were doing, except the other hero.")
                    .Verbe("Arrêter", "Stop"),
                F("world.explodevehicles", "Faire exploser les véhicules", "Blow up vehicles", "Tous sauf le tien.", "All of them except yours.")
                    .Verbe("Exploser", "Blow up"),
                F("world.launchvehicles", "Lancer les véhicules en l'air", "Launch vehicles into the air", "Tous sauf le tien.", "All of them except yours.")
                    .Verbe("Lancer", "Launch"),
                F("world.repairvehicles", "Réparer les véhicules", "Repair vehicles", "Tous, le tien compris.", "All of them, yours included.").Verbe("Réparer", "Repair"),
                F("world.cleararea", "Vider l'endroit", "Clear the area", "Enlève les véhicules et les objets autour de toi. Pour les passants : mets « Passants » à 0.",
                  "Removes the vehicles and objects around you. For people: set \"People\" to 0.")
                    .Verbe("Vider", "Clear"),
                F("world.stopfires", "Éteindre les feux", "Put out fires", "Tous les feux autour de toi.", "Every fire around you.").Verbe("Éteindre", "Put out"),
            }},
            {"Faire apparaître quelqu'un", "Spawn someone", false, {
                F("spawn.character", "Personnage", "Character", "Quelqu'un de l'histoire : choisis-le, puis « Apparaître ». Il met parfois quelques secondes à venir. Le jeu peut refuser.",
                  "Someone from the story: pick one, then \"Spawn\". It can take a few seconds. The game may refuse, depending on your progress.")
                    .Avec("spawn.charspawn", "Apparaître", "Spawn").Avec("spawn.charbring", "Amener", "Bring").Avec("spawn.chardespawn", "Enlever", "Remove"),
                F("spawn.pedcopy", "Un passant comme le plus proche", "Someone like the nearest person", "Il apparaît devant toi.", "They appear in front of you.")
                    .Verbe("Apparaître", "Spawn"),
                F("spawn.clone", "Un double de moi", "A copy of me", "Le même corps que toi, pas forcément tes habits. Il apparaît devant toi.", "The same body as you, not always your clothes. It appears in front of you.").Verbe("Apparaître", "Spawn"),
            }},
        }},
        {"armes", "armes", "Armes", "Weapons", "Mes armes, les munitions, et les explosions.", "My weapons, ammo, and explosions.", {
            {"Mes armes", "My weapons", false, {
                F("arme.gta", "Inventaire à la GTA", "GTA-style inventory", "Garde toutes tes armes, rangées par case. Une seule se voit sur toi, et tu en changes quand tu veux.",
                  "Keeps all your weapons, sorted by slot. Only one shows on you, and you switch whenever you like."),
                F("arme.case", "Case", "Slot", "Comme la roue de GTA V : chaque case garde autant d'armes que tu veux.", "Like the GTA V wheel: each slot keeps as many weapons as you want."),
                F("arme.choix", "Arme de cette case", "Weapon of this slot", "« Prendre » la met en main. Si le jeu manque de place, une arme qui revient peut perdre ses accessoires.",
                  "\"Take\" puts it in your hand. If the game runs out of room, a weapon that comes back may lose its attachments.")
                    .Verbe("Prendre", "Take").Avec("arme.ranger", "Ranger", "Put away"),
                F("arme.pour", "Pour qui", "For whom", "Armes et munitions : l'autre héros a les siennes dès que tu le joues. « Soigner » et « Remplir le gilet » : s'il est à côté.",
                  "Weapons and ammo: the other hero gets theirs as soon as you play them. \"Heal\" and \"Refill the body armour\": if close by."),
                F("arme.toutcase", "Tout ajouter à cette case", "Add every weapon of this slot", "Toutes les armes de cette sorte entrent dans la liste. « Pour qui », juste au-dessus, dit de quel héros.",
                  "Every weapon of this kind goes into the list. \"For whom\", just above, says whose.").Verbe("Ajouter", "Add"),
                F("arme.munitions", "Remplir les munitions", "Fill the ammo", "Celles des armes de cette case, au maximum du jeu.", "For the weapons of this slot, up to the game's maximum.")
                    .Verbe("Remplir", "Fill"),
                F("arme.suivante", "Touche : arme suivante", "Key: next weapon", "Menu fermé : l'arme suivante de la même case.", "With the menu closed: the next weapon of the same slot."),
                F("arme.precedente", "Touche : arme précédente", "Key: previous weapon", "Menu fermé : l'arme précédente de la même case.", "With the menu closed: the previous weapon of the same slot."),
                F("arme.casesuivante", "Touche : case suivante", "Key: next slot", "Menu fermé : passe à la case d'après.", "With the menu closed: goes to the next slot."),
                F("arme.chiffres", "Chiffres 1 à 8 : une case chacun", "Number keys 1 to 8: one slot each", "Menu fermé. Le même chiffre encore : l'arme suivante de la case.",
                  "With the menu closed. The same number again: the next weapon of the slot."),
            }},
            {"Munitions", "Ammo", false, {
                F("weapon.autorefill", "Munitions infinies", "Infinite ammo", "L'arme que tu tiens est remplie en permanence.",
                  "The weapon you hold is refilled all the time.")
                    .Avec("weapon.refill", "Remplir", "Refill"),
                F("weapon.infclip", "Sans recharger", "No reload", "Ton chargeur ne se vide jamais.", "Your clip never runs out."),
                F("ammo.all", "Toutes les munitions au maximum", "All ammo to the maximum", "Chaque sorte monte jusqu'à ce que le jeu permet.",
                  "Each kind goes up to what the game allows.")
                    .Verbe("Remplir", "Fill"),
                F("weapon.ammotype", "Sorte de munitions", "Kind of ammo", "Pour la ligne juste en dessous.", "For the line just below."),
                F("weapon.setammo", "Monter ces munitions à", "Raise that ammo to", "Le jeu s'arrête à son propre maximum, et ne descend jamais.",
                  "The game stops at its own maximum, and never goes down."),
                F("player.accuracy", "Précision au tir", "Shooting accuracy", "100 % : chaque balle va où tu vises.", "100%: every bullet goes where you aim.")
                    .Unite("%"),
            }},
            {"Avoir des armes", "Getting weapons", false, {
                F("weapon.equip", "Arme", "Weapon", "La choisir la met dans ta main si tu l'as déjà. Sinon : « Donner ».",
                  "Picking it puts it in your hand if you own it. If not: \"Give\".")
                    .Avec("weapon.give", "Donner", "Give"),
                F("weapon.givecount", "Combien en donner", "How many to give", "Pour le bouton « Donner » juste au-dessus.", "For the \"Give\" button just above.")
                    .SansCurseur(),
                F("weapon.giveall", "Toutes les armes de la liste", "Every weapon in the list", "Toutes dans ton inventaire, munitions au maximum. L'autre héros : dès que tu le joues. Il faut l'inventaire à la GTA.",
                  "All in your inventory, ammo at the maximum. The other hero: as soon as you play them. Needs the GTA-style inventory.")
                    .Verbe("Donner", "Give"),
                F("arme.avant", "Revenir à mes armes d'avant", "Back to my earlier weapons", "Remet ton sac d'avant ; l'autre héros, à son tour. À faire avant de jouer sans le menu. Une 3e grosse arme l'agrandit encore.",
                  "Puts your earlier bag back; the other hero, in turn. Do it before playing without the menu. A 3rd big weapon enlarges it again.")
                    .Verbe("Revenir", "Go back"),
                F("weapon.collection", "Lot d'armes", "Weapon set", "Remplace les armes que tu portes par celles du lot.",
                  "Replaces the weapons you carry with those of the set.")
                    .Verbe("Prendre", "Take"),
                F("weapon.bestcollection", "Le plus gros lot d'armes", "The biggest weapon set", "Essaie tous les lots, deux à trois minutes, et garde le plus gros.",
                  "Tries every set, two to three minutes, and keeps the biggest.")
                    .Verbe("Chercher", "Search"),
            }},
            {"Ce que je porte", "What I carry", false, {
                F("weapon.keepdrop", "Garder mes armes en mourant", "Keep my weapons when I die", "Tes armes ne tombent plus par terre.",
                  "Your weapons no longer drop to the ground."),
                F("weapon.hide", "Ranger mes armes", "Keep my weapons put away", "Elles restent rangées tant que c'est coché. Changer d'arme avec « Mes armes » le décoche.",
                  "They stay put away as long as this is on. Switching with \"My weapons\" turns it off."),
                F("weapon.drop", "Lâcher l'arme en main", "Drop the weapon in hand", "Elle tombe par terre.", "It falls to the ground.").Verbe("Lâcher", "Drop"),
                F("weapon.removeammo", "Enlever toutes les munitions", "Remove all ammo", "De toutes tes armes.", "From all of your weapons.")
                    .Verbe("Enlever", "Remove"),
            }},
            {"Explosions", "Explosions", false, {
                F("world.explosiontype", "Sorte d'explosion", "Kind of explosion", "De 0 à 80 : chaque numéro est différent. Elle éclate à 12 mètres devant toi.",
                  "From 0 to 80: each number is different. It goes off 12 metres in front of you.")
                    .Avec("world.explosion", "Exploser", "Explode"),
            }},
        }},
        {"vehicules", "vehicules", "Véhicules", "Vehicles", "En faire apparaître, réparer, conduire autrement.", "Spawn them, repair them, drive differently.", {
            {"Faire apparaître un véhicule", "Spawn a vehicle", false, {
                F("spawn.category", "Catégorie", "Category", "La ligne du dessous ne montre que cette sorte de véhicule. Le nombre dit combien il y en a.",
                  "The line below only shows this kind of vehicle. The number says how many there are."),
                F("spawn.model", "Véhicule", "Vehicle", "Ouvre la liste et tape des lettres pour chercher, puis « Faire apparaître ».",
                  "Open the list and type letters to search, then \"Spawn\".")
                    .Avec("spawn.vehicle", "Faire apparaître", "Spawn"),
                F("spawn.special", "Montrer aussi les modèles spéciaux", "Also show special models", "Les véhicules déjà abîmés ou en morceaux, cachés d'habitude.",
                  "Vehicles that are already damaged or in pieces, normally hidden."),
                F("spawn.vehiclecopy", "Un véhicule comme le mien", "One like mine", "À pied : comme le plus proche de toi.", "On foot: like the one nearest to you.")
                    .Verbe("Apparaître", "Spawn"),
                F("spawn.notracker", "Voitures sans traqueur", "Cars without a tracker", "Celles que tu fais apparaître perdent leur traqueur. Décochée : il est remis.",
                  "The ones you spawn lose their tracker. Turned off: it is put back."),
                F("spawn.notrackertaken", "Aussi celles que je prends dans la rue", "Also the ones I take in the street", "Enlevé quand tu montes dedans, jamais pendant une mission.",
                  "Taken off when you get in, never during a mission."),
                F("veh.warpnearest", "Monter dans le plus proche", "Get in the nearest one", "Au volant, sans marcher jusqu'à lui.",
                  "In the driver's seat, without walking to it.")
                    .Verbe("Monter", "Get in"),
                F("veh.unlocknear", "Déverrouiller autour de moi", "Unlock around me", "Ouvre les véhicules fermés à clé, à moins de 30 mètres.",
                  "Opens locked vehicles less than 30 metres away.")
                    .Verbe("Ouvrir", "Unlock"),
            }},
            {"Mon véhicule", "My vehicle", false, {
                F("veh.god", "Véhicule indestructible", "Indestructible vehicle", "Ni dégâts, ni pneus crevés, ni marques.", "No damage, no burst tyres, no marks."),
                F("veh.repair", "Réparer le véhicule", "Repair the vehicle", "Carrosserie, moteur et réservoir comme neufs.", "Body, engine and tank as good as new.")
                    .Verbe("Réparer", "Repair").AuVolant(),
                F("veh.autorepair", "Réparation automatique", "Automatic repair", "Le véhicule se répare tout seul dès qu'il est abîmé.",
                  "The vehicle repairs itself as soon as it is damaged."),
                F("veh.clean", "Laver", "Wash", "Plus aucune saleté.", "No more dirt.").Verbe("Laver", "Wash").AuVolant(),
                F("veh.flip", "Remettre sur ses roues", "Put back on its wheels", "Quand il est retourné.", "When it is upside down.").Verbe("Retourner", "Flip").AuVolant(),
                F("veh.own", "Dire qu'il est à moi", "Make it mine", "Il ne compte plus comme volé.", "It no longer counts as stolen.")
                    .Verbe("C'est à moi", "It's mine").AuVolant(),
                F("veh.jasonpersonal", "En faire la voiture de Jason", "Make it Jason's car", "Avec Jason, au volant. Peut enlever du garage sa voiture d'avant.",
                  "As Jason, at the wheel. Can remove his previous car from the garage.")
                    .Verbe("Remplacer", "Replace").AuVolant(),
            }},
            {"Dégâts", "Damage", false, {
                F("veh.damage", "Dégâts réalistes", "Realistic damage", "Le même choc abîme plus la pièce touchée : tôle, phares, vitres, moteur, roues.",
                  "The same crash does more damage to the part it hits: body, lights, windows, engine, wheels."),
                F("veh.damageforce", "Force des dégâts", "Damage strength", "100 % : comme le jeu. 300 % : le même choc compte trois fois plus.",
                  "100%: like the game. 300%: the same crash counts three times more.")
                    .Unite("%").AuVolant().Allume("veh.damage"),
                F("veh.damagenear", "Aussi les voitures proches", "Nearby cars too", "Les six plus proches, à moins de 40 mètres. Jamais celles d'une mission.",
                  "The six nearest ones, less than 40 metres away. Never the ones a mission uses."),
            }},
            {"Conduite", "Driving", false, {
                F("veh.speed", "Vitesse", "Speed", "La vitesse du véhicule en ce moment. Tape une valeur : il la prend aussitôt.",
                  "The vehicle's speed right now. Type a value: it takes it at once.")
                    .Unite("km/h", 3.6f).Bornes(0, 500, 10).AuVolant().Avec("veh.stop", "Arrêt net", "Stop"),
                F("veh.boostspeed", "Coup de turbo", "Turbo boost", "La vitesse donnée d'un coup par le bouton.", "The speed the button gives at once.")
                    .Unite("km/h", 3.6f).Bornes(20, 540, 10).Avec("veh.boost", "Turbo", "Boost"),
                F("veh.power", "Puissance du moteur", "Engine power", "1 : normale. 5 : cinq fois plus de puissance.", "1: normal. 5: five times the power.")
                    .Unite("×", 1, 1).AuVolant().Neutre(),
                F("veh.maxspeed", "Vitesse maximale", "Top speed", "Le véhicule n'ira pas plus vite que ça. Tout à droite : aucune limite.",
                  "The vehicle will not go faster than this. All the way right: no limit.")
                    .Unite("km/h", 3.6f).Bornes(20, 1080, 10).AuVolant().Neutre(),
                F("veh.seatbelt", "Ceinture (jamais éjecté)", "Seat belt (never thrown out)", "Tu ne tombes plus de moto et tu ne passes plus à travers le pare-brise.",
                  "You no longer fall off a bike or go through the windscreen."),
                F("veh.launch", "Lancer en l'air", "Launch into the air", "Projette le véhicule très haut.", "Throws the vehicle high up.").Verbe("Lancer", "Launch").AuVolant(),
                F("veh.engine", "Couper le moteur", "Engine off", "Il ne repart pas tout seul tant que c'est coché.", "It stays off for as long as this is on.").AuVolant(),
            }},
            {"Lumières et portes", "Lights and doors", false, {
                F("veh.lights", "Phares", "Headlights", "« Normal » : le menu n'y touche pas.", "\"Normal\": the menu leaves them alone.").AuVolant().Neutre(),
                F("veh.fullbeam", "Pleins phares", "High beams", "Les phares éclairent plus loin.", "The headlights reach further.").AuVolant(),
                F("veh.hazards", "Feux de détresse", "Hazard lights", "Les deux clignotants ensemble.", "Both indicators together.").AuVolant(),
                F("veh.interiorlight", "Lumière intérieure", "Interior light", "Éclaire l'habitacle.", "Lights up the cabin.").AuVolant(),
                F("veh.opendoors", "Ouvrir les portes", "Open the doors", "Toutes, avec le coffre et le capot.", "All of them, with the boot and the bonnet.")
                    .Verbe("Ouvrir", "Open").AuVolant(),
                F("veh.closedoors", "Fermer les portes", "Close the doors", "Toutes, avec le coffre et le capot.", "All of them, with the boot and the bonnet.")
                    .Verbe("Fermer", "Close").AuVolant(),
                F("veh.locks", "Verrouillage", "Locks", "Qui peut ouvrir ce véhicule.", "Who can open this vehicle.").AuVolant(),
                F("misc.radionext", "Avancer la radio", "Skip the radio forward", "En voiture : passe plus loin dans la musique. Ne change pas de station.", "In a car: skips further into the music. Does not change the station.").Verbe("Avancer", "Skip"),
            }},
            {"Dégâts, partie par partie", "Damage, part by part", true, {
                F("veh.damagebody", "Dégâts de la carrosserie", "Body damage", "Sa part de la force : tôle, vitres, phares, portes. 0 % : comme le jeu.",
                  "Its share of the strength: body, windows, lights, doors. 0%: like the game.")
                    .Unite("%").AuVolant().Allume("veh.damage"),
                F("veh.damageengine", "Dégâts du moteur", "Engine damage", "Sa part de la force. 0 % : comme le jeu. Trop haut, il lâche vite.",
                  "Its share of the strength. 0%: like the game. Too high, it gives out quickly.")
                    .Unite("%").AuVolant().Allume("veh.damage"),
                F("veh.damagewheels", "Dégâts des roues", "Wheel damage", "Leur part de la force, avec la suspension. 0 % : comme le jeu.",
                  "Their share of the strength, with the suspension. 0%: like the game.")
                    .Unite("%").AuVolant().Allume("veh.damage"),
            }},
            {"S'amuser", "Having fun", true, {
                F("veh.invisible", "Véhicule invisible", "Invisible vehicle", "Il est toujours là, mais on ne le voit plus.", "It is still there, but you cannot see it."),
                F("veh.nogravity", "Sans gravité", "No gravity", "Le véhicule flotte.", "The vehicle floats."),
                F("veh.handbrake", "Frein à main", "Handbrake", "Reste serré tant que c'est allumé.", "Stays on for as long as this is on."),
                F("veh.burnout", "Faire fumer les pneus", "Burnout", "Les roues patinent sur place.", "The wheels spin on the spot."),
                F("veh.steerbias", "Direction tordue", "Bent steering", "En dessous de 0 : tire d'un côté. Au-dessus : de l'autre.",
                  "Below 0: pulls to one side. Above: to the other.")
                    .Unite("", 1, 1).AuVolant().Neutre(),
                F("veh.alarm", "Alarme antivol", "Car alarm", "Met ou enlève l'alarme. Elle ne sonne pas tout de suite.", "Fits or removes the alarm. It does not go off at once.").AuVolant(),
                F("veh.fixtyres", "Réparer les pneus", "Fix the tyres", "Seulement les pneus.", "Only the tyres.").Verbe("Réparer", "Fix").AuVolant(),
                F("veh.bursttyres", "Crever les pneus", "Burst the tyres", "Tous d'un coup.", "All of them at once.").Verbe("Crever", "Burst").AuVolant(),
                F("veh.breakdoors", "Arracher les portes", "Rip off the doors", "Toutes d'un coup.", "All of them at once.").Verbe("Arracher", "Rip off").AuVolant(),
                F("veh.extinguish", "Éteindre le feu", "Put out the fire", "Si le véhicule brûle.", "If the vehicle is burning.").Verbe("Éteindre", "Put out").AuVolant(),
                F("veh.explode", "Faire exploser", "Blow up", "Le véhicule où tu es. Toi avec, sans « God mode ».", "The vehicle you are in. You too, without God mode.")
                    .Verbe("Exploser", "Blow up").AuVolant(),

            }},
            {"Liste et objets", "List and objects", true, {
                F("spawn.distance", "Distance devant moi", "Distance ahead of me", "Où apparaissent les véhicules et les personnages.", "Where vehicles and people appear.")
                    .Unite("m"),
                F("spawn.collectvehicles", "Ajouter les véhicules autour", "Add the vehicles around me", "Met dans la liste ceux qui n'y sont pas encore.",
                  "Puts the ones that are missing into the list.")
                    .Verbe("Ajouter", "Add"),
                F("spawn.objectcopy", "Un objet comme le plus proche", "An object like the nearest one", "Il apparaît devant toi.", "It appears in front of you.")
                    .Verbe("Apparaître", "Spawn"),
                F("spawn.ped", "Personnage : modèle de la liste", "Person: model from the list", "Pour essayer un modèle ajouté à la main dans la liste.",
                  "To try a model added to the list by hand.")
                    .Verbe("Apparaître", "Spawn"),
                F("spawn.object", "Objet : modèle de la liste", "Object: model from the list", "Pour essayer un modèle ajouté à la main dans la liste.",
                  "To try a model added to the list by hand.")
                    .Verbe("Apparaître", "Spawn"),
            }},
        }},
        {"teleport", "teleport", "Téléportation", "Teleport", "Aller n'importe où, et garder tes endroits préférés.", "Go anywhere, and keep your favourite places.", {
            {"Aller à", "Go to", false, {
                F("tp.waypoint", "Téléporter au point GPS", "Teleport to the GPS point", "Mets d'abord un point sur la carte du jeu. Ton véhicule vient avec toi.",
                  "Set a point on the game's map first. Your vehicle comes with you.")
                    .Verbe("Y aller", "Go"),
                F("teleport.tosecond", "Aller à l'autre héros", "Go to the other hero", "Jason ou Lucia, celui que tu ne joues pas.", "Jason or Lucia, whichever you are not playing.")
                    .Verbe("Y aller", "Go"),
                F("tp.clearwaypoint", "Enlever le point GPS", "Remove the GPS point", "Efface le point de la carte.", "Clears the point from the map.")
                    .Verbe("Enlever", "Remove"),
            }},
            {"Mes endroits", "My places", false, {
                F("tp.slot", "Endroit", "Place", "Neuf places, gardées d'une partie à l'autre.", "Nine slots, kept from one session to the next.")
                    .Avec("tp.save", "Garder ici", "Save here").Avec("tp.load", "Y aller", "Go"),
            }},
            {"Petits pas", "Small steps", false, {
                F("tp.step", "Longueur d'un pas", "Length of a step", "Pour les trois lignes suivantes.", "For the next three lines.").Unite("m").Bornes(1, 500, 1),
                F("tp.forward", "Un pas en avant", "One step forward", "Utile pour passer une porte ou un mur.", "Handy to get past a door or a wall.").Verbe("Avancer", "Forward"),
                F("tp.up", "Un pas vers le haut", "One step up", "Pour monter sur un toit.", "To get onto a roof.").Verbe("Monter", "Up"),
                F("tp.down", "Un pas vers le bas", "One step down", "Attention à ne pas passer sous le sol.", "Careful not to end up under the ground.").Verbe("Descendre", "Down"),
                F("tp.heading", "Direction", "Heading", "0 : nord. 90 : ouest. 180 : sud. 270 : est.", "0: north. 90: west. 180: south. 270: east.").Unite("°").Bornes(0, 359, 15),
            }},
            {"Coordonnées exactes", "Exact coordinates", true, {
                F("tp.x", "X", "X", "D'ouest en est.", "West to east.").Unite("", 1, 1).SansCurseur(),
                F("tp.y", "Y", "Y", "Du sud au nord.", "South to north.").Unite("", 1, 1).SansCurseur(),
                F("tp.z", "Z (hauteur)", "Z (height)", "Trop bas, tu passes sous le sol.", "Too low and you end up under the ground.").Unite("", 1, 1).SansCurseur(),
                F("tp.go", "Aller à ces coordonnées", "Go to these coordinates", "Tout droit, sans attendre que l'endroit soit chargé.",
                  "Straight there, without waiting for the place to load.")
                    .Verbe("Y aller", "Go"),
                F("tp.fill", "Recopier ma position", "Copy my position", "Dans X, Y et Z.", "Into X, Y and Z.").Verbe("Recopier", "Copy"),
                F("tp.streamed", "Y aller en chargeant l'endroit", "Go and load the place", "Le jeu fait le trajet lui-même.", "The game makes the trip itself.")
                    .Verbe("Y aller", "Go").Avec("tp.streamedstop", "Annuler", "Cancel"),
            }},
        }},
        {"meteo", "meteo", "Météo et heure", "Weather and time",
         "Un temps choisi ici gagne sur « Changements de temps » (launcher et F10) jusqu'à « Rendre la météo au jeu ».",
         "A weather picked here wins over the \"Weather\" setting (launcher and F10) until you give it back to the game.", {
            {"Météo", "Weather", false, {
                F("weather.type", "Temps qu'il fait", "Weather", "Choisis dans la liste : il change tout de suite, et reste jusqu'à « Rendre la météo au jeu ».",
                  "Pick one from the list: it changes at once, and stays until \"Give the weather back to the game\".")
                    .Avec("weather.random", "Au hasard", "Random"),
                F("weather.freeze", "Garder ce temps", "Keep this weather", "Le ciel se fige : il ne bouge plus du tout, tant que c'est coché.",
                  "The sky freezes: it no longer moves at all, for as long as this is ticked."),
                F("weather.smooth", "Changer en douceur", "Change gently", "Le ciel glisse vers le temps choisi en 15 secondes.", "The sky slides to the chosen weather in 15 seconds."),
                F("weather.clear", "Rendre la météo au jeu", "Give the weather back to the game", "Le temps change de nouveau tout seul. « Garder ce temps » s'éteint.",
                  "The weather changes by itself again. \"Keep this weather\" turns off.")
                    .Verbe("Rendre", "Give back"),
                F("weather.rhythm", "Changements de temps", "Weather changes",
                  "Tous les combien le temps change tout seul. 100 % : comme le jeu ; 300 % : trois fois plus souvent. Le même réglage que dans F10.",
                  "How often the weather changes by itself. 100%: like the game; 300%: three times as often. The same setting as in F10.")
                    .Unite("%"),
                F("weather.wet", "Pluie et orages", "Rain and storms", "Leur part du temps qu'il fait. 100 % : comme le jeu ; 200 % : deux fois plus. Les missions gardent leur temps.",
                  "Their share of the weather. 100%: like the game; 200%: twice as much. Missions keep their own weather.")
                    .Unite("%"),
            }},
            {"Heure", "Time", false, {
                F("time.hour", "Heure", "Hour", "L'heure du jeu en ce moment, de 0 à 23.", "The game's time right now, from 0 to 23.")
                    .Unite("h").Avec("time.minus1", "− 1 h", "− 1 h").Avec("time.plus1", "+ 1 h", "+ 1 h"),
                F("time.minute", "Minutes", "Minutes", "De 0 à 59.", "From 0 to 59.").Unite("min").Bornes(0, 59, 1),
                F("time.preset", "Moment de la journée", "Time of day", "Saute directement à ce moment.", "Jumps straight to that moment."),
                F("time.pause", "Arrêter l'heure", "Stop the clock", "Il fait toujours la même heure.", "It is always the same time."),
                F("time.clockspeed", "Vitesse du temps qui passe", "Speed of passing time", "1 : normale. 10 : les journées passent dix fois plus vite.",
                  "1: normal. 10: days go by ten times faster.")
                    .Unite("×", 1, 1).Neutre(),
                F("time.sync", "À l'heure de l'ordinateur", "Same time as the computer", "Le jeu suit l'heure qu'il est chez toi.", "The game follows the time where you are."),
            }},
            {"Vitesse du jeu", "Game speed", false, {
                F("time.holdscale", "Ralenti", "Slow motion", "Allume la vitesse du jeu choisie juste en dessous.", "Turns on the game speed chosen just below."),
                F("time.scale", "Vitesse du jeu", "Game speed", "100 % : normale. 30 % : un vrai ralenti de film.", "100%: normal. 30%: proper film slow motion.")
                    .Unite("%", 100).Allume("time.holdscale").Neutre(),
            }},
            {"Pluie et vent", "Rain and wind", true, {
                F("weather.hold", "Redemander ce temps sans arrêt", "Keep asking for this weather", "À essayer si une mission change quand même le temps que tu as choisi.",
                  "Try it if a mission still changes the weather you picked."),
                F("weather.rain", "Pluie", "Rain", "0 % : sec. 100 % : très forte. Peut ne rien faire.", "0%: dry. 100%: very heavy. May do nothing.").Unite("%", 100),
                F("weather.wind", "Force du vent", "Wind strength", "Peut ne rien faire.", "May do nothing.").Unite("km/h", 3.6f).Bornes(0, 43, 1),
                F("weather.winddir", "Direction du vent", "Wind direction", "De 0 à 360 degrés.", "From 0 to 360 degrees.").Unite("°", 57.29578f).Bornes(0, 360, 15),
            }},
            {"Caméra et écran", "Camera and screen", true, {
                F("misc.camshake", "Secouer la caméra", "Shake the camera", "0 : pas du tout. 5 : très fort.", "0: not at all. 5: very hard.").Unite("", 1, 2).Neutre()
                    .Avec("misc.stopshake", "Arrêter", "Stop"),
                F("misc.tcstrength", "Force du filtre de couleurs", "Colour filter strength", "Seulement quand le jeu a mis un filtre (rêve, drogue, sous l'eau). 1 : normale.", "Only while the game has a filter on (dream, drugs, underwater). 1: normal.").Unite("", 1, 1).Neutre(),
                F("misc.clearfx", "Enlever les effets d'écran", "Remove screen effects", "Flou, couleurs, ivresse : tout s'arrête.", "Blur, colours, drunkenness: it all stops.")
                    .Verbe("Enlever", "Remove"),
            }},
        }},
        {"argent", "argent", "Argent et objets", "Money and items", "Ton argent, le gilet pare-balles, les soins, les outils, et ce que tu débloques.",
         "Your money, body armour, health items, tools, and what you unlock.", {
            {"Argent", "Money", false, {
                F("money.show", "Mon argent", "My money", "Ce que tu as en poche, puis sur BuckMe.", "What you have in your pocket, then on BuckMe.").Verbe("Voir", "Show").Unite("$"),
                F("money.ou", "Où va l'argent", "Where the money goes", "BuckMe : l'appli du téléphone, le même compte pour Jason et Lucia. En poche : le héros que tu joues.",
                  "BuckMe: the phone app, one account for Jason and Lucia. My pocket: the hero you are playing."),
                F("money.amount", "Montant", "Amount", "Clique le nombre, tape la somme, Entrée ; puis choisis ce que tu en fais.",
                  "Click the number, type the sum, Enter; then pick what to do with it.")
                    .Unite("$").SansCurseur().Avec("money.add", "Donner", "Give").Avec("money.remove", "Enlever", "Take away").Avec("money.set", "Mettre à", "Set to"),
                F("money.1k", "Donner d'un clic", "Give in one click", "Ajoute à ton argent la somme écrite sur le bouton.", "Adds the sum on the button to your money.")
                    .Verbe("1 000 $", "$1,000").Avec("money.10k", "10 000 $", "$10,000").Avec("money.100k", "100 000 $", "$100,000").Avec("money.1m", "1 000 000 $", "$1,000,000"),
                F("money.nolimit", "Argent sans limite", "No money limit",
                  "En poche et sur BuckMe. Garde-la cochée : sans elle ou sans ce menu, le jeu remet ses limites en rechargeant.",
                  "Pocket and BuckMe. Keep it ticked: without it or without this menu, the game puts its limits back when it loads."),
                F("money.full", "Argent toujours plein", "Money always full",
                  "Poche et BuckMe remontent dès que tu dépenses : au maximum, ou sans limite, à ta plus grosse somme depuis que c'est coché.",
                  "Pocket and BuckMe fill up as you spend: to the maximum, or with no limit, to your largest sum since you ticked it."),
                F("money.passer", "Mettre ce montant sur un passant", "Put this amount on someone",
                  "« Donner » le fait tout seul si le jeu refuse. La somme va sur la personne la plus proche : dépouille-la.",
                  "\"Give\" does it by itself if the game refuses. The money goes on the nearest person: rob them.")
                    .Verbe("Mettre", "Put"),
            }},
            {"Outils à débloquer", "Tools to unlock", false, {
                F("tool.cloner", "Cloneur de clés", "Key cloner", "Coche pour le débloquer. La case montre toujours ce que dit le jeu.", "Tick to unlock it. The box always shows what the game says."),
                F("tool.snapgun", "Pistolet à crocheter", "Lock pick gun", "Coche pour le débloquer.", "Tick to unlock it."),
                F("tool.slimjim", "Tige pour ouvrir les portières", "Slim jim (opens car doors)", "Coche pour la débloquer.", "Tick to unlock it."),
                F("tool.cutoff", "Disqueuse", "Cut-off saw", "Coche pour la débloquer.", "Tick to unlock it."),
                F("tool.jammer", "Brouilleur de sachets d'encre", "Dye pack jammer", "Coche pour le débloquer.", "Tick to unlock it."),
                F("tool.all", "Les cinq d'un coup", "All five at once", "Débloque tous les outils de cette partie.", "Unlocks every tool in this part.").Verbe("Débloquer", "Unlock"),
            }},
            {"Objets à prendre", "Items to take", false, {
                F("tool.carry", "Jumelles, lampe, pied-de-biche…", "Binoculars, flashlight, crowbar…", "Choisis un objet dans la liste, puis « Prendre ».",
                  "Pick an item from the list, then \"Take\".")
                    .Avec("tool.give", "Prendre", "Take"),
                F("care.armor", "Gilet pare-balles", "Body armour", "Un vrai gilet sur toi, protection pleine. Pour en choisir un autre : page Apparence.",
                  "A real vest on you, full protection. To pick another one: Looks page.")
                    .Verbe("Mettre", "Wear")
                    .Avec("care.armoroff", "Enlever", "Take off"),
                F("care.pick", "Trousses, Zombix, adrénaline…", "Health kits, Zombix, adrenaline…", "Choisis un soin, puis « Prendre » : tu en as le plus que le jeu permet.",
                  "Pick a health item, then \"Take\": you get as many as the game allows.")
                    .Avec("care.take", "Prendre", "Take"),
                F("care.health", "Tous les soins", "All health items", "Toute la liste, au maximum. La nourriture, elle, se mange sur place : le jeu n'en garde pas sur toi.",
                  "The whole list, to the maximum. Food is eaten on the spot: the game keeps none on you.")
                    .Verbe("Prendre", "Take"),
                F("tool.pick", "Parachute, tournevis, scanner…", "Parachute, screwdriver, scanner…", "Choisis un outil, puis « Prendre » : tu en as le plus que le jeu permet.",
                  "Pick a tool, then \"Take\": you get as many as the game allows.")
                    .Avec("tool.take", "Prendre", "Take"),
                F("tool.items", "Tous ces outils", "All of these tools", "Toute la liste, au maximum, sauf ceux dont le nom n'est pas connu.",
                  "The whole list, to the maximum, except those whose name is not known.")
                    .Verbe("Prendre", "Take"),
            }},
            {"Déblocages", "Unlocks", false, {
                F("unlock.cheats", "Codes de triche du jeu", "The game's own cheat codes", "Débloque les 61 codes. Rien ne s'allume tout seul. Pour les refermer : « Remettre comme avant », avant de quitter le jeu.",
                  "Unlocks all 61 codes. Nothing turns on by itself. To lock them again: \"Put back as before\", before you quit the game.")
                    .Verbe("Débloquer", "Unlock"),
                F("unlock.races", "Courses et défis de course", "Races and race challenges",
                  "Débloque les 17. Pour les refermer : « Remettre comme avant », avant de quitter le jeu.",
                  "Unlocks all 17. To lock them again: \"Put back as before\", before you quit the game.")
                    .Verbe("Débloquer", "Unlock"),
                F("unlock.undo", "Remettre comme avant", "Put back as before",
                  "Reprend les déblocages, les outils et les soins ajoutés depuis le lancement. L'argent, le gilet, les jumelles… restent.",
                  "Takes back the unlocks, tools and health items added since the game started. Money, body armour, binoculars… stay.")
                    .Verbe("Remettre", "Restore"),
            }},
        }},
        {"apparence", "apparence", "Apparence", "Looks", "Ton corps, tes vêtements, ton allure.", "Your body, your clothes, your style.", {
            {"James Lee", "James Lee", false, {
                F("james.wear", "L'allure de James Lee", "James Lee's look", "Cheveux rouges en frange, sans barbe, sweat clair, pantalon rose, collier, baskets blanches. La tête ne change pas.",
                  "Red hair with a fringe, no beard, light sweatshirt, pink trousers, necklace, white sneakers. The head stays the same.")
                    .Verbe("Mettre", "Wear"),
                F("look.james", "Toujours cette allure", "Always this look", "Remise au début de la partie et quand le jeu te rhabille. Pour tes habits : décoche avant de quitter, et dans le launcher.",
                  "Put back when the game starts and when it re-dresses you. For your own clothes: untick before you quit, and in the launcher."),
                F("james.hair", "Coiffure", "Haircut", "Les franges d'abord, comme sur le dessin.", "Fringes first, as in the drawing."),
                F("james.tint", "Teinte des cheveux", "Hair tint", "Les rouges foncés d'abord, puis les autres rouges et les roses.", "Dark reds first, then the other reds and the pinks."),
                F("james.top", "Haut", "Top", "Sweats et sweats à capuche. Il remplace la chemise et la veste.", "Sweatshirts and hoodies. Replaces the shirt and the jacket."),
                F("james.pants", "Pantalon", "Trousers", "Le chino rose d'abord.", "The pink chinos first."),
                F("james.necklace", "Collier", "Necklace", "Les perles d'abord.", "Pearls first."),
                F("james.shoes", "Chaussures", "Shoes", "Les baskets blanches d'abord.", "White sneakers first."),
                F("james.face", "Visage", "Face", "Après le tien, des visages de passants du jeu : aucun n'est James Lee. « Pas ici » : il se met tout seul dès qu'il arrive.",
                  "After yours, faces of passers-by from the game: none is James Lee. \"Not here\": it goes on by itself once it comes."),
                F("james.keepface", "Garder ce visage", "Keep this face", "Le bouton « L'allure de James Lee » et la case mettront celui-là. Sinon, ils ne touchent pas à la tête.",
                  "The \"James Lee's look\" button and the box will use this one. Otherwise they leave the head alone.")
                    .Verbe("Garder", "Keep"),
                F("james.brows", "Sourcils", "Eyebrows", "Ceux du visage, ou d'autres. Les plus droits d'abord.", "Those of the face, or others. The straightest first."),
                F("james.browtint", "Teinte des sourcils", "Eyebrow tint", "Les plus sombres d'abord, comme sur le dessin.", "The darkest first, as in the drawing."),
                F("james.save", "Garder ce look", "Save this look", "Ce que tu portes maintenant devient le look de « Toujours cette allure ».", "What you wear now becomes the look of \"Always this look\".")
                    .Verbe("Garder", "Save"),
                F("james.back", "Tout comme avant", "Everything as before", "À faire avant de quitter : rend visage, cheveux et habits. Le teint, lui, ne change qu'au prochain lancement.",
                  "Do it before you quit: gives back face, hair and clothes. The skin tone only changes at the next launch.")
                    .Verbe("Remettre", "Restore"),
            }},
            {"Vêtements et coiffure", "Clothes and hair", false, {
                F("look.part", "Partie", "Part", "Cheveux, haut, pantalon, chaussures… Celles que tu portes sont en premier.",
                  "Hair, top, trousers, shoes… The ones you wear come first.")
                    .Avec("look.off", "Enlever", "Take off"),
                F("look.item", "Modèle", "Item", "Choisis, puis « Mettre ».", "Pick one, then \"Wear\".").Avec("look.wear", "Mettre", "Wear"),
                F("look.state", "Variante", "Variant", "Couleur ou motif, quand le modèle en a plusieurs.", "Colour or pattern, when the item has several."),
                F("look.back", "Cette partie comme avant", "This part as before", "Remet ce que tu portais là.", "Puts back what you had there.").Verbe("Remettre", "Restore"),
                F("look.allback", "Tout comme avant", "Everything as before", "À faire avant de quitter : annule tes changements d'apparence. Le teint, lui, ne change qu'au prochain lancement.",
                  "Do it before you quit: undoes your look changes. The skin tone only changes at the next launch.")
                    .Verbe("Remettre", "Restore"),
            }},
            {"Corps", "Body", false, {
                F("corps.muscles", "Muscles", "Muscles", "0 : aucun. 10 : le plus musclé. Le changement se voit tout de suite.", "0: none. 10: the most muscular. You see the change right away.").Direct(),
                F("corps.graisse", "Graisse", "Fat", "-10 : très maigre. 0 : normal. 10 : très gros.", "-10: very thin. 0: normal. 10: very fat.").Direct(),
                F("corps.figer", "Figer ce corps", "Freeze this body", "Le jeu n'y touche plus : il revient après un chargement, et d'une partie à l'autre. Jason et Lucia ont chacun le leur.",
                  "The game no longer changes it: it comes back after a loading, and in the next session. Jason and Lucia each have their own."),
                F("corps.avant", "Corps d'avant", "Body as before", "Rend le corps que le jeu lui avait donné. À faire avant de quitter si tu ne veux rien garder.",
                  "Gives back the body the game had given. Do it before you quit if you do not want to keep anything.")
                    .Verbe("Remettre", "Restore"),
                F("body.pick", "Carrure", "Build", "Plus ou moins musclé, plus ou moins gros. Les plus proches du tien d'abord.",
                  "More or less muscle, more or less weight. Those closest to yours first.")
                    .Avec("body.wear", "Prendre", "Take").Avec("body.back", "Le mien", "Mine"),
            }},
            {"Allure", "Style", false, {
                F("body.walk", "Démarche", "Way of walking", "Comment tu marches.", "How you walk.").Neutre(),
                F("body.mood", "Humeur", "Mood", "Comment tu te tiens.", "How you carry yourself.").Neutre(),
                F("body.drunk", "Ivresse", "Drunkenness", "0 % : sobre.", "0%: sober.").Unite("%", 100).Neutre(),
                F("body.wet", "Mouillé", "Wet", "0 % : sec.", "0%: dry.").Unite("%", 100).Neutre(),
                F("player.sweat", "Sueur", "Sweat", "0 % : aucune.", "0%: none.").Unite("%").Neutre(),
                F("body.dirt", "Saleté et blessures", "Dirt and wounds", "De 0 (propre) à 3.", "From 0 (clean) to 3.").Neutre(),
                F("body.wash", "Se laver", "Wash", "Plus de saleté, de sang ni d'eau.", "No more dirt, blood or water.").Verbe("Laver", "Wash"),
                F("body.voice", "Volume de la voix", "Voice volume", "1 : normal. 0 : muet.", "1: normal. 0: silent.").Unite("×", 1, 2).Neutre(),
            }},
            {"Visibilité", "Visibility", false, {
                F("player.invisible", "Invisible", "Invisible", "On ne te voit plus du tout.", "You cannot be seen at all."),
                F("player.alpha", "Opacité", "Opacity", "100 % : normal. Plus bas : transparent.", "100%: normal. Lower: see-through.").Unite("%", 100.0f / 255.0f).Bornes(0, 100, 5).Neutre(),
            }},
            {"Dépannage", "Troubleshooting", true, {
                F("look.read", "Relire ce que je porte", "Read again what I wear", "Si les listes ne correspondent plus.", "If the lists no longer match.").Verbe("Relire", "Read"),
                F("body.read", "Relire mon corps", "Read my body again", "Si la liste des carrures est vide.", "If the list of builds is empty.").Verbe("Relire", "Read"),
                F("player.clean", "Enlever le sang et l'eau", "Remove blood and water", "Sans toucher à la saleté.", "Leaves the dirt alone.").Verbe("Enlever", "Remove"),
                F("player.model", "Changer de personnage", "Change character", "Prend le modèle choisi dans Véhicules. Peut ne rien faire, ou bloquer.",
                  "Uses the model picked in Vehicles. May do nothing, or get stuck.")
                    .Verbe("Changer", "Change"),
            }},
        }},
        {"reglages", "reglages", "Réglages du menu", "Menu settings", "La taille, la transparence, et tout éteindre.", "Size, transparency, and turning everything off.", {
            {"Tout remettre", "Reset", false, {
                F("menu.alloff", "Tout éteindre", "Turn everything off", "Éteint tout et remet les valeurs d'avant. Restent : argent, limites enlevées, armes, outils, déblocages, allure.",
                  "Turns everything off, earlier values back. What stays: money, lifted money limits, weapons, tools, unlocks, and your look.")
                    .Verbe("Tout éteindre", "Turn all off"),
            }},
#include "hnh_aides_reglages.inc"
            {"Fenêtre", "Window", false, {
                F("menu.taille", "Taille", "Size", "100 % : normale.", "100%: normal.").Unite("%").Bornes(70, 150, 5).Direct(),
                F("menu.opacite", "Opacité du fond", "Background opacity", "100 % : le jeu ne se voit plus derrière.", "100%: the game no longer shows behind.")
                    .Unite("%").Bornes(40, 100, 5).Direct(),
                F("menu.etat", "Position et vitesse en haut", "Position and speed at the top", "La petite ligne grise du titre.", "The small grey line in the title bar."),
                F("menu.essais", "Montrer les options à l'essai", "Show trial options", "Celles qui n'ont pas encore fait leurs preuves en jeu.",
                  "Those that have not proven themselves in the game yet."),
            }},
            {"Pour les curieux", "For the curious", true, {
                F("menu.rythme", "Rappel des options allumées", "How often options repeat", "Tous les combien une option allumée est redemandée au jeu.",
                  "How often an option that is on is asked for again.")
                    .Unite("ms").Bornes(250, 5000, 50),
                F("menu.fonctions", "Écrire la liste des fonctions", "Write the list of functions", "Dans shvi.log, avec ce qui marche dans cette version.",
                  "Into shvi.log, with what works in this version.")
                    .Verbe("Écrire", "Write"),
                F("item.log", "Écrire ce que je porte", "Write what I carry", "Argent, outils, soins et munitions, dans shvi.log.",
                  "Money, tools, health items and ammo, into shvi.log.")
                    .Verbe("Écrire", "Write"),
                F("misc.logpos", "Écrire ma position", "Write my position", "Dans shvi.log.", "Into shvi.log.").Verbe("Écrire", "Write"),
                F("misc.logmodel", "Écrire mon modèle", "Write my model", "Et celui du véhicule, dans shvi.log.", "And the vehicle's, into shvi.log.").Verbe("Écrire", "Write"),
                F("misc.character", "Écrire le personnage joué", "Write who I am playing", "Dans shvi.log.", "Into shvi.log.").Verbe("Écrire", "Write"),
                F("misc.probe", "Écrire l'état du joueur", "Write the player's state", "Beaucoup de mesures, dans shvi.log.", "Many readings, into shvi.log.")
                    .Verbe("Écrire", "Write"),
                F("misc.counts", "Compter ce qui est autour", "Count what is around", "Personnages, véhicules et objets, dans shvi.log.", "People, vehicles and objects, into shvi.log.")
                    .Verbe("Écrire", "Write"),
                F("spawn.charlist", "Écrire les personnages disponibles", "Write which characters exist", "Ceux de l'histoire que le jeu connaît ici, dans shvi.log.",
                  "Those of the story that the game knows here, into shvi.log.")
                    .Verbe("Écrire", "Write"),
                F("spawn.charinfo", "Écrire où est le personnage", "Write where the character is", "Celui que tu as fait apparaître, dans shvi.log.",
                  "The one you spawned, into shvi.log.")
                    .Verbe("Écrire", "Write"),
            }},
        }},
    };
    return volets;
}

}  // namespace trainer::hnh
