# HNH FG ×3 et ×4 pour GeForce RTX 40

Cette édition expérimentale utilise le moteur PC43 R3 en DirectX 12. HNH FG ajoute deux images en ×3 ou trois en ×4 entre les images rendues. Le moteur utilise les vecteurs de mouvement, la profondeur et deux images successives. Il superpose ensuite les éléments d’interface séparés. HNH FG est un mode expérimental du moteur HNH. La sélection DLSS-G reste limitée à ×2 sur RTX 40 dans le launcher.

## Essayer la version 1.11.5

Télécharge **HNH-FG-RTX40-1.11.5-essai.zip** depuis cette préversion GitHub. Le bouton de mise à jour de la version stable ne distribue pas cet essai.

1. Ferme le jeu, la coop et les autres fenêtres du launcher.
2. Extrais **tout le ZIP** dans un dossier. Garde le fichier `.sig` à côté de l’exécutable. Ouvre **HNH-GPT-Launcher.exe** et confirme l’installation de l’essai.
3. Utilise le raccourci **HNH FG RTX 40 - Essai 1.11.5**. Les fichiers, réglages et profils de cette version restent dans **Documents → Codex → HNH-GPT-FG40-1115**. Le launcher stable reste séparé. Le bouton de mise à jour de l’essai vérifie le launcher et le kit NVIDIA sans installer de version stable.
4. Dans **Profils et sauvegardes**, associe ta copie du jeu et ta base HNH compatible. Le jeu et les sauvegardes personnelles ne sont pas inclus. Prévois de la place pour les fichiers et caches du profil d’essai.

## Activer le mode

- En solo, clique sur **Préparer PC43 R3** puis sélectionne **PC43 R3**. Coupe la génération d’images avant de changer de fournisseur. Active la reconstruction DLSS ou FSR et coupe Frame Warp. Dans les réglages d’image, choisis **DirectX 12**, puis **HNH FG · essai → ×3**. Essaie ensuite ×4.
- En coop, prépare la coop et ouvre **Online · Duo → PC43 R3 → Réglages PC**. Choisis **DirectX 12** et **HNH FG ×3 · essai** ou **HNH FG ×4 · essai**. Active la reconstruction DLSS ou FSR et enregistre. Chaque joueur choisit PC43 R3 puis règle son propre PC.
- En jeu, ouvre **F10 → Picture**. Désactive d’abord **Frame generation**, sélectionne **hnh** dans **Frame generator**, puis sélectionne **3x** ou **4x** dans **Frame generation**. Laisse la reconstruction DLSS ou FSR active et **Frame Warp** désactivé.

Le moteur peut abandonner des images intermédiaires en cas de retard. Le multiplicateur demandé ne garantit donc pas un gain équivalent de FPS. Des contours dédoublés, des déformations et de la latence sont possibles. Si nécessaire, désactive la génération ou repasse en DLSS-G ×2.

## Ce qui a été vérifié

Le calcul DirectX 12 a été contrôlé sur une scène synthétique en mouvement sur RTX 5080. La détection RTX 40 est simulée dans les tests des réglages. Il reste à mesurer la fluidité et la qualité en jeu sur une vraie RTX 40, en solo et en coop.

Pour revenir à la version stable, ferme l’essai et ouvre ton raccourci habituel **HNH GPT Launcher**. Les sauvegardes de l’essai restent dans son dossier séparé.
