//! La toile de la fenêtre : des pixels à transparence (couleurs déjà multipliées par elle) et quelques formes aux bords
//! lissés. Tout se fait sur le processeur, dans le fil qui dessine la fenêtre, jamais dans celui qui présente les images.

/// Rouge, vert, bleu, transparence (255 : plein). Pas encore multipliée.
pub(super) type Teinte = [u8; 4];

pub(super) const fn teinte(rvb: u32) -> Teinte {
    [(rvb >> 16) as u8, (rvb >> 8) as u8, rvb as u8, 255]
}

/// La même, à la part `a` de sa force.
pub(super) fn voile(c: Teinte, a: f32) -> Teinte {
    [c[0], c[1], c[2], (f32::from(c[3]) * a.clamp(0.0, 1.0)).round() as u8]
}

/// De `a` vers `b`, à la part `k`.
pub(super) fn entre(a: Teinte, b: Teinte, k: f32) -> Teinte {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Boite {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

impl Boite {
    pub(super) const fn new(x: f32, y: f32, l: f32, h: f32) -> Boite {
        Boite { x, y, l, h }
    }
    pub(super) fn droite(&self) -> f32 {
        self.x + self.l
    }
    pub(super) fn bas(&self) -> f32 {
        self.y + self.h
    }
    pub(super) fn milieu(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub(super) fn contient(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.droite() && y >= self.y && y < self.bas()
    }
    /// La même, plus petite de `d` de chaque côté.
    pub(super) fn dedans(&self, d: f32) -> Boite {
        Boite::new(self.x + d, self.y + d, (self.l - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    /// Sur des pixels entiers : les bords droits restent nets.
    pub(super) fn nette(&self) -> Boite {
        let (x, y) = (self.x.round(), self.y.round());
        Boite::new(x, y, self.droite().round() - x, self.bas().round() - y)
    }
    /// Ce que les deux ont en commun.
    pub(super) fn commun(&self, b: &Boite) -> Boite {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        Boite::new(x, y, (self.droite().min(b.droite()) - x).max(0.0), (self.bas().min(b.bas()) - y).max(0.0))
    }
}

/// `c` posée sur `px`, à `couverture` sur 255.
#[inline]
fn poser(px: &mut [u8; 4], c: Teinte, couverture: u32) {
    let a = (u32::from(c[3]) * couverture + 127) / 255;
    if a == 0 {
        return;
    }
    if a >= 255 {
        *px = [c[0], c[1], c[2], 255];
        return;
    }
    let reste = 255 - a;
    for k in 0..3 {
        px[k] = ((u32::from(c[k]) * a + u32::from(px[k]) * reste + 127) / 255) as u8;
    }
    px[3] = (a + (u32::from(px[3]) * reste + 127) / 255).min(255) as u8;
}

pub(super) struct Toile {
    pub l: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
    /// Rien ne se pose en dehors.
    decoupe: Boite,
}

impl Toile {
    pub(super) fn new(l: usize, h: usize) -> Toile {
        Toile { l, h, px: vec![[0; 4]; l * h], decoupe: Boite::new(0.0, 0.0, l as f32, h as f32) }
    }

    pub(super) fn octets(&self) -> &[u8] {
        self.px.as_flattened()
    }

    /// Ne dessine plus que dans `b` ; rend l'ancienne limite, à remettre ensuite.
    pub(super) fn limiter(&mut self, b: Boite) -> Boite {
        let avant = self.decoupe;
        self.decoupe = avant.commun(&b.nette());
        avant
    }

    pub(super) fn remettre(&mut self, b: Boite) {
        self.decoupe = b;
    }

    /// Les colonnes et les rangées de `b` qui se dessinent.
    fn bornes(&self, b: &Boite) -> Option<[usize; 4]> {
        let c = b.commun(&self.decoupe);
        if c.l <= 0.0 || c.h <= 0.0 {
            // Rien en commun : arrondi à un demi-pixel, il en resterait une rangée, hors de la limite.
            return None;
        }
        let (x0, y0) = (c.x.floor().max(0.0) as usize, c.y.floor().max(0.0) as usize);
        let (x1, y1) = ((c.droite().ceil() as usize).min(self.l), (c.bas().ceil() as usize).min(self.h));
        (x0 < x1 && y0 < y1).then_some([x0, y0, x1, y1])
    }

    fn rangee(&mut self, y: usize, x0: usize, x1: usize, c: Teinte) {
        let rangee = &mut self.px[y * self.l + x0..y * self.l + x1];
        if c[3] == 255 {
            rangee.fill([c[0], c[1], c[2], 255]);
        } else {
            for px in rangee {
                poser(px, c, 255);
            }
        }
    }

    /// Une forme quelconque : `part(x, y)` dit combien du pixel elle couvre, de 0 à 1.
    fn forme(&mut self, b: Boite, c: impl Fn(f32, f32) -> Teinte, part: impl Fn(f32, f32) -> f32) {
        let Some([x0, y0, x1, y1]) = self.bornes(&b) else { return };
        for y in y0..y1 {
            for x in x0..x1 {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let k = part(cx, cy);
                if k > 0.0 {
                    poser(&mut self.px[y * self.l + x], c(cx, cy), (k.min(1.0) * 255.0).round() as u32);
                }
            }
        }
    }

    pub(super) fn plein(&mut self, b: Boite, c: Teinte) {
        let b = b.nette();
        let Some([x0, y0, x1, y1]) = self.bornes(&b) else { return };
        for y in y0..y1 {
            self.rangee(y, x0, x1, c);
        }
    }

    /// Un rectangle aux coins ronds de rayon `r`.
    pub(super) fn arrondi(&mut self, b: Boite, r: f32, c: Teinte) {
        let b = b.nette();
        let r = r.min(b.l * 0.5).min(b.h * 0.5).max(0.0);
        let Some([x0, y0, x1, y1]) = self.bornes(&b) else { return };
        for y in y0..y1 {
            let cy = y as f32 + 0.5;
            if cy >= b.y + r && cy <= b.bas() - r {
                self.rangee(y, x0, x1, c);
                continue;
            }
            // Une rangée des coins : pleine entre les deux, calculée au bord.
            let (g, d) = ((b.x + r).ceil() as usize, (b.droite() - r).floor() as usize);
            for x in (x0..x1).filter(|&x| x < g || x >= d) {
                let k = 0.5 - loin(&b, r, x as f32 + 0.5, cy);
                if k > 0.0 {
                    poser(&mut self.px[y * self.l + x], c, (k.min(1.0) * 255.0).round() as u32);
                }
            }
            if g.max(x0) < d.min(x1) {
                self.rangee(y, g.max(x0), d.min(x1), c);
            }
        }
    }

    /// Le même, d'une couleur à gauche à une autre à droite.
    pub(super) fn arrondi_degrade(&mut self, b: Boite, r: f32, gauche: Teinte, droite: Teinte) {
        let b = b.nette();
        let r = r.min(b.l * 0.5).min(b.h * 0.5).max(0.0);
        self.forme(b, |x, _| entre(gauche, droite, (x - b.x) / b.l.max(1.0)), |x, y| 0.5 - loin(&b, r, x, y));
    }

    /// Le bord d'un rectangle aux coins ronds, `e` pixels vers l'intérieur.
    pub(super) fn contour(&mut self, b: Boite, r: f32, e: f32, c: Teinte) {
        let b = b.nette();
        let r = r.min(b.l * 0.5).min(b.h * 0.5).max(0.0);
        let interieur = b.dedans(e);
        let ri = (r - e).max(0.0);
        let part = |x: f32, y: f32| (0.5 - loin(&b, r, x, y)).clamp(0.0, 1.0) - (0.5 - loin(&interieur, ri, x, y)).clamp(0.0, 1.0);
        // Les bandes du haut et du bas, puis les deux côtés : l'intérieur n'est pas parcouru.
        let bande = (r + e).ceil().min(b.h * 0.5);
        for m in [
            Boite::new(b.x, b.y, b.l, bande),
            Boite::new(b.x, b.bas() - bande, b.l, bande),
            Boite::new(b.x, b.y + bande, e.ceil(), b.h - 2.0 * bande),
            Boite::new(b.droite() - e.ceil(), b.y + bande, e.ceil(), b.h - 2.0 * bande),
        ] {
            self.forme(m, |_, _| c, part);
        }
    }

    pub(super) fn rond(&mut self, cx: f32, cy: f32, r: f32, c: Teinte) {
        let b = Boite::new(cx - r - 1.0, cy - r - 1.0, 2.0 * r + 2.0, 2.0 * r + 2.0);
        self.forme(b, |_, _| c, |x, y| r + 0.5 - (x - cx).hypot(y - cy));
    }

    /// Un trait aux bouts ronds, `e` pixels d'épaisseur.
    pub(super) fn trait_(&mut self, a: (f32, f32), z: (f32, f32), e: f32, c: Teinte) {
        let m = e * 0.5 + 1.0;
        let b = Boite::new(a.0.min(z.0) - m, a.1.min(z.1) - m, (a.0 - z.0).abs() + 2.0 * m, (a.1 - z.1).abs() + 2.0 * m);
        let (dx, dy) = (z.0 - a.0, z.1 - a.1);
        let carre = (dx * dx + dy * dy).max(1e-6);
        self.forme(b, |_, _| c, |x, y| {
            let k = (((x - a.0) * dx + (y - a.1) * dy) / carre).clamp(0.0, 1.0);
            e * 0.5 + 0.5 - (x - a.0 - k * dx).hypot(y - a.1 - k * dy)
        });
    }

    /// Une pointe de flèche : `cote` vers le bas (0), la droite (1), la gauche (2) ou le haut (3).
    pub(super) fn chevron(&mut self, cx: f32, cy: f32, t: f32, cote: u8, e: f32, c: Teinte) {
        let (u, v) = (t * 0.5, t * 0.25);
        let pointes = match cote {
            0 => [(-u, -v), (0.0, v), (u, -v)],
            1 => [(-v, -u), (v, 0.0), (-v, u)],
            2 => [(v, -u), (-v, 0.0), (v, u)],
            _ => [(-u, v), (0.0, -v), (u, v)],
        };
        let [a, m, z] = pointes.map(|(x, y)| (cx + x, cy + y));
        self.trait_(a, m, e, c);
        self.trait_(m, z, e, c);
    }

    /// Une ombre douce autour de `b`, large de `flou` pixels ; rien sous `b` même.
    pub(super) fn ombre(&mut self, b: Boite, r: f32, flou: f32, force: f32) {
        let large = Boite::new(b.x - flou, b.y - flou, b.l + 2.0 * flou, b.h + 2.0 * flou);
        let noir = teinte(0);
        let part = |x: f32, y: f32| {
            let d = loin(&b, r, x, y);
            if d <= -1.5 {
                return 0.0;
            }
            let k = 1.0 - (d.max(0.0) / flou).min(1.0);
            force * k * k
        };
        let r = r.ceil() + 2.0;
        for m in [
            Boite::new(large.x, large.y, large.l, flou + r),
            Boite::new(large.x, b.bas() - r, large.l, flou + r),
            Boite::new(large.x, b.y + r, flou + r, b.h - 2.0 * r),
            Boite::new(b.droite() - r, b.y + r, flou + r, b.h - 2.0 * r),
        ] {
            self.forme(m, |_, _| noir, part);
        }
    }

    /// Une lettre : sa couverture (0 à 255), rangée par rangée, son coin en haut à gauche en (`x`, `y`).
    pub(super) fn lettre(&mut self, x: i32, y: i32, l: usize, couverture: &[u8], c: Teinte) {
        if l == 0 {
            return;
        }
        let (gx, gy) = (self.decoupe.x as i32, self.decoupe.y as i32);
        let (dx, dy) = (self.decoupe.droite().min(self.l as f32) as i32, self.decoupe.bas().min(self.h as f32) as i32);
        for (j, rangee) in couverture.chunks_exact(l).enumerate() {
            let py = y + j as i32;
            if py < gy.max(0) || py >= dy {
                continue;
            }
            for (i, &k) in rangee.iter().enumerate() {
                let px = x + i as i32;
                if k != 0 && px >= gx.max(0) && px < dx {
                    poser(&mut self.px[py as usize * self.l + px as usize], c, u32::from(k));
                }
            }
        }
    }
}

/// À quelle distance du bord du rectangle rond `b` est le point ; négative au-dedans.
fn loin(b: &Boite, r: f32, x: f32, y: f32) -> f32 {
    let qx = (x - b.x - b.l * 0.5).abs() - (b.l * 0.5 - r);
    let qy = (y - b.y - b.h * 0.5).abs() - (b.h * 0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_forme_reste_dans_ses_bornes() {
        let mut t = Toile::new(40, 30);
        t.arrondi(Boite::new(5.0, 5.0, 20.0, 10.0), 4.0, teinte(0xFF_91_B7));
        let px = |t: &Toile, x: usize, y: usize| t.px[y * t.l + x];
        assert_eq!(px(&t, 15, 10), [0xFF, 0x91, 0xB7, 255]);
        assert_eq!(px(&t, 5, 5), [0; 4], "un coin rond laisse voir derrière");
        assert_eq!((px(&t, 4, 10), px(&t, 25, 10), px(&t, 15, 4), px(&t, 15, 15)), ([0; 4], [0; 4], [0; 4], [0; 4]));
        // Au dehors, ou sans surface : rien, et pas de faute.
        t.arrondi(Boite::new(-50.0, -50.0, 20.0, 20.0), 6.0, teinte(0xFF_FF_FF));
        t.arrondi(Boite::new(10.0, 10.0, 0.0, 0.0), 6.0, teinte(0xFF_FF_FF));
        t.contour(Boite::new(30.0, 20.0, 40.0, 40.0), 6.0, 2.0, teinte(0xFF_FF_FF));
        t.ombre(Boite::new(-5.0, -5.0, 60.0, 60.0), 6.0, 12.0, 0.5);
        t.lettre(38, 28, 4, &[255; 16], teinte(0xFF_FF_FF));
        t.lettre(-2, -2, 4, &[255; 16], teinte(0xFF_FF_FF));
        assert_eq!(px(&t, 39, 29), [255; 4]);
        assert_eq!(px(&t, 1, 1), [255; 4]);
        // La limite tient, et se remet.
        let mut t = Toile::new(20, 20);
        let avant = t.limiter(Boite::new(4.0, 4.0, 4.0, 4.0));
        t.plein(Boite::new(0.0, 0.0, 20.0, 20.0), teinte(0xFF_FF_FF));
        t.rond(6.0, 6.0, 30.0, teinte(0xFF_FF_FF));
        assert_eq!(t.px.iter().filter(|p| p[3] != 0).count(), 16);
        t.remettre(avant);
        t.plein(Boite::new(0.0, 0.0, 20.0, 20.0), teinte(0xFF_FF_FF));
        assert!(t.px.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn la_transparence_se_compose() {
        let mut px = [0u8; 4];
        poser(&mut px, voile(teinte(0xFF_FF_FF), 0.5), 255);
        assert_eq!(px, [128, 128, 128, 128]);
        poser(&mut px, voile(teinte(0), 0.5), 255);
        assert!(px[3] >= 190 && px[3] <= 193 && px[0] >= 62 && px[0] <= 65, "{px:?}");
        // Une couleur multipliée ne dépasse jamais sa transparence.
        for a in [0.1, 0.37, 0.93] {
            let mut px = [0u8; 4];
            for _ in 0..5 {
                poser(&mut px, voile(teinte(0xFF_F6_F0), a), 200);
                assert!(px[..3].iter().all(|&c| c <= px[3]), "{px:?}");
            }
        }
    }
}
