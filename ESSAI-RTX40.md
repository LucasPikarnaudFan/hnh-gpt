# HNH FG ×3 et ×4 pour GeForce RTX 40

Choisis **PC43 R3** en DirectX 12 pour cet essai. Les modes HNH FG ×3 et ×4 restent réservés au moteur R3. HNH FG ajoute deux images en ×3 ou trois en ×4 entre les images rendues. Le moteur utilise les vecteurs de mouvement, la profondeur et deux images successives. Il superpose ensuite les éléments d’interface séparés. HNH FG est un mode expérimental du moteur HNH. La sélection DLSS-G reste limitée à ×2 sur RTX 40 dans le launcher.

Dans **HNH Online**, utilise [Auto ×2 ou FSR ×2](README.md#génération-dimages-dans-hnh-online). Les réglages ×3 et ×4 décrits ci-dessous concernent le moteur PC43 R3 en solo et en Duo.

## Installer la 1.15.8

1. Ferme le jeu et la coop. À partir de la 1.12.3, ouvre le launcher public et attends la mise à jour automatique. Sur les versions précédentes, lance **Mettre à jour** depuis la page **Mises à jour**. Le launcher installe le moteur PC43 R3 et les modules du salon R3. La génération d’images reste un choix personnel.
2. Pour une première installation, ouvre [HNH-GPT-Launcher.exe](https://github.com/PikarnaudTheGoat/hnh-gpt/releases/latest/download/HNH-GPT-Launcher.exe) et laisse le launcher terminer la préparation. Le jeu et les sauvegardes ne sont pas inclus.
3. Si tu as déjà installé la préversion RTX 40 en ZIP, ferme-la et ouvre le raccourci habituel **HNH GPT Launcher** pour utiliser le canal public. Le raccourci de l’essai reste indépendant.

## Activer le mode

- En solo, ouvre **Paramètres → Version du jeu**, clique sur **Préparer PC43 R3** puis sélectionne **PC43 R3**. Coupe la génération d’images avant de changer de fournisseur. Active la reconstruction DLSS ou FSR et coupe Frame Warp. Dans les réglages d’image, choisis **DirectX 12**, puis **HNH FG · essai → ×3**. Essaie ensuite ×4.
- En coop, prépare la coop et ouvre **Plus de choix → À distance, à deux → PC43 R3 → Réglages PC**. Choisis **DirectX 12** et **HNH FG ×3 · essai** ou **HNH FG ×4 · essai**. Active la reconstruction DLSS ou FSR et enregistre. Chaque joueur choisit PC43 R3 puis règle son propre PC.
- En jeu, ouvre **F10 → Picture**. Désactive d’abord **Frame generation**, sélectionne **hnh** dans **Frame generator**, puis sélectionne **3x** ou **4x** dans **Frame generation**. Laisse la reconstruction DLSS ou FSR active et **Frame Warp** désactivé.

Le moteur peut abandonner des images intermédiaires en cas de retard. Le multiplicateur demandé ne garantit donc pas un gain équivalent de FPS. Des contours dédoublés, des déformations et de la latence sont possibles. Si nécessaire, désactive la génération ou repasse en DLSS-G ×2.

## Ce qui a été vérifié

Le calcul DirectX 12 a été contrôlé sur une scène synthétique en mouvement sur RTX 5080. La détection RTX 40 est simulée dans les tests des réglages. Il reste à mesurer la fluidité et la qualité en jeu sur une vraie RTX 40, en solo et en coop.

Pour désactiver HNH FG, règle la génération d’images sur **Désactivée**. Pour retrouver tes anciennes sauvegardes, sélectionne le profil utilisé avant la mise à jour.
