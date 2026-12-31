// SPDX-License-Identifier: GPL-3.0-or-later
//! Seules deux commandes ont accès aux invitations. L'entrée du service reste
//! ouverte pendant l'écoute. Toute ligne après la première ou EOF met fin au service.
use crate::racine::Racine;
use hnh_contrat::{Chemin, JoueurId, Refus};
use liaison::identite;
use liaison::reseau::salon::{
    Route,
    invitations::{self, Etat},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

pub const ECOUTER: &str = "invitations-ecouter";
pub const ENVOYER: &str = "invitation-envoyer";
pub const RELAIS: &str = "https://euc1-1.relay.n0.iroh.link/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Demande {
    chemin: Chemin,
    relais: Option<String>,
    #[serde(default)]
    accord: bool,
    id: Option<JoueurId>,
    code: Option<String>,
    // Banc hors ligne uniquement. Toujours 127.0.0.1.
    port: Option<u16>,
}

fn faux() -> Refus {
    Refus::nouveau("invitation.demande", "Demande d’invitation incorrecte.")
}

impl Demande {
    fn route(&self, local: bool, ecoute: bool) -> Result<Route, Refus> {
        if !self.accord {
            return Err(Refus::nouveau("ordre.accord", "Accepte le relais avant d’activer les invitations."));
        }
        if ecoute && (self.id.is_some() || self.code.is_some() || self.port.is_some()) {
            return Err(faux());
        }
        match (self.chemin, self.relais.as_deref()) {
            (Chemin::Relais, Some(RELAIS)) if self.port.is_none() => (),
            (Chemin::CePc, None) if local && (ecoute || self.port.is_some_and(|n| n > 0)) => (),
            _ => return Err(faux()),
        }
        Route::choisir(self.chemin, self.relais.as_deref(), local)
    }
}

pub fn lire() -> Result<String, Refus> {
    let mut ligne = String::new();
    io::stdin().lock().take(4097).read_line(&mut ligne).map_err(|_| faux())?;
    if ligne.len() > 4096 || !ligne.ends_with('\n') {
        return Err(faux());
    }
    Ok(ligne)
}

pub fn executer(racine: &Racine, ecoute: bool, valeur: Value) -> Result<Value, Refus> {
    let d: Demande = serde_json::from_value(valeur).map_err(|_| faux())?;
    let local = std::env::var_os("HNH_ONLINE_LOCAL").is_some_and(|v| v == "1");
    let route = d.route(local, ecoute)?;
    let social = racine.sous("social")?;
    let (cle, _) = identite::charger_ou_creer(&racine.sous("identite")?)?;
    if !ecoute {
        invitations::envoyer(&route, cle, &social, d.id.ok_or_else(faux)?, &d.code.ok_or_else(faux)?, d.port)?;
        return Ok(json!({"etat":"remise"}));
    }
    let (stop, fin) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("fin-invitations".into())
        .spawn(move || {
            let _ = io::stdin().read(&mut [0u8; 1]);
            let _ = stop.send(());
        })
        .map_err(|_| faux())?;
    invitations::ecouter(&route, cle, &social, fin, |signal| {
        let r = match signal {
            Etat::Pret(Some(port)) => json!({"etat":"pret","port":port}),
            Etat::Pret(None) => json!({"etat":"pret"}),
            Etat::Invitation { id, nom, code } => json!({"etat":"invitation","id":id,"nom":nom,"code":code}),
        };
        let mut sortie = io::stdout().lock();
        writeln!(sortie, "{}", json!({"ok":true,"r":r}))?;
        sortie.flush()
    })?;
    Ok(json!({"etat":"arret"}))
}
