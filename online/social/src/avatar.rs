// SPDX-License-Identifier: GPL-3.0-or-later
//! L'apparence : des numeros, rien d'autre. Les listes de numeros permis viennent de l'exterieur.
use hnh_contrat::Refus;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Un personnage disponible : `modele` seul. Un avatar cree : `modele` (la base) et ses options. 0 : rien.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Avatar {
    pub modele: u32,
    #[serde(default)]
    pub morphologie: u32,
    #[serde(default)]
    pub coiffure: u32,
    #[serde(default)]
    pub tenue: u32,
    #[serde(default)]
    pub acc1: u32,
    #[serde(default)]
    pub acc2: u32,
    #[serde(default)]
    pub acc3: u32,
    #[serde(default)]
    pub acc4: u32,
}

/// Ce que CE PC sait montrer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogue {
    pub modeles: BTreeSet<u32>,
    pub morphologies: BTreeSet<u32>,
    pub coiffures: BTreeSet<u32>,
    pub tenues: BTreeSet<u32>,
    pub accessoires: BTreeSet<u32>,
    /// Le modele montre a la place d'un modele inconnu.
    pub repli: u32,
}

impl Catalogue {
    pub fn repli(&self) -> Avatar {
        Avatar { modele: self.repli, ..Avatar::default() }
    }
}

impl Avatar {
    /// Lit une demande : un objet de numeros connus (`k` est ignore). Tout le reste est refuse.
    pub fn lire(quoi: &Value) -> Result<Self, Refus> {
        let faux = || Refus::nouveau("avatar.faux", "Cet avatar est mal écrit.");
        let mut o = quoi.as_object().filter(|o| o.len() <= 9).ok_or_else(faux)?.clone();
        o.remove("k");
        serde_json::from_value(Value::Object(o)).map_err(|_| faux())
    }

    pub fn valider(&self, c: &Catalogue) -> Result<(), Refus> {
        let option = |liste: &BTreeSet<u32>, n: u32| n == 0 || liste.contains(&n);
        let bon = c.modeles.contains(&self.modele)
            && option(&c.morphologies, self.morphologie)
            && option(&c.coiffures, self.coiffure)
            && option(&c.tenues, self.tenue)
            && [self.acc1, self.acc2, self.acc3, self.acc4].into_iter().all(|a| option(&c.accessoires, a));
        if bon { Ok(()) } else { Err(Refus::nouveau("avatar.inconnu", "Cette apparence n'est pas disponible.")) }
    }

    /// Ce qui se montre ici : jamais une erreur. Modele inconnu : le repli ; option inconnue : rien.
    pub fn montrer(&self, c: &Catalogue) -> Avatar {
        if !c.modeles.contains(&self.modele) {
            return c.repli();
        }
        let garde = |liste: &BTreeSet<u32>, n: u32| if liste.contains(&n) { n } else { 0 };
        Avatar {
            modele: self.modele,
            morphologie: garde(&c.morphologies, self.morphologie),
            coiffure: garde(&c.coiffures, self.coiffure),
            tenue: garde(&c.tenues, self.tenue),
            acc1: garde(&c.accessoires, self.acc1),
            acc2: garde(&c.accessoires, self.acc2),
            acc3: garde(&c.accessoires, self.acc3),
            acc4: garde(&c.accessoires, self.acc4),
        }
    }
}
