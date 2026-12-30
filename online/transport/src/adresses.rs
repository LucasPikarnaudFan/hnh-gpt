// SPDX-License-Identifier: GPL-3.0-or-later
//! Les adresses de ce PC, demandees a Windows seul (`GetAdaptersAddresses`, sans les passerelles) : ni WMI, ni question a la box, rien ne
//! sort. Et ce que chaque chemin permet d'en faire.

use hnh_contrat::Chemin;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr::null;
use windows_sys::Win32::Foundation::{ERROR_ADDRESS_NOT_ASSOCIATED, ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_SUCCESS};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_FRIENDLY_NAME, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, IpDadStatePreferred, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS};

/// Une adresse de ce PC, et la taille de son reseau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ici {
    pub ip: IpAddr,
    pub prefixe: u8,
}

/// Celles des cartes branchees, sans `127.0.0.1`.
pub fn de_ce_pc() -> io::Result<Vec<Ici>> {
    let sans = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_SKIP_FRIENDLY_NAME;
    let mut octets = 16 * 1024_u32;
    // Trop petit : Windows dit la bonne taille. Une carte peut se brancher entre deux appels.
    for _ in 0..4 {
        let mut place = vec![0u64; (octets as usize).div_ceil(8)];
        octets = 8 * place.len() as u32;
        let debut = place.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY : `place` a `octets` octets alignes sur 8 ; elle vit jusqu'a la fin de `lire`.
        match unsafe { GetAdaptersAddresses(AF_UNSPEC.into(), sans, null(), debut, &mut octets) } {
            ERROR_SUCCESS => return Ok(unsafe { lire(debut) }),
            ERROR_NO_DATA | ERROR_ADDRESS_NOT_ASSOCIATED => return Ok(Vec::new()),
            ERROR_BUFFER_OVERFLOW if octets < 1 << 20 => {}
            e => return Err(io::Error::from_raw_os_error(e.cast_signed())),
        }
    }
    Err(io::ErrorKind::ResourceBusy.into())
}

/// # Safety
/// `carte` : la liste que Windows vient de remplir, encore vivante.
unsafe fn lire(mut carte: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<Ici> {
    let mut r = Vec::new();
    // SAFETY : chaque pointeur de la liste est nul ou montre dans la meme memoire.
    unsafe {
        while let Some(c) = carte.as_ref() {
            let mut une = c.FirstUnicastAddress.cast_const();
            while let Some(a) = une.as_ref() {
                let sert = c.OperStatus == IfOperStatusUp && c.IfType != IF_TYPE_SOFTWARE_LOOPBACK && a.DadState == IpDadStatePreferred;
                r.extend(adresse(&a.Address).filter(|_| sert).map(|ip| Ici { ip, prefixe: a.OnLinkPrefixLength }));
                une = a.Next;
            }
            carte = c.Next;
        }
    }
    r
}

/// # Safety
/// `a` : rendue par Windows, avec sa vraie longueur.
unsafe fn adresse(a: &SOCKET_ADDRESS) -> Option<IpAddr> {
    let (p, long) = (a.lpSockaddr, usize::try_from(a.iSockaddrLength).ok()?);
    // SAFETY : la longueur est verifiee avant de lire plus que le genre ; tout motif d'octets est une adresse.
    unsafe {
        match p.as_ref()?.sa_family {
            AF_INET if long >= size_of::<SOCKADDR_IN>() => {
                Some(Ipv4Addr::from((*p.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr.to_ne_bytes()).into())
            }
            AF_INET6 if long >= size_of::<SOCKADDR_IN6>() => Some(Ipv6Addr::from((*p.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte).into()),
            _ => None,
        }
    }
}

/// Une adresse de la maison : personne ne la joint d'internet.
pub fn de_la_maison(ip: IpAddr) -> bool {
    matches!(ip.to_canonical(), IpAddr::V4(v) if v.is_private())
}

/// Une adresse qu'un PC d'une autre maison peut essayer.
fn du_dehors(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || v.is_multicast() || v.is_broadcast() || v.is_documentation()),
        // 2000::/3 : les adresses publiques.
        IpAddr::V6(v) => v.segments()[0] & 0xE000 == 0x2000,
    }
}

/// Est-ce que ce chemin a le droit d'aller a cette adresse, ou d'en recevoir quelqu'un ?
pub fn permise(chemin: Chemin, ip: IpAddr) -> bool {
    match chemin {
        Chemin::CePc => ip.to_canonical().is_loopback(),
        Chemin::Maison => de_la_maison(ip),
        Chemin::Direct => de_la_maison(ip) || du_dehors(ip),
        // Les joueurs ne voient que le relais.
        Chemin::Relais => false,
    }
}

/// Celles que l'hote donne dans son code, les plus utiles d'abord.
pub fn a_donner(chemin: Chemin, toutes: &[Ici]) -> Vec<Ici> {
    let mut r: Vec<Ici> = toutes.iter().copied().filter(|i| permise(chemin, i.ip)).collect();
    r.sort_by_key(|i| (de_la_maison(i.ip), i.ip.is_ipv6()));
    r
}

#[cfg(test)]
mod essais {
    use super::*;

    fn ip(t: &str) -> IpAddr {
        t.parse().unwrap()
    }

    #[test]
    fn chaque_chemin_a_ses_adresses() {
        // adresse, ce PC, la maison, direct
        let table = [
            ("127.0.0.1", true, false, false),
            ("::1", true, false, false),
            ("::ffff:127.0.0.1", true, false, false),
            ("192.168.1.20", false, true, true),
            ("10.1.2.3", false, true, true),
            ("172.31.0.9", false, true, true),
            ("172.32.0.9", false, false, true),
            ("8.8.8.8", false, false, true),
            ("::ffff:192.168.1.20", false, true, true),
            ("2001:4860::1", false, false, true),
            ("fe80::1", false, false, false),
            ("fd00::1", false, false, false),
            ("169.254.3.4", false, false, false),
            ("0.0.0.0", false, false, false),
            ("255.255.255.255", false, false, false),
            ("224.0.0.1", false, false, false),
            ("::", false, false, false),
            ("ff02::1", false, false, false),
        ];
        for (t, pc, maison, direct) in table {
            let vu = [Chemin::CePc, Chemin::Maison, Chemin::Direct, Chemin::Relais].map(|c| permise(c, ip(t)));
            assert_eq!(vu, [pc, maison, direct, false], "{t}");
        }
    }

    #[test]
    fn les_plus_utiles_d_abord() {
        let toutes = ["192.168.1.20", "fe80::1", "2001:4860::1", "26.1.2.3"].map(|t| Ici { ip: ip(t), prefixe: 24 });
        let dit = |c| a_donner(c, &toutes).into_iter().map(|i| i.ip.to_string()).collect::<Vec<_>>();
        assert_eq!(dit(Chemin::Direct), ["26.1.2.3", "2001:4860::1", "192.168.1.20"]);
        assert_eq!(dit(Chemin::Maison), ["192.168.1.20"]);
        assert!(dit(Chemin::CePc).is_empty() && dit(Chemin::Relais).is_empty());
    }

    /// Le vrai appel a Windows, sur ce PC : ne dit que des nombres, jamais les adresses.
    #[test]
    fn windows_repond() {
        let t = std::time::Instant::now();
        let r = de_ce_pc().unwrap();
        println!("{} adresses, dont {} de la maison, en {:?}", r.len(), r.iter().filter(|i| de_la_maison(i.ip)).count(), t.elapsed());
        assert!(r.iter().all(|i| !i.ip.is_loopback() && !i.ip.is_unspecified() && i.prefixe <= if i.ip.is_ipv4() { 32 } else { 128 }));
    }
}
