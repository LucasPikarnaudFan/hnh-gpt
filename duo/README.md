# HNH Duo dans le launcher 1.14.1

Le salon Duo reste distinct du mode d’essai HNH Online associé au profil Series X sur PC43 R4. Choisis **PC43 R3** pour tester HNH FG ×3 et ×4. Le salon s’ouvre sur PC43 R3. PC43 classique et la [1.9.42 PC](PC42.md) restent disponibles avec leurs réglages précédents. La [1.9.40](online/Duo-C22-07/GUIDE.md) et la [1.9.39.1](online/Duo-C22-06/GUIDE.md) restent disponibles. Les deux joueurs choisissent la même version avant de créer une invitation.

Chaque salon possède son propre jeu de 21 modules dans le sous-dossier interne **online/Duo-C22-05**. Les versions ont chacune leur dossier. PC43 R3 utilise **PC43-R3/Duo-43**. Le solo et le Duo en 1.9.42 utilisent le même exécutable de moteur dans deux espaces séparés.

[Trajet à deux](Sources/Essais/TRAJET.md) · [Défi Aller-retour](Sources/Essais/MISSIONS.md) · [Indicateurs de combat](Sources/Essais/COMBAT.md) · [Crédits et licences](NOTICES.md)

## Connexion en 1.14.1

Le launcher désactive le repère de carte natif pour les parties Duo en réglant `HNH_GPT_1942_MAP=0` sur le processus du salon avant son démarrage. Le radar à l’écran reste disponible. La variable ne change pas pour les autres programmes. Le test du paquet contrôle les valeurs absente, 0, 1 et invalide, avec et sans partie. Le [guide de mise à jour](../README.md#rejoindre-une-partie-après-la-mise-à-jour) couvre aussi les kits autonomes.

## Histoire de l’hôte

Avec PC43 R3, les deux joueurs peuvent [choisir un point de départ commun](../README.md#histoire-de-lhôte-sur-pc43-r3). Les cinq scripts de [histoire](histoire) complètent le salon R3. Le compilateur les embarque dans le launcher. À l’installation, le launcher vérifie leurs empreintes et prépare une copie du salon dans un dossier distinct. Le mode normal conserve ses scripts.

## Reconstruire les modules

Les scripts exécutés sont dans [online](online). Les dossiers [Sources/Moteur](Sources/Moteur), [Sources/Modules](Sources/Modules) et [Sources/Interface](Sources/Interface) fournissent les composants de la 1.9.39.1. La 1.9.40 utilise cette même base et les fichiers de [Sources/07](Sources/07). Le script applique ces modifications dans des copies de travail distinctes. Les sources du moteur solo restent intactes.

La compilation sous Windows x64 demande PowerShell 7.2 ou ultérieur, Visual Studio 2022 avec les outils C++ x64 et .NET Framework 4.8, un SDK Windows, Python 3 avec le lanceur `py`, Node.js 24 et Rust 1.98.1 MSVC. Choisis un chemin court et une copie de travail neuve.

Depuis la racine du dépôt, exécute les commandes suivantes.

```powershell
.\Compiler-Moteur.ps1
.\Compiler-R4.ps1
.\rendu\Compiler-Rendu.ps1
.\mods\moteur\Compiler-Mods.ps1
.\mods\menu\Compiler-Menu.ps1
.\duo\Compiler-Duo.ps1
.\launcher\compiler.ps1 -DuoLocal
```

Le premier script compile les sept binaires et le moteur de chaque salon, ainsi que la sonde matérielle PC de la 1.9.42. Il recalcule les empreintes des modules et les deux inventaires graphiques admis pour chaque version. Ajoute **-HorsLigne** pour utiliser les dépendances Cargo disponibles localement. Le deuxième script embarque les cinq salons, le moteur R2 de diagnostic et les outils Python de **launcher/analyses**. Les archives sont reconstruites sans échantillons de parties personnelles.

Les binaires de publication restent hors de Git. Pour vérifier les salons en utilisant les moteurs de publication déjà compilés, le premier script accepte **-MoteursOfficiels**. Il contrôle leurs empreintes dans **duo/target/REV/vodka.exe** pour chacune des révisions 42, 07, 06, 43, 43r3 et r2. Sans **-DuoLocal**, le compilateur du launcher attend aussi les sept binaires de chaque salon dans son dossier sous **duo/online** et la sonde **launcher/ressources/HNH-Config.exe**.

Les moteurs PC43, PC43 R3 et R2 utilisent chacun le répertoire **moteur** complété respectivement par **duo/Sources/43/Moteur**, **duo/Sources/43r3/Moteur** et **duo/Sources/r2/Moteur**. Les modules natifs sont partagés avec la 42. Les scripts Node sont propres à chaque salon.

La 1.9.42 reprend les sources de **moteur** avec les modifications de **duo/Sources/42/Moteur**. Les dossiers **Interface** et **Modules** de la 42 contiennent les sources de la sonde, du gestionnaire de session, des personnages, du relais de positions et des activités. Le transport est commun dans **duo/Sources/Reseau**.

## Vérification hors jeu

Depuis le dépôt, exécute la commande suivante avec le chemin du dossier HNH contenant VODKA. Le test télécharge les deux archives officielles de la coop, copie uniquement les shaders attendus et vérifie le moteur dans un dossier temporaire. Le test vérifie les associations Series X et S, le refus des codes de l’autre version et les échanges entre deux salons sur le même PC pour chaque protocole. Aucun jeu n’est lancé.

~~~powershell
.\launcher\tests\Test-CoopAuto.ps1 -Fichier '.\launcher\sortie\HNH GPT Launcher.exe' -BaseHnh 'D:\HNH\outil\hnh-vodka'
~~~

Le paquet de base [4PlayersCoop 1.1.0](https://github.com/vyksav/4PlayersCoop/releases/tag/v1.1.0) est téléchargé directement depuis le projet d’origine à la demande du joueur. Le launcher récupère les composants de [LarpCity 1.2.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.2.4) automatiquement. Il vérifie les deux archives avant extraction et conserve les installations existantes. Aucun de ces deux paquets n’est nécessaire pour compiler Duo ou tester la connexion sans jeu.
