# HNH GPT 1.10.5 • moteur HNH 1.9.31 RC3 Duo C22-05

## Première connexion

1. Installez le launcher public 1.10.5 sur les deux PC. Chacun a besoin de Windows x64, de .NET Framework 4.8, de Visual C++ x64, de Node.js 24 x64 dans Program Files, d’un processeur x86-64-v3, de sa base HNH et de sa propre copie locale compatible 1.0.2.1.
2. Associez la console dans HNH puis cliquez sur **Installer la coop** si nécessaire. Ouvrez **Online · Duo**. Pour le diagnostic seul, vous pouvez accéder au salon sans configurer le jeu. Pour jouer, utilisez **Dossier du jeu** si vous devez changer le dossier de la console sélectionnée.
3. Dans **Tester seul**, choisissez **Vérifier les fichiers**. Le contrôle n’ouvre aucune partie. Le bouton du partenaire simulé est un essai à pied qui lance le jeu sur un profil neuf.
4. Si vous êtes sur deux réseaux, ouvrez **Héberger → Internet → Tester la connexion à deux sans le jeu** côté X. Envoyez le code en privé. Côté S, cliquez sur **Coller l’invitation → Rejoindre le test**. Comparez les six chiffres de vive voix avant d’accepter. En cas de différence, annulez. Le test dure environ huit secondes.
5. Pour jouer, créez un nouveau code via **Créer l’invitation Internet**. Côté invité, collez-le et cliquez sur **Rejoindre et lancer le jeu**. Confirmez à nouveau le numéro et gardez le salon ouvert. L’invitation expire au bout de deux minutes. Les anciens launchers Duo utilisent un autre protocole.
6. Quittez le jeu normalement avant le salon. Une déconnexion peut laisser le jeu ouvert. Vous pouvez fermer les deux sessions et créer une nouvelle invitation.

## Les essais en jeu libre

**À pied** • Placez-vous dans la même zone sur les deux cartes. Approchez à moins de 10 m et vérifiez que chacun voit son ami marcher. Chaque PC contrôle son personnage et sa caméra. Le réseau ne transporte ni vidéo ni son.

**Trajet à deux** • Repérez une voiture vide du même modèle, au même emplacement et dans le même sens sur les deux PC. Le conducteur X s’installe et attend à l’arrêt. À pied, l’invité S s’approche à moins de 4,5 m de sa voiture et appuie sur **Fin**. Lorsque le représentant du conducteur prend le volant, l’invité monte de lui-même côté passager avant dans les 30 secondes. Attendez la confirmation des deux places. Roulez lentement en ligne droite, arrêtez-vous avant de sortir. Chaque voiture est simulée localement. Un modèle absent ou un écart de trajectoire peut interrompre l’essai. Aucun véhicule de mission.

**Défi Aller-retour** • Regroupez-vous à moins de 10 m. L’hôte appuie sur **PgUp** (Page précédente). L’invité confirme avec PgUp au départ, à 80 m minimum puis au retour. Restez groupés et terminez en moins de trois minutes. **PgDn** interrompt. Cette activité originale de jeu libre ne fait pas progresser le scénario.

**Combats** • À pied, testez la visée, les tirs, le rechargement et la mêlée. Les indicateurs et l’orientation du partenaire reposent sur les informations reçues. Les adversaires, les impacts et les dégâts restent locaux.

## Isolation et mesures

Le launcher prépare le moteur dédié dans `Duo-05/Moteur-HNH` à partir de la RC3 Duo, des fichiers vérifiés de la coop et des shaders de la base HNH. Seul le module C22Duo est copié dans chaque session. Le moteur solo conserve son propre dossier. Chaque partie utilise de nouvelles données locales. Vos progressions solo ne sont ni copiées ni synchronisées. Les associations du salon sont indépendantes des profils solo.

Le profil Fluidité demande DirectX 12, 60 FPS maximum et la génération d’images coupée. La sortie demandée est 2560 × 1440 sur X et 1920 × 1080 sur S. Les deux caches de pipelines du Duo sont distincts et ne dépendent pas de la partie solo. Le premier démarrage peut être long. Le salon conserve un bilan local dans `Duo-05/online/Duo-C22-05/sessions`. Dans images.csv, chaque ligne est un intervalle entre images en microsecondes. Les colonnes window_* décrivent toute une fenêtre et se répètent sur ses lignes. Comptez chacune de ces valeurs une fois par fenêtre. Les images générées sont comptées à part dans window_extra. Les derniers intervalles incomplets peuvent manquer.

Le mode Internet utilise les relais de test iroh de n0, auxquels les adresses réseau et les volumes sont visibles. Une liaison directe peut révéler votre adresse IP au partenaire. Gardez les codes privés et partagez uniquement le lien de téléchargement public. Les interactions sur deux PC X et S restent à valider en jeu.
