// HNH* : tout ce fichier est un ajout (`larp_shader::texte_sans_ajouts`).
//! `LARP_HNH_LECTURES_JOINTES` (coupe par defaut) : une lecture de la console
//! reste une seule lecture.
//!
//! La console lit jusqu'a quatre mots de suite en une instruction. Chaque
//! adresse de lecture est bornee chez nous (`min(adresse, 0x7fff_ffc0)` : au
//! dela, la carte NVIDIA plante). Quand le traducteur ne peut pas prouver que
//! `i * 12 + 4` ne deborde pas de 32 bits, il ecrit un mot a la fois, chacun
//! avec sa borne ; et le compilateur de la carte ne peut plus les reunir
//! lui-meme, puisque trois bornes separees ne sont plus trois voisines.
//!
//! Ici les voisines sont reunies sans cette preuve. Soient A l'adresse de la
//! premiere, sur 32 bits, et A + d celle d'une autre de la meme serie
//! (0 < d < 16) :
//! - A + d ne passe pas 2^32 et reste sous la borne : les memes octets ;
//! - A + d passe la borne sans passer 2^32 : hors de toute vue (la plus grande
//!   est bien plus petite que 2 Gio), donc 0 avant comme apres ;
//! - A + d passe 2^32 (A dans les douze derniers octets des 4 Gio, une
//!   adresse que rien de valable ne donne) : avant, la suite de la serie
//!   etait lue au debut du tampon ; maintenant toute la serie vaut 0.
//! Le decalage de vue s'ajoute sans rien changer a ces trois cas : il est plus
//! petit que 2^31, donc il ne ramene une adresse au debut du tampon que si
//! elle y etait deja.
//!
//! Le choix se fait programme par programme (`by_hash/lectures_jointes.rs`) et
//! entre dans la cle de ces programmes seulement (`by_hash::rules_for`) : les
//! autres gardent leur traduction sur le disque, et l'ancienne traduction des
//! programmes de la liste reste a cote de la nouvelle.

use super::{Bin, CONSTANTS_REACH, Module, Op, V};

/// La borne des adresses de lecture.
const BORNE: u64 = 0x7fff_ffc0;

/// A la place du bloc d'alignement d'une serie (`Module::widen_regions`) : la
/// serie peut commencer n'importe ou.
pub(super) const SANS_BLOC: u32 = u32::MAX;

/// Les termes d'une adresse, son decalage constant, si elle est bornee, le
/// decalage de vue, et le bloc d'alignement (`Module::raw_load_terms_offset`).
pub(super) type Adresse = (Vec<V>, u32, bool, Option<V>, Option<u32>);

impl Module {
    /// Reunit les lectures voisines que la passe ordinaire a laissees faute de
    /// preuve. A faire en dernier : une lecture deja reprise d'un bloc plus haut
    /// l'est par son adresse entiere, qu'une lecture reunie n'a plus.
    pub(super) fn joindre_les_lectures(&mut self, large: bool) -> bool {
        let bindless = self.abi_wide() && Self::bindless_wide();
        self.widen_regions(large, bindless, true)
    }

    /// `at` si elle est bornee : `min(x, borne)`, ou `min(max(x, x + decalage), borne)`.
    pub(super) fn adresse_sans_preuve(&self, at: V) -> Option<Adresse> {
        let (dedans, BORNE) = self.umin_limit(self.op_of(at)?)? else {
            return None;
        };
        let (mut base, mut decalage) = (dedans, None);
        if let Some((x, y)) = self.op_of(dedans).and_then(|op| self.binary_i32_operands(op, 39)) {
            let (orig, vue) = [(x, y), (y, x)].into_iter().find_map(|(orig, somme)| {
                let &Op::Bin(Bin::Add, a, b) = self.op_of(somme)? else {
                    return None;
                };
                let vue = if a == orig {
                    b
                } else if b == orig {
                    a
                } else {
                    return None;
                };
                (self.unsigned_max(vue, 32, 8) <= CONSTANTS_REACH).then_some((orig, vue))
            })?;
            (base, decalage) = (orig, Some(vue));
        }
        let (mut termes, mut constante) = (Vec::new(), 0u32);
        self.decoupe_sans_preuve(base, 6, &mut termes, &mut constante);
        if termes.is_empty() || constante >= 0x1000_0000 {
            return None;
        }
        termes.sort_unstable();
        Some((termes, constante, true, decalage, Some(SANS_BLOC)))
    }

    /// `at` = la somme des `termes` et de la `constante`, modulo 2^32.
    fn decoupe_sans_preuve(&self, at: V, reste: u32, termes: &mut Vec<V>, constante: &mut u32) {
        if let Some((32, k)) = self.int_k(at) {
            *constante = constante.wrapping_add(k as u32);
            return;
        }
        if reste != 0
            && let Some(op) = self.op_of(at)
        {
            let reste = reste - 1;
            // Une borne deja prouvee inutile, comme dans `split_byte_address`.
            if let Some((x, limite)) = self.umin_limit(op)
                && self.unsigned_max(x, 32, 8) <= limite
            {
                return self.decoupe_sans_preuve(x, reste, termes, constante);
            }
            if let Some(somme) = self.nonwrapping_max_sum(op) {
                return self.decoupe_sans_preuve(somme, reste, termes, constante);
            }
            match *op {
                Op::Bin(Bin::Add, a, b) => {
                    self.decoupe_sans_preuve(a, reste, termes, constante);
                    return self.decoupe_sans_preuve(b, reste, termes, constante);
                }
                Op::Bin(Bin::Or, a, b) => {
                    for (base, litteral) in [(a, b), (b, a)] {
                        if let Some((32, k)) = self.int_k(litteral)
                            && self.low_bits_zero(base, u64::BITS - k.leading_zeros(), 6)
                        {
                            *constante = constante.wrapping_add(k as u32);
                            return self.decoupe_sans_preuve(base, reste, termes, constante);
                        }
                    }
                }
                _ => {}
            }
        }
        termes.push(at);
    }
}

#[cfg(test)]
mod lectures_jointes_tests;
