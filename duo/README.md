# HNH Duo C22-05

Le launcher public 1.10.5 embarque les 21 fichiers de la version C22-05 du salon. La rubrique **Online** donne accès au diagnostic et à la coop à deux. Les deux personnes peuvent utiliser le même launcher public. Aucun kit privé à échanger.

[Trajet à deux](Sources/Essais/TRAJET.md) · [Défi Aller-retour](Sources/Essais/MISSIONS.md) · [Indicateurs de combat](Sources/Essais/COMBAT.md)

## Reconstruire les modules

Les scripts exécutés par le salon sont dans [online/Duo-C22-05](online/Duo-C22-05). Les sources natives et les notices sont dans [Sources](Sources). Voir aussi les [crédits et licences](NOTICES-C22-05.md). Les documents plus anciens de la branche C22 sont conservés avec les sources techniques. Utilise les instructions suivantes pour la version 1.10.5.

La compilation sous Windows x64 demande PowerShell 7.2 ou ultérieur, Visual Studio 2022 avec les outils C++ x64 et .NET Framework 4.8, un SDK Windows, Python 3 avec le lanceur `py`, Node.js 24 et Rust 1.98.1 MSVC. Choisis un chemin court et une copie de travail neuve.

Depuis la racine du dépôt, après avoir compilé le moteur, exécute les commandes suivantes.

```powershell
.\duo\Compiler-Duo.ps1
.\launcher\compiler.ps1 -DuoLocal
```

Le premier script compile les sept modules et le moteur RC3 dédié dans la sortie locale de Duo. Les trois fichiers de [Sources/Moteur](Sources/Moteur/apps/larp/src) complètent ou remplacent ceux de la RC3 solo dans une copie de travail. Le script recalcule les empreintes des modules et les deux inventaires admis pour le rendu. Ajoute l’option **-HorsLigne** si les dépendances Cargo sont disponibles localement. Le deuxième script embarque tes modules, ton moteur Duo et leurs empreintes. Les inventaires officiels sont conservés.

Pour reproduire la publication avec les binaires officiels, le compilateur du launcher attend les sept binaires dans **duo/online/Duo-C22-05** et le moteur dans **duo/target/vodka.exe**. Les binaires compilés restent hors de Git. Les bibliothèques et les shaders sont lus chez le joueur à partir de la coop et de sa base HNH. Chaque variante de rendu est contrôlée dans son intégralité.

## Vérification hors jeu

Depuis le dépôt, exécute la commande suivante avec le chemin du dossier HNH contenant VODKA. Le test télécharge les deux archives officielles de la coop, copie uniquement les shaders attendus et vérifie le moteur dans un dossier temporaire. Deux salons locaux simulent un diagnostic sur le même PC. Aucun jeu n’est lancé.

~~~powershell
.\launcher\tests\Test-CoopAuto.ps1 -Fichier '.\launcher\sortie\HNH GPT Launcher.exe' -BaseHnh 'D:\HNH\outil\hnh-vodka'
~~~

Le paquet de base [4PlayersCoop 1.1.0](https://github.com/vyksav/4PlayersCoop/releases/tag/v1.1.0) est téléchargé directement depuis le projet d’origine à la demande du joueur. Le launcher récupère les composants de [LarpCity 1.2.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.2.4) automatiquement. Il vérifie les deux archives avant extraction et conserve les installations existantes. Aucun de ces deux paquets n’est nécessaire pour compiler Duo ou tester la connexion sans jeu.
