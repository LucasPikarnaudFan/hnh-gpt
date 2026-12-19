# HNH Duo C22-03

Le launcher public 1.10.4 embarque les 21 fichiers de la version C22-03 du salon. La rubrique **Online** donne accès au diagnostic et à la coop à deux. Les deux personnes peuvent utiliser le même launcher public. Aucun kit privé à échanger.

## Reconstruire les modules

Les scripts exécutés par le salon sont dans [online/Duo-C22-03](online/Duo-C22-03). Les sources natives et les notices sont dans [Sources](Sources). Voir aussi les [crédits et licences](NOTICES-C22-03.md). Les documents plus anciens de la branche C22 sont conservés avec les sources techniques. Utilise les instructions suivantes pour la version 1.10.4.

La compilation sous Windows x64 demande PowerShell 7.2 ou ultérieur, Visual Studio 2022 avec les outils C++ x64 et .NET Framework 4.8, un SDK Windows, Python 3 avec le lanceur `py`, Node.js 24 et Rust 1.98.1 MSVC. Choisis un chemin court et une copie de travail neuve.

Depuis la racine du dépôt, après avoir compilé le moteur, exécute les commandes suivantes.

```powershell
.\duo\Compiler-Duo.ps1
.\launcher\compiler.ps1 -DuoLocal
```

Le premier script compile les sept modules dans `duo\sortie`, puis calcule les empreintes des fichiers locaux. Il conserve l’inventaire officiel. Ajoute `-HorsLigne` au premier script si les dépendances Cargo sont disponibles localement. Le deuxième script embarque tes modules locaux et leurs empreintes. Sans `-DuoLocal`, il attend les sept binaires de publication dans `duo\online\Duo-C22-03` et compare les 21 fichiers à l’inventaire officiel. Les binaires compilés restent hors de Git.

Le paquet de base [4PlayersCoop 1.1.0](https://github.com/vyksav/4PlayersCoop/releases/tag/v1.1.0) est téléchargé directement depuis le projet d’origine à la demande du joueur. Le launcher récupère les composants de [LarpCity 1.2.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.2.4) automatiquement. Il vérifie les deux archives avant extraction et conserve les installations existantes. Aucun de ces deux paquets n’est nécessaire pour compiler Duo ou tester la connexion sans jeu.
