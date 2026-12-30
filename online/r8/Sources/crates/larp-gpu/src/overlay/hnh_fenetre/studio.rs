// Panneau de personnalisation Online. Aucun rendu de modèle ou chargement de pièce ici.
// La page et ses zones cliquables sont fabriquées ensemble par le peintre habituel.
impl Dessin<'_> {
    fn studio(&mut self, f: Boite, opacity: f32, vivant: bool) -> (f32, Option<f32>) {
        let k = self.k;
        let u = |n: f32| (n * k).round();
        let bleu = teinte(0x49_93_F9);
        let cyan = teinte(0xAC_D5_FF);
        let r = u(25.0);
        self.t.ombre(f, r, u(22.0), 0.54);
        self.t
            .arrondi(f, r, voile(teinte(0x06_12_2B), opacity.max(0.92)));
        self.zone(f, Cible::Fond);
        let b = Boite::new(f.x, f.y, f.l, u(169.0));
        self.zone(b, Cible::Barre);
        // Ciel, monogramme et verres bleus du launcher HNH.
        let clip = self.t.limiter(b);
        self.t.arrondi_degrade(
            Boite::new(b.x, b.y, b.l, b.h + r),
            r,
            teinte(0x0B_27_59),
            teinte(0x05_0F_24),
        );
        let x = f.x + u(579.0);
        let y = f.y + u(120.0);
        let centre = f.y + u(90.0);
        for i in 0..6 {
            self.t
                .rond(x, centre, u(155.0 - 17.0 * i as f32), voile(bleu, 0.038));
        }
        for i in 1..117 {
            let xx = 30 + (i * 127 + i * i * 31) % 676;
            let yy = 6 + (i * 53 + i * i * 3) % 155;
            if xx > 442 || yy < 43 {
                self.t.rond(
                    f.x + u(xx as f32),
                    f.y + u(yy as f32),
                    (k * (0.6 + (i % 5) as f32 * 0.18)).max(0.65),
                    voile(cyan, 0.20 + (i % 6) as f32 * 0.08),
                );
            }
        }
        // Médaillon du profil. Aucune texture du jeu.
        let bulle = Boite::new(x - u(53.0), centre - u(53.0), u(106.0), u(106.0));
        self.t
            .arrondi_degrade(bulle, bulle.l * 0.5, teinte(0x23_57_9E), teinte(0x0D_2C_62));
        self.t
            .contour(bulle, bulle.l * 0.5, self.fin(1.6), voile(cyan, 0.72));
        self.dessin(x, centre, 52.0, TEXTE, '\u{E77B}');
        self.t.remettre(clip);
        self.t.arrondi_degrade(
            Boite::new(f.x, b.bas() - self.fin(1.0), b.l, self.fin(1.0)),
            0.0,
            bleu,
            voile(cyan, 0.14),
        );
        let gauche = f.x + u(32.0);
        let top = f.y + u(22.0);
        for off in [0.0, 16.0] {
            self.t.trait_(
                (gauche + u(off + 7.0), top + u(3.0)),
                (gauche + u(off + 3.0), top + u(23.0)),
                u(8.0),
                TEXTE,
            );
        }
        self.t.trait_(
            (gauche + u(6.0), top + u(12.0)),
            (gauche + u(20.0), top + u(14.0)),
            u(7.0),
            cyan,
        );
        self.texte(
            Boite::new(gauche + u(39.0), top - u(1.0), u(370.0), u(28.0)),
            self.s(21.0, 650),
            cyan,
            0.0,
            "HNH Online",
        );
        self.texte(
            Boite::new(gauche, f.y + u(56.0), u(441.0), u(58.0)),
            self.s(46.0, 750),
            TEXTE,
            0.0,
            self.mot("Mon personnage", "My character"),
        );
        let sous = self.mot("Apparence sur ce PC", "Appearance on this PC");
        self.texte(
            Boite::new(gauche, y, u(344.0), u(44.0)),
            self.s(20.0, 500),
            DOUX,
            0.0,
            sous,
        );
        let fermer = Boite::new(f.droite() - u(66.0), f.y + u(17.0), u(46.0), u(46.0));
        self.t.arrondi(
            fermer,
            fermer.h * 0.5,
            if self.survole(&Cible::Fermer) {
                bleu
            } else {
                voile(FOND, 0.65)
            },
        );
        self.dessin(
            fermer.x + fermer.l * 0.5,
            fermer.milieu(),
            18.0,
            TEXTE,
            '\u{E711}',
        );
        self.zone(fermer, Cible::Fermer);

        let e = self.e;
        let bas = f.bas() - u(167.0);
        let defile = self.page(Boite::new(
            f.x,
            b.bas() + u(6.0),
            f.l,
            bas - b.bas() - u(6.0),
        ));
        self.t.plein(Boite::new(f.x, bas, f.l, self.fin(1.0)), BORD);
        let phrase = e.modele.as_ref().and_then(|m| m.message.as_ref());
        let ligne = e.visee.as_deref().and_then(|id| e.option(id));
        let (c, texte) = if !vivant {
            (
                COUCHANT,
                self.mot("En attente du jeu…", "Waiting for the game…"),
            )
        } else if e.liste.is_some() {
            (
                cyan,
                self.mot(
                    "Choisis un élément dans la liste. Échap pour revenir.",
                    "Choose an item. Press Esc to go back.",
                ),
            )
        } else if let Some((_, ton, t)) =
            phrase.filter(|_| ligne.is_none() || ligne.is_some_and(|o| o.genre == Genre::Bouton))
        {
            (
                match ton {
                    Ton::Bien => cyan,
                    Ton::Refus => REFUS,
                    Ton::Info => DOUX,
                },
                t.as_str(),
            )
        } else if let Some(o) = ligne {
            (DOUX, o.aide.as_str())
        } else {
            (
                DOUX,
                self.mot(
                    "Change les pièces avec les flèches, puis vérifie le résultat avec Aperçu.",
                    "Pick items with the arrows and check your look with Preview.",
                ),
            )
        };
        self.lignes(
            Boite::new(gauche, bas + u(4.0), f.l - u(64.0), u(77.0)),
            c,
            texte,
        );
        // Les actions principales restent accessibles sans faire défiler le vestiaire.
        let commandes = [
            ("online.perso.apercu", self.mot("Aperçu", "Preview")),
            ("online.perso.enregistrer", self.mot("Enregistrer", "Save")),
        ];
        let ligne_bas = bas + u(88.0);
        let mut boutons = Vec::new();
        if let Some(i) = e
            .modele
            .as_ref()
            .and_then(|m| m.pages.iter().position(|p| p.id == "online"))
        {
            boutons.push((Cible::Page(i), self.mot("En ligne", "Online"), false));
        }
        for (id, mot) in commandes {
            // Le raccourci fixe sert quand le bouton est hors de la zone visible.
            let visible = self.mise.zones.iter().any(|(b, c)| {
                matches!(c, Cible::Commande(nom) if nom == id) && b.h >= u(38.0) - 0.1
            });
            if !visible && e.option(id).is_some_and(|r| r.utilisable) {
                boutons.push((
                    Cible::Commande(id.to_owned()),
                    mot,
                    id.ends_with("enregistrer"),
                ));
            }
        }
        let n = boutons.len().max(1) as f32;
        let largeur = (f.l - u(64.0) - u(12.0) * (n - 1.0)) / n;
        for (i, (cible, texte, principal)) in boutons.into_iter().enumerate() {
            let zone = Boite::new(
                gauche + i as f32 * (largeur + u(12.0)),
                ligne_bas,
                largeur,
                u(55.0),
            );
            let rayon = zone.h * 0.5;
            let actif = self.survole(&cible);
            if principal {
                self.t.arrondi_degrade(
                    zone,
                    rayon,
                    if actif { TEXTE } else { teinte(0xC4_E5_FF) },
                    if actif { cyan } else { teinte(0x79_B7_FF) },
                );
            } else {
                self.t.arrondi(
                    zone,
                    rayon,
                    if actif {
                        teinte(0x2F_60_AC)
                    } else {
                        teinte(0x17_32_60)
                    },
                );
                self.t
                    .contour(zone, rayon, self.fin(1.2), if actif { cyan } else { BORD });
            }
            self.texte(
                zone,
                self.s(21.0, 650),
                if principal { FOND } else { TEXTE },
                0.5,
                texte,
            );
            self.zone(zone, cible);
        }
        self.t.contour(f, r, self.fin(1.2), voile(cyan, 0.65));
        (defile, self.liste(f))
    }
}
