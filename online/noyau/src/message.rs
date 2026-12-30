// SPDX-License-Identifier: GPL-3.0-or-later
//! Le format des messages. En-tete de 8 octets : marque, version, canal, nombre d'elements, numero d'ordre (u32) ;
//! puis les elements, chacun une sorte (u8) et une taille fixee par sa sorte. Un octet de trop ou de moins : refuse.

use crate::octets::{Ecrire, Lecteur};
use crate::{Canal, HnhEtat, HnhEvenement, HnhVehicule, JOUEURS, MESSAGE_MAX, Refus, regles};

const MARQUE: u8 = 0x4E;
const VERSION: u8 = 1;
pub const ENTETE: usize = 8;
/// Le plus petit element (un ping) : sorte + 4 octets.
const ELEMENT_MIN: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element {
    /// Invite vers hote : sans place, elle vient de la liaison.
    MonEtat { ordre: u32, etat: HnhEtat },
    /// Hote vers invite.
    Etat { place: u8, generation: u8, ordre: u32, etat: HnhEtat },
    Vehicule { ordre: u32, vehicule: HnhVehicule },
    Ping { id: u32 },
    Pong { id: u32, recu: u32, rendu: u32 },
    Pings([u16; JOUEURS]),
    Accueil { place: u8, presents: u8, generations: [u8; JOUEURS], temps: u32, assis: [(u32, i32); JOUEURS] },
    Presence { presents: u8, generations: [u8; JOUEURS] },
    Evenement(HnhEvenement),
}

impl Element {
    pub fn canal(&self) -> Canal {
        match self {
            Self::Accueil { .. } | Self::Presence { .. } | Self::Evenement(_) => Canal::Sur,
            _ => Canal::Rapide,
        }
    }

    pub fn est_un_etat(&self) -> bool {
        matches!(self, Self::MonEtat { .. } | Self::Etat { .. } | Self::Vehicule { .. })
    }

    fn ecrire(&self, o: &mut Vec<u8>) {
        match *self {
            Self::MonEtat { ordre, etat } => {
                o.u8(1);
                o.u32(ordre);
                ecrire_etat(o, &etat);
            }
            Self::Etat { place, generation, ordre, etat } => {
                o.u8(2);
                o.u8(place);
                o.u8(generation);
                o.u32(ordre);
                ecrire_etat(o, &etat);
            }
            Self::Vehicule { ordre, vehicule } => {
                o.u8(3);
                o.u32(ordre);
                ecrire_vehicule(o, &vehicule);
            }
            Self::Ping { id } => {
                o.u8(4);
                o.u32(id);
            }
            Self::Pong { id, recu, rendu } => {
                o.u8(5);
                o.u32(id);
                o.u32(recu);
                o.u32(rendu);
            }
            Self::Pings(p) => {
                o.u8(6);
                p.iter().for_each(|x| o.u16(*x));
            }
            Self::Accueil { place, presents, generations, temps, assis } => {
                o.u8(16);
                o.u8(place);
                o.u8(presents);
                o.extend_from_slice(&generations);
                o.u32(temps);
                for (vehicule, siege) in assis {
                    o.u32(vehicule);
                    o.i32(siege);
                }
            }
            Self::Presence { presents, generations } => {
                o.u8(17);
                o.u8(presents);
                o.extend_from_slice(&generations);
            }
            Self::Evenement(e) => {
                o.u8(18);
                o.u32(e.sorte);
                o.u32(e.de);
                o.u32(e.vers);
                o.u32(e.numero);
                o.f32s(&e.pos);
                o.f32s(&[e.force]);
                o.u64(e.a);
                o.u64(e.b);
            }
        }
    }

    fn lire(l: &mut Lecteur) -> Option<Self> {
        Some(match l.u8()? {
            1 => Self::MonEtat { ordre: l.u32()?, etat: regles::etat(lire_etat(l)?)? },
            2 => Self::Etat { place: l.u8()?, generation: l.u8()?, ordre: l.u32()?, etat: regles::etat(lire_etat(l)?)? },
            3 => Self::Vehicule { ordre: l.u32()?, vehicule: regles::vehicule(lire_vehicule(l)?)? },
            4 => Self::Ping { id: l.u32()? },
            5 => Self::Pong { id: l.u32()?, recu: l.u32()?, rendu: l.u32()? },
            6 => Self::Pings([l.u16()?, l.u16()?, l.u16()?, l.u16()?]),
            16 => {
                let (place, presents, generations, temps) = (l.u8()?, l.u8()?, l.quatre_u8()?, l.u32()?);
                let mut assis = [(0, 0); JOUEURS];
                for a in &mut assis {
                    *a = (l.u32()?, l.i32()?);
                    if !(-1..=regles::SIEGE_MAX).contains(&a.1) {
                        return None;
                    }
                }
                Self::Accueil { place, presents, generations, temps, assis }
            }
            17 => Self::Presence { presents: l.u8()?, generations: l.quatre_u8()? },
            18 => Self::Evenement(regles::evenement(HnhEvenement {
                sorte: l.u32()?,
                de: l.u32()?,
                vers: l.u32()?,
                numero: l.u32()?,
                pos: l.f32s()?,
                force: l.f32()?,
                a: l.u64()?,
                b: l.u64()?,
            })?),
            _ => return None,
        })
    }
}

fn ecrire_etat(o: &mut Vec<u8>, e: &HnhEtat) {
    o.u32(e.temps_ms);
    o.u32(e.drapeaux);
    o.f32s(&e.pos);
    o.f32s(&e.vitesse);
    o.f32s(&[e.cap]);
    o.f32s(&e.vise);
    o.u64(e.modele);
    o.u32(e.arme);
    o.u16(e.sante);
    o.u16(e.armure);
    o.u32(e.vehicule);
    o.i32(e.siege);
}

fn lire_etat(l: &mut Lecteur) -> Option<HnhEtat> {
    Some(HnhEtat {
        temps_ms: l.u32()?,
        drapeaux: l.u32()?,
        pos: l.f32s()?,
        vitesse: l.f32s()?,
        cap: l.f32()?,
        vise: l.f32s()?,
        modele: l.u64()?,
        arme: l.u32()?,
        sante: l.u16()?,
        armure: l.u16()?,
        vehicule: l.u32()?,
        siege: l.i32()?,
    })
}

fn ecrire_vehicule(o: &mut Vec<u8>, v: &HnhVehicule) {
    o.u32(v.temps_ms);
    o.u32(v.numero);
    o.u64(v.modele);
    o.f32s(&v.pos);
    o.f32s(&v.orientation);
    o.f32s(&v.vitesse);
    o.f32s(&v.rotation);
    o.f32s(&[v.volant, v.gaz, v.frein]);
    o.u16(v.moteur);
    o.u16(v.caisse);
    o.u32(v.drapeaux);
    o.u32(v.fait_foi);
}

fn lire_vehicule(l: &mut Lecteur) -> Option<HnhVehicule> {
    Some(HnhVehicule {
        temps_ms: l.u32()?,
        numero: l.u32()?,
        modele: l.u64()?,
        pos: l.f32s()?,
        orientation: l.f32s()?,
        vitesse: l.f32s()?,
        rotation: l.f32s()?,
        volant: l.f32()?,
        gaz: l.f32()?,
        frein: l.f32()?,
        moteur: l.u16()?,
        caisse: l.u16()?,
        drapeaux: l.u32()?,
        fait_foi: l.u32()?,
    })
}

fn numero_canal(canal: Canal) -> u8 {
    match canal {
        Canal::Rapide => 1,
        Canal::Sur => 2,
    }
}

/// Range des elements dans autant de messages qu'il faut, chacun de `MESSAGE_MAX` octets au plus.
pub fn ecrire(canal: Canal, ordre: &mut u32, elements: &[Element]) -> Vec<Vec<u8>> {
    let mut messages: Vec<Vec<u8>> = Vec::new();
    let mut element = Vec::with_capacity(128);
    for e in elements {
        element.clear();
        e.ecrire(&mut element);
        let plein = messages.last().is_none_or(|m| m.len() + element.len() > MESSAGE_MAX || m[3] == u8::MAX);
        if plein {
            *ordre = ordre.wrapping_add(1);
            let mut m = Vec::with_capacity(ENTETE + element.len());
            m.extend_from_slice(&[MARQUE, VERSION, numero_canal(canal), 0]);
            m.u32(*ordre);
            messages.push(m);
        }
        if let Some(m) = messages.last_mut() {
            m[3] += 1;
            m.extend_from_slice(&element);
        }
    }
    messages
}

/// Tout ou rien : un seul element faux et le message entier est refuse.
pub fn lire(canal: Canal, octets: &[u8]) -> Result<(u32, Vec<Element>), Refus> {
    if octets.len() > MESSAGE_MAX {
        return Err(Refus::message("message trop long"));
    }
    let mut l = Lecteur::new(octets);
    let entete = l.quatre_u8().ok_or(Refus::message("message trop court"))?;
    let ordre = l.u32().ok_or(Refus::message("message trop court"))?;
    if entete[0] != MARQUE || entete[1] != VERSION {
        return Err(Refus::message("autre version"));
    }
    if entete[2] != numero_canal(canal) {
        return Err(Refus::message("mauvais canal"));
    }
    let nombre = entete[3] as usize;
    if nombre == 0 || nombre * ELEMENT_MIN > l.reste() {
        return Err(Refus::message("nombre d'elements faux"));
    }
    let mut elements = Vec::with_capacity(nombre);
    for _ in 0..nombre {
        let e = Element::lire(&mut l).ok_or(Refus::message("element faux"))?;
        if e.canal() != canal {
            return Err(Refus::message("element sur le mauvais canal"));
        }
        elements.push(e);
    }
    if l.reste() != 0 {
        return Err(Refus::message("octets en trop"));
    }
    Ok((ordre, elements))
}
