// SPDX-License-Identifier: GPL-3.0-or-later
//! Un point de reprise : un fichier ecrit une fois, jamais modifie. Le meme fichier sert de copie chez un ami.
//!   hnh-campagne-point 1 <empreinte de l'en-tete>
//!   <l'en-tete, qui porte l'empreinte et la taille du contenu>
//!   <le contenu : l'etat entier du registre, et ce qu'il fallait avoir pour jouer ce soir-la>
//! Un seul octet change se voit. L'en-tete suffit a montrer une liste.
use crate::disque;
use crate::etat::{Campagne, visible};
use hnh_contrat::{Droits, Empreinte, Exigences, Id, Instantane, JoueurId, NUMERO_MAX, PROTOCOLE, Refus, ResumeCampagne, Role};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const TITRE: &str = "hnh-campagne-point ";
const FORMAT: &str = "1 ";
pub(crate) const POINT_MAX: u64 = 8 * 1024 * 1024;
/// Le titre et l'en-tete.
const ENTETE_MAX: u64 = 128 * 1024;
/// Une copie d'ailleurs s'arrete a la moitie : il nous reste toujours de quoi ecrire la suite.
pub(crate) const NUMERO_RECU_MAX: u64 = NUMERO_MAX / 2;
/// Plus de 4 000 ans : une horloge folle, ou un menteur.
const SECS_MAX: u64 = 1 << 37;
const MOTIF_MAX: usize = 120;

fn aucune() -> Empreinte {
    Empreinte([0; 32])
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembreVu {
    pub nom: String,
    pub role: Role,
}

/// Ce qu'un point dit de lui, sans lire l'etat entier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Son nom : l'empreinte de tout ce qui suit. Ne s'ecrit pas dans l'en-tete lui-meme.
    #[serde(skip, default = "aucune")]
    pub id: Empreinte,
    pub campagne: Id,
    pub nom: String,
    pub membres: BTreeMap<JoueurId, MembreVu>,
    /// Combien de missions reussies.
    pub missions: u64,
    /// Le plus avance de ceux d'avant qui etait la quand il a ete ecrit.
    pub parent: Option<Empreinte>,
    pub rang: u64,
    /// Ce que le joueur lit : « mission réussie », « Début de partie »…
    pub motif: String,
    pub par: JoueurId,
    /// Secondes depuis 1970, a l'horloge de celui qui l'a ecrit : pour montrer, jamais pour decider.
    pub secs: u64,
    /// Une mission de plus que son parent.
    pub jalon: bool,
    /// Le vieux point dont il reprend la progression.
    pub restaure: Option<Empreinte>,
    pub epoque: u64,
    pub seq: u64,
    pub fil: Id,
    /// Pour chaque fil, le dernier fait compris ici.
    pub lignee: BTreeMap<Id, u64>,
    pub contenu: Empreinte,
    pub octets: u64,
}

impl Point {
    /// Tout ce que l'autre savait est compris ici. Ni l'un ni l'autre : deux branches.
    pub fn contient(&self, autre: &Point) -> bool {
        self.lignee.get(&autre.fil).is_some_and(|s| *s >= autre.seq)
    }

    pub fn droits(&self, j: &JoueurId) -> Droits {
        self.membres.get(j).map_or(Role::Inconnu, |m| m.role).droits()
    }

    pub fn resume(&self) -> ResumeCampagne {
        ResumeCampagne {
            id: self.campagne,
            nom: self.nom.clone(),
            membres: self.membres.values().map(|m| m.nom.clone()).collect(),
            point: self.motif.clone(),
            enregistree: self.secs,
            empreinte: self.id,
        }
    }

    fn json(&self) -> String {
        serde_json::to_string(self).expect("un en-tete s'ecrit toujours")
    }

    /// Retrouve son nom apres une lecture.
    pub(crate) fn nomme(mut self) -> Self {
        self.id = Empreinte::de(self.json().as_bytes());
        self
    }
}

/// Un point relu en entier et verifie.
#[derive(Clone, Debug, PartialEq)]
pub struct Contenu {
    pub point: Point,
    pub etat: Instantane,
    pub exigences: Exigences,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dedans {
    etat: Instantane,
    exigences: Exigences,
}

#[derive(Serialize)]
struct Dehors<'a> {
    etat: &'a Instantane,
    exigences: &'a Exigences,
}

/// Ce que l'appelant dit d'un point neuf.
pub(crate) struct Dire<'a> {
    pub motif: &'a str,
    pub par: JoueurId,
    pub secs: u64,
    pub restaure: Option<Empreinte>,
}

pub(crate) fn abime() -> Refus {
    Refus::nouveau("point.abime", "Ce point de reprise est abîmé.")
}

fn inconnu() -> Refus {
    Refus::nouveau("point.recent", "Ce point vient d'une autre version de HNH Online : mets HNH à jour pour le lire. Rien n'a été changé.")
}

pub(crate) fn trop_gros() -> Refus {
    Refus::nouveau("point.gros", "Cette campagne est trop grosse.")
}

fn vus(c: &Campagne) -> BTreeMap<JoueurId, MembreVu> {
    c.membres.iter().map(|(j, m)| (*j, MembreVu { nom: m.nom.clone(), role: m.role })).collect()
}

/// Les memes bornes pour ecrire et pour lire. `entete` : le titre et l'en-tete, en octets.
fn dans_les_bornes(p: &Point, entete: usize) -> bool {
    entete as u64 <= ENTETE_MAX
        && p.seq.max(p.epoque).max(p.rang) < NUMERO_MAX
        && p.secs < SECS_MAX
        && p.lignee.values().all(|s| *s <= p.seq)
        && visible(&p.motif, MOTIF_MAX).as_ref() == Some(&p.motif)
}

/// L'en-tete et le fichier entier. `avant` : les points dont celui-ci peut etre la suite. Ce qui ne se relirait pas n'est jamais rendu.
pub(crate) fn emballer<'a>(etat: &Instantane, exigences: &Exigences, avant: impl Iterator<Item = &'a Point>, d: &Dire) -> Result<(Point, Vec<u8>), Refus> {
    let c = Campagne::de(etat)?;
    let (Some(campagne), Some((fil, lignee))) = (c.id, c.lignee(etat.seq)) else {
        return Err(Refus::nouveau("campagne.aucune", "Aucune campagne n'est ouverte."));
    };
    let contenu = serde_json::to_vec(&Dehors { etat, exigences }).map_err(|_| abime())?;
    let parent = avant.filter(|p| lignee.get(&p.fil).is_some_and(|s| *s >= p.seq)).max_by_key(|p| (p.rang, p.id));
    let missions = c.commun.missions.len() as u64;
    let p = Point {
        id: aucune(),
        campagne,
        nom: c.nom.clone(),
        membres: vus(&c),
        missions,
        parent: parent.map(|p| p.id),
        rang: parent.map_or(0, |p| p.rang.saturating_add(1)),
        motif: visible(&d.motif.trim().chars().take(MOTIF_MAX).collect::<String>(), MOTIF_MAX).unwrap_or_else(|| "Sauvegarde".to_owned()),
        par: d.par,
        secs: d.secs,
        jalon: parent.is_some_and(|p| missions > p.missions),
        restaure: d.restaure,
        epoque: etat.epoque,
        seq: etat.seq,
        fil,
        lignee,
        contenu: Empreinte::de(&contenu),
        octets: contenu.len() as u64,
    }
    .nomme();
    let mut o = format!("{TITRE}{FORMAT}{}\n{}\n", p.id, p.json()).into_bytes();
    let entete = o.len() as u64;
    o.extend_from_slice(&contenu);
    if entete > ENTETE_MAX || o.len() as u64 > POINT_MAX {
        return Err(trop_gros());
    }
    match Contenu::lire(&o) {
        Ok(relu) if relu.point == p => Ok((p, o)),
        _ => Err(Refus::nouveau("point.impossible", "Ce point ne pourrait pas se relire : il n'est pas enregistré. Celui d'avant est intact.")),
    }
}

/// L'en-tete verifie, et l'endroit ou commence le contenu.
pub(crate) fn lire_entete(o: &[u8]) -> Result<(Point, usize), Refus> {
    let ligne = |debut: usize, max: usize| {
        let suite = o.get(debut..).unwrap_or(&[]);
        suite.iter().take(max).position(|c| *c == b'\n').map(|n| (&suite[..n], debut + n + 1)).ok_or_else(abime)
    };
    let (titre, debut) = ligne(0, 128)?;
    let titre = std::str::from_utf8(titre).ok().and_then(|t| t.strip_prefix(TITRE)).ok_or_else(abime)?;
    let id: Empreinte = titre.strip_prefix(FORMAT).ok_or_else(inconnu)?.parse().map_err(|_| abime())?;
    let (entete, debut) = ligne(debut, ENTETE_MAX as usize)?;
    if Empreinte::de(entete) != id {
        return Err(abime());
    }
    let p = serde_json::from_slice::<Point>(entete).map_err(|_| inconnu())?.nomme();
    // Ecrit autrement que nous l'ecririons : une autre version.
    if p.id != id {
        return Err(inconnu());
    }
    if dans_les_bornes(&p, debut) { Ok((p, debut)) } else { Err(abime()) }
}

/// L'en-tete d'un fichier, quand il va avec la taille du fichier.
pub(crate) fn en_tete(chemin: &Path) -> Option<Point> {
    let (o, entier) = disque::deux_lignes(chemin, ENTETE_MAX).ok()?;
    let (p, debut) = lire_entete(&o).ok()?;
    (p.octets.checked_add(debut as u64) == Some(entier)).then_some(p)
}

impl Contenu {
    pub(crate) fn lire(o: &[u8]) -> Result<Self, Refus> {
        let (point, debut) = lire_entete(o)?;
        let c = &o[debut..];
        if c.len() as u64 != point.octets || Empreinte::de(c) != point.contenu {
            return Err(abime());
        }
        // Rien ne se perd en silence : ce qu'on a compris doit redonner tout ce qu'on a lu.
        let brut: Value = serde_json::from_slice(c).map_err(|_| abime())?;
        let d: Dedans = serde_json::from_value(brut.clone()).map_err(|_| inconnu())?;
        if serde_json::to_value(&d).ok() != Some(brut) {
            return Err(inconnu());
        }
        if d.etat.protocole != PROTOCOLE {
            return Err(Refus::nouveau("protocole", "Cette sauvegarde vient d'une autre version de HNH Online."));
        }
        let k = Campagne::de(&d.etat)?;
        let vrai = k.id == Some(point.campagne)
            && k.nom == point.nom
            && vus(&k) == point.membres
            && k.commun.missions.len() as u64 == point.missions
            && (d.etat.epoque, d.etat.seq) == (point.epoque, point.seq)
            && k.lignee(d.etat.seq).is_some_and(|(fil, l)| fil == point.fil && l == point.lignee);
        if !vrai {
            return Err(Refus::nouveau("point.faux", "Ce point de reprise ne dit pas la vérité sur ce qu'il contient."));
        }
        Ok(Self { point, etat: d.etat, exigences: d.exigences })
    }
}
