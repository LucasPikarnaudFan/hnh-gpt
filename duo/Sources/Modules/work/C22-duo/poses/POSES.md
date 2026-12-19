# Duo • poses locales et distantes

Travail GPL-3.0-or-later séparé de l’installation personnelle. Lire `lib.rs` pour l’interface Rust, `duo_poses.h` pour l’ABI C et `relais.rs` pour le processus local. `Verifier.ps1` recompile à priorité basse sous des noms distincts, sans Cargo. `resultats.txt` et `sources.sha256` documentent l’essai sur signaux synthétiques. Résultat de 27 tests Rust, dont 19 déjà présents et 8 supplémentaires. Le test C appelle les symboles C depuis Rust. Le banc Node utilise deux fois un processus Rust séparé, pour les rôles 0 et 1. Les trames émises et reçues sont identiques octet par octet pour une pose à pied et un masquage. Aucun jeu ni test Internet n’est impliqué.

## Sources
Les modules antérieurs `C22-V2-integration/{acteurs,trajectoire,wire}.rs` et `C22-reprise-19/A3/motion.rs` sont importés directement. `cm02.rs` reprend la portion HEADER à Admission::decode de `mouvement.rs`, avec visibilité adaptée, deux emplacements et récepteur A3. Le contrat de l’acteur 0 local et du représentant 1 distant vient de `A2/auxiliary.hpp`. `chaine/verify.rs` a fourni la référence des 58 octets. L’identité de la personne vient du transport admis. Le format ne porte ni caméra, ni touches, ni audio, ni image.

## Contrat local du relais

Une ligne ASCII de 512 octets maximum, fin de ligne comprise. Une ligne en réponse par demande, vidée immédiatement. Dupliquer le processus par PC. Une seule source de temps monotone en microsecondes à fournir dans le relais.

| Demande | Réponse |
| --- | --- |
| clock | clock suivi de GetTickCount64 en millisecondes Windows |
| open local session epoch | ok |
| tx us x y z cap vitesse allure | frame suivi de 116 caractères hexadécimaux ou none |
| tx us - | même résultat avec valeurs nulles et flags=0, capture indisponible |
| rx us identité_du_pair hex | ok |
| sample us | pose x y z cap vitesse allure actor, remove ou disconnected |
| down | ok, retrait immédiat |
| restart session epoch | ok, historique vierge, identifiant frais requis |
| quit | bye |

Toute erreur produit `err` suivi du motif. Le rôle réseau local vaut 0 ou 1. Session u32 et génération u64 non nulles. La génération doit croître si une session est réutilisée. Une transition exige le retrait du représentant puis une nouvelle admission. Les données de transport rejetées n’allongent aucune validité. Recréer le processus avec une nouvelle admission après débordement des horodatages distants u32 en millisecondes. Une forte dérive peut imposer une reconnexion.

Mettre à jour la capture avec tx à chaque instant de simulation avant sample, même si aucune trame ne part. Appeler rx avec l’identité issue du canal et l’heure de réception locale. En cas de perte, retirer immédiatement le représentant sur ordre du transport. Une capture locale absente supprime aussi toute sortie. Les refus, interruptions ou réponses obsolètes n’autorisent aucune mutation du protagoniste.

Cadence maximale de 30 Hz sans rattrapage. Sur trois secondes synthétiques, les 90 trames sont identiques à 30, 60 et 120 Hz de simulation avec une à quatre consultations d’affichage par intervalle. Une interrogation irrégulière peut abaisser ce débit. Le lissage A3 retarde la restitution de 100 ms et abandonne la trajectoire après 250 ms supplémentaires au maximum. Le délai plus strict signalé par le transport est prioritaire. Les déplacements de plus de huit mètres sont discontinus. La fluidité en moteur, la remise à zéro après chargement et l’interaction entre deux machines réelles restent à observer.
