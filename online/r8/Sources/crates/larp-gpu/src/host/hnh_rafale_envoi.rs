//! Banc HNH (essais seulement) : ce qu'un envoi fait pour les textures, sans les
//! listes du jeu. Voir `crate::mips::hnh_rafale`.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::*;

/// Les fils de fond du moteur vont ou `lier` les met (dans le jeu : les coeurs
/// economes, par `larp_hle`).
pub(crate) fn fils_de_fond(lier: fn(bool)) {
    let _ = ON_BACKGROUND_THREAD.set(lier);
}

pub(crate) struct Envoi {
    host: &'static Host,
    barriere: ID3D12Fence,
    valeur: u64,
    vols: VecDeque<(u64, u64)>,
}

impl Envoi {
    pub(crate) fn nouveau(host: &'static Host) -> Self {
        // SAFETY: appel simple sur notre carte.
        let barriere: ID3D12Fence =
            unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.expect("une barriere");
        Self { host, barriere, valeur: 0, vols: VecDeque::new() }
    }

    /// Un envoi : le temps de `texture_send`, puis celui pour rendre ce que la
    /// carte a fini.
    pub(crate) fn envoyer(&mut self) -> (Duration, Duration) {
        let numero = STARTED.fetch_add(1, Ordering::AcqRel) + 1;
        let debut = Instant::now();
        self.host.texture_send(numero, None);
        let prepare = debut.elapsed();
        self.valeur += 1;
        // SAFETY: notre file et notre barriere, une valeur jamais donnee.
        unsafe { self.host.queues[crate::queues::GRAPHICS].Signal(&self.barriere, self.valeur) }
            .expect("la barriere se signale");
        self.vols.push_back((numero, self.valeur));
        let debut = Instant::now();
        self.rendre();
        (prepare, debut.elapsed())
    }

    /// La couche de contrôle de Direct3D est là (`LARP_D3D12_DEBUG=1`) : chaque état faux d'une texture est une erreur.
    pub(crate) fn controle(&self) -> bool {
        self.host.messages.is_some()
    }

    fn finie(&self) -> u64 {
        // SAFETY: lecture de notre barriere.
        let finie = unsafe { self.barriere.GetCompletedValue() };
        assert_ne!(finie, u64::MAX, "la carte a decroche");
        finie
    }

    fn rendre(&mut self) {
        let finie = self.finie();
        let mut dernier = 0;
        while let Some(&(numero, valeur)) = self.vols.front() {
            if valeur > finie {
                break;
            }
            dernier = numero;
            self.vols.pop_front();
        }
        if dernier > 0 {
            FINISHED.store(dernier, Ordering::Release);
            bury(dernier);
        }
    }

    /// Attend la carte, rend tout, et dit combien de temps elle a fait attendre.
    pub(crate) fn attendre(&mut self) -> Duration {
        let debut = Instant::now();
        while self.finie() < self.valeur {
            assert!(debut.elapsed() < Duration::from_secs(20), "la carte ne finit pas");
            std::hint::spin_loop();
        }
        let attendu = debut.elapsed();
        self.rendre();
        attendu
    }
}
