# Compiler HNH Online

Les sources de HNH Online partent de la révision 56cb697. La 1.15.5 ajoute la transmission du salon à un autre joueur, le renouvellement du code et l’échange des éléments de tenue compatibles. En 1.15.7, les places des véhicules suivent les décisions de l’hôte. Après une perte de données, la date d’une pose de voiture cesse d’avancer à la fin de la prédiction. Le code principal du salon permet de revenir tant qu’il reste valide. En 1.15.8, le radar et le suivi des personnages lisent l’âge de la position source avant interpolation. Le délai réseau expire après cinq secondes sans nouvelle réponse valable. En 1.16.0, le [menu](../mods/menu) affiche les points des joueurs sur la carte du jeu et transmet au launcher les informations nécessaires aux pseudos. Mets tous les participants à jour avant de créer un salon dans le HNH Club. Les composants HNH sont sous licence GPL-3.0-or-later. Les dépendances conservent leurs licences respectives.

L’édition 1.17.0-88fef7fc inclut un identifiant public de joueur autorisé à conserver ses mods. La vérification est dans `contrat/src/droits.rs`. Pour votre propre compilation, la commande ci-dessous laisse la liste vide. Les identifiants privés ne sont pas distribués. Une recompilation peut donner un autre identifiant de compatibilité. Pour jouer ensemble, utilisez le même fichier sur chaque PC.

Avec Rustup, les outils C++ MSVC et le SDK Windows, exécute ce bloc PowerShell 7 depuis le dossier `online`. Le fichier `rust-toolchain.toml` sélectionne Rust 1.98.1. Les deux projets utilisent la copie de netwatch fournie ici.

```powershell
Remove-Item Env:HNH_CLES_MODS,Env:HNH_PCS_CLES -ErrorAction SilentlyContinue
$target = Join-Path $PWD 'target'
$release = Join-Path $target 'x86_64-pc-windows-msvc\release'
foreach ($projet in 'transport','outil') {
    cargo build --manifest-path ".\$projet\Cargo.toml" --release --locked --target x86_64-pc-windows-msvc --target-dir $target
    if ($LASTEXITCODE) { throw "Échec de compilation de $projet" }
}
New-Item -ItemType Directory -Force -Path .\sortie | Out-Null
Copy-Item -LiteralPath "$release\hnh_online.dll","$release\hnh-online.exe" -Destination .\sortie
```

Reprends ensuite la [compilation du launcher](../README.md#sources-et-compilation) à la racine du dépôt. Le script `launcher/compiler.ps1 -DuoLocal` accepte les empreintes locales. La publication officielle vérifie les deux fichiers avec le champ `online` de [versions.json](../versions.json) avant de les intégrer au launcher. Les identités et la progression des joueurs sont créées sur leur PC.

Pour tester le suivi des véhicules avec les délais, pertes et changements de conducteur simulés, exécute ces commandes dans le dossier `online`.

```powershell
cargo test --locked --manifest-path .\noyau\Cargo.toml --lib --test quatre
cargo test --locked --manifest-path .\transport\Cargo.toml --lib --test seance
```
