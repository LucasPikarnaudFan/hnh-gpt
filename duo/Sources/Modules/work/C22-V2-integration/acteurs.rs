//! C22 V2. Une seule simulation locale propriétaire de sa caméra et de ses commandes.
//! Réécriture indépendante du mappage. Aucune référence de personnage, manette ou
//! caméra du moteur ne quitte le poste. Les numéros logiques ne font pas autorité.
//!
//! Le transport doit authentifier la session et son participant avant join.
//! Associer le ticket à cette connexion, jamais à un numéro fourni par un paquet.
//! Conserver le ticket original dans toute commande différée et présenter cette
//! commande à route_remote juste avant son application sur le fil de simulation.

use std::sync::Arc;

const COUNT: usize = 4;
const LOCAL: u8 = 0;

/// Ticket local d'une seule admission, volontairement non sérialisable.
/// L'ancien ticket garde son marqueur vivant. Une nouvelle admission ne peut
/// jamais retrouver la même allocation tant qu'une commande le détient.
#[derive(Clone, Debug)]
pub struct Ticket {
    slot: u8,
    lease: Arc<()>,
}

#[derive(Debug)]
struct Admission {
    lease: Arc<()>,
    last: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intent {
    Actor,
    Camera,
    Controller,
}

/// Les identifiants de session sont compris entre 0 et 3. Le rôle local vaut
/// toujours 0 et les autres rôles de 1 à 3 restent stables, même avec des trous.
/// Un rôle est une réservation logique. La création de l'acteur et la confirmation
/// du retrait de son prédécesseur appartiennent à l'adaptateur de simulation.
#[derive(Debug)]
pub struct Roster {
    local: Option<u8>,
    peers: [Option<Admission>; COUNT],
}

impl Roster {
    pub fn new(local: u8) -> Self {
        Self {
            local: (usize::from(local) < COUNT).then_some(local),
            peers: std::array::from_fn(|_| None),
        }
    }

    pub fn join(&mut self, slot: u8) -> bool {
        let Some(local) = self.local else {
            return false;
        };
        if slot == local {
            return false;
        }
        let Some(place) = self.peers.get_mut(usize::from(slot)) else {
            return false;
        };
        if place.is_some() {
            return false;
        }
        *place = Some(Admission {
            lease: Arc::new(()),
            last: None,
        });
        true
    }

    /// Une consultation pour l'affichage ne valide jamais une commande reçue.
    pub fn actor(&self, slot: u8) -> Option<u8> {
        let local = self.local?;
        if slot == local {
            return Some(LOCAL);
        }
        self.peers.get(usize::from(slot))?.as_ref()?;
        // Rang fixe parmi les trois identifiants autres que le joueur local.
        Some(if slot < local { slot + 1 } else { slot })
    }

    /// Le départ de l'utilisateur local ferme la session. Un nouveau propriétaire
    /// doit obtenir une nouvelle Roster et de nouvelles admissions.
    pub fn leave(&mut self, slot: u8) {
        if self.local == Some(slot) {
            self.local = None;
            self.peers = std::array::from_fn(|_| None);
        } else if let Some(place) = self.peers.get_mut(usize::from(slot)) {
            *place = None;
        }
    }

    /// Réserver au gestionnaire des connexions locales authentifiées.
    pub fn ticket(&self, slot: u8) -> Option<Ticket> {
        let admission = self.peers.get(usize::from(slot))?.as_ref()?;
        Some(Ticket {
            slot,
            lease: Arc::clone(&admission.lease),
        })
    }

    /// Les commandes locales de caméra et de manette restent sur le protagoniste.
    pub fn local_controls(&self) -> Option<u8> {
        self.local.map(|_| LOCAL)
    }

    /// Séquence strictement croissante à l'intérieur d'une admission.
    /// Après u64::MAX, réadmettre le pair au lieu de recycler le compteur.
    pub fn route_remote(&mut self, ticket: &Ticket, seq: u64, intent: Intent) -> Option<u8> {
        if intent != Intent::Actor {
            return None;
        }
        let actor = self.actor(ticket.slot)?;
        if actor == LOCAL {
            return None;
        }
        let admission = self.peers.get_mut(usize::from(ticket.slot))?.as_mut()?;
        if !Arc::ptr_eq(&admission.lease, &ticket.lease)
            || admission.last.is_some_and(|last| seq <= last)
        {
            return None;
        }
        admission.last = Some(seq);
        Some(actor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c22_acteurs_every_local_slot_and_arrival_order() {
        for local in 0u8..4 {
            for a in 0u8..4 {
                for b in 0u8..4 {
                    if a == local || b == local || a == b {
                        continue;
                    }
                    let c = 6 - local - a - b;
                    let mut r = Roster::new(local);
                    assert_eq!(r.actor(local), Some(0));
                    assert_eq!(r.local_controls(), Some(0));
                    assert!(!r.join(local));
                    assert!(r.ticket(local).is_none());
                    for id in [a, b, c] {
                        assert_eq!(r.actor(id), None);
                        assert!(r.join(id));
                        assert!(!r.join(id));
                        assert_eq!(r.actor(id), Some(if id < local { id + 1 } else { id }));
                    }
                    let mut actors = [local, a, b, c].map(|id| r.actor(id).unwrap());
                    actors.sort_unstable();
                    assert_eq!(actors, [0, 1, 2, 3]);
                    let stable = [r.actor(a), r.actor(c)];
                    r.leave(b);
                    assert_eq!(r.actor(b), None);
                    assert_eq!([r.actor(a), r.actor(c)], stable);
                    assert!(r.join(b));
                    assert_eq!([r.actor(a), r.actor(c)], stable);
                }
            }
        }
    }

    #[test]
    fn c22_acteurs_replacement_rejects_delayed_commands() {
        let mut r = Roster::new(1);
        assert!(r.join(0));
        assert!(r.join(3));
        let old = r.ticket(0).unwrap();
        let other = r.ticket(3).unwrap();
        assert_eq!(r.route_remote(&old, 5, Intent::Actor), Some(1));
        r.leave(0);
        r.leave(0);
        assert!(r.ticket(0).is_none());
        assert_eq!(r.route_remote(&old, 6, Intent::Actor), None);
        assert_eq!(r.route_remote(&other, 6, Intent::Actor), Some(3));
        assert!(r.join(0));
        let fresh = r.ticket(0).unwrap();
        assert_eq!(r.route_remote(&old, u64::MAX, Intent::Actor), None);
        assert_eq!(r.route_remote(&fresh, 0, Intent::Actor), Some(1));
        assert_eq!(r.route_remote(&old, 7, Intent::Actor), None);
        assert_eq!(r.route_remote(&fresh, 1, Intent::Actor), Some(1));
    }

    #[test]
    fn c22_acteurs_local_camera_and_controller_are_exclusive() {
        for local in 0u8..4 {
            let mut r = Roster::new(local);
            for slot in (0u8..4).filter(|&s| s != local) {
                assert!(r.join(slot));
                let t = r.ticket(slot).unwrap();
                for action in [Intent::Camera, Intent::Controller] {
                    assert_eq!(r.route_remote(&t, 99, action), None);
                    assert_eq!(r.local_controls(), Some(0));
                }
                let actor = r.route_remote(&t, 0, Intent::Actor).unwrap();
                assert_ne!(actor, 0);
                assert_eq!(Some(actor), r.actor(slot));
            }
        }
    }

    #[test]
    fn c22_acteurs_replay_and_wrap_do_not_advance_the_wrong_slot() {
        let mut r = Roster::new(0);
        assert!(r.join(1));
        let t = r.ticket(1).unwrap();
        assert_eq!(r.route_remote(&t, 7, Intent::Actor), Some(1));
        assert!(!r.join(1));
        assert_eq!(r.route_remote(&t.clone(), 7, Intent::Actor), None);
        assert_eq!(r.route_remote(&t, 6, Intent::Actor), None);
        assert_eq!(r.route_remote(&t, u64::MAX, Intent::Actor), Some(1));
        assert_eq!(r.route_remote(&t, 0, Intent::Actor), None);
    }

    #[test]
    fn c22_acteurs_local_departure_and_new_session_revoke_all_peers() {
        let mut first = Roster::new(3);
        assert!(first.join(2));
        let t = first.ticket(2).unwrap();
        first.leave(3);
        assert!(first.local_controls().is_none());
        for slot in 0..4 {
            assert_eq!(first.actor(slot), None);
            assert!(first.ticket(slot).is_none());
            assert!(!first.join(slot));
        }
        assert_eq!(first.route_remote(&t, 1, Intent::Actor), None);
        let mut second = Roster::new(3);
        assert!(second.join(2));
        assert_eq!(second.route_remote(&t, 2, Intent::Actor), None);
    }

    #[test]
    fn c22_acteurs_invalid_indices_have_no_side_effects() {
        let mut r = Roster::new(0);
        assert!(r.join(2));
        for bad in 4..=u8::MAX {
            let mut invalid = Roster::new(bad);
            assert_eq!(invalid.local_controls(), None);
            assert!(!invalid.join(1));
            assert_eq!(invalid.actor(bad), None);
            assert!(!r.join(bad));
            assert!(r.ticket(bad).is_none());
            r.leave(bad);
            assert_eq!(r.actor(bad), None);
            assert_eq!(r.actor(2), Some(2));
            assert_eq!(r.actor(0), Some(0));
        }
    }
}
