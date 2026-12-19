# C22-05 • États de combat du binôme

État du 19 décembre 2026 après les essais hors jeu. L’affichage dans une vraie partie et le fonctionnement sur deux machines X et S restent à vérifier.

## Comportement

Le fil de simulation lit le tir à chaque passage. Il regarde la visée, le corps à corps et la recharge toutes les 45 ms au plus vite, ainsi que la vie et l’arme toutes les 100 ms. Un début de tir déclenche aussi une lecture immédiate. La direction repose sur la caméra du tireur en lecture seule ou sur l’orientation du personnage si la valeur est indisponible. Le taux de rafraîchissement du canal reste indépendant des images générées.

Chaque état occupe 32 octets de la trame du monde à partir de l’octet 48. Les nombres sont en petit-boutiste. Un état local suspendu donne 32 zéros.

| Octets | Sens |
|---|---|
| 0 | Version 1 |
| 1 | Masques 1 tir, 2 visée, 4 recharge, 8 corps à corps, 16 armé, 32 santé connue, 64 direction connue |
| 2 | Santé relative arrondie, de 0 à 100. Zéro si inconnue |
| 3 | Réservé à zéro |
| 4–7 | Compteur uint32 de fronts de tir |
| 8–11 | Famille d’arme, étiquette opaque reconnue par une liste locale |
| 12–23 | Trois float32 de direction. Norme au carré de 0,98 à 1,02, ou trois zéros si inconnue |
| 24–25 | Âge uint16 du dernier front, limité à 500 ms. 500 si aucun front |
| 26–31 | Réservés à zéro |

La première observation après une suspension établit la référence. Un nouveau front de moins de 160 ms peut faire apparaître une brève indication de direction. Une copie du même front ne rallonge pas l’impulsion. Une rafale soutenue peut garder l’état « TIR » tant que le jeu signale un tir en cours. Les pertes de santé font changer la couleur de la jauge pendant 320 ms. Le contrôle du délai réseau et de la session relève du relais commun. Les compteurs ne mesurent ni les cartouches consommées ni les impacts.

Le clone s’oriente pendant la visée ou le tir. Les points indiquent une direction approximative. Aucun identifiant d’ennemi, objet, commande, position d’impact, statistique à appliquer ou texte distant ne passe par ce module. Le HUD emploie des libellés locaux. Le code ne lance aucun projectile, ne force aucune visée du joueur et ne modifie aucun point de vie. Des combats partagés contre les mêmes adversaires exigent encore une correspondance des entités et la confirmation locale des impacts par l’hôte. L’automatisme de combat du mod local ne fournit pas cette correspondance.
