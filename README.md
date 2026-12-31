# HNH GPT 1.15.8 pour Windows

[**Télécharger HNH GPT 1.15.8 pour Windows x64 (.exe)**](https://github.com/PikarnaudTheGoat/hnh-gpt/releases/latest/download/HNH-GPT-Launcher.exe) · [Activer HNH FG en solo ou en coop](ESSAI-RTX40.md) · [Sources et empreintes](https://github.com/PikarnaudTheGoat/hnh-gpt/releases/tag/v1.15.8) · [Compilation](duo/README.md)

**Sur un nouveau PC**, ouvre le fichier téléchargé et laisse la fenêtre terminer la préparation. Une connexion Internet et une copie locale compatible du jeu Xbox Series 1.0.2.1 sont nécessaires. Le launcher vérifie sa signature, s’installe dans le profil Windows et recherche le jeu. Il prépare les profils Series X et S et les fichiers HNH, même sans installation HNH préalable.

**Pour jouer**, ouvre **HNH GPT Launcher** sur le Bureau et choisis le mode de jeu. Le launcher vérifie les fichiers avant le démarrage. Sur un PC déjà équipé, le raccourci **Jouer à HNH GPT** reste compatible.

**Depuis la 1.12.3**, ferme le jeu et le salon, puis ouvre ton launcher public. Laisse la fenêtre ouverte. Le launcher télécharge la dernière version, vérifie sa signature et redémarre tout seul. Si tu as utilisé l’ancien raccourci de jeu, le launcher reprend ensuite le lancement demandé.

**Avec la 1.12.2**, clique sur **Mettre à jour** à l’accueil. **Avec la 1.12.0 ou la 1.12.1**, passe par **Paramètres → Mises à jour → Mettre à jour**. Tu peux aussi ouvrir le fichier téléchargé ci-dessus.

La préparation comprend le kit de mods hors ligne, PC43 R4 pour le solo sur Series X, PC43 R3 avec HNH FG, le salon Duo et le mode **Histoire de l’hôte**. Le launcher récupère aussi LarpCity 1.2.4, 4PlayersCoop 1.1.0, les bibliothèques nécessaires au salon et, selon ton PC, Node.js x64 et les fichiers NVIDIA. La carte **Installation complète** indique le résultat. Si un transfert de composants échoue, laisse la fenêtre ouverte pour une nouvelle tentative automatique.

Pour gagner du temps au premier démarrage, le launcher peut télécharger LarpCity, 4PlayersCoop et Node.js en parallèle. Il contrôle les empreintes des fichiers reçus. Si seul un fichier du mod coop manque, il réutilise la base LarpCity vérifiée sur le PC.

### Génération d’images dans HNH Online

1. Ferme le jeu et clique sur **Mettre à jour**. Laisse la préparation se terminer. Elle récupère ou réutilise les composants vérifiés de FSR, même quand DLSS-G est présent. Sur une GeForce RTX 4060, le launcher prépare aussi DLSS-G ×2. Les fichiers FSR représentent environ 87 Mo si aucune copie compatible n’est disponible localement.
2. Dans **HNH Online → Génération d’images en ligne**, sélectionne **Auto ×2** avant de créer ou de rejoindre la partie. Depuis une invitation, clique sur **Régler avant de rejoindre**. Le moteur privilégie DLSS-G et peut passer à FSR si le pilote ne propose pas DLSS-G. **FSR ×2** permet de choisir directement le générateur AMD, y compris sur une GeForce compatible.
3. **Profil** garde une génération désactivée. Si un ancien profil actif demande un multiplicateur DLSS-G trop élevé ou un générateur absent, le launcher sauvegarde le profil avant la partie et choisit Auto ×2 lorsqu’un mode compatible est disponible. **Sans** désactive la génération. F10 reste accessible.

Sur un portable, vérifie le nom de la carte affichée au-dessus des commandes de connexion. Si une option manque, clique sur **Préparer les autres modes**. Un pilote peut refuser la génération même avec les fichiers installés. Consulte le **Bilan de partie** après avoir joué. Les FPS simulés et les images présentées sont deux mesures différentes. La mise à jour ne modifie ni Windows ni les pilotes.

### Diagnostic automatique au démarrage

Depuis la 1.15.3, le launcher contrôle la présence et la taille non nulle de 13 fichiers du jeu avant le lancement du solo ou de HNH Online. Si un fichier manque ou est vide, le launcher cherche une autre copie locale de la version compatible. Pour pouvoir l’utiliser, il doit retrouver le même exécutable et les tailles de référence des archives. Le changement de dossier vaut pour ce lancement. Si aucune copie complète ne convient, le launcher indique le premier fichier à restaurer depuis ta propre copie. Le contrôle des tailles ne détecte pas toutes les corruptions.

Pour une sortie **0x80000003** pendant les trois premières minutes, le launcher lit le point d’arrêt de cette tentative. Selon la trace, il peut réutiliser le cache après un chargement bloqué, essayer temporairement le rendu en 1080p sans génération d’images ou rechercher une autre copie locale. Il n’effectue qu’une seule relance automatique et ne réutilise jamais un ordre de lancement consommé. Si la cause reste inconnue, le diagnostic indique le code et, quand il est disponible, le décalage dans le moteur. Aucune sauvegarde n’est supprimée. Les journaux restent sur le PC.

### HNH Online sur Series X et S

1. Ouvrez la 1.15.8 sur chaque PC. Sur l’accueil, cliquez sur **Ouvrir HNH Online**. Si vous aviez désactivé ce mode, réactivez-le dans **Paramètres**. Chaque joueur peut choisir son propre profil X ou S. Le launcher prépare le moteur R8 PC, les 211 fichiers de rendu et le menu. Windows peut demander l’installation de Visual C++ x64.
2. Choisissez **Sans mods** pour le jeu en ligne. L’édition publique ne contient aucune autorisation personnelle de mods. Le kit solo reste disponible hors ligne.
3. L’hôte clique sur **Créer une partie**. Une fois la partie ouverte, il clique sur **Copier** et envoie le code en privé aux autres joueurs. **Ce code donne accès à la partie.** Les invités le collent dans **Code de ton ami** et cliquent sur **Rejoindre**. Le launcher vérifie le profil avant la connexion.
4. Ces deux boutons utilisent un relais Internet qui voit ton adresse IP. La partie accueille jusqu’à quatre joueurs, hôte compris. Pour changer le mode de connexion ou consulter le dernier diagnostic, ouvre **Plus d’options**.

Si ton ami n’a pas le launcher, tu peux lui envoyer le lien avec **Copier le lien**. Chacun doit avoir sa propre copie locale compatible du jeu.

#### Voitures et reconnexion

Pour monter, approche-toi de la voiture à l’arrêt et appuie sur **G**. Si l’animation reste bloquée, **Maj + G** à pied près de la voiture demande une place passager à l’hôte. Après son accord, le jeu tente le placement direct et vérifie que le siège est bien occupé. Une fois à bord, **Maj + G** sert à changer de place.

Les voitures distantes rattrapent progressivement les écarts de position horizontale. Elles tournent par le chemin le plus court et freinent à l’arrêt du conducteur. La physique de chaque PC détermine la hauteur sur la route.

Les voitures des autres joueurs apparaissent après plusieurs observations concordantes. Le jeu vérifie la place disponible avant de créer une voiture et vérifie le siège avant de placer un passager. Le changement de voiture attend la sortie de l’ancienne. Quand la liaison se dégrade, la prédiction du mouvement s’arrête après 250 ms. Le suivi reprend à la réception de nouvelles positions.

La partie reste hébergée par un joueur. Le trafic local et la physique peuvent différer entre les PC. L’hôte contrôle les places et relaie les positions. Le conducteur transmet la position de sa voiture.

Le code principal du salon est réutilisable tant que le même joueur héberge la partie et que le code reste valide. Garde-le privé. Le salon accepte quatre joueurs simultanés, hôte compris. Après une coupure, utilise **Rejoindre à nouveau** si le launcher est resté ouvert. **Oublier le code** efface le code conservé en mémoire. Après une révocation, une exclusion qui renouvelle le code ou un changement d’hôte, demande le code actuel.

Si le jeu s’arrête, **HNH Online → Dernier incident** affiche le dernier bilan d’arrêt anormal de ce profil, même si une autre partie s’est terminée normalement depuis. Les étapes de chargement et de placement peuvent aider à situer l’arrêt. Lis la version du launcher en haut du bilan. **Module véhicules 1.15.7 détecté** et **Édition du bilan 1.15.7 C** désignent les composants intégrés à la 1.15.8. Tu peux décocher **Afficher les tenues des autres joueurs** pour isoler un souci d’apparence.

#### Personnages et radar

En mode stable, les joueurs à pied marchent ou courent pour rattraper leur position. Une flèche disparaît quand la dernière position reçue date de plus d’une seconde. Hors mission et hors combat, le jeu tente de rétablir les personnages proches qui restent invisibles ou bloqués. Un obstacle peut encore masquer un joueur.

Pour vérifier une tenue, active **Afficher les tenues des autres joueurs** sur les deux PC, puis restez côte à côte, à pied et hors combat. Le bilan indique les confirmations reçues des autres PC pour les pièces compatibles. Vérifie aussi le résultat sur les deux écrans.

Le radar signale brièvement les coups portés ou reçus. Les projectiles et l’ensemble des gestes de mêlée ne sont pas reproduits. Pour comparer le trafic à pied, active **Comparer les passants proches avec l’hôte** des deux côtés. Cette option de diagnostic, désactivée par défaut, compare jusqu’à trois positions sans modifier les passants.

#### Inviter un ami depuis le jeu

1. Dans **HNH Online → Mon pseudo**, choisis ton nom et retrouve ton identifiant. Ajoutez-vous tous les deux dans **Mes amis**.
2. Ton ami peut activer **Recevoir les invitations de mes amis** et laisser son launcher ouvert hors partie. Cette option est désactivée par défaut. Le relais voit l’adresse IP des participants.
3. Crée la partie avec le relais par défaut. Dans le jeu, ouvre **F4 → En ligne**, choisis **Inviter** à côté de ton ami et confirme. Il dispose de 90 secondes pour accepter. S’il ne reçoit rien, partage le code en privé.

#### Garder le salon ouvert quand l’hôte part

Sur les PC qui acceptent ce rôle, laisse **Transmettre ou reprendre le salon au départ de l’hôte** coché. Si tu héberges la partie, utilise **F4 → Quitter** et laisse le jeu ouvert quelques secondes. Attends que ton ami confirme la reprise. Le nouveau code apparaît chez lui. Les autres joueurs encore connectés restent normalement dans la partie. Il faut au moins un invité compatible qui accepte de prendre la suite. Cette procédure ne garantit pas la reprise après une coupure ou un plantage.

#### Carte du groupe et réglages des invités

- En mode fenêtré ou sans bordures, le radar HNH suit jusqu’à trois autres joueurs, y compris en voiture. **F4** agrandit la carte si la fenêtre le permet. Le nord est en haut. Survole une flèche pour lire le pseudo et la distance. Une flèche pâle indique une position ancienne. Les repères natifs HNH et les effets visuels des tirs distants sont désactivés.
- Dans une invitation, clique sur **Régler avant de rejoindre** pour choisir la génération d’images. **Profil** reprend ton réglage local et **Préparer les autres modes** vérifie les composants. F10 reste accessible en jeu. Les choix varient selon le matériel et les fichiers disponibles. Le multiplicateur demandé ne garantit pas le nombre d’images affichées.

#### Personnage, sauvegardes et bilan

- **Mon personnage** se trouve dans le menu F4, y compris pour les invités. Lors de la première visite, le créateur attend que ton personnage soit compatible, à pied et hors mission. Ferme F10 si nécessaire. Choisis une pièce disponible, puis **Aperçu** et **Enregistrer**. Les autres joueurs reçoivent les éléments compatibles de ta tenue. L’application peut attendre que le personnage soit à pied et hors mission. Le rendu peut varier entre les PC.
- **Sauvegarde Online** conserve ta progression R8 existante. Pour recommencer séparément, choisis **Nouvelle partie séparée**. Tu peux revenir à **Partie Online initiale** hors partie. Chaque série garde ses propres sauvegardes. Une invitation ne transfère aucune progression. Une copie du solo ou d’un ancien profil n’est faite que si tu la demandes.
- **Bilan de partie** affiche après la session les mesures disponibles sur ton PC pour la série choisie. Les FPS de simulation excluent les images intermédiaires. Quand ils sont disponibles, le bilan reprend les relevés Streamline et les informations sur un arrêt du moteur. Il ne mesure pas l’affichage chez ton ami.

R8 PC nécessite un processeur x86-64-v3 avec AVX2 et une carte compatible DirectX 12 avec barrières améliorées, Shader Model 6.6, Resource Binding Tier 3 et Wave32. Les essais locaux utilisent des joueurs simulés. La connexion entre deux PC par Internet et la synchronisation en partie réelle restent à confirmer.

### Où trouver les commandes

| Action | Dans la 1.15.8 |
| --- | --- |
| Vérifier les fichiers ou relancer une mise à jour | **Mettre à jour** en haut de la fenêtre, à côté du numéro de version |
| Voir le détail des téléchargements | Icône de téléchargement dans la barre latérale ou **Alt + 7** |
| Jouer à plusieurs sur le même PC | **Plus de choix → Même écran** |
| Créer ou rejoindre une partie par code | **Accueil → Ouvrir HNH Online** |
| Ouvrir le salon Duo | **Plus de choix → À distance, à deux** |
| Choisir R3, R4 ou un ancien profil | **Paramètres → Version du jeu** |
| Modifier le rendu et les touches | **Image** et **Commandes** |
| Consulter une session ou une sauvegarde | **Mes parties** et **Sauvegardes** |
| Accéder au diagnostic ou au journal | **Aide** |

### Association des profils Series X et S

Les profils déjà associés restent prioritaires. Si plusieurs installations sont disponibles, le launcher privilégie les dossiers complets. Le launcher ne télécharge pas le jeu. La [fiche Xbox](https://www.xbox.com/fr-FR/games/store/grand-theft-auto-vi/9nl3wwnzlzzn) concerne les consoles. Si le jeu manque, branche le disque contenant ta copie locale compatible et laisse la fenêtre ouverte. Le launcher relance la détection environ deux secondes après que Windows signale le branchement du disque. Pour un emplacement inhabituel, tu peux aussi indiquer le fichier local `game_scarlett_master.exe` via **Choisir le jeu…** dans **Paramètres → Version du jeu**.

Chaque profil garde ses sauvegardes, ses réglages et son cache. Lors de la création d’un profil, le launcher peut reprendre une copie vérifiée de la progression locale associée au même jeu. Les vérifications rétablissent les composants HNH manquants à partir des ressources vérifiées. Les fichiers du jeu et les sauvegardes perdues ne peuvent pas être recréés. Aucune connexion à une console physique ni à un compte Xbox n’est nécessaire.

### Mods en solo hors ligne

1. Choisis **Series X**, puis ouvre **Mods**. Prépare ou sélectionne **PC43 R4** si nécessaire.
2. Coche le menu ou les options voulues et sélectionne **Avec les mods** à l’accueil. Lance la partie. Une fois dans le monde, **F4** ouvre le menu.
3. Les données de la partie modifiée sont dans un profil distinct, sous `Mods`. La première partie utilise une copie de la progression R4. Pour refaire cette copie, coche **Repartir de ma vraie partie**. Le launcher conserve la précédente dans un dossier daté.

Le kit comprend le moteur solo adapté, le menu ScriptHook VI, le trainer et la table NativeDB. Les mods restent désactivés tant que tu ne les choisis pas. La coop et le profil Series S n’utilisent pas ce menu. [Sources et crédits du menu](mods/menu/README.md) · [Mentions et licences](mods/menu/MENTIONS.txt).

### Essayer PC43 R4

Avec un profil **Series X**, ouvre **Paramètres → Version du jeu** et sélectionne **Préparer PC43 R4**. Le moteur et ses programmes graphiques sont déjà dans le launcher. Cette première étape crée un profil solo séparé. Tu peux ensuite choisir **PC43 R4 · Solo**. Le bouton **Autres versions** donne accès aux anciens profils.

- R4 utilise DirectX 12. Dans **Image**, choisis **Le plus rapide**, **Net et fluide** ou **Le plus beau**. **Mes réglages** restaure tes choix. Les performances dépendent de la configuration. La carte **Ambiance** est inactive sur le moteur de cette version.
- Le **Mode essais** compare les performances pendant la partie. Il est désactivé au départ. Les mesures restent sur ton PC et peuvent occuper de la place.
- Pour jouer en Duo, utiliser le profil Series S ou essayer HNH FG ×3 et ×4 sur RTX 40, choisis **PC43 R3**.

### Rejoindre une partie après la mise à jour

Sur les deux PC, ferme le jeu et le salon, puis mets le launcher à jour. Rouvre **Plus de choix → À distance, à deux**, choisis **PC43 R3** et crée une nouvelle invitation. Le correctif s’applique automatiquement à l’hôte et à l’invité, y compris avec **Histoire de l’hôte**.

Le correctif de la 1.11.8 reste actif. Il désactive le repère natif sur la carte du jeu. Ce repère est suspecté de provoquer un blocage à l’arrivée du partenaire. Le radar à l’écran, le pseudo et la distance restent disponibles. Les essais ont été faits avec deux clients simulés. Le résultat en partie par Internet reste à confirmer.

**Pour le kit Duo autonome R3 1.11.7 uniquement**, [télécharge le correctif invité](https://github.com/PikarnaudTheGoat/hnh-gpt/releases/download/v1.11.8/HNH-Duo-1.11.8-Correctif-X-S.zip). Une fois Duo fermé, extrais `HNH-Duo-118.exe` à côté de `HNH-Duo-43.exe` et ouvre le nouveau fichier. Le launcher complet intègre déjà la correction.

### Génération d’images

Sur RTX 40, choisis **PC43 R3 → DirectX 12 → HNH FG · essai → ×3 ou ×4**. Le mode reste expérimental. Le launcher conserve la limite ×2 pour le fournisseur DLSS-G sur RTX 40.

### Développement de HNH FG

La révision 43r3 ajoute un générateur DirectX 12 indépendant à la liste de F10. Le [module Rust](duo/Sources/43r3/Moteur/crates/larp-gpu/src/dlssfg/hnh.rs) conserve l’image précédente et protège les descripteurs jusqu’à la fin du travail GPU. Le [shader](duo/Sources/43r3/Moteur/crates/larp-gpu/src/dlssfg/hnh.hlsl) reconstruit chaque instant en utilisant les mouvements du jeu et les profondeurs des deux images. Après une coupure de caméra, une longue pause ou un changement de résolution, une image réelle réinitialise l’historique.

Pour les tests du moteur, utilise le dossier fusionné `duo/sortie/43r3/moteur` après compilation de la révision 43r3. Lance `cargo test -p larp-gpu --lib dlssfg::` et `cargo test -p larp-hle --lib settings::`. Sur une carte NVIDIA compatible DirectX 12, lance aussi `cargo test -p larp-gpu --lib dlssfg::hnh::tests::gpu_motion -- --ignored --nocapture`. Le test compare les pixels relus sur la carte à une translation connue. Depuis la racine, `node launcher/tests/TestHnhFG.cjs` contrôle les profils du Duo.

Les mises à jour fonctionnent sans compte GitHub. La version 1.15.8 intègre les moteurs PC43 R3, PC43 et 1.9.42 pour le solo et le salon Duo. La 1.9.31 RC3 reste disponible. Le paquet ne contient ni jeu, ni sauvegardes, ni caches. Le launcher récupère les modules DLSS-G directement chez NVIDIA sur les PC compatibles.

## Première installation

Il faut Windows 10 ou 11 x64 avec .NET Framework 4.8, un processeur x86-64-v3 avec AVX2, Internet pour la première installation et ta propre copie locale compatible du jeu. Si tu as déjà HNH 0.7.1 lot 2 ou 0.7.6, le launcher peut en réutiliser les composants vérifiés.

1. Ferme le jeu et les autres fenêtres HNH GPT. Télécharge [HNH-GPT-Launcher.exe](https://github.com/PikarnaudTheGoat/hnh-gpt/releases/latest/download/HNH-GPT-Launcher.exe) depuis ce dépôt. Si tu utilisais le launcher privé, fais cette étape une fois pour passer au canal public.
2. Ouvre le fichier, confirme l’installation puis laisse le launcher terminer ses téléchargements. Le programme récupère sa signature sur GitHub si elle ne se trouve pas à côté du fichier. Il crée un raccourci **HNH GPT Launcher** sur le Bureau.
3. Laisse la recherche des profils se terminer. Les associations existantes sont conservées. Si plusieurs installations sont compatibles, choisis celle à utiliser dans **Paramètres → Version du jeu**.

Le dossier utilisé est `%USERPROFILE%\Documents\Codex\HNH-GPT-local`. Le moteur GPT s’installe dans un sous-dossier distinct. Le launcher vérifie le moteur et les bibliothèques graphiques. Si un launcher privé occupe déjà cet emplacement, le launcher signé utilise le sous-dossier Launcher-public et un raccourci distinct. Le profil de jeu, les réglages et les sauvegardes restent sur le PC.

## Coop et salon Online

Utilisez la **1.15.8 sur les deux PC**. Dans **Plus de choix → À distance, à deux**, choisissez la même version de la coop avant de créer une invitation.

| Version du salon | Quand la choisir |
|---|---|
| PC43 R3 | Version sélectionnée à l’ouverture. Elle propose HNH FG ×3 et ×4. |
| PC43 | Pour les joueurs qui souhaitent garder le profil PC43 classique. |
| [1.9.42 · PC](duo/PC42.md) | Elle ajoute les réglages PC, le contrat à deux, le duel et l’heure de l’hôte en jeu libre. |
| [1.9.40 · Essai](duo/online/Duo-C22-07/GUIDE.md) | Pour retrouver un partenaire en 1.9.40. Elle propose un point de rendez-vous, la confirmation des deux arrivées et le suivi d’une cible commune en jeu libre. |
| [1.9.39.1](duo/online/Duo-C22-06/GUIDE.md) | Pour jouer avec quelqu’un qui utilise encore la 1.9.39.1. Elle conserve les repères manuels et le tir à deux. |

PC43 R3, PC43, la 1.9.42 et la 1.9.40 utilisent le même format de code. Vérifiez la version affichée des deux côtés pour profiter des mêmes activités. Si votre partenaire a choisi 1.9.39.1, choisissez aussi cette version et recréez l’invitation. Les profils et caches de chaque version restent distincts.

### Histoire de l’hôte sur PC43 R3

Ce mode facultatif partage un point de départ. Le launcher ne partage aucune sauvegarde pendant une mise à jour. Pour jouer ensemble, chaque PC doit déjà avoir un point automatique Duo compatible (`SARC0015`).

1. Ouvrez **Plus de choix → À distance, à deux → PC43 R3**. Dans **Héberger**, l’hôte coche **Histoire de l’hôte · Partager mon point Duo**. Dans **Rejoindre**, l’invité coche **Histoire de l’hôte · Suivre mon ami**.
2. Transmettez l’invitation en privé, comparez les six chiffres et confirmez tous les deux. Choisissez ce mode uniquement avec une personne de confiance. L’invité reçoit une copie du point de scénario que son PC peut conserver.
3. La visite s’ouvre dans un dossier séparé chez l’invité. Les missions ne se synchronisent pas en continu. Laissez la case décochée sur les deux PC pour jouer avec vos progressions locales.

### Reprendre son Solo comme invité dans PC43 R3

Dans **Rejoindre**, vérifie la série, le profil et la date du point de scénario affiché. La case de reprise locale est cochée par défaut. Décoche-la avant de vérifier l’invitation si tu préfères démarrer sans cette copie.

Si tu as déjà une progression invité, le launcher la conserve en priorité. Sinon, au lancement de la partie, il peut copier un point compatible du Solo R3 ou, à défaut, du Solo PC43 de même série. Ta sauvegarde Solo reste sur ton PC et n’est pas envoyée à ton partenaire. La progression se poursuit dans le profil Duo. Le premier démarrage peut prendre plus de temps si des caches graphiques sont repris.

PC43 R3 conserve un bilan distinct pour le Solo et pour le Duo. Une session interrompue ou limitée au menu laisse la place à la prochaine partie exploitable.

### Tester la connexion à deux

Le diagnostic fonctionne avant d’associer le jeu. Le launcher prépare les bibliothèques du salon et utilise Node.js x64 version 24 ou ultérieure. Au besoin, il récupère [Node.js 24.24.0 x64](https://nodejs.org/dist/v24.24.0/SHASUMS256.txt) en version portable avec sa licence, soit environ 38 Mo. Il vérifie l’archive avant extraction. Cette copie reste dans le dossier du launcher. Si Duo demande un dossier de jeu, choisis **Accéder au salon sans configurer le jeu**.

1. L’hôte clique sur **Plus de choix → À distance, à deux → Héberger**, choisit **Internet** ou **Réseau local ou VPN**, puis lance **Tester la connexion à deux sans le jeu**.
2. L’hôte transmet l’invitation en privé. Elle expire après deux minutes. L’invité ouvre **Online → Rejoindre → Coller l’invitation**, puis **Rejoindre le test**.
3. Comparez les six chiffres de vive voix avant d’accepter. Vérifiez le résultat des deux côtés.

Le mode Internet peut utiliser les relais de test iroh de n0, qui voient les adresses IP et le trafic chiffré. Une connexion directe peut révéler ton adresse IP à ton partenaire. Ne publie jamais tes invitations ou tes dossiers de session.

### Installer la coop pour jouer

Pour jouer, chaque PC doit avoir sa propre copie locale du jeu en version **1.0.2.1**. Le diagnostic du salon reste accessible sans jeu.

1. **Mettre à jour** suffit pour récupérer la coop. Si elle manque, le launcher télécharge automatiquement les ZIP Windows de [LarpCity 1.2.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.2.4) et de [4PlayersCoop 1.1.0](https://github.com/vyksav/4PlayersCoop/releases/tag/v1.1.0), soit environ 143 Mo. Il vérifie les deux empreintes SHA-256 et installe uniquement les composants de la coop et leurs notices. L’installation se termine après vérification des 261 fichiers attendus. Tu peux annuler le téléchargement et l’extraction.
2. **Coop locale** permet de jouer à 2, 3 ou 4 sur le même PC, avec une seule caméra et un périphérique par joueur. Ouvre le menu en jeu avec F8 ou en cliquant sur les deux sticks. Utilise **P2 → Create P2** pour ajouter le deuxième joueur.
3. **Online** propose une coop expérimentale à deux, avec une caméra par PC. Sur chaque poste, sélectionne ta console et lance **Tester seul → Vérifier les fichiers**. Le salon prépare son propre moteur dans `Duo-42`, `Duo-07` ou `Duo-06` à partir du launcher, de la coop installée et des fichiers graphiques de la base HNH. Il vérifie les 179 fichiers avant de jouer. **Dossier du jeu** permet de choisir une autre copie locale pour Duo sans changer le dossier du profil solo. Créez ensuite une nouvelle invitation pour la partie et gardez les salons ouverts.

Si la coop est déjà installée, le launcher la conserve avec ses sauvegardes. Si tu as déjà LarpCity 1.2.4 sur ton PC, tu peux aussi ouvrir **Coop locale → Utiliser une base LarpCity déjà installée**. Pour une installation depuis des ZIP locaux, place les archives intactes `larp-v1.2.4-windows-FULL.zip` et `4PlayersCoop-v1.1.0-Windows-x64.zip` dans le dossier `HNH-GPT-local` avant de cliquer sur **Mettre à jour**.

Le mode Histoire a été testé avec deux clients simulés sur un seul PC. La connexion entre deux réseaux Internet et une partie réelle sur deux PC restent à vérifier. Les repères ne synchronisent ni le scénario officiel, ni l’IA, ni la progression. En cas de coupure pendant un tir partagé, les deux parties peuvent afficher des PV différents. Arrêtez l’essai sur cette cible.

### Régler la génération d’images en Duo

Pour HNH FG ×3 et ×4, sélectionne **PC43 R3** et suis le [guide des réglages](ESSAI-RTX40.md).

Dans la 1.9.42, ouvre **Plus de choix → À distance, à deux → Réglages PC → Génération d’images**. Chaque joueur peut mémoriser son propre choix. La génération est désactivée par défaut. Choisis FSR ×2 ou l’un des multiplicateurs DLSS-G proposés par ton PC, jusqu’à ×4 selon le matériel et le pilote.

Pendant la partie, ouvre **F10 → Picture**. Désactive la génération avant de changer de fournisseur. Choisis **Frame generator** puis **Frame generation**. Laisse la reconstruction active et **Frame Warp** désactivé. Active **Reflex** pour DLSS-G.

### Installer les fichiers DLSS-G pour le solo et le Duo

Clique sur **Paramètres → Mises à jour → Mettre à jour** hors partie. Au redémarrage, la 1.15.8 détecte ta carte et installe automatiquement les six fichiers nécessaires depuis [NVIDIA Streamline 2.14.16](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16). Le transfert habituel du seul kit Streamline fait environ 6,5 Mo. Ouvre **Mises à jour** pour suivre le téléchargement et voir le résultat.

Sur GeForce RTX 50, tu peux choisir ×2, ×3 ou ×4 selon le pilote. Sur GeForce RTX 40, le launcher installe aussi les fichiers et propose DLSS-G ×2. HNH FG propose les modes ×3 et ×4 sur PC43 R3. Les RTX 20 et 30 peuvent utiliser la reconstruction DLSS avec FSR ×2 dans Online. L’installation ne change ni ton pilote ni ton choix de génération d’images. La coop inclut déjà FSR.

Le launcher vérifie les empreintes SHA-256 avant de placer les fichiers dans `modules/streamline-2.14.16`. Ce dossier est partagé par le solo, le Duo et HNH Online. En cas de réparation, le launcher conserve l’ancien dossier à côté du nouveau. Un lien ou un sous-dossier inattendu bloque le remplacement. Si le réseau se coupe, relance le launcher ou clique de nouveau sur **Mettre à jour**, même si la version est déjà à jour. Un kit vérifié est réutilisé hors ligne. En cas de contenu inconnu, le launcher laisse le dossier intact. Conserve tes éventuels ajouts dans un autre dossier avant de réessayer.

## Jouer en solo

### Profil PC43 R4

Le launcher crée le dossier séparé `PC43-R4/Solo-X` à la première préparation. Il copie les sauvegardes et le stockage du premier profil disponible dans cet ordre – R3, PC43, 1.9.42, puis le profil habituel. La progression ne se synchronise ensuite plus entre ces profils. Le cache de R4 démarre vide. Les premières minutes peuvent être moins fluides pendant sa création.

Choisis la génération d’images avant de lancer la partie ou avec F10 en jeu. Si DLSS-G était désactivé au démarrage, relance la partie pour l’activer. Pour quitter R4, reviens au choix du moteur et sélectionne ton ancien profil.

### Profil PC43 R3

Le moteur s’installe automatiquement. Lors de la première utilisation en solo, clique sur **Préparer PC43 R3** pour créer son profil de jeu distinct. Cette opération peut demander plusieurs Go. Le launcher copie la progression du profil PC43 existant, sinon celle de la 1.9.42 ou du profil habituel. Les sauvegardes des profils évoluent ensuite séparément.

### Profil PC 1.9.42

Depuis l’accueil, clique sur **Préparer 1.9.42** pour la console active. Prévois plusieurs Go libres. Le launcher copie la progression, les données de stockage et les caches de shaders et de pipelines du profil habituel dans un nouveau dossier. Les sauvegardes des deux profils évoluent ensuite séparément. Si ta progression se trouve dans un autre profil avancé, garde ce profil pour la retrouver.

### Profil 1.9.31 RC3

Pour reprendre ta progression, reste sur **Habituel** ou sur ton profil avancé 1.9.26 ou 1.9.27 déjà préparé. **Préparer 1.9.31 RC3** crée un profil avancé séparé avec un cache et des sauvegardes vides. Les profils Series X et Series S peuvent partager une installation du jeu. Leurs sauvegardes restent distinctes.

Le profil RC3 démarre en mode **Fluidité**. La Series X demande une sortie 1440p en Vulkan hybride + et la Series S utilise le mode PC adaptatif en 1080p avec DirectX 12. Les réglages de présentation, de mémoire et d’envoi au GPU restent modifiables. Les performances de la RC3 en jeu restent à mesurer.

## Mises à jour

**Depuis la 1.10.6 ou une version publique antérieure**, clique sur **Mises à jour → Mettre à jour**, attends la confirmation puis ferme et rouvre le launcher hors partie une dernière fois. Le nouveau bouton est disponible à partir de la 1.10.7.

**Depuis les versions 1.10.7 à 1.11.12**, clique sur **Mises à jour → Mettre à jour**. **Sur la 1.12.0 ou la 1.12.1**, ouvre **Paramètres → Mises à jour → Mettre à jour** et laisse la fenêtre ouverte. La barre affiche le téléchargement et le volume reçu. Une fois la mise à jour vérifiée, le launcher se ferme, installe la nouvelle version et se rouvre automatiquement. Après le redémarrage, attends la fin de l’installation des composants. Si tu es déjà en 1.15.8, un clic vérifie aussi les composants sans redémarrage.

À partir de la 1.12.3, ouvre simplement le launcher hors partie et laisse-le travailler. Il vérifie la dernière version stable et redémarre automatiquement après la mise à jour. La 1.15.8 conserve le bouton **Mettre à jour** en haut de la fenêtre, à côté du numéro de version. Tu peux aussi ouvrir la page des mises à jour avec **Alt + 7**. Le moteur intégré est vérifié à l’ouverture. Une installation complète reste utilisable hors ligne.

Si nécessaire, choisis **Restaurer la version précédente** et ferme le launcher. La version écartée sera ignorée par la mise à jour automatique. Un retour à une ancienne version privée rétablit aussi son ancien canal de mise à jour.

Le fichier `version.txt` identifie une version stable au format `vX.Y.Z`. Le launcher télécharge ensuite les deux fichiers de cette même version, vérifie la signature RSA avec SHA-256 et compare la version interne avant de remplacer le programme. L’empreinte SHA-256 du moteur est intégrée au launcher signé. La signature du projet est dans le fichier `.sig`. Pour vérifier l’empreinte du téléchargement, compare le résultat de `Get-FileHash .\HNH-GPT-Launcher.exe` avec `SHA256SUMS.txt` sur la page de la version.

## Sources et compilation

Les sources sont disponibles au tag de chaque version. [versions.json](versions.json) donne la version du launcher, la version du moteur et l’empreinte du moteur officiel. Les [sources de Duo et les instructions de compilation](duo/README.md) sont incluses. La reconstruction des modules demande également Python 3, Node.js 24 et CMake 3.24 ou plus récent. Les [instructions du menu](mods/menu/README.md) précisent les outils C++ nécessaires.

Compile aussi [les deux composants HNH Online](online/README.md) avant de lancer le script du launcher. La [construction de R8](online/r8/README.md) est incluse dans les commandes ci-dessous.

Avec PowerShell 7, Visual Studio 2022 et ses outils C++ et .NET Framework 4.8, le SDK Windows et Rust MSVC indiqué dans [rust-toolchain.toml](moteur/rust-toolchain.toml), exécute depuis la racine du dépôt les commandes suivantes.

```powershell
.\Compiler-Moteur.ps1
.\Compiler-R4.ps1
.\online\r8\Compiler-R8.ps1
.\rendu\Compiler-Rendu.ps1
.\mods\moteur\Compiler-Mods.ps1
.\mods\menu\Compiler-Menu.ps1
.\duo\Compiler-Duo.ps1
.\launcher\compiler.ps1 -DuoLocal
.\launcher\tests\Test-GptUpdate.ps1
```

Sur un PC sans installation HNH préalable, les 166 fichiers de rendu du moteur sont fournis par le launcher. Le script [Compiler-Rendu.ps1](rendu/Compiler-Rendu.ps1) les reconstruit avec DXC du SDK Windows 10.0.26100.0 et vérifie leurs empreintes. Les sources HNH 0.7.6, révision 5168dd67, relèvent de la [licence du moteur](moteur/LICENSE). Les bibliothèques Direct3D, DLSS et FSR sont reprises du téléchargement vérifié de la coop.

Le script Compiler-R4.ps1 assemble les 976 fichiers répertoriés dans [r4/sources.sha256](r4/sources.sha256), à partir du dossier commun moteur et des fichiers spécifiques de r4/Moteur. Il vérifie leurs empreintes puis compile le moteur et quatre programmes graphiques de remplacement. Le dossier r4/sortie est réservé aux produits de compilation. Pour vérifier uniquement les sources, ajoute le paramètre -SourcesSeules. Le champ soloR4 de versions.json indique la révision de départ et les empreintes des fichiers distribués. Les chemins de compilation et le dossier des diagnostics sont adaptés à une distribution portable.

Pour contrôler le kit avec le ZIP officiel, lance `py -3 launcher/tests/VerifierStreamline.py chemin/streamline-sdk-v2.14.16.zip`. Pour tester le téléchargement et la réparation hors partie, exécute `.\launcher\tests\Test-Streamline.ps1 -Fichier .\HNH-GPT-Launcher.exe` avec le launcher signé et sa signature à côté. Ce test utilise un dossier temporaire.

Le résultat se trouve dans `launcher\sortie`. Une compilation locale peut avoir une empreinte différente. La clé privée officielle reste sur le poste de publication. Les builds locaux ne sont pas acceptés comme mises à jour officielles. Pour un fork, utilise ta propre paire de clés et change le dépôt de téléchargement.

## Crédits

HNH GPT est dérivé de HNH Launcher et de VODKA par skuza, basé sur larp. Voir [la licence du launcher](LICENSE), [la licence du moteur](moteur/LICENSE) et les mentions des bibliothèques dans les dossiers correspondants. Ce projet indépendant ne contient aucun fichier du jeu.
