# Menu HNH pour le mode histoire hors ligne

Ce dossier contient les sources du module ScriptHook VI et du trainer HNH livrés avec le kit de mods. Le menu nécessite le moteur HNH doté de la prise en charge `LARP_HNH_MENU_MODS`. La table native fournie correspond à la version Xbox 1.0.2.1. Le jeu reste à fournir localement. Le menu est destiné à une utilisation hors ligne.

## Compiler sous Windows x64

Installer Visual Studio 2022 avec le développement de bureau C++, le SDK Windows 10.0.26100.0 et CMake 3.24 ou plus récent. Depuis ce dossier dans PowerShell 7, lancer

```powershell
.\Compiler-Menu.ps1
```

Le script compile en Release et exécute deux tests locaux sans lancer le jeu. Il vérifie la table NativeDB et prépare `sortie/shvi/` pour le répertoire du menu. Ce dossier contient le module principal, le trainer dans `plugins/`, la liste des modèles, la table dans `natives/` et les licences. La compilation utilise uniquement les sources fournies. L'option `-Travail` désigne le dossier de compilation et `-Taches` règle le nombre de tâches simultanées de 1 à 4.

Les tests vérifient la logique du trainer et les fonctions HNH sur des données simulées. Ils ne valident pas la compatibilité en partie.

## Origine et licences

Voir [MENTIONS.txt](MENTIONS.txt) pour les crédits et l'empreinte de la table. Le code est sous [GPL v3 ou ultérieure](LICENSE). La [table NativeDB](nativedb/db/1794606036/native_table_full.json) est sous [CC BY 4.0](LICENSE-CC-BY-4.0.txt). Les bibliothèques [MinHook](tiers/minhook/LICENSE.txt) et [Dear ImGui](tiers/imgui/LICENSE.txt) gardent leurs propres licences.
