# HNH GPT pour Windows

[**Télécharger HNH GPT pour Windows x64**](https://github.com/LucasPikarnaudFan/hnh-gpt/releases/latest/download/HNH-GPT-Launcher.exe) · [Versions et empreintes](https://github.com/LucasPikarnaudFan/hnh-gpt/releases)

Un seul téléchargement réunit le launcher et le moteur HNH GPT. Les mises à jour fonctionnent sans compte GitHub. Le jeu, les sauvegardes, les caches et les composants graphiques propriétaires ne sont pas fournis.

## Première installation

Il faut Windows 10 ou 11 x64 avec .NET Framework 4.8, un processeur x86-64-v3 avec AVX2, une installation HNH compatible et ta propre copie locale du jeu. Les bases prises en charge sont HNH 0.7.1 lot 2 et HNH 0.7.6, build 5168dd67. Garde les composants Direct3D de ta base HNH. Certaines options demandent des modules graphiques supplémentaires déjà installés sur ton PC.

1. Ferme le jeu et les autres fenêtres HNH GPT. Télécharge [HNH-GPT-Launcher.exe](https://github.com/LucasPikarnaudFan/hnh-gpt/releases/latest/download/HNH-GPT-Launcher.exe) depuis ce dépôt. Si tu utilisais le launcher privé, fais cette étape une fois pour passer au canal public.
2. Ouvre le fichier et confirme l’installation. Le programme récupère sa signature sur GitHub si elle ne se trouve pas à côté du fichier. Il crée un raccourci **HNH GPT Launcher** sur le Bureau.
3. Si ton profil GPT existe déjà, tu le retrouves au démarrage. Sinon, ouvre **Profils et sauvegardes** et choisis **Associer Series X** ou **Associer Series S**. Choisis l’exécutable de ta copie locale puis, si demandé, le fichier `VODKA\vodka.exe` de ton installation HNH.

Le dossier utilisé est `%USERPROFILE%\Documents\Codex\HNH-GPT-local`. Le moteur GPT s’installe dans un sous-dossier distinct. Le launcher vérifie le moteur et utilise le composant Direct3D de l’installation locale. Le profil de jeu, les réglages et les sauvegardes restent sur le PC.

## Moteur 1.9.27

Le launcher 1.10.2 intègre le moteur 1.9.27. Pour continuer ta partie avec les mêmes réglages et sauvegardes, choisis **Habituel**. Si tu avais un profil avancé Series X en 1.9.26, il reste accessible avec son moteur et sa progression.

Tu peux associer Series S seule. Pour utiliser les deux profils, associe deux installations locales distinctes de l’édition correspondante. Le choix du profil ne convertit pas les fichiers du jeu.

Sur l’accueil, **Préparer 1.9.27** crée un profil avancé pour la console sélectionnée. Il démarre avec des sauvegardes et un cache vides. Le premier lancement peut être plus lent. Chaque console a ses propres réglages et sa propre progression.

| Réglage initial du nouveau profil | Series X | Series S |
| --- | --- | --- |
| Mode | A Réactif | PC adaptatif |
| Présentation | Vulkan hybride + | DirectX 12 |
| Résolution demandée | 2560 × 1440 | 1920 × 1080 |
| Textures | Niveau complet | Un niveau en dessous |

La génération d’images est désactivée au départ et les envois GPU utilisent le mode Standard. **Réglages du jeu** permet de choisir la présentation, la mémoire, les commandes et les profils A/B. La reconstruction dépend de la carte et des modules disponibles.

Pour changer de console, reviens à **Partie habituelle**, puis ouvre **Profils**. Le nouveau profil Series S a été testé hors jeu. Le rendu, la stabilité et les sauvegardes en partie restent à valider.

## Mises à jour

À l’ouverture hors partie, le launcher vérifie la dernière version stable. Pour relancer la vérification, clique sur **Mises à jour → Mettre à jour**. Attends le message de confirmation, ferme le launcher hors partie puis rouvre-le. Le moteur intégré est vérifié à l’ouverture. La version installée reste disponible hors ligne.

Si nécessaire, choisis **Restaurer la version précédente** et ferme le launcher. La version écartée sera ignorée par la mise à jour automatique. Un retour à une ancienne version privée rétablit aussi son ancien canal de mise à jour.

Le fichier `version.txt` identifie une version stable au format `vX.Y.Z`. Le launcher télécharge ensuite les deux fichiers de cette même version, vérifie la signature RSA avec SHA-256 et compare la version interne avant de remplacer le programme. L’empreinte SHA-256 du moteur est intégrée au launcher signé. La signature du projet est dans le fichier `.sig`. Pour vérifier l’empreinte du téléchargement, compare le résultat de `Get-FileHash .\HNH-GPT-Launcher.exe` avec `SHA256SUMS.txt` sur la page de la version.

## Sources et compilation

Les sources sont disponibles au tag de chaque version. [versions.json](versions.json) donne la version du launcher, la version du moteur et l’empreinte du moteur officiel. Les profils expérimentaux de développement dépendent de dossiers privés qui ne sont pas distribués.

Avec PowerShell 7, Visual Studio 2022 et ses outils C++ et .NET Framework 4.8, le SDK Windows et Rust MSVC indiqué dans [rust-toolchain.toml](moteur/rust-toolchain.toml), exécute depuis la racine du dépôt les commandes suivantes.

```powershell
.\Compiler-Moteur.ps1
.\launcher\compiler.ps1
.\launcher\tests\Test-GptUpdate.ps1
```

Le résultat se trouve dans `launcher\sortie`. Une compilation locale peut avoir une empreinte différente. La clé privée officielle reste sur le poste de publication. Les builds locaux ne sont pas acceptés comme mises à jour officielles. Pour un fork, utilise ta propre paire de clés et change le dépôt de téléchargement.

## Crédits

HNH GPT est dérivé de HNH Launcher et de VODKA par skuza, basé sur larp. Voir [la licence du launcher](LICENSE), [la licence du moteur](moteur/LICENSE) et les mentions des bibliothèques dans les dossiers correspondants. Ce projet indépendant ne contient aucun fichier du jeu.
