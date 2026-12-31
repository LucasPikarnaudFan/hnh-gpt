// SPDX-License-Identifier: GPL-3.0-or-later
//! `club` : le HNH Club du launcher, ouvert aussi longtemps que lui. Une première ligne (le relais accepté), puis une ligne par clic ; en
//! sortie, une ligne par changement. L'entrée se ferme : les amis l'apprennent, et le service finit.
use crate::{invitations::RELAIS, racine::Racine};
use hnh_contrat::Refus;
use liaison::{club, identite};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc::channel;

pub const CLUB: &str = "club";
/// Un clic : un genre, un identifiant, un nom.
const LIGNE_MAX: u64 = 8192;

pub fn executer(racine: &Racine, premiere: Value) -> Result<Value, Refus> {
    let local = std::env::var_os("HNH_ONLINE_LOCAL").is_some_and(|v| v == "1");
    // Le relais que le joueur a accepté, et aucun autre. En local, `Route::choisir` n'admet que ce PC.
    if !local && premiere["relais"] != RELAIS {
        return Err(Refus::nouveau("relais.autre", "Ce relais n'est pas celui que tu as accepté."));
    }
    racine.sous("social")?;
    let (cle, _) = identite::charger_ou_creer(&racine.sous("identite")?)?;
    let (vers, entree) = channel();
    let lire = move || {
        loop {
            let mut ligne = String::new();
            match io::stdin().lock().take(LIGNE_MAX).read_line(&mut ligne) {
                Ok(n) if n > 0 && ligne.ends_with('\n') => {}
                // Fermée, ou bien plus longue qu'un clic : le launcher n'est plus là.
                _ => return,
            }
            let clic = serde_json::from_str::<Value>(&ligne).ok().filter(Value::is_object);
            if clic.is_some_and(|c| vers.send(c).is_err()) {
                return;
            }
        }
    };
    std::thread::Builder::new().name("club-entree".into()).spawn(lire).map_err(|_| Refus::nouveau("panne", "Le Club n'a pas pu démarrer."))?;
    club::tenir_pour_le_launcher(racine.chemin(), cle, local, premiere, &entree, |r| {
        let mut sortie = io::stdout().lock();
        writeln!(sortie, "{}", json!({"ok": true, "r": r})).and_then(|()| sortie.flush()).is_ok()
    })?;
    Ok(json!({"etat": "arret"}))
}
