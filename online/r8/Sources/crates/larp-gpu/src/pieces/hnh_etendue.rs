//! HNH, 29 déc. 2026 : ce que le relevé d'une tête (`crate::draw::hnh_releve_tete`) demande aux morceaux : lequel tient une
//! adresse, et lesquels le jeu a créés avec lui. Rien n'est changé ; le verrou n'est tenu que le temps de regarder.

use super::{Piece, State, holds, state};

/// Un morceau, tel que le jeu l'a créé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Etendue {
    /// Son adresse pour la carte, et le rang de sa création.
    pub(crate) adresse: u64,
    pub(crate) rang: u64,
    /// Ses octets dans la mémoire du jeu.
    pub(crate) jeu: usize,
    pub(crate) taille: usize,
    /// L'objet du jeu dont c'est la mémoire.
    pub(crate) objet: usize,
    /// Un programme de la carte y écrit : les octets de la mémoire du jeu ne sont plus les bons.
    pub(crate) ecrit: bool,
}

impl Etendue {
    fn de(adresse: u64, p: &Piece) -> Self {
        Self { adresse, rang: p.id, jeu: p.system, taille: p.used, objet: p.object, ecrit: p.written }
    }

    /// Créé avec `autre`, à ce qu'il semble : leurs objets se touchent presque, ou leurs créations se suivent.
    fn pres_de(&self, autre: &Self) -> bool {
        self.rang != autre.rang && (self.objet.abs_diff(autre.objet) <= AUTOUR || self.rang.abs_diff(autre.rang) <= RANGS)
    }
}

/// Les objets d'une même ressource du jeu tiennent dans un seul bloc de sa mémoire, et sont créés l'un après l'autre.
const AUTOUR: usize = 1 << 20;
const RANGS: u64 = 128;

pub(crate) fn etendue(adresse: u64) -> Option<Etendue> {
    if !holds(adresse, 1) {
        return None;
    }
    let g = state();
    let (&a, p) = g.as_ref()?.at(adresse)?;
    Some(Etendue::de(a, p))
}

/// Les morceaux vivants créés avec `de`, du plus proche par le rang au plus loin, `au_plus` en tout.
pub(crate) fn voisins(de: &Etendue, au_plus: usize) -> Vec<Etendue> {
    let mut trouves = {
        let g = state();
        g.as_ref().map(|s| pres(s, de)).unwrap_or_default()
    };
    trouves.sort_by_key(|e| (e.rang.abs_diff(de.rang), e.rang));
    trouves.truncate(au_plus);
    trouves
}

fn pres(s: &State, de: &Etendue) -> Vec<Etendue> {
    s.pieces.iter().map(|(&a, p)| Etendue::de(a, p)).filter(|e| e.pres_de(de)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pieces::Kind;

    fn morceau(rang: u64, objet: usize) -> Piece {
        Piece {
            id: rang,
            slot: 0,
            offset: 0,
            len: 256,
            system: 0x10_0000 + rang as usize * 0x1000,
            used: 100 + rang as usize,
            object: objet,
            bind: 0,
            kind: Kind::Placed,
            written: rang == 3,
            span: None,
            #[cfg(feature = "diagnostics")]
            bound: false,
        }
    }

    #[test]
    fn what_was_made_with_a_piece_is_near_it_and_the_rest_is_not() {
        let mut s = State::default();
        // Le même objet de départ, un voisin par le rang, un par l'objet, un loin des deux.
        let tous = [(1000, 0x7000_0000), (1001, 0x9000_0000), (90_000, 0x7000_0000 + AUTOUR), (90_001, 0x9000_0000)];
        for (i, (rang, objet)) in tous.into_iter().enumerate() {
            s.pieces.insert(0x1000 * (i as u64 + 1), morceau(rang, objet));
        }
        let de = Etendue::de(0x1000, &s.pieces[&0x1000]);
        assert_eq!((de.rang, de.taille, de.jeu, de.ecrit), (1000, 1100, 0x10_0000 + 1000 * 0x1000, false));
        assert_eq!(pres(&s, &de).iter().map(|e| e.rang).collect::<Vec<_>>(), [1001, 90_000]);
        assert!(Etendue::de(1, &morceau(3, 0)).ecrit);
        // Une adresse hors des morceaux ne tient rien.
        assert_eq!(etendue(0x1000), None);
    }
}
