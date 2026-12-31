// SPDX-License-Identifier: GPL-3.0-or-later
//! Les commandes du launcher (CONTRAT.md, paragraphe 5). Chacune lit ou change un seul morceau, et rend du JSON.
use crate::racine::{Racine, disque};
use hnh_apimods::ModDeclaratif;
use hnh_campagne::{Coffre, Point};
use hnh_contrat::{
    Chemin, Empreinte, ExigenceMod, Exigences, Faire, FicheSession, Id, JoueurId, Ordre, Refus, ResumeCampagne, mods_de_la_partie, nom_propre,
};
use hnh_mods::{Changement, Portee, Profils, sceller};
use hnh_social::{Amis, Blocages, Catalogue, Personnage, bloquer, repere};
use liaison::club;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::Path;

/// Ce que chaque PC doit avoir en commun pour jouer ensemble.
const JEU: &str = "1";
const HNH: &str = env!("CARGO_PKG_VERSION");

/// La version que ce PC annonce : celle que le launcher donne ici, avec la marque de ses fichiers (« 1.17.0-3fa2b1c4 »). Sans launcher, celle de ce
/// programme. Deux versions differentes ne jouent pas ensemble.
fn hnh() -> String {
    edition(std::env::var("HNH_EDITION").ok())
}

/// Chiffres, petites lettres, « . » et « - », quarante au plus : c'est ce qu'une fiche de partie peut porter.
fn edition(dite: Option<String>) -> String {
    let permise = |c: char| c.is_ascii_digit() || c.is_ascii_lowercase() || c == '.' || c == '-';
    dite.filter(|v| (1..=40).contains(&v.len()) && v.chars().all(permise)).unwrap_or_else(|| HNH.to_owned())
}

pub struct Ici<'a> {
    pub racine: &'a Racine,
    /// La cle de cette installation : la liaison la garde, pas nous.
    pub moi: &'a dyn Fn(&Racine) -> Result<JoueurId, Refus>,
    /// Demande sa fiche a un hote : le reseau n'est touche que la.
    pub fiche: &'a dyn Fn(&str, Chemin, Option<&str>) -> Result<FicheSession, Refus>,
    /// L'hote que nomme un code : la liaison ne s'ouvre qu'avec lui.
    pub hote: &'a dyn Fn(&str) -> Result<JoueurId, Refus>,
    /// Qui garde ses mods pendant une partie en ligne.
    pub permis: &'a dyn Fn(&JoueurId) -> bool,
    pub secs: u64,
}

fn json_de(x: impl Serialize) -> Result<Value, Refus> {
    serde_json::to_value(x).map_err(|_| Refus::nouveau("interne", "Réponse impossible à écrire."))
}

/// Le champ `c` de la demande.
fn champ<T: DeserializeOwned>(d: &Value, c: &str) -> Result<T, Refus> {
    serde_json::from_value(d.get(c).cloned().unwrap_or(Value::Null)).map_err(|_| Refus::nouveau("demande.fausse", format!("« {c} » manque ou est mal écrit.")))
}

/// Les suites a montrer. Une suite gardee a part dit pourquoi dans son nom : le joueur le lit avant de la choisir.
fn branches(coffre: &Coffre, id: Id) -> Result<Vec<Value>, Refus> {
    Ok(coffre.branches(id)?.into_iter().filter(|b| !b.ecartee).map(|b| {
        let p = &b.pointe;
        let nom = b.a_part.as_ref().map_or_else(|| p.motif.clone(), |pourquoi| format!("{} (gardée à part : {pourquoi})", p.motif));
        json!({"id": p.id, "nom": nom, "enregistree": p.secs, "courante": b.courante, "par": p.membres.get(&p.par).map(|m| &m.nom), "a_part": b.a_part})
    }).collect())
}

/// Une campagne qui ne se reprend pas telle quelle se montre aussi : son nom d'apres un point intact, la raison a la place du dernier point, et les
/// suites a choisir. Ses points d'avant se restaurent.
fn a_reparer(coffre: &Coffre, id: Id, refus: &Refus) -> Value {
    let dernier = coffre.points(id).ok().and_then(|p| p.into_iter().next());
    let (nom, enregistree) = dernier.map_or_else(|| ("Campagne à réparer".to_owned(), 0), |p| (p.nom, p.secs));
    json!({
        "id": id, "nom": nom, "role": null, "membres": [], "point": refus.texte, "enregistree": enregistree, "copies": [],
        "branches": branches(coffre, id).unwrap_or_default(), "a_reparer": refus,
    })
}

impl Ici<'_> {
    fn moi(&self) -> Result<JoueurId, Refus> {
        (self.moi)(self.racine)
    }

    fn libre(&self) -> Result<bool, Refus> {
        Ok((self.permis)(&self.moi()?))
    }

    /// Les mods que la partie de ce code demande : seul l'hôte autorisé peut les proposer.
    fn suivre(&self, code: &str, demandes: &[ExigenceMod]) -> Result<(), Refus> {
        mods_de_la_partie(demandes, demandes.is_empty() || (self.permis)(&(self.hote)(code)?))
    }

    fn coffre(&self) -> Result<Coffre, Refus> {
        Coffre::ouvrir(&self.racine.sous("campagnes")?, self.moi()?)
    }

    fn profils(&self) -> Result<Profils, Refus> {
        Profils::ouvrir(&self.racine.sous("mods")?, JEU, &hnh())
    }

    /// Les personnages permis : une liste posee par HNH, jamais par un autre joueur. Absente : seulement l'apparence de repli.
    fn catalogue(&self) -> Result<Catalogue, Refus> {
        match std::fs::read(self.racine.sous("social")?.join("catalogue.json")) {
            Ok(o) => serde_json::from_slice(&o).map_err(|_| Refus::nouveau("catalogue.faux", "La liste des personnages est abîmée.")),
            Err(_) => Ok(Catalogue { modeles: [0].into(), ..Catalogue::default() }),
        }
    }

    pub fn faire(&self, commande: &str, d: Value) -> Result<Value, Refus> {
        let social = self.racine.sous("social")?;
        match commande {
            "moi" => {
                let id = self.moi()?;
                Ok(json!({"id": id, "repere": repere(&id), "nom": Personnage::lire(&social).nom}))
            }
            "moi-nommer" | "personnage" | "personnage-changer" => {
                let mut p = Personnage::lire(&social);
                if commande != "personnage" {
                    let o = d.as_object().ok_or_else(|| Refus::nouveau("demande.fausse", "Un objet est attendu."))?;
                    let mut avatar = json_de(p.avatar)?;
                    for (c, v) in o {
                        if c == "nom" { p.nom = champ(&d, "nom")? } else { avatar[c.as_str()] = v.clone() }
                    }
                    p.avatar = hnh_social::Avatar::lire(&avatar)?;
                    p.enregistrer(&social, &self.catalogue()?)?;
                }
                let mut r = json_de(p.avatar)?;
                r["nom"] = p.nom.into();
                Ok(r)
            }
            "amis" => {
                let (a, b) = (Amis::ouvrir(&social), Blocages::ouvrir(&social));
                (a.lisible()?, b.lisible()?);
                let liste = |t: Vec<(&JoueurId, &str)>| t.into_iter().map(|(id, nom)| json!({"id": id, "repere": repere(id), "nom": nom})).collect::<Vec<_>>();
                Ok(json!({"amis": liste(a.tous().collect()), "bloques": liste(b.tous().collect())}))
            }
            "ami-ajouter" | "ami-retirer" | "bloquer" | "debloquer" => {
                let (id, mut a, mut b) = (champ::<JoueurId>(&d, "id")?, Amis::ouvrir(&social), Blocages::ouvrir(&social));
                match commande {
                    "ami-ajouter" if id == self.moi()? => return Err(Refus::nouveau("ami.moi", "C'est ta propre identité.")),
                    // Son identifiant suffit : son vrai nom arrive quand il répond.
                    "ami-ajouter" => match champ::<Option<String>>(&d, "nom")?.filter(|n| !n.trim().is_empty()) {
                        Some(nom) => a.ajouter(id, &nom_propre(&nom)?)?,
                        None => a.ajouter(id, &club::nom_par_defaut(&id))?,
                    },
                    "ami-retirer" => {
                        a.retirer(&id)?;
                        club::ecarter(self.racine.chemin(), id);
                    }
                    "bloquer" => bloquer(&mut b, &mut a, id, champ::<Option<String>>(&d, "nom")?.as_deref().unwrap_or("Joueur bloqué"))?,
                    _ => b.retirer(&id)?,
                }
                self.faire("amis", Value::Null)
            }
            "fiche" => {
                let (code, chemin) = (champ::<String>(&d, "code")?, champ::<Option<Chemin>>(&d, "chemin")?.unwrap_or_default());
                // La meme regle que l'ordre : hors de ce PC, seulement apres le clic du joueur.
                if chemin != Chemin::CePc && champ::<Option<bool>>(&d, "accord")? != Some(true) {
                    return Err(Refus::nouveau("ordre.accord", "Jouer hors de ce PC demande ton accord dans le launcher."));
                }
                let f = (self.fiche)(&code, chemin, champ::<Option<String>>(&d, "relais")?.as_deref())?;
                self.suivre(&code, &f.exigences.mods)?;
                json_de(f)
            }
            c if c.starts_with("campagne") => self.campagne(c, &d),
            c if c.starts_with("profil") || c.starts_with("mod") || c.starts_with("exigences") => self.mods(c, &d),
            "ordre-creer" => self.ordre(Faire::Creer, d),
            // Le jeu s'est arrete d'un coup : la partie d'avant, sans son code ni celui qui l'a donne.
            "reprise" => Ok(match liaison::reprise::lire(self.racine.chemin()) {
                Some((o, age)) => json!({"possible": true, "faire": o.faire, "nom": o.nom, "places": o.places, "il_y_a_s": age}),
                None => json!({"possible": false}),
            }),
            "reprise-oublier" => {
                liaison::reprise::oublier(self.racine.chemin());
                Ok(json!({}))
            }
            "ordre-reprendre" => {
                let (mut o, _) = liaison::reprise::lire(self.racine.chemin()).ok_or_else(|| Refus::nouveau("reprise.absente", "Il n'y a plus de partie à reprendre."))?;
                o.reprise = true;
                // Le launcher a pu changer entre-temps : c'est la version d'aujourd'hui qui compte, l'hote la compare a la sienne.
                o.exigences.hnh = hnh();
                self.ordre(o.faire, json_de(&o)?)
            }
            "ordre-rejoindre" => self.ordre(Faire::Rejoindre, d),
            _ => Err(Refus::nouveau("commande.inconnue", "Cette version de HNH Online ne connaît pas cette commande.")),
        }
    }

    fn campagne(&self, commande: &str, d: &Value) -> Result<Value, Refus> {
        let (coffre, moi) = (self.coffre()?, self.moi()?);
        match commande {
            "campagnes" => {
                let mut r = Vec::new();
                for c in coffre.lister()? {
                    // Un souci sur l'une ne cache pas les autres, et se dit.
                    r.push(self.une_campagne(&coffre, &c, &moi).unwrap_or_else(|refus| a_reparer(&coffre, c.id, &refus)));
                }
                r.extend(coffre.a_reparer()?.into_iter().map(|(id, refus)| a_reparer(&coffre, id, &refus)));
                Ok(r.into())
            }
            "campagne-creer" => {
                let (nom, mods) = (champ::<String>(d, "nom")?, self.profils()?);
                let mon_nom = nom_propre(&Personnage::lire(&self.racine.sous("social")?).nom).map_err(|_| Refus::nouveau("nom.absent", "Choisis d'abord ton nom dans « Personnage »."))?;
                if !self.libre()? {
                    mods.sans_les_miens(&[])?;
                }
                let p = coffre.creer(&nom_propre(&nom)?, &mon_nom, &mods.exigences(mods.actif())?, self.secs)?;
                Ok(json!({"id": p.campagne}))
            }
            _ => {
                let id: Id = champ(d, "id")?;
                let point = |c: &str| champ::<Empreinte>(d, c);
                match commande {
                    "campagne-points" => {
                        let (points, a_part) = (coffre.points(id)?, coffre.a_part(id)?);
                        let motif = |p: &Point| if a_part.contains(&p.id) { format!("{} (gardé à part)", p.motif) } else { p.motif.clone() };
                        Ok(points.iter().map(|p| json!({"id": p.id, "motif": motif(p), "enregistree": p.secs, "mission": p.jalon})).collect::<Vec<_>>().into())
                    }
                    "campagne-restaurer" => Ok(json!({"point": coffre.restaurer(id, point("point")?, moi, self.secs)?.id})),
                    "campagne-branche" => Ok(json!({"point": coffre.choisir_branche(id, point("branche")?, moi)?.id})),
                    "campagne-role" => {
                        let quoi = json!({"k": "role", "joueur": champ::<JoueurId>(d, "joueur")?, "role": champ::<hnh_contrat::Role>(d, "role")?});
                        Ok(json!({"point": coffre.modifier(id, &quoi, self.secs)?.id}))
                    }
                    "campagne-exclure" => {
                        let quoi = json!({"k": "retirer", "joueur": champ::<JoueurId>(d, "joueur")?});
                        Ok(json!({"point": coffre.modifier(id, &quoi, self.secs)?.id}))
                    }
                    "campagne-membres" => Ok(coffre.courant(id)?.membres.iter()
                        .map(|(j, m)| json!({"id": j, "repere": repere(j), "nom": m.nom, "role": m.role, "moi": *j == moi})).collect::<Vec<_>>().into()),
                    _ => Err(Refus::nouveau("commande.inconnue", "Cette version de HNH Online ne connaît pas cette commande.")),
                }
            }
        }
    }

    fn une_campagne(&self, coffre: &Coffre, c: &ResumeCampagne, moi: &JoueurId) -> Result<Value, Refus> {
        let p = coffre.courant(c.id)?;
        let copies: Vec<_> = coffre.copies(c.id)?.into_iter().map(|k| json!({"nom": k.nom, "a_jour": k.a_jour})).collect();
        let mut o = json_de(c)?;
        o["role"] = json_de(p.membres.get(moi).map(|m| m.role))?;
        o["copies"] = copies.into();
        o["branches"] = branches(coffre, c.id)?.into();
        Ok(o)
    }

    fn mods(&self, commande: &str, d: &Value) -> Result<Value, Refus> {
        let mut p = self.profils()?;
        let nom = |c: &str| champ::<String>(d, c);
        match commande {
            "profils" => json_de(p.liste()),
            "profil-creer" => p.creer(&nom("nom")?, champ::<Option<String>>(d, "depuis")?.as_deref()).and_then(|()| json_de(p.liste())),
            "profil-renommer" => p.renommer(&nom("nom")?, &nom("neuf")?).and_then(|()| json_de(p.liste())),
            "profil-supprimer" => p.supprimer(&nom("nom")?).and_then(|()| json_de(p.liste())),
            "profil-activer" => p.activer(&nom("nom")?).and_then(|()| json_de(p.liste())),
            "profil-precedent" => Ok(json!({"nom": p.precedent()?})),
            "profil-exporter" => Ok(json!({"texte": p.exporter(&nom("nom")?)?})),
            "profil-importer" => Ok(json!({"nom": p.importer_texte(&nom("texte")?)?})),
            "profil-comparer" => json_de(p.comparer_profils(&nom("a")?, &nom("b")?)?),
            "mods" => json_de(p.bibliotheque().mods()),
            "mod-importer" => {
                let lecteur = |octets: &[u8]| {
                    let texte = std::str::from_utf8(octets).map_err(|_| Refus::nouveau("mod.faux", "Le contenu du mod est illisible."))?;
                    let m = ModDeclaratif::lire(texte)?;
                    Ok(Portee { id: m.id().to_owned(), commune: m.module().is_some() })
                };
                json_de(p.importer(Path::new(&nom("dossier")?), &lecteur)?)
            }
            "mod-sceller" => json_de(sceller(Path::new(&nom("dossier")?))?),
            "mod-regler" => {
                let (profil, id) = (nom("profil")?, nom("id")?);
                let mut o = d.as_object().cloned().unwrap_or_default();
                o.remove("profil");
                o.remove("id");
                let c: Changement = serde_json::from_value(o.into()).map_err(|_| Refus::nouveau("demande.fausse", "Réglage inconnu."))?;
                p.regler(&profil, &id, &c)?;
                json_de(p.liste())
            }
            "mod-verifier" => json_de(p.verifier(&nom("profil")?)?),
            "exigences-comparer" => json_de(p.comparer(&champ::<Exigences>(d, "exigences")?, &nom("profil")?)?),
            "exigences-preparer" => {
                let depuis = champ::<Option<String>>(d, "profil")?.unwrap_or_else(|| p.actif().to_owned());
                let x = champ::<Exigences>(d, "exigences")?;
                // La préparation concerne une arrivée, jamais le profil personnel de l'hôte.
                json_de(p.preparer_propre(&x, &depuis)?)
            }
            _ => Err(Refus::nouveau("commande.inconnue", "Cette version de HNH Online ne connaît pas cette commande.")),
        }
    }

    /// Verifie tout ce qui peut l'etre ici, puis ecrit l'ordre que le jeu lira une seule fois.
    fn ordre(&self, faire: Faire, d: Value) -> Result<Value, Refus> {
        let mut mods = self.profils()?;
        let avant = mods.actif().to_owned();
        let r = self.ordre_avec(&mut mods, faire, d);
        if r.is_err() && mods.actif() != avant {
            mods.activer(&avant)?;
        }
        r
    }

    fn ordre_avec(&self, mods: &mut Profils, faire: Faire, d: Value) -> Result<Value, Refus> {
        let profil: String = champ(&d, "profil")?;
        // Le jeu lit le profil actif : celui que le joueur vient de choisir le devient (l'ancien reste a un clic).
        if mods.actif() != profil {
            mods.activer(&profil)?;
        }
        let creer = faire == Faire::Creer;
        // La liste de l'hote, quand le launcher l'a (fiche).
        let demandees: Option<Exigences> = if creer { None } else { champ(&d, "exigences")? };
        if !creer || !self.libre()? {
            // Aucun mod a lui. Sans la liste de l'hote : aucun mod du tout.
            let de_la_partie = demandees.as_ref().map_or(&[][..], |x| x.mods.as_slice());
            self.suivre(champ::<Option<String>>(&d, "code")?.as_deref().unwrap_or_default(), de_la_partie)?;
            mods.sans_les_miens(de_la_partie)?;
        }
        let exigences = mods.exigences(&profil)?;
        let campagne: Option<Id> = champ(&d, "campagne")?;
        if !creer {
            // Relu sur le disque, contre la liste de l'hote, sinon contre la notre.
            mods.entrer(demandees.as_ref().unwrap_or(&exigences))?;
        } else {
            mods.peut_heberger(&exigences)?;
            if let Some(id) = campagne {
                let (p, moi) = (self.coffre()?.courant(id)?, self.moi()?);
                if !p.droits(&moi).heberger {
                    return Err(Refus::nouveau("campagne.droit", "Tu n'as pas le droit d'héberger cette campagne."));
                }
            }
        }
        let ou = |c: &str, defaut: Value| d.get(c).filter(|v| !v.is_null()).cloned().unwrap_or(defaut);
        let brut = json!({
            "v": 1, "faire": faire, "nom": ou("nom", "Partie".into()), "genre": ou("genre", "invitation".into()), "places": ou("places", 4.into()),
            "regles": ou("regles", json!(hnh_contrat::Regles::default())), "campagne": campagne, "code": ou("code", Value::Null),
            "profil": profil, "exigences": exigences, "chemin": ou("chemin", "ce_pc".into()), "relais": ou("relais", Value::Null),
            "accord": ou("accord", false.into()), "cree_a": self.secs, "reprise": ou("reprise", false.into()),
        });
        let o: Ordre = serde_json::from_value(brut).map_err(|_| Refus::nouveau("demande.fausse", "La partie demandée est mal écrite."))?;
        o.verifier(self.secs)?;
        let chemin = self.racine.poser("ordre.json", &serde_json::to_vec(&o).map_err(|e| disque(e.into()))?)?;
        Ok(json!({"ordre": chemin}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOI: JoueurId = JoueurId([7; 32]);
    /// L'hote des codes qui finissent par « -P ».
    const PERMIS: JoueurId = JoueurId([8; 32]);

    fn outil(d: &tempfile::TempDir) -> impl Fn(&str, Value) -> Result<Value, String> {
        outil_de(d, &[PERMIS])
    }

    fn outil_de(d: &tempfile::TempDir, liste: &'static [JoueurId]) -> impl Fn(&str, Value) -> Result<Value, String> {
        let racine = Racine::ouvrir(&d.path().join("en ligne")).unwrap();
        move |c, q| {
            // Le faux hote rend son nom de code et le chemin demande : l'essai voit ce qui serait parti.
            let fiche = |code: &str, c: Chemin, _: Option<&str>| {
                let convoi = json!({"id": "hnh.convoi", "nom": "Convoi", "role": "commun", "version": "1.0.0", "empreinte": Empreinte([1; 32]), "dependances": [],
                    "parametres": {}, "sauvegarde": 0, "redistribuable": true, "octets": 1});
                let mods = if code.contains("MODS") { json!([convoi]) } else { json!([]) };
                let exigences = json!({"jeu": JEU, "hnh": hnh(), "protocole": 1, "api_mods": "1.0.0", "mods": mods});
                let f = json!({"session": Id::tire(), "nom": code, "hote": format!("{c:?}"), "genre": "invitation", "places": 4, "presents": 1, "regles": hnh_contrat::Regles::default(), "campagne": null, "exigences": exigences});
                Ok(serde_json::from_value(f).unwrap())
            };
            let hote = |code: &str| Ok(if code.ends_with("-P") { PERMIS } else { JoueurId([9; 32]) });
            let permis = |j: &JoueurId| hnh_contrat::permis_dans(liste, j);
            Ici { racine: &racine, moi: &|_| Ok(MOI), fiche: &fiche, hote: &hote, permis: &permis, secs: 1_800_000_000 }.faire(c, q).map_err(|r| r.code)
        }
    }

    #[test]
    fn la_version_annoncee_est_celle_du_launcher_ou_celle_d_ici() {
        assert_eq!(edition(Some("1.17.0-3fa2b1c4".into())), "1.17.0-3fa2b1c4");
        for fausse in [None, Some(String::new()), Some("1.17.0 d'ici".into()), Some("..\\ordre".into()), Some("1.17.0-ABCD".into()), Some("1".repeat(41))] {
            assert_eq!(edition(fausse.clone()), env!("CARGO_PKG_VERSION"), "{fausse:?}");
        }
        assert_eq!(env!("CARGO_PKG_VERSION"), "1.17.0", "la version du launcher et celle de son service vont ensemble");
    }

    #[test]
    fn une_soiree_du_launcher_du_nom_a_l_ordre() {
        let d = tempfile::tempdir().unwrap();
        let f = outil(&d);
        assert_eq!(f("campagne-creer", json!({"nom": "La côte"})), Err("nom.absent".into()));
        assert_eq!(f("moi-nommer", json!({"nom": "Sam"})).unwrap()["nom"], "Sam");
        assert_eq!(f("moi", json!({})).unwrap()["nom"], "Sam");
        let id = f("campagne-creer", json!({"nom": "La côte"})).unwrap()["id"].clone();
        let c = f("campagnes", json!({})).unwrap();
        assert_eq!((&c[0]["nom"], &c[0]["role"]), (&json!("La côte"), &json!("proprietaire")));
        let points = f("campagne-points", json!({"id": id})).unwrap();
        assert!(points[0]["id"].is_string());
        let sans = f("profils", json!({})).unwrap()[0]["nom"].clone();
        let o = f("ordre-creer", json!({"campagne": id, "nom": "Ce soir", "genre": "amis", "places": 2, "profil": sans})).unwrap();
        let ecrit = std::fs::read_to_string(o["ordre"].as_str().unwrap()).unwrap();
        assert_eq!(Ordre::lire(&ecrit, 1_800_000_060).unwrap().places, 2);
        assert_eq!(f("ordre-creer", json!({"nom": "Ce soir", "profil": sans, "chemin": "direct"})), Err("ordre.accord".into()), "jamais sans le clic");
        assert_eq!(f("ordre-rejoindre", json!({"profil": sans})), Err("ordre.faux".into()));
        assert!(f("ordre-rejoindre", json!({"profil": sans, "code": "HNH1-ESSAI"})).is_ok());
    }

    #[test]
    fn une_campagne_abimee_se_montre_avec_sa_raison_et_se_restaure() {
        let d = tempfile::tempdir().unwrap();
        let f = outil(&d);
        f("moi-nommer", json!({"nom": "Sam"})).unwrap();
        f("campagne-creer", json!({"nom": "Intacte"})).unwrap();
        let id = f("campagne-creer", json!({"nom": "La côte"})).unwrap()["id"].clone();
        let depart = f("campagne-points", json!({"id": id})).unwrap()[0]["id"].clone();
        let fin = f("campagne-restaurer", json!({"id": id, "point": depart})).unwrap()["point"].clone();
        // Un octet change dans l'en-tete du dernier point.
        let fichier = d.path().join("en ligne").join("campagnes").join(id.as_str().unwrap()).join(format!("{}.point", fin.as_str().unwrap()));
        let mut o = std::fs::read(&fichier).unwrap();
        o[200] ^= 1;
        std::fs::write(&fichier, o).unwrap();
        let l = f("campagnes", json!({})).unwrap();
        assert_eq!(l.as_array().unwrap().len(), 2, "aucune ne disparait");
        let c = l.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap();
        assert_eq!((&c["nom"], &c["a_reparer"]["code"]), (&json!("La côte"), &json!("point.abime")));
        assert!(c["point"].as_str().unwrap().contains("abîmé"), "la raison se lit a la place du dernier point");
        // Le point d'avant ramene la campagne.
        f("campagne-restaurer", json!({"id": id, "point": depart})).unwrap();
        let l = f("campagnes", json!({})).unwrap();
        assert!(l.as_array().unwrap().iter().all(|c| c["a_reparer"].is_null() && c["role"] == "proprietaire"));
    }

    #[test]
    fn la_fiche_ne_part_hors_du_pc_qu_apres_l_accord() {
        let d = tempfile::tempdir().unwrap();
        let f = outil(&d);
        assert_eq!(f("fiche", json!({"code": "HNH1-A"})).unwrap()["hote"], "CePc", "sans chemin : ce PC seul");
        for accord in [json!(null), json!(false)] {
            assert_eq!(f("fiche", json!({"code": "HNH1-A", "chemin": "direct", "accord": accord})), Err("ordre.accord".into()));
        }
        assert_eq!(f("fiche", json!({"code": "HNH1-A", "chemin": "maison", "accord": true})).unwrap()["hote"], "Maison");
        assert_eq!(f("fiche", json!({"chemin": "ce_pc"})), Err("demande.fausse".into()));
        assert_eq!(f("fiche", json!({"code": "HNH1-A", "chemin": "tunnel", "accord": true})), Err("demande.fausse".into()));
    }

    #[test]
    fn un_mod_d_exemple_s_importe_s_active_et_se_retire() {
        let d = tempfile::tempdir().unwrap();
        let f = outil_de(&d, &[MOI]);
        for n in ["convoi", "lisibilite"] {
            assert_eq!(f("mod-importer", exemple(n)).unwrap()["id"], format!("hnh.{n}"));
        }
        f("profil-creer", json!({"nom": "Convoi du samedi"})).unwrap();
        for n in ["hnh.convoi", "hnh.lisibilite"] {
            f("mod-regler", json!({"profil": "Convoi du samedi", "id": n, "actif": true})).unwrap();
        }
        assert_eq!(f("mod-verifier", json!({"profil": "Convoi du samedi"})).unwrap(), json!([]));
        f("profil-activer", json!({"nom": "Convoi du samedi"})).unwrap();
        let texte = f("profil-exporter", json!({"nom": "Convoi du samedi"})).unwrap()["texte"].as_str().unwrap().to_owned();
        assert!(texte.contains("hnh.convoi") && !texte.contains(":\\\\"), "aucun chemin de ce PC");
        f("ordre-creer", json!({"nom": "Convoi", "profil": "Convoi du samedi"})).unwrap();
        let sans = f("profils", json!({})).unwrap().as_array().unwrap().iter().find(|p| p["sans_mods"] == true).unwrap()["nom"].clone();
        let ordre = f("ordre-creer", json!({"nom": "Convoi", "profil": "Convoi du samedi"})).unwrap()["ordre"].as_str().unwrap().to_owned();
        let hote = Ordre::lire(&std::fs::read_to_string(ordre).unwrap(), 1_800_000_000).unwrap().exigences;
        // Même profil, cette fois invité chez l'hôte autorisé du banc.
        let invite = outil(&d);
        let entrer = |p: &Value| invite("ordre-rejoindre", json!({"profil": p, "code": "HNH1-ESSAI-P", "exigences": hote}));
        assert_eq!(entrer(&sans), Err("exigences.non".into()), "sans le mod commun, on n'entre pas");
        assert!(f("profils", json!({})).unwrap().as_array().unwrap().iter().any(|p| p["nom"] == "Convoi du samedi" && p["actif"] == true), "un refus ne change rien");
        assert_eq!(entrer(&json!("Convoi du samedi")), Err("mods.coupes".into()), "le mod personnel ne suit pas le joueur");
        let pret = invite("exigences-preparer", json!({"exigences": hote, "profil": "Convoi du samedi"})).unwrap();
        assert_ne!(pret["profil"], "Convoi du samedi");
        assert!(entrer(&pret["profil"]).is_ok(), "le profil commun préparé convient");
        assert_eq!(f("profil-precedent", json!({})).unwrap()["nom"], "Convoi du samedi", "le profil initial reste disponible");
    }

    fn exemple(n: &str) -> Value {
        json!({"dossier": Path::new(env!("CARGO_MANIFEST_DIR")).join("../exemples").join(n).canonicalize().unwrap()})
    }

    /// Un essai par detour : creer, rejoindre, ne pas dire la liste, la remplir soi-meme, ajouter un mod personnel, garder ses mods en preparant.
    #[test]
    fn qui_n_est_pas_permis_joue_sans_ses_mods() {
        let d = tempfile::tempdir().unwrap();
        let (f, permis) = (outil(&d), outil_de(&d, &[MOI]));
        f("moi-nommer", json!({"nom": "Sam"})).unwrap();
        for n in ["convoi", "lisibilite"] {
            f("mod-importer", exemple(n)).unwrap();
        }
        for (profil, ids) in [("Commun", &["hnh.convoi"][..]), ("A moi", &["hnh.lisibilite"]), ("Les deux", &["hnh.convoi", "hnh.lisibilite"])] {
            f("profil-creer", json!({"nom": profil})).unwrap();
            for id in ids {
                f("mod-regler", json!({"profil": profil, "id": id, "actif": true})).unwrap();
            }
        }
        let actif = || f("profils", json!({})).unwrap().as_array().unwrap().iter().find(|p| p["actif"] == true).unwrap()["nom"].clone();
        let coupes = || Err("mods.coupes".to_owned());
        let ordre = permis("ordre-creer", json!({"profil": "Commun"})).unwrap()["ordre"].as_str().unwrap().to_owned();
        let avec = json!(Ordre::lire(&std::fs::read_to_string(ordre).unwrap(), 1_800_000_000).unwrap().exigences);
        let mut sans = avec.clone();
        sans["mods"] = json!([]);
        f("profil-activer", json!({"nom": "Sans mods"})).unwrap();

        for profil in ["Commun", "A moi", "Les deux"] {
            assert_eq!(f("ordre-creer", json!({"profil": profil})), coupes(), "{profil}");
            assert_eq!(f("ordre-rejoindre", json!({"profil": profil, "code": "HNH1-ESSAI-P", "exigences": sans})), coupes(), "{profil}");
            assert_eq!(f("ordre-rejoindre", json!({"profil": profil, "code": "HNH1-ESSAI-P"})), coupes(), "{profil} : la liste de l'hote n'est pas dite");
            assert_eq!(f("ordre-rejoindre", json!({"profil": profil, "code": "HNH1-ESSAI-AMI", "exigences": avec})), Err("mods.partie".into()), "{profil} : liste d'un autre");
            assert_eq!(actif(), "Sans mods", "un refus ne change rien");
        }
        assert_eq!(f("ordre-rejoindre", json!({"profil": "Les deux", "code": "HNH1-ESSAI-P", "exigences": avec})), coupes(), "un mod personnel en plus");
        assert!(f("ordre-rejoindre", json!({"profil": "Commun", "code": "HNH1-ESSAI-P", "exigences": avec})).is_ok(), "les mods de la partie, rien d'autre");
        assert!(f("ordre-creer", json!({"profil": "Sans mods"})).is_ok());
        for code in ["HNH1-ESSAI-AMI", "HNH1-ESSAI-P"] {
            assert!(f("ordre-rejoindre", json!({"profil": "Sans mods", "code": code, "exigences": sans})).is_ok(), "{code}");
        }

        // La fiche d'une partie : ses mods ne se suivent que chez un hote permis ; une partie sans mods est ouverte a tous.
        assert_eq!(f("fiche", json!({"code": "HNH1-MODS-AMI"})), Err("mods.partie".into()));
        assert!(f("fiche", json!({"code": "HNH1-MODS-P"})).is_ok() && f("fiche", json!({"code": "HNH1-ESSAI-AMI"})).is_ok());
        assert_eq!(permis("fiche", json!({"code": "HNH1-MODS-AMI"})), Err("mods.partie".into()));

        // Preparer : un profil propre, et le mien intact.
        let prepare = |x: &Value| f("exigences-preparer", json!({"exigences": x, "profil": "Les deux"})).unwrap()["profil"].clone();
        assert_eq!(prepare(&sans), "Sans mods");
        assert!(f("ordre-rejoindre", json!({"profil": prepare(&avec), "code": "HNH1-ESSAI-P", "exigences": avec})).is_ok());
        assert_eq!(permis("exigences-preparer", json!({"exigences": sans, "profil": "A moi"})).unwrap()["profil"], "Sans mods");
        f("profil-activer", json!({"nom": "A moi"})).unwrap();
        assert_eq!(f("campagne-creer", json!({"nom": "La côte"})), coupes());
        assert!(permis("campagne-creer", json!({"nom": "La côte"})).is_ok());
        assert_eq!(permis("ordre-rejoindre", json!({"profil": "Les deux", "code": "HNH1-ESSAI-AMI", "exigences": avec})), Err("mods.partie".into()));
        assert_eq!(permis("ordre-rejoindre", json!({"profil": "A moi", "code": "HNH1-ESSAI-AMI", "exigences": sans})), coupes());
        assert_eq!(permis("ordre-rejoindre", json!({"profil": "A moi", "code": "HNH1-ESSAI-AMI"})), coupes());
        assert_eq!(actif(), "A moi", "essai refusé, profil personnel intact");
        assert!(permis("ordre-rejoindre", json!({"profil": "Sans mods", "code": "HNH1-ESSAI-AMI", "exigences": sans})).is_ok());
        let personnel = permis("ordre-creer", json!({"profil": "A moi"})).unwrap();
        let texte = std::fs::read_to_string(personnel["ordre"].as_str().unwrap()).unwrap();
        assert!(Ordre::lire(&texte, 1_800_000_000).unwrap().exigences.mods.is_empty(), "rien de personnel n'est imposé à l'invité");
    }

    #[test]
    fn les_amis_les_blocages_et_les_refus() {
        let d = tempfile::tempdir().unwrap();
        let f = outil(&d);
        let ami = json!({"id": JoueurId([1; 32]), "nom": "Léa"});
        assert_eq!(f("ami-ajouter", ami.clone()).unwrap()["amis"][0]["nom"], "Léa");
        assert_eq!(f("ami-ajouter", json!({"id": MOI, "nom": "Moi"})), Err("ami.moi".into()));
        let r = f("bloquer", ami.clone()).unwrap();
        assert_eq!((r["amis"].as_array().unwrap().len(), r["bloques"].as_array().unwrap().len()), (0, 1));
        assert_eq!(f("debloquer", ami.clone()).unwrap()["bloques"], json!([]));
        // Son identifiant seul suffit ; un nom faux reste refusé. Retiré, il frappera dans le vide.
        for vide in [json!({"id": ami["id"]}), json!({"id": ami["id"], "nom": "  "})] {
            let r = f("ami-ajouter", vide).unwrap();
            assert_eq!(r["amis"][0]["nom"], format!("Joueur {}", r["amis"][0]["repere"].as_str().unwrap().to_uppercase()));
        }
        assert!(f("ami-ajouter", json!({"id": ami["id"], "nom": "a\u{202e}b"})).is_err());
        assert_eq!(f("ami-retirer", ami.clone()).unwrap()["amis"], json!([]));
        assert!(std::fs::read_to_string(d.path().join("en ligne").join("club").join("souvenirs.json")).unwrap().contains(ami["id"].as_str().unwrap()));
        for (c, q) in [("inconnue", json!({})), ("campagne-points", json!({"id": "zz"})), ("ami-ajouter", json!([])), ("mod-regler", json!({"profil": "a"}))] {
            assert!(f(c, q).is_err(), "{c}");
        }
    }

    /// Le jeu s'est arrete d'un coup : la partie d'avant se rouvre sans rien ressaisir, et sa reponse ne dit jamais le code.
    #[test]
    fn la_partie_d_avant_se_reprend() {
        let d = tempfile::tempdir().unwrap();
        let o = outil(&d);
        assert_eq!(o("reprise", Value::Null).unwrap(), json!({"possible": false}));
        assert_eq!(o("ordre-reprendre", Value::Null).unwrap_err(), "reprise.absente");
        o("moi-nommer", json!({"nom": "Lou"})).unwrap();
        let profil = o("profils", Value::Null).unwrap().as_array().unwrap().iter().find(|p| p["sans_mods"] == true).unwrap()["nom"].clone();
        let fichier = o("ordre-creer", json!({"profil": profil, "nom": "Partie de Lou", "genre": "code", "places": 3})).unwrap()["ordre"].as_str().unwrap().to_owned();
        let mut ordre: Ordre = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
        assert!(ordre.code.is_none() && !ordre.reprise);
        // Ce que le jeu garde pendant la partie.
        (ordre.code, ordre.cree_a) = (Some("HNH1SECRET".into()), 1_700_000_000);
        let racine = d.path().join("en ligne");
        std::fs::remove_file(&fichier).unwrap();
        assert!(liaison::reprise::garder(&racine, &ordre));
        let r = o("reprise", Value::Null).unwrap();
        assert_eq!((&r["possible"], &r["faire"], &r["nom"], &r["places"]), (&json!(true), &json!("creer"), &json!("Partie de Lou"), &json!(3)));
        assert!(r["il_y_a_s"].as_u64().unwrap() < 5 && !r.to_string().contains("HNH1"));
        let fichier = o("ordre-reprendre", Value::Null).unwrap()["ordre"].as_str().unwrap().to_owned();
        let repris: Ordre = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
        assert_eq!((repris.code.as_deref(), repris.cree_a, repris.places, repris.reprise), (Some("HNH1SECRET"), 1_800_000_000, 3, true));
        assert!(repris.verifier(1_800_000_000).is_ok());
        assert_eq!(o("reprise-oublier", Value::Null).unwrap(), json!({}));
        assert_eq!(o("reprise", Value::Null).unwrap(), json!({"possible": false}));
    }
}
