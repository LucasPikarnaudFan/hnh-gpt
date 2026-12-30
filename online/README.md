# Compiler HNH Online

Les sources de HNH Online partent de la révision 56cb697 et intègrent les changements de cadence et de lissage de la 1.15.0, les invitations et les contrôles du rôle de l’hôte de la 1.15.2. Le menu associé est dans [mods/menu](../mods/menu), avec le créateur de personnage, les invitations et les repères de la 1.15.2. Les composants HNH sont sous licence GPL-3.0-or-later. Les dépendances conservent leurs licences respectives.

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
