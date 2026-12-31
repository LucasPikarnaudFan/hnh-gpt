// SPDX-License-Identifier: GPL-3.0-or-later
//! Un relais imité, sur ce PC seulement, pour les essais. Le protocole est celui d'iroh-relay 1.7.0 (version 2), réduit à ce dont nos
//! services se servent. Comme le vrai (`server/clients.rs`) : une clé peut avoir plusieurs prises, la plus neuve reçoit, celle d'avant
//! reprend quand elle part ; un paquet pour une clé absente se perd sans un mot. Il croit la clé qu'on lui dit : la preuve entre joueurs
//! se fait de bout en bout, sans lui. Aucune dépendance : chaque essai peut le lancer.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

type Cle = [u8; 32];

struct Client {
    numero: u64,
    vers: Sender<(Instant, Vec<u8>)>,
    prise: TcpStream,
}

#[derive(Default)]
struct Dedans {
    clients: Mutex<HashMap<Cle, Vec<Client>>>,
    /// Qui a écrit à qui, et combien de fois : ce que chacun a pu apprendre.
    passes: Mutex<HashMap<(Cle, Cle), u64>>,
    coupes: Mutex<HashSet<Cle>>,
    retard_ms: AtomicU64,
    /// Un paquet sur tant se perd ; 0 : aucun.
    perte: AtomicU64,
    numero: AtomicU64,
    fin: AtomicBool,
}

pub struct Relais {
    pub adresse: String,
    dedans: Arc<Dedans>,
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Relais {
    /// `port` 0 : n'importe lequel.
    pub fn ouvrir(port: u16) -> Self {
        let porte = TcpListener::bind(("127.0.0.1", port)).expect("une prise sur ce PC");
        let adresse = format!("http://127.0.0.1:{}/", porte.local_addr().unwrap().port());
        let dedans = Arc::new(Dedans::default());
        let d = dedans.clone();
        std::thread::spawn(move || {
            for prise in porte.incoming() {
                if d.fin.load(SeqCst) {
                    return;
                }
                let (Ok(prise), d) = (prise, d.clone()) else { continue };
                std::thread::spawn(move || drop(servir(&d, prise)));
            }
        });
        Self { adresse, dedans }
    }
    /// Chaque paquet attend ce temps au relais : une liaison lente.
    pub fn ralentir(&self, ms: u64) {
        self.dedans.retard_ms.store(ms, SeqCst);
    }
    /// Un paquet sur `n` se perd.
    pub fn perdre(&self, n: u64) {
        self.dedans.perte.store(n, SeqCst);
    }
    /// Plus rien ne passe de lui ni vers lui, sans que personne ne l'apprenne : un câble arraché.
    pub fn couper(&self, qui: &Cle, oui: bool) {
        let mut c = verrou(&self.dedans.coupes);
        if oui { c.insert(*qui) } else { c.remove(qui) };
    }
    /// Paquets passés de l'un à l'autre depuis le début.
    pub fn passes(&self, de: &Cle, vers: &Cle) -> u64 {
        verrou(&self.dedans.passes).get(&(*de, *vers)).copied().unwrap_or(0)
    }
    /// Combien de prises cette clé tient ici.
    pub fn prises(&self, qui: &Cle) -> usize {
        verrou(&self.dedans.clients).get(qui).map_or(0, Vec::len)
    }
}

impl Drop for Relais {
    fn drop(&mut self) {
        self.dedans.fin.store(true, SeqCst);
        verrou(&self.dedans.clients).values().flatten().for_each(|c| drop(c.prise.shutdown(Shutdown::Both)));
        let _ = TcpStream::connect(self.adresse.trim_start_matches("http://").trim_end_matches('/'));
    }
}

fn servir(d: &Arc<Dedans>, mut prise: TcpStream) -> io::Result<()> {
    prise.set_nodelay(true)?;
    let mut lecture = BufReader::new(prise.try_clone()?);
    let (mut premiere, mut cle_ws, mut ligne) = (String::new(), String::new(), String::new());
    loop {
        ligne.clear();
        if lecture.read_line(&mut ligne)? == 0 {
            return Ok(());
        }
        let l = ligne.trim_end();
        if premiere.is_empty() {
            premiere = l.to_owned();
        } else if l.is_empty() {
            break;
        } else if let Some((nom, valeur)) = l.split_once(':')
            && nom.eq_ignore_ascii_case("sec-websocket-key")
        {
            cle_ws = valeur.trim().to_owned();
        }
    }
    if !premiere.starts_with("GET /relay") || cle_ws.is_empty() {
        let etat = if premiere.contains("generate_204") { "204 No Content" } else { "200 OK" };
        return prise.write_all(format!("HTTP/1.1 {etat}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
    }
    let accepte = base64(&sha1(format!("{cle_ws}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
    prise.write_all(
        format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accepte}\r\nSec-WebSocket-Protocol: iroh-relay-v2\r\n\r\n").as_bytes(),
    )?;
    // Le défi, la réponse (la clé, puis une signature que ce relais ne vérifie pas), l'accord.
    ecrire(&mut prise, &[&[0u8][..], &[7; 16]].concat())?;
    let reponse = lire(&mut lecture)?;
    let debut = if reponse.len() == 98 { 1 } else { 2 };
    let moi: Cle = reponse.get(debut..debut + 32).and_then(|o| o.try_into().ok()).filter(|_| reponse[0] == 1).ok_or(io::ErrorKind::InvalidData)?;
    if verrou(&d.coupes).contains(&moi) {
        return Err(io::ErrorKind::NotConnected.into());
    }
    ecrire(&mut prise, &[2])?;

    let (vers, file) = channel::<(Instant, Vec<u8>)>();
    let mut sortie = prise.try_clone()?;
    std::thread::spawn(move || {
        while let Ok((quand, o)) = file.recv() {
            std::thread::sleep(quand.saturating_duration_since(Instant::now()));
            if ecrire(&mut sortie, &o).is_err() {
                return;
            }
        }
    });
    let numero = d.numero.fetch_add(1, SeqCst);
    {
        let mut clients = verrou(&d.clients);
        let siennes = clients.entry(moi).or_default();
        if let Some(avant) = siennes.last() {
            let _ = avant.vers.send((Instant::now(), vec![13, 1]));
        }
        siennes.push(Client { numero, vers: vers.clone(), prise: prise.try_clone()? });
    }
    while let Ok(o) = lire(&mut lecture) {
        match o.first() {
            // Le câble arraché emporte aussi les battements : c'est à cela que l'autre bout le remarque.
            Some(9) if o.len() == 9 && !verrou(&d.coupes).contains(&moi) => {
                let quand = Instant::now() + Duration::from_millis(d.retard_ms.load(SeqCst));
                drop(vers.send((quand, [&[10][..], &o[1..]].concat())));
            }
            Some(4 | 5) if o.len() > 33 => {
                let a: Cle = o[1..33].try_into().unwrap();
                let coupe = {
                    let coupes = verrou(&d.coupes);
                    coupes.contains(&moi) || coupes.contains(&a)
                };
                let perte = d.perte.load(SeqCst);
                if coupe || (perte > 0 && d.numero.fetch_add(1, SeqCst) % perte == 0) {
                    continue;
                }
                if let Some(c) = verrou(&d.clients).get(&a).and_then(|l| l.last()) {
                    let quand = Instant::now() + Duration::from_millis(d.retard_ms.load(SeqCst));
                    let _ = c.vers.send((quand, [&[o[0] + 2][..], &moi, &o[33..]].concat()));
                    *verrou(&d.passes).entry((moi, a)).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let mut clients = verrou(&d.clients);
    let plus_rien = clients.get_mut(&moi).is_some_and(|l| {
        l.retain(|c| c.numero != numero);
        l.is_empty()
    });
    if plus_rien {
        clients.remove(&moi);
        // Comme le vrai : ceux à qui il a écrit apprennent qu'il n'est plus là.
        for ((_, a), _) in verrou(&d.passes).iter().filter(|((de, _), _)| *de == moi) {
            if let Some(c) = clients.get(a).and_then(|l| l.last()) {
                let _ = c.vers.send((Instant::now(), [&[8][..], &moi].concat()));
            }
        }
    }
    prise.shutdown(Shutdown::Both)
}

// ---- WebSocket : des messages binaires entiers, rien d'autre ----

fn ecrire(vers: &mut TcpStream, o: &[u8]) -> io::Result<()> {
    let mut t = vec![0x82];
    match o.len() {
        n @ 0..126 => t.push(n as u8),
        n @ 126..65536 => t.extend([&[126][..], &(n as u16).to_be_bytes()].concat()),
        n => t.extend([&[127][..], &(n as u64).to_be_bytes()].concat()),
    }
    t.extend_from_slice(o);
    vers.write_all(&t)
}

fn lire(de: &mut impl Read) -> io::Result<Vec<u8>> {
    loop {
        let mut t = [0u8; 2];
        de.read_exact(&mut t)?;
        let n = match t[1] & 127 {
            126 => {
                let mut b = [0; 2];
                de.read_exact(&mut b)?;
                u64::from(u16::from_be_bytes(b))
            }
            127 => {
                let mut b = [0; 8];
                de.read_exact(&mut b)?;
                u64::from_be_bytes(b)
            }
            n => u64::from(n),
        };
        let mut masque = [0u8; 4];
        if t[1] & 128 != 0 {
            de.read_exact(&mut masque)?;
        }
        if n > 1 << 20 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut o = vec![0; n as usize];
        de.read_exact(&mut o)?;
        o.iter_mut().enumerate().for_each(|(i, x)| *x ^= masque[i % 4]);
        match t[0] & 15 {
            2 => return Ok(o),
            8 => return Err(io::ErrorKind::ConnectionAborted.into()),
            _ => {}
        }
    }
}

fn base64(o: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    o.chunks(3).flat_map(|c| {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        let garde = c.len() + 1;
        (0..4).map(move |i| if i < garde { L[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

fn sha1(m: &[u8]) -> [u8; 20] {
    let mut h = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let mut plein = m.to_vec();
    plein.push(0x80);
    while plein.len() % 64 != 56 {
        plein.push(0);
    }
    plein.extend((m.len() as u64 * 8).to_be_bytes());
    for bloc in plein.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..80 {
            w[i] = if i < 16 { u32::from_be_bytes(bloc[4 * i..4 * i + 4].try_into().unwrap()) } else { (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) };
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, x) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5A82_7999),
                1 => (b ^ c ^ d, 0x6ED9_EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*x);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut r = [0; 20];
    h.iter().enumerate().for_each(|(i, x)| r[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes()));
    r
}
