// SPDX-License-Identifier: GPL-3.0-or-later
//! `contrat::Paquet` sur un flux a lui : longueur (u32), sorte (u8), du JSON. La longueur est bornee avant de lire. Seul un etat entier
//! depasse : il part en morceaux pleins, le dernier a part, et l'hote seul a le droit d'en envoyer.

use hnh_contrat::{Paquet, Refus};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::time::timeout;

/// Un paquet entier, ou un morceau d'etat.
pub const MORCEAU: usize = 256 * 1024;
pub const ETAT_MAX: usize = 8 * 1024 * 1024;
/// Ce qu'ils prennent une fois lus (`poids`).
const POIDS_ETAT: usize = 48 << 20;
const POIDS_AUTRE: usize = 4 << 20;
const DERNIER: u8 = 0;
const SUITE: u8 = 1;
/// Une fois l'en-tete recu, le reste du morceau suit : une ligne a 70 kbit par seconde y arrive.
const DELAI: Duration = Duration::from_secs(30);

fn est_un_etat(p: &Paquet) -> bool {
    matches!(p, Paquet::Etat(_) | Paquet::Admis { .. })
}

pub fn trop_lourd() -> Refus {
    Refus::nouveau("paquet.lourd", "L'autre PC envoie plus de données que le tien ne doit en garder : la liaison est coupée.")
}

/// La memoire que prennent des octets de JSON une fois lus, comptee au large : des petits objets pesent cent fois leur texte.
pub fn poids(o: &[u8]) -> usize {
    let (mut texte, mut saute, mut p) = (false, false, 2 * o.len());
    for &c in o {
        match c {
            _ if saute => saute = false,
            b'\\' if texte => saute = true,
            b'"' => texte = !texte,
            b'{' if !texte => p += 640,
            b'[' if !texte => p += 128,
            b',' if !texte => p += 100,
            _ => {}
        }
    }
    p
}

/// Un etat que ce PC ne doit pas garder : son hote l'enverrait en vain, ou le gonfle fait apres fait.
pub fn etat_trop_lourd(e: &hnh_contrat::Instantane) -> bool {
    serde_json::to_vec(e).map_or(true, |o| o.len() > ETAT_MAX || poids(&o) > POIDS_ETAT)
}

/// Tous ses octets, morceaux compris. Trop lourd : refuse ici, rien ne part.
pub fn ecrire(p: &Paquet) -> Result<Vec<u8>, Refus> {
    let lourd = || Refus::nouveau("paquet.lourd", "Ce message est trop lourd pour partir.");
    let j = serde_json::to_vec(p).map_err(|_| lourd())?;
    if j.len() > if est_un_etat(p) { ETAT_MAX } else { MORCEAU } {
        return Err(lourd());
    }
    let mut o = Vec::with_capacity(j.len() + 5 * (j.len() / MORCEAU + 1));
    let mut morceaux = j.chunks(MORCEAU).peekable();
    while let Some(m) = morceaux.next() {
        o.extend_from_slice(&(m.len() as u32).to_le_bytes());
        o.push(if morceaux.peek().is_some() { SUITE } else { DERNIER });
        o.extend_from_slice(m);
    }
    Ok(o)
}

/// Le paquet suivant et son poids, regarde avant de le lire. `None` : le flux est fini ou coupe. Un refus : ce que notre code n'ecrit jamais, la liaison doit finir.
pub async fn lire(flux: &mut (impl AsyncRead + Unpin), de_l_hote: impl Fn() -> bool) -> Result<Option<(Paquet, usize)>, Refus> {
    let faux = || Refus::nouveau("paquet.faux", "Un message illisible est arrivé : la liaison est coupée.");
    let mut o = Vec::new();
    loop {
        let mut t = [0u8; 5];
        // Rien a dire n'est pas une faute ; un etat commence se finit.
        let lu = if o.is_empty() { Ok(flux.read_exact(&mut t).await) } else { timeout(DELAI, flux.read_exact(&mut t)).await };
        match lu {
            Ok(Ok(_)) => {}
            Ok(Err(_)) => return Ok(None),
            Err(_) => return Err(faux()),
        }
        let n = u32::from_le_bytes([t[0], t[1], t[2], t[3]]) as usize;
        let juste = match t[4] {
            DERNIER => (1..=MORCEAU).contains(&n),
            SUITE => de_l_hote() && n == MORCEAU,
            _ => false,
        };
        let avant = o.len();
        if !juste || avant + n > ETAT_MAX {
            return Err(faux());
        }
        o.resize(avant + n, 0);
        match timeout(DELAI, flux.read_exact(&mut o[avant..])).await {
            Ok(Ok(_)) => {}
            Ok(Err(_)) => return Ok(None),
            Err(_) => return Err(faux()),
        }
        if t[4] == DERNIER {
            break;
        }
    }
    let lourd = poids(&o);
    if lourd > if de_l_hote() { POIDS_ETAT } else { POIDS_AUTRE } {
        return Err(trop_lourd());
    }
    let p: Paquet = serde_json::from_slice(&o).map_err(|_| faux())?;
    match est_un_etat(&p) {
        false if o.len() > MORCEAU => Err(faux()),
        false if lourd > POIDS_AUTRE => Err(trop_lourd()),
        _ => Ok(Some((p, lourd))),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_contrat::{EtatModule, Instantane, PROTOCOLE};
    use serde_json::Value;

    fn dans<F: Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }
    fn tous(octets: &[u8], de_l_hote: bool) -> Result<Vec<Paquet>, String> {
        dans(async {
            let (mut flux, mut r) = (octets, Vec::new());
            while let Some((p, _)) = lire(&mut flux, || de_l_hote).await.map_err(|e| e.code)? {
                r.push(p);
            }
            Ok(r)
        })
    }
    fn dit(texte: String) -> Paquet {
        Paquet::Message { de: None, groupe: false, texte }
    }
    fn etat(octets: usize) -> Paquet {
        let etat = Value::String("e".repeat(octets));
        let modules = [("gros".to_owned(), EtatModule { version: 1, etat })].into();
        Paquet::Etat(Box::new(Instantane { protocole: PROTOCOLE, epoque: 1, seq: 7, modules, vus: Vec::new() }))
    }

    #[test]
    fn aller_retour_petits_et_gros() {
        let p = [Paquet::Adieu, dit("Salut, ça va ?\t\0".into()), etat(10), etat(MORCEAU), etat(3 * MORCEAU + 5), Paquet::Attente];
        let o: Vec<u8> = p.iter().flat_map(|p| ecrire(p).unwrap()).collect();
        assert_eq!(tous(&o, true).unwrap(), p);
        // Coupe n'importe ou : ce qui etait entier est lu, le reste est oublie sans faute.
        let deux: Vec<u8> = p[..2].iter().flat_map(|p| ecrire(p).unwrap()).collect();
        for n in 0..deux.len() {
            assert!(tous(&deux[..n], true).unwrap().len() < 2, "{n}");
        }
    }

    #[test]
    fn trop_lourd_ne_part_pas() {
        assert_eq!(ecrire(&dit("x".repeat(MORCEAU))).unwrap_err().code, "paquet.lourd");
        assert_eq!(ecrire(&etat(ETAT_MAX)).unwrap_err().code, "paquet.lourd");
        assert!(ecrire(&etat(ETAT_MAX - 1000)).is_ok());
    }

    /// De tout petits objets pesent cent fois leur texte : refuses avant d'etre lus, chez l'invite comme chez l'hote.
    #[test]
    fn des_miettes_pesent_lourd() {
        let miettes = |n: usize| {
            let etat = vec![serde_json::json!({"a": 1}); n].into();
            Instantane { protocole: PROTOCOLE, epoque: 1, seq: 7, modules: [("m".to_owned(), EtatModule { version: 1, etat })].into(), vus: Vec::new() }
        };
        assert!(!etat_trop_lourd(&miettes(10_000)) && etat_trop_lourd(&miettes(100_000)));
        let o = |n| ecrire(&Paquet::Etat(Box::new(miettes(n)))).unwrap();
        assert!(tous(&o(10_000), true).is_ok());
        assert_eq!(tous(&o(100_000), true).unwrap_err(), "paquet.lourd");
        let demande = |n| ecrire(&Paquet::Campagne(vec![serde_json::json!({}); n].into())).unwrap();
        assert!(tous(&demande(1_000), false).is_ok());
        assert_eq!(tous(&demande(20_000), false).unwrap_err(), "paquet.lourd");
        // Dans un texte, ces signes ne pesent rien.
        assert_eq!(poids(br#""{[,\"{[,""#), 20);
    }

    #[test]
    fn ce_que_notre_code_n_ecrit_jamais() {
        let cadre = |n: u32, sorte: u8, corps: &[u8]| [&n.to_le_bytes()[..], &[sorte], corps].concat();
        let gros = ecrire(&etat(MORCEAU)).unwrap();
        let profond = [&br#"{"p":"campagne","c":"#[..], &[b'['; 5000]].concat();
        let fausses = [
            ("quatre milliards d'octets annonces", vec![0xFF; 64]),
            ("rien", cadre(0, 0, &[])),
            ("un octet de trop", cadre(MORCEAU as u32 + 1, 0, &[b' '; 64])),
            ("une sorte inconnue", cadre(2, 7, b"{}")),
            ("un morceau pas plein", cadre(2, 1, b"{}")),
            ("pas du JSON", cadre(4, 0, b"\xFF\0ab")),
            ("un paquet inconnu", cadre(9, 0, br#"{"p":"x"}"#)),
            ("des crochets sans fin", cadre(profond.len() as u32, 0, &profond)),
        ];
        for (quoi, o) in &fausses {
            assert_eq!(tous(o, true).unwrap_err(), "paquet.faux", "{quoi}");
        }
        // Un etat en morceaux vient de l'hote seul, et il finit : au-dela de 8 Mo, plus rien n'est lu.
        assert_eq!(tous(&gros, false).unwrap_err(), "paquet.faux");
        let sans_fin = cadre(MORCEAU as u32, 1, &vec![b' '; MORCEAU]).repeat(ETAT_MAX / MORCEAU + 1);
        assert_eq!(tous(&sans_fin, true).unwrap_err(), "paquet.faux");
        // Un message ordinaire ne passe pas en morceaux.
        let j = serde_json::to_vec(&dit("x".repeat(MORCEAU))).unwrap();
        let deguise = [cadre(MORCEAU as u32, 1, &j[..MORCEAU]), cadre((j.len() - MORCEAU) as u32, 0, &j[MORCEAU..])].concat();
        assert_eq!(tous(&deguise, true).unwrap_err(), "paquet.faux");
    }
}
