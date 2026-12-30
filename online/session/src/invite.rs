// SPDX-License-Identifier: GPL-3.0-or-later
//! Chez un invite : entrer, suivre les faits, se rattraper, voir une divergence, attendre un hote qui ne repond plus.
use crate::{Etat, Session, Sortie, annonce, envoyer, porte};
use hnh_contrat::{Fait, Instantane, JoueurId, Paquet, Participant, Refus, Reponse, Suite};
use std::collections::BTreeSet;

/// Redemander la suite, au plus toutes les deux secondes.
const REDEMANDE: u64 = 2_000;
/// Un lot plus long s'applique par morceaux.
const LOT_MAX: usize = 1_024;
/// La meme divergence ne se redit pas avant une minute.
const DIVERGENCE_REDITE: u64 = 60_000;
/// Au-dela, un numero est faux : aucun calcul ne peut deborder.
const NUMERO_MAX: u64 = 1 << 53;

/// Ou en est ce PC par rapport a l'hote.
#[derive(Default)]
pub(crate) struct Suivi {
    /// Des faits qui vont ensemble, en cours de reception : le dernier numero attendu.
    lot: Option<(u64, Vec<Fait>)>,
    /// La suite est demandee depuis.
    demande: Option<u64>,
    /// Il faut l'etat entier, la suite des faits ne suffit plus.
    tout: bool,
    /// Mon etat ne suit plus : le module dont un fait n'est pas passe, ou rien si c'est l'empreinte qui differe.
    diverge: Option<String>,
    dite: Option<(String, u64)>,
}

impl Session {
    pub(crate) fn invite_recoit(&mut self, de: JoueurId, p: Paquet, ms: u64, s: &mut Vec<Sortie>) {
        if de != self.hote {
            match p {
                // Il me croit l'hote : lui dire qui l'est.
                Paquet::Entree(_) => self.renseigner(de, s),
                _ => {}
            }
            return;
        }
        match p {
            Paquet::Fiche(Some(f)) if f.exigences.mods.len() <= porte::MODS_MAX => self.fiche = Some(*f),
            Paquet::Attente => {
                self.etat = Etat::Porte;
                s.push(annonce("entree.attente", "On attend que l'hôte te laisse entrer."));
            }
            // J'ai donne ma voix depuis : a lui de rouvrir son epoque, ou de s'effacer.
            Paquet::Admis { etat, .. } if !self.peut_suivre(etat.epoque) => self.dire_ma_perte(de, s),
            Paquet::Admis { participants, etat, .. } => self.entrer(participants, &etat, ms, s),
            Paquet::Ferme(refus) => {
                s.push(annonce(&porte::phrase(&refus.code, 40), porte::phrase(&refus.texte, 300)));
                s.push(Sortie::Fermer { vers: de, refus });
                self.etat = Etat::Fini;
            }
            Paquet::Adieu if self.etat != Etat::Porte => self.perdre_hote(true, ms, s),
            _ if self.etat != Etat::Dedans => {}
            Paquet::Participants(l) => {
                if let Some(l) = porte::liste(l, &self.moi, &self.hote) {
                    let avant = std::mem::replace(&mut self.participants, l);
                    self.connaitre();
                    self.annoncer_liste(&avant, s);
                }
            }
            Paquet::Reponse(r) => self.reponse_recue(r, s),
            Paquet::Fait(f) => self.fait_recu(f, ms, s),
            Paquet::Etat(e) => {
                if (e.epoque, e.seq) >= (self.registre.epoque(), self.registre.seq()) {
                    self.prendre_etat(&e, ms, s);
                }
            }
            Paquet::Controle { epoque, seq, empreinte } => {
                let ici = (self.registre.epoque(), self.registre.seq());
                if (epoque, seq) == ici {
                    if self.registre.empreinte() != empreinte {
                        (self.suivi.diverge, self.suivi.tout) = (Some(String::new()), true);
                        self.redemander(ms, s);
                    }
                } else if (epoque, seq) > ici {
                    self.redemander(ms, s);
                }
            }
            Paquet::Message { de: Some(auteur), groupe, texte } => {
                if let Some(texte) = porte::message(&texte).filter(|_| auteur != self.moi && self.participants.iter().any(|p| p.id == auteur)) {
                    s.push(Sortie::Message { de: auteur, groupe, texte });
                }
            }
            // `campagne` lit les siens avant nous ; la releve est lue avant. Le reste, un hote ne le dit pas.
            Paquet::Releve(_) | Paquet::Campagne(_) | Paquet::Adieu | Paquet::Fiche(_) | Paquet::Entree(_) | Paquet::Intention(_) | Paquet::Rattraper { .. } | Paquet::Message { de: None, .. } => {}
        }
    }

    /// L'hote m'a laisse entrer, ou je retrouve ma place.
    fn entrer(&mut self, participants: Vec<Participant>, etat: &Instantane, ms: u64, s: &mut Vec<Sortie>) {
        let Some(l) = porte::liste(participants, &self.moi, &self.hote) else {
            return self.sortir(Refus::nouveau("hote.faux", "L'hôte envoie une liste de joueurs illisible."), s);
        };
        let (ici, meme) = ((self.registre.epoque(), self.registre.seq()), self.meme_hote());
        let avant = std::mem::replace(&mut self.participants, l);
        self.connaitre();
        let deja = std::mem::replace(&mut self.etat, Etat::Dedans) == Etat::Dedans;
        let lignee = self.hote_retrouve(etat.epoque, avant.is_empty(), ms);
        self.suivi = Suivi { dite: self.suivi.dite.take(), ..Suivi::default() };
        if !self.prendre_etat(etat, ms, s) {
            return;
        }
        if avant.is_empty() {
            s.push(annonce("entree.faite", "Tu es dans la partie."));
        } else if deja && ici.0 == etat.epoque {
            // La reponse a une seconde frappe : rien de neuf.
        } else if meme || ici.0 == etat.epoque {
            s.push(annonce("hote.revenu", "L'hôte est de retour : la partie reprend."));
        } else {
            s.push(annonce("releve.faite", format!("{} est maintenant l'hôte. La partie reprend.", self.nom(&self.hote))));
        }
        if !avant.is_empty() {
            self.annoncer_liste(&avant, s);
        }
        // Ce que j'avais vu et que le nouvel hote n'avait pas recu : le dire, jamais le taire.
        if ici.1 > 0 && ici.0 != etat.epoque {
            match lignee.iter().find(|l| l.0 == ici.0).map(|l| ici.1.saturating_sub(l.1)) {
                Some(0) => {}
                Some(n) => s.push(annonce("releve.perte", format!("Les dernières actions d'avant la coupure ({n}) n'ont pas pu être gardées : la partie repart d'un peu plus tôt."))),
                None => s.push(annonce("releve.perte", "La partie a continué sans toi : une partie de ce que tu avais vu en dernier n'y est peut-être pas.")),
            }
        }
        // Deja dedans : cette liaison les a deja portees.
        if !deja {
            s.extend(self.attendues.iter().map(|i| envoyer(self.hote, Paquet::Intention(i.clone()))));
        }
    }

    fn renseigner(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        if self.etat == Etat::Dedans {
            self.dire_mon_hote(vers, s);
        }
    }

    /// Je ne peux pas jouer ici : le dire, prevenir l'hote, partir.
    fn sortir(&mut self, refus: Refus, s: &mut Vec<Sortie>) {
        s.push(annonce(&refus.code, refus.texte.clone()));
        s.push(envoyer(self.hote, Paquet::Adieu));
        s.push(Sortie::Fermer { vers: self.hote, refus });
        self.etat = Etat::Fini;
    }

    fn reponse_recue(&mut self, r: Reponse, s: &mut Vec<Sortie>) {
        let (Reponse::Accepte { id, .. } | Reponse::DejaFait { id, .. } | Reponse::Refuse { id, .. }) = &r;
        let Some(i) = self.attendues.iter().position(|a| a.id == *id) else { return };
        self.attendues.remove(i);
        s.push(Sortie::Reponse(match r {
            Reponse::Refuse { id, refus } => Reponse::Refuse { id, refus: Refus { code: porte::phrase(&refus.code, 40), texte: porte::phrase(&refus.texte, 300) } },
            r => r,
        }));
    }

    fn fait_recu(&mut self, f: Fait, ms: u64, s: &mut Vec<Sortie>) {
        let Some((dernier, mut faits)) = self.suivi.lot.take() else { return self.appliquer(vec![f], ms, s) };
        let fini = f.seq >= dernier;
        faits.push(f);
        if fini || faits.len() >= LOT_MAX {
            self.appliquer(faits, ms, s);
        } else {
            self.suivi.lot = Some((dernier, faits));
        }
    }

    /// Les faits qui suivent vont ensemble : attendre le dernier.
    pub(crate) fn ouvrir_lot(&mut self, premier: u64, dernier: u64) {
        if premier < dernier {
            self.suivi.lot = Some((dernier, Vec::new()));
        }
    }

    fn appliquer(&mut self, faits: Vec<Fait>, ms: u64, s: &mut Vec<Sortie>) {
        for f in faits {
            match self.registre.recevoir(f.clone()) {
                Ok(Suite::Applique) => {
                    if !self.suivi.tout {
                        self.suivi.demande = None;
                    }
                    self.heure_vue(f.ms);
                    s.push(Sortie::Applique(f));
                }
                Ok(Suite::Vieux) => {}
                Ok(Suite::Trou { .. }) => return self.redemander(ms, s),
                Err(_) => {
                    (self.suivi.diverge, self.suivi.tout) = (Some(f.module), true);
                    return self.redemander(ms, s);
                }
            }
        }
    }

    /// La suite des faits, ou l'etat entier s'il le faut (l'epoque zero n'existe chez aucun hote).
    fn redemander(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        if self.suivi.demande.is_none_or(|t| ms >= t + REDEMANDE) {
            self.suivi.demande = Some(ms);
            let (epoque, seq) = if self.suivi.tout { (0, 0) } else { (self.registre.epoque(), self.registre.seq()) };
            s.push(envoyer(self.hote, Paquet::Rattraper { epoque, seq }));
        }
    }

    /// Repartir de l'etat de l'hote. Faux : ce PC ne sait pas le lire, il est sorti.
    fn prendre_etat(&mut self, e: &Instantane, ms: u64, s: &mut Vec<Sortie>) -> bool {
        // L'ordre est garde : quand l'etat arrive, j'ai recu tous les faits d'avant, les deux se comparent donc au meme numero.
        let avant = self.suivi.diverge.is_some().then(|| self.registre.instantane());
        let essai = if e.epoque >= NUMERO_MAX || e.seq >= NUMERO_MAX { Err(Refus::nouveau("etat.faux", "État impossible.")) } else { self.registre.restaurer(e) };
        if let Err(refus) = essai {
            self.sortir(Refus::nouveau("etat.illisible", format!("La partie de l'hôte ne se lit pas ici : {}", porte::phrase(&refus.texte, 200))), s);
            return false;
        }
        self.mandat_suivi(e.epoque);
        s.push(Sortie::EtatNeuf);
        (self.suivi.lot, self.suivi.demande, self.suivi.tout) = (None, None, false);
        if let (Some(module), Some(avant)) = (self.suivi.diverge.take(), avant) {
            self.dire_divergence(module, &avant, e, ms, s);
        }
        true
    }

    /// Quels modules differaient, compares ici : des noms de modules, rien d'autre.
    fn dire_divergence(&mut self, module: String, avant: &Instantane, apres: &Instantane, ms: u64, s: &mut Vec<Sortie>) {
        let mut noms = BTreeSet::from([module]);
        if (avant.epoque, avant.seq) == (apres.epoque, apres.seq) {
            noms = avant.modules.keys().chain(apres.modules.keys()).filter(|n| avant.modules.get(*n) != apres.modules.get(*n)).cloned().collect();
        }
        let quoi = noms.iter().filter(|n| !n.is_empty()).map(|n| porte::phrase(n, 40)).collect::<Vec<_>>().join(", ");
        if self.suivi.dite.as_ref().is_some_and(|(q, t)| *q == quoi && ms < t + DIVERGENCE_REDITE) {
            return;
        }
        let ou = if quoi.is_empty() { String::new() } else { format!(" ({quoi})") };
        s.push(annonce("divergence", format!("Ta partie ne suivait plus celle de l'hôte{ou}. Elle vient d'être remise d'accord.")));
        self.suivi.dite = Some((quoi, ms));
    }

    /// L'hote ne repond plus, ou s'en va (`adieu`) : rien ne se juge tant qu'il n'est pas revenu ou remplace.
    pub(crate) fn perdre_hote(&mut self, adieu: bool, ms: u64, s: &mut Vec<Sortie>) {
        self.suivi.lot = None;
        self.perdre(adieu, ms);
        match (adieu, self.quelqu_un_peut_suivre()) {
            (false, _) => s.push(annonce("hote.perdu", "L'hôte ne répond plus. La partie est en pause, on l'attend.")),
            (true, true) => s.push(annonce("hote.parti", "L'hôte a quitté la partie. Quelqu'un d'autre prend la suite.")),
            (true, false) => self.sans_hote("hote.parti", "L'hôte a quitté la partie.", s),
        }
    }

    pub(crate) fn battre_invite(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        self.suivre_l_hote(ms, s);
        if self.etat == Etat::Dedans && self.suivi.demande.is_some() {
            self.redemander(ms, s);
        }
    }
}
