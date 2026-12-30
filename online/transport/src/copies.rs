// SPDX-License-Identifier: GPL-3.0-or-later
//! La campagne de ce soir sur le disque, et ses copies chez les amis. L'ami demande chaque morceau : une liaison lente n'est jamais
//! noyee, et rien ne s'ecrit chez lui sans qu'il soit entre dans la campagne. Ces mots passent dans `Paquet::Campagne`.

use crate::ordre::maintenant;
use data_encoding::BASE64;
use hnh_campagne::{Campagne, Coffre, FIN};
use hnh_contrat::{Empreinte, Exigences, Id, Instantane, JoueurId, Paquet, Refus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const MORCEAU: usize = 64 * 1024;
const POINT_MAX: usize = 8 * 1024 * 1024;
/// Le motif de la session quand l'hote d'ici a passe la main : la suite s'ecrira chez un autre.
const RELAIS: &str = "Passage de relais";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
enum Mot {
    /// De l'hote : ce point est plus neuf que le tien.
    Neuf { id: Id, point: Empreinte, octets: usize },
    /// De l'ami : la suite, a partir d'ici.
    Donne { point: Empreinte, a: usize },
    Morceau { point: Empreinte, a: usize, o: String },
    /// De l'ami : il est ecrit chez moi.
    Recu { id: Id, point: Empreinte },
}

impl Mot {
    fn paquet(&self) -> Paquet {
        Paquet::Campagne(serde_json::to_value(self).expect("un mot s'ecrit toujours"))
    }
}

/// Ce qui arrive de l'hote.
struct Arrivee {
    de: JoueurId,
    id: Id,
    point: Empreinte,
    octets: usize,
    la: Vec<u8>,
}

pub struct Copies {
    coffre: Coffre,
    moi: JoueurId,
    /// Ce qu'il faut pour jouer ce soir : ecrit dans chaque point.
    exigences: Exigences,
    /// La campagne que ce PC heberge en ce moment. Chez un ami : rien.
    chez_moi: Option<Id>,
    /// Un point neuf, ou un ami qui arrive : a annoncer.
    a_dire: bool,
    /// Ce que chaque ami a le droit de demander : ce point, a partir de cet octet. Chaque octet part une fois par annonce.
    promis: BTreeMap<JoueurId, (Empreinte, usize)>,
    octets: Option<(Empreinte, Vec<u8>)>,
    arrive: Option<Arrivee>,
    /// Le dernier point ecrit depuis que ce PC heberge.
    ecrit: Option<Empreinte>,
    /// Dans cette campagne, une suite vient peut-etre d'etre gardee a part ; et le joueur le sait deja.
    a_voir: Option<Id>,
    dit: bool,
}

impl Copies {
    pub fn nouvelles(coffre: Coffre, moi: JoueurId, exigences: Exigences, chez_moi: Option<Id>) -> Self {
        Self { coffre, moi, exigences, chez_moi, a_dire: true, promis: BTreeMap::new(), octets: None, arrive: None, ecrit: None, a_voir: None, dit: false }
    }

    /// L'hote a change : cette campagne est maintenant ici, ou plus.
    pub fn heberger(&mut self, chez_moi: Option<Id>) {
        (self.chez_moi, self.a_dire, self.arrive, self.ecrit) = (chez_moi, true, None, None);
        self.promis.clear();
    }

    /// Un point de reprise, chez l'hote seulement. Un invite qui perd son hote n'ecrit rien : il a deja la derniere copie, et s'il continue a part,
    /// c'est lui l'hote.
    pub fn enregistrer(&mut self, motif: &str, etat: &Instantane) -> Result<(), Refus> {
        let Some(id) = self.chez_moi else { return Ok(()) };
        // Je prends tout juste la suite : la campagne ne le dit pas encore, et le point s'ecrira avec le fait qui le dira.
        if Campagne::de(etat)?.hotes.is_some_and(|h| h.par != self.moi) {
            return Ok(());
        }
        let p = self.coffre.enregistrer(id, motif, etat, &self.exigences, maintenant())?;
        self.ecrit_ici(id, p.id);
        // La main passee, ou la soiree finie normalement : un membre qui a le droit d'heberger peut la rouvrir le lendemain, sa suite vaut la notre.
        // Apres une coupure, rien ne le dit : sa suite attend le choix du joueur.
        if motif == RELAIS || motif == FIN {
            self.coffre.confier(id)?;
        }
        Ok(())
    }

    /// Chez l'hote, a chaque battement : le point qui attendait son tour s'ecrit.
    pub fn battre(&mut self) -> Result<(), Refus> {
        if let Some(p) = self.coffre.battre(maintenant())? {
            self.ecrit_ici(p.campagne, p.id);
        }
        Ok(())
    }

    fn ecrit_ici(&mut self, id: Id, point: Empreinte) {
        if self.ecrit.is_none() {
            // Le premier point dit si toute la soiree s'ecrit a part (`Coffre::enregistrer`).
            self.a_voir = Some(id);
        }
        self.a_dire |= self.ecrit.replace(point) != Some(point);
    }

    /// Une suite gardee a part attend le choix du joueur : vrai une fois par partie, au plus.
    pub fn a_choisir(&mut self) -> bool {
        let Some(id) = self.a_voir.take().filter(|_| !self.dit) else { return false };
        self.dit = self.coffre.branches(id).is_ok_and(|l| l.iter().any(|b| b.a_part.is_some() && !b.ecartee));
        self.dit
    }

    /// Mon joueur dit oui a l'invitation dans la campagne de l'hote : sa premiere copie viendra de lui, de personne d'autre.
    pub fn accepter(&self, c: &Campagne, moi: &JoueurId, hote: JoueurId) -> Result<(), Refus> {
        match c.id.filter(|_| c.invitations.contains_key(moi)) {
            Some(id) => self.coffre.attendre(id, hote),
            None => Ok(()),
        }
    }

    /// Un ami n'a pas fini de recevoir ce qui lui est annonce.
    pub fn en_route(&self) -> bool {
        !self.promis.is_empty()
    }

    pub fn quelqu_un_arrive(&mut self) {
        self.a_dire = true;
    }

    /// Sa liaison est tombee : tout reprendra a l'annonce suivante.
    pub fn oublier(&mut self, qui: &JoueurId) {
        self.promis.remove(qui);
        self.arrive.take_if(|r| r.de == *qui);
    }

    /// Chez l'hote : a chaque ami relie qui n'a pas le dernier point, dire qu'il l'attend.
    pub fn annoncer(&mut self, la: &[JoueurId]) -> Result<Vec<(JoueurId, Paquet)>, Refus> {
        let Some(id) = self.chez_moi.filter(|_| std::mem::take(&mut self.a_dire)) else { return Ok(Vec::new()) };
        let en_retard: Vec<_> = self.coffre.copies(id)?.into_iter().filter(|c| !c.a_jour && la.contains(&c.joueur)).map(|c| c.joueur).collect();
        if en_retard.is_empty() {
            return Ok(Vec::new());
        }
        let point = self.coffre.courant(id)?.id;
        if self.octets.as_ref().is_none_or(|(p, _)| *p != point) {
            self.octets = Some((point, self.coffre.copie(id, point)?));
        }
        let octets = self.octets.as_ref().map_or(0, |(_, o)| o.len());
        let mut r = Vec::new();
        for ami in en_retard {
            // Deja en route : ne pas repartir de zero.
            if self.promis.get(&ami).is_none_or(|(p, _)| *p != point) {
                self.promis.insert(ami, (point, 0));
                r.push((ami, Mot::Neuf { id, point, octets }.paquet()));
            }
        }
        Ok(r)
    }

    /// Un mot de `de`, prouve par la liaison ; `hote` : c'est l'hote de ce soir ; `ce_soir` : la campagne de cette partie, la seule dont il a le
    /// droit d'envoyer une copie. Rend la reponse a lui faire. Un mot de travers est ignore.
    pub fn recevoir(&mut self, de: JoueurId, hote: bool, ce_soir: Option<Id>, mot: Value) -> Result<Option<Paquet>, Refus> {
        let Ok(mot) = serde_json::from_value::<Mot>(mot) else { return Ok(None) };
        let reponse = match mot {
            Mot::Neuf { id, point, octets } if hote && Some(id) == ce_soir && (1..=POINT_MAX).contains(&octets) => {
                match self.coffre.courant(id) {
                    Ok(p) if p.id == point => return Ok(Some(Mot::Recu { id, point }.paquet())),
                    // Ce joueur n'est jamais entre dans cette campagne.
                    Err(e) if e.code == "campagne.absente" => return Ok(None),
                    _ => {}
                }
                self.arrive = Some(Arrivee { de, id, point, octets, la: Vec::new() });
                Mot::Donne { point, a: 0 }
            }
            Mot::Morceau { point, a, o } if hote => {
                let Some(mut r) = self.arrive.take_if(|r| r.de == de && r.point == point && r.la.len() == a) else { return Ok(None) };
                let fausse = || Refus::nouveau("copie.fausse", "La copie de la campagne est arrivée abîmée : elle n'a pas été gardée.");
                r.la.extend(BASE64.decode(o.as_bytes()).ok().filter(|o| (1..=MORCEAU).contains(&o.len())).ok_or_else(fausse)?);
                if r.la.len() > r.octets {
                    return Err(fausse());
                }
                if r.la.len() < r.octets {
                    let a = r.la.len();
                    self.arrive = Some(r);
                    Mot::Donne { point, a }
                } else {
                    // Le coffre ne croit rien : il relit tout, et verifie que `de` avait le droit.
                    let point = self.coffre.recevoir_copie(&r.la, de)?.id;
                    self.a_voir = Some(r.id);
                    Mot::Recu { id: r.id, point }
                }
            }
            Mot::Donne { point, a } => {
                let (Some(du), Some((p, octets))) = (self.promis.get_mut(&de), &self.octets) else { return Ok(None) };
                if *du != (point, a) || *p != point || a >= octets.len() {
                    return Ok(None);
                }
                let morceau = &octets[a..octets.len().min(a + MORCEAU)];
                du.1 += morceau.len();
                Mot::Morceau { point, a, o: BASE64.encode(morceau) }
            }
            Mot::Recu { id, point } => {
                if self.chez_moi == Some(id) && self.promis.get(&de).is_some_and(|(p, _)| *p == point) {
                    self.promis.remove(&de);
                    self.coffre.confirmer_copie(id, point, de)?;
                }
                return Ok(None);
            }
            Mot::Neuf { .. } | Mot::Morceau { .. } => return Ok(None),
        };
        Ok(Some(reponse.paquet()))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_contrat::{PROTOCOLE, Role, Version};

    fn exigences() -> Exigences {
        Exigences { jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() }
    }

    /// L'hote et son ami, deux dossiers. L'ami est membre de la campagne, et le point le dit. Rend aussi la campagne d'avant son oui.
    fn deux(d: &std::path::Path) -> (Copies, Copies, JoueurId, JoueurId, Campagne) {
        let (a, b) = (JoueurId([1; 32]), JoueurId([2; 32]));
        let coffre = Coffre::ouvrir(&d.join("a"), a).unwrap();
        let p = coffre.creer("Nos soirées", "A", &exigences(), 1).unwrap();
        let id = p.campagne;
        let r = coffre.reprendre(id, &exigences(), false, 2).unwrap();
        let mut registre = hnh_contrat::Registre::nouveau(vec![Box::new(hnh_campagne::ModuleCampagne::nouveau(a))]);
        registre.restaurer(&r.etat).unwrap();
        registre.ouvrir_epoque(r.etat.epoque + 1).unwrap();
        let tous = [(a, 0, "A"), (b, 1, "B")].map(|(id, place, nom)| hnh_contrat::Participant { id, place, nom: nom.into(), role: Role::Membre, present: true });
        let ctx = hnh_contrat::Contexte { maintenant_ms: 0, participants: &tous, hote: a };
        let mut invite = Campagne::default();
        for (de, quoi) in [(a, serde_json::json!({"k": "inviter", "joueur": b, "nom": "B", "role": "membre"})), (b, serde_json::json!({"k": "accepter"}))] {
            invite = Campagne::de(&registre.instantane()).unwrap();
            let i = hnh_contrat::Intention { id: Id::tire(), module: "campagne".into(), quoi };
            assert_eq!(registre.proposer(&ctx, &de, i).1.len(), 1);
        }
        assert!(Campagne::de(&registre.instantane()).unwrap().droits(&b).heberger);
        let mut chez_a = Copies::nouvelles(coffre, a, exigences(), Some(id));
        chez_a.enregistrer("Membres modifiés", &registre.instantane()).unwrap();
        (chez_a, Copies::nouvelles(Coffre::ouvrir(&d.join("b"), b).unwrap(), b, exigences(), None), a, b, invite)
    }
    fn mot(p: Paquet) -> Value {
        let Paquet::Campagne(v) = p else { panic!("{p:?}") };
        v
    }

    #[test]
    fn la_copie_arrive_et_se_confirme() {
        let d = tempfile::tempdir().unwrap();
        let (mut chez_a, mut chez_b, a, b, invite) = deux(d.path());
        let id = invite.id.unwrap();
        let soir = Some(id);
        let neuf = |c: &mut Copies| c.annoncer(&[b]).unwrap().pop().map(|(qui, p)| (assert_eq!(qui, b), mot(p)).1);
        let annonce = neuf(&mut chez_a).unwrap();
        assert!(neuf(&mut chez_a).is_none(), "une fois par point");
        // Il n'a pas encore dit oui a cette campagne : rien ne s'ecrit chez lui.
        assert_eq!(chez_b.recevoir(a, true, soir, annonce.clone()).unwrap(), None);
        chez_b.accepter(&Campagne { invitations: BTreeMap::new(), ..invite.clone() }, &b, a).unwrap();
        assert_eq!(chez_b.recevoir(a, true, soir, annonce.clone()).unwrap(), None, "oui a rien");
        chez_b.accepter(&invite, &b, a).unwrap();
        assert_eq!(chez_b.recevoir(a, false, soir, annonce.clone()).unwrap(), None, "seul l'hote annonce");
        assert_eq!(chez_b.recevoir(a, true, None, annonce.clone()).unwrap(), None, "la campagne de ce soir, et elle seule");
        let mut p = chez_b.recevoir(a, true, soir, annonce).unwrap();
        let mut tours = 0;
        loop {
            let Some(q) = p else { break };
            p = chez_a.recevoir(b, false, None, mot(q)).unwrap();
            let Some(q) = p else { break };
            p = chez_b.recevoir(a, true, soir, mot(q)).unwrap();
            tours += 1;
        }
        assert!(tours >= 1 && !chez_a.en_route());
        assert_eq!(chez_b.coffre.lister().unwrap().len(), 1);
        assert!(chez_a.coffre.copies(id).unwrap().iter().all(|c| c.joueur == b && c.a_jour));
        chez_a.quelqu_un_arrive();
        assert!(neuf(&mut chez_a).is_none(), "il l'a deja");
    }

    /// Tout le chemin d'une copie, de l'annonce a la confirmation.
    fn copier(de: &mut Copies, vers: &mut Copies, id: Id) {
        let (hote, ami) = (de.moi, vers.moi);
        let mut p = de.annoncer(&[ami]).unwrap().pop().map(|(_, p)| p);
        while let Some(q) = p {
            let Some(r) = vers.recevoir(hote, true, Some(id), mot(q)).unwrap() else { break };
            p = de.recevoir(ami, false, None, mot(r)).unwrap();
        }
    }

    /// L'hote a passe la main, ou fini sa soiree : la suite de l'ami devient la sienne toute seule. Sinon elle attend son choix, et cela se dit une fois.
    #[test]
    fn la_suite_d_un_ami_devient_la_mienne_si_je_lui_ai_passe_la_main() {
        for motif in [Some(RELAIS), Some(FIN), None] {
            let d = tempfile::tempdir().unwrap();
            let (mut chez_a, mut chez_b, a, b, invite) = deux(d.path());
            let id = invite.id.unwrap();
            chez_b.accepter(&invite, &b, a).unwrap();
            copier(&mut chez_a, &mut chez_b, id);
            let mien = chez_a.coffre.courant(id).unwrap().id;
            if let Some(motif) = motif {
                let etat = chez_a.coffre.lire(id, mien).unwrap().etat;
                chez_a.enregistrer(motif, &etat).unwrap();
            }
            chez_a.heberger(None);
            let mut etat = chez_b.coffre.reprendre(id, &exigences(), false, maintenant()).unwrap().etat;
            etat.seq += 1;
            etat.modules.get_mut("campagne").unwrap().etat["commun"]["argent"] = 5.into();
            chez_b.heberger(Some(id));
            chez_b.enregistrer("mission réussie", &etat).unwrap();
            copier(&mut chez_b, &mut chez_a, id);
            let (ici, la) = (chez_a.coffre.courant(id).unwrap().id, chez_b.coffre.courant(id).unwrap().id);
            assert_ne!(mien, la);
            assert_eq!((ici, chez_a.a_choisir(), chez_a.a_choisir()), if motif.is_some() { (la, false, false) } else { (mien, true, false) });
        }
    }

    /// La preuve G2 de la relecture, retournee : qui n'heberge plus n'ecrit plus dans sa campagne ce qu'un autre lui dit.
    #[test]
    fn qui_n_heberge_plus_n_ecrit_plus() {
        let d = tempfile::tempdir().unwrap();
        let (mut chez_a, _, _, b, c) = deux(d.path());
        let id = c.id.unwrap();
        let avant = chez_a.coffre.courant(id).unwrap().id;
        let mut etat = chez_a.coffre.lire(id, avant).unwrap().etat;
        etat.seq += 1;
        etat.modules.get_mut("campagne").unwrap().etat["commun"]["argent"] = 1.into();
        chez_a.heberger(None);
        chez_a.enregistrer("Fin de partie", &etat).unwrap();
        assert_eq!(chez_a.coffre.courant(id).unwrap().id, avant, "il n'heberge plus");
        chez_a.heberger(Some(id));
        etat.modules.get_mut("campagne").unwrap().etat["hotes"]["par"] = serde_json::json!(b);
        chez_a.enregistrer("Fin de partie", &etat).unwrap();
        assert_eq!(chez_a.coffre.courant(id).unwrap().id, avant, "cet etat est celui d'un autre hote");
    }

    #[test]
    fn rien_pour_qui_n_est_pas_membre() {
        let d = tempfile::tempdir().unwrap();
        let (mut chez_a, _, _, b, _) = deux(d.path());
        let inconnu = JoueurId([9; 32]);
        assert!(chez_a.annoncer(&[inconnu]).unwrap().is_empty());
        chez_a.quelqu_un_arrive();
        let (_, neuf) = chez_a.annoncer(&[b]).unwrap().pop().unwrap();
        let point = mot(neuf)["point"].clone();
        let donne = |a: usize| serde_json::json!({"k": "donne", "point": point, "a": a});
        assert_eq!(chez_a.recevoir(inconnu, false, None, donne(0)).unwrap(), None);
        assert_eq!(chez_a.recevoir(b, false, None, donne(7)).unwrap(), None, "pas dans l'ordre");
        assert!(chez_a.recevoir(b, false, None, donne(0)).unwrap().is_some());
        assert_eq!(chez_a.recevoir(b, false, None, donne(0)).unwrap(), None, "chaque octet part une fois");
        for faux in [serde_json::json!(null), serde_json::json!({"k": "rien"}), serde_json::json!({"k": "donne", "a": -1})] {
            assert_eq!(chez_a.recevoir(b, false, None, faux).unwrap(), None);
        }
    }
}
