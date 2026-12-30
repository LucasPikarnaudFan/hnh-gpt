// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce qui ne va pas dans un profil : chaque probleme avec sa phrase, et quoi faire.
use crate::{
    bibliotheque::{Bibliotheque, Mod},
    profils::{Choix, Profil},
};
use hnh_contrat::RoleMod;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gravite {
    /// Le profil ne s'active pas.
    Bloquant,
    /// Il s'active, mais ne va pas en ligne.
    SoloSeulement,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Probleme {
    pub gravite: Gravite,
    pub code: &'static str,
    pub texte: String,
    pub quoi_faire: String,
    /// Les ids en cause.
    pub mods: Vec<String>,
}

fn bloque(code: &'static str, mods: &[&str], texte: String, quoi_faire: impl Into<String>) -> Probleme {
    Probleme { gravite: Gravite::Bloquant, code, texte, quoi_faire: quoi_faire.into(), mods: mods.iter().map(|m| (*m).to_owned()).collect() }
}

fn solo(code: &'static str, mods: &[&str], texte: String, quoi_faire: &str) -> Probleme {
    Probleme { gravite: Gravite::SoloSeulement, ..bloque(code, mods, texte, quoi_faire) }
}

/// Seuls les mods actifs comptent : un mod coupe ne gene personne.
pub(crate) fn conflits(biblio: &Bibliotheque, profil: &Profil) -> Vec<Probleme> {
    let mut pbs = Vec::new();
    let mut la: Vec<(&Choix, &Mod)> = Vec::new();
    for c in profil.actifs() {
        match biblio.trouver(&c.id, c.version, &c.empreinte) {
            Some(p) => la.push((c, p)),
            None => pbs.push(bloque(
                "absent",
                &[&c.id],
                format!("« {} » {} n'est pas dans ta bibliothèque, ou il y est abîmé.", c.id, c.version),
                "Importe-le de nouveau depuis sa source, ou désactive-le dans ce profil.",
            )),
        }
    }
    let rang: BTreeMap<&str, usize> = la.iter().enumerate().map(|(i, (c, _))| (c.id.as_str(), i)).collect();
    let liens: BTreeMap<&str, Vec<&str>> = la.iter().map(|(c, p)| (c.id.as_str(), p.manifeste.dependances.iter().map(|d| d.id.as_str()).collect())).collect();
    let ronde = boucle(&liens);
    if !ronde.is_empty() {
        let noms: Vec<_> = ronde.iter().chain(ronde.first()).copied().collect();
        pbs.push(bloque("boucle", &ronde, format!("Ces mods s'attendent les uns les autres : {}.", noms.join(" → ")), "Désactives-en un, et signale-le à son auteur."));
    }
    for (i, (c, p)) in la.iter().enumerate() {
        let (m, nom) = (&p.manifeste, &p.manifeste.nom);
        if !p.en_ligne {
            if !c.accord {
                pbs.push(bloque(
                    "accord",
                    &[&c.id],
                    format!("« {nom} » est un programme : HNH ne peut pas vérifier ce qu'il fait."),
                    "Ne l'active que si tu sais d'où il vient, et confirme-le.",
                ));
            }
            pbs.push(solo("solo", &[&c.id], format!("« {nom} » ne marche qu'en solo : personne ne peut vérifier ce qu'il change."), "Pour jouer en ligne, fais une copie du profil sans lui."));
        }
        if let Err(refus) = m.accepter(&c.parametres) {
            pbs.push(bloque("reglage", &[&c.id], refus.texte, "Remets ce réglage à sa valeur d'origine."));
        }
        for d in &m.dependances {
            let Some((j, q)) = rang.get(d.id.as_str()).map(|&j| (j, la[j].1)) else {
                let ici = biblio.versions(&d.id).any(|q| q.manifeste.version >= d.version);
                let faire = if ici { format!("Active « {} » dans ce profil.", d.id) } else { format!("Importe « {} » {} ou plus récent depuis sa source, puis active-le.", d.id, d.version) };
                pbs.push(bloque("dependance", &[&c.id, &d.id], format!("« {nom} » a besoin de « {} », qui n'est pas actif.", d.id), faire));
                continue;
            };
            let autre = &q.manifeste;
            if autre.version < d.version {
                pbs.push(bloque(
                    "dependance_vieille",
                    &[&c.id, &d.id],
                    format!("« {nom} » a besoin de « {} » {} ou plus récent ; tu as le {}.", autre.nom, d.version, autre.version),
                    format!("Importe « {} » {} ou plus récent depuis sa source, et prends-le dans ce profil.", autre.nom, d.version),
                ));
            } else if j > i && !(ronde.contains(&c.id.as_str()) && ronde.contains(&d.id.as_str())) {
                let (dit, faire) = (format!("« {} » doit se charger avant « {nom} ».", autre.nom), format!("Monte « {} » au-dessus de « {nom} ».", autre.nom));
                pbs.push(bloque("ordre", &[&d.id, &c.id], dit, faire));
            }
            if autre.role == RoleMod::Personnel && m.role != RoleMod::Personnel {
                pbs.push(solo(
                    "dependance_personnelle",
                    &[&c.id, &d.id],
                    format!("« {nom} » change la partie, mais il dépend de « {} », qui est personnel : les autres ne sauraient pas qu'il le leur faut.", autre.nom),
                    "C'est à son auteur de le corriger. En ligne, joue sans lui.",
                ));
            }
        }
        for (d, q) in &la[..i] {
            let (autre, deux) = (&q.manifeste, [d.id.as_str(), c.id.as_str()]);
            if m.conflits.contains(&d.id) || autre.conflits.contains(&c.id) {
                pbs.push(bloque("conflit", &deux, format!("« {} » et « {nom} » ne vont pas ensemble : leur auteur le dit.", autre.nom), "Désactive l'un des deux."));
            }
            if let Some(r) = m.ressources.iter().find(|r| autre.ressources.contains(r)) {
                pbs.push(bloque("ressource", &deux, format!("« {} » et « {nom} » veulent tous les deux changer « {r} ».", autre.nom), "Désactive l'un des deux."));
            }
            // Les greffons partagent un seul dossier, celui de leur chargeur ; les autres mods ont chacun le leur.
            if !p.en_ligne && !q.en_ligne {
                let eux: BTreeSet<_> = autre.fichiers.iter().map(|f| f.chemin.to_ascii_lowercase()).collect();
                if let Some(f) = m.fichiers.iter().find(|f| eux.contains(&f.chemin.to_ascii_lowercase())) {
                    pbs.push(bloque("fichier", &deux, format!("« {} » et « {nom} » apportent le même fichier : « {} ».", autre.nom, f.chemin), "Désactive l'un des deux."));
                }
            }
        }
    }
    pbs
}

/// Un cercle de dependances, ou rien. Une dependance absente n'en fait pas partie.
fn boucle<'a>(liens: &BTreeMap<&'a str, Vec<&'a str>>) -> Vec<&'a str> {
    let mut reste = liens.clone();
    loop {
        let libres: Vec<_> = reste.iter().filter(|(_, d)| !d.iter().any(|x| reste.contains_key(x))).map(|(n, _)| *n).collect();
        if libres.is_empty() {
            break;
        }
        libres.iter().for_each(|n| drop(reste.remove(n)));
    }
    // Chacun de ceux qui restent en attend un autre qui reste : en suivant, on repasse forcement au meme endroit.
    let mut chemin = Vec::new();
    let mut ici = reste.keys().next().copied();
    while let Some(n) = ici {
        if let Some(debut) = chemin.iter().position(|c| *c == n) {
            return chemin.split_off(debut);
        }
        chemin.push(n);
        ici = reste.get(n).and_then(|d| d.iter().find(|x| reste.contains_key(*x)).copied());
    }
    Vec::new()
}
