# Passants, circulation, police : le message rapide propose a « transport »

Pas dans la premiere version (chacun garde ses passants et sa circulation, et le jeu doit le dire au joueur). Ceci est la suite prevue.
Canal rapide (perdu = remplace par le suivant), 20 battements par seconde, paquets de 1100 octets au plus, petit-boutien.

## Elements
Passant, 20 octets : numero u32 ; tour u8 (octet bas de `Possession.tour`) ; drapeaux u8 (vivant, au sol, en fuite, se bat,
en voiture, police) ; position 3 x i24 au centimetre (83 km) ; cap u8 ; vitesse 3 x i8 (0,25 m/s) ; action u8.
Voiture, 30 octets : numero u32 ; tour u8 ; drapeaux u8 ; position 3 x i24 ; orientation u32 (les trois plus petites) ;
vitesse 3 x i16 ; rotation 3 x i8 ; volant i8 ; gaz et frein u8.
Modele, tenue, couleur et arme partent une fois, sur le chemin sur, avec l'apparition.

## Messages sur le chemin sur
apparition demandee (demande u32, emplacement, modele) -> numero donne par l'hote ; retrait (numero) ;
passage (numero, de, vers, tour) ; « lache » (numero, tour). L'hote jette tout element dont (envoyeur, tour) n'est pas accepte.
Proprietaire : le conducteur, sinon l'hote ; 2 s au moins entre deux passages ; un depart ne retire rien.

## Debit (calcul, pas mesure)
200 passants autour d'un joueur : 20 a moins de 25 m (20 Hz), 40 a 75 m (10 Hz), 60 a 200 m (4 Hz), 80 plus loin (1 Hz)
= 1120 elements/s = 22,4 ko/s + 0,8 ko/s d'en-tetes, soit 23 ko/s (185 kbit/s) par invite.
L'hote envoie : a 2 joueurs 23 ko/s ; a 4 joueurs 70 ko/s (560 kbit/s). Plafond : 32 000 octets/s par invite, soit 96 ko/s a 4.
Un invite renvoie a l'hote seulement les voitures qu'il conduit : 30 octets a 20 Hz = 0,6 ko/s plus en-tetes (1,3 ko/s).

## Ce que le jeu doit savoir faire
1. Creer et retirer un passant ou une voiture a la demande, sur un numero. La voiture : par la porte de « Faire apparaitre »
   (`SHVI_EXPERIMENTAL_VEHICLE=1`, voir online-vehicules.md). Les passants : pas prouve.
2. Couper sa propre foule quand la partie la partage, sinon chacun voit des passants en plus. Pas verifie.
3. Sans la possession : bloquer les decisions de l'entite et la deplacer vers l'etat recu, comme les pantins (effet sur la
   police et les passants deduit, pas verifie, voir online-pantins.md).
4. Avec la possession : lire position, cap, vitesse, action ; a « passage », rendre l'entite et repondre « lache ».
5. Portes et objets (premiere version) : retrouver l'entite par (modele, position de depart au quart de metre) et forcer son etat ;
   demander a l'hote avant d'ouvrir ou de ramasser. Police : poser le niveau donne par l'hote et ne pas le changer soi-meme.
