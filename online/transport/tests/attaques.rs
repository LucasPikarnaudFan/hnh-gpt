// SPDX-License-Identifier: GPL-3.0-or-later
//! En face de l'hote : un programme casse, ou quelqu'un de mal intentionne qui a le bon code et ecrit ses octets lui-meme.

use hnh_online::api::*;
use hnh_online::code::{self, Invitation};
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::statut::Statut;
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, RelayMode, SecretKey};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };

fn attendre(quoi: &str, secondes: u64, mut f: impl FnMut() -> bool) -> Duration {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}");
        std::thread::sleep(Duration::from_millis(2));
    }
    t.elapsed()
}

fn heberger() -> (Arc<Partie>, Invitation) {
    let h = Partie::heberger(LOCAL).unwrap();
    attendre("le code", 5, || !h.code().is_empty());
    let i = code::lire(&h.code()).unwrap();
    (h, i)
}

fn dans<F: Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
}

async fn bout() -> Endpoint {
    let b = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).clear_address_lookup().clear_ip_transports();
    b.bind_addr("127.0.0.1:0").unwrap().bind().await.unwrap()
}

fn poignee(secret: [u8; 16], version: u32) -> Vec<u8> {
    [b"HNH1", &version.to_le_bytes()[..], &secret, &[0; 20]].concat()
}

/// Entre comme un vrai invite ; rend la premiere reponse de l'hote (0 : accepte).
async fn entrer(b: &Endpoint, vers: &EndpointAddr, octets: &[u8]) -> Option<(u8, Connection, SendStream, RecvStream)> {
    let conn = b.connect(vers.clone(), b"hnh/en-ligne/1").await.ok()?;
    let (mut envoi, mut lecture) = conn.open_bi().await.ok()?;
    envoi.write_all(octets).await.ok()?;
    let mut rep = [0u8; 22];
    lecture.read_exact(&mut rep).await.ok()?;
    Some((rep[0], conn, envoi, lecture))
}

fn trame(sorte: u8, numero: u32, octets: &[u8]) -> Vec<u8> {
    [&(octets.len() as u32 + 5).to_le_bytes()[..], &[sorte], &numero.to_le_bytes(), octets].concat()
}

/// Des trames fausses sur le flux : la liaison est coupee, sa place rendue, et le vrai invite d'a cote n'a rien senti.
#[test]
fn trames_fausses() {
    let (h, i) = heberger();
    let ami = Partie::rejoindre(&h.code(), LOCAL).unwrap();
    attendre("l'ami", 8, || ami.presents() == 0b11);
    let fausses: [(&str, Vec<u8>); 6] = [
        ("quatre milliards d'octets annonces", vec![0xFF; 64]),
        ("une longueur trop courte", [&3u32.to_le_bytes()[..], &[0; 40]].concat()),
        ("un message trop long", trame(0, 1, &[7; 1101])),
        ("une sorte inconnue", trame(9, 1, &[1, 2, 3])),
        ("un numero saute", trame(0, 5, &[1, 2, 3])),
        ("un accuse de ce qui n'est pas parti", trame(1, 4_000_000_000, &[])),
    ];
    for (quoi, octets) in fausses {
        dans(async {
            let b = bout().await;
            let (r, conn, mut envoi, _lecture) = entrer(&b, &i.adresse, &poignee(i.secret, VERSION)).await.unwrap();
            assert_eq!(r, 0);
            envoi.write_all(&octets).await.unwrap();
            let t = Instant::now();
            let fin = tokio::time::timeout(Duration::from_secs(3), conn.closed()).await;
            println!("{quoi} : {} en {:?}", fin.map_or("pas coupe".into(), |e| e.to_string()), t.elapsed());
            assert!(conn.close_reason().is_some(), "{quoi} : coupe");
        });
        attendre("la place rendue", 2, || h.presents() == 0b11);
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((ami.phase(), ami.refus.load(SeqCst)), (DEDANS, 0));
    let partis = std::iter::from_fn(|| ami.evenement()).filter(|e| e.sorte == 12).count();
    assert_eq!(partis, 6, "six fois quelqu'un est venu et reparti");
}

/// Des messages bien poses mais abimes dedans : refuses un par un, puis coupe. Un datagramme trop long : refuse, jamais lu.
#[test]
fn messages_abimes() {
    let (h, i) = heberger();
    dans(async {
        let b = bout().await;
        let (_, conn, mut envoi, _lecture) = entrer(&b, &i.adresse, &poignee(i.secret, VERSION)).await.unwrap();
        for n in 0..10u8 {
            conn.send_datagram(vec![0x4E, 1, 1, n, 0, 0, 0, 1, 1, 2, 3].into()).unwrap();
        }
        let mut trop_long = vec![0x4E, 1, 1, 1];
        trop_long.resize(conn.max_datagram_size().unwrap(), 0);
        println!("plus grand datagramme : {} octets ; un de nos messages en fait 1100 au plus", trop_long.len());
        assert!(trop_long.len() > 1100);
        conn.send_datagram(trop_long.into()).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(conn.close_reason().is_none(), "onze messages abimes : pas encore coupe");
        assert_eq!(h.refus.load(SeqCst), 11);
        for n in 1..=9 {
            envoi.write_all(&trame(0, n, b"\x4E\x01\x02\x01....abime")).await.unwrap();
        }
        tokio::time::timeout(Duration::from_secs(3), conn.closed()).await.expect("vingt : coupe");
    });
    attendre("la place rendue", 2, || h.presents() == 1);
}

/// Un code bien ecrit, mais faux : autre secret, autre version, autre programme, autre hote, autre PC.
#[test]
fn faux_codes_bien_ecrits() {
    let (h, i) = heberger();
    dans(async {
        let b = bout().await;
        for (octets, voulu) in [(poignee([9; 16], VERSION), 1), (poignee(i.secret, VERSION - 1), 3), (poignee(i.secret, VERSION + 1), 3), ([b"GTA6", &poignee(i.secret, VERSION)[4..]].concat(), 3)] {
            assert_eq!(entrer(&b, &i.adresse, &octets).await.unwrap().0, voulu);
        }
        assert!(b.connect(i.adresse.clone(), b"autre/1").await.is_err(), "un autre programme");
        // L'adresse est la bonne, l'hote attendu un autre : le chiffrement refuse avant tout message.
        let mut autre = EndpointAddr::new(SecretKey::from_bytes(&[7; 32]).public());
        for a in i.adresse.ip_addrs() {
            autre = autre.with_ip_addr(*a);
        }
        assert!(entrer(&b, &autre, &poignee(i.secret, VERSION)).await.is_none());
    });
    for ailleurs in ["192.168.1.20:4242", "8.8.8.8:443", "[2001:db8::1]:443", "0.0.0.0:4242"] {
        let dehors = Invitation { adresse: EndpointAddr::new(i.adresse.id).with_ip_addr(ailleurs.parse().unwrap()), secret: i.secret };
        assert_eq!(Partie::rejoindre(&code::ecrire(&dehors), LOCAL).err(), Some(Statut::InternetFerme), "{ailleurs}");
    }
    assert_eq!(h.presents(), 1);
    assert!(h.evenement().is_none(), "l'hote n'a vu entrer personne");
}

/// Dix programmes ouvrent la porte et se taisent : un vrai invite entre quand meme.
#[test]
fn portes_tenues_ouvertes() {
    let (h, i) = heberger();
    let (dire, savoir) = std::sync::mpsc::channel();
    let vers = i.adresse.clone();
    std::thread::spawn(move || {
        dans(async {
            let mut tenues = Vec::new();
            for _ in 0..10 {
                let b = bout().await;
                let c = b.connect(vers.clone(), b"hnh/en-ligne/1").await;
                tenues.push((b, c));
            }
            dire.send(tenues.iter().filter(|t| t.1.is_ok()).count()).unwrap();
            tokio::time::sleep(Duration::from_secs(14)).await;
        });
    });
    println!("{} portes tenues", savoir.recv().unwrap());
    let ami = Partie::rejoindre(&h.code(), LOCAL).unwrap();
    let t = attendre("l'ami entre quand meme", 14, || ami.phase() == DEDANS);
    println!("un vrai invite entre en {t:?}");
}

/// Cinq amis entrent au meme instant : trois places, trois joueurs, deux refus, et chacun a sa place a lui.
#[test]
fn cinq_a_la_fois() {
    let (h, _) = heberger();
    let c = h.code();
    let amis: Vec<_> = (0..5).map(|_| Partie::rejoindre(&c, LOCAL).unwrap()).collect();
    attendre("cinq reponses", 10, || amis.iter().all(|a| matches!(a.phase(), DEDANS | PERDU)));
    let mut places: Vec<_> = amis.iter().filter(|a| a.phase() == DEDANS).map(|a| a.place()).collect();
    places.sort();
    assert_eq!(places, [1, 2, 3]);
    assert_eq!(amis.iter().filter(|a| a.statut() == Statut::Pleine).count(), 2);
    attendre("les quatre se voient", 3, || h.presents() == 15 && amis.iter().filter(|a| a.presents() == 15).count() == 3);
}
