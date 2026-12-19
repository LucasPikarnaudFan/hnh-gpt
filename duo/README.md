# HNH Duo dans le launcher 1.10.6

Le salon par défaut est la [1.9.40 expérimentale](online/Duo-C22-07/GUIDE.md), protocole C22-07. Le bouton [1.9.39.1](online/Duo-C22-06/GUIDE.md) permet les échanges avec un autre joueur en C22-06. Les deux joueurs doivent choisir la même version. Une fois la session ouverte, le choix est verrouillé jusqu’à la fermeture du salon ou la fin du diagnostic.

Chaque version possède un moteur RC3 et un inventaire de 21 modules. Le sous-dossier interne **online/Duo-C22-05** est imposé par les deux moteurs. Le nom du dossier parent distingue les versions publiques, **Duo-07** et **Duo-06**. Les dossiers de la version précédente restent intacts.

[Trajet à deux](Sources/Essais/TRAJET.md) · [Défi Aller-retour](Sources/Essais/MISSIONS.md) · [Indicateurs de combat](Sources/Essais/COMBAT.md) · [Crédits et licences](NOTICES.md)

## Reconstruire les modules

Les scripts exécutés sont dans [online](online). Les dossiers [Sources/Moteur](Sources/Moteur), [Sources/Modules](Sources/Modules) et [Sources/Interface](Sources/Interface) fournissent les composants de la 1.9.39.1. La 1.9.40 utilise cette même base et les fichiers de [Sources/07](Sources/07). Le script applique ces modifications dans des copies de travail distinctes. Les sources du moteur solo restent intactes.

La compilation sous Windows x64 demande PowerShell 7.2 ou ultérieur, Visual Studio 2022 avec les outils C++ x64 et .NET Framework 4.8, un SDK Windows, Python 3 avec le lanceur `py`, Node.js 24 et Rust 1.98.1 MSVC. Choisis un chemin court et une copie de travail neuve.

Depuis la racine du dépôt, après avoir compilé le moteur, exécute les commandes suivantes.

```powershell
.\duo\Compiler-Duo.ps1
.\launcher\compiler.ps1 -DuoLocal
```

Le premier script compile les sept binaires et le moteur de chaque salon. Il recalcule les empreintes des modules et les deux inventaires graphiques admis pour chaque version. Ajoute **-HorsLigne** pour utiliser les dépendances Cargo disponibles localement. Le deuxième script embarque tes deux versions.

Les binaires de publication restent hors de Git. Pour vérifier les salons en utilisant les moteurs de publication déjà compilés, le premier script accepte **-MoteursOfficiels**. Il contrôle leurs empreintes dans **duo/target/06/vodka.exe** et **duo/target/07/vodka.exe**. Sans **-DuoLocal**, le compilateur du launcher attend aussi les sept binaires de chaque salon dans son dossier sous **duo/online**.

## Vérification hors jeu

Depuis le dépôt, exécute la commande suivante avec le chemin du dossier HNH contenant VODKA. Le test télécharge les deux archives officielles de la coop, copie uniquement les shaders attendus et vérifie le moteur dans un dossier temporaire. Le test vérifie les associations Series X et S, le refus des codes de l’autre version et les échanges entre deux salons sur le même PC pour chaque protocole. Aucun jeu n’est lancé.

~~~powershell
.\launcher\tests\Test-CoopAuto.ps1 -Fichier '.\launcher\sortie\HNH GPT Launcher.exe' -BaseHnh 'D:\HNH\outil\hnh-vodka'
~~~

Le paquet de base [4PlayersCoop 1.1.0](https://github.com/vyksav/4PlayersCoop/releases/tag/v1.1.0) est téléchargé directement depuis le projet d’origine à la demande du joueur. Le launcher récupère les composants de [LarpCity 1.2.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.2.4) automatiquement. Il vérifie les deux archives avant extraction et conserve les installations existantes. Aucun de ces deux paquets n’est nécessaire pour compiler Duo ou tester la connexion sans jeu.
