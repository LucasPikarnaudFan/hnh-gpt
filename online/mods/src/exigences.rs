// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce qu'une partie demande, compare ligne par ligne a ce que ce PC a, et un profil prepare a part.
//! Les exigences viennent d'un autre PC : bornees avant d'etre montrees. Rien ne se telecharge et rien ne s'active ici ; un greffon n'est
//! jamais demande, un mod personnel n'est jamais nomme.
use crate::{
    bibliotheque::Mod,
    conflits::conflits,
    court, faux,
    manifeste::{INCONNU, PARAMETRES_MAX, TOTAL_MAX, cle_valide, id_valide},
    profils::{Choix, MODS_MAX, Profil, Profils, SANS_MODS, valeur_bornee},
    texte_propre,
};
use hnh_contrat::{API_MODS, ExigenceMod, Exigences, ModPret, PROTOCOLE, Refus, RoleMod, Version, cachee};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    Pret,
    Manquant,
    AutreVersion,
    /// Le meme numero, mais pas les memes fichiers.
    AutreContenu,
    Dependance,
    Ordre,
    Reglage,
    Interdit,
    /// Facultatif : quelque chose de plus simple le remplace.
    Repli,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ligne {
    pub id: String,
    pub nom: String,
    pub statut: Statut,
    pub ici: Option<String>,
    pub la: Option<String>,
    pub quoi_faire: String,
    /// Tant qu'une ligne bloque, on n'entre pas.
    pub bloque: bool,
    /// Le poids que le joueur doit trouver lui-meme ; 0 : rien.
    pub octets: u64,
}

impl Ligne {
    fn nouvelle(id: &str, nom: &str, statut: Statut, ici: Option<String>, la: Option<String>, quoi_faire: impl Into<String>, bloque: bool) -> Self {
        Self { id: id.into(), nom: nom.into(), statut, ici, la, quoi_faire: quoi_faire.into(), bloque, octets: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preparation {
    /// Le profil pret a etre active ; rien tant qu'une ligne bloque.
    pub profil: Option<String>,
    pub a_faire: Vec<Ligne>,
}

impl Profils {
    /// Ce que ce profil demande aux autres joueurs. Les mods personnels n'y sont pas ; un profil de solo n'en a pas.
    pub fn exigences(&self, nom: &str) -> Result<Exigences, Refus> {
        let p = self.profil(nom)?;
        if let Some(pb) = conflits(&self.biblio, &p).into_iter().next() {
            return Err(faux("profil.hors_ligne", format!("{} {}", pb.texte, pb.quoi_faire)));
        }
        let mods = p.actifs().filter_map(|c| Some((c, self.paquet(c)?))).filter(|(_, q)| q.manifeste.role != RoleMod::Personnel).map(|(c, q)| {
            let m = &q.manifeste;
            ExigenceMod {
                id: m.id.clone(),
                nom: m.nom.clone(),
                role: m.role,
                version: m.version,
                empreinte: q.empreinte,
                dependances: m.dependances.iter().map(|d| (d.id.clone(), d.version)).collect(),
                parametres: m.valeurs(&c.parametres, true),
                sauvegarde: m.sauvegarde,
                redistribuable: m.redistribuable,
                octets: q.octets,
            }
        });
        Ok(Exigences { jeu: self.jeu.clone(), hnh: self.hnh.clone(), protocole: PROTOCOLE, api_mods: API_MODS, mods: mods.collect() })
    }

    /// Ligne par ligne, ce qui separe ce profil de la partie. Ne change rien.
    pub fn comparer(&self, e: &Exigences, nom: &str) -> Result<Vec<Ligne>, Refus> {
        verifier(e)?;
        Ok(self.comparer_a(e, &self.profil(nom)?))
    }

    /// « Preparer et rejoindre », apres l'accord du joueur : un profil a part, fait de sa propre bibliotheque et de ses mods personnels.
    /// Le profil de depart ne change pas, rien n'est active. S'il manque quelque chose, aucun profil n'est cree.
    pub fn preparer(&mut self, e: &Exigences, depuis: &str) -> Result<Preparation, Refus> {
        self.preparer_avec(e, depuis, true)
    }

    /// La meme chose, pour qui joue sans mods a lui : ses mods personnels restent dans son profil de depart.
    pub fn preparer_propre(&mut self, e: &Exigences, depuis: &str) -> Result<Preparation, Refus> {
        self.preparer_avec(e, depuis, false)
    }

    fn preparer_avec(&mut self, e: &Exigences, depuis: &str, les_miens: bool) -> Result<Preparation, Refus> {
        verifier(e)?;
        let base = self.profil(depuis)?;
        let mut p = Profil { nom: String::new(), mods: Vec::new() };
        for m in &e.mods {
            if self.biblio.trouver(&m.id, m.version, &m.empreinte).is_some_and(|q| q.en_ligne) {
                p.mods.push(Choix { id: m.id.clone(), version: m.version, empreinte: m.empreinte, actif: true, accord: false, parametres: m.parametres.clone() });
            }
        }
        let mut a_faire: Vec<_> = self.comparer_a(e, &p).into_iter().filter(|l| l.statut != Statut::Pret).collect();
        if !a_faire.iter().any(|l| l.bloque) {
            a_faire.extend(conflits(&self.biblio, &p).into_iter().map(|pb| {
                let id = pb.mods.first().map_or("", String::as_str);
                Ligne::nouvelle(id, id, Statut::Interdit, None, None, format!("{} C'est à l'hôte de corriger son profil.", pb.texte), true)
            }));
        }
        if a_faire.iter().any(|l| l.bloque) {
            return Ok(Preparation { profil: None, a_faire });
        }
        for c in base.actifs() {
            if self.paquet(c).is_some_and(personnel) && !p.mods.iter().any(|m| m.id == c.id) {
                if !les_miens {
                    let dit = "Coupé pendant cette partie en ligne. Ton profil de départ ne change pas.";
                    a_faire.push(Ligne::nouvelle(&c.id, self.nom_de(c), Statut::Interdit, Some(c.version.to_string()), None, dit, false));
                    continue;
                }
                p.mods.push(c.clone());
                if !conflits(&self.biblio, &p).is_empty() {
                    p.mods.pop();
                    let dit = "Coupé dans le profil préparé : il ne va pas avec les mods de cette partie.";
                    a_faire.push(Ligne::nouvelle(&c.id, self.nom_de(c), Statut::Interdit, Some(c.version.to_string()), None, dit, false));
                }
            }
        }
        let profil = if p.mods.is_empty() {
            SANS_MODS.to_owned()
        } else if let Some(n) = self.pareil(&p.mods) {
            n.to_owned()
        } else {
            let titre: String = e.mods.first().map_or("mes mods personnels", |m| m.nom.as_str()).chars().take(24).collect();
            self.ajouter(&format!("En ligne : {}", titre.trim()), p.mods)?
        };
        Ok(Preparation { profil: Some(profil), a_faire })
    }

    /// A l'entree, une derniere fois : le dossier actif, relu sur le disque, convient encore. Rend ce que ce PC dit avoir, et seulement
    /// parmi ce que la partie demande.
    pub fn entrer(&self, e: &Exigences) -> Result<Vec<ModPret>, Refus> {
        self.actif_convient(e, |l| l.bloque)
    }

    /// Pour qui joue sans mods a lui : le dossier actif, relu sur le disque, n'a que ceux de la partie. Un mod personnel compte aussi.
    pub fn sans_les_miens(&self, de_la_partie: &[ExigenceMod]) -> Result<(), Refus> {
        let siens: Vec<_> = self.controler()?.mods.into_iter().map(|m| ModPret { id: m.id, version: m.version, empreinte: m.empreinte }).collect();
        hnh_contrat::sans_mods_a_lui(de_la_partie, &siens)
    }

    /// Pour prendre la suite de l'hote, il faut tout : les regles de l'hote et les apparences aussi.
    pub fn peut_heberger(&self, e: &Exigences) -> Result<(), Refus> {
        self.actif_convient(e, |l| l.statut != Statut::Pret && l.id != "hnh").map(drop)
    }

    fn actif_convient(&self, e: &Exigences, gene: impl Fn(&Ligne) -> bool) -> Result<Vec<ModPret>, Refus> {
        verifier(e)?;
        let charge = self.controler()?;
        if let Some(l) = self.comparer_a(e, &self.profil_charge()).into_iter().find(gene) {
            return Err(faux("exigences.non", format!("« {} » : {}", l.nom, l.quoi_faire)));
        }
        // Un mod personnel ne se nomme pas, meme si l'hote le connait sous un autre role.
        let demandes = charge.mods.into_iter().filter(|m| m.role != RoleMod::Personnel && e.mods.iter().any(|x| x.id == m.id));
        Ok(demandes.map(|m| ModPret { id: m.id, version: m.version, empreinte: m.empreinte }).collect())
    }

    /// Deux profils de ce PC, cote a cote.
    pub fn comparer_profils(&self, a: &str, b: &str) -> Result<Vec<Ligne>, Refus> {
        let (a, b) = (self.profil(a)?, self.profil(b)?);
        let mut lignes = Vec::new();
        for c in &a.mods {
            let d = b.mods.iter().find(|d| d.id == c.id);
            let (statut, dit) = match d {
                None => (Statut::Manquant, format!("Seulement dans « {} ».", a.nom)),
                Some(d) if d.version != c.version => (Statut::AutreVersion, String::new()),
                Some(d) if d.empreinte != c.empreinte => (Statut::AutreContenu, "Même numéro, fichiers différents.".into()),
                Some(d) if d.actif != c.actif => (Statut::Reglage, format!("Actif seulement dans « {} ».", if c.actif { &a.nom } else { &b.nom })),
                Some(d) if d.parametres != c.parametres => (Statut::Reglage, "Pas les mêmes réglages.".into()),
                Some(_) => (Statut::Pret, String::new()),
            };
            lignes.push(Ligne::nouvelle(&c.id, self.nom_de(c), statut, Some(c.version.to_string()), d.map(|d| d.version.to_string()), dit, false));
        }
        for d in b.mods.iter().filter(|d| !a.mods.iter().any(|c| c.id == d.id)) {
            lignes.push(Ligne::nouvelle(&d.id, self.nom_de(d), Statut::Manquant, None, Some(d.version.to_string()), format!("Seulement dans « {} ».", b.nom), false));
        }
        let ids = |p: &Profil| p.mods.iter().map(|c| c.id.clone()).collect();
        lignes.extend(ordre(ids(&a), ids(&b), "L'ordre de chargement n'est pas le même.", false));
        Ok(lignes)
    }

    fn paquet(&self, c: &Choix) -> Option<&Mod> {
        self.biblio.trouver(&c.id, c.version, &c.empreinte)
    }

    fn nom_de<'a>(&'a self, c: &'a Choix) -> &'a str {
        self.paquet(c).map_or(&c.id, |q| &q.manifeste.nom)
    }

    fn comparer_a(&self, e: &Exigences, p: &Profil) -> Vec<Ligne> {
        let mut lignes = self.comparer_versions(e);
        for (i, m) in e.mods.iter().enumerate() {
            lignes.extend(liens(e, i));
            lignes.extend(self.juger(m, p));
        }
        for c in p.actifs().filter(|c| !e.mods.iter().any(|m| m.id == c.id)) {
            if !self.paquet(c).is_some_and(personnel) {
                let dit = "Cette partie se joue sans lui : « Préparer » fera une copie de ton profil où il n'est pas.";
                lignes.push(Ligne::nouvelle(&c.id, self.nom_de(c), Statut::Interdit, Some(c.version.to_string()), None, dit, true));
            }
        }
        let ici = p.actifs().filter(|c| e.mods.iter().any(|m| m.id == c.id)).map(|c| c.id.clone()).collect();
        let la = e.mods.iter().map(|m| m.id.clone()).collect();
        lignes.extend(ordre(ici, la, "Pas le même ordre de chargement : « Préparer » prendra celui de l'hôte.", true));
        lignes
    }

    fn comparer_versions(&self, e: &Exigences) -> Vec<Ligne> {
        let (moi, eux) = (API_MODS.to_string(), e.api_mods.to_string());
        let api = e.api_mods.0 == API_MODS.0 && e.api_mods <= API_MODS;
        [
            ("jeu", "Le jeu", self.jeu.clone(), e.jeu.clone(), true, "Il faut la même version du jeu chez tous."),
            // Le meme protocole les fait se parler ; deux versions de HNH ensemble restent a verifier, on le dit sans fermer la porte.
            ("hnh", "HNH", self.hnh.clone(), e.hnh.clone(), false, "Vous n'avez pas la même version de HNH. Si quelque chose cloche, mettez la même."),
            ("protocole", "HNH Online", PROTOCOLE.to_string(), e.protocole.to_string(), true, "Vos versions de HNH Online ne se parlent pas : celui qui a la plus ancienne met HNH à jour."),
            ("api_mods", "L'API des mods", moi.clone(), if api { moi } else { eux }, true, "Cette partie utilise une autre API de mods : mets HNH à jour."),
        ]
        .into_iter()
        .filter(|(_, _, ici, la, ..)| ici != la)
        .map(|(id, nom, ici, la, bloque, dit)| Ligne::nouvelle(id, nom, Statut::AutreVersion, Some(ici), Some(la), dit, bloque))
        .collect()
    }

    /// Un mod demande, face a ce profil et a la bibliotheque.
    fn juger(&self, m: &ExigenceMod, p: &Profil) -> Vec<Ligne> {
        let exact = self.biblio.trouver(&m.id, m.version, &m.empreinte);
        let nom = exact.map_or(&m.nom, |q| &q.manifeste.nom);
        let voulue = m.version.to_string();
        let ligne = |statut, ici, quoi_faire: String, bloque| Ligne::nouvelle(&m.id, nom, statut, ici, Some(voulue.clone()), quoi_faire, bloque);
        if let Some(q) = exact {
            if !q.en_ligne {
                return vec![ligne(Statut::Interdit, None, "C'est un programme : une partie n'a pas le droit d'en demander un.".into(), true)];
            }
            if q.manifeste.accepter(&m.parametres).is_err() || q.manifeste.valeurs(&m.parametres, true) != m.parametres {
                return vec![ligne(Statut::Interdit, None, "La partie lui demande des réglages qu'il n'a pas : c'est à l'hôte de corriger son profil.".into(), true)];
            }
        }
        // Ce que la partie en dit ne compte pas : la fiche d'ici dit si c'est un programme, ou un mod a moi seul (qui ne lui repond pas).
        let choix = p.actifs().find(|c| c.id == m.id);
        let mien = choix.and_then(|c| self.paquet(c));
        if mien.is_some_and(|q| !q.en_ligne) {
            return vec![ligne(Statut::Interdit, None, "Dans ton profil, c'est un programme : il ne vient pas en ligne. Prends un profil sans lui.".into(), true)];
        }
        let (choix, exact) = (choix.filter(|_| !mien.is_some_and(personnel)), exact.filter(|q| !personnel(q)));
        let commun = m.role == RoleMod::Commun;
        if let (Some(q), Some(c)) = (exact, choix.filter(|c| c.version == m.version && c.empreinte == m.empreinte)) {
            let ici = q.manifeste.valeurs(&c.parametres, true);
            if ici == m.parametres {
                return vec![ligne(Statut::Pret, Some(voulue.clone()), String::new(), false)];
            }
            let differents = q.manifeste.parametres.iter().filter(|(cle, _)| ici.get(*cle) != m.parametres.get(*cle));
            return differents
                .map(|(cle, d)| Ligne {
                    ici: Some(dire(&d.nom, ici.get(cle))),
                    la: Some(dire(&d.nom, m.parametres.get(cle))),
                    ..ligne(Statut::Reglage, None, "« Préparer » le réglera comme chez l'hôte, dans une copie de ton profil.".into(), commun)
                })
                .collect();
        }
        // Pas pret ici : une autre version dans ce profil, sinon ce que la bibliotheque a de plus proche.
        let proche = || {
            let v: Vec<Version> = self.biblio.versions(&m.id).map(|q| q.manifeste.version).collect();
            if v.contains(&m.version) { Some(m.version) } else { v.first().copied() }
        };
        let ici = choix.map(|c| c.version).or_else(|| if exact.is_some() { None } else { proche() });
        let (statut, constat) = match ici {
            None if exact.is_some() => (Statut::Manquant, format!("{nom} {voulue} requis, pas actif dans ce profil.")),
            None => (Statut::Manquant, format!("{nom} {voulue} requis, pas sur ce PC.")),
            Some(v) if v != m.version => (Statut::AutreVersion, format!("{nom} {voulue} requis, {v} installé.")),
            Some(_) => (Statut::AutreContenu, format!("{nom} {voulue} : même numéro que le tien, mais pas les mêmes fichiers.")),
        };
        let faire = if exact.is_some() {
            format!("« Préparer » fera une copie de ton profil avec la version {voulue}.")
        } else {
            format!("Prends la version {voulue} ({}) depuis sa source, puis « Importer un mod » : HNH ne la télécharge pas.", taille(m.octets))
        };
        let (statut, suite) = match m.role {
            RoleMod::Apparence => (Statut::Repli, " Facultatif : sans lui, tu verras une apparence plus simple."),
            RoleMod::Hote => (statut, " Sans lui, tu peux jouer, mais pas prendre la suite de l'hôte."),
            RoleMod::Commun | RoleMod::Personnel => (statut, ""),
        };
        vec![Ligne { octets: if exact.is_some() { 0 } else { m.octets }, ..ligne(statut, ici.map(|v| v.to_string()), format!("{constat} {faire}{suite}"), commun) }]
    }
}

fn personnel(q: &Mod) -> bool {
    q.en_ligne && q.manifeste.role == RoleMod::Personnel
}

/// Les exigences recues : assez petites, bien ecrites, et rien qu'une partie n'a le droit de demander.
fn verifier(e: &Exigences) -> Result<(), Refus> {
    let non = |t: &str| Err(faux("exigence.fausse", t));
    let mal = "Cette partie décrit mal ses mods : HNH ne la suit pas.";
    if e.mods.len() > MODS_MAX || [&e.jeu, &e.hnh].iter().any(|t| t.len() > 100 || t.chars().any(cachee)) {
        return non(mal);
    }
    let mut vus = BTreeSet::new();
    for m in &e.mods {
        let bon = id_valide(&m.id)
            && !m.id.starts_with(INCONNU)
            && texte_propre("", &m.nom, 48).is_ok()
            && m.dependances.len() <= MODS_MAX
            && m.dependances.iter().all(|(id, _)| id_valide(id))
            && m.parametres.len() <= PARAMETRES_MAX
            && m.parametres.iter().all(|(c, v)| cle_valide(c) && valeur_bornee(v))
            && m.octets <= TOTAL_MAX;
        if !bon || !vus.insert(&m.id) {
            return non(mal);
        }
        if m.role == RoleMod::Personnel {
            return non("Cette partie veut connaître un de tes mods personnels : ça ne la regarde pas, HNH refuse.");
        }
    }
    Ok(())
}

/// Les dependances d'un mod demande : dans la partie, assez recentes, et chargees avant lui.
fn liens(e: &Exigences, i: usize) -> Vec<Ligne> {
    let m = &e.mods[i];
    let mauvais = m.dependances.iter().filter_map(|(id, min)| {
        let (statut, dit) = match e.mods.iter().position(|x| x.id == *id && x.version >= *min) {
            Some(j) if j < i => return None,
            Some(_) => (Statut::Ordre, "se charge trop tard"),
            None => (Statut::Dependance, "n'est pas dans cette partie, ou trop vieux"),
        };
        Some(Ligne::nouvelle(id, id, statut, None, Some(format!("{min} ou plus")), format!("« {} » en a besoin, mais il {dit} : c'est à l'hôte de corriger son profil.", m.nom), true))
    });
    mauvais.collect()
}

/// L'ordre relatif de ce que les deux ont en commun.
fn ordre(mut ici: Vec<String>, mut la: Vec<String>, dit: &str, bloque: bool) -> Option<Ligne> {
    la.retain(|x| ici.contains(x));
    ici.retain(|x| la.contains(x));
    let i = ici.iter().zip(&la).position(|(a, b)| a != b)?;
    Some(Ligne::nouvelle(&la[i], &la[i], Statut::Ordre, Some(ici.join(", ")), Some(la.join(", ")), dit, bloque))
}

fn dire(nom: &str, v: Option<&Value>) -> String {
    let v = match v {
        None => "rien".into(),
        Some(Value::Bool(b)) => if *b { "oui" } else { "non" }.into(),
        Some(Value::String(t)) => court(t),
        Some(v) => v.to_string(),
    };
    format!("{nom} : {v}")
}

fn taille(octets: u64) -> String {
    match octets {
        0..1024 => "moins de 1 Ko".into(),
        1024..1_048_576 => format!("{} Ko", octets.div_ceil(1024)),
        _ => format!("{},{} Mo", octets >> 20, (octets % 1_048_576) * 10 / 1_048_576),
    }
}
