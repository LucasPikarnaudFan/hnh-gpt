// SPDX-License-Identifier: GPL-3.0-or-later
//! Chez l'hote : la porte, le jugement des demandes, les faits a tous, le rattrapage et le controle.
use crate::releve::Mot;
use crate::seau::Seau;
use crate::{DEBIT_CHAT, DEBIT_DEMANDES, DEBIT_JOUEUR, PLACE_GARDEE, Pair, Session, Sortie, annonce, envoyer, porte};
use hnh_contrat::{
    Contexte, Entree, Fait, FicheSession, Intention, JoueurId, Paquet, Participant, Rattrapage, Refus, Reponse, Role, mods_permis, nom_propre, sans_mods_a_lui,
};

/// Ceux qui attendent un oui a la porte, et combien de temps.
const FRAPPES_MAX: usize = 8;
const FRAPPE_VALABLE: u64 = 120_000;
/// Apres un non.
const REPIT: u64 = 60_000;
const READMIS: u64 = 2_000;
/// Un rattrapage plus long part en etat entier ; pas plus d'un par seconde et par joueur.
const RATTRAPAGE_MAX: usize = 256;
const RATTRAPAGE_REPIT: u64 = 1_000;
const CONTROLE: u64 = 5_000;
/// Un point de reprise tout de suite, puis un toutes les dix secondes au plus : une rafale de demandes ne fait pas ecrire le disque sans fin.
const POINT_REPIT: u64 = 10_000;

#[derive(Default)]
pub(crate) struct Points {
    dernier: Option<u64>,
    /// Un point est du, pour ce motif : il partira avec l'etat d'alors.
    attend: Option<String>,
}

impl Session {
    pub(crate) fn hote_recoit(&mut self, de: JoueurId, p: Paquet, ms: u64, s: &mut Vec<Sortie>) {
        match p {
            Paquet::Fiche(None) => self.montrer_la_fiche(de, s),
            Paquet::Entree(e) => self.frappe_recue(de, e, ms, s),
            _ if !self.present(&de) => {}
            Paquet::Adieu => {
                self.oublier(&de, true, ms, s);
                self.pairs.remove(&de);
                self.retirer(de, ms, s);
            }
            Paquet::Intention(i) => self.demande_recue(de, i, ms, s),
            Paquet::Rattraper { epoque, seq } => self.rattraper(de, epoque, seq, ms, s),
            Paquet::Message { groupe, texte, .. } => {
                // `de` est celui que prouve la liaison, jamais celui du message.
                let Some(texte) = porte::message(&texte) else { return };
                if self.pairs.get_mut(&de).is_some_and(|p| p.chat.prendre(DEBIT_CHAT, ms)) {
                    s.push(Sortie::Message { de, groupe, texte: texte.clone() });
                    self.relayer(de, groupe, &texte, s);
                }
            }
            // `campagne` lit les siens avant nous ; la releve est lue avant. Le reste, seul un hote le dit.
            Paquet::Releve(_) | Paquet::Campagne(_) | Paquet::Fiche(Some(_)) | Paquet::Attente | Paquet::Admis { .. } | Paquet::Ferme(_) | Paquet::Participants(_)
            | Paquet::Reponse(_) | Paquet::Fait(_) | Paquet::Etat(_) | Paquet::Controle { .. } => {}
        }
    }

    fn montrer_la_fiche(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        // Ni entre, ni membre de la campagne : ce que l'hote dit a tout le monde, rien de plus.
        let connu = self.inscrits.contains(&vers) || self.participants.iter().any(|p| p.id == vers);
        let fiche = self.fiche.as_ref().map(|f| {
            let mut f = if connu { f.clone() } else { f.avant_le_oui() };
            f.presents = self.participants.iter().filter(|p| p.present).count() as u8;
            Box::new(f)
        });
        s.push(envoyer(vers, Paquet::Fiche(fiche)));
    }

    fn frappe_recue(&mut self, de: JoueurId, e: Entree, ms: u64, s: &mut Vec<Sortie>) {
        let refus = if self.exclus.contains(&de) {
            Some(Refus::nouveau("exclu", "L'hôte t'a exclu de cette partie."))
        } else if self.refuses.get(&de).is_some_and(|t| ms < t + REPIT) {
            Some(Refus::nouveau("entree.refusee", "L'hôte a dit non. Réessaie dans une minute."))
        } else {
            // `de` est prouve par la liaison. Ses mods a lui, ceux que la partie ne demande pas, restent dehors.
            let sans_les_siens = |f: &FicheSession| if mods_permis(&de) { Ok(()) } else { sans_mods_a_lui(&f.exigences.mods, &e.mods) };
            self.fiche.as_ref().and_then(|f| porte::verifier(&f.exigences, &e).and_then(|()| sans_les_siens(f)).err())
        };
        if let Some(refus) = refus {
            return self.renvoyer(de, refus, ms, s);
        }
        // Un joueur coupe retrouve sa place sans rien redemander.
        if self.participants.iter().any(|p| p.id == de) {
            if !self.pairs.get(&de).is_some_and(|p| p.admis.is_some_and(|t| ms < t + READMIS)) {
                self.admettre(de, e, None, ms, s);
            }
            return;
        }
        let a_la_porte = self.pairs.values().filter(|p| p.frappe.is_some()).count();
        let pleine = self.pleine();
        let Some(pair) = self.pairs.get_mut(&de) else { return };
        if pair.frappe.is_some() {
            return;
        }
        if let Some(refus) = pleine {
            return self.fermer(de, refus, s);
        }
        if a_la_porte >= FRAPPES_MAX {
            return self.fermer(de, Refus::nouveau("porte.encombree", "Trop de monde à la porte. Réessaie plus tard."), s);
        }
        pair.frappe = Some((e.clone(), ms));
        s.push(envoyer(de, Paquet::Attente));
        s.push(Sortie::Demande { de, entree: e });
    }

    fn pleine(&self) -> Option<Refus> {
        let places = self.fiche.as_ref().map_or(0, |f| f.places as usize);
        (self.participants.len() >= places).then(|| Refus::nouveau("partie.pleine", "La partie est pleine."))
    }

    pub(crate) fn repondre_a_la_porte(&mut self, qui: JoueurId, oui: bool, role: Role, ms: u64, s: &mut Vec<Sortie>) {
        // Personne n'entre sans role.
        let role = if role == Role::Inconnu { Role::Invite } else { role };
        if let Some(p) = self.participants.iter_mut().find(|p| p.id == qui) {
            if oui && p.role != role {
                p.role = role;
                self.dire_la_liste(None, ms, s);
            }
            return;
        }
        let (pleine, peut_entrer) = (self.pleine(), self.peut_entrer(&qui, ms));
        let Some(pair) = self.pairs.get_mut(&qui) else { return };
        if oui && !peut_entrer && pair.frappe.is_some() {
            // Il entrera au premier battement ou la liste peut changer.
            if pair.accueil.replace(role).is_none() && self.pause_dite() {
                s.push(annonce("pause.porte", "La partie est en pause : il entrera dès qu'elle reprend."));
            }
            return;
        }
        pair.accueil = None;
        let Some((entree, _)) = pair.frappe.take() else { return };
        if !oui {
            self.refuses.insert(qui, ms);
            self.fermer(qui, Refus::nouveau("entree.refusee", "L'hôte n'a pas accepté."), s);
        } else if let Some(refus) = pleine {
            self.fermer(qui, refus, s);
        } else {
            self.admettre(qui, entree, Some(role), ms, s);
        }
    }

    /// Entrer, ou revenir a sa place : la fiche, puis l'etat entier.
    fn admettre(&mut self, qui: JoueurId, e: Entree, role: Option<Role>, ms: u64, s: &mut Vec<Sortie>) {
        let avant = self.participants.clone();
        let nom = nom_propre(&e.nom).unwrap_or_else(|_| "Joueur".into());
        let place = if let Some(p) = self.participants.iter_mut().find(|p| p.id == qui) {
            p.nom = nom;
            p.present = true;
            p.place
        } else {
            let place = (0..=u8::MAX).find(|n| !avant.iter().any(|p| p.place == *n)).unwrap_or(u8::MAX);
            self.participants.push(Participant { id: qui, place, nom, role: role.unwrap_or(Role::Invite), present: true });
            self.participants.sort_by_key(|p| p.place);
            place
        };
        if let Some(p) = self.pairs.get_mut(&qui) {
            (p.parti, p.frappe, p.servi, p.admis, p.mods) = (None, None, None, Some(ms), e.mods);
            (p.accord, p.vu_rev) = (None, 0);
            (p.paquets, p.demandes) = (Seau::plein(DEBIT_JOUEUR, ms), Seau::plein(DEBIT_DEMANDES, ms));
        }
        self.montrer_la_fiche(qui, s);
        self.preparer_successeur(qui, s);
        self.annoncer_liste(&avant, s);
        self.dire_la_liste(Some(qui), ms, s);
        s.push(envoyer(qui, Paquet::Admis { place, participants: self.participants.clone(), etat: Box::new(self.registre.instantane()) }));
        s.push(self.bat(qui, ms));
    }

    /// Un joueur dont la liaison vient de tomber : sa place l'attend.
    pub(crate) fn manquer(&mut self, qui: JoueurId, ms: u64, s: &mut Vec<Sortie>) {
        let avant = self.participants.clone();
        self.participants.iter_mut().filter(|p| p.id == qui).for_each(|p| p.present = false);
        self.pairs.entry(qui).or_insert_with(|| Pair::neuf(ms)).parti = Some(ms);
        self.annoncer_liste(&avant, s);
        self.oublier(&qui, false, ms, s);
        self.dire_la_liste(None, ms, s);
    }

    /// Dire pourquoi, couper, et rendre la place.
    pub(crate) fn renvoyer(&mut self, qui: JoueurId, refus: Refus, ms: u64, s: &mut Vec<Sortie>) {
        if self.pairs.get(&qui).is_some_and(|p| p.relie) {
            self.fermer(qui, refus, s);
        }
        self.oublier(&qui, false, ms, s);
        self.pairs.remove(&qui);
        self.retirer(qui, ms, s);
    }

    fn retirer(&mut self, qui: JoueurId, ms: u64, s: &mut Vec<Sortie>) {
        let avant = self.participants.clone();
        self.participants.retain(|p| p.id != qui || p.id == self.moi);
        if self.participants.len() != avant.len() {
            self.annoncer_liste(&avant, s);
            self.dire_la_liste(None, ms, s);
        }
    }

    /// La liste, puis sa version : jamais l'inverse, personne ne doit se croire plus a jour qu'il n'est.
    fn dire_la_liste(&mut self, sauf: Option<JoueurId>, ms: u64, s: &mut Vec<Sortie>) {
        self.liste_changee();
        for vers in self.autres().into_iter().filter(|q| Some(*q) != sauf) {
            s.push(envoyer(vers, Paquet::Participants(self.participants.clone())));
            s.push(self.bat(vers, ms));
        }
    }

    /// Les joueurs presents, sauf moi.
    pub(crate) fn autres(&self) -> Vec<JoueurId> {
        self.participants.iter().filter(|p| p.present && p.id != self.moi).map(|p| p.id).collect()
    }

    fn demande_recue(&mut self, de: JoueurId, i: Intention, ms: u64, s: &mut Vec<Sortie>) {
        if self.pairs.get_mut(&de).is_some_and(|p| p.demandes.prendre(DEBIT_DEMANDES, ms)) {
            self.juger(de, i, ms, s);
        } else {
            let refus = Refus::nouveau("intention.trop_vite", "Trop de demandes à la fois. Réessaie dans un instant.");
            s.push(envoyer(de, Paquet::Reponse(Reponse::Refuse { id: i.id, refus })));
        }
    }

    /// Une seule fois par intention. Les faits partent AVANT la reponse : qui a la reponse a les faits.
    pub(crate) fn juger(&mut self, de: JoueurId, i: Intention, ms: u64, s: &mut Vec<Sortie>) {
        if !self.peut_juger(ms) {
            return self.retenir(de, i, s);
        }
        let id = i.id;
        let ctx = Contexte { maintenant_ms: self.heure(ms), participants: &self.participants, hote: self.moi };
        let (reponse, faits) = self.registre.proposer(&ctx, &de, i);
        self.repandre(faits, ms, s);
        if de == self.moi {
            self.attendues.retain(|a| a.id != id);
            s.push(Sortie::Reponse(reponse));
        } else {
            s.push(envoyer(de, Paquet::Reponse(reponse)));
        }
    }

    /// Des faits neufs : chez moi, chez tous, puis sur le disque si l'un d'eux est un point de reprise.
    fn repandre(&mut self, faits: Vec<Fait>, ms: u64, s: &mut Vec<Sortie>) {
        for vers in self.autres() {
            envoyer_faits(vers, &faits, s);
        }
        if let Some(motif) = faits.iter().filter_map(Fait::enregistrer).next_back() {
            self.points.attend = Some(porte::phrase(motif, 80));
        }
        s.extend(faits.into_iter().map(Sortie::Applique));
        self.poser_le_point(ms, s);
    }

    fn poser_le_point(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        if self.points.dernier.is_some_and(|t| ms < t + POINT_REPIT) {
            return;
        }
        if let Some(motif) = self.points.attend.take() {
            self.points.dernier = Some(ms);
            s.push(Sortie::Enregistrer { motif, etat: Box::new(self.registre.instantane()) });
        }
    }

    fn rattraper(&mut self, vers: JoueurId, epoque: u64, seq: u64, ms: u64, s: &mut Vec<Sortie>) {
        let Some(p) = self.pairs.get_mut(&vers).filter(|p| p.servi.is_none_or(|t| ms >= t + RATTRAPAGE_REPIT)) else { return };
        p.servi = Some(ms);
        // Une autre epoque, ou plus loin que moi : l'etat entier (mon epoque n'est jamais zero).
        let connu = epoque == self.registre.epoque() && seq <= self.registre.seq();
        let suite = if connu { self.registre.rattraper(epoque, seq) } else { self.registre.rattraper(0, 0) };
        match suite {
            Rattrapage::Faits(faits) if faits.len() <= RATTRAPAGE_MAX => envoyer_faits(vers, &faits, s),
            Rattrapage::Faits(_) => s.push(envoyer(vers, Paquet::Etat(Box::new(self.registre.instantane())))),
            Rattrapage::Etat(e) => s.push(envoyer(vers, Paquet::Etat(Box::new(e)))),
        }
    }

    /// Un message du chat a tous les autres, signe par l'hote. `groupe` voyage avec lui : c'est `social` qui sait qui est du groupe.
    pub(crate) fn relayer(&self, de: JoueurId, groupe: bool, texte: &str, s: &mut Vec<Sortie>) {
        for vers in self.autres().into_iter().filter(|q| *q != de) {
            s.push(envoyer(vers, Paquet::Message { de: Some(de), groupe, texte: texte.to_owned() }));
        }
    }

    pub(crate) fn battre_hote(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        self.refuses.retain(|_, t| ms < *t + REPIT);
        let perimees: Vec<_> = self.pairs.iter().filter(|(_, p)| p.frappe.as_ref().is_some_and(|f| ms >= f.1 + FRAPPE_VALABLE)).map(|(q, _)| *q).collect();
        for q in perimees {
            self.fermer(q, Refus::nouveau("entree.sans_reponse", "L'hôte n'a pas répondu. Réessaie plus tard."), s);
        }
        self.battre_releve(ms, s);
        self.poser_le_point(ms, s);
        // Oublier quelqu'un change la moitie qu'il faut avoir : un a la fois, et jamais pendant une pause.
        let parti = self.pairs.iter().find(|(_, p)| p.parti.is_some_and(|t| ms >= t + PLACE_GARDEE)).map(|(q, _)| *q);
        if let Some(q) = parti.filter(|_| self.liste_libre(ms)) {
            // Relie sans avoir refrappe : il reste un visiteur.
            match self.pairs.get_mut(&q) {
                Some(p) if p.relie => p.parti = None,
                _ => drop(self.pairs.remove(&q)),
            }
            self.retirer(q, ms, s);
        }
        if self.peut_juger(ms) {
            self.battre_modules(ms, s);
            let acceptes: Vec<_> = self.pairs.iter().filter_map(|(q, p)| Some((*q, p.accueil?))).collect();
            acceptes.into_iter().for_each(|(q, role)| self.repondre_a_la_porte(q, true, role, ms, s));
        }
        if ms >= self.controle + CONTROLE {
            self.controle = ms;
            let a = self.autres();
            if !a.is_empty() {
                let (epoque, seq, empreinte) = (self.registre.epoque(), self.registre.seq(), self.registre.empreinte());
                s.extend(a.into_iter().map(|vers| envoyer(vers, Paquet::Controle { epoque, seq, empreinte })));
            }
        }
    }

    fn battre_modules(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        let avant = (self.registre.epoque(), self.registre.seq());
        let ctx = Contexte { maintenant_ms: self.heure(ms), participants: &self.participants, hote: self.moi };
        match self.registre.battre(&ctx) {
            Ok(faits) => self.repandre(faits, ms, s),
            Err(refus) => {
                // Un module en panne ne doit rien cacher : ce qui a quand meme ete applique part a tous.
                if let Rattrapage::Faits(faits) = self.registre.rattraper(avant.0, avant.1) {
                    self.repandre(faits, ms, s);
                }
                if self.panne != refus.code {
                    s.push(annonce("module.panne", format!("Une partie du jeu commun ne répond plus : {}", porte::phrase(&refus.texte, 120))));
                    self.panne = refus.code;
                }
            }
        }
    }
}

/// Plusieurs faits partent en lot : tout ou rien a l'arrivee, meme si la liaison casse au milieu.
fn envoyer_faits(vers: JoueurId, faits: &[Fait], s: &mut Vec<Sortie>) {
    if let [premier, .., dernier] = faits {
        s.push(envoyer(vers, Mot::Lot { premier: premier.seq, dernier: dernier.seq }.paquet()));
    }
    s.extend(faits.iter().map(|f| envoyer(vers, Paquet::Fait(f.clone()))));
}
