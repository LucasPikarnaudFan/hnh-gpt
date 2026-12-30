// SPDX-License-Identifier: GPL-3.0-or-later
//! Les mods que ce PC possede, chacun dans son dossier `bibliotheque\<id>\<version>-<empreinte>`. Un mod pose ne change plus jamais.
//! L'empreinte d'un mod est celle de son `mod.json`, qui porte celles de tous ses fichiers.
use crate::{
    court,
    disque::{Disque, disque, lire, parcourir},
    faux,
    manifeste::{CONTENU, FICHE, FICHE_MAX, FICHIER_MAX, FICHIERS_MAX, Fichier, GenreMod, INCONNU, Manifeste, TOTAL_MAX, id_valide},
};
use hnh_contrat::{API_MODS, Empreinte, Id, Refus, RoleMod, Version};
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Ce que le contenu d'un mod fait vraiment, dit par l'API des mods apres l'avoir lu ; pas par le mod.
pub struct Portee {
    pub id: String,
    /// Il change la partie de tout le monde.
    pub commune: bool,
}

/// Lit un `contenu.json` et dit sa portee (la caisse `apimods`).
pub type Lecteur<'a> = &'a dyn Fn(&[u8]) -> Result<Portee, Refus>;

/// Un mod de la bibliotheque.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mod {
    #[serde(flatten)]
    pub manifeste: Manifeste,
    pub empreinte: Empreinte,
    pub octets: u64,
    /// Faux : en solo seulement (un programme, ou un mod dont personne ne dit ce qu'il fait).
    pub en_ligne: bool,
}

impl Mod {
    fn nouveau(manifeste: Manifeste, fiche: &[u8]) -> Self {
        let en_ligne = manifeste.genre != GenreMod::Greffon && !manifeste.inconnu();
        Self { octets: manifeste.octets(), empreinte: Empreinte::de(fiche), en_ligne, manifeste }
    }
}

pub struct Bibliotheque {
    racine: PathBuf,
    preparation: PathBuf,
    pub(crate) disque: Disque,
    mods: Vec<Mod>,
}

impl Bibliotheque {
    /// Sous le verrou de `Profils` : personne d'autre n'importe en ce moment.
    pub(crate) fn ouvrir(dossier: &Path) -> Result<Self, Refus> {
        let mut b = Self { racine: dossier.join("bibliotheque"), preparation: dossier.join("preparation"), disque: Disque::default(), mods: Vec::new() };
        for d in [&b.racine, &b.preparation] {
            fs::create_dir_all(d).map_err(disque)?;
        }
        // Ce qu'un import coupe a laisse ; un fichier encore pris attendra la prochaine fois.
        dossiers(&b.preparation)?.iter().for_each(|d| drop(fs::remove_dir_all(d)));
        for id in dossiers(&b.racine)? {
            for version in dossiers(&id)? {
                // Une fiche abimee ne se montre pas ; le profil qui en a besoin dit de reimporter.
                if let Some(p) = lire(&version.join(FICHE), FICHE_MAX).ok().and_then(|o| Some(Mod::nouveau(Manifeste::lire(&o).ok()?, &o)))
                    && b.place(&p) == version
                {
                    b.mods.push(p);
                }
            }
        }
        b.ranger();
        Ok(b)
    }

    /// Par id, la plus recente d'abord.
    pub fn mods(&self) -> &[Mod] {
        &self.mods
    }

    pub fn trouver(&self, id: &str, version: Version, empreinte: &Empreinte) -> Option<&Mod> {
        self.mods.iter().find(|p| p.manifeste.id == id && p.manifeste.version == version && p.empreinte == *empreinte)
    }

    pub fn versions(&self, id: &str) -> impl Iterator<Item = &Mod> {
        self.mods.iter().filter(move |p| p.manifeste.id == id)
    }

    fn ranger(&mut self) {
        self.mods.sort_by(|a, b| (&a.manifeste.id, Reverse(a.manifeste.version), a.empreinte).cmp(&(&b.manifeste.id, Reverse(b.manifeste.version), b.empreinte)));
    }

    fn place(&self, p: &Mod) -> PathBuf {
        self.racine.join(&p.manifeste.id).join(format!("{}-{}", p.manifeste.version, &p.empreinte.to_string()[..16]))
    }

    /// Un dossier deja deballe devient un mod de la bibliotheque, ou rien ne change. L'original n'est jamais touche ; rien n'est active.
    pub(crate) fn importer(&mut self, dossier: &Path, lecteur: Lecteur) -> Result<Mod, Refus> {
        if !fs::symlink_metadata(dossier).map_err(disque)?.is_dir() {
            return Err(faux("mod.dossier", "Choisis le dossier du mod, pas un fichier ni un raccourci."));
        }
        let trouves = parcourir(dossier, true, FICHIERS_MAX + 1, TOTAL_MAX)?;
        let (fiche, manifeste, sources) = if trouves.iter().any(|t| t.0 == FICHE) { avec_fiche(dossier, &trouves)? } else { sans_fiche(dossier, &trouves)? };
        let p = Mod::nouveau(manifeste, &fiche);
        let deja = self.trouver(&p.manifeste.id, p.manifeste.version, &p.empreinte).is_some();
        if deja && self.fichiers(&p).all(|f| f.is_ok()) {
            return Ok(p);
        }
        let prep = self.preparation.join(Id::tire().to_string());
        let pose = self.poser(&p, &fiche, dossier, &sources, &prep, lecteur);
        if pose.is_err() {
            let _ = self.disque.effacer(&prep);
        }
        pose?;
        if !deja {
            self.mods.push(p.clone());
            self.ranger();
        }
        Ok(p)
    }

    fn poser(&self, p: &Mod, fiche: &[u8], dossier: &Path, sources: &[String], prep: &Path, lecteur: Lecteur) -> Result<(), Refus> {
        self.disque.dossier(prep).map_err(disque)?;
        for (f, source) in p.manifeste.fichiers.iter().zip(sources) {
            // Ce qui est controle est ce qui est ecrit : l'original peut changer entre-temps.
            let octets = lire_exact(&dossier.join(source), f)?;
            controler(&p.manifeste, &f.chemin, &octets, lecteur)?;
            self.ecrire_dans(prep, &f.chemin, &octets)?;
        }
        self.disque.ecrire(&prep.join(FICHE), fiche).map_err(disque)?;
        let fin = self.place(p);
        self.disque.dossier(&self.racine.join(&p.manifeste.id)).map_err(disque)?;
        if fin.exists() {
            // La, mais abime : il s'ecarte, et s'efface a la prochaine ouverture.
            self.disque.renommer(&fin, &self.preparation.join(Id::tire().to_string())).map_err(disque)?;
        }
        self.disque.renommer(prep, &fin).map_err(disque)
    }

    pub(crate) fn ecrire_dans(&self, dossier: &Path, chemin: &str, octets: &[u8]) -> Result<(), Refus> {
        let fin = dossier.join(chemin);
        if let Some(d) = fin.parent().filter(|d| !d.exists()) {
            self.disque.dossier(d).map_err(disque)?;
        }
        self.disque.ecrire(&fin, octets).map_err(disque)
    }

    /// Les fichiers d'un mod, relus et compares a leur empreinte.
    pub(crate) fn fichiers<'a>(&'a self, p: &'a Mod) -> impl Iterator<Item = Result<(&'a str, Vec<u8>), Refus>> {
        let ici = self.place(p);
        p.manifeste.fichiers.iter().map(move |f| lire_exact(&ici.join(&f.chemin), f).map(|o| (f.chemin.as_str(), o)))
    }
}

fn dossiers(p: &Path) -> Result<Vec<PathBuf>, Refus> {
    Ok(fs::read_dir(p).map_err(disque)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect())
}

pub(crate) fn lire_exact(p: &Path, f: &Fichier) -> Result<Vec<u8>, Refus> {
    let abime = || faux("mod.abime", format!("« {} » est abîmé ou a été modifié : reprends le mod à sa source et importe-le de nouveau.", f.chemin));
    let octets = lire(p, f.octets).map_err(|_| abime())?;
    if octets.len() as u64 == f.octets && Empreinte::de(&octets) == f.empreinte { Ok(octets) } else { Err(abime()) }
}

type Reconnu = (Vec<u8>, Manifeste, Vec<String>);

/// Le dossier contient exactement ce que `mod.json` annonce, ni plus ni moins.
fn avec_fiche(dossier: &Path, trouves: &[(String, u64)]) -> Result<Reconnu, Refus> {
    let fiche = lire(&dossier.join(FICHE), FICHE_MAX).map_err(disque)?;
    let m = Manifeste::lire(&fiche)?;
    if m.inconnu() {
        return Err(faux("mod.fiche", "« inconnu. » est réservé aux mods arrivés sans mod.json."));
    }
    let la: BTreeMap<&str, u64> = trouves.iter().map(|(c, n)| (c.as_str(), *n)).collect();
    if let Some(f) = m.fichiers.iter().find(|f| !la.contains_key(f.chemin.as_str())) {
        return Err(faux("mod.incomplet", format!("Il manque « {} » dans ce dossier.", f.chemin)));
    }
    if let Some((c, _)) = trouves.iter().find(|(c, _)| c != FICHE && !m.fichiers.iter().any(|f| f.chemin == *c)) {
        return Err(faux("mod.en_trop", format!("« {} » n'est pas annoncé dans mod.json. Si c'est ton mod, scelle-le de nouveau.", court(c))));
    }
    let sources = m.fichiers.iter().map(|f| f.chemin.clone()).collect();
    Ok((fiche, m, sources))
}

/// Un greffon Script Hook VI sans `mod.json` : pris pour le solo, range comme son chargeur l'attend, marque « inconnu ». Rien d'autre n'est reconnu.
fn sans_fiche(dossier: &Path, trouves: &[(String, u64)]) -> Result<Reconnu, Refus> {
    let est_asi = |c: &str| c.to_ascii_lowercase().ends_with(".asi");
    let Some((asi, _)) = trouves.iter().find(|t| est_asi(&t.0)) else {
        return Err(faux("mod.format", "Format inconnu : ni mod.json, ni greffon Script Hook VI (.asi). HNH ne sait pas s'en servir."));
    };
    let nom = asi.rsplit('/').next().unwrap_or(asi);
    let nom = nom[..nom.len() - 4].to_owned();
    let cle: String = nom.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).take(40).collect();
    let id = Some(format!("{INCONNU}{cle}")).filter(|i| id_valide(i)).unwrap_or_else(|| format!("{INCONNU}greffon"));
    let mut fichiers = Vec::new();
    for (c, _) in trouves {
        let octets = lire(&dossier.join(c), FICHIER_MAX).map_err(|_| faux("mod.lourd", format!("« {} » est trop gros ou illisible.", court(c))))?;
        let c = c.strip_prefix("shvi/").unwrap_or(c);
        let chemin = if est_asi(c) && !c.contains('/') { format!("plugins/{c}") } else { c.to_owned() };
        fichiers.push(Fichier { chemin, octets: octets.len() as u64, empreinte: Empreinte::de(&octets) });
    }
    let m = Manifeste {
        id,
        nom: Some(nom).filter(|n| n.len() <= 48 && !n.trim().is_empty()).unwrap_or_else(|| "Greffon".into()),
        auteur: "Inconnu".into(),
        version: Version(0, 0, 0),
        api_mods: API_MODS,
        role: RoleMod::Commun,
        genre: GenreMod::Greffon,
        description: String::new(),
        licence: "Inconnue".into(),
        redistribuable: false,
        provenance: String::new(),
        dependances: Vec::new(),
        conflits: Vec::new(),
        ressources: Vec::new(),
        parametres: BTreeMap::new(),
        sauvegarde: 0,
        fichiers,
    };
    m.verifier()?;
    Ok((serde_json::to_vec_pretty(&m).expect("une fiche s'ecrit toujours"), m, trouves.iter().map(|t| t.0.clone()).collect()))
}

/// Ce que le fichier est vraiment, quel que soit son nom.
fn controler(m: &Manifeste, chemin: &str, octets: &[u8], lecteur: Lecteur) -> Result<(), Refus> {
    let programme = octets.starts_with(b"MZ");
    if chemin.to_ascii_lowercase().ends_with(".asi") {
        let porte = b"shvi_plugin_load";
        if !programme || !octets.windows(porte.len()).any(|w| w == porte) {
            return Err(faux("mod.autre_jeu", format!("« {chemin} » n'est pas fait pour Script Hook VI, il vient sans doute d'un autre jeu : HNH ne peut pas le charger.")));
        }
    } else if programme {
        return Err(faux("mod.programme", format!("« {chemin} » est un programme caché sous un autre nom.")));
    }
    if m.genre == GenreMod::Declaratif && chemin == CONTENU {
        let vraie = lecteur(octets)?;
        if vraie.id != m.id {
            return Err(faux("mod.fiche", "mod.json et contenu.json ne portent pas le même id."));
        }
        // Au role « hote », les invites ne l'auraient pas : il ne ferait jamais rien.
        if vraie.commune && m.role != RoleMod::Commun {
            return Err(faux("mod.portee", format!("Le contenu de « {} » change la partie pour tout le monde : son rôle doit être « commun ».", m.nom)));
        }
    }
    Ok(())
}

/// Pour un createur, dans son propre dossier : mesure ses fichiers et les annonce dans son `mod.json`.
pub fn sceller(dossier: &Path) -> Result<Manifeste, Refus> {
    let fiche = dossier.join(FICHE);
    let octets = lire(&fiche, FICHE_MAX).map_err(disque)?;
    let mut m: Manifeste = serde_json::from_slice(octets.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&octets)).map_err(|e| crate::manifeste::illisible(&e))?;
    m.fichiers = parcourir(dossier, true, FICHIERS_MAX + 1, TOTAL_MAX)?
        .into_iter()
        .filter(|(c, _)| c != FICHE && c != "mod.json.neuf")
        .map(|(chemin, _)| {
            let o = lire(&dossier.join(&chemin), FICHIER_MAX).map_err(disque)?;
            Ok(Fichier { chemin, octets: o.len() as u64, empreinte: Empreinte::de(&o) })
        })
        .collect::<Result<_, Refus>>()?;
    m.verifier()?;
    let (d, neuf) = (Disque::default(), dossier.join("mod.json.neuf"));
    d.ecrire(&neuf, &serde_json::to_vec_pretty(&m).expect("une fiche s'ecrit toujours")).map_err(disque)?;
    d.renommer(&neuf, &fiche).map_err(disque)?;
    Ok(m)
}
