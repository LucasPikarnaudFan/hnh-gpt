//! Les lettres de la fenêtre : la police de Windows (« Segoe UI »), lue lettre par lettre par GDI en mémoire, sans fenêtre
//! ni écran. Les dessins des catégories viennent de sa police d'icônes. Chaque lettre n'est demandée qu'une fois.
//!
//! GDI arrondit la place de chaque lettre au pixel : « m » s'écarterait de ses voisines. On les lui demande huit fois plus
//! larges, et on les réduit nous-mêmes à l'une de quatre places dans le pixel : l'espacement est celui de la police, et les
//! traits de la hauteur restent nets.

use std::collections::HashMap;

use windows::Win32::Graphics::Gdi::*;
use windows::core::PCWSTR;

use super::toile::{Teinte, Toile};

/// Une écriture : sa hauteur en pixels et sa graisse (400 normale, 600 forte) ; `icone` pour la police des dessins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Style {
    pub px: u16,
    pub gras: u16,
    pub icone: bool,
}

impl Style {
    pub(super) fn new(px: f32, gras: u16) -> Style {
        Style { px: px.round().clamp(6.0, 200.0) as u16, gras, icone: false }
    }
    pub(super) fn icone(px: f32) -> Style {
        Style { px: px.round().clamp(6.0, 200.0) as u16, gras: 400, icone: true }
    }
}

struct Lettre {
    avance: f32,
    /// Au-dessus de la ligne.
    haut: i32,
    /// La lettre à chaque place : son bord gauche depuis la plume, sa largeur, sa couverture.
    places: [(i32, usize, Box<[u8]>); PLACES],
}

/// Combien de fois plus large on demande une lettre, et à combien de places dans un pixel on la prépare.
const FOIS: i32 = 8;
const PLACES: usize = 4;

struct Police {
    objet: HFONT,
    lettres: HashMap<char, Lettre>,
}

pub(super) struct Polices {
    dc: HDC,
    polices: HashMap<Style, Police>,
}

/// Les polices d'icônes de Windows 11 et de Windows 10 : les mêmes numéros pour les dessins d'ici.
const ICONES: [&str; 2] = ["Segoe Fluent Icons", "Segoe MDL2 Assets"];

fn large(nom: &str) -> Vec<u16> {
    nom.encode_utf16().chain([0]).collect()
}

impl Polices {
    pub(super) fn new() -> Polices {
        // SAFETY: un contexte en mémoire, à nous.
        Polices { dc: unsafe { CreateCompatibleDC(None) }, polices: HashMap::new() }
    }

    fn police(&mut self, s: Style) -> &mut Police {
        let dc = self.dc;
        self.polices.entry(s).or_insert_with(|| {
            let faire = |nom: &str| {
                let nom = large(nom);
                // SAFETY: un nom terminé par zéro, vivant pendant l'appel.
                unsafe {
                    CreateFontW(
                        -i32::from(s.px),
                        0,
                        0,
                        0,
                        i32::from(s.gras),
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        ANTIALIASED_QUALITY,
                        0,
                        PCWSTR(nom.as_ptr()),
                    )
                }
            };
            let objet = if s.icone {
                // La première que Windows ait vraiment : il en donnerait une autre sans le dire.
                let mut objet = faire(ICONES[1]);
                let essai = faire(ICONES[0]);
                let mut nom = [0u16; 64];
                // SAFETY: notre contexte, notre police et notre tampon.
                let n = unsafe {
                    SelectObject(dc, essai.into());
                    GetTextFaceW(dc, Some(&mut nom))
                };
                if String::from_utf16_lossy(&nom[..(n.max(1) - 1) as usize]) == ICONES[0] {
                    objet = essai;
                }
                objet
            } else {
                faire("Segoe UI")
            };
            Police { objet, lettres: HashMap::new() }
        })
    }

    fn lettre(&mut self, s: Style, c: char) -> &Lettre {
        let dc = self.dc;
        let police = self.police(s);
        let objet = police.objet;
        police.lettres.entry(c).or_insert_with(|| {
            // SAFETY: notre contexte et notre police.
            unsafe { SelectObject(dc, objet.into()) };
            lire(dc, c).unwrap_or(Lettre { avance: f32::from(s.px) * 0.3, haut: 0, places: std::array::from_fn(|_| (0, 0, Box::default())) })
        })
    }

    /// La largeur de `texte`.
    pub(super) fn largeur(&mut self, s: Style, texte: &str) -> f32 {
        texte.chars().map(|c| self.lettre(s, c).avance).sum()
    }

    /// La ligne sur laquelle poser un texte centré sur la hauteur `milieu` : à l'œil, ce sont ses majuscules qu'on centre.
    pub(super) fn ligne(&self, s: Style, milieu: f32) -> f32 {
        (milieu + f32::from(s.px) * if s.icone { 0.5 } else { 0.35 }).round()
    }

    /// Écrit `texte` à partir de `x`, sur la ligne `y` ; rend où il finit.
    pub(super) fn ecrire(&mut self, toile: &mut Toile, s: Style, x: f32, y: f32, c: Teinte, texte: &str) -> f32 {
        let mut x = x;
        for lettre in texte.chars() {
            let g = self.lettre(s, lettre);
            let ici = (x * PLACES as f32).round() as i32;
            let (bord, l, couverture) = &g.places[ici.rem_euclid(PLACES as i32) as usize];
            toile.lettre(ici.div_euclid(PLACES as i32) + bord, y as i32 - g.haut, *l, couverture, c);
            x += g.avance;
        }
        x
    }

    /// `texte` s'il tient dans `place`, sinon son début et trois points.
    pub(super) fn court(&mut self, s: Style, texte: &str, place: f32) -> String {
        if self.largeur(s, texte) <= place {
            return texte.to_owned();
        }
        let points = self.largeur(s, "…");
        let mut reste = place - points;
        let mut court = String::new();
        for c in texte.chars() {
            reste -= self.lettre(s, c).avance;
            if reste < 0.0 {
                break;
            }
            court.push(c);
        }
        court.truncate(court.trim_end().len());
        court.push('…');
        court
    }

    /// `texte` coupé entre les mots, en `lignes` lignes au plus de largeur `place` ; la dernière est raccourcie s'il en reste.
    pub(super) fn plier(&mut self, s: Style, texte: &str, place: f32, lignes: usize) -> Vec<String> {
        let mut sortie: Vec<String> = Vec::new();
        let mut ligne = String::new();
        for mot in texte.split(' ').filter(|m| !m.is_empty()) {
            let essai = if ligne.is_empty() { mot.to_owned() } else { format!("{ligne} {mot}") };
            if !ligne.is_empty() && self.largeur(s, &essai) > place {
                sortie.push(std::mem::replace(&mut ligne, mot.to_owned()));
            } else {
                ligne = essai;
            }
        }
        if !ligne.is_empty() {
            sortie.push(ligne);
        }
        if sortie.len() > lignes {
            let reste = sortie.split_off(lignes.max(1) - 1).join(" ");
            sortie.push(self.court(s, &reste, place));
        }
        for l in &mut sortie {
            *l = self.court(s, l, place);
        }
        sortie
    }
}

impl Drop for Polices {
    fn drop(&mut self) {
        // SAFETY: nos objets ; le contexte part d'abord, il tient encore une des polices.
        unsafe {
            let _ = DeleteDC(self.dc);
            for p in self.polices.values() {
                let _ = DeleteObject(p.objet.into());
            }
        }
    }
}

/// Une lettre de la police choisie dans `dc`.
fn lire(dc: HDC, c: char) -> Option<Lettre> {
    let code = u32::try_from(u16::try_from(u32::from(c)).ok()?).ok()?;
    let zero = FIXED::default();
    let large = MAT2 { eM11: FIXED { fract: 0, value: FOIS as i16 }, eM12: zero, eM21: zero, eM22: FIXED { fract: 0, value: 1 } };
    let mut m = GLYPHMETRICS::default();
    // SAFETY: des tampons à nous, de la taille que GDI vient de demander.
    unsafe {
        let octets = GetGlyphOutlineW(dc, code, GGO_GRAY8_BITMAP, &mut m, 0, None, &large);
        if octets == GDI_ERROR as u32 || octets > 1 << 22 {
            return None;
        }
        let mut brut = vec![0u8; octets as usize];
        if octets > 0 && GetGlyphOutlineW(dc, code, GGO_GRAY8_BITMAP, &mut m, octets, Some(brut.as_mut_ptr().cast()), &large) == GDI_ERROR as u32 {
            return None;
        }
        // Une espace n'a pas de dessin : GDI rend zéro octet et une boîte d'un pixel.
        let (l, h) = if octets == 0 { (0, 0) } else { (m.gmBlackBoxX as usize, m.gmBlackBoxY as usize) };
        let pas = l.next_multiple_of(4);
        if pas * h > brut.len() {
            return None;
        }
        let places = std::array::from_fn(|place| {
            // Le bord gauche en huitièmes de pixel, à cette place, puis le pixel où il tombe.
            let debut = m.gmptGlyphOrigin.x + place as i32 * FOIS / PLACES as i32;
            let bord = debut.div_euclid(FOIS);
            let sortie = if l == 0 { 0 } else { ((debut + l as i32 - 1).div_euclid(FOIS) - bord + 1) as usize };
            let mut somme = vec![0u32; sortie * h];
            for y in 0..h {
                for (x, &k) in brut[y * pas..y * pas + l].iter().enumerate() {
                    somme[y * sortie + ((debut + x as i32).div_euclid(FOIS) - bord) as usize] += u32::from(k.min(64));
                }
            }
            // De 0 à 64, huit fois, vers 0 à 255.
            let couverture = somme.into_iter().map(|v| ((v * 255 + 32 * FOIS as u32) / (64 * FOIS as u32)) as u8).collect();
            (bord, sortie, couverture)
        });
        Some(Lettre { avance: f32::from(m.gmCellIncX) / FOIS as f32, haut: m.gmptGlyphOrigin.y, places })
    }
}

#[cfg(test)]
mod essais {
    use super::super::toile::teinte;
    use super::*;

    #[test]
    fn les_lettres_se_lisent_et_se_mesurent() {
        let mut p = Polices::new();
        let s = Style::new(20.0, 400);
        let (m, i) = (p.largeur(s, "MMMM"), p.largeur(s, "iiii"));
        assert!(m > i && i > 4.0, "{m} {i}");
        // Accents, guillemets, points de suspension : la police les a tous.
        for c in "éèêëàâçùûîïôœÉÀÇ«»’…·–×°".chars() {
            assert!(p.lettre(s, c).places.iter().all(|place| place.1 > 0 && place.2.iter().any(|&k| k > 100)), "{c}");
        }
        let mut t = Toile::new(120, 40);
        let ligne = p.ligne(s, 20.0);
        let fin = p.ecrire(&mut t, s, 4.0, ligne, teinte(0xFF_FF_FF), "Santé");
        assert!(fin > 30.0 && fin < 90.0, "{fin}");
        let encre: Vec<usize> = (0..40).filter(|&y| t.px[y * 120..(y + 1) * 120].iter().any(|p| p[3] > 0)).collect();
        assert!(encre.len() > 10 && encre[0] >= 6 && *encre.last().unwrap() <= 32, "{encre:?}");
        assert_eq!(p.court(s, "Santé", 200.0), "Santé");
        let court = p.court(s, "Vitesse de récupération de la vie", 120.0);
        assert!(court.ends_with('…') && p.largeur(s, &court) <= 120.0, "{court}");
        let lignes = p.plier(s, "Une phrase assez longue pour tenir sur deux lignes et pas sur une seule.", 300.0, 2);
        assert_eq!(lignes.len(), 2);
        assert!(lignes.iter().all(|l| p.largeur(s, l) <= 300.0));
        let coupe = p.plier(s, &"mot ".repeat(200), 300.0, 2);
        assert!(coupe.len() == 2 && coupe[1].ends_with('…'));
        assert!(p.plier(s, "", 300.0, 2).is_empty());
    }
}
