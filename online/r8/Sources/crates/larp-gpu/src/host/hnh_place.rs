//! HNH (`LARP_HNH_CARTE_PLACE`, [`crate::cardmem::hnh_carte_place`]) : la vraie carte, arrêtée le temps de sortir des tas et de
//! les ramener.
//!
//! Une liste qui lit un tas sorti fait perdre la carte. Tous nos envois, sur les trois files et de tous les fils, passent par
//! [`crate::residency::execute`]. L'arrêt prend le verrou des envois et attend les vols, ferme ce passage, puis attend que chaque
//! file ait fini tout ce qu'elle avait reçu. Le passage ne se rouvre qu'une fois les tas revenus : entre les deux, aucune liste
//! n'est en vol et aucune ne peut partir. Un tas qui ne revient pas en dix secondes ferme le jeu, avec un message.

use std::sync::{MutexGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use super::*;
use crate::cardmem::hnh_carte_place::{REFUS, Refus, a_la_place, refus};

/// Le plus qu'on attende les files, les vols déjà posés : ce qui reste est court (des copies), ou la carte est trop chargée.
const ATTENTE: Duration = Duration::from_millis(25);

pub(crate) struct Arret {
    host: &'static Host,
    barrieres: [ID3D12Fence; 3],
    valeur: u64,
    tenu: Option<(RwLockWriteGuard<'static, ()>, MutexGuard<'static, [u64; 2]>)>,
}

impl Arret {
    pub(crate) fn neuf() -> Option<Self> {
        let host = host()?;
        // SAFETY: des créations simples.
        let barriere = || unsafe { host.device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) }.ok();
        Some(Self { host, barrieres: [barriere()?, barriere()?, barriere()?], valeur: 0, tenu: None })
    }

    fn objets(lot: &[ID3D12Heap]) -> Vec<Option<ID3D12Pageable>> {
        lot.iter().filter_map(|t| t.cast().ok()).map(Some).collect()
    }
}

impl crate::cardmem::hnh_carte_place::Carte for Arret {
    type Tas = ID3D12Heap;

    fn arreter(&mut self) -> bool {
        let mut envois = self.host.submitted.lock().unwrap_or_else(|e| e.into_inner());
        self.host.settle(&mut envois, WHY_SYNC);
        let passage = crate::residency::fermer();
        self.valeur += 1;
        let files = [&self.host.queues[0], &self.host.queues[1], &self.host.copy_queue];
        for (file, barriere) in files.into_iter().zip(&self.barrieres) {
            // SAFETY: notre file et notre barrière, tenue par `self` jusqu'à la fin du programme.
            if unsafe { file.Signal(barriere, self.valeur) }.is_err() {
                return false;
            }
        }
        let debut = Instant::now();
        // SAFETY: une question simple (`u64::MAX` une fois la carte perdue).
        while self.barrieres.iter().any(|b| unsafe { b.GetCompletedValue() } < self.valeur) {
            if debut.elapsed() > ATTENTE {
                return false;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        self.tenu = Some((passage, envois));
        true
    }

    fn place(&mut self) -> bool {
        crate::cardmem::fresh_figures().is_some_and(|f| a_la_place(&f))
    }

    fn sortir(&mut self, lot: &[ID3D12Heap]) -> bool {
        // SAFETY: des tas vivants que rien ne lit et que rien ne pourra lire avant [`Self::relancer`].
        self.tenu.is_some() && unsafe { self.host.device.Evict(&Self::objets(lot)) }.is_ok()
    }

    fn ramener(&mut self, lot: &[ID3D12Heap]) -> bool {
        // SAFETY: les tas que [`Self::sortir`] vient de sortir.
        let Err(e) = (unsafe { self.host.device.MakeResident(&Self::objets(lot)) }) else { return true };
        static DIT: AtomicBool = AtomicBool::new(false);
        if !DIT.swap(true, Ordering::Relaxed) {
            tracing::warn!(error = %e, "place sur la carte (HNH) : un lot refuse de revenir, un tas a la fois (dit une fois)");
        }
        // SAFETY: une question simple. La carte perdue, il n'y a plus rien à protéger.
        unsafe { self.host.device.GetDeviceRemovedReason() }.is_err()
    }

    fn patienter(&mut self, fois: u32) {
        match refus(fois) {
            Refus::Attendre => {}
            Refus::FaireDeLaPlace => {
                let rendus = crate::heaps::rendre_les_vides() >> 20;
                let pris = crate::cardmem::fresh_figures().map(|f| [f.used >> 20, f.budget >> 20]);
                tracing::warn!(
                    rendus,
                    ?pris,
                    "place sur la carte (HNH) : un tas ne revient pas, {fois} refus ; la carte attend (Mio de nos tas vides \
                     rendus ; pris et budget)"
                );
            }
            Refus::Fermer => fail(format_args!(
                "La carte graphique n'a plus de place, sans doute prise par un autre programme (vidéo, montage, 3D). Fermez-le, puis \
                 relancez le jeu. (Un tas sorti de la carte n'a pas pu y revenir en dix secondes ; sans lui, l'image suivante \
                 aurait fait perdre la carte.)"
            )),
        }
        std::thread::sleep(REFUS);
    }

    fn relancer(&mut self) {
        self.tenu = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cardmem::hnh_carte_place::{Carte, retour};
    use crate::heaps::{Kind, chauds, tiles};

    const OCTETS: u64 = 4 << 20;

    fn tampon(host: &Host, sorte: D3D12_HEAP_TYPE, etat: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(OCTETS) };
        let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
        let mut fait: Option<ID3D12Resource> = None;
        // SAFETY: une création simple.
        unsafe { host.device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait) }.unwrap();
        fait.unwrap()
    }

    /// Le tas lu et ce que la carte en écrit, pour deux fils.
    struct Lus(ID3D12Resource, ID3D12Resource);
    // SAFETY: les objets de Direct3D 12 servent à plusieurs fils.
    unsafe impl Sync for Lus {}

    impl Lus {
        fn relire(&self, host: &Host) {
            copier(host, &self.1, &self.0);
        }
    }

    /// Copie un tampon dans un autre par le passage de tous nos envois, et attend la carte.
    fn copier(host: &Host, vers: &ID3D12Resource, de: &ID3D12Resource) {
        // SAFETY: des objets vivants jusqu'à la fin de l'envoi, attendue ici.
        unsafe {
            let memoire: ID3D12CommandAllocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let liste: ID3D12GraphicsCommandList =
                host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &memoire, None).unwrap();
            liste.CopyBufferRegion(vers, 0, de, 0, OCTETS);
            liste.Close().unwrap();
            let fini: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            crate::residency::execute(&host.queues[0], &[Some(liste.cast().unwrap())]);
            host.queues[0].Signal(&fini, 1).unwrap();
            fini.SetEventOnCompletion(1, HANDLE::default()).unwrap();
            assert_eq!(fini.GetCompletedValue(), 1, "la carte est perdue");
        }
    }

    /// Le vrai arrêt, sur la carte logicielle : un fil envoie sans cesse des listes qui lisent le tas, l'autre le sort et le
    /// ramène. Rien ne se bloque, et les octets restent.
    /// `HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1 LARP_HNH_CARTE_PLACE=1`, avec `--ignored`.
    #[test]
    #[ignore = "carte logicielle : trois réglages à poser"]
    fn un_tas_fait_l_aller_et_retour_pendant_que_des_listes_partent() {
        assert!(carte_logicielle() && crate::cardmem::hnh_carte_place::active());
        let host = offline_host().expect("la carte logicielle");
        let morceau = tiles(&host.device, Kind::Card, crate::hostmem::Pool::RayTracing, OCTETS).expect("un tas");
        assert!(chauds().iter().any(|(t, n)| t == morceau.heap() && *n == OCTETS), "le tas est parmi ceux à ramener");
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(OCTETS) };
        let mut fait: Option<ID3D12Resource> = None;
        // SAFETY: une création simple, dans un tas à nous.
        unsafe {
            host.device.CreatePlacedResource(morceau.heap(), morceau.at(), &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut fait)
        }
        .unwrap();
        let place = fait.unwrap();
        let montee = tampon(host, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
        let descente = tampon(host, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
        let mots: Vec<u32> = (0..OCTETS as u32 / 4).map(|i| i.wrapping_mul(0x9e37_79b9)).collect();
        let mut m = std::ptr::null_mut();
        // SAFETY: un tampon ouvert de `OCTETS`, écrit en entier.
        unsafe {
            montee.Map(0, None, Some(&mut m)).unwrap();
            std::ptr::copy_nonoverlapping(mots.as_ptr(), m.cast(), mots.len());
        }
        copier(host, &place, &montee);
        let lus = Lus(place, descente);
        let assez = AtomicBool::new(false);
        let mut arret = Arret::neuf().unwrap();
        // Une file occupée pour longtemps : l'arrêt renonce au bout de 25 ms, et rien n'est tenu.
        // SAFETY: une barrière à nous, que la file attend jusqu'au signal, quelques lignes plus bas.
        let bouchon = unsafe {
            let bouchon: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            host.queues[0].Wait(&bouchon, 1).unwrap();
            bouchon
        };
        let debut = Instant::now();
        let sorti = retour(&mut arret, &[morceau.heap().clone()]);
        let attendu = debut.elapsed();
        // SAFETY: la même barrière, vivante.
        unsafe { bouchon.Signal(1) }.unwrap();
        assert!(!sorti && arret.tenu.is_none(), "la carte occupée n'est pas arrêtée");
        assert!(attendu >= ATTENTE && attendu < ATTENTE * 4, "{attendu:?}");
        let (envois, retours) = std::thread::scope(|s| {
            let fil = s.spawn(|| {
                let mut n = 0u32;
                while !assez.load(Ordering::Relaxed) {
                    lus.relire(host);
                    n += 1;
                }
                n
            });
            let retours = (0..200).filter(|_| retour(&mut arret, &[morceau.heap().clone()])).count();
            assez.store(true, Ordering::Relaxed);
            (fil.join().unwrap(), retours)
        });
        assert!(envois > 0 && retours > 150, "{envois} envois, {retours} retours sur 200");
        assert!(arret.tenu.is_none());
        lus.relire(host);
        // SAFETY: un tampon ouvert de `OCTETS`, que la carte a fini d'écrire.
        unsafe {
            lus.1.Map(0, None, Some(&mut m)).unwrap();
            assert!(std::slice::from_raw_parts(m.cast::<u32>(), mots.len()) == mots, "le tas a perdu ses octets");
        }
        // Un refus qui dure fait de la place : le tas de l'essai, vide une fois son morceau rendu, quitte la carte.
        drop((lus, morceau));
        let tenus = crate::heaps::counts()[3];
        arret.patienter(10);
        assert_eq!(crate::heaps::counts()[3] + 1, tenus, "le tas vide est rendu");
        println!("{envois} listes parties pendant {retours} allers et retours ; carte occupée : renoncé en {attendu:?}");
    }
}
