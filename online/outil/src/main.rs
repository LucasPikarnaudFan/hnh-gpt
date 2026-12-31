// SPDX-License-Identifier: GPL-3.0-or-later
//! `hnh-online.exe --dossier <racine> <commande>` : un objet JSON sur l'entree, une ligne JSON en sortie. Le launcher n'a rien d'autre a connaitre.
#![forbid(unsafe_code)]

mod club;
mod commandes;
mod invitations;
mod racine;

use hnh_campagne::Coffre;
use hnh_contrat::{Chemin, FicheSession, Refus};
use liaison::{identite, reseau::salon::{self, Route}};
use serde_json::{Value, json};
use std::{io::{IsTerminal, Read, stdin}, path::PathBuf, process::ExitCode, time::{SystemTime, UNIX_EPOCH}};

const ENTREE_MAX: u64 = 4 << 20;

fn main() -> ExitCode {
    let (ligne, code) = match faire() {
        Ok(r) => (json!({"ok": true, "r": r}), 0),
        Err(refus) => (json!({"ok": false, "refus": refus}), 1),
    };
    println!("{ligne}");
    ExitCode::from(code)
}

fn faire() -> Result<Value, Refus> {
    let usage = || Refus::nouveau("usage", "hnh-online.exe --dossier <racine> <commande>");
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    let [option, dossier, commande] = &a[..] else { return Err(usage()) };
    if option != "--dossier" {
        return Err(usage());
    }
    let mut texte = String::new();
    if commande == invitations::ECOUTER || commande == club::CLUB {
        texte = invitations::lire()?;
    } else if !stdin().is_terminal() {
        stdin().take(ENTREE_MAX + 1).read_to_string(&mut texte).map_err(|_| Refus::nouveau("demande.fausse", "Demande illisible."))?;
    }
    if texte.len() as u64 > ENTREE_MAX {
        return Err(Refus::nouveau("demande.longue", "Demande trop longue."));
    }
    let demande = match texte.trim_start_matches('\u{feff}').trim() {
        "" => json!({}),
        t => serde_json::from_str(t).map_err(|_| Refus::nouveau("demande.fausse", "Demande illisible."))?,
    };
    let racine = racine::Racine::ouvrir(&PathBuf::from(dossier))?;
    if commande == invitations::ECOUTER || commande == invitations::ENVOYER {
        return invitations::executer(&racine, commande == invitations::ECOUTER, demande);
    }
    if commande == club::CLUB {
        return club::executer(&racine, demande);
    }
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let regarder = |code: &str, chemin: Chemin, relais: Option<&str>| fiche(&racine, code, chemin, relais);
    commandes::Ici { racine: &racine, moi: &moi, fiche: &regarder, hote: &salon::hote_du_code, permis: &hnh_contrat::mods_permis, secs }.faire(commande.to_str().ok_or_else(usage)?, demande)
}

/// L'identite de cette installation : creee au premier besoin, scellee par Windows. La cle ne sort jamais d'ici.
fn moi(r: &racine::Racine) -> Result<hnh_contrat::JoueurId, Refus> {
    Ok(identite::charger_ou_creer(&r.sous("identite")?)?.1)
}

/// Le seul appel d'ici qui parle au reseau. `HNH_ONLINE_LOCAL=1` : rien ne sort de ce PC, meme avec l'accord.
/// Un hote deja avec moi dans une campagne de ce PC sait qui regarde, et montre la fiche entiere. Un autre ne l'apprend pas.
fn fiche(r: &racine::Racine, code: &str, chemin: Chemin, relais: Option<&str>) -> Result<FicheSession, Refus> {
    let local = std::env::var_os("HNH_ONLINE_LOCAL").is_some_and(|v| v == "1");
    let route = Route::choisir(chemin, relais, local)?;
    let ma_cle = || {
        let hote = salon::hote_du_code(code).ok()?;
        let (cle, moi) = identite::charger_ou_creer(&r.sous("identite").ok()?).ok()?;
        (hote != moi && Coffre::ouvrir(&r.sous("campagnes").ok()?, moi).ok()?.connait(&hote).ok()?).then_some(cle)
    };
    match ma_cle() {
        Some(cle) => salon::fiche_avec(code, &route, cle),
        None => salon::fiche(code, &route),
    }
}
