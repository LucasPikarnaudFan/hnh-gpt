# HNH Duo · sources autonomes du banc Windows x64

Version de travail du 19 décembre 2026. Conserver l'arborescence complète sous un dossier local de test accessible en écriture. Les sous-dossiers de work sont interdépendants. Les sources permettent de reconstruire les programmes locaux. La validation sur deux machines avec rendu réel et le lancement d'une mission restent à effectuer.

## Outils déjà installés à prévoir sur le PC cible

- Windows x64, PowerShell 7.2 ou ultérieur.
- Rust édition 2024, cible x86_64-pc-windows-msvc, rustc.exe dans le PATH. Les bancs d'origine ont utilisé rustc 1.98.1 et 1.100.1. Aucune dépendance Cargo.
- Outils de compilation Microsoft Visual C++ x64 avec C++17 et Windows SDK. Les scripts trouvent vcvars64.bat par vswhere.exe de Visual Studio Installer.
- Python 3.10 ou ultérieur avec le lanceur py.exe, uniquement la bibliothèque standard.
- Node.js 24 x64 dans le PATH et OpenSSL fourni par Git pour Windows à l'emplacement C:\Program Files\Git\mingw64\bin\openssl.exe. Le banc initial a utilisé Node 24.19.0. Aucun paquet npm, aucun compte ni certificat à importer.

## Reconstruire sans jeu

Dans PowerShell, depuis le dossier contenant ce document, utiliser l'une des commandes suivantes.

```powershell
.\Recompiler.ps1 -VerifierSeulement
.\Recompiler.ps1
.\Recompiler.ps1 -TestsLocaux
```

La première vérifie chaque taille et empreinte décrite par SOURCES.json. Le manifeste comprend les scripts de l’interface et les sources. Il ne s’inclut pas lui-même. Voir COMMENCER.md pour le mode Duo. Le contrôle vérifie la cohérence de la copie. Confirmer l'empreinte du manifeste auprès de l'expéditeur pour en vérifier la provenance.

La deuxième reconstruit les quatre exécutables en dessous de work/C22-duo. Elle ne lance aucun jeu ou service. La troisième ajoute les tests Rust, les contrôles Node et les échanges entre processus sur la boucle locale. Exécuter sur une copie de travail, car les sorties de tests sont produites au même endroit.

| Sortie | Fonction et dépendance principale |
| --- | --- |
| poses/relais.exe | Interpolation et conversion des poses CM02/HNHC, avec C22-V2-integration et A3 |
| sections/sections.exe | Section Windows locale d'échange avec le simulateur et validation des poses |
| acteurs/duo_section_test.exe | Simulateur C++ utilisant A2, sans moteur ni archive du mod |
| monde/garde.exe | Observateur des transitions de présence, avec A4 et A5 |

Les sources JavaScript de transport s'utilisent directement par Node. Aucun de ces outils ne valide une partie Internet, une mission ou l'accès à une sauvegarde. Toute nouvelle adresse hors boucle locale demeure sur option explicite. Une invitation contient un certificat public éphémère à échanger par un canal authentifié. Ne jamais archiver les codes, adresses, positions ou identifiants de session.

## Option de compilation du module de test

La commande ` .\Recompiler.ps1 -AvecModule ` nécessite sur le PC cible le ZIP original `Downloads\4PlayersCoop-v1.1.0-Corresponding-Source.zip` du compte Windows, avec l'empreinte SHA-256 `EC066C88432460F7BDAD643D4012C275E16D980A36BFCEBDEB80CE75AB67FF91`. Il doit déjà être disponible localement. Le générateur vérifie son empreinte et lit les sources et en-têtes attendus. Il ne lance pas et n'installe pas le module produit. Avec `-TestsLocaux`, le modèle du personnage utilise un double de simulation. Les sources produites à partir de cette archive et les binaires locaux ne font pas partie de cette distribution.

La variante de compatibilité se compile séparément par `work\C22-duo\acteurs\Compat.ps1` avec le même ZIP et les mêmes outils. Elle n'installe rien. Les deux côtés doivent utiliser le même mode pour le transport. Le mode par défaut diagnostic est isolé des modes partie et temoin par ALPN.

## Provenance et limites

- Code HNH sous GPL-3.0-or-later. Texte conservé dans work/C22-V2-integration/LICENSE. Les sources de travail des missions, trajectoires, acteurs et véhicules sont reprises directement. Le commentaire initial de wire.rs est rendu relatif. Le script de vérification des poses ne calcule plus l'empreinte d'un fichier historique non importé. Le script de vérification du monde local trouve le compilateur par le PATH et possède une option de compilation seule. Ces changements datent du 19 décembre 2026.
- L'énumération de statut incluse dans acteurs/slot_state.inc provient de 4PlayersCoop 1.1.0, probe/coop_menu.h, GPL-3.0-or-later. Elle est conservée dans son espace de noms pour l'interopérabilité du modèle. La licence, les crédits et les notices fournis sont dans acteurs/licences. Les liens internes des notices historiques concernent le paquet d'origine, dont les dépendances ne sont pas incluses. Aucun SDK, table de données, source complète du mod ou exécutable tiers n'est livré.
- Seuls les documents de référence des modules sont conservés. Leurs liens vers des mesures, fichiers générés, DLL et anciennes expériences renvoient à des sorties de travail absentes. Aucune invitation, sauvegarde, cache, installation de jeu, clé privée ou configuration personnelle n'est nécessaire dans cette copie. L'export d'origine ne contient aucun binaire.

