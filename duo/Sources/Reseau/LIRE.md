# HNH réseau • source du composant Internet C22-03

Code original du 19 décembre 2026 sous GPL-3.0-or-later. Le fichier NOTICES.txt réunit les références et textes fournis avec les dépendances résolues pour Windows x64. Le module natif utilise iroh 1.7.0. Les identités sont temporaires. Pas de publication dans un annuaire ni de configuration automatique des ports du routeur. Le parent contrôle le salon, les invitations et les admissions. L'arrêt de son canal de commande termine le processus.

## Reconstruction facultative hors du dossier utilisé en jeu

Depuis une copie des sources, avec Rust 1.98.1 x64 MSVC, les outils de construction Visual Studio 2022 et un SDK Windows, ouvrir PowerShell. Le premier téléchargement ne porte que sur les dépendances de Cargo.

~~~powershell
$env:RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=/hnh-build"
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo test --release --locked --offline
cargo build --release --locked --offline
~~~

Le binaire attendu se trouve dans target/release/hnh-reseau.exe. L’option facultative --features loopback-bench construit uniquement une variante locale de laboratoire. Les deux binaires ne sont pas interchangeables. Ne pas substituer de fichier dans le paquet vérifié. Une reconstruction personnelle nécessite son propre inventaire d’intégrité et une reconstruction de l’interface.

## Confidentialité et portée

Une action explicite de création ou de connexion Internet déclenche les échanges. Le service tiers peut observer l’adresse IP, les identifiants réseau éphémères, les horaires et les volumes. Une liaison directe peut révéler l’adresse IP au partenaire. Pas de garantie de disponibilité des [relais publics de test](https://docs.iroh.computer/add-a-relay). Ne pas transmettre de code, d’état de partie, de clé ni de journal à un tiers inconnu.
