// SPDX-License-Identifier: GPL-3.0-or-later
//! Le coffre : les campagnes sur le disque, dans un dossier a nous seuls. Les sauvegardes solo n'y sont jamais, et il n'en sort jamais.
//!   <racine>\HNH-CAMPAGNES.txt              notre marque ; sans elle, ou avec autre chose a cote, rien ne s'ecrit
//!   <racine>\<campagne>\<empreinte>.point   un point de reprise, jamais modifie
//!   <racine>\<campagne>\<empreinte>.a-part  une copie qui change les roles sans que personne ici en sache rien,
//!       ou la suite d'un autre quand la main n'etait pas passee : jamais la suite sans le oui du joueur
//!   <racine>\<campagne>\ici.json            ce que ce PC sait en plus : la branche jouee, qui a quelle copie
//! Le launcher et le jeu peuvent etre ouverts ensemble : chaque ecriture prend un verrou court (`verrou`), et une campagne en jeu n'est changee
//! que par le jeu (`partie`). A appeler hors du fil de l'image.
//!
//! Ce qu'on croit d'une copie : l'expediteur est prouve par la liaison, son contenu ne l'est pas. Les membres et les roles ne suivent donc que ce que
//! l'expediteur a le droit de changer d'apres NOTRE dernier point sur. L'argent, les missions et les reglages d'un membre qui heberge sont crus.
use crate::disque;
use crate::etat::{Campagne, Compte, MODULE};
use crate::module::{MEMBRES, ModuleCampagne, REGLAGES};
use crate::point::{self, Contenu, Dire, NUMERO_RECU_MAX, POINT_MAX, Point};
use hnh_contrat::{Contexte, Empreinte, Exigences, Fait, Id, Instantane, JoueurId, Module, PROTOCOLE, Participant, Refus, ResumeCampagne, Role};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const MARQUE: &str = "HNH-CAMPAGNES.txt";
const MARQUE_DIT: &str = "HNH Online - campagnes communes - format 1\r\nCe dossier est tenu par HNH : n'y range rien et n'y change rien.\r\n";
const ICI: &str = "ici.json";
const VERROU: &str = "verrou";
const PARTIE: &str = "partie";
const POINT: &str = ".point";
const A_PART: &str = ".a-part";
/// Ce qu'un ami peut nous faire garder d'une campagne.
#[cfg(not(test))]
const CAMPAGNE_MAX: u64 = 1024 * 1024 * 1024;
#[cfg(test)]
const CAMPAGNE_MAX: u64 = 100 * 1024;
/// Les copies gardees a part ont leur place a elles : elles n'en prennent jamais aux autres.
const A_PART_MAX: u64 = CAMPAGNE_MAX / 4;
const BRANCHES_MAX: usize = 16;
/// L'avance d'une copie sur nous, au plus : un million de points, quatre milliards de faits, 65 000 changements d'hote (32 bits chacun). Au-dela, elle
/// ment : la croire nous menerait au bout des compteurs.
const AVANCE: (u64, u64, u64) = (1 << 20, 1 << 32, 1 << 48);
/// Plus grosse, une copie ne nous laisserait plus la place d'ecrire la suite.
const COPIE_MAX: u64 = POINT_MAX - 1024 * 1024;
/// Ce que le menage garde toujours au bout de chaque branche.
const DERNIERS: usize = 10;
/// Les points gardes par campagne : ecrits ici, recus d'un ami, gardes a part. Trois comptes : les copies d'un autre ne chassent jamais les notres.
#[cfg(not(test))]
const POINTS_MAX: [usize; 3] = [100, 50, 50];
#[cfg(test)]
const POINTS_MAX: [usize; 3] = [20, 10, 10];
/// Ce que le jeu fait ecrire, au plus : un point toutes les 30 s ; un objectif reussi ou une recompense n'attend pas, mais deux sont a 2 s d'ecart.
const REPIT: u64 = 30;
const REPIT_GAGNE: u64 = 2;
/// Le motif du dernier point d'une partie. Il n'attend jamais : il n'aurait pas de suivant.
pub const FIN: &str = "Fin de partie";

/// Ce que ce PC sait de plus. Perdu, il se refait : on redemande, rien d'autre.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ici {
    /// Le dernier point de la branche jouee ici.
    courante: Option<Point>,
    /// Celui dont la premiere copie est attendue.
    de: Option<JoueurId>,
    /// Le dernier point que chaque ami a, a coup sur.
    copies: BTreeMap<JoueurId, Empreinte>,
    /// Les bouts de branches que le joueur a laisses de cote en choisissant.
    ecartees: BTreeSet<Empreinte>,
    /// Les points venus d'un autre PC.
    #[serde(default)]
    recus: BTreeSet<Empreinte>,
    /// L'hote d'ici a passe la main. Des que ce PC ecrit de nouveau, ou que le joueur choisit sa suite, c'est fini.
    #[serde(default)]
    confie: bool,
    /// Les copies gardees a part pour cette seule raison : la main n'etait pas passee.
    #[serde(default)]
    attente: BTreeSet<Empreinte>,
}

/// La copie de la campagne chez un ami qui peut l'heberger.
#[derive(Clone, Debug, PartialEq)]
pub struct Copie {
    pub joueur: JoueurId,
    pub nom: String,
    /// Le dernier point qu'il a dit avoir recu.
    pub point: Option<Point>,
    pub a_jour: bool,
}

/// Une suite de la campagne. Plusieurs : deux groupes ont joue sans se voir.
#[derive(Clone, Debug, PartialEq)]
pub struct Branche {
    /// Son dernier point : qui (`par`), quand (`secs`), quoi (`motif`).
    pub pointe: Point,
    /// Celle qu'on joue ici.
    pub courante: bool,
    /// Le joueur a deja choisi l'autre : ne plus demander.
    pub ecartee: bool,
    /// Le dernier point commun avec celle qu'on joue ici.
    pub commun: Option<Point>,
    /// Ce qui la separe de celle qu'on joue ici ; rien pour celle-ci, ou si un des deux points est abime.
    pub ecart: Option<Ecart>,
    /// Gardee a part, et pourquoi (« X devient propriétaire »). Elle ne devient la suite que si le joueur la choisit.
    pub a_part: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ecart {
    /// Reussies dans cette branche seulement ; puis dans celle qu'on joue ici seulement.
    pub missions_en_plus: Vec<String>,
    pub missions_en_moins: Vec<String>,
    /// Les objets uniques, de meme.
    pub objets_en_plus: Vec<String>,
    pub objets_en_moins: Vec<String>,
    /// L'argent de tous (caisse et joueurs), dans cette branche ; puis dans celle qu'on joue ici.
    pub argent: u64,
    pub argent_ici: u64,
}

/// Ce qu'il faut pour heberger ce soir.
#[derive(Clone, Debug, PartialEq)]
pub struct Reprise {
    /// La copie faite toute seule au debut de la partie.
    pub point: Point,
    /// A donner au registre.
    pub etat: Instantane,
    /// Les mods de la campagne qui manquent ce soir : leurs objets et leur etat attendent a part.
    pub manquent: Vec<String>,
}

pub struct Coffre {
    racine: PathBuf,
    moi: JoueurId,
    /// Les campagnes en jeu ici : leur fichier `partie` reste verrouille tant que ce coffre vit.
    parties: Mutex<BTreeMap<Id, File>>,
    rythmes: Mutex<BTreeMap<Id, Rythme>>,
}

/// Quand le jeu a fait ecrire cette campagne, et ce qui attend son tour.
#[derive(Default)]
struct Rythme {
    /// Celui qu'on redit a qui demande trop tot.
    dernier: Option<Point>,
    /// La seconde du dernier essai d'ecrire ; puis du dernier qui n'attendait pas.
    essais: [Option<u64>; 2],
    attente: Option<Attente>,
}

struct Attente {
    motif: String,
    etat: Instantane,
    exigences: Exigences,
    secs: u64,
}

impl Rythme {
    /// Trop tot : ce point attendra, et voici le dernier. Rien : qu'il s'ecrive, il comprend tout ce qui attendait.
    fn attendre(&mut self, motif: &str, etat: &Instantane, exigences: &Exigences, secs: u64) -> Option<Point> {
        let patient = patient(motif);
        if motif != FIN && let Some(p) = self.dernier.clone().filter(|_| !self.venu(patient, secs)) {
            // Un objectif qui attend ne devient pas un simple reglage.
            let presse = self.attente.take().filter(|a| patient && !self::patient(&a.motif)).map(|a| a.motif);
            self.attente = Some(Attente { motif: presse.unwrap_or_else(|| motif.to_owned()), etat: etat.clone(), exigences: exigences.clone(), secs });
            return Some(p);
        }
        self.attente = None;
        self.essais = [Some(secs), if patient { self.essais[1] } else { Some(secs) }];
        None
    }

    /// Une horloge reculee ne fait attendre personne.
    fn venu(&self, patient: bool, secs: u64) -> bool {
        let (avant, repit) = if patient { (self.essais[0], REPIT) } else { (self.essais[1], REPIT_GAGNE) };
        avant.and_then(|a| secs.checked_sub(a)).is_none_or(|d| d >= repit)
    }
}

fn patient(motif: &str) -> bool {
    motif == MEMBRES || motif == REGLAGES
}

fn ecriture(_: io::Error) -> Refus {
    Refus::nouveau("coffre.ecriture", "Le disque refuse l'écriture (plein ou protégé). Le point d'avant est intact.")
}

fn lecture(_: io::Error) -> Refus {
    Refus::nouveau("coffre.lecture", "Le dossier des campagnes est illisible.")
}

fn absent() -> Refus {
    Refus::nouveau("point.absent", "Ce point de reprise n'est pas sur ce PC.")
}

fn droit(texte: &str) -> Refus {
    Refus::nouveau("campagne.droit", texte)
}

fn repere() -> Refus {
    Refus::nouveau("campagne.repere", "Le repère de cette campagne est illisible en ce moment. Réessaie ; si ça dure, choisis la suite à continuer.")
}

fn fichier(p: &Empreinte, a_part: bool) -> String {
    format!("{p}{}", if a_part { A_PART } else { POINT })
}

/// Ce fichier, verrouille pour un seul programme ; rien s'il est a un autre apres tant d'essais. Windows le rend tout seul si le programme meurt.
fn tenir(chemin: &Path, essais: u32) -> Result<Option<File>, Refus> {
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(chemin).map_err(ecriture)?;
    for n in 0..=essais {
        match f.try_lock() {
            Ok(()) => return Ok(Some(f)),
            Err(TryLockError::WouldBlock) if n < essais => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => return Err(ecriture(e)),
        }
    }
    Ok(None)
}

fn vrai_dossier(d: &Path) -> bool {
    fs::symlink_metadata(d).is_ok_and(|m| m.is_dir())
}

/// Tout ce qu'une campagne a sur ce disque, en-tetes seulement.
struct Vue {
    dossier: PathBuf,
    ici: Ici,
    /// `ici.json` est la, mais illisible : rien ne le remplace sans le joueur, sinon sa branche et ses copies s'oublient.
    perdu: bool,
    points: BTreeMap<Empreinte, Point>,
    /// Parmi eux, les copies gardees a part ; tous les autres points sont surs.
    a_part: BTreeSet<Empreinte>,
    abimes: Vec<String>,
    /// Ce que prennent les points surs, puis les copies gardees a part.
    octets: [u64; 2],
}

impl Vue {
    fn lire(dossier: PathBuf, id: Id) -> Result<Self, Refus> {
        let ici = match disque::relire(&dossier.join(ICI), POINT_MAX) {
            Ok(o) => serde_json::from_slice::<Ici>(&o).ok(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(Ici::default()),
            Err(_) => None,
        };
        let (perdu, ici) = (ici.is_none(), ici.unwrap_or_default());
        let ici = Ici { courante: ici.courante.map(Point::nomme).filter(|p| p.campagne == id), ..ici };
        let mut v = Self { ici, perdu, points: BTreeMap::new(), a_part: BTreeSet::new(), abimes: Vec::new(), octets: [0; 2], dossier };
        let mut surs = BTreeSet::new();
        for e in fs::read_dir(&v.dossier).map_err(lecture)? {
            let e = e.map_err(lecture)?;
            let nom = e.file_name();
            let nom = nom.to_str().unwrap_or("");
            let Some((nom, a_part)) = nom.strip_suffix(POINT).map(|n| (n, false)).or_else(|| nom.strip_suffix(A_PART).map(|n| (n, true))) else { continue };
            v.octets[usize::from(a_part)] += e.metadata().map_or(0, |m| m.len());
            match point::en_tete(&e.path()).filter(|p| p.id.to_string() == nom && p.campagne == id) {
                Some(p) => {
                    let genre = if a_part { &mut v.a_part } else { &mut surs };
                    genre.insert(p.id);
                    v.points.insert(p.id, p);
                }
                None => v.abimes.push(nom.chars().take(64).collect()),
            }
        }
        // Accepte, puis coupe avant que l'autre fichier s'efface.
        v.a_part.retain(|p| !surs.contains(p));
        v.ici.recus.retain(|p| v.points.contains_key(p));
        v.ici.attente.retain(|p| v.a_part.contains(p));
        Ok(v)
    }

    fn sur(&self, p: &Point) -> bool {
        !self.a_part.contains(&p.id)
    }

    /// Le bout de chaque branche : les points qu'aucun autre ne contient. Une copie gardee a part ne cache jamais un point sur.
    fn bouts(&self) -> Vec<&Point> {
        let couvre = |q: &Point, p: &Point| q.id != p.id && q.contient(p) && (!p.contient(q) || (q.rang, q.id) > (p.rang, p.id)) && (self.sur(q) || !self.sur(p));
        self.points.values().filter(|p| !self.points.values().any(|q| couvre(q, p))).collect()
    }

    /// Le point d'ou on repart ici. Jamais un plus vieux sans le dire, jamais une copie gardee a part.
    fn courant(&self) -> Result<&Point, Refus> {
        if self.perdu {
            return Err(repere());
        }
        let suite = self.bouts().into_iter().filter(|p| self.sur(p) && self.ici.courante.as_ref().is_none_or(|c| p.contient(c)));
        // Une coupure entre un point et son repere (`ici.json`) : le point plus avance compte.
        suite.max_by_key(|p| (p.rang, p.secs, p.id)).ok_or_else(|| match &self.ici.courante {
            Some(c) => Refus::nouveau("point.abime", format!("Le dernier point (« {} ») est abîmé. Celui d'avant est intact : choisis-le pour continuer.", c.motif)),
            None => Refus::nouveau("campagne.vide", "La première copie de cette campagne n'est pas encore arrivée."),
        })
    }

    /// Ce qu'on sait des membres et de leurs droits, meme si le dernier point est abime ou le repere perdu. Toujours un point sur.
    fn connu(&self) -> Option<&Point> {
        let dernier = || self.points.values().filter(|p| self.sur(p)).max_by_key(|p| (p.rang, p.secs, p.id));
        self.courant().ok().or(self.ici.courante.as_ref()).or_else(dernier)
    }

    /// Ce que `neuf` change aux membres et aux roles sans que quelqu'un de ce role-la en ait le droit, d'apres ce qu'on sait ici.
    fn abus(&self, neuf: &Campagne, role: impl Fn(&Campagne) -> Role) -> Vec<String> {
        let Some(p) = self.connu() else { return Vec::new() };
        let su = self.contenu(p.id).ok().and_then(|c| Campagne::de(&c.etat).ok()).unwrap_or_else(|| Campagne::selon(p));
        su.abus(neuf, role(&su))
    }

    /// Le fichier entier et ce qu'il dit, verifies a chaque lecture.
    fn relire(&self, p: Empreinte) -> Result<(Vec<u8>, Contenu), Refus> {
        let connu = self.points.get(&p).ok_or_else(absent)?;
        let o = disque::lire(&self.dossier.join(fichier(&p, !self.sur(connu))), POINT_MAX).map_err(lecture)?;
        let c = Contenu::lire(&o)?;
        if c.point == *connu { Ok((o, c)) } else { Err(point::abime()) }
    }

    fn contenu(&self, p: Empreinte) -> Result<Contenu, Refus> {
        self.relire(p).map(|(_, c)| c)
    }

    /// Un point neuf, qui devient le point courant ; `a_part`, il attend que le joueur le choisisse.
    fn ecrire(&mut self, etat: &Instantane, exigences: &Exigences, d: &Dire, a_part: bool) -> Result<Point, Refus> {
        let (p, o) = point::emballer(etat, exigences, self.points.values().filter(|p| a_part || self.sur(p)), d)?;
        self.poser(&p, &o, a_part)?;
        self.ici.confie = false;
        if !a_part {
            self.ici.courante = Some(p.clone());
        }
        self.noter()?;
        // Il est enregistre ; un vieux point qui resiste s'en ira une autre fois.
        let _ = self.plafonner();
        Ok(p)
    }

    /// Le fichier entier, relu sur le disque avant de compter.
    fn poser(&mut self, p: &Point, octets: &[u8], a_part: bool) -> Result<(), Refus> {
        let chemin = self.dossier.join(fichier(&p.id, a_part));
        disque::poser(&self.dossier, &fichier(&p.id, a_part), octets).map_err(ecriture)?;
        if !disque::pareil(&chemin, octets) {
            let _ = fs::remove_file(chemin);
            return Err(Refus::nouveau("coffre.ecriture", "Le disque n'a pas gardé ce point : il n'est pas enregistré. Celui d'avant est intact."));
        }
        if a_part {
            self.a_part.insert(p.id);
        } else if self.a_part.remove(&p.id) {
            let _ = fs::remove_file(self.dossier.join(fichier(&p.id, true)));
        }
        self.points.insert(p.id, p.clone());
        Ok(())
    }

    /// Un ami a ce point, a coup sur. Une vieille nouvelle qui arrive tard n'efface pas une plus recente.
    fn retenir_copie(&mut self, qui: JoueurId, p: &Point) {
        let mieux = self.ici.copies.get(&qui).and_then(|c| self.points.get(c)).is_some_and(|c| c.id != p.id && c.contient(p));
        if !mieux {
            self.ici.copies.insert(qui, p.id);
        }
    }

    fn noter(&self) -> Result<(), Refus> {
        if self.perdu {
            return Err(repere());
        }
        let o = serde_json::to_vec(&self.ici).expect("un repere s'ecrit toujours");
        disque::poser(&self.dossier, ICI, &o).map_err(ecriture)
    }

    /// Ecrit ici, recu d'un ami, garde a part.
    fn genre(&self, p: &Point) -> usize {
        if self.sur(p) { usize::from(self.ici.recus.contains(&p.id)) } else { 2 }
    }

    /// Ce qui ne s'efface jamais : le dernier point, le bout de chaque branche, le point ou deux branches se separent, la copie de chaque ami, et ce que
    /// le joueur d'ici a restaure ou choisi lui-meme.
    fn fixes(&self) -> BTreeSet<Empreinte> {
        let mut garde: BTreeSet<Empreinte> = self.ici.copies.values().copied().collect();
        garde.extend(self.courant().ok().map(|p| p.id));
        garde.extend(self.points.values().filter(|p| p.restaure.is_some() && self.genre(p) == 0).map(|p| p.id));
        let bouts = self.bouts();
        for b in &bouts {
            garde.insert(b.id);
            let commun = |a: &&Point| self.points.values().filter(|p| a.contient(p) && b.contient(p)).max_by_key(|p| (p.rang, p.id)).map(|p| p.id);
            garde.extend(bouts.iter().filter(|a| a.id != b.id).filter_map(commun));
        }
        garde
    }

    /// Ce que le menage garde en plus : les dix derniers de chaque branche, le premier de chaque partie, le dernier de chaque jour, chaque mission reussie.
    fn utiles(&self) -> BTreeSet<Empreinte> {
        let mut garde = BTreeSet::new();
        for b in self.bouts() {
            let mut suite: Vec<&Point> = self.points.values().filter(|p| b.contient(p)).collect();
            suite.sort_by_key(|p| Reverse((p.rang, p.id)));
            garde.extend(suite.iter().take(DERNIERS).map(|p| p.id));
        }
        let (mut premiers, mut derniers) = (BTreeMap::new(), BTreeMap::new());
        let mut tous: Vec<&Point> = self.points.values().collect();
        tous.sort_by_key(|p| (p.rang, p.id));
        for p in tous {
            // Une copie gardee a part n'est jamais « la premiere » ou « la derniere » a la place d'un point sur.
            premiers.entry((self.sur(p), p.fil)).or_insert(p.id);
            derniers.insert((self.sur(p), p.fil, p.secs / 86_400), p.id);
            if p.jalon {
                garde.insert(p.id);
            }
        }
        garde.extend(premiers.into_values().chain(derniers.into_values()));
        garde
    }

    fn oter(&mut self, p: Empreinte) -> Result<(), Refus> {
        fs::remove_file(self.dossier.join(fichier(&p, self.a_part.contains(&p)))).map_err(ecriture)?;
        self.points.remove(&p);
        self.a_part.remove(&p);
        self.ici.recus.remove(&p);
        Ok(())
    }

    /// Le menage. Reste ce qui est fixe ou utile. Un point abime ou inconnu : rien ne s'efface. Rend ce qui est ote.
    fn ranger(&mut self) -> Result<Vec<Empreinte>, Refus> {
        self.courant()?;
        if !self.abimes.is_empty() {
            return Ok(Vec::new());
        }
        let (fixes, utiles) = (self.fixes(), self.utiles());
        let otes: Vec<_> = self.points.keys().filter(|p| !fixes.contains(p) && !utiles.contains(p)).copied().collect();
        for p in &otes {
            self.oter(*p)?;
        }
        Ok(otes)
    }

    /// Jamais plus de `POINTS_MAX` points : les plus vieux s'en vont, d'abord ceux que le menage oterait, jamais ce qui est fixe.
    fn plafonner(&mut self) -> Result<(), Refus> {
        for (genre, max) in POINTS_MAX.into_iter().enumerate() {
            let trop = self.points.values().filter(|p| self.genre(p) == genre).count().saturating_sub(max);
            if trop == 0 {
                continue;
            }
            let (fixes, utiles) = (self.fixes(), self.utiles());
            let mut l: Vec<_> = self.points.values().filter(|p| self.genre(p) == genre && !fixes.contains(&p.id)).collect();
            l.sort_by_key(|p| (utiles.contains(&p.id), p.rang, p.secs, p.id));
            for p in l.into_iter().take(trop).map(|p| p.id).collect::<Vec<_>>() {
                self.oter(p)?;
            }
        }
        Ok(())
    }
}

impl Coffre {
    /// Un dossier neuf ou vide devient le notre ; un dossier qui contient deja autre chose, jamais.
    pub fn ouvrir(racine: &Path, moi: JoueurId) -> Result<Self, Refus> {
        if fs::symlink_metadata(racine).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            fs::create_dir(racine).map_err(ecriture)?;
        }
        if !vrai_dossier(racine) {
            return Err(Refus::nouveau("coffre.marque", "Le dossier des campagnes n'est pas un vrai dossier."));
        }
        // Vide, ou avec le reste d'une premiere ouverture coupee.
        let reste = format!("{MARQUE}{}", disque::A_COTE);
        let vide = fs::read_dir(racine).map_err(lecture)?.all(|e| e.is_ok_and(|e| e.file_name().to_str() == Some(reste.as_str())));
        if vide {
            disque::poser(racine, MARQUE, MARQUE_DIT.as_bytes()).map_err(ecriture)?;
        }
        let c = Self { racine: racine.to_owned(), moi, parties: Mutex::default(), rythmes: Mutex::default() };
        c.marque()?;
        Ok(c)
    }

    fn marque(&self) -> Result<(), Refus> {
        match disque::lire(&self.racine.join(MARQUE), 4096) {
            Ok(o) if o == MARQUE_DIT.as_bytes() => Ok(()),
            _ => Err(Refus::nouveau("coffre.marque", "Ce dossier n'est pas celui des campagnes de HNH : rien n'y est écrit.")),
        }
    }

    /// Avant chaque ecriture : notre marque, et rien d'autre que nos campagnes a cote.
    fn permis(&self) -> Result<(), Refus> {
        self.marque()?;
        for e in fs::read_dir(&self.racine).map_err(lecture)? {
            let e = e.map_err(lecture)?;
            let (nom, dossier) = (e.file_name(), e.file_type().is_ok_and(|t| t.is_dir()));
            let nom = nom.to_str().unwrap_or("");
            if !(nom == MARQUE || dossier && nom.parse::<Id>().is_ok()) {
                return Err(Refus::nouveau("coffre.melange", "Le dossier des campagnes contient autre chose : rien n'y est écrit tant que c'est là."));
            }
        }
        Ok(())
    }

    fn dossier(&self, id: Id) -> Result<PathBuf, Refus> {
        let d = self.racine.join(id.to_string());
        if vrai_dossier(&d) { Ok(d) } else { Err(Refus::nouveau("campagne.absente", "Cette campagne n'est pas sur ce PC.")) }
    }

    fn vue(&self, id: Id) -> Result<Vue, Refus> {
        Vue::lire(self.dossier(id)?, id)
    }

    /// Un seul programme ecrit a la fois. Windows rend le verrou tout seul si le programme meurt.
    fn verrou(&self, id: Id) -> Result<File, Refus> {
        self.permis()?;
        let d = self.dossier(id)?;
        let occupe = || Refus::nouveau("coffre.occupe", "Un autre programme de HNH écrit dans cette campagne. Réessaie dans un instant.");
        let f = tenir(&d.join(VERROU), 300)?.ok_or_else(occupe)?;
        disque::balayer(&d);
        Ok(f)
    }

    fn parties(&self) -> MutexGuard<'_, BTreeMap<Id, File>> {
        self.parties.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rythmes(&self) -> MutexGuard<'_, BTreeMap<Id, Rythme>> {
        self.rythmes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Une campagne en jeu n'est changee que par le jeu. Rien : elle est deja en jeu dans ce coffre. Sinon son fichier `partie`, a garder tant que ca dure.
    /// Toujours pris avant `verrou` : la fin d'une partie peut encore ecrire pendant qu'une autre attend sa place.
    fn prendre(&self, id: Id, essais: u32) -> Result<Option<File>, Refus> {
        if self.parties().contains_key(&id) {
            return Ok(None);
        }
        self.permis()?;
        let en_cours = || Refus::nouveau("campagne.en_cours", "Cette campagne est en train d'être jouée sur ce PC : fais-le dans le jeu, ou attends la fin de la partie.");
        tenir(&self.dossier(id)?.join(PARTIE), essais)?.map(Some).ok_or_else(en_cours)
    }

    /// Elle est en jeu ici, jusqu'a ce que ce coffre soit rendu.
    fn garder(&self, id: Id, partie: Option<File>) {
        if let Some(f) = partie {
            self.parties().insert(id, f);
        }
    }

    /// Une campagne neuve, dont ce joueur est le proprietaire.
    pub fn creer(&self, nom: &str, mon_nom: &str, exigences: &Exigences, secs: u64) -> Result<Point, Refus> {
        self.permis()?;
        let id = Id::tire();
        let mut etat = Instantane { protocole: PROTOCOLE, epoque: 0, seq: 0, modules: BTreeMap::new(), vus: Vec::new() };
        Campagne::nouvelle(id, nom, self.moi, mon_nom)?.poser(&mut etat);
        let d = self.racine.join(id.to_string());
        fs::create_dir(&d).map_err(ecriture)?;
        let fait = self.verrou(id).and_then(|_verrou| {
            self.vue(id)?.ecrire(&etat, exigences, &Dire { motif: "Nouvelle campagne", par: self.moi, secs, restaure: None }, false)
        });
        if fait.is_err() {
            // Seulement s'il est reste vide.
            let _ = fs::remove_file(d.join(VERROU));
            let _ = fs::remove_dir(&d);
        }
        fait
    }

    /// Le joueur de ce PC a accepte une invitation : la premiere copie viendra de `de` (l'hote), de personne d'autre.
    pub fn attendre(&self, id: Id, de: JoueurId) -> Result<(), Refus> {
        self.permis()?;
        let d = self.racine.join(id.to_string());
        if !vrai_dossier(&d) {
            fs::create_dir(&d).map_err(ecriture)?;
        }
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        if v.connu().is_none() {
            v.perdu = false;
            v.ici.de = Some(de);
            v.noter()?;
        }
        Ok(())
    }

    fn campagnes(&self) -> Result<Vec<Id>, Refus> {
        self.marque()?;
        Ok(fs::read_dir(&self.racine).map_err(lecture)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| e.file_name().to_str()?.parse().ok()).collect())
    }

    /// Les campagnes a reprendre, la plus recente d'abord.
    pub fn lister(&self) -> Result<Vec<ResumeCampagne>, Refus> {
        let mut l: Vec<_> = self.campagnes()?.into_iter().filter_map(|id| self.courant(id).ok()).map(|p| p.resume()).collect();
        l.sort_by_key(|r| Reverse(r.enregistree));
        Ok(l)
    }

    /// Les campagnes qui ne se reprennent pas telles quelles, et pourquoi : jamais une disparition muette.
    pub fn a_reparer(&self) -> Result<Vec<(Id, Refus)>, Refus> {
        let souci = |id| match self.vue(id) {
            // Rien encore : la premiere copie est attendue.
            Ok(v) if v.points.is_empty() && v.abimes.is_empty() && v.ici.courante.is_none() && !v.perdu => None,
            Ok(v) => v.courant().err(),
            Err(r) => Some(r),
        };
        Ok(self.campagnes()?.into_iter().filter_map(|id| souci(id).map(|r| (id, r))).collect())
    }

    /// Le dernier point de la branche jouee ici.
    pub fn courant(&self, id: Id) -> Result<Point, Refus> {
        self.vue(id)?.courant().cloned()
    }

    /// Tous les points intacts, le plus avance d'abord.
    pub fn points(&self, id: Id) -> Result<Vec<Point>, Refus> {
        let mut l: Vec<_> = self.vue(id)?.points.into_values().collect();
        l.sort_by_key(|p| Reverse((p.rang, p.secs, p.id)));
        Ok(l)
    }

    /// Parmi eux, ceux qui sont gardes a part : restaurer l'un d'eux rend sa progression, jamais ses roles.
    pub fn a_part(&self, id: Id) -> Result<BTreeSet<Empreinte>, Refus> {
        Ok(self.vue(id)?.a_part)
    }

    /// Un point en entier, verifie. Ne change rien.
    pub fn lire(&self, id: Id, point: Empreinte) -> Result<Contenu, Refus> {
        self.vue(id)?.contenu(point)
    }

    /// Avant d'heberger : une copie se fait toute seule (« Début de partie »), puis voici l'etat a donner au registre.
    /// Un mod de la campagne manque dans `exigences` : refus, sauf si le joueur accepte de jouer sans (`sans_les_absents`) ; rien n'est perdu.
    /// Tant que ce coffre vit, aucun autre programme de ce PC ne change plus cette campagne.
    pub fn reprendre(&self, id: Id, exigences: &Exigences, sans_les_absents: bool, secs: u64) -> Result<Reprise, Refus> {
        self.vider(id);
        let partie = self.prendre(id, 300)?;
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let p = v.courant()?.id;
        let (mut etat, mut c) = self.heberger(&v, p)?;
        let mods = exigences.mods.iter().map(|m| format!("mod:{}", m.id)).collect();
        let manquent: Vec<String> = c.accorder_mods(&mut etat.modules, mods).into_iter().collect();
        if !manquent.is_empty() && !sans_les_absents {
            let texte = format!("Cette campagne utilise {}, absent de ce profil. Remets-le, ou accepte de jouer sans : ses objets attendront.", manquent.join(", "));
            return Err(Refus::nouveau("campagne.mods", texte));
        }
        c.poser(&mut etat);
        let point = v.ecrire(&etat, exigences, &Dire { motif: "Début de partie", par: self.moi, secs, restaure: None }, false)?;
        self.garder(id, partie);
        self.rythmes().insert(id, Rythme { dernier: Some(point.clone()), essais: [Some(secs), None], attente: None });
        Ok(Reprise { point, etat, manquent })
    }

    /// L'etat de ce point, quand ce PC en prend la suite.
    fn heberger(&self, v: &Vue, p: Empreinte) -> Result<(Instantane, Campagne), Refus> {
        let etat = v.contenu(p)?.etat;
        let mut c = Campagne::de(&etat)?;
        if !c.droits(&self.moi).heberger {
            return Err(droit("Tu ne peux pas héberger cette campagne."));
        }
        c.passer_a(Id::tire(), self.moi, etat.seq);
        Ok((etat, c))
    }

    /// Chez l'hote : un point neuf. Rien de neuf depuis le dernier, ou trop tot apres lui (`REPIT`) : le dernier, et ce qui est neuf attend son tour, fondu
    /// dans le point suivant. `battre` l'ecrit des que son tour vient ; `FIN` n'attend pas.
    /// Quand ce PC a pris la suite d'un autre hote, rien ne prouve ce que l'etat dit des membres : il ne vaut que ce qu'un simple membre peut changer.
    /// S'il en dit plus, tout s'enregistre quand meme, mais a part : `branches` dit pourquoi, et le joueur choisit.
    pub fn enregistrer(&self, id: Id, motif: &str, etat: &Instantane, exigences: &Exigences, secs: u64) -> Result<Point, Refus> {
        let c = Campagne::de(etat)?;
        if c.id != Some(id) {
            return Err(Refus::nouveau("campagne.autre", "Cet état n'est pas celui de cette campagne."));
        }
        if !c.droits(&self.moi).heberger || c.hotes.as_ref().is_none_or(|h| h.par != self.moi) {
            return Err(droit("Ce PC n'héberge pas cette campagne."));
        }
        if let Ok(partie) = self.prendre(id, 0) {
            self.garder(id, partie);
        }
        if let Some(dernier) = self.rythmes().entry(id).or_default().attendre(motif, etat, exigences, secs) {
            return Ok(dernier);
        }
        let p = self.ecrire(id, &c, etat, exigences, &Dire { motif, par: self.moi, secs, restaure: None })?;
        self.rythmes().entry(id).or_default().dernier = Some(p.clone());
        Ok(p)
    }

    /// Chez l'hote, plusieurs fois par seconde : ce qui attendait s'ecrit des que son tour vient. Rend ce point. Rien n'attend : le disque dort.
    pub fn battre(&self, secs: u64) -> Result<Option<Point>, Refus> {
        let venu = self.rythmes().iter_mut().find_map(|(id, r)| {
            let patient = patient(&r.attente.as_ref()?.motif);
            if r.venu(patient, secs) { r.attente.take().map(|a| (*id, a)) } else { None }
        });
        venu.map(|(id, a)| self.enregistrer(id, &a.motif, &a.etat, &a.exigences, secs)).transpose()
    }

    /// Ce qui attendait encore s'ecrit sans attendre son tour, si le disque veut bien.
    fn vider(&self, id: Id) {
        let Some(a) = self.rythmes().get_mut(&id).and_then(|r| r.attente.take()) else { return };
        let d = Dire { motif: &a.motif, par: self.moi, secs: a.secs, restaure: None };
        let _ = Campagne::de(&a.etat).and_then(|c| self.ecrire(id, &c, &a.etat, &a.exigences, &d));
    }

    /// La suite de la campagne `c`, dont `etat` est l'etat entier.
    fn ecrire(&self, id: Id, c: &Campagne, etat: &Instantane, exigences: &Exigences, d: &Dire) -> Result<Point, Refus> {
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let Some((fil, lignee)) = c.lignee(etat.seq) else { return Err(droit("Ce PC n'héberge pas cette campagne.")) };
        let dernier = v.points.values().filter(|p| p.fil == fil && v.sur(p)).max_by_key(|p| p.seq).cloned();
        if v.perdu && dernier.is_some() {
            // En pleine partie, la suite est celle qu'on joue : le repere se refait.
            (v.perdu, v.ici.courante) = (false, dernier.clone());
        }
        if let Ok(p) = v.courant()
            && p.lignee.get(&fil).is_some_and(|s| *s >= etat.seq)
        {
            let pareil = lignee.get(&p.fil).is_some_and(|s| *s >= p.seq);
            return if pareil { Ok(p.clone()) } else { Err(Refus::nouveau("campagne.vieux", "Cet état est plus vieux que le dernier point : il n'est pas enregistré.")) };
        }
        let a_part = dernier.is_none() && !v.abus(c, |_| Role::Membre).is_empty();
        if a_part && let Some(p) = v.points.values().find(|p| p.fil == fil && p.seq >= etat.seq) {
            return Ok(p.clone());
        }
        v.ecrire(etat, exigences, d, a_part)
    }

    /// Reprend la progression d'un vieux point dans un point neuf. N'efface rien. Les membres et leurs droits restent ceux d'aujourd'hui.
    pub fn restaurer(&self, id: Id, point: Empreinte, par: JoueurId, secs: u64) -> Result<Point, Refus> {
        let _partie = self.prendre(id, 0)?;
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let actuel = v.connu().cloned().ok_or_else(absent)?;
        if !actuel.droits(&par).restaurer || !actuel.droits(&self.moi).heberger {
            return Err(droit("Seul un gérant de la campagne peut restaurer un ancien point."));
        }
        // Le joueur dit d'ou repartir : un repere illisible se refait.
        v.perdu = false;
        let vieux = v.contenu(point)?;
        let motif = format!("Restauré : {}", vieux.point.motif);
        self.sous_nos_droits(&mut v, vieux, &actuel, actuel.lignee.clone(), &Dire { motif: &motif, par, secs, restaure: Some(point) })
    }

    /// La progression de `vieux`, les membres et les droits d'aujourd'hui, dans un point neuf qui comprend `avant`.
    fn sous_nos_droits(&self, v: &mut Vue, vieux: Contenu, actuel: &Point, avant: BTreeMap<Id, u64>, d: &Dire) -> Result<Point, Refus> {
        let mut c = Campagne::de(&vieux.etat)?.sous_les_droits_de(actuel);
        c.suivre(Id::tire(), self.moi, avant);
        let mut etat = vieux.etat;
        // Le numero de fait monte toujours : ce point est la suite du dernier, et un ancien hote ne se fait plus entendre.
        etat.epoque = etat.epoque.max(actuel.epoque);
        etat.seq = etat.seq.max(actuel.seq).saturating_add(1);
        c.poser(&mut etat);
        v.ecrire(&etat, &vieux.exigences, d, false)
    }

    /// Hors du jeu, depuis le launcher : ce joueur change un role, un nom, un membre… `quoi` est une demande du module « campagne ».
    pub fn modifier(&self, id: Id, quoi: &Value, secs: u64) -> Result<Point, Refus> {
        let _partie = self.prendre(id, 0)?;
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let p = v.courant()?.clone();
        let exigences = v.contenu(p.id)?.exigences;
        let (mut etat, c) = self.heberger(&v, p.id)?;
        let moi = Participant { id: self.moi, place: 0, nom: c.nom_de(&Compte::Joueur(self.moi)), role: c.role(&self.moi), present: true };
        let mut m = ModuleCampagne::avec(self.moi, c);
        let mut motif = "Campagne modifiée".to_owned();
        let faits = m.juger(&Contexte { maintenant_ms: 0, participants: std::slice::from_ref(&moi), hote: moi.id }, &moi, quoi)?;
        if faits.is_empty() {
            return Ok(p);
        }
        for quoi in faits {
            etat.seq += 1;
            let f = Fait { epoque: etat.epoque, seq: etat.seq, ms: 0, par: Some(self.moi), cause: None, module: MODULE.to_owned(), quoi };
            m.appliquer(&f)?;
            motif = f.enregistrer().map_or(motif, str::to_owned);
        }
        m.campagne().poser(&mut etat);
        v.ecrire(&etat, &exigences, &Dire { motif: &motif, par: self.moi, secs, restaure: None }, false)
    }

    /// Les octets a envoyer a un membre (`copies` dit a qui). Jamais un point abime.
    pub fn copie(&self, id: Id, point: Empreinte) -> Result<Vec<u8>, Refus> {
        self.vue(id)?.relire(point).map(|(o, _)| o)
    }

    /// Des octets venus d'un autre PC. Une suite de ce qu'on a devient le point courant ; une autre suite reste a cote, et c'est au joueur de choisir.
    /// Ce que `de` n'a pas le droit de changer d'apres ce qu'on sait ici (un role, un proprietaire) ne s'apprend pas ainsi : la copie est gardee, mais a part.
    /// La suite de ce que ce PC a ecrit lui-meme, comme hote, attend aussi a part, sauf s'il a passe la main (`confier`).
    /// Rendu : le point recu, a confirmer a l'expediteur (`confirmer_copie` chez lui). `branches` dit s'il attend le oui du joueur.
    pub fn recevoir_copie(&self, octets: &[u8], de: JoueurId) -> Result<Point, Refus> {
        let taille = octets.len() as u64;
        if taille > COPIE_MAX {
            return Err(point::trop_gros());
        }
        let id = point::lire_entete(octets)?.0.campagne;
        // Un ami vient de prendre la suite : ce que ce PC savait deja compte, sinon un role change juste avant semblerait venir de lui.
        self.vider(id);
        // Recue pendant la partie d'un ami : ici aussi, la campagne est en jeu.
        let partie = self.prendre(id, 0).ok();
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        if v.perdu {
            return Err(repere());
        }
        let avant = v.connu().cloned();
        if !avant.as_ref().map_or(v.ici.de == Some(de), |p| p.droits(&de).heberger) {
            return Err(Refus::nouveau("copie.expediteur", "Cette copie ne vient pas d'un membre de la campagne."));
        }
        let recu = Contenu::lire(octets)?;
        let p = recu.point;
        let loin = |a: &Point| p.rang > a.rang.saturating_add(AVANCE.0) || p.seq > a.seq.saturating_add(AVANCE.1) || p.epoque > a.epoque.saturating_add(AVANCE.2);
        if p.seq.max(p.epoque).max(p.rang) >= NUMERO_RECU_MAX || avant.as_ref().is_some_and(loin) {
            return Err(Refus::nouveau("point.numeros", "Cette copie porte des numéros invraisemblables : elle n'est pas gardée."));
        }
        if !p.droits(&self.moi).heberger {
            return Err(Refus::nouveau("copie.membre", "Dans cette copie, tu n'es pas membre de la campagne."));
        }
        if !p.droits(&p.par).heberger {
            return Err(Refus::nouveau("point.faux", "Ce point de reprise ne dit pas la vérité sur ce qu'il contient."));
        }
        // Deja sur ici, meme abime : c'est exactement le meme.
        let sien = v.points.get(&p.id).is_some_and(|p| v.sur(p)) || avant.as_ref().is_some_and(|a| a.id == p.id);
        let croyable = sien || v.abus(&Campagne::de(&recu.etat)?, |su| su.role(&de)).is_empty();
        let a_nous = |a: &Point| a.par == self.moi && !v.ici.recus.contains(&a.id) && p.contient(a);
        let attend = croyable && !sien && !v.ici.confie && avant.as_ref().is_some_and(a_nous);
        let a_part = !croyable || attend;
        let suite = !a_part && avant.as_ref().is_none_or(|a| p.contient(a));
        // Neuf ici, abime ici, ou garde a part jusque-la : le fichier entier se pose.
        if v.relire(p.id).is_err() || !a_part && !v.sur(&p) {
            let (genre, place) = if a_part { (1, A_PART_MAX) } else { (0, CAMPAGNE_MAX) };
            // Le menage promis : sans lui, les amis ne pourraient plus rien envoyer.
            if v.octets[genre] + taille > place && v.ranger().is_ok_and(|otes| !otes.is_empty()) {
                v = self.vue(id)?;
            }
            if v.octets[genre] + taille > place || !suite && v.bouts().into_iter().filter(|b| v.sur(b) != a_part).count() >= BRANCHES_MAX {
                return Err(Refus::nouveau("copie.place", "Cette campagne prend trop de place sur ce PC : cette copie n'est pas gardée."));
            }
            if !v.points.contains_key(&p.id) {
                v.ici.recus.insert(p.id);
            }
            v.poser(&p, octets, a_part)?;
        }
        if croyable {
            v.retenir_copie(de, &p);
        }
        if attend {
            v.ici.attente.insert(p.id);
        }
        v.ici.courante = if suite { Some(p.clone()) } else { avant };
        v.noter()?;
        let _ = v.plafonner();
        self.garder(id, partie.flatten());
        Ok(p)
    }

    /// Un ami dit avoir recu ce point. `qui` est prouve par la liaison, jamais lu dans le message.
    pub fn confirmer_copie(&self, id: Id, point: Empreinte, qui: JoueurId) -> Result<(), Refus> {
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let p = v.points.get(&point).cloned().ok_or_else(absent)?;
        if !v.connu().is_some_and(|c| c.droits(&qui).heberger) {
            return Err(Refus::nouveau("copie.expediteur", "Ce joueur n'est pas membre de la campagne."));
        }
        v.retenir_copie(qui, &p);
        v.noter()
    }

    /// L'hote d'ici passe la main : la suite d'un autre remplacera notre dernier point sans demander, jusqu'a ce que ce PC ecrive de nouveau.
    pub fn confier(&self, id: Id) -> Result<(), Refus> {
        // Ecrit apres, ce qui attendait encore reprendrait la main.
        self.vider(id);
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        v.ici.confie = true;
        v.noter()
    }

    /// `qui` est membre d'une campagne d'ici, que ce PC ne joue pas en ce moment.
    pub fn connait(&self, qui: &JoueurId) -> Result<bool, Refus> {
        Ok(self.campagnes()?.into_iter().any(|id| self.courant(id).is_ok_and(|p| p.droits(qui).heberger) && self.prendre(id, 0).is_ok()))
    }

    /// Chez chaque ami qui peut heberger : a-t-il le dernier point, un vieux, ou aucun ? Pas a jour : lui envoyer `copie(id, courant)`.
    pub fn copies(&self, id: Id) -> Result<Vec<Copie>, Refus> {
        let v = self.vue(id)?;
        let c = v.courant()?;
        Ok(c.membres.iter().filter(|(j, _)| **j != self.moi && c.droits(j).heberger).map(|(j, m)| {
            let point = v.ici.copies.get(j).and_then(|p| v.points.get(p)).cloned();
            // Le meme numero de fait dans la meme suite : le meme etat, meme si un point « Début de partie » s'est ajoute.
            let a_jour = point.as_ref().is_some_and(|p| p.contient(c) || c.contient(p) && p.seq == c.seq);
            Copie { joueur: *j, nom: m.nom.clone(), point, a_jour }
        }).collect())
    }

    /// Une seule : tout va bien. Plusieurs, dont une ni courante ni ecartee : demander au joueur.
    pub fn branches(&self, id: Id) -> Result<Vec<Branche>, Refus> {
        let v = self.vue(id)?;
        let courant = v.courant().ok();
        let ici = courant.and_then(|c| v.contenu(c.id).ok()).and_then(|c| Campagne::de(&c.etat).ok());
        Ok(v.bouts().into_iter().map(|b| {
            let courante = courant.is_some_and(|c| c.id == b.id);
            let commun = courant.and_then(|c| v.points.values().filter(|p| c.contient(p) && b.contient(p)).max_by_key(|p| (p.rang, p.id)));
            let la = if courante { None } else { v.contenu(b.id).ok().and_then(|c| Campagne::de(&c.etat).ok()) };
            let pourquoi = || {
                if v.ici.attente.contains(&b.id) {
                    return "continuée sans que tu aies passé la main".to_owned();
                }
                let mut l = la.as_ref().map(|la| v.abus(la, |_| Role::Membre)).unwrap_or_default();
                if l.len() > 4 {
                    l.truncate(4);
                    l.push("…".to_owned());
                }
                // Illisible, ou ces roles sont devenus les notres depuis.
                if l.is_empty() { "à vérifier".to_owned() } else { l.join(", ") }
            };
            Branche {
                pointe: b.clone(),
                courante,
                ecartee: v.ici.ecartees.contains(&b.id),
                commun: commun.cloned(),
                ecart: ici.as_ref().zip(la.as_ref()).map(|(ici, la)| Ecart::entre(ici, la)),
                a_part: (!v.sur(b)).then(pourquoi),
            }
        }).collect())
    }

    /// Le joueur choisit la suite a jouer sur ce PC. L'autre reste entiere, seulement mise de cote. Rien n'est jamais melange.
    /// Une suite gardee a part, chez qui gere la campagne : sa progression, dans un point neuf, et les roles d'ici. Chez un simple membre, ou si elle
    /// n'attendait que ce choix : telle quelle.
    pub fn choisir_branche(&self, id: Id, pointe: Empreinte, par: JoueurId) -> Result<Point, Refus> {
        let _partie = self.prendre(id, 0)?;
        let _verrou = self.verrou(id)?;
        let mut v = self.vue(id)?;
        let mut bouts: BTreeMap<Empreinte, Point> = v.bouts().into_iter().map(|p| (p.id, p.clone())).collect();
        let p = bouts.remove(&pointe).ok_or_else(|| Refus::nouveau("branche.absente", "Cette branche n'est pas sur ce PC."))?;
        if !p.droits(&par).heberger {
            return Err(droit("Seul un membre de la campagne choisit la branche."));
        }
        let (octets, choisi) = v.relire(pointe)?;
        let telle_quelle = v.sur(&p) || v.ici.attente.contains(&pointe);
        let ici = v.connu().filter(|ici| !telle_quelle && ici.droits(&par).restaurer && ici.droits(&self.moi).heberger).cloned();
        v.perdu = false;
        v.ici.confie = false;
        v.ici.ecartees = bouts.into_keys().collect();
        if let Some(ici) = ici {
            let mut avant = p.lignee.clone();
            if p.contient(&ici) {
                v.ici.ecartees.remove(&ici.id);
                for (fil, seq) in &ici.lignee {
                    let s = avant.entry(*fil).or_default();
                    *s = (*s).max(*seq);
                }
            }
            let motif = format!("Suite choisie : {}", p.motif);
            return self.sous_nos_droits(&mut v, choisi, &ici, avant, &Dire { motif: &motif, par, secs: p.secs, restaure: Some(pointe) });
        }
        if !v.sur(&p) {
            v.poser(&p, &octets, false)?;
        }
        v.ici.courante = Some(p.clone());
        v.noter()?;
        Ok(p)
    }

    /// Le menage : voir `Vue::ranger`. Rend ce qui est ote.
    pub fn ranger(&self, id: Id) -> Result<Vec<Empreinte>, Refus> {
        let _verrou = self.verrou(id)?;
        self.vue(id)?.ranger()
    }
}

impl Drop for Coffre {
    /// La partie s'arrete sans avoir dit sa fin.
    fn drop(&mut self) {
        let ids: Vec<Id> = self.rythmes().keys().copied().collect();
        ids.into_iter().for_each(|id| self.vider(id));
    }
}

impl Ecart {
    fn entre(ici: &Campagne, la: &Campagne) -> Self {
        fn sans<T>(a: &BTreeMap<String, T>, b: &BTreeMap<String, T>) -> Vec<String> {
            a.keys().filter(|k| !b.contains_key(*k)).cloned().collect()
        }
        let argent = |c: &Campagne| c.commun.argent + c.membres.values().map(|m| m.affaires.argent).chain(c.hors.values().map(|a| a.argent)).sum::<u64>();
        Self {
            missions_en_plus: sans(&la.commun.missions, &ici.commun.missions),
            missions_en_moins: sans(&ici.commun.missions, &la.commun.missions),
            objets_en_plus: sans(&la.commun.uniques, &ici.commun.uniques),
            objets_en_moins: sans(&ici.commun.uniques, &la.commun.uniques),
            argent: argent(la),
            argent_ici: argent(ici),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::disque::panne::{Panne, regler};
    use hnh_contrat::API_MODS;

    const MOI: JoueurId = JoueurId([1; 32]);
    const AMI: JoueurId = JoueurId([2; 32]);

    fn exigences() -> Exigences {
        Exigences { jeu: "1".into(), hnh: "2".into(), protocole: PROTOCOLE, api_mods: API_MODS, mods: vec![] }
    }

    /// Un fait de plus : la caisse change.
    fn avancer(etat: &mut Instantane, argent: u64) {
        let mut c = Campagne::de(etat).unwrap();
        c.commun.argent = argent;
        etat.seq += 1;
        c.poser(etat);
    }

    fn argent(c: &Coffre, p: &Point) -> u64 {
        Campagne::de(&c.lire(p.campagne, p.id).unwrap().etat).unwrap().commun.argent
    }

    fn restes(d: &Path) -> usize {
        fs::read_dir(d).unwrap().flatten().filter(|e| e.file_name().to_str().unwrap().ends_with(disque::A_COTE)).count()
    }

    #[test]
    fn une_coupure_a_n_importe_quel_octet_laisse_le_point_d_avant_ou_le_neuf_entier() {
        let t = tempfile::tempdir().unwrap();
        let racine = t.path().join("c");
        let c = Coffre::ouvrir(&racine, MOI).unwrap();
        let id = c.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let r = c.reprendre(id, &exigences(), false, 2).unwrap();
        let (avant, mut etat) = (r.point, r.etat);
        let entier = c.lire(id, avant.id).unwrap();
        let d = racine.join(id.to_string());
        let repere = fs::read(d.join(ICI)).unwrap();
        avancer(&mut etat, 500);
        let (mut n, mut apres) = (0, 0);
        loop {
            regler(Panne::Coupure(n));
            let r = c.enregistrer(id, "après", &etat, &exigences(), 3 + 2 * n as u64);
            regler(Panne::Aucune);
            // Le programme repart de rien.
            let c = Coffre::ouvrir(&racine, MOI).unwrap();
            assert_eq!(c.lire(id, avant.id).unwrap(), entier, "coupe a {n}");
            let ici = c.courant(id).unwrap();
            assert_eq!(c.lister().unwrap().len(), 1);
            assert_eq!(c.branches(id).unwrap().len(), 1);
            if ici.id == avant.id {
                assert!(r.is_err() && apres == 0, "coupe a {n}");
            } else {
                assert_eq!((argent(&c, &ici), ici.parent), (500, Some(avant.id)), "coupe a {n}");
                apres += 1;
            }
            // La sauvegarde suivante passe, et ramasse les restes.
            if n % 16 == 0 || r.is_ok() {
                let p = c.enregistrer(id, "après", &etat, &exigences(), 3).unwrap();
                assert_eq!((argent(&c, &p), restes(&d)), (500, 0));
            }
            if r.is_ok() {
                break;
            }
            // Comme avant la coupure.
            for f in fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|e| e == "tmp" || e == "point")) {
                if !f.ends_with(fichier(&avant.id, false)) {
                    fs::remove_file(f).unwrap();
                }
            }
            fs::write(d.join(ICI), &repere).unwrap();
            n += 1;
        }
        assert!(n > 1500 && apres > 500, "{n} coupures, dont {apres} apres le renommage du point");
    }

    #[test]
    fn un_disque_plein_ne_perd_rien_et_la_suite_repart() {
        let t = tempfile::tempdir().unwrap();
        let c = Coffre::ouvrir(&t.path().join("c"), MOI).unwrap();
        let id = c.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let mut etat = c.reprendre(id, &exigences(), false, 2).unwrap().etat;
        for (i, place) in (0..1500).step_by(150).enumerate() {
            let avant = c.courant(id).unwrap();
            avancer(&mut etat, 100 + i as u64);
            regler(Panne::Plein(place));
            let r = c.enregistrer(id, "plein", &etat, &exigences(), 10 * i as u64 + 3);
            regler(Panne::Aucune);
            assert_eq!(r.unwrap_err().code, "coffre.ecriture");
            assert_eq!((c.courant(id).unwrap(), restes(&c.dossier(id).unwrap())), (avant.clone(), 0));
            let p = c.enregistrer(id, "de la place", &etat, &exigences(), 10 * i as u64 + 5).unwrap();
            assert_eq!((argent(&c, &p), p.parent), (100 + i as u64, Some(avant.id)));
        }
        // Plein juste apres le point, avant son repere : le point est entier, il compte.
        let avant = c.courant(id).unwrap();
        let place = fs::metadata(c.dossier(id).unwrap().join(fichier(&avant.id, false))).unwrap().len() as usize + 100;
        avancer(&mut etat, 7);
        regler(Panne::Plein(place));
        let r = c.enregistrer(id, "plein", &etat, &exigences(), 500);
        regler(Panne::Aucune);
        assert_eq!((r.is_err(), argent(&c, &c.courant(id).unwrap()), argent(&c, &avant)), (true, 7, 109));
        regler(Panne::Plein(10));
        assert!(c.creer("Autre", "Un", &exigences(), 1).is_err());
        regler(Panne::Aucune);
        assert_eq!((c.lister().unwrap().len(), c.a_reparer().unwrap().len(), c.campagnes().unwrap().len()), (1, 0, 1));
    }

    #[test]
    fn un_disque_qui_ment_ne_fait_pas_dire_enregistre() {
        let t = tempfile::tempdir().unwrap();
        let c = Coffre::ouvrir(&t.path().join("c"), MOI).unwrap();
        let id = c.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let mut etat = c.reprendre(id, &exigences(), false, 2).unwrap().etat;
        let avant = c.courant(id).unwrap();
        avancer(&mut etat, 5);
        regler(Panne::Ment);
        let r = c.enregistrer(id, "menti", &etat, &exigences(), 3);
        regler(Panne::Aucune);
        assert_eq!(r.unwrap_err().code, "coffre.ecriture");
        assert_eq!((c.courant(id).unwrap().id, c.points(id).unwrap().len(), c.a_reparer().unwrap().len()), (avant.id, 2, 0), "rien d'abime ne reste");
        let p = c.enregistrer(id, "vrai", &etat, &exigences(), 5).unwrap();
        assert_eq!(argent(&c, &p), 5);
    }

    #[test]
    fn la_place_manque_le_menage_se_fait_tout_seul() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (Coffre::ouvrir(&t.path().join("a"), MOI).unwrap(), Coffre::ouvrir(&t.path().join("b"), AMI).unwrap());
        let id = a.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let mut etat = a.reprendre(id, &exigences(), false, 2).unwrap().etat;
        let mut c = Campagne::de(&etat).unwrap();
        c.membres.insert(AMI, crate::etat::Membre { nom: "Deux".into(), role: Role::Membre, invite_par: Some(MOI), affaires: Default::default() });
        c.poser(&mut etat);
        b.attendre(id, MOI).unwrap();
        // Bien plus de points que la place d'essai (100 Kio) n'en tient.
        let mut envoye = 0;
        for n in 0..200 {
            avancer(&mut etat, n);
            let p = a.enregistrer(id, "encore", &etat, &exigences(), 3 + 2 * n).unwrap();
            let o = a.copie(id, p.id).unwrap();
            envoye += o.len() as u64;
            assert_eq!(b.recevoir_copie(&o, MOI).unwrap().id, b.courant(id).unwrap().id, "copie {n}");
        }
        let garde: u64 = fs::read_dir(b.dossier(id).unwrap()).unwrap().flatten().filter(|e| e.file_name().to_str().unwrap().ends_with(POINT)).map(|e| e.metadata().unwrap().len()).sum();
        assert!(envoye > 2 * CAMPAGNE_MAX && garde <= CAMPAGNE_MAX, "{envoye} envoyes, {garde} gardes");
    }

    #[test]
    fn ce_qui_attend_son_tour_s_ecrit_a_l_heure_ou_quand_le_coffre_se_rend() {
        let t = tempfile::tempdir().unwrap();
        let racine = t.path().join("c");
        let c = Coffre::ouvrir(&racine, MOI).unwrap();
        let id = c.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let mut etat = c.reprendre(id, &exigences(), false, 100).unwrap().etat;
        let debut = c.courant(id).unwrap();
        let mut dire = |c: &Coffre, motif: &str, secs: u64| {
            let argent = secs + 1;
            avancer(&mut etat, argent);
            c.enregistrer(id, motif, &etat, &exigences(), secs).unwrap()
        };
        // Des reglages, juste apres le debut : ils attendent, et le dernier etat demande est celui qui s'ecrit.
        assert_eq!((dire(&c, REGLAGES, 101).id, dire(&c, MEMBRES, 129).id, c.battre(129).unwrap()), (debut.id, debut.id, None));
        let p = c.battre(130).unwrap().unwrap();
        assert_eq!((p.motif.as_str(), p.secs, argent(&c, &p), c.battre(500).unwrap()), (MEMBRES, 130, 130, None));
        // Un objectif n'attend pas ; un deuxieme dans la foulee, si, et un reglage qui le suit ne le retarde pas.
        let un = dire(&c, "point de reprise", 131);
        assert_eq!((un.motif.as_str(), argent(&c, &un)), ("point de reprise", 132));
        assert_eq!((dire(&c, "mission réussie", 132).id, dire(&c, REGLAGES, 132).id, c.battre(132).unwrap()), (un.id, un.id, None));
        let deux = c.battre(133).unwrap().unwrap();
        assert_eq!((deux.motif.as_str(), argent(&c, &deux), deux.parent), ("mission réussie", 133, Some(un.id)));
        // La fin n'attend jamais ; une horloge reculee non plus ne fait attendre personne.
        let fin = dire(&c, FIN, 133);
        assert_eq!((fin.motif.as_str(), fin.parent), (FIN, Some(deux.id)));
        assert_ne!(dire(&c, "mission réussie", 50).id, fin.id);
        // Partie coupee net : ce qui attendait est la quand meme.
        let avant = dire(&c, REGLAGES, 60);
        assert_eq!(argent(&c, &avant), 51);
        drop(c);
        let c = Coffre::ouvrir(&racine, MOI).unwrap();
        let p = c.courant(id).unwrap();
        assert_eq!((argent(&c, &p), p.parent, p.secs), (61, Some(avant.id), 60));
    }

    #[test]
    fn jamais_plus_de_points_que_le_plafond_et_les_copies_d_un_autre_ne_chassent_pas_les_notres() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (Coffre::ouvrir(&t.path().join("a"), MOI).unwrap(), Coffre::ouvrir(&t.path().join("b"), AMI).unwrap());
        let id = a.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let choisi = a.restaurer(id, a.courant(id).unwrap().id, MOI, 1).unwrap();
        let mut etat = a.reprendre(id, &exigences(), false, 2).unwrap().etat;
        let mut c = Campagne::de(&etat).unwrap();
        c.membres.insert(AMI, crate::etat::Membre { nom: "Deux".into(), role: Role::Membre, invite_par: Some(MOI), affaires: Default::default() });
        c.poser(&mut etat);
        let mut l = Vec::new();
        for n in 0..60 {
            avancer(&mut etat, n);
            l.push(a.enregistrer(id, "point", &etat, &exigences(), 3 + 2 * n).unwrap().id);
            assert!(a.points(id).unwrap().len() <= POINTS_MAX[0], "au {n}e");
        }
        let reste = |c: &Coffre| c.points(id).unwrap().into_iter().map(|p| p.id).collect::<BTreeSet<_>>();
        let ici = reste(&a);
        assert!(ici.contains(&choisi.id) && l[60 - DERNIERS..].iter().all(|p| ici.contains(p)) && !ici.contains(&l[1]), "le choisi et les derniers restent");
        assert_eq!((ici.len(), a.courant(id).unwrap().id), (POINTS_MAX[0], l[59]));
        // La main passee, l'ami heberge, et son programme envoie copie sur copie, chacune avec sa mission reussie.
        a.confier(id).unwrap();
        b.attendre(id, MOI).unwrap();
        b.recevoir_copie(&a.copie(id, l[59]).unwrap(), MOI).unwrap();
        let mut etat = b.reprendre(id, &exigences(), false, 1000).unwrap().etat;
        for n in 0..60 {
            let mut c = Campagne::de(&etat).unwrap();
            c.commun.missions.insert(format!("mission/{n}"), etat.seq + 1);
            c.poser(&mut etat);
            avancer(&mut etat, 1000 + n);
            let p = b.enregistrer(id, "mission réussie", &etat, &exigences(), 1001 + 2 * n).unwrap();
            assert_eq!(a.recevoir_copie(&b.copie(id, p.id).unwrap(), AMI).unwrap().id, a.courant(id).unwrap().id);
        }
        let apres = reste(&a);
        assert!(ici.is_subset(&apres), "nos points sont tous la");
        assert_eq!(apres.len(), POINTS_MAX[0] + POINTS_MAX[1]);
        assert_eq!(reste(&b).len(), POINTS_MAX[0] + 1);
    }

    #[test]
    fn une_copie_coupee_en_route_ne_change_rien_chez_l_ami() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (Coffre::ouvrir(&t.path().join("a"), MOI).unwrap(), Coffre::ouvrir(&t.path().join("b"), AMI).unwrap());
        let id = a.creer("Vice", "Un", &exigences(), 1).unwrap().campagne;
        let mut etat = a.reprendre(id, &exigences(), false, 2).unwrap().etat;
        let mut c = Campagne::de(&etat).unwrap();
        c.membres.insert(AMI, crate::etat::Membre { nom: "Deux".into(), role: hnh_contrat::Role::Membre, invite_par: Some(MOI), affaires: Default::default() });
        c.poser(&mut etat);
        avancer(&mut etat, 1);
        let un = a.enregistrer(id, "un", &etat, &exigences(), 3).unwrap();
        b.attendre(id, MOI).unwrap();
        b.recevoir_copie(&a.copie(id, un.id).unwrap(), MOI).unwrap();
        avancer(&mut etat, 2);
        let deux = a.enregistrer(id, "deux", &etat, &exigences(), 5).unwrap();
        let octets = a.copie(id, deux.id).unwrap();
        for n in (0..octets.len()).step_by(41) {
            assert!(b.recevoir_copie(&octets[..n], MOI).is_err(), "{n} octets arrives");
            regler(Panne::Coupure(n));
            assert!(b.recevoir_copie(&octets, MOI).is_err());
            regler(Panne::Aucune);
            assert_eq!(b.courant(id).unwrap().id, un.id);
        }
        b.recevoir_copie(&octets, MOI).unwrap();
        assert_eq!((b.courant(id).unwrap().id, argent(&b, &deux)), (deux.id, 2));
    }
}
