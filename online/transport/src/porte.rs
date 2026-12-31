// SPDX-License-Identifier: GPL-3.0-or-later
//! La porte de l'hote : qui a le droit de frapper, avec quelle invitation, et combien a la fois. Ni prise ni horloge ici : `ms` vient de
//! l'appelant. Frapper n'est pas entrer : l'hote dit encore oui ou non a chacun.

use hnh_contrat::{JoueurId, Refus};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

/// Invitations gardees au plus, les mortes comprises : elles disent encore pourquoi elles ne valent plus.
const INVITATIONS_MAX: usize = 32;
/// Liaisons pas encore admises : en tout, et par adresse. Une famille derriere la meme box tient dans quatre.
const ATTENTE_MAX: u32 = 12;
const PAR_ADRESSE: u32 = 4;
/// Essais d'une adresse : vingt d'un coup, puis un par seconde.
const ESSAIS_COUP: f64 = 20.0;
const ADRESSES_MAX: usize = 512;

/// D'ou vient une liaison, pour compter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reseau {
    V4(u32),
    /// Les 64 premiers bits : une seule maison en a des milliards d'autres.
    V6(u64),
    /// Par un relais, l'adresse ne se voit pas : tous comptent ensemble.
    Relais,
}

impl From<IpAddr> for Reseau {
    fn from(ip: IpAddr) -> Self {
        match ip.to_canonical() {
            IpAddr::V4(v) => Self::V4(v.to_bits()),
            IpAddr::V6(v) => Self::V6((v.to_bits() >> 64) as u64),
        }
    }
}

struct Adresse {
    en_cours: u32,
    essais: f64,
    vu_ms: u64,
}

struct Invitation {
    numero: u32,
    secret: [u8; 16],
    fin_ms: u64,
    reste: u32,
    permanent: bool,
    annulee: bool,
}

impl Invitation {
    fn vaut(&self, ms: u64) -> Result<(), Refus> {
        let non = |code: &str, texte: &str| Err(Refus::nouveau(code, texte));
        if self.annulee {
            non("invitation.annulee", "Cette invitation a été annulée.")
        } else if self.permanent {
            Ok(())
        } else if ms >= self.fin_ms {
            non("invitation.vieille", "Cette invitation n'est plus valable : demande un nouveau code.")
        } else if self.reste == 0 {
            non("invitation.epuisee", "Cette invitation a déjà servi : demande un nouveau code.")
        } else {
            Ok(())
        }
    }
}

/// Comparaison en temps constant : le temps de reponse ne dit rien du secret.
pub fn pareils(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| std::hint::black_box(d | (x ^ y))) == 0
}

#[derive(Default)]
pub struct Porte {
    invitations: Vec<Invitation>,
    derniere: u32,
    /// Deja entres ce soir, et avec quelle invitation : ils reviennent d'une coupure sans nouvelle invitation.
    admis: BTreeMap<JoueurId, Option<u32>>,
    /// Sortis par l'hote : pour toute la partie.
    exclus: BTreeSet<JoueurId>,
    /// Bloques par le joueur, d'un soir a l'autre (la liste vient de l'appelant).
    bloques: BTreeSet<JoueurId>,
    adresses: BTreeMap<Reseau, Adresse>,
}

impl Porte {
    pub fn nouvelle(bloques: impl IntoIterator<Item = JoueurId>) -> Self {
        Self { bloques: bloques.into_iter().collect(), ..Self::default() }
    }

    // ---- les invitations ----

    /// Rend son numero. `usages` : combien de joueurs differents peuvent entrer avec.
    pub fn inviter(&mut self, secret: [u8; 16], ms: u64, duree_ms: u64, usages: u32) -> Result<u32, Refus> {
        self.ouvrir(secret, ms, duree_ms, usages, false)
    }

    /// Lié à cette porte seulement. Une révocation ou une migration l'invalide.
    pub(crate) fn code_salon(&mut self, secret: [u8; 16], ms: u64) -> Result<u32, Refus> {
        self.ouvrir(secret, ms, 0, 0, true)
    }

    fn ouvrir(&mut self, secret: [u8; 16], ms: u64, duree_ms: u64, usages: u32, permanent: bool) -> Result<u32, Refus> {
        if self.invitations.len() >= INVITATIONS_MAX {
            let morte = self.invitations.iter().position(|i| i.vaut(ms).is_err());
            let morte = morte.ok_or_else(|| Refus::nouveau("invitation.trop", "Trop d'invitations en cours : annules-en une."))?;
            self.invitations.remove(morte);
        }
        self.derniere += 1;
        self.invitations.push(Invitation { numero: self.derniere, secret, fin_ms: ms.saturating_add(duree_ms), reste: usages, permanent, annulee: false });
        Ok(self.derniere)
    }

    /// Faux : pas d'invitation de ce numero.
    pub fn annuler(&mut self, numero: u32) -> bool {
        self.invitations.iter_mut().find(|i| i.numero == numero).map(|i| i.annulee = true).is_some()
    }

    // ---- les joueurs ----

    /// `qui` est prouve par la liaison. Rend le numero de son invitation, ou `None` s'il etait deja entre ce soir.
    pub fn frapper(&self, qui: &JoueurId, secret: &[u8; 16], ms: u64) -> Result<Option<u32>, Refus> {
        // Le meme mot pour un joueur sorti et pour un joueur bloque : il n'a pas a savoir lequel.
        if self.exclus.contains(qui) || self.bloques.contains(qui) {
            return Err(Refus::nouveau("porte.fermee", "L'hôte ne te laisse pas entrer dans cette partie."));
        }
        if self.connait(qui) {
            return Ok(None);
        }
        // Toutes sont comparees, meme apres la bonne.
        let connue = self.invitations.iter().fold(None, |vue, i| if pareils(&i.secret, secret) { Some(i) } else { vue });
        let i = connue.ok_or_else(|| Refus::nouveau("code.inconnu", "L'hôte ne reconnaît pas ce code. Demande-lui le code du jour."))?;
        i.vaut(ms).map(|()| Some(i.numero))
    }

    /// L'hote a dit oui. Son invitation ne sert qu'une fois par joueur : revenir ne la consomme plus.
    pub fn admettre(&mut self, qui: JoueurId, invitation: Option<u32>) {
        if self.connait(&qui) {
            return;
        }
        self.admis.insert(qui, invitation);
        if let Some(i) = self.invitations.iter_mut().find(|i| Some(i.numero) == invitation)
        {
            if !i.permanent { i.reste = i.reste.saturating_sub(1); }
        }
    }

    /// Chez un invite : la porte ne connait que ceux de la partie.
    pub fn seulement(&mut self, eux: &[JoueurId]) {
        self.admis = eux.iter().map(|q| (*q, None)).collect();
    }
    pub fn connait(&self, qui: &JoueurId) -> bool {
        self.admis.contains_key(qui)
    }

    /// Rend l'invitation avec laquelle il etait entre, si elle vaut encore pour d'autres.
    pub fn exclure(&mut self, qui: JoueurId) -> Option<u32> {
        self.exclus.insert(qui);
        self.admis.remove(&qui).flatten().filter(|n| self.invitations.iter().any(|i| i.numero == *n && !i.annulee))
    }

    pub fn bloquer(&mut self, qui: JoueurId) -> Option<u32> {
        self.bloques.insert(qui);
        self.exclure(qui)
    }

    // ---- les liaisons pas encore admises ----

    /// Une liaison se presente. Vrai : elle compte, et `partir` doit suivre un jour, une fois.
    pub fn arriver(&mut self, de: Reseau, ms: u64) -> bool {
        if self.adresses.len() >= ADRESSES_MAX && !self.adresses.contains_key(&de) {
            // Vingt secondes sans rien : ses essais sont revenus, il n'y a plus rien a retenir d'elle.
            self.adresses.retain(|_, a| a.en_cours > 0 || ms.saturating_sub(a.vu_ms) < 1000 * ESSAIS_COUP as u64);
            if self.adresses.len() >= ADRESSES_MAX {
                return false;
            }
        }
        let en_tout: u32 = self.adresses.values().map(|a| a.en_cours).sum();
        let au_plus = if de == Reseau::Relais { ATTENTE_MAX } else { PAR_ADRESSE };
        let a = self.adresses.entry(de).or_insert(Adresse { en_cours: 0, essais: ESSAIS_COUP, vu_ms: ms });
        a.essais = (a.essais + ms.saturating_sub(a.vu_ms) as f64 / 1000.0).min(ESSAIS_COUP);
        a.vu_ms = ms;
        if a.essais < 1.0 || a.en_cours >= au_plus || en_tout >= ATTENTE_MAX {
            return false;
        }
        a.essais -= 1.0;
        a.en_cours += 1;
        true
    }

    /// Admise, refusee ou coupee : elle n'attend plus.
    pub fn partir(&mut self, de: Reseau) {
        if let Some(a) = self.adresses.get_mut(&de) {
            a.en_cours = a.en_cours.saturating_sub(1);
        }
    }

    /// Du monde a la porte : que les suivants prouvent d'abord que leur adresse est la leur.
    pub fn chargee(&self) -> bool {
        2 * self.adresses.values().map(|a| a.en_cours).sum::<u32>() >= ATTENTE_MAX
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const HEURE: u64 = 3_600_000;

    #[test]
    fn code_salon_1156_dure_jusqu_a_la_revocation() {
        let mut p=Porte::default();
        let s=[66;16];
        let n=p.code_salon(s,0).unwrap();
        for j in 1..=64 {
            let id=joueur(j);
            let ticket=p.frapper(&id,&s,HEURE*u64::from(j)).unwrap();
            assert_eq!(ticket,Some(n));
            p.admettre(id,ticket);
            assert_eq!(p.frapper(&id,&s,HEURE*100).unwrap(),None);
        }
        assert!(p.frapper(&joueur(87), &[0;16], 0).is_err());
        assert_eq!(p.exclure(joueur(12)),Some(n));
        assert!(p.frapper(&joueur(12),&s,0).is_err());
        assert!(p.annuler(n));
        assert_eq!(code(p.frapper(&joueur(98), &s, 0)),"invitation.annulee");
        // Les invitations ponctuelles supplémentaires restent bornées.
        let t=p.inviter([73;16],0,HEURE,1).unwrap();
        p.admettre(joueur(99),Some(t));
        assert_eq!(code(p.frapper(&joueur(100), &[73;16],0)),"invitation.epuisee");
        assert_eq!(code(p.frapper(&joueur(100), &[73;16],HEURE)),"invitation.vieille");
    }
    fn joueur(n: u8) -> JoueurId {
        JoueurId([n; 32])
    }
    fn code(r: Result<Option<u32>, Refus>) -> String {
        r.expect_err("un refus").code
    }

    #[test]
    fn une_invitation_dure_sert_et_s_annule() {
        let mut p = Porte::default();
        let n = p.inviter([1; 16], 0, HEURE, 1).unwrap();
        let m = p.inviter([2; 16], 0, HEURE, 5).unwrap();
        assert_ne!(n, m);
        assert_eq!(code(p.frapper(&joueur(1), &[9; 16], 0)), "code.inconnu");
        assert_eq!(p.frapper(&joueur(1), &[1; 16], 0).unwrap(), Some(n));
        // Frapper ne la consomme pas, etre admis si, une seule fois par joueur.
        assert_eq!(p.frapper(&joueur(1), &[1; 16], HEURE - 1).unwrap(), Some(n));
        p.admettre(joueur(1), Some(n));
        p.admettre(joueur(1), Some(n));
        assert_eq!(code(p.frapper(&joueur(2), &[1; 16], 0)), "invitation.epuisee");
        p.admettre(joueur(3), Some(m));
        p.admettre(joueur(3), Some(m));
        assert_eq!(p.invitations[1].reste, 4);
        // Deja entre : il revient, meme si l'invitation est morte.
        assert_eq!(p.frapper(&joueur(1), &[1; 16], 9 * HEURE).unwrap(), None);
        assert_eq!(code(p.frapper(&joueur(2), &[2; 16], HEURE)), "invitation.vieille");
        assert!(p.annuler(m) && !p.annuler(77));
        assert_eq!(code(p.frapper(&joueur(2), &[2; 16], 0)), "invitation.annulee");
    }

    #[test]
    fn sorti_ou_bloque_ne_revient_pas() {
        let mut p = Porte::nouvelle([joueur(8)]);
        let n = p.inviter([1; 16], 0, HEURE, 9).unwrap();
        assert_eq!(code(p.frapper(&joueur(8), &[1; 16], 0)), "porte.fermee");
        p.admettre(joueur(2), Some(n));
        assert_eq!(p.exclure(joueur(2)), Some(n), "le code avec lequel il est entre");
        assert_eq!(p.exclure(joueur(2)), None);
        assert_eq!(code(p.frapper(&joueur(2), &[1; 16], 0)), "porte.fermee", "le bon code n'y change rien");
        p.bloquer(joueur(3));
        assert_eq!(code(p.frapper(&joueur(3), &[1; 16], 0)), "porte.fermee");
        assert!(p.frapper(&joueur(4), &[1; 16], 0).is_ok());
    }

    #[test]
    fn les_mortes_laissent_la_place() {
        let mut p = Porte::default();
        for n in 0..INVITATIONS_MAX {
            p.inviter([n as u8; 16], 0, HEURE, 1).unwrap();
        }
        assert_eq!(p.inviter([99; 16], 0, HEURE, 1).unwrap_err().code, "invitation.trop");
        assert!(p.annuler(5));
        p.inviter([99; 16], 0, HEURE, 1).unwrap();
        assert_eq!(p.invitations.len(), INVITATIONS_MAX);
        assert!(p.frapper(&joueur(1), &[99; 16], 0).is_ok());
    }

    #[test]
    fn une_adresse_ne_prend_pas_toute_la_porte() {
        let mut p = Porte::default();
        let a = |n: u8| Reseau::from(IpAddr::from([10, 0, 0, n]));
        assert_eq!((0..10).filter(|_| p.arriver(a(1), 0)).count(), PAR_ADRESSE as usize);
        assert!(p.arriver(a(2), 0), "une autre adresse passe");
        p.partir(a(1));
        assert!(p.arriver(a(1), 0) && !p.arriver(a(1), 0));
        // En tout.
        assert_eq!((3..20).filter(|n| p.arriver(a(*n), 0)).count(), ATTENTE_MAX as usize - 5);
        assert!(p.chargee());
        // Une maison en IPv6 a une seule adresse a nos yeux ; une adresse IPv4 ecrite en IPv6 reste la meme.
        let six = |t: &str| Reseau::from(t.parse::<IpAddr>().unwrap());
        assert_eq!(six("2001:db8:1:2::1"), six("2001:db8:1:2:ffff::9"));
        assert_ne!(six("2001:db8:1:2::1"), six("2001:db8:1:3::1"));
        assert_eq!(six("::ffff:10.0.0.1"), a(1));
    }

    #[test]
    fn qui_essaie_sans_arret_attend() {
        let mut p = Porte::default();
        let a = Reseau::V4(1);
        let passes = |p: &mut Porte, ms: u64| {
            let essai = |_: &i32| p.arriver(a, ms).then(|| p.partir(a)).is_some();
            (0..100).filter(essai).count()
        };
        assert_eq!(passes(&mut p, 0), ESSAIS_COUP as usize);
        assert_eq!(passes(&mut p, 3000), 3);
        // La table ne grandit pas sans fin, et une adresse oubliee repart a neuf.
        for i in 0..2 * ADRESSES_MAX as u32 {
            if p.arriver(Reseau::V4(1000 + i), 3000) {
                p.partir(Reseau::V4(1000 + i));
            }
        }
        assert!(p.adresses.len() <= ADRESSES_MAX);
        assert!(p.arriver(Reseau::V4(9), 60_000));
    }
}
