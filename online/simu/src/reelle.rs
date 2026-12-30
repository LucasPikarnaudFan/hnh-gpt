// SPDX-License-Identifier: GPL-3.0-or-later
//! La vraie session (caisse `hnh-session`) derriere le trait de la simulation.
use crate::noeud::{Fabrique, Noeud, Sortie};
use hnh_contrat::{Entree, FicheSession, Id, JoueurId, Paquet, Participant, Refus, Registre, Role};
use hnh_session::Session;
use serde_json::Value;

impl Noeud for Session {
    fn relie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie> {
        Session::relie(self, qui, ms)
    }
    fn delie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie> {
        Session::delie(self, qui, ms)
    }
    fn recevoir(&mut self, de: JoueurId, p: Paquet, ms: u64) -> Vec<Sortie> {
        Session::recevoir(self, de, p, ms)
    }
    fn repondre_a(&mut self, qui: JoueurId, oui: bool, role: Role, ms: u64) -> Vec<Sortie> {
        Session::repondre_a(self, qui, oui, role, ms)
    }
    fn demander(&mut self, module: &str, quoi: Value, ms: u64) -> (Id, Vec<Sortie>) {
        Session::demander(self, module, quoi, ms)
    }
    fn ceder(&mut self, a: Option<JoueurId>, ms: u64) -> Vec<Sortie> {
        Session::ceder(self, a, ms)
    }
    fn battre(&mut self, ms: u64) -> Vec<Sortie> {
        Session::battre(self, ms)
    }
    fn quitter(&mut self, ms: u64) -> Vec<Sortie> {
        Session::quitter(self, ms)
    }
    fn registre(&self) -> &Registre {
        Session::registre(self)
    }
    fn participants(&self) -> &[Participant] {
        Session::participants(self)
    }
    fn hote(&self) -> JoueurId {
        Session::hote(self)
    }
}

/// Avec la releve automatique, que le vrai jeu laisse eteinte : ces parties ont ete ecrites pour elle.
pub struct Reelle;

impl Fabrique for Reelle {
    fn heberger(&self, moi: JoueurId, nom: &str, fiche: FicheSession, registre: Registre, ms: u64) -> Result<Box<dyn Noeud>, Refus> {
        let mut s = Session::heberger(moi, nom, fiche, registre, ms)?;
        s.releve_automatique(true);
        Ok(Box::new(s))
    }

    fn rejoindre(&self, moi: JoueurId, entree: Entree, hote: JoueurId, registre: Registre, ms: u64) -> (Box<dyn Noeud>, Vec<Sortie>) {
        let (mut s, sorties) = Session::rejoindre(moi, entree, hote, registre, ms);
        s.releve_automatique(true);
        (Box::new(s), sorties)
    }
}
