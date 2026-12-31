# HNH Online 2 et R8 PC

Le moteur distribué dans la version 1.15.2 est issu de VODKA et de la révision HNH `7508e3b718e3d23f6b4c0eb59278c657d7022183` avec le correctif R8 PC `07f6bc65`. Il reprend la recherche de la racine du dépôt à l’exécution de la version publique R4 pour éviter de conserver le chemin du poste de compilation. Licence [GPL-3.0-or-later](../../moteur/LICENSE).

La version `hnh-r8pc-online-public-1152` ajoute le créateur de personnage dans le menu F4. Quand le menu Online propose la création, le panneau attend que les réglages F10, les listes et les champs de saisie soient fermés. Une fois fermé par le joueur, le panneau reste fermé pour la même proposition. L’apparence reste locale à ce PC.

Le fichier [sources.sha256](sources.sha256) donne pour chaque fichier son empreinte, son chemin dans le moteur puis son emplacement dans ce dépôt. Les sources communes proviennent des dossiers `moteur`, `r4` et `rendu`. Les autres sont dans [Sources](Sources). Le fichier de test `regle/partie.bin` est constitué de mesures de temps de rendu sur 1 800 images et ne contient aucune sauvegarde. Le programme graphique `rayons.dxil` a sa source `rayons.hlsl` dans le même dossier.

Depuis la racine du dépôt, sous PowerShell 7 avec les outils de compilation du moteur, Rust 1.98.1 MSVC x64 et DXC du SDK Windows 10.0.26100.0, exécute ce bloc.

```powershell
.\online\r8\Compiler-R8.ps1 -Taches 4
```

Le script assemble les 1 372 fichiers vérifiés dans un dossier de travail. Utilise `-SourcesSeules` pour cette étape seule et `-HorsLigne` pour une compilation avec le cache Cargo déjà complet. Le profil de publication cible x86-64-v3. Le script contrôle les 211 fichiers de rendu issus de la compilation et les copie avec le moteur dans le dossier local `sortie`.

Compile aussi [le service et la bibliothèque Online](../README.md) et [le kit de mods](../../mods/menu/README.md). Le launcher installe une copie vérifiée du menu dans le profil Online choisi. [reglages-xs.txt](reglages-xs.txt) donne les réglages par défaut. Le compilateur du launcher contrôle le moteur officiel par son empreinte dans [versions.json](../../versions.json). Pour les builds personnels utilise le paramètre `-DuoLocal`.
