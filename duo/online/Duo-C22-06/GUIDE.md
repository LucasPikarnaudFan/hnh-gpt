# HNH Duo 1.9.39.1 expérimental • moteur HNH 1.9.31 RC3 Duo 05

Ouvrez **Online · Duo** dans le launcher public 1.10.6. Choisissez tous les deux **1.9.39.1** dans le salon. Une invitation correspond à une seule version.

## Première connexion

1. Sur les deux PC, installez Node.js 24 x64 dans le dossier habituel et les bibliothèques Visual C++ x64. Le diagnostic reste disponible sans jeu.
2. Pour jouer, associez votre base HNH et votre copie compatible 1.0.2.1, puis cliquez sur **Installer la coop** si elle manque. Ouvrez **Online · Duo** et choisissez Series X ou Series S. Vérifiez le chemin avec **Dossier du jeu**.
3. Dans **Tester seul**, choisissez **Vérifier les fichiers**. Le contrôle n’ouvre aucune partie. Le bouton du partenaire simulé est un essai à pied qui lance le jeu sur un profil neuf.
4. Si vous êtes sur deux réseaux, ouvrez **Héberger → Internet → Tester la connexion à deux sans le jeu** côté X. Envoyez le code en privé. Côté S, cliquez sur **Coller l’invitation → Rejoindre le test**. Comparez les six chiffres de vive voix avant d’accepter. En cas de différence, annulez. Le test dure environ huit secondes.
5. Pour jouer, créez un nouveau code via **Créer l’invitation Internet**. Côté invité, collez-le et cliquez sur **Rejoindre et lancer le jeu**. Confirmez à nouveau le numéro et gardez le salon ouvert. L’invitation expire au bout de deux minutes. Les anciens launchers Duo utilisent un autre protocole.
6. Quittez le jeu normalement avant le salon. Une déconnexion peut laisser le jeu ouvert. Vous pouvez fermer les deux sessions et créer une nouvelle invitation.

## Les essais en jeu libre

**À pied** • Placez-vous dans la même zone sur les deux cartes. Approchez à moins de 10 m et vérifiez que chacun voit son ami marcher. Chaque PC contrôle son personnage et sa caméra. Le réseau ne transporte ni vidéo ni son.

**Trajet à deux** • Repérez une voiture vide du même modèle, au même emplacement et dans le même sens sur les deux PC. Le conducteur X s’installe et attend à l’arrêt. À pied, l’invité S s’approche à moins de 4,5 m de sa voiture et appuie sur **Fin**. Lorsque le représentant du conducteur prend le volant, l’invité monte de lui-même côté passager avant dans les 30 secondes. Attendez la confirmation des deux places. Roulez lentement en ligne droite, arrêtez-vous avant de sortir. Chaque voiture est simulée localement. Un modèle absent ou un écart de trajectoire peut interrompre l’essai. Aucun véhicule de mission.

**Défi Aller-retour** • Regroupez-vous à moins de 10 m. L’hôte appuie sur **PgUp** (Page précédente). L’invité confirme avec PgUp au départ, à 80 m minimum puis au retour. Restez groupés et terminez en moins de trois minutes. **PgDn** interrompt. Cette activité originale de jeu libre ne fait pas progresser le scénario.

## Repères du scénario

À pied et proches, l’hôte X propose un repère avec **Début** (Home). L’invité S lit l’objectif de son propre jeu et ne valide avec **Début** que s’il voit le même objectif. Le numéro affiché est un repère choisi par vous deux. Le programme ne lit pas le numéro de mission officiel. Chaque joueur doit avoir accès à la mission dans sa session locale. Une suspension après fondu, changement de personnage ou perte de liaison nécessite une nouvelle confirmation.

Si vos parties divergent, **Inser** signale le désaccord. Pour reprendre le même repère, X puis S font **Début**. Pour arrêter après interruption ou désaccord, X puis S font **Inser**. Répétez la confirmation de jeu libre avant toute sélection d’ennemi.

Pas de lancement automatique de mission, de synchronisation des scripts, des cinématiques, de l’inventaire ou des récompenses. La progression n’est pas transférée. Les dégâts combinés sont désactivés pendant cet accord.

## Un adversaire en jeu libre

1. Vérifiez que vous êtes tous les deux hors mission, à pied et proches. Chacun appuie une fois sur **Inser** pour confirmer le jeu libre. Répétez après une interruption. Le logiciel ne peut pas exclure la présence de tout script d’histoire en arrière-plan.
2. X vise librement un adversaire isolé déjà hostile et appuie sur **Suppr**. Maintenir la visée pendant la vérification. Dans les 12 secondes, S vise la même cible sur sa carte et appuie sur **Suppr**. Suppr permet aussi d’annuler. Une cible absente, ambiguë, protégée ou différente doit être refusée. L’autorisation dure au maximum 20 secondes.
3. Attendez tous les deux **Tir duo**. Effectuez chacun un seul tir léger sur votre cible. Le test exige deux impacts attribués, une même vie initiale, la même baisse et un échange dans les 1,6 seconde après le premier impact. La correction est plafonnée à 32 PV et à un quart de la vie initiale. Elle doit conserver plus de la moitié de la vie maximale et au moins 20 PV. Les effets naturels du jeu restent locaux.
4. Si l’un des joueurs voit un refus ou si une coupure intervient entre les deux applications, comparez les états et abandonnez la cible en cas de divergence. Aucune correction à distance des joueurs, de l’IA, des morts ou du butin. Un tir solitaire ne se propage pas. Sans affichage de contrôle, ne tentez pas l’essai.

## Observations

Une écriture sans confirmation est signalée par verificationPV dans bilan.json lorsque la trace est disponible. Ne reprenez pas un tir interrompu. Les compteurs story, enemy et damage comptent des messages reçus, même si aucune action n’est appliquée. Les preuves plus fortes sont les lignes « manual agreement only », « target confirmed locally », « paired damage local readback » et « paired damage both confirmed » dans runtime/shvi/shvi.log de chaque session. Le HUD, la détection d’un adversaire et la lecture réelle des impacts restent à vérifier en jeu. Les essais hors jeu ne les démontrent pas.

## Isolation et mesures

Le moteur est Moteur-HNH/vodka.exe, recompilé depuis la RC3 HNH avec l’interface de mod pour Duo. Seul le module C22Duo est copié dans chaque session. Le moteur solo conserve son propre dossier. Chaque partie utilise de nouvelles données locales. Vos progressions solo ne sont ni copiées ni synchronisées. Chaque version du salon conserve ses propres sessions et caches X et S.

Le profil Fluidité demande DirectX 12, 60 FPS réels maximum. La génération démarre désactivée sur chaque nouveau profil temporaire. Sur chaque PC, ouvrez **F10 → Picture → Frame generator**, puis sélectionnez **Frame generation → 2x**. Pour changer de fournisseur, repassez d’abord sur Off. Laissez Upscaler actif, Reflex sur On pour DLSS-G et Frame Warp désactivé. FSR ×2 est fourni. DLSS-G dépend du pilote, de la carte et du kit NVIDIA Streamline 2.14.16 reconnu en local. Le téléchargement n’inclut pas ce kit. Le launcher vérifie le kit local dans modules/streamline-2.14.16. Ne confondez pas DLSS de reconstruction avec DLSS-G. Le compteur des images générées permet de vérifier le résultat. La sortie demandée est 2560 × 1440 sur X et 1920 × 1080 sur S. Les deux caches de pipelines du Duo sont distincts et ne dépendent pas de la partie solo. Le premier démarrage peut être long. Le salon conserve un bilan local dans online/Duo-C22-05/sessions. Dans images.csv, chaque ligne est un intervalle entre images en microsecondes. Les colonnes window_* décrivent toute une fenêtre et se répètent sur ses lignes. Comptez chacune de ces valeurs une fois par fenêtre. Les images générées sont comptées à part dans window_extra. Les derniers intervalles incomplets peuvent manquer.

Le mode Internet utilise les relais de test iroh de n0, auxquels les adresses réseau et les volumes sont visibles. Une liaison directe peut révéler votre adresse IP au partenaire. Gardez les codes privés et partagez uniquement le lien du launcher. Les interactions sur deux PC X et S restent à valider en jeu.
