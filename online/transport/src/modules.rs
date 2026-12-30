// SPDX-License-Identifier: GPL-3.0-or-later
//! L'assemblage : les modules qui tiennent l'etat partage, et le coffre de la campagne. Le seul endroit qui les connait tous.

use crate::copies::Copies;
use crate::ordre::maintenant;
use crate::reseau::salon::hote_du_code;
use hnh_apimods::{CONTENU_MAX, ModDeclaratif, Observations};
use hnh_campagne::{Coffre, ModuleCampagne};
use hnh_contrat::{Exigences, Faire, JoueurId, ModPret, Module, Ordre, Refus, Registre, ResumeCampagne, RoleMod, mods_de_la_partie, mods_permis};
use hnh_missions::{COLIS, Definition, ModuleMissions};
use hnh_mods::{GenreMod, Profils};
use hnh_monde::{ModuleMonde, RegleRecherche};
use hnh_social::{Avatar, Catalogue, ModuleSocial, Personnage};
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

const CATALOGUE_MAX: usize = 256 * 1024;

/// Ceux qui gardent leurs mods pendant une partie en ligne. Par defaut : la liste posee a la construction ; une autre, pour les essais.
#[derive(Clone, Copy)]
pub struct Permis(pub fn(&JoueurId) -> bool);

impl Default for Permis {
    fn default() -> Self {
        Self(mods_permis)
    }
}

#[derive(Default)]
pub struct Assemblage {
    pub permis: Permis,
    /// Le dossier de HNH Online, s'il est connu : les joueurs bloques y sont.
    pub racine: Option<PathBuf>,
    /// Le nom que les autres voient. Vide : « Joueur ».
    pub nom: String,
    /// La demande « avatar », a faire une fois dedans.
    pub avatar: Option<Value>,
    /// Chez un invite : les mods a presenter a la porte.
    pub mods: Vec<ModPret>,
    /// Deja restaure, si l'ordre reprend une campagne.
    pub registre: Registre,
    pub campagne: Option<ResumeCampagne>,
    /// Le coffre des campagnes ; chez un invite aussi, pour ses copies.
    pub copies: Option<Copies>,
    /// Chez l'hote : ou il voit chaque joueur, pour juger les defis des mods.
    pub vues: Vec<Observations>,
}

/// Les memes modules chez tous, sinon les etats ne se lisent pas d'un PC a l'autre.
pub fn assembler(racine: Option<&Path>, ordre: &Ordre, moi: JoueurId, permis: Permis) -> Result<Assemblage, Refus> {
    let social = racine.map(|r| r.join("social"));
    let personnage = social.as_deref().map(Personnage::lire).unwrap_or_default();
    let mut avatar = serde_json::to_value(personnage.avatar).ok().filter(|_| personnage.avatar != Avatar::default());
    if let Some(a) = &mut avatar {
        a["k"] = "avatar".into();
    }
    let (mods, defis) = mods(racine, ordre, &moi, permis)?;
    let mut modules: Vec<Box<dyn Module>> = vec![
        Box::new(ModuleCampagne::nouveau(moi)),
        Box::new(ModuleSocial::nouveau(ordre.regles.passif_permis, catalogue(social.as_deref()))),
        Box::new(ModuleMonde::nouveau(moi, RegleRecherche::ParJoueur)),
        Box::new(ModuleMissions::nouveau(vec![Definition::lire(COLIS)?])),
    ];
    modules.extend(defis.iter().filter_map(ModDeclaratif::module));
    let vues = defis.iter().map(ModDeclaratif::observations).collect();
    let mut a = Assemblage {
        permis, racine: racine.map(Path::to_owned), nom: personnage.nom, avatar, mods, registre: Registre::nouveau(modules), campagne: None, copies: None, vues,
    };
    let coffre = || Coffre::ouvrir(&racine.ok_or_else(sans_dossier)?.join("campagnes"), moi);
    match (ordre.faire, ordre.campagne) {
        (Faire::Creer, Some(id)) => {
            let coffre = coffre()?;
            let r = coffre.reprendre(id, &ordre.exigences, false, maintenant())?;
            a.registre.restaurer(&r.etat)?;
            a.campagne = Some(r.point.resume());
            a.copies = Some(Copies::nouvelles(coffre, moi, ordre.exigences.clone(), Some(id)));
        }
        (Faire::Creer, None) => {}
        // Un coffre en desordre n'empeche pas de jouer chez un ami : il n'aura pas sa copie, c'est tout.
        (Faire::Rejoindre, _) => a.copies = coffre().ok().map(|c| Copies::nouvelles(c, moi, ordre.exigences.clone(), None)),
    }
    Ok(a)
}

fn sans_dossier() -> Refus {
    Refus::nouveau("dossier.inconnu", "Le dossier de HNH Online est introuvable : relance depuis le launcher.")
}

fn lire(f: &Path, au_plus: usize) -> Option<String> {
    let mut texte = String::new();
    File::open(f).ok()?.take(au_plus as u64 + 1).read_to_string(&mut texte).ok()?;
    Some(texte)
}

/// Les personnages permis, une liste posee par HNH. Sans elle : l'apparence de repli, seule.
fn catalogue(social: Option<&Path>) -> Catalogue {
    let lu = social.and_then(|d| lire(&d.join("catalogue.json"), CATALOGUE_MAX)).and_then(|t| serde_json::from_str(&t).ok());
    lu.unwrap_or_else(|| Catalogue { modeles: [0].into(), ..Catalogue::default() })
}

/// Le profil actif, relu sur le disque : les mods qu'un invite presente a la porte, et les defis des mods communs. Une partie sans mods le relit
/// aussi : un mod commun reste actif ici la ferait diverger. Ce PC n'a jamais eu de profil : rien n'est ouvert.
fn mods(racine: Option<&Path>, ordre: &Ordre, moi: &JoueurId, Permis(permis): Permis) -> Result<(Vec<ModPret>, Vec<ModDeclaratif>), Refus> {
    let x: &Exigences = &ordre.exigences;
    let dossier = racine.map(|r| r.join("mods"));
    // L'ordre n'est qu'un fichier : ce que l'outil a verifie se verifie encore ici. Un mod personnel, dont la partie ne sait rien, compte.
    if !permis(moi) {
        let de_la_partie = if ordre.faire == Faire::Creer { &[][..] } else { x.mods.as_slice() };
        let hote_permis = || ordre.code.as_deref().is_some_and(|c| hote_du_code(c).is_ok_and(|h| permis(&h)));
        mods_de_la_partie(de_la_partie, !de_la_partie.is_empty() && hote_permis())?;
        if let Some(d) = dossier.as_deref().filter(|d| d.is_dir()) {
            Profils::ouvrir(d, &x.jeu, &x.hnh)?.sans_les_miens(de_la_partie)?;
        }
    }
    if x.mods.is_empty() && !dossier.as_ref().is_some_and(|d| d.join("profils").is_dir()) {
        return Ok(Default::default());
    }
    let profils = Profils::ouvrir(&dossier.ok_or_else(sans_dossier)?, &x.jeu, &x.hnh)?;
    if x.mods.is_empty() && profils.dossier_actif().is_none() {
        return Ok(Default::default());
    }
    let prets = match ordre.faire {
        Faire::Creer => profils.peut_heberger(x).map(|()| Vec::new())?,
        Faire::Rejoindre => profils.entrer(x)?,
    };
    let actif = profils.dossier_actif().unwrap_or_default();
    let mut defis = Vec::new();
    for c in profils.controler()?.mods {
        let commun = c.role == RoleMod::Commun && x.mods.iter().any(|m| m.id == c.id && m.empreinte == c.empreinte);
        if commun && c.genre == GenreMod::Declaratif {
            let illisible = || Refus::nouveau("mod.illisible", format!("Le mod « {} » est illisible : active de nouveau son profil.", c.nom));
            defis.push(ModDeclaratif::lire(&lire(&actif.join(&c.dossier).join("contenu.json"), CONTENU_MAX).ok_or_else(illisible)?)?);
        }
    }
    Ok((prets, defis))
}
