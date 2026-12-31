// SPDX-License-Identifier: GPL-3.0-or-later
//! Le format des messages. En-tete de 8 octets : marque, version, canal, nombre d'elements, numero d'ordre (u32) ;
//! puis les elements, chacun une sorte (u8) et une taille fixee par sa sorte. Un octet de trop ou de moins : refuse.
//! Une version refuse tout ce que dit une autre : `VERSION` change a chaque element ajoute ou modifie.

use crate::monde::Identite;
use crate::octets::{Ecrire, Lecteur};
use crate::{Canal, G_PIETON, G_VEHICULE, HnhBudget, HnhEtat, HnhEvenement, HnhMonde, HnhVehicule, JOUEURS, MESSAGE_MAX, MONDE_LIRE, Refus, SANS_CIBLE, VEHICULES, regles};

const MARQUE: u8 = 0x4E;
const VERSION: u8 = crate::VERSION as u8;
pub const ENTETE: usize = 8;
/// Le plus petit element (les maitres) : sorte + 2 octets.
const ELEMENT_MIN: usize = 3;
/// La foule voyage par dizaines d'entites, plusieurs fois par seconde : chaque octet compte. Position au centimetre.
const TAILLE_A_PIED: usize = 22;
const TAILLE_VEHICULE: usize = 26;
const TAILLE_ASSIS: usize = 12;
pub const TAILLE_IDENTITE: usize = 20;
pub const TAILLE_DISPARU: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element {
    /// Invite vers hote : sans place, elle vient de la liaison.
    MonEtat { ordre: u32, etat: HnhEtat },
    /// Hote vers invite.
    Etat { place: u8, generation: u8, ordre: u32, etat: HnhEtat },
    /// `epoque` : elle avance d'un a chaque changement de proprietaire de cette voiture. Une pose d'une epoque passee ne vaut plus rien.
    Vehicule { ordre: u32, epoque: u8, vehicule: HnhVehicule },
    Ping { id: u32 },
    Pong { id: u32, recu: u32, rendu: u32 },
    Pings([u16; JOUEURS]),
    /// Hote vers invite : le maitre de chacun, quatre bits par place.
    Maitres(u16),
    /// Une entite de la foule, sans ce qui ne change pas : `modele`, `arme` et `habit` sont a zero, `genre` dit seulement pieton ou
    /// vehicule. `temps_ms` ne porte que ses 16 bits bas ; un occupant n'a pas de position, c'est celle de son vehicule.
    Monde(HnhMonde),
    /// `chef` : la place de l'hote du moment. `suite` : l'hote a change, tu etais deja la, garde tout ce que tu montres.
    Accueil { place: u8, chef: u8, suite: bool, presents: u8, generations: [u8; JOUEURS], temps: u32, assis: [(u32, i32); JOUEURS] },
    Presence { presents: u8, generations: [u8; JOUEURS] },
    Evenement(HnhEvenement),
    /// Ce qui ne change pas, dit une fois avant ses etats, puis a chaque changement.
    Identite { maitre: u8, numero: u16, qui: Identite },
    /// Elle n'existe plus, ou n'est plus montree a ce joueur. Numero 0 : toute la foule de ce maitre.
    Disparu { maitre: u8, numero: u16 },
    /// Ce que le PC de cette place sait montrer. Dit une fois, puis quand il change.
    Budget { place: u8, budget: HnhBudget },
    /// La foule de `maitre` que cette place montre vraiment : `combien` numeros, tries, sans double.
    Montre { place: u8, maitre: u8, combien: u8, numeros: [u16; MONDE_LIRE] },
    /// Hote vers invite : qui decide de cette voiture, a partir de quelle epoque.
    Proprietaire { numero: u8, place: u8, epoque: u8 },
}

impl Element {
    pub fn canal(&self) -> Canal {
        match self {
            Self::Accueil { .. } | Self::Presence { .. } | Self::Evenement(_) | Self::Identite { .. } | Self::Disparu { .. } => Canal::Sur,
            Self::Budget { .. } | Self::Montre { .. } | Self::Proprietaire { .. } => Canal::Sur,
            _ => Canal::Rapide,
        }
    }

    /// Un element de la foule : il ne part que vers un jeu qui a dit partager son monde.
    pub fn est_neuf(&self) -> bool {
        matches!(self, Self::Maitres(_) | Self::Monde(_) | Self::Identite { .. } | Self::Disparu { .. })
    }

    /// Ce que prend l'etat d'un joueur ou d'une voiture ; le reste est petit et rare.
    pub fn taille(&self) -> usize {
        match self {
            Self::MonEtat { .. } => 77,
            Self::Etat { .. } => 79,
            Self::Vehicule { .. } => 98,
            _ => 10,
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
            Self::Vehicule { ordre, epoque, vehicule } => {
                o.u8(3);
                o.u32(ordre);
                o.u8(epoque);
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
            Self::Maitres(m) => {
                o.u8(7);
                o.u16(m);
            }
            Self::Monde(e) => ecrire_monde(o, &e),
            Self::Accueil { place, chef, suite, presents, generations, temps, assis } => {
                o.u8(16);
                o.u8(place);
                o.u8(chef);
                o.u8(u8::from(suite));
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
            Self::Identite { maitre, numero, qui } => {
                o.u8(19);
                o.u8(maitre | qui.genre << 2);
                o.u16(numero);
                o.u64(qui.modele);
                o.u32(qui.arme);
                o.u32(qui.habit);
            }
            Self::Disparu { maitre, numero } => {
                o.u8(20);
                o.u8(maitre);
                o.u16(numero);
            }
            Self::Budget { place, budget: b } => {
                o.u8(21);
                o.u8(place);
                [b.pietons, b.roulent, b.garees, b.betes].iter().for_each(|x| o.u16(*x));
            }
            Self::Montre { place, maitre, combien, numeros } => {
                o.u8(22);
                o.u8(place | maitre << 2);
                o.u8(combien);
                numeros.iter().take(usize::from(combien)).for_each(|n| o.u16(*n));
            }
            Self::Proprietaire { numero, place, epoque } => {
                o.u8(23);
                o.u8(numero);
                o.u8(place);
                o.u8(epoque);
            }
        }
    }

    fn lire(l: &mut Lecteur) -> Option<Self> {
        Some(match l.u8()? {
            1 => Self::MonEtat { ordre: l.u32()?, etat: regles::etat(lire_etat(l)?)? },
            2 => Self::Etat { place: l.u8()?, generation: l.u8()?, ordre: l.u32()?, etat: regles::etat(lire_etat(l)?)? },
            3 => Self::Vehicule { ordre: l.u32()?, epoque: l.u8()?, vehicule: regles::vehicule(lire_vehicule(l)?)? },
            4 => Self::Ping { id: l.u32()? },
            5 => Self::Pong { id: l.u32()?, recu: l.u32()?, rendu: l.u32()? },
            6 => Self::Pings([l.u16()?, l.u16()?, l.u16()?, l.u16()?]),
            7 => Self::Maitres(l.u16().filter(|m| maitres_justes(*m))?),
            sorte @ 8..=10 => Self::Monde(regles::monde(lire_monde(sorte, l)?)?),
            16 => {
                let (place, chef, suite) = (l.u8()?, l.u8().filter(|c| usize::from(*c) < JOUEURS)?, l.u8().filter(|s| *s < 2)? == 1);
                let (presents, generations, temps) = (l.u8()?, l.quatre_u8()?, l.u32()?);
                let mut assis = [(0, 0); JOUEURS];
                for a in &mut assis {
                    *a = (l.u32()?, l.i32()?);
                    if !(-1..=regles::SIEGE_MAX).contains(&a.1) {
                        return None;
                    }
                }
                Self::Accueil { place, chef, suite, presents, generations, temps, assis }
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
            19 => {
                let (tete, numero) = (l.u8()?, l.u16().filter(|n| *n != 0)?);
                let qui = Identite { genre: tete >> 2, modele: l.u64()?, arme: l.u32()?, habit: l.u32()? };
                if !(G_PIETON..=crate::G_ANIMAL).contains(&qui.genre) {
                    return None;
                }
                Self::Identite { maitre: tete & 3, numero, qui }
            }
            20 => Self::Disparu { maitre: l.u8().filter(|m| usize::from(*m) < JOUEURS)?, numero: l.u16()? },
            21 => Self::Budget {
                place: l.u8().filter(|p| usize::from(*p) < JOUEURS)?,
                budget: HnhBudget { pietons: l.u16()?, roulent: l.u16()?, garees: l.u16()?, betes: l.u16()? }.borne(),
            },
            22 => {
                let (tete, combien) = (l.u8().filter(|t| *t < 16)?, l.u8().filter(|n| usize::from(*n) <= MONDE_LIRE)?);
                let mut numeros = [0; MONDE_LIRE];
                let mut avant = 0;
                for n in numeros.iter_mut().take(usize::from(combien)) {
                    // Tries et sans double : la meme foule s'ecrit toujours pareil.
                    *n = l.u16().filter(|n| *n > avant)?;
                    avant = *n;
                }
                Self::Montre { place: tete & 3, maitre: tete >> 2, combien, numeros }
            }
            23 => Self::Proprietaire {
                numero: l.u8().filter(|n| (1..=VEHICULES).contains(&usize::from(*n)))?,
                place: l.u8().filter(|p| usize::from(*p) < JOUEURS)?,
                epoque: l.u8()?,
            },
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

/// Un maitre est toujours son propre maitre ; 15 : personne a cette place, ou pas encore connu.
fn maitres_justes(m: u16) -> bool {
    let de = |p: u16| m >> (4 * p) & 15;
    (0..JOUEURS as u16).map(de).all(|x| x == 15 || x < JOUEURS as u16 && de(x) == x)
}

pub fn taille_monde(e: &HnhMonde) -> usize {
    if e.genre == G_VEHICULE {
        TAILLE_VEHICULE
    } else if e.dans != 0 {
        TAILLE_ASSIS
    } else {
        TAILLE_A_PIED
    }
}

/// Le nombre de pas dans `x`, arrete au plus grand que ces bits portent. Reecrire ce qu'on vient de lire rend les memes octets.
fn pas(x: f32, pas: f32, bits: u32) -> u32 {
    let max = ((1 << (bits - 1)) - 1) as f32;
    (x / pas).round().clamp(-max, max) as i32 as u32 & ((1 << bits) - 1)
}

fn depas(q: u32, pas: f32, bits: u32) -> f32 {
    ((q << (32 - bits)).cast_signed() >> (32 - bits)) as f32 * pas
}

/// Un angle en degres sur tant de bits : il boucle, il ne s'arrete pas.
fn tour(x: f32, bits: u32) -> u32 {
    (x / 360.0 * (1 << bits) as f32).round() as i32 as u32 & ((1 << bits) - 1)
}

fn detour(q: u32, bits: u32) -> f32 {
    q as f32 * 360.0 / (1 << bits) as f32
}

fn signe(degres: f32) -> f32 {
    if degres >= 180.0 { degres - 360.0 } else { degres }
}

/// Drapeaux 17 bits, cible 3 (7 : personne), maitre 2. La sante par pas de 4 : ce qui vit encore ne tombe jamais a zero.
fn ecrire_monde(o: &mut Vec<u8>, e: &HnhMonde) {
    let assis = e.genre != G_VEHICULE && e.dans != 0;
    o.u8(if e.genre == G_VEHICULE { 9 } else if assis { 10 } else { 8 });
    o.u16(e.numero);
    o.u16(e.temps_ms as u16);
    o.u24(e.drapeaux | u32::from(e.cible & 7) << 17 | u32::from(e.maitre & 3) << 20);
    o.u8(e.sante.div_ceil(4) as u8);
    if assis {
        o.u16(e.dans);
        o.u8((e.siege + 1) as u8);
        return;
    }
    e.pos.iter().for_each(|x| o.u24((f64::from(*x) * 100.0).round() as i32 as u32));
    let [x, y, z] = e.vitesse;
    if e.genre == G_VEHICULE {
        o.u32(pas(x, 0.05, 12) | pas(y, 0.05, 12) << 12 | pas(z, 0.25, 8) << 24);
        o.u32(tour(e.cap, 12) | tour(e.tangage, 10) << 12 | tour(e.roulis, 10) << 22);
    } else {
        o.u8(pas(x, 0.1, 8) as u8);
        o.u8(pas(y, 0.1, 8) as u8);
        o.u8(pas(z, 0.25, 8) as u8);
        o.u8(tour(e.cap, 8) as u8);
    }
}

fn lire_monde(sorte: u8, l: &mut Lecteur) -> Option<HnhMonde> {
    let (numero, temps, mot, sante) = (l.u16()?, l.u16()?, l.u24()?, l.u8()?);
    let cible = match mot >> 17 & 7 {
        7 => SANS_CIBLE,
        c => c as u16,
    };
    if mot >> 22 != 0 {
        return None;
    }
    let mut e = HnhMonde {
        temps_ms: u32::from(temps),
        numero,
        genre: if sorte == 9 { G_VEHICULE } else { G_PIETON },
        maitre: (mot >> 20 & 3) as u8,
        drapeaux: mot & 0x1_FFFF,
        sante: u16::from(sante) * 4,
        cible,
        ..HnhMonde::default()
    };
    if sorte == 10 {
        (e.dans, e.siege) = (l.u16().filter(|d| *d != 0)?, i16::from(l.u8()?) - 1);
        return Some(e);
    }
    for x in &mut e.pos {
        *x = (f64::from(l.i24()?) / 100.0) as f32;
    }
    if sorte == 9 {
        let (v, a) = (l.u32()?, l.u32()?);
        e.vitesse = [depas(v & 0xFFF, 0.05, 12), depas(v >> 12 & 0xFFF, 0.05, 12), depas(v >> 24, 0.25, 8)];
        (e.cap, e.tangage, e.roulis) = (detour(a & 0xFFF, 12), signe(detour(a >> 12 & 0x3FF, 10)), signe(detour(a >> 22, 10)));
    } else {
        let [x, y, z, cap] = l.quatre_u8()?.map(u32::from);
        e.vitesse = [depas(x, 0.1, 8), depas(y, 0.1, 8), depas(z, 0.25, 8)];
        e.cap = detour(cap, 8);
    }
    Some(e)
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

#[cfg(test)]
mod tests_monde {
    use super::*;

    fn octets(e: Element) -> Vec<u8> {
        let mut o = Vec::new();
        e.ecrire(&mut o);
        o
    }
    fn relire(o: &[u8]) -> Option<Element> {
        let mut l = Lecteur::new(o);
        Element::lire(&mut l).filter(|_| l.reste() == 0)
    }
    fn exemples() -> Vec<HnhMonde> {
        let base = HnhMonde { temps_ms: 0x1_2345, numero: 65_535, genre: G_PIETON, maitre: 3, sante: 1, cible: SANS_CIBLE, ..HnhMonde::default() };
        let mut v = Vec::new();
        for k in 0..400_u32 {
            let s = |a: f32| (k as f32 * a).sin();
            let pos = [s(1.3) * 49_999.99, s(2.1) * 8_000.123, s(0.7) * 900.0];
            let e = HnhMonde { pos, vitesse: [s(3.0) * 12.0, s(5.0) * 12.0, s(1.1) * 30.0], cap: k as f32 * 0.9, drapeaux: k * 321 & 0x1_FFFF, cible: (k % 4) as u16, ..base };
            v.push(e);
            v.push(HnhMonde { genre: G_VEHICULE, vitesse: [s(3.0) * 102.0, s(5.0) * 102.0, s(1.1) * 30.0], tangage: s(4.0) * 179.0, roulis: s(6.0) * 179.0, cible: SANS_CIBLE, ..e });
            v.push(HnhMonde { dans: 1 + k as u16, siege: (k % 17) as i16 - 1, sante: (k * 5 % 1001) as u16, ..base });
        }
        v
    }

    #[test]
    fn chaque_taille_est_celle_que_le_budget_compte() {
        for e in exemples() {
            assert_eq!(octets(Element::Monde(e)).len(), taille_monde(&e));
        }
        let qui = Identite { genre: 3, modele: u64::MAX, arme: 7, habit: 9 };
        let id = Element::Identite { maitre: 2, numero: 65_535, qui };
        assert_eq!((octets(id).len(), relire(&octets(id))), (TAILLE_IDENTITE, Some(id)));
        let fin = Element::Disparu { maitre: 3, numero: 0 };
        assert_eq!((octets(fin).len(), relire(&octets(fin))), (TAILLE_DISPARU, Some(fin)));
        assert_eq!(octets(Element::Maitres(0x3210)).len(), ELEMENT_MIN);
    }

    #[test]
    fn l_arrondi_est_petit_et_le_relais_n_en_ajoute_pas() {
        let angle = |a: f32, b: f32| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs();
        for e in exemples() {
            let o = octets(Element::Monde(e));
            let Some(Element::Monde(r)) = relire(&o) else { panic!("{e:?}") };
            assert_eq!(octets(Element::Monde(r)), o, "l'hote relaie les memes octets");
            assert_eq!((r.numero, r.maitre, r.drapeaux, r.cible, r.dans, r.siege), (e.numero, e.maitre, e.drapeaux, e.cible, e.dans, e.siege));
            assert_eq!(r.temps_ms, e.temps_ms & 0xFFFF);
            assert!(r.sante >= e.sante && r.sante < e.sante + 4);
            if e.dans != 0 {
                continue;
            }
            let auto = e.genre == G_VEHICULE;
            assert!((0..3).all(|i| (r.pos[i] - e.pos[i]).abs() < 0.011), "{:?} {:?}", r.pos, e.pos);
            assert!((0..2).all(|i| (r.vitesse[i] - e.vitesse[i]).abs() <= if auto { 0.0251 } else { 0.0501 }) && (r.vitesse[2] - e.vitesse[2]).abs() <= 0.126);
            assert!(angle(r.cap, e.cap) <= if auto { 0.045 } else { 0.71 });
            assert!(!auto || angle(r.tangage, e.tangage) <= 0.18 && angle(r.roulis, e.roulis) <= 0.18);
        }
        // Plus vite que ce que les bits portent : arrete, jamais retourne.
        let Some(Element::Monde(r)) = relire(&octets(Element::Monde(HnhMonde { numero: 1, genre: G_VEHICULE, vitesse: [400.0, -400.0, -90.0], cible: SANS_CIBLE, ..HnhMonde::default() }))) else { panic!() };
        assert!(r.vitesse[0] > 102.0 && r.vitesse[1] < -102.0 && r.vitesse[2] < -31.0);
    }

    #[test]
    fn budget_montre_et_proprietaire_font_l_aller_retour_et_rien_d_autre_ne_passe() {
        let budget = Element::Budget { place: 2, budget: HnhBudget { pietons: 24, roulent: 12, garees: 16, betes: 4 } };
        assert_eq!((octets(budget).len(), relire(&octets(budget)), budget.canal()), (10, Some(budget), Canal::Sur));
        assert_eq!(relire(&[21, 4, 1, 0, 1, 0, 1, 0, 1, 0]), None, "un cinquieme joueur");
        // Personne ne dit porter plus que ce qu'un maitre decrit.
        let Some(Element::Budget { budget: b, .. }) = relire(&[21, 1, 255, 255, 1, 0, 1, 0, 1, 0]) else { panic!() };
        assert_eq!(b.pietons as usize, crate::MONDE_MAX);
        for n in [0, 1, 40, MONDE_LIRE] {
            let mut numeros = [0; MONDE_LIRE];
            (0..n).for_each(|k| numeros[k] = 3 + 7 * k as u16);
            let montre = Element::Montre { place: 3, maitre: 1, combien: n as u8, numeros };
            assert_eq!((octets(montre).len(), relire(&octets(montre))), (3 + 2 * n, Some(montre)));
        }
        assert_eq!(relire(&[22, 1, 97]), None, "plus que ce qu'un joueur en lit");
        for faux in [[22_u8, 1, 2, 5, 0, 5, 0], [22, 1, 2, 6, 0, 5, 0], [22, 1, 2, 0, 0, 5, 0], [22, 16, 2, 4, 0, 5, 0]] {
            assert_eq!(relire(&faux), None, "deux fois le meme, pas tries, numero zero, tete inconnue : {faux:?}");
        }
        let maitre = Element::Proprietaire { numero: 32, place: 3, epoque: 255 };
        assert_eq!((octets(maitre).len(), relire(&octets(maitre))), (4, Some(maitre)));
        assert!([[23, 0, 1, 0], [23, 33, 1, 0], [23, 1, 4, 0]].iter().all(|o| relire(o).is_none()));
        let v = Element::Vehicule { ordre: 9, epoque: 7, vehicule: HnhVehicule { numero: 4, orientation: [0.0, 0.0, 0.0, 1.0], ..HnhVehicule::default() } };
        assert_eq!((octets(v).len(), relire(&octets(v))), (v.taille(), Some(v)));
    }

    #[test]
    fn hors_bornes_refuse() {
        let bon = HnhMonde { numero: 5, genre: G_PIETON, sante: 1000, cible: SANS_CIBLE, ..HnhMonde::default() };
        let a_pied = octets(Element::Monde(bon));
        assert!(relire(&a_pied).is_some());
        let abime = |i: usize, x: u8| {
            let mut o = a_pied.clone();
            o[i] = x;
            relire(&o)
        };
        assert!([1, 2].iter().any(|i| abime(*i, 0).is_none()), "numero zero");
        assert_eq!(abime(8, 251), None, "trop de sante");
        assert_eq!(abime(7, 0x4E), None, "bits inconnus");
        assert_eq!(abime(7, 0x08), None, "un cinquieme joueur vise");
        // 24 bits portent 83 km ; la carte s'arrete a 50.
        assert_eq!(abime(11, 0x7F), None);
        assert_eq!(abime(11, 0x80), None);
        let assis = octets(Element::Monde(HnhMonde { dans: 9, siege: 15, ..bon }));
        assert!(relire(&assis).is_some());
        for (i, x) in [(11, 17), (11, 255), (9, 0), (9, 5)] {
            let mut o = assis.clone();
            o[i] = x;
            assert_eq!(relire(&o), None, "siege, voiture nulle ou assis en lui-meme : {i} {x}");
        }
        for m in [0x4210_u16, 0xFFF1, 0xF010, 0x2310, 0xE210] {
            let mut o = vec![7];
            o.u16(m);
            assert_eq!(relire(&o).is_some(), m == 0xF010, "{m:04x}");
        }
        assert_eq!(relire(&[20, 4, 1, 0]), None, "un cinquieme maitre");
        assert_eq!(relire(&[19, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None, "sans genre");
        for n in 0..a_pied.len() {
            assert_eq!(relire(&a_pied[..n]), None);
        }
    }
}
