# HNH Duo 1.9.42, C22-06 et C22-07 • sources, licences et modifications

Version de travail du 20 décembre 2026. Contributions HNH sous GPL-3.0-or-later. Distribution sans garantie. Les textes, auteurs et licences indiqués dans les sources et notices de chaque composant restent applicables. Aucune licence n'est accordée sur le jeu ou les marques associées.

## Ajouts de la 1.9.42

Le moteur commun, la sonde PC, les réglages, les activités, la gestion des sessions et le relais de positions sont fournis avec leurs sources. Les adaptations liées à 4PlayersCoop 1.1.0 conservent leurs mentions et licences. Voir [les notices de la 1.9.42](Sources/42/Modules/Licences), [les crédits du module](Sources/42/Modules/work/C22-10/mouvement/acteurs/licences), [le transport](Sources/Reseau) et [la procédure de compilation](README.md).

## Interface et réseau

- L’interface est intégrée au launcher WPF dans le dossier launcher/src. SessionDuo.exe est reconstruit depuis Sources/Interface par compiler-session.ps1. Le moteur RC3 Duo combine les sources du moteur solo et les modifications dans Sources/Moteur, dont l’interface d’accueil dérivée des sources 4PlayersCoop 1.1.0. Les scripts exécutés par le salon figurent en clair dans online/Duo-C22-06 et online/Duo-C22-07. La version 1.9.40 complète les sources de la 1.9.39.1 avec le contenu de Sources/07. Leur inventaire est incorporé à l'exécutable WPF et conservé avec ses sources.
- Le programme hnh-reseau utilise iroh. Sources/Reseau contient Cargo.toml, Cargo.lock, le code du programme, la licence GPL, NOTICES.txt pour les dépendances et LIRE.md pour sa reconstruction. Ne pas utiliser le mode de simulation de réseau pour reconstruire une version destinée à Internet.
- Les quatre autres outils sont sections/sections.exe, poses/relais.exe, monde/garde.exe et acteurs/duo_section_test.exe. Depuis une **copie** de Sources/Modules, exécuter Recompiler.ps1 sans option pour reconstruire ces outils. Lire LIRE.md pour les prérequis. Le manifeste SOURCES.json contrôle les entrées de compilation. Les documents du paquet source 1.9.33 sont historiques. Ils ne décrivent pas la fenêtre et les protocoles actuels.

## Module local de représentation du partenaire

La DLL C22Duo.compat.dll est un composant HNH modifié dérivé de 4PlayersCoop 1.1.0, sous GPL-3.0-or-later. Le code de coopération est attribué au projet 4PlayersCoop. Les sources modifiées de HNH et les en-têtes sont disponibles dans Sources/Modules/work/C22-duo/acteurs. Le sous-dossier licences conserve les notices d'origine, le texte GPL et les attributions relatives au SDK libre. Les références aux composants du paquet amont complet figurent à titre historique.

- 4PlayersCoop, version 1.1.0, copyright de ses auteurs. Le nom de l'archive source de référence est 4PlayersCoop-v1.1.0-Corresponding-Source.zip. Son SHA-256 est EC066C88432460F7BDAD643D4012C275E16D980A36BFCEBDEB80CE75AB67FF91.
- [ScriptHook VI 0.1.0](https://github.com/modpapi/scripthook-vi/tree/78032d49a1e67941f370962707bb324670f82ca1), copyright © 2026 les contributeurs du projet, GPL-3.0-or-later. Copie conforme des en-têtes de programmation nécessaires figurant dans le paquet source de 4PlayersCoop, à l'exception du remplacement explicite ci-dessous.
- GTA VI NativeDB from [ScriptHook VI](https://github.com/modpapi/scripthook-vi), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) pour les droits détenus par ses contributeurs. Les en-têtes d'interface générés fournis par le projet amont conservent leurs noms techniques et indices de confiance. Voir NativeDB-README.md et NativeDB-CC-BY-4.0.txt dans le dossier licences. Aucune base de données brute, table de personnages, archive de scripts ou ressource graphique du jeu n'est fournie.

HNH reprend les définitions de coopération utiles dans story_compat.cpp et branche duo_compat_host.inl sur un seul partenaire. La caméra, le clavier et la simulation restent locaux. Les outils de génération d'origine sont fournis pour la traçabilité. compat.sha256 décrit l'ancien module C22-02 et la provenance des entrées du générateur. Son empreinte de DLL et celle de sa table d'origine sont **obsolètes pour C22-05**.

Depuis C22-03, HNH remplace entièrement trainer_data.inc par une source HNH contenant neuf déclarations neutres pour les menus inutilisés. Aucun contenu de la table d'origine n'a été repris. Le mod utilise la fonction spawn.clone, qui détermine le modèle à partir du joueur présent. La variante C22-05 ajoute le trajet à deux, le défi Aller-retour et les indicateurs de combat. La vérification hors jeu ne garantit pas la réussite de la création du personnage en partie.

## Reconstruction des modules 1.9.42

Exécuter le script Compiler-Duo.ps1 avec le paramètre -Revision 42 depuis une copie de travail. Le script utilise Sources/42/Modules/work/C22-10/mouvement/Verifier.ps1, Sources/42/Modules/relais42/compiler.ps1 et les recettes de Sources/42/Interface. Les empreintes officielles sont dans launcher/ressources/online-42.sha256 et versions.json.

## Reconstruction des modules C22-06 et C22-07

Utiliser le script Compiler-Duo.ps1 décrit dans le guide de compilation. Pour chaque version, après préparation de ses sources, le sous-dossier work/C22-duo/acteurs contient la recette MSVC x64 commune, qui conserve son nom historique.

~~~powershell
.\Recompiler-C22-05.ps1
~~~

Cette recette compile directement story_compat.cpp avec les en-têtes inclus. Elle ne requiert ni le jeu, ni les anciens générateurs, ni le ZIP tiers. La sortie se trouve dans build-c22-05/C22Duo.compat.dll. La recette vérifie les dépendances et le point d'entrée sans charger la DLL. Les empreintes de référence sont dans les inventaires online-06.sha256 et online-07.sha256 du launcher. Une autre version de compilateur peut changer cette empreinte. Conserver toute reconstruction dans un dossier de développement distinct.

Ne pas utiliser les anciennes options AvecModule ou AvecJeu pour reconstruire ces deux versions. Ces options correspondent au programme historique avec son propre contrat et ses entrées amont.
