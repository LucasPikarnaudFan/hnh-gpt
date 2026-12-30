//! HNH, 28 déc. 2026 : le menu de mods du mode solo, dessiné par ce moteur. Rien n'est montré tant que `LARP_HNH_MENU_MODS`
//! ne le charge pas (`apps/larp`, `hnh_mods.rs`).
//!
//! Le menu est un programme à part (`shvi_core.dll` et `trainer.asi`, GPL-3.0). Il saurait dessiner lui-même, en se mettant
//! devant la présentation des images : elle est déjà prise ici, et la génération d'images s'y trouve. Il n'envoie donc que
//! du texte ([`montrer`]) : une ligne par rangée, ses champs séparés par une tabulation (`samples/trainer/hnh_panel.hpp`).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use super::{Band, Panel, Place, Row, Span, Tone, put, take_away};

/// Sa largeur, en caractères.
const LARGEUR: usize = 54;
/// Au plus pour une valeur, et pour une étiquette.
const VALEUR: usize = 24;
const ETIQUETTE: usize = 8;
/// Sans nouvelles du menu depuis tant de millisecondes (un chargement, une pause du jeu), il ne se montre plus : le menu
/// ouvert renvoie son texte quatre fois par seconde.
const MUET_MS: u64 = 800;

/// Quand le menu a parlé pour la dernière fois (0 : il se tait), et ce qu'il a dit.
static VU: AtomicU64 = AtomicU64::new(0);
static DIT: Mutex<String> = Mutex::new(String::new());

fn maintenant() -> u64 {
    static DEBUT: LazyLock<Instant> = LazyLock::new(Instant::now);
    DEBUT.elapsed().as_millis() as u64 + 1
}

/// Le texte du menu ; vide, il se cache.
pub fn montrer(texte: &str) {
    let mut dit = DIT.lock().unwrap_or_else(|e| e.into_inner());
    if texte.is_empty() {
        VU.store(0, Relaxed);
        dit.clear();
        return take_away(Place::Left);
    }
    VU.store(maintenant(), Relaxed);
    if *dit != texte {
        texte.clone_into(&mut dit);
        put(Place::Left, panneau(texte));
    }
}

/// Le menu parle encore.
pub(super) fn vivant() -> bool {
    let vu = VU.load(Relaxed);
    vu != 0 && maintenant().saturating_sub(vu) < MUET_MS
}

/// Les lettres que la police n'a pas, écrites avec celles qu'elle a.
fn propre(texte: &str) -> String {
    let mut s = String::with_capacity(texte.len());
    for c in texte.chars() {
        match c {
            '«' | '»' | '“' | '”' => s.push('"'),
            '’' | '‘' => s.push('\''),
            '…' => s.push_str("..."),
            'œ' => s.push_str("oe"),
            'Œ' => s.push_str("OE"),
            'È' | 'Ê' | 'Ë' => s.push('E'),
            'Î' | 'Ï' => s.push('I'),
            'Ô' => s.push('O'),
            'Â' => s.push('A'),
            'Ù' | 'Û' => s.push('U'),
            'Ç' => s.push('C'),
            '\u{a0}' | '\u{202f}' => s.push(' '),
            _ => s.push(c),
        }
    }
    s
}

/// `texte` en `place` caractères au plus ; coupé, il finit par deux points.
fn court(texte: &str, place: usize) -> String {
    let texte = propre(texte);
    if texte.chars().count() <= place {
        return texte;
    }
    texte.chars().take(place.saturating_sub(2)).chain("..".chars().take(place)).collect()
}

/// `texte` sur `lignes` lignes, coupé entre les mots.
fn plier(texte: &str, lignes: usize) -> Vec<String> {
    let mut sortie = vec![String::new()];
    for mot in propre(texte).split_whitespace() {
        let ligne = sortie.last_mut().expect("jamais vide");
        let ici = ligne.chars().count();
        if ici > 0 && ici + 1 + mot.chars().count() > LARGEUR - 2 {
            sortie.push(mot.to_owned());
        } else {
            if ici > 0 {
                ligne.push(' ');
            }
            ligne.push_str(mot);
        }
    }
    sortie.truncate(lignes);
    sortie.iter().map(|l| court(l, LARGEUR - 2)).collect()
}

fn mots(colonne: usize, texte: String, tone: Tone) -> Span {
    Span { column: colonne as u16, text: texte, tone }
}

/// `texte` contre le bord droit.
fn a_droite(texte: String, tone: Tone) -> Span {
    let long = texte.chars().count();
    mots(LARGEUR.saturating_sub(1 + long), texte, tone)
}

fn panneau(texte: &str) -> Panel {
    let rangee = |band, spans| Row { band, spans };
    let mut rows = Vec::new();
    for ligne in texte.lines() {
        let champs: Vec<&str> = ligne.split('\t').collect();
        match champs[..] {
            ["T", titre, chemin, numero, combien] => {
                let combien = format!("{} / {}", court(numero, 4), court(combien, 4));
                let place = LARGEUR - 4 - combien.len();
                let mut spans = Vec::new();
                let mut colonne = 1;
                if !chemin.is_empty() {
                    let chemin = format!("{} /", court(chemin, place / 2));
                    colonne += chemin.chars().count() + 1;
                    spans.push(mots(1, chemin, Tone::Dim));
                }
                spans.push(mots(colonne, court(titre, place + 1 - colonne), Tone::Value));
                spans.push(a_droite(combien, Tone::Dim));
                rows.push(rangee(Band::Title, spans));
            }
            ["S", titre] => rows.push(rangee(Band::Plain, vec![mots(1, court(titre, LARGEUR - 2), Tone::Heading)])),
            ["R", _, choisie, grisee, libelle, valeur, etiquette] => {
                let (valeur, etiquette) = (court(valeur, VALEUR), court(etiquette, ETIQUETTE));
                let grisee = grisee == "1";
                let mut droite = LARGEUR - 1;
                let mut spans = Vec::new();
                for (texte, tone) in [(valeur, if grisee { Tone::Dim } else { Tone::Value }), (etiquette, Tone::Later)] {
                    let long = texte.chars().count();
                    if long > 0 {
                        droite -= long;
                        spans.push(mots(droite, texte, tone));
                        droite -= 1;
                    }
                }
                spans.insert(0, mots(2, court(libelle, droite - 2), if grisee { Tone::Dim } else { Tone::Text }));
                rows.push(rangee(if choisie == "1" { Band::Selected } else { Band::Plain }, spans));
            }
            ["P", avant, apres] => {
                let dit = |n: &str, ou: &str| (n != "0").then(|| format!("{} de plus {ou}", court(n, 4)));
                let texte = [dit(avant, "au-dessus"), dit(apres, "en dessous")].into_iter().flatten().collect::<Vec<_>>().join(", ");
                rows.push(rangee(Band::Plain, vec![a_droite(court(&texte, LARGEUR - 2), Tone::Dim)]));
            }
            ["H", aide] => {
                rows.push(rangee(Band::Rule, Vec::new()));
                // Toujours deux lignes : le panneau ne change pas de taille quand la rangée choisie change.
                let lignes = plier(aide, 2);
                rows.extend((0..2).map(|k| {
                    rangee(Band::Plain, lignes.get(k).map(|l| mots(1, l.clone(), Tone::Dim)).into_iter().collect())
                }));
            }
            ["M", message] => {
                rows.push(rangee(Band::Rule, Vec::new()));
                rows.extend(plier(message, 2).into_iter().map(|l| rangee(Band::Plain, vec![mots(1, l, Tone::Now)])));
            }
            _ => {}
        }
    }
    Panel { columns: LARGEUR as u16, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "T\tJOUEUR\tMODS SOLO\t2\t44\nS\tSanté\nR\tt\t0\t0\tInvincible\tNON\t\nR\tv\t1\t0\tVitesse de récupération\t< 1.00 >\tESSAI\n\
                        R\tb\t0\t1\tUn libellé bien trop long pour tenir à côté de tout le reste de sa rangée\tune valeur qui est vraiment trop longue\tVERROU\n\
                        P\t0\t31\nH\tÀ l'essai : peut ne rien faire\nM\tArgent : 1 500 puis 11 500.\n";

    fn textes(r: &Row) -> Vec<&str> {
        r.spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn le_texte_du_menu_devient_un_panneau() {
        let p = panneau(PAGE);
        assert_eq!(usize::from(p.columns), LARGEUR);
        let bandes: Vec<&Band> = p.rows.iter().map(|r| &r.band).collect();
        use Band::{Plain, Rule, Selected, Title};
        assert_eq!(bandes, [&Title, &Plain, &Plain, &Selected, &Plain, &Plain, &Rule, &Plain, &Plain, &Rule, &Plain]);
        assert_eq!(textes(&p.rows[0]), ["MODS SOLO /", "JOUEUR", "2 / 44"]);
        assert_eq!(textes(&p.rows[1]), ["Santé"]);
        assert_eq!(textes(&p.rows[2]), ["Invincible", "NON"]);
        assert_eq!(textes(&p.rows[3]), ["Vitesse de récupération", "< 1.00 >", "ESSAI"]);
        assert_eq!(textes(&p.rows[5]), ["31 de plus en dessous"]);
        assert_eq!(textes(&p.rows[10]), ["Argent : 1 500 puis 11 500."]);
        // Rien ne dépasse, rien ne se couvre.
        for r in &p.rows {
            let mut places: Vec<(usize, usize)> =
                r.spans.iter().map(|s| (usize::from(s.column), usize::from(s.column) + s.text.chars().count())).collect();
            places.sort_unstable();
            assert!(places.iter().all(|&(de, a)| de >= 1 && a < LARGEUR), "{places:?}");
            assert!(places.windows(2).all(|p| p[0].1 < p[1].0), "{places:?}");
        }
        assert!(textes(&p.rows[4]).iter().all(|t| t.ends_with("..") || *t == "VERROU"));
        assert_eq!(p.rows[4].spans[0].tone, Tone::Dim);
        // Ce qui n'est pas de lui ne casse rien.
        assert!(panneau("X\ta\nR\ttrop\tcourt\n\n").rows.is_empty());
        // Un message seul, menu fermé (l'arme qu'on vient de choisir) : son trait et son texte.
        let seul = panneau("M\tFusils : carabine\n");
        assert_eq!((seul.rows.len(), textes(&seul.rows[1])), (2, vec!["Fusils : carabine"]));
    }

    #[test]
    fn les_lettres_sont_toutes_dans_la_police() {
        assert_eq!(propre("« Faire apparaître »… l’œil, FAIRE APPARAÎTRE"), "\" Faire apparaître \"... l'oeil, FAIRE APPARAITRE");
        assert_eq!(court("abcdef", 6), "abcdef");
        assert_eq!(court("abcdefg", 6), "abcd..");
        assert_eq!(plier("un deux", 2), ["un deux"]);
        let long = "mot ".repeat(40);
        assert!(plier(&long, 2).len() == 2 && plier(&long, 2).iter().all(|l| l.chars().count() <= LARGEUR - 2));
    }
}
