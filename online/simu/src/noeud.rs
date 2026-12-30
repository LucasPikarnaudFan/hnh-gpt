// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce que la simulation demande a une session : la forme de `Session` (contrat, paragraphe 3).
use hnh_contrat::{Entree, FicheSession, Id, JoueurId, Paquet, Participant, Refus, Registre, Role};
pub use hnh_session::Sortie;
use serde_json::Value;

pub trait Noeud {
    fn relie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie>;
    fn delie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie>;
    fn recevoir(&mut self, de: JoueurId, p: Paquet, ms: u64) -> Vec<Sortie>;
    fn repondre_a(&mut self, qui: JoueurId, oui: bool, role: Role, ms: u64) -> Vec<Sortie>;
    fn demander(&mut self, module: &str, quoi: Value, ms: u64) -> (Id, Vec<Sortie>);
    fn ceder(&mut self, a: Option<JoueurId>, ms: u64) -> Vec<Sortie>;
    fn battre(&mut self, ms: u64) -> Vec<Sortie>;
    fn quitter(&mut self, ms: u64) -> Vec<Sortie>;
    fn registre(&self) -> &Registre;
    fn participants(&self) -> &[Participant];
    fn hote(&self) -> JoueurId;
}

pub trait Fabrique {
    fn heberger(&self, moi: JoueurId, nom: &str, fiche: FicheSession, registre: Registre, ms: u64) -> Result<Box<dyn Noeud>, Refus>;
    fn rejoindre(&self, moi: JoueurId, entree: Entree, hote: JoueurId, registre: Registre, ms: u64) -> (Box<dyn Noeud>, Vec<Sortie>);
}
