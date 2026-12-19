# Contrôle local du duo et du monde partagé

Le 19 décembre 2026 à 16 h 32 UTC, 29 tests Rust réussis, dont 6 nouveaux. Les 23 autres proviennent des modules de base et du scénario A5. Les 16 changements de présence issus d'un échange TLS sur boucle locale ont également été vérifiés. [Résultats Rust](resultats.txt) et [relecture des transitions](preuve.json). Aucun moteur ni fichier de sauvegarde ouvert.

## Provenance et isolation

Le script [Verifier.ps1](Verifier.ps1) réemploie le code HNH GPL de C22-V2-integration pour les participants, missions, décisions et arbitrage. Deux copies assemblées dans ce dossier permettent d'appeler les éléments privés de monde.rs et de [trajet.rs](../../C22-reprise-19/A5/trajet.rs) sans changer ces sources. Le contrôleur utilise directement [reprise.rs](../../C22-reprise-19/A4/reprise.rs). Les empreintes des fichiers lus figurent dans [sources.sha256](sources.sha256). Exécuter Verifier.ps1 pour rejouer sous Windows, avec rustc 1.98.1, Node 24 et OpenSSL de Git déjà présents. La compilation ciblée et les essais tournent à basse priorité. Le test d'histoire hérité et l'essai Duo utilisent uniquement la boucle locale.

## Interface

[garde.cjs](garde.cjs) expose watch(duo, slot, write). Appeler cette fonction avant l'admission sur une instance Duo de transport/duo.cjs. La valeur de retour retire les observateurs et clôt le lien du contrôle. La fonction write est un rappel local recevant une courte ligne terminée par un retour de ligne. Elle peut alimenter l'entrée standard du processus local garde.exe, démarré séparément avec un seul argument 0 pour P1 ou 1 pour P2.

Le processus reçoit uniquement les changements de présence, jamais les poses complètes. Les quatre formes acceptées sont up, seen, hide et down suivies de la place du pair, de la session, de la phase réseau et d'un numéro de séquence. La séquence est nulle à l'ouverture et à la fermeture. Un seul observateur est attaché par place. La réponse locale indique acceptation ou refus, puis down, absent, foot ou unresolved. À la fin du tube ou en cas d'erreur, considérer l'état comme fermé. Éviter de journaliser ces lignes. Aucune commande n'est ajoutée au transport.

[essai.cjs](essai.cjs) observe deux instances réelles de Duo avec poses fictives à pied. Il garde seulement les lignes en mémoire, puis les rejoue dans deux processus Rust séparés. Chaque côté passe par absence, présence, retrait, retour, fermeture, nouvelle admission, présence et fermeture. Les poses répétées ne créent aucun message supplémentaire. Il s'agit d'une relecture du contrôle local, sans raccordement au moteur en direct.

## Résultats et limites

- La perte de présence invalide les réservations et le trajet observé. La reconnexion exige une nouvelle session. Un ancien état en retard, la reprise d'un bail précédent ou une fermeture d'un autre contexte sont rejetés.
- Seule une concordance vérifiée sur l'hôte local pourrait rouvrir le scénario de véhicule. La phase du transport reste distincte de l'époque interne de mission. La première attribution d'un siège gagne. Une demande refusée est consommée afin de bloquer son rejeu. Quitter et reprendre un siège oblige à observer un nouveau départ avant l'arrivée.
- Le changement de checkpoint, le désaccord sur la mission ou l'échec ferment l'arbitrage du trajet. Une nouvelle observation à pied ne vaut pas consentement à la reprise. Le contrôleur demande une nouvelle admission avant toute nouvelle concordance locale. Aucun redémarrage automatique de mission.
- Une arrivée observée établit seulement le statut AwaitingStoryEvidence de A4. Les essais gardent la progression à zéro. Les commandes de choix, d'objet, de progression et de sauvegarde ne figurent pas dans le protocole. Ce contrôle n'intercepte pas les sauvegardes propres du jeu. L'isolation des profils reste nécessaire.
- Les sièges, le scénario et les objectifs n'existent que dans le modèle de test Rust. L'entrée standard ne peut demander aucune de ces actions. Il reste à identifier les objets sur deux moteurs réels, vérifier le conducteur, les collisions et les preuves locales de mission. Aucune validation D ou E.

