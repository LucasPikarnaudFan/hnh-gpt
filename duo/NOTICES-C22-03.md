# HNH Duo C22-03 • sources, licences et modifications

Version de travail du 19 décembre 2026. Contributions HNH sous GPL-3.0-or-later. Distribution sans garantie. Les textes, auteurs et licences indiqués dans les sources et notices de chaque composant restent applicables. Aucune licence n'est accordée sur le jeu ou les marques associées.

## Interface et réseau

- HNH-Duo.exe et SessionDuo.exe sont reconstruits depuis Sources/Interface par les recettes compiler.ps1 et compiler-session.ps1. Les scripts exécutés par le salon figurent en clair dans online/Duo-C22-03. Ce sont ces versions qui font foi pour C22-03. Leur inventaire est incorporé à l'exécutable WPF et conservé avec ses sources.
- Le programme hnh-reseau utilise iroh. Sources/Reseau contient Cargo.toml, Cargo.lock, le code du programme, la licence GPL, NOTICES.txt pour les dépendances et LIRE.md pour sa reconstruction. Ne pas utiliser le mode de simulation de réseau pour reconstruire une version destinée à Internet.
- Les quatre autres outils sont sections/sections.exe, poses/relais.exe, monde/garde.exe et acteurs/duo_section_test.exe. Depuis une **copie** de Sources/Modules, exécuter Recompiler.ps1 sans option pour reconstruire ces outils. Lire LIRE.md pour les prérequis. Les documents du paquet source 1.9.33 et son manifeste SOURCES.json sont historiques. Ils ne décrivent pas la fenêtre et le réseau C22-03.

## Module local de représentation du partenaire

La DLL C22Duo.compat.dll est un composant HNH modifié dérivé de 4PlayersCoop 1.1.0, sous GPL-3.0-or-later. Le code de coopération est attribué au projet 4PlayersCoop. Les sources modifiées de HNH et les en-têtes sont disponibles dans Sources/Modules/work/C22-duo/acteurs. Le sous-dossier licences conserve les notices d'origine, le texte GPL et les attributions relatives au SDK libre. Les références aux composants du paquet amont complet figurent à titre historique.

- 4PlayersCoop, version 1.1.0, copyright de ses auteurs. Le nom de l'archive source de référence est 4PlayersCoop-v1.1.0-Corresponding-Source.zip. Son SHA-256 est EC066C88432460F7BDAD643D4012C275E16D980A36BFCEBDEB80CE75AB67FF91.
- [ScriptHook VI 0.1.0](https://github.com/modpapi/scripthook-vi/tree/78032d49a1e67941f370962707bb324670f82ca1), copyright © 2026 les contributeurs du projet, GPL-3.0-or-later. Copie conforme des en-têtes de programmation nécessaires figurant dans le paquet source de 4PlayersCoop, à l'exception du remplacement explicite ci-dessous.
- GTA VI NativeDB from [ScriptHook VI](https://github.com/modpapi/scripthook-vi), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) pour les droits détenus par ses contributeurs. Les en-têtes d'interface générés fournis par le projet amont conservent leurs noms techniques et indices de confiance. Voir NativeDB-README.md et NativeDB-CC-BY-4.0.txt dans le dossier licences. Aucune base de données brute, table de personnages, archive de scripts ou ressource graphique du jeu n'est fournie.

HNH reprend les définitions de coopération utiles dans story_compat.cpp et branche duo_compat_host.inl sur un seul partenaire. La caméra, le clavier et la simulation restent locaux. Les outils de génération d'origine sont fournis pour la traçabilité. compat.sha256 décrit l'ancien module C22-02 et la provenance des entrées du générateur. Son empreinte de DLL et celle de sa table d'origine sont **obsolètes pour C22-03**.

La variante C22-03 remplace entièrement trainer_data.inc par une source HNH contenant neuf déclarations neutres pour les menus inutilisés. Aucun contenu de la table d'origine n'a été repris. Le mod utilise la fonction spawn.clone, qui détermine le modèle à partir du joueur présent. La logique de cette fonction, le contrôle du propriétaire et les en-têtes de communication n'ont pas changé. La vérification hors jeu ne garantit pas la réussite de la création du personnage en partie.

## Reconstruction du module C22-03

Dans une copie de travail complète de Sources/Modules, ouvrir PowerShell depuis work/C22-duo/acteurs et utiliser les outils MSVC x64 de Visual Studio 2022 et un SDK Windows local.

~~~powershell
.\Recompiler-C22-03.ps1
~~~

Cette recette compile directement story_compat.cpp avec les en-têtes inclus. Elle ne requiert ni le jeu, ni les anciens générateurs, ni le ZIP tiers. La sortie se trouve dans build-c22-03/C22Duo.compat.dll. La recette vérifie les dépendances et le point d'entrée sans charger la DLL. L'empreinte de référence est BCC98A1F646D97B2F0914D77E3C10A9AD65CD4BD9839E08332AC812A49DB8BF0. Une autre version de compilateur peut changer cette empreinte. Conserver toute reconstruction dans un dossier de développement distinct.

Ne pas utiliser les anciennes options AvecModule ou AvecJeu pour reconstruire la version C22-03. Ces options correspondent au programme historique avec son propre contrat et ses entrées amont.
