// SPDX-License-Identifier: GPL-3.0-or-later
//! Le code a donner a ses amis : qui est l'hote (cle publique iroh), ou le joindre, et le secret de la partie.
//! Ecrit en base 32 sans lettre ambigue ; espaces, tirets, majuscules et retours a la ligne sont toleres a la lecture.

use iroh::{EndpointAddr, EndpointId, TransportAddr};
use std::net::{IpAddr, SocketAddr};

const DEBUT: &str = "HNH1";
const LETTRES: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Adresses au plus dans un code : il reste sous `CODE_MAX`.
pub const ADRESSES_MAX: usize = 6;

#[derive(Clone, PartialEq)]
pub struct Invitation {
    pub adresse: EndpointAddr,
    pub secret: [u8; 16],
}

fn somme(octets: &[u8]) -> [u8; 2] {
    let (mut a, mut b) = (0x5Au32, 0xA5u32);
    for &o in octets {
        a = (a + o as u32) % 255;
        b = (b + a) % 255;
    }
    [a as u8, b as u8]
}

pub fn ecrire(i: &Invitation) -> String {
    let mut o = Vec::with_capacity(128);
    o.extend_from_slice(&i.secret);
    o.extend_from_slice(i.adresse.id.as_bytes());
    let adresses: Vec<&SocketAddr> = i.adresse.ip_addrs().take(ADRESSES_MAX).collect();
    o.push(adresses.len() as u8);
    for a in adresses {
        match a.ip() {
            IpAddr::V4(v) => {
                o.push(4);
                o.extend_from_slice(&v.octets());
            }
            IpAddr::V6(v) => {
                o.push(6);
                o.extend_from_slice(&v.octets());
            }
        }
        o.extend_from_slice(&a.port().to_le_bytes());
    }
    let relais = i.adresse.relay_urls().next().map(|u| u.to_string()).filter(|u| u.len() <= 120).unwrap_or_default();
    o.push(relais.len() as u8);
    o.extend_from_slice(relais.as_bytes());
    let s = somme(&o);
    o.extend_from_slice(&s);
    let mut t = String::with_capacity(DEBUT.len() + o.len() * 8 / 5 + 2);
    t.push_str(DEBUT);
    let (mut tampon, mut bits) = (0u32, 0u32);
    for x in o {
        tampon = (tampon << 8) | x as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            t.push(LETTRES[((tampon >> bits) & 31) as usize] as char);
        }
        tampon &= (1 << bits) - 1;
    }
    if bits > 0 {
        t.push(LETTRES[((tampon << (5 - bits)) & 31) as usize] as char);
    }
    t
}

fn lettre(c: char) -> Option<u32> {
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        c => c,
    };
    LETTRES.iter().position(|&l| l as char == c).map(|p| p as u32)
}

struct Lecteur<'a>(&'a [u8]);
impl<'a> Lecteur<'a> {
    fn prendre(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn un(&mut self) -> Option<u8> {
        self.prendre(1).map(|o| o[0])
    }
}

/// `None` : ce n'est pas un code entier et juste.
pub fn lire(texte: &str) -> Option<Invitation> {
    if texte.len() > 4 * crate::api::CODE_MAX {
        return None;
    }
    let net: String = texte.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let tete = net.get(..DEBUT.len())?;
    if !tete.eq_ignore_ascii_case(DEBUT) {
        return None;
    }
    let mut o = Vec::with_capacity(net.len());
    let (mut tampon, mut bits) = (0u32, 0u32);
    for c in net[DEBUT.len()..].chars() {
        tampon = (tampon << 5) | lettre(c)?;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            o.push((tampon >> bits) as u8);
        }
        tampon &= (1 << bits) - 1;
    }
    let n = o.len().checked_sub(2)?;
    if somme(&o[..n]) != o[n..] {
        return None;
    }
    let mut l = Lecteur(&o[..n]);
    let secret: [u8; 16] = l.prendre(16)?.try_into().ok()?;
    let id = EndpointId::from_bytes(l.prendre(32)?.try_into().ok()?).ok()?;
    let mut adresses = Vec::new();
    let combien = l.un()? as usize;
    if combien > ADRESSES_MAX {
        return None;
    }
    for _ in 0..combien {
        let ip: IpAddr = match l.un()? {
            4 => <[u8; 4]>::try_from(l.prendre(4)?).ok()?.into(),
            6 => <[u8; 16]>::try_from(l.prendre(16)?).ok()?.into(),
            _ => return None,
        };
        let port = u16::from_le_bytes(l.prendre(2)?.try_into().ok()?);
        adresses.push(TransportAddr::Ip(SocketAddr::new(ip, port)));
    }
    let long = l.un()? as usize;
    let relais = std::str::from_utf8(l.prendre(long)?).ok()?;
    if !relais.is_empty() {
        adresses.push(TransportAddr::Relay(relais.parse().ok()?));
    }
    if !l.0.is_empty() {
        return None;
    }
    Some(Invitation { adresse: EndpointAddr::from_parts(id, adresses), secret })
}

#[cfg(test)]
mod essais {
    use super::*;

    fn exemple() -> Invitation {
        let id = iroh::SecretKey::from_bytes(&[7; 32]).public();
        let a = EndpointAddr::new(id).with_ip_addr("127.0.0.1:4242".parse().unwrap()).with_ip_addr("[::1]:9".parse().unwrap());
        Invitation { adresse: a, secret: *b"0123456789abcdef" }
    }

    #[test]
    fn aller_retour_et_tolerance() {
        let i = exemple();
        let t = ecrire(&i);
        assert!(t.len() < crate::api::CODE_MAX, "{}", t.len());
        assert!(lire(&t).unwrap() == i);
        let sale = format!("  {}-{}\r\n", &t[..20].to_lowercase(), &t[20..]);
        assert!(lire(&sale).unwrap() == i);
    }

    #[test]
    fn un_caractere_change_est_vu() {
        let t = ecrire(&exemple());
        for p in 0..t.len() {
            let mut o = t.clone().into_bytes();
            o[p] = if o[p] == b'7' { b'8' } else { b'7' };
            let faux = String::from_utf8(o).unwrap();
            assert!(lire(&faux).is_none_or(|i| i == exemple()), "place {p}");
        }
        for faux in ["", "HNH1", "HNH", "bonjour", "HNH1!!!!", &t[..t.len() - 3]] {
            assert!(lire(faux).is_none(), "{faux}");
        }
    }
}
