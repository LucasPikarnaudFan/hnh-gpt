// SPDX-License-Identifier: GPL-3.0-or-later
//! Les profils : quels mods, dans quel ordre, avec quels reglages. « Sans mods » est toujours la.
//! Activer prepare un dossier neuf (`profils\prets\<tirage>`), le relit, puis bascule en renommant un seul fichier : coupe avant, l'ancien
//! profil est toujours le bon. Le launcher ne change de profil que quand le jeu est ferme.
use crate::{
    bibliotheque::{Bibliotheque, Lecteur, Mod, lire_exact},
    conflits::{Gravite, Probleme, conflits},
    court,
    disque::{disque, lire, parcourir},
    faux,
    manifeste::{Fichier, GenreMod, PARAMETRES_MAX, cle_valide, id_valide},
    texte_propre,
};
use hnh_contrat::{Empreinte, Id, Refus, RoleMod, Version};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, TryLockError},
    mem,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub const SANS_MODS: &str = "Sans mods";
pub(crate) const MODS_MAX: usize = 64;
const PROFILS_MAX: usize = 32;
const NOM_MAX: usize = 40;
const ETAT: &str = "profils.etat";
const AVANT: &str = "profils.avant";
const ETAT_MAX: u64 = 1 << 20;
const TEXTE_MAX: usize = 64 * 1024;
const CHARGEMENT: &str = "chargement.json";
const CHARGEMENT_MAX: u64 = 8 << 20;

/// Un mod dans un profil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choix {
    pub id: String,
    pub version: Version,
    pub empreinte: Empreinte,
    pub actif: bool,
    /// Le joueur a dit oui a ce programme-la, a l'octet pres. Ne se copie jamais depuis un texte.
    #[serde(default)]
    pub accord: bool,
    /// Seulement ce que le joueur a change.
    #[serde(default)]
    pub parametres: BTreeMap<String, Value>,
}

/// L'ordre de `mods` est l'ordre de chargement. (Entre eux, les greffons suivent l'ordre alphabetique de leurs fichiers : c'est leur chargeur qui decide.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profil {
    pub nom: String,
    pub mods: Vec<Choix>,
}

impl Profil {
    pub fn actifs(&self) -> impl Iterator<Item = &Choix> {
        self.mods.iter().filter(|c| c.actif)
    }
}

/// Le profil prepare : une copie de ce qu'il etait, et ou.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Actif {
    nom: String,
    mods: Vec<Choix>,
    dossier: Id,
    empreinte: Empreinte,
}

/// `actif` et `precedent` : rien veut dire « Sans mods ».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Etat {
    v: u32,
    profils: Vec<Profil>,
    actif: Option<Actif>,
    precedent: Option<Actif>,
}

/// Ce que `mod-regler` peut changer ; rien : pas touche.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Changement {
    pub actif: Option<bool>,
    /// Sa nouvelle place dans l'ordre de chargement, 0 en premier.
    pub rang: Option<usize>,
    /// Les reglages a changer ; `null` : la valeur d'origine.
    pub parametres: Option<BTreeMap<String, Value>>,
    /// Une autre version de la bibliotheque.
    pub empreinte: Option<Empreinte>,
    /// Le joueur vient de lire l'avertissement et de dire oui.
    pub confirme: bool,
}

/// Un mod tel qu'il est dans le dossier actif.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub id: String,
    pub nom: String,
    pub version: Version,
    pub empreinte: Empreinte,
    pub role: RoleMod,
    pub genre: GenreMod,
    /// Relatif au dossier actif : `mods/<id>`, ou `shvi` pour les greffons.
    pub dossier: String,
    /// Toutes les valeurs en vigueur.
    pub parametres: BTreeMap<String, Value>,
    pub fichiers: Vec<Fichier>,
}

/// `chargement.json` du dossier actif : ce que le jeu charge, dans l'ordre.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chargement {
    pub mods: Vec<Charge>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResumeMod {
    pub id: String,
    pub nom: String,
    pub version: Version,
    pub empreinte: Empreinte,
    /// Rien : il n'est plus dans la bibliotheque.
    pub role: Option<RoleMod>,
    pub genre: Option<GenreMod>,
    pub actif: bool,
    pub parametres: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResumeProfil {
    pub nom: String,
    pub actif: bool,
    /// Faux : change depuis qu'il a ete active, il faut l'activer de nouveau.
    pub a_jour: bool,
    pub sans_mods: bool,
    pub mods: Vec<ResumeMod>,
    pub problemes: Vec<Probleme>,
}

/// Un profil partage : des references, rien de ce PC.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Partage {
    hnh_profil: u32,
    mods: Vec<ModPartage>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModPartage {
    id: String,
    version: Version,
    empreinte: Empreinte,
    actif: bool,
    parametres: BTreeMap<String, Value>,
}

pub struct Profils {
    pub(crate) biblio: Bibliotheque,
    dossier: PathBuf,
    etat: Etat,
    /// Les versions d'ici, pour les exigences.
    pub(crate) jeu: String,
    pub(crate) hnh: String,
    /// Une seule operation a la fois sur ce dossier ; rendu en fermant.
    _verrou: File,
}

fn meme(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn trouver<'a>(e: &'a mut Etat, nom: &str) -> Result<&'a mut Profil, Refus> {
    if meme(nom, SANS_MODS) {
        return Err(faux("profil.fixe", "« Sans mods » ne change jamais : crée un autre profil."));
    }
    e.profils.iter_mut().find(|p| meme(&p.nom, nom)).ok_or_else(|| absent(nom))
}

fn absent(nom: &str) -> Refus {
    faux("profil.absent", format!("Le profil « {} » n'existe pas.", court(nom)))
}

fn nom_libre(e: &Etat, nom: &str, sauf: Option<&str>) -> Result<String, Refus> {
    texte_propre("Le nom du profil", nom, NOM_MAX)?;
    if meme(nom, SANS_MODS) || e.profils.iter().any(|p| meme(&p.nom, nom) && sauf.is_none_or(|s| !meme(s, nom))) {
        return Err(faux("profil.pris", format!("Il y a déjà un profil « {} ».", nom.trim())));
    }
    Ok(nom.trim().to_owned())
}

impl Profils {
    /// `dossier` : celui des mods, donne par l'appelant, et le seul ou cette caisse ecrit.
    pub fn ouvrir(dossier: &Path, jeu: &str, hnh: &str) -> Result<Self, Refus> {
        let ici = dossier.join("profils");
        fs::create_dir_all(ici.join("prets")).map_err(disque)?;
        let verrou = verrouiller(&ici.join("verrou"))?;
        let biblio = Bibliotheque::ouvrir(dossier)?;
        let etat = match lire_etat(&ici.join(ETAT)) {
            Some(e) => e,
            None => {
                // Abime ou d'une autre version : mis de cote, jamais efface ni recopie par-dessus le bon.
                if ici.join(ETAT).exists() {
                    fs::rename(ici.join(ETAT), ici.join(format!("profils.abime-{}", Id::tire()))).map_err(disque)?;
                }
                lire_etat(&ici.join(AVANT)).unwrap_or(Etat { v: 1, profils: Vec::new(), actif: None, precedent: None })
            }
        };
        let p = Self { biblio, dossier: ici, etat, jeu: jeu.into(), hnh: hnh.into(), _verrou: verrou };
        p.balayer();
        Ok(p)
    }

    pub fn bibliotheque(&self) -> &Bibliotheque {
        &self.biblio
    }

    /// Voir `Bibliotheque` : copie dans la bibliotheque, n'active rien.
    pub fn importer(&mut self, dossier: &Path, lecteur: Lecteur) -> Result<Mod, Refus> {
        self.biblio.importer(dossier, lecteur)
    }

    pub fn profil(&self, nom: &str) -> Result<Profil, Refus> {
        if meme(nom, SANS_MODS) {
            return Ok(Profil { nom: SANS_MODS.into(), mods: Vec::new() });
        }
        self.etat.profils.iter().find(|p| meme(&p.nom, nom)).cloned().ok_or_else(|| absent(nom))
    }

    /// Le profil qui se chargera a la prochaine partie.
    pub fn actif(&self) -> &str {
        self.etat.actif.as_ref().map_or(SANS_MODS, |a| &a.nom)
    }

    pub fn verifier(&self, nom: &str) -> Result<Vec<Probleme>, Refus> {
        Ok(conflits(&self.biblio, &self.profil(nom)?))
    }

    pub fn liste(&self) -> Vec<ResumeProfil> {
        let sans = Profil { nom: SANS_MODS.into(), mods: Vec::new() };
        std::iter::once(&sans).chain(&self.etat.profils).map(|p| self.resumer(p)).collect()
    }

    fn resumer(&self, p: &Profil) -> ResumeProfil {
        let mods = p.mods.iter().map(|c| {
            let m = self.biblio.trouver(&c.id, c.version, &c.empreinte).map(|q| &q.manifeste);
            ResumeMod {
                id: c.id.clone(),
                nom: m.map_or(&c.id, |m| &m.nom).clone(),
                version: c.version,
                empreinte: c.empreinte,
                role: m.map(|m| m.role),
                genre: m.map(|m| m.genre),
                actif: c.actif,
                parametres: m.map_or_else(|| c.parametres.clone(), |m| m.valeurs(&c.parametres, false)),
            }
        });
        ResumeProfil {
            nom: p.nom.clone(),
            actif: meme(self.actif(), &p.nom),
            a_jour: self.a_jour(p),
            sans_mods: p.nom == SANS_MODS,
            mods: mods.collect(),
            problemes: conflits(&self.biblio, p),
        }
    }

    fn a_jour(&self, p: &Profil) -> bool {
        match &self.etat.actif {
            None => p.nom == SANS_MODS,
            Some(a) => a.nom == p.nom && a.mods.iter().eq(p.actifs()),
        }
    }

    /// Neuf et vide, ou copie d'un autre.
    pub fn creer(&mut self, nom: &str, depuis: Option<&str>) -> Result<(), Refus> {
        let mods = depuis.map_or(Ok(Vec::new()), |d| self.profil(d).map(|p| p.mods))?;
        let nom = nom_libre(&self.etat, nom, None)?;
        self.inserer(nom, mods)
    }

    fn inserer(&mut self, nom: String, mods: Vec<Choix>) -> Result<(), Refus> {
        self.changer(|e| {
            if e.profils.len() >= PROFILS_MAX {
                return Err(faux("profil.trop", "Tu as déjà 32 profils : supprimes-en un."));
            }
            e.profils.push(Profil { nom, mods });
            Ok(())
        })
    }

    pub fn renommer(&mut self, nom: &str, neuf: &str) -> Result<(), Refus> {
        self.changer(|e| {
            let neuf = nom_libre(e, neuf, Some(nom))?;
            let ancien = mem::replace(&mut trouver(e, nom)?.nom, neuf.clone());
            for a in [&mut e.actif, &mut e.precedent].into_iter().flatten().filter(|a| a.nom == ancien) {
                a.nom.clone_from(&neuf);
            }
            Ok(())
        })
    }

    /// Le profil seulement : ses mods restent dans la bibliotheque.
    pub fn supprimer(&mut self, nom: &str) -> Result<(), Refus> {
        self.changer(|e| {
            let nom = trouver(e, nom)?.nom.clone();
            if e.actif.as_ref().is_some_and(|a| a.nom == nom) {
                return Err(faux("profil.actif", "Ce profil est actif : active d'abord « Sans mods » ou un autre."));
            }
            e.profils.retain(|p| p.nom != nom);
            if e.precedent.as_ref().is_some_and(|a| a.nom == nom) {
                e.precedent = None;
            }
            Ok(())
        })
    }

    /// Ajoute un mod de la bibliotheque au profil s'il n'y est pas (coupe, a la fin), puis change ce qui est demande.
    pub fn regler(&mut self, nom: &str, id: &str, c: &Changement) -> Result<(), Refus> {
        let biblio = &self.biblio;
        let paquet = |e: Option<Empreinte>| {
            biblio.versions(id).find(|p| e.is_none_or(|e| p.empreinte == e)).ok_or_else(|| faux("mod.absent", format!("« {} » n'est pas dans ta bibliothèque.", court(id))))
        };
        let mut neuf = self.etat.clone();
        let mods = &mut trouver(&mut neuf, nom)?.mods;
        let i = match mods.iter().position(|m| m.id == id) {
            Some(i) => i,
            None if mods.len() >= MODS_MAX => return Err(faux("profil.plein", "Ce profil a déjà 64 mods.")),
            None => {
                let p = paquet(c.empreinte)?;
                mods.push(Choix { id: id.into(), version: p.manifeste.version, empreinte: p.empreinte, actif: false, accord: false, parametres: BTreeMap::new() });
                mods.len() - 1
            }
        };
        let choix = &mut mods[i];
        if let Some(e) = c.empreinte.filter(|e| *e != choix.empreinte) {
            // Une autre version : ses reglages qui n'existent plus tombent, et un programme redemande l'accord.
            let p = paquet(Some(e))?;
            choix.parametres.retain(|cle, v| p.manifeste.parametres.get(cle).is_some_and(|d| d.accepte(v)));
            (choix.version, choix.empreinte, choix.accord) = (p.manifeste.version, e, false);
            choix.actif &= p.en_ligne;
        }
        if let Some(valeurs) = &c.parametres {
            let m = &paquet(Some(choix.empreinte))?.manifeste;
            let (efface, pose): (BTreeMap<_, _>, BTreeMap<_, _>) = valeurs.clone().into_iter().partition(|(_, v)| v.is_null());
            m.accepter(&pose)?;
            choix.parametres.retain(|cle, _| !efface.contains_key(cle));
            choix.parametres.extend(pose);
        }
        match c.actif {
            // Deja actif et deja confirme : rien a redemander.
            Some(true) if !(choix.actif && choix.accord) => {
                let p = paquet(Some(choix.empreinte))?;
                if !p.en_ligne && !c.confirme {
                    let mise_en_garde = "une fois activé, il peut tout faire sur ce PC, et HNH ne peut pas le vérifier. Ne dis oui que si tu sais d'où il vient. Il ne marche qu'en solo.";
                    return Err(faux("greffon.accord", format!("« {} » est un programme : {mise_en_garde}", p.manifeste.nom)));
                }
                (choix.actif, choix.accord) = (true, !p.en_ligne);
            }
            Some(false) => (choix.actif, choix.accord) = (false, false),
            _ => {}
        }
        if let Some(rang) = c.rang {
            let choix = mods.remove(i);
            mods.insert(rang.min(mods.len()), choix);
        }
        self.changer(|e| {
            *e = neuf;
            Ok(())
        })
    }

    /// Change l'etat d'un coup : sur le disque d'abord, retenu ensuite.
    fn changer(&mut self, f: impl FnOnce(&mut Etat) -> Result<(), Refus>) -> Result<(), Refus> {
        let mut neuf = self.etat.clone();
        f(&mut neuf)?;
        if neuf != self.etat {
            self.garder(&neuf)?;
            self.etat = neuf;
        }
        Ok(())
    }

    /// L'etat d'avant reste a cote : coupe entre les deux renommages, c'est lui qui est relu.
    fn garder(&self, e: &Etat) -> Result<(), Refus> {
        let json = serde_json::to_string(e).expect("un etat s'ecrit toujours");
        if json.len() as u64 > ETAT_MAX {
            return Err(faux("profil.trop", "Trop de profils et de réglages : supprimes-en un."));
        }
        let (neuf, la, d) = (self.dossier.join("profils.neuf"), self.dossier.join(ETAT), &self.biblio.disque);
        d.ecrire(&neuf, format!("{}\n{json}", Empreinte::de(json.as_bytes())).as_bytes()).map_err(disque)?;
        if la.exists() {
            d.renommer(&la, &self.dossier.join(AVANT)).map_err(disque)?;
        }
        d.renommer(&neuf, &la).map_err(disque)
    }

    /// Prepare, relit, puis bascule. Un refus ou une coupure laisse le profil d'avant comme il etait.
    pub fn activer(&mut self, nom: &str) -> Result<(), Refus> {
        let p = self.profil(nom)?;
        let sain = self.controler().is_ok();
        if self.a_jour(&p) && sain {
            return Ok(());
        }
        let actif = if p.nom == SANS_MODS { None } else { Some(self.preparer_dossier(&p)?) };
        let neuf = actif.as_ref().map(|a| self.pret(a));
        let bascule = self.changer(|e| {
            let ancien = mem::replace(&mut e.actif, actif);
            // Un dossier abime ne sert plus a revenir en arriere.
            if sain {
                e.precedent = ancien;
            }
            Ok(())
        });
        if let (Err(_), Some(d)) = (&bascule, neuf) {
            let _ = self.biblio.disque.effacer(&d);
        }
        bascule?;
        self.balayer();
        Ok(())
    }

    /// Revient au profil actif d'avant, tel qu'il etait prepare ; deux fois de suite : on revient ou on etait. Rend son nom.
    pub fn precedent(&mut self) -> Result<String, Refus> {
        if let Some(a) = &self.etat.precedent {
            relire(&self.pret(a), a.empreinte)?;
        }
        self.changer(|e| {
            mem::swap(&mut e.actif, &mut e.precedent);
            Ok(())
        })?;
        Ok(self.actif().to_owned())
    }

    /// Ce qui est vraiment dans le dossier actif, meme si le profil a change depuis.
    pub(crate) fn profil_charge(&self) -> Profil {
        self.etat.actif.as_ref().map_or(Profil { nom: SANS_MODS.into(), mods: Vec::new() }, |a| Profil { nom: a.nom.clone(), mods: a.mods.clone() })
    }

    fn pret(&self, a: &Actif) -> PathBuf {
        self.dossier.join("prets").join(a.dossier.to_string())
    }

    fn preparer_dossier(&self, p: &Profil) -> Result<Actif, Refus> {
        if let Some(pb) = conflits(&self.biblio, p).into_iter().find(|x| x.gravite == Gravite::Bloquant) {
            return Err(faux("profil.conflit", format!("{} {}", pb.texte, pb.quoi_faire)));
        }
        let mut a = Actif { nom: p.nom.clone(), mods: p.actifs().cloned().collect(), dossier: Id::tire(), empreinte: Empreinte([0; 32]) };
        let la = self.pret(&a);
        match self.remplir(&la, &a.mods) {
            Ok(e) => a.empreinte = e,
            Err(refus) => {
                let _ = self.biblio.disque.effacer(&la);
                return Err(refus);
            }
        }
        Ok(a)
    }

    fn remplir(&self, la: &Path, mods: &[Choix]) -> Result<Empreinte, Refus> {
        self.biblio.disque.dossier(la).map_err(disque)?;
        let mut c = Chargement::default();
        for choix in mods {
            let p = self.biblio.trouver(&choix.id, choix.version, &choix.empreinte).ok_or_else(|| faux("mod.absent", format!("« {} » n'est plus dans ta bibliothèque.", choix.id)))?;
            let m = &p.manifeste;
            let dossier = if m.genre == GenreMod::Greffon { "shvi".to_owned() } else { format!("mods/{}", m.id) };
            for f in self.biblio.fichiers(p) {
                let (chemin, octets) = f?;
                self.biblio.ecrire_dans(la, &format!("{dossier}/{chemin}"), &octets)?;
            }
            c.mods.push(Charge {
                id: m.id.clone(),
                nom: m.nom.clone(),
                version: m.version,
                empreinte: p.empreinte,
                role: m.role,
                genre: m.genre,
                dossier,
                parametres: m.valeurs(&choix.parametres, false),
                fichiers: m.fichiers.clone(),
            });
        }
        let octets = serde_json::to_vec_pretty(&c).expect("un chargement s'ecrit toujours");
        self.biblio.disque.ecrire(&la.join(CHARGEMENT), &octets).map_err(disque)?;
        relire(la, Empreinte::de(&octets))?;
        Ok(Empreinte::de(&octets))
    }

    /// Ce que le jeu va charger, relu sur le disque et compare octet par octet : a appeler juste avant de lancer. Vide : sans mods.
    pub fn controler(&self) -> Result<Chargement, Refus> {
        self.etat.actif.as_ref().map_or(Ok(Chargement::default()), |a| relire(&self.pret(a), a.empreinte))
    }

    /// Ou le jeu charge ; rien : sans mods.
    pub fn dossier_actif(&self) -> Option<PathBuf> {
        self.etat.actif.as_ref().map(|a| self.pret(a))
    }

    /// Les dossiers prepares qui ne servent plus. Un fichier encore ouvert : ce sera pour la prochaine fois.
    fn balayer(&self) {
        let gardes: Vec<_> = [&self.etat.actif, &self.etat.precedent].into_iter().flatten().map(|a| self.pret(a)).collect();
        for e in fs::read_dir(self.dossier.join("prets")).into_iter().flatten().flatten() {
            if !gardes.contains(&e.path()) {
                let _ = self.biblio.disque.effacer(&e.path());
            }
        }
    }

    /// Un texte a donner a un ami : ids, versions, empreintes, ordre et reglages partageables. Ni nom, ni chemin, ni fichier.
    pub fn exporter(&self, nom: &str) -> Result<String, Refus> {
        let mods = self.profil(nom)?.mods.into_iter().map(|c| {
            let m = self.biblio.trouver(&c.id, c.version, &c.empreinte).map(|p| &p.manifeste);
            let permis = |cle: &String| m.and_then(|m| m.parametres.get(cle)).is_some_and(|p| p.partageable);
            ModPartage { version: c.version, empreinte: c.empreinte, actif: c.actif, parametres: c.parametres.into_iter().filter(|(cle, _)| permis(cle)).collect(), id: c.id }
        });
        Ok(serde_json::to_string(&Partage { hnh_profil: 1, mods: mods.collect() }).expect("un profil s'ecrit toujours"))
    }

    /// Un texte recu d'un ami : un profil de plus, jamais actif, et aucun accord pour un programme. Rend son nom.
    pub fn importer_texte(&mut self, texte: &str) -> Result<String, Refus> {
        let non = || faux("profil.texte", "Ce texte n'est pas un profil HNH, ou il est abîmé.");
        if texte.len() > TEXTE_MAX {
            return Err(non());
        }
        let p: Partage = serde_json::from_str(texte.trim()).map_err(|_| non())?;
        let ids: BTreeSet<_> = p.mods.iter().map(|m| &m.id).collect();
        let bon = p.hnh_profil == 1
            && p.mods.len() <= MODS_MAX
            && ids.len() == p.mods.len()
            && p.mods.iter().all(|m| id_valide(&m.id) && m.parametres.len() <= PARAMETRES_MAX && m.parametres.iter().all(|(c, v)| cle_valide(c) && valeur_bornee(v)));
        if !bon {
            return Err(non());
        }
        let mods = p.mods.into_iter().map(|m| Choix { id: m.id, version: m.version, empreinte: m.empreinte, actif: m.actif, accord: false, parametres: m.parametres }).collect();
        self.ajouter("Profil importé", mods)
    }

    /// Un profil de plus sous un nom libre : « nom », « nom 2 », « nom 3 »...
    pub(crate) fn ajouter(&mut self, base: &str, mods: Vec<Choix>) -> Result<String, Refus> {
        let nom = (1..=PROFILS_MAX + 1)
            .find_map(|i| nom_libre(&self.etat, &if i == 1 { base.to_owned() } else { format!("{base} {i}") }, None).ok())
            .ok_or_else(|| faux("profil.trop", "Tu as déjà 32 profils : supprimes-en un."))?;
        self.inserer(nom.clone(), mods)?;
        Ok(nom)
    }

    /// Un profil qui a exactement ces mods, s'il existe deja.
    pub(crate) fn pareil(&self, mods: &[Choix]) -> Option<&str> {
        self.etat.profils.iter().find(|p| p.mods == mods).map(|p| p.nom.as_str())
    }
}

/// Un reglage venu d'ailleurs, avant de savoir s'il convient au mod.
pub(crate) fn valeur_bornee(v: &Value) -> bool {
    v.is_boolean() || v.is_i64() || v.as_str().is_some_and(|t| t.len() <= 200)
}

fn verrouiller(p: &Path) -> Result<File, Refus> {
    let f = File::options().create(true).truncate(false).write(true).open(p).map_err(disque)?;
    for _ in 0..60 {
        match f.try_lock() {
            Ok(()) => return Ok(f),
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(50)),
            Err(TryLockError::Error(e)) => return Err(disque(e)),
        }
    }
    Err(faux("mods.occupe", "Une autre opération sur les mods est en cours : réessaie dans un instant."))
}

/// Une ligne d'empreinte, puis l'etat : un fichier abime se voit toujours.
fn lire_etat(p: &Path) -> Option<Etat> {
    let texte = String::from_utf8(lire(p, ETAT_MAX + 100).ok()?).ok()?;
    let (empreinte, json) = texte.split_once('\n')?;
    if Empreinte::de(json.as_bytes()).to_string() != empreinte {
        return None;
    }
    serde_json::from_str(json).ok().filter(|e: &Etat| e.v == 1)
}

fn abime() -> Refus {
    faux("profil.abime", "Le dossier de ce profil est abîmé ou a été modifié : active-le de nouveau.")
}

/// Un dossier prepare contient exactement ce qui etait prevu.
fn relire(la: &Path, empreinte: Empreinte) -> Result<Chargement, Refus> {
    let octets = lire(&la.join(CHARGEMENT), CHARGEMENT_MAX).ok().filter(|o| Empreinte::de(o) == empreinte).ok_or_else(abime)?;
    let c: Chargement = serde_json::from_slice(&octets).map_err(|_| abime())?;
    let mut prevus = BTreeSet::from([CHARGEMENT.to_owned()]);
    for m in &c.mods {
        for f in &m.fichiers {
            let chemin = format!("{}/{}", m.dossier, f.chemin);
            lire_exact(&la.join(&chemin), f).map_err(|_| abime())?;
            prevus.insert(chemin);
        }
    }
    // Un greffon ecrit ses propres reglages a cote de lui, sous les noms qu'il veut ; un programme de plus, jamais.
    let permis = |c: &str| c.starts_with("shvi/") && !c.to_ascii_lowercase().ends_with(".asi");
    let presents = parcourir(la, false, 1 << 16, u64::MAX).map_err(|_| abime())?;
    if presents.iter().all(|(c, _)| prevus.contains(c) || permis(c)) { Ok(c) } else { Err(abime()) }
}
