# HNH Duo · mode d’emploi du prototype à deux

Version de travail C22 du 19 décembre 2026 pour Windows x64, profil Series X. Le diagnostic peut fonctionner sans jeu. Les essais B et C sont expérimentaux. La visibilité des personnages en jeu et la connexion entre deux réseaux restent à confirmer.

## Accès à Online

Si **HNH GPT Launcher 1.9.33** avec le module Duo est installé, ouvrir **Online** et vérifier les fichiers. Utiliser les actions de diagnostic hôte ou invité, d’essai local et de partie hôte ou invité selon les étapes A, B et C. Fermer normalement le solo avant tout essai en jeu. Garder la console interactive ouverte et suivre les indications à l’écran.

Ce ZIP de sources ne fournit ni launcher ni module compilé. Sur un autre PC, suivre les instructions de reconstruction ci-dessous. Les numéros de ce guide correspondent au menu autonome **Duo.cmd**. Choisir **1** pour vérifier les fichiers. L’option **4** lance le premier essai visuel après confirmation ESSAI.

Chaque essai crée un dossier neuf dans sessions. Les sauvegardes personnelles, le cache des pipelines et le moteur solo ne servent pas à cet essai. Il faut donc s’attendre à une nouvelle partie et à une compilation à froid. Il n’y a pas de reprise de progression. Le moteur de test est l’hôte installé de 4PlayersCoop 1.1.0, avec un dossier d’extensions spécifique à Duo. Le plugin de coop canapé reste dans son installation. Ne déposer aucun fichier dans les dossiers du jeu ou du launcher.

## Sur le second PC

1. Extraire entièrement le ZIP de sources dans un répertoire local court et accessible en écriture. Conserver les sous-dossiers. Vérifier son empreinte avec la référence transmise séparément.
2. Lire LIRE.md pour les prérequis. La reconstruction utilise PowerShell 7, Rust édition 2024 avec cible MSVC, les outils C++ Microsoft x64, Python 3, Node 24 et OpenSSL fourni par Git pour Windows. Aucun téléchargement intégré.
3. Dans le répertoire racine extrait, exécuter dans PowerShell les commandes suivantes selon le besoin.

```powershell
.\Preparer-Duo.ps1 -SeulementVerifier
.\Preparer-Duo.ps1
```

La première contrôle les sources. La seconde reconstruit le diagnostic et teste les deux profils sur la boucle locale. Ouvrir ensuite **work\C22-duo\Duo.cmd** pour le diagnostic. Ce diagnostic seul ne requiert ni jeu ni mod.

Pour l’essai en jeu, chaque joueur doit disposer de sa propre installation compatible, du paquet local 4PlayersCoop 1.1.0 d’origine installé sous HNH GPT et de son archive source 4PlayersCoop-v1.1.0-Corresponding-Source.zip dans Téléchargements. Le projet recherche le launcher dans Documents\Codex\HNH-GPT-local du compte courant. Pour un autre emplacement, définir HNH_DUO_INSTALL sur ce dossier dans la console utilisée pour démarrer Duo. Le dossier contient le paquet 4PlayersCoop-1.1.0 et le fichier de configuration outil\hnh-vodka\game-dir.txt du launcher. Le contrôle doit réussir sur les deux installations avant d’essayer en jeu. Cette commande reconstruit aussi le module compatible et vérifie le paquet sans charger le jeu.

```powershell
.\Preparer-Duo.ps1 -AvecJeu
```

## A · diagnostic à deux postes sans jeu

Le PC 1 choisit **2** et le PC 2 choisit **3**. Chacun ouvre sa propre console. L’hôte entre son adresse IP locale sur un réseau privé déjà joignable par son partenaire. L’invité indique l’adresse joignable de l’hôte. Choisir le même port TCP libre, par défaut 42622. Une adresse vide signifie que les deux processus sont sur la même machine. Une adresse distante demande la confirmation RESEAU.

Chacun transmet en privé la ligne entière d’invitation temporaire à l’autre par un canal vérifié, puis colle celle qu’il reçoit. Chaque invitation contient un certificat public éphémère. Ne pas publier ces lignes. Une nouvelle ouverture exige deux nouveaux codes. Un code de diagnostic et un code de partie ne sont pas interchangeables. Le diagnostic dure 45 secondes après admission. Comparer les deux bilans. Chaque côté doit avoir reçu des poses, avec une valeur cpp.fresh positive et presence.failed à false. Le premier joue le rôle réseau P1, le second P2.

Le transport est direct. Pour deux domiciles, il faut une route privée déjà accessible entre les deux postes. L’outil ne configure ni relais, ni traversée NAT, ni redirection de port, ni pare-feu. Un échec de connexion sur Internet peut venir de cette absence de route. Ne pas désactiver les protections Windows.

## B · essai visuel sur un seul PC

Choisir **4**, puis confirmer avec **ESSAI**. Aucun ami ni serveur n’est nécessaire. Attendre la fin du chargement et atteindre une zone libre, à pied, sur terrain plat et dégagé. Rester hors mission. Le premier joueur garde sa caméra et ses commandes. Un partenaire simulé devrait apparaître près de lui, se déplacer légèrement pendant 6 secondes puis s’arrêter si le joueur reste immobile. Il suit la position du joueur, se retire à 18 secondes et revient à 24 secondes. Observer au moins deux cycles, tourner la caméra puis marcher et s’arrêter. Les positions sont appliquées au représentant. L’animation de marche n’est pas synchronisée.

Fermer le jeu normalement, garder la console ouverte jusqu’à la fin du bilan. Vérifier dans le dernier sessions/.../bilan.json que module.module_actif est positif, module.premiere_pose_appliquee et module.retrait_confirme atteignent au moins deux, et module.blocage vaut zéro. Une valeur null signifie que le journal n’a pas pu être lu. Les compteurs doivent être confrontés à ce qui est visible à l’écran. En cas d’échec, arrêter ici et conserver uniquement ce bilan pour diagnostic.

## C · première rencontre, après validation de B et de la liaison

Sur le PC 1 choisir **5**, sur le PC 2 **6**. Confirmer l’essai et refaire l’échange d’invitations. En mode partie, après la saisie des invitations, chaque poste attend **jusqu’à 120 s** que les deux partenaires soient admis mutuellement. Le moteur local démarre uniquement après cette admission. **Ctrl+C** annule l’attente avant le démarrage du jeu. Si le délai expire, le jeu reste fermé. Vérifier la connexion et les rôles, puis recommencer avec deux nouvelles invitations.

Chaque PC lance son propre moteur, son rendu et sa caméra. Se placer sur le même espace libre à pied, à moins de 60 mètres horizontalement et de 8 mètres de différence de hauteur. Le relais indique la proximité du partenaire, sans écrire sa position dans le bilan. Les mondes restent indépendants. Aucun déplacement forcé du protagoniste n’est prévu pour réunir les joueurs.

Regarder dans des directions opposées, marcher à tour de rôle, s’arrêter, revenir l’un vers l’autre puis quitter normalement du côté invité. Vérifier le retrait chez l’hôte. Refaire le test en inversant les rôles. Une perte de liaison déclenche une tentative de reconnexion côté invité tant que les deux programmes sont ouverts. La disparition du représentant peut être retardée pendant une pause, une transition ou lorsque le moteur ne confirme pas son identité. Si un retrait reste bloqué, fermer l’essai normalement. Le module refuse de créer un doublon.

## Limites et retour au solo

Seuls les déplacements à pied et la présence font partie de cet essai. Aucun combat partagé, trajet à deux, mission commune, progression persistante, menu distant, envoi d’entrée, vidéo ou son. Les représentants reproduisent localement un personnage auxiliaire. L’apparence exacte du joueur distant ne voyage pas sur le réseau.

Fermer normalement la partie et la console. Rouvrir le launcher GPT habituel, sélectionner sa version solo Series X habituelle et son profil personnel. Ne transférer aucun contenu des sessions de test vers le solo. Le fichier bilan.json contient les compteurs filtrés. Ne pas partager les autres fichiers des sessions, qui peuvent inclure des journaux, des caches et des sauvegardes propres au moteur.
