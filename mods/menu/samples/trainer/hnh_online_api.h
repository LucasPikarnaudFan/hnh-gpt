// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la seule frontiere entre le jeu (menu de mods, C++) et le reseau (bibliotheque Rust `hnh_online.dll`). Version 2 (1.17).
// Petit-boutiste, tailles fixes, aucun pointeur dans les donnees. Tous les appels rendent tout de suite : le reseau vit sur ses propres fils.
// Toute valeur recue est verifiee par le reseau AVANT d'arriver ici (nombres finis, bornes, place de l'envoyeur) ; le jeu verifie encore.
#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

#define HNH_ONLINE_VERSION 2u // une 1.16 (1) et une 1.17 (2) ne jouent pas ensemble : le reseau le voit au premier mot, et dit au joueur qui met a jour
#define HNH_JOUEURS 4u        // places 0 a 3. Une place ne change jamais de toute la partie ; l'hote est un role : hnh_online_place_hote()
#define HNH_VEHICULES 32u     // vehicules partages au plus
#define HNH_CODE_MAX 512u

enum HnhPhase { HNH_COUPE = 0, HNH_OUVRE = 1, HNH_HOTE = 2, HNH_REJOINT = 3, HNH_DEDANS = 4, HNH_PERDU = 5 };

enum HnhDrapeau {             // HnhEtat.drapeaux
  HNH_VIVANT = 1 << 0, HNH_MARCHE = 1 << 1, HNH_COURT = 1 << 2, HNH_SPRINTE = 1 << 3, HNH_ACCROUPI = 1 << 4, HNH_SAUTE = 1 << 5,
  HNH_TOMBE = 1 << 6, HNH_NAGE = 1 << 7, HNH_VISE = 1 << 8, HNH_TIRE = 1 << 9, HNH_FRAPPE = 1 << 10, HNH_RECHARGE = 1 << 11,
  HNH_ENTRE = 1 << 12, HNH_SORT = 1 << 13, HNH_EN_MISSION = 1 << 14, HNH_PAUSE = 1 << 15
};

typedef struct HnhEtat {      // un joueur, 20 a 30 fois par seconde ; perdu, il est remplace par le suivant
  uint32_t temps_ms;          // l'instant decrit, a l'horloge du jeu d'ici, en ecrivant comme en lisant : maintenant - temps_ms = l'age
  uint32_t drapeaux;
  float pos[3], vitesse[3];
  float cap;                  // degres
  float vise[3];              // le point vise, si HNH_VISE
  uint64_t modele;            // le personnage
  uint32_t arme;
  uint16_t sante, armure;     // sur 1000
  uint32_t vehicule;          // numero partage ; 0 : a pied. En lisant : ce que l'hote a accorde, quoi que l'autre ecrive
  int32_t siege;              // -1 : au volant
} HnhEtat;

// Un vehicule partage. Il a toujours un proprietaire, et un seul, le meme chez tous : celui qui conduit ; vide, le dernier qui l'a conduit ; parti,
// l'hote. Le reseau de l'hote le decide et le dit a tous, dans l'ordre des sieges : le jeu ne le devine pas, il le lit dans `fait_foi`. Pendant qu'il
// change de main, la derniere pose connue reste rendue : jamais de trou, jamais deux poses. `fait_foi` est ma place et mon jeu n'a plus cette voiture
// (il l'a oubliee, trop loin) : cette pose est sa derniere place connue ; la remettre la si je reviens, et ne rien envoyer d'autre.
typedef struct HnhVehicule {
  uint32_t temps_ms, numero;
  uint64_t modele;
  float pos[3], orientation[4], vitesse[3], rotation[3];
  float volant, gaz, frein;   // -1 a 1
  uint16_t moteur, caisse;    // sur 1000
  uint32_t drapeaux;          // 1 moteur allume, 2 phares, 4 klaxon, 8 sirene, 16 detruit
  uint32_t fait_foi;          // en lisant : la place du proprietaire. En ecrivant : ignore, seul le proprietaire est ecoute
} HnhVehicule;

enum HnhSorte { HNH_EV_COUP = 1, HNH_EV_TIR = 2, HNH_EV_DEGATS = 3, HNH_EV_MORT = 4, HNH_EV_MONTER = 5, HNH_EV_DESCENDRE = 6, HNH_EV_METEO = 7,
                HNH_EV_HEURE = 8, HNH_EV_MISSION = 9, HNH_EV_MESSAGE = 10, HNH_EV_ARRIVEE = 11, HNH_EV_DEPART = 12, HNH_EV_RECHERCHE = 13 };
// MONTER : l'invite demande (a l'hote, quoi que dise `vers`), le jeu de l'hote repond (accorde : a tous ; refuse : a lui seul). a = modele, numero = 1 a 32,
//   b = siege + 128 | joueur << 8 | passagers << 16 | reponse << 24 | accorde << 25. DESCENDRE : soi-meme, a tous, siege -100.
// ARRIVEE : de = qui arrive. Si c'est moi : j'entre, ou je reviens d'une coupure de plus de 4 s ; tout ce que mon jeu savait est a oublier.
// DEGATS : a la victime seule, a >> 32 = 1 (un coup, 30 m au plus) ou 2 (une balle, 600 m au plus), force sur 1000 de sante.
// METEO, HEURE : l'hote seul ; redits a qui arrive.
// RECHERCHE (1.16.1) : numero = etoiles 0 a 5 ; a = 0 : un joueur a son maitre ; a = 1 : le maitre a ceux qui dependent de lui, jamais redit ; b = suite.
typedef struct HnhEvenement { // arrive toujours, dans l'ordre, une seule fois
  uint32_t sorte, de, vers;   // places ; vers = 0xFFFFFFFF : tout le monde
  uint32_t numero;            // vehicule, arme ou temps, selon la sorte
  float pos[3], force;
  uint64_t a, b;
} HnhEvenement;

uint32_t hnh_online_version(void);
int32_t hnh_online_heberger(void);                                  // 0 : parti ; la phase et le code viennent ensuite
int32_t hnh_online_code(char* texte, uint32_t taille);              // le code a donner a ses amis ; rend sa longueur, 0 : pas encore
int32_t hnh_online_rejoindre(const char* code);
void hnh_online_quitter(void);
// Facultatif 1.17. Le jeu se ferme : comme quitter, et rend la main quand tout est dit, ou au bout de `ms_au_plus` (2000 au plus). 1 : tout est dit, ou
// pas de partie ; 0 : le temps a manque. Un hote confie d'abord la partie a un ami. A appeler hors du fil du jeu.
int32_t hnh_online_fermer(uint32_t ms_au_plus);
uint32_t hnh_online_phase(void);                                    // a chaque image ; 10 minutes sans aucun appel (menu Pause compris), et tout se ferme
uint32_t hnh_online_place(void);                                    // la mienne
uint32_t hnh_online_presents(void);                                 // un bit par place
uint32_t hnh_online_ping_ms(uint32_t place);
// Facultatif 1.17. La place de celui qui tient la partie ; 0xFFFFFFFF : pas en ligne. 0 a l'ouverture. Quand elle change, tout reste : les places, les
// voitures, les sieges, l'heure. Seule la rue change : c'est celle du nouvel hote. Une ancienne bibliotheque n'a pas cette fonction : la place 0.
uint32_t hnh_online_place_hote(void);
/* Facultatif 1.15.7. 0xffffffff = inconnu. Bits 0..23 âge, 24 extrapolation, 25 prédiction épuisée. */
uint32_t hnh_online_age_etat_ms(uint32_t place);
/* Facultatif 1.15.9. Ce qui ralentit nos envois ; 0 : rien. Bits 0..7 : deux par place, 0 rythme normal, 3 le plus lent (la place de l'hote
   chez un invite). Bits 8..15 : combien de fois le relais a dit qu'il freinait ce PC, depuis leur derniere liaison.
   1.16. Bits 16..19, dits quand le bit 31 l'est : les joueurs dont la version sait partager la foule (l'hote les connait tous, un invite ne
   connait que l'hote). */
uint32_t hnh_online_freins(void);
void hnh_online_envoyer_etat(const HnhEtat*);
void hnh_online_envoyer_vehicule(const HnhVehicule*);
// 0 : il partira. Refuse : -1 pas en ligne, -2 hors bornes, -3 trop d'evenements (400 d'un coup, puis 200 par seconde), -4 reserve a l'hote
// ou dit pour un autre, -5 personne a cette place, -6 trop loin, -7 trop de degats, -10 panne.
int32_t hnh_online_envoyer_evenement(const HnhEvenement*);
int32_t hnh_online_lire_etat(uint32_t place, HnhEtat* lisse);       // lisse et en retard de 20 a 40 ms sur une bonne ligne ; 0 : rien de frais
int32_t hnh_online_lire_vehicules(HnhVehicule* liste, uint32_t au_plus);
int32_t hnh_online_evenement(HnhEvenement* suivant);                // 1 : il y en avait un
int32_t hnh_online_statut(char* texte, uint32_t taille, int32_t anglais);

// ---- Le monde partage (1.16) : les passants et la circulation. Facultatif : une ancienne bibliotheque n'a pas ces trois fonctions ----
// Chaque joueur a un MAITRE : l'hote ou un ancien, s'il est assez pres de lui, ou lui-meme. Le maitre laisse vivre la foule de son jeu et la decrit ; ceux
// qui dependent de lui coupent la leur et montrent la sienne. Loin des autres, chacun est son propre maitre et rien ne change.
#define HNH_MONDE_MAX 160u    // entites decrites au plus par un maitre
#define HNH_MONDE_LIRE 96u    // entites rendues au plus a celui qui les montre

enum HnhGenreMonde { HNH_G_PIETON = 1, HNH_G_VEHICULE = 2, HNH_G_ANIMAL = 3 };
enum HnhDrapeauMonde {        // HnhMonde.drapeaux
  HNH_W_MORT = 1 << 0, HNH_W_MARCHE = 1 << 1, HNH_W_COURT = 1 << 2, HNH_W_SPRINTE = 1 << 3, HNH_W_FUIT = 1 << 4, HNH_W_PEUR = 1 << 5,
  HNH_W_AU_SOL = 1 << 6, HNH_W_VISE = 1 << 7, HNH_W_TIRE = 1 << 8, HNH_W_BAGARRE = 1 << 9, HNH_W_MISSION = 1 << 10, HNH_W_POLICE = 1 << 11,
  HNH_W_MOTEUR = 1 << 12, HNH_W_PHARES = 1 << 13, HNH_W_SIRENE = 1 << 14, HNH_W_EPAVE = 1 << 15, HNH_W_GARE = 1 << 16 };

typedef struct HnhMonde {     // un passant, un animal ou une voiture du maitre ; 72 octets
  uint32_t temps_ms;          // en lisant : l'instant decrit, a l'horloge du jeu d'ici. En ecrivant : l'instant de la lecture dans le jeu
  uint16_t numero;            // 1 a 65535, choisi par le maitre ; le meme tant que l'entite vit, pas repris avant une minute
  uint8_t genre;              // HnhGenreMonde
  uint8_t maitre;             // en lisant : la place de celui qui la fait vivre. En ecrivant : ignore
  uint64_t modele;
  float pos[3], vitesse[3];
  float cap, tangage, roulis; // degres ; tangage et roulis : vehicule seulement
  uint32_t drapeaux;          // HnhDrapeauMonde
  uint32_t arme;              // en main ; 0 : rien. Vehicule (1.16.1) : l'etat de ses degats (hnh_online_degats.hpp) ; 0 : intact ou inconnu
  uint32_t habit;             // pieton : graine de tenue ; vehicule (1.16.1) : sa version, couleur et pieces (HNH_GARAGE_VERSION) ; 0 : inconnu
  uint16_t dans;              // pieton : le numero du vehicule de cette liste ou il est assis ; 0 : a pied
  int16_t siege;              // -1 : au volant
  uint16_t sante;             // sur 1000
  uint16_t cible;             // qui il vise : 0 a 3, un joueur ; 0xFFFF, personne
} HnhMonde;

// Quatre bits par place : le maitre de la place 0 dans les bits 0 a 3, et ainsi de suite ; 15 : pas encore connu.
uint32_t hnh_online_maitres(void);
// Toute ma foule, cinq a dix fois par seconde. Une entite absente de la liste deux fois de suite n'existe plus. n = 0 : je n'ai plus rien a montrer.
// 0 : pris (rien ne part si personne ne depend de moi) ; -1 : pas en ligne ; -2 : une valeur hors bornes, toute la liste est ignoree.
int32_t hnh_online_envoyer_monde(const HnhMonde* liste, uint32_t n);
// La foule de mon maitre, lissee comme les joueurs ; 0 si je suis mon propre maitre. Une voiture vient toujours avant ses occupants.
int32_t hnh_online_lire_monde(HnhMonde* liste, uint32_t au_plus);

// ---- Un seul monde, a la taille du plus petit PC (1.17) ----
// Ce qu'un PC peut montrer de la foule. Chacun dit le sien ; le maitre reduit SA rue au plus petit de ceux qui la partagent.
typedef struct HnhBudget { uint16_t pietons, roulent, garees, betes; } HnhBudget;
// Ce que ce PC peut montrer ; une fois par seconde. Seul un changement voyage. Tout a zero : rien de dit, ce PC ne compte pas encore.
void hnh_online_dire_budget(const HnhBudget* mien);
// Le plus petit, sorte par sorte, de ceux qui partagent ma rue (le meme maitre que moi), moi compris. Rend combien nous sommes, 2 a 4 ; 0 : je suis
// seul, et `commun` est le mien. -1 : pas en ligne, `commun` ne change pas. Ne compte pas un PC qui n'a encore rien dit, ni celui dont le jeu se tait
// depuis deux secondes (chargement, pause, panne) : il compte de nouveau des qu'il reparle.
int32_t hnh_online_budget(HnhBudget* commun);
// Les numeros (HnhMonde.numero) de la foule de mon maitre que mon jeu montre vraiment ; une fois par seconde, n = 0 compris. HNH_MONDE_LIRE au plus.
// 0 : pris ; -1 : pas en ligne ; -2 : hors bornes, rien n'est pris. Seul un changement voyage.
int32_t hnh_online_dire_montre(const uint16_t* numeros, uint32_t n);
// Chez le maitre : ce que cette place montre de MA foule, tries, sans double. Rend combien il y en a, `au_plus` ecrits. -1 : pas encore dit, ou cette
// place ne montre pas ma foule. Elle a pu changer de maitre et revenir : elle le redit alors d'elle-meme.
int32_t hnh_online_montre(uint32_t place, uint16_t* numeros, uint32_t au_plus);

// Facultatif 1.17. Le service recu, en une ligne prete pour le journal : `hnh_serveur1170 cle=nombre ...`, sans pseudo, sans lieu, sans code. A appeler
// toutes les dix secondes : chaque appel mesure depuis le precedent. Rend sa longueur ; 0 : rien a dire. `amis`, `budget` (0 bas, 1 moyen, 2 haut),
// `frein` (0 a 3), puis par place p (0 a 3) recue ici : `cadence_p` (poses de ce joueur par seconde), `age_p_ms` (leur age moyen en arrivant),
// `pire_age_p_ms`, `pire_silence_p_ms` (le plus long trou) ; `cadence_auto_p`, `age_auto_p_ms`... : pareil pour la voiture qu'il conduit.
int32_t hnh_online_journal(char* texte, uint32_t taille);

// Familles de HNH_EV_MESSAGE : les 16 bits hauts de `numero`.
//   0x4843 HC : ce que ma version sait faire (gardee par la bibliotheque, jamais rendue au jeu)
//   0x4853 HS : tenue entiere (1.17). numero = 0x4853LLII ; II = 0 : a = modele, b = nombre de pieces | 0x1170 << 32 ; II >= 1 : a = article | etat
//               << 32, b = partie | description << 32
//   0x4852 HR : (1.17) redemander sa tenue a un joueur. numero = 0x48520000, a = b = 0
//   0x4857 HW : un coup sur une entite du maitre. de = qui touche, vers = son maitre, numero = 0x48570000 | genre du coup (1 poing, 2 balle,
//               3 voiture), a = numero de l'entite | arme << 32, b = suite, force = sante perdue sur 1000, pos = le lieu
//   0x4856 HV : une voiture de la foule vient d'etre prise par un joueur, a tous. a = son numero | maitre << 32, pos = ou elle etait
//   0x484D HM : une action de l'hote sur un joueur ou sur tous (hnh_online_pouvoirs.hpp). Seulement si de = hnh_online_place_hote().
//               0x484D0020 (1.17) : l'etat voulu, a : bits 0 a 47 les effets, 48 a 51 les places que la police laisse
//   0x4846 HF : (1.17) ce qu'un joueur repond a l'hote. numero = 0x48460001 (un ordre : a = son numero, b = resultat | raison << 8) ou 0x48460020
//               (ce qui est allume)
//   0x4850 HP : ancienne sonde des passants, abandonnee en 1.16
//   0x4847 HG : (1.16.1) un geste du joueur `de`, a tous. numero = 0x48470000 | geste ; a : bits 0 a 7 la cible (place + 1, 0 : personne),
//               8 a 15 la variante, 32 a 63 le detail (numero du coup, arme, sorte d'explosion + 1) ; b : 32 bits bas la suite, ou le numero du
//               geste choisi, 32 bits hauts l'heure de l'envoyeur ; pos = le lieu ; force = son cap, 0 a 360 degres. Un geste montre ne blesse jamais
//   0x4844 HD : (1.16.1) degats d'une voiture. numero = 0x48440000 | genre (1 choc, 2 pneu, 3 vitre, 4 porte, 5 phares) ; a = numero partage,
//               ou numero de foule | maitre << 32 | 1 << 63 ; b = piece ou suite ; pos = le point, dans le repere de la voiture ;
//               force = 0 a 1. A tous : seulement de celui qui fait foi. Au maitre seul, sur une voiture de foule : une demande de celui qui
//               vient d'en abimer la copie
//   0x4842 HB : (1.16.1) un passant du maitre vient de blesser un joueur. de = le maitre, vers = le joueur touche, numero = 0x48420000 | genre
//               (1 coup, 2 balle, 3 morsure), a = numero de l'entite | arme << 32, b = suite, force = sante perdue sur 1000, pos = d'ou ca vient
//   0x484E HN : (1.16.1) « je vais monter dans cette voiture, et personne d'autre ne l'a ». numero = 0x484E0000 ; a = son modele ; pos = ou elle
//     est ; force = son cap, 0 a 360. Elle nait d'avance chez les autres. Une ancienne version l'ignore.

// ---- Avec une seance : le launcher ecrit l'ordre, l'hote dit oui a chacun, tout ce qui compte passe par des lignes de texte (UTF-8) ----
// Une ligne : module<TAB>k<TAB>cle=valeur... Un texte commence par un guillemet, sans guillemet a la fin ; \\ \t \n \r y sont ecrits ainsi.
// Les cles viennent dans n'importe quel ordre, et il peut y en avoir de nouvelles : lire par leur nom.
#define HNH_LIGNE_MAX 4097u   // le zero de la fin compris

// Heberger ou rejoindre, selon l'ordre du launcher. NULL : d'abord le depart que le HNH Club vient de donner (`club	partir`, 1.16.1), sinon le
// fichier nomme par HNH_ONLINE_ORDRE, lu une fois puis efface.
// 0 : parti ; -1 : ce chemin sort du PC et n'est pas permis ; -2 : ordre faux, vieux, ou code mal ecrit ; -3 : une partie est deja ouverte ;
// -4 : panne ; -5 : l'identite de ce PC est abimee. La raison en francais : hnh_online_statut.
// Lit et ecrit sur le disque : jusqu'a trois secondes si le launcher tient la campagne. Pas depuis le fil de l'image.
int32_t hnh_online_ouvrir(const char* ordre_json);
// Une demande du joueur. 0 : partie ; -1 : pas en ligne (jamais pour le module `club`, qui vit aussi sans partie) ; -2 : ligne illisible ; -3 : trop de demandes d'un coup ; -10 : panne.
// La reponse arrive par hnh_online_ligne : les faits si c'est oui, une ligne `refus` si c'est non.
int32_t hnh_online_demander(const char* ligne);
// La ligne suivante : sa longueur, 0 : aucune. Trop petit : la longueur voulue en negatif, et la ligne reste.
int32_t hnh_online_ligne(char* texte, uint32_t taille);

// Ce que la bibliotheque lit elle-meme dans hnh_online_demander (tout le reste va au module nomme) :
//   entree	oui	id="<celui de la demande>	role="membre      role : membre, invite (sans rien dire : invite) ou inconnu
//   entree	non	id="...
//   joueur	sortir	place=2	texte="la raison      dehors pour toute la partie, meme avec le code (hote). Le code avec lequel il est entre est
//     annule (`invitation	fermee`) ; si c'etait celui de la partie, une ligne `invitation	prete` donne le neuf
//   joueur	bloquer	place=2                       pareil, et il ne peut plus frapper chez ce joueur
//   chat	dire	texte="...	groupe=false
//   hote	ceder	place=2                         passer la main a un membre ; sans place, ou la mienne : a qui peut la prendre
//     le dernier point de l'hote part d'abord chez les autres : `hote	propose` arrive deux secondes apres, au plus
//   hote	a_part                                  l'hote est parti ou ne repond plus : continuer ici, une version a part
//   hote	oui ; hote	non                          la reponse a `hote	propose` : prendre la suite de l'hote, ou pas
//   invitation	creer	minutes=120	usages=1      un autre code ; le premier vaut 6 heures et pour les places libres
//   invitation	annuler	numero=1
// Ce que le jeu recoit, en plus des faits des modules :
//   etat	neuf                                    tout oublier : l'etat qui vaut suit, un fait par element
//   regles	{"combat":"tir_allie","passif_permis":true}      celles de l'hote, juste apres `etat	neuf`. Du JSON, sur cette ligne seulement ;
//     combat : cooperation (personne ne blesse un autre joueur), tir_allie ou pvp_libre
//   campagne	neuf                                pareil, pour la campagne seule : apres chaque fait qui la touche
//   entree	demande	id="...	nom="...	repere="1a2b3c	ami="...	membre=true	nom_d_ami=true
//     quelqu'un frappe. Son nom se choisit, sa cle non. repere : six signes tires d'elle ; ami : le nom que l'hote lui a donne dans sa liste ;
//     membre : il est de cette campagne ; nom_d_ami : il porte le nom d'un ami, d'un membre, d'un present, ou d'un joueur sorti ou bloque, SANS
//     avoir sa cle : a dire en clair avant le oui. Ces trois-la manquent quand ils ne valent pas. entree	partie	id="... : il n'attend plus.
//     Jamais si la partie est ouverte au code seul : il entre en invite. Si elle est pour les amis, seuls ceux de la liste de l'hote frappent
//   joueur	la	place=1	id="...	nom="...	role="membre	present=true	ping=42      a chaque changement, et toutes les deux secondes ;
//     id : son identite, celle que les faits des modules nomment ; la mienne est la ligne de place hnh_online_place()
//   joueur	parti	place=1
//   L'hote change s'il passe la main, ou s'il s'en va (quitter, fermer) : la partie va alors toute seule a l'ami le mieux place, en deux secondes
//     au plus. La phase repasse un instant par REJOINT, les lignes `joueur` redisent les places, et une `invitation	prete` arrive chez le nouvel
//     hote, avec un nouveau code. S'il tombe, personne ne le remplace tout seul : REJOINT, puis `annonce	hote.absent`. Un membre de la campagne
//     (n'importe qui s'il n'y en a pas) a trois minutes pour l'attendre ou choisir `hote	a_part`. Pour les autres, la partie finit avec lui.
//   hote	releve	ms=80	voulu=true	moi=false      la partie vient de changer de mains, et combien de temps elle s'est arretee ici
//   hote	retour                                   un ancien hote est revenu, en simple joueur
//   hote	propose	id="...	nom="...             l'hote voudrait que ce joueur prenne la suite
//   chat	dit	place=1	nom="...	texte="...	groupe=false
//   invitation	prete	numero=1	code="HNH1...	minutes=120	usages=3 ; invitation	fermee	numero=1
//   droits	moi	mods=true|false                 a l'ouverture, a la bascule d'hote et apres chaque etat neuf.
//                                               Exiger aussi phase=HNH_HOTE. Sans accord explicite, fermer le
//                                               menu et couper les effets personnels. Aucun droit chez un invite.
//   refus	<code>	texte="... ; annonce	<code>	texte="...
//   HNH Club (1.16.1), avec ou sans partie ; rien avant que le jeu ait demande `club	lister`, sauf `club	partir`. Le dossier : HNH_ONLINE_RACINE,
//   posee par le launcher pour les lancements en ligne ; sans elle, ou launcher ferme et sans partie : `refus	club.ferme`.
//   Le jeu demande : club	lister ; club	inviter|accepter|refuser|rejoindre|annuler|ecarter	id="... ; club	ajouter	id="...	nom="... (nom : facultatif) ;
//     club	visible	oui=true|false. Toujours une reponse en moins de 8 s : un fait, ou `refus	club.<raison>	texte="...	texte_en="...
//   club	moi	id="...	nom="...	visible=true	relais=true ; club	demande	id="...	nom="... ; club	rencontre	id="...	nom="... ; club	fin : la liste est complete
//     relais=true : ma partie passe par le relais du Club ; false : y inviter un ami en ouvre une autre, le dire avant
//   club	ami	id="...	nom="...	etat="absent|launcher|en_jeu|dans_la_partie	partie="aucune|ouverte|pleine	joueurs=2	depuis=120	rejoindre=true
//     (attente=true : il ne m'a pas encore ajoute). Redit seulement s'il change. club	parti	id="... : il n'est plus dans ma liste
//   club	invitation	id="...	nom="...	sens="recue|envoyee	etat="attend|acceptee|refusee|expiree|echec	texte="...	texte_en="...
//   club	partir	id="...	nom="...	creer=true : apres un clic du joueur seulement ; creer=true : c'est ma partie qui s'ouvre. Quitter, puis hnh_online_ouvrir(NULL) dans les 5 minutes, quand il est libre
//     annonce	campagne.a_part : une autre suite de la campagne attend le choix du joueur, dans le launcher, apres la partie

#ifdef __cplusplus
}
#endif
