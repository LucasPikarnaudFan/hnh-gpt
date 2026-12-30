# Missions de l'histoire à plusieurs : où on en est

30 décembre 2026. Source : `online-missions.md` (lecture seule du programme et de la table des fonctions, rien essayé en jeu).

**Aucune mission de l'histoire n'est jouable à deux aujourd'hui : personne n'a essayé.** La seule mission à plusieurs écrite est la nôtre
(« Les colis oubliés », `donnees/colis.json`), pas encore jouée en jeu ; ses positions sont à vérifier.

L'étude ne donne pas la liste des missions de l'histoire (leurs noms en clair manquent dans le programme). Le tableau va donc **par genre de passage** ;
la ligne de chaque mission se remplira avec le « carnet de mission » (étape M0 : noter en jouant la mission, ses objectifs, ses ennemis).

## Les trois façons
- **A, accompagnateur** : l'invité suit l'hôte, voit l'objectif, les repères, l'heure ; écran d'attente pendant les cinématiques.
- **B, accompagnateur armé** : en plus, les ennemis de la mission ; l'hôte décide de leur mort.
- **C, mission jumelle** : chacun lance la même mission chez lui, les acteurs de même nom sont tenus par l'hôte. Idée, rien d'essayé.

## Ce qu'on peut attendre (jamais mieux que « déduit »)
| Genre de passage | A | B | C |
|---|---|---|---|
| Conduite avec une place libre | possible (déduit) | possible (déduit) | inconnu |
| Combat à pied | regarde seulement (déduit) | possible, risque élevé (déduit) | inconnu |
| La mission exige « tué par le joueur » | sans effet sur l'invité (déduit) | à régler mission par mission (déduit) | inconnu |
| Porte ou intérieur que seule la mission ouvre | peut rester fermé (inconnu) | peut rester fermé (inconnu) | ouvert chez chacun (déduit) |
| Cinématique | voile d'attente (déduit) | voile d'attente (déduit) | chacun la sienne ; deux héros au même endroit : inconnu |
| Infiltration, filature | mauvais : un ami visible fait échouer (déduit) | mauvais (déduit) | inconnu |
| Le jeu change de héros | à jouer seul (déduit) | à jouer seul (déduit) | inconnu |
| Scène scénarisée en véhicule à deux places | à jouer seul (déduit) | à jouer seul (déduit) | inconnu |
| L'histoire de l'invité avance | non (déduit) ; l'argent, oui | non (déduit) ; l'argent, oui | peut-être (inconnu) |

## Ce qui est lu dans le programme
- Le partage entre joueurs du jeu a été retiré : un seul joueur existe (numéro 0). Tout le partage est à nous.
- 722 programmes du jeu demandent « le joueur » et reçoivent toujours le héros local : pas de vrai rôle écrit pour chacun sans refaire les missions.
- 131 programmes regardent qui a blessé quoi.
- Les fonctions nommées utiles aux façons A et B appellent du vrai code ; **aucune essayée à plusieurs**.

## Conditions avant d'annoncer une mission
Se voir et marcher ; voiture partagée (conduite) ; ennemis copiés et coups entre joueurs (combat) ; puis la mission finie à deux, en jeu, par le joueur.
Ordre conseillé : M0 carnet, M1 objectif et repère, M2 suivre l'hôte, M3 dans sa voiture, M4-M5 ennemis, M6 mission jumelle sur une mission courte.
