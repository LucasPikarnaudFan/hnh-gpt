//! HNH (`LARP_HNH_RESERVE_MATIERES`) : la réserve des matières du jeu, plus grande, et une place de secours quand elle est
//! pleine.
//!
//! Chaque matière chargée (24 numéros de textures, 0x30 octets) prend une place dans une réserve de taille fixe. Quand elle
//! est pleine, la fonction du jeu qui en prend une écrit quand même, près de l'adresse zéro, et tout s'arrête : c'est le
//! plantage du 28 décembre, après 42 minutes avec une distance d'affichage de 150 %.
//!
//! Le réglage est un pourcentage de la taille d'origine. 100 ne pose que le secours. Au-dessus, la réserve grandit : elle est
//! rangée la dernière dans sa zone de mémoire, dont il reste [`RESTE`] octets que rien n'utilise (relevé en jeu, le
//! 28 décembre, 20 000 places). Jamais plus de [`PLAFOND`] : la liste où le jeu note les places qu'il rend dans une image
//! n'en contient pas davantage, et il ne la surveille pas. Une zone ou une taille d'origine que je n'ai pas relevée (un autre
//! profil de console) reste comme elle est.
//!
//! Le secours : la place que le jeu fait lui-même pour ce qui n'a pas de matière, aux textures par défaut, et qu'il ne rend
//! jamais. Quand il ne reste presque plus rien, une matière reçoit son numéro, écrit ses textures dans un brouillon, et
//! reste « à refaire » : elle en demandera une vraie la prochaine fois que le jeu la prépare.

use std::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::Relaxed,
};

use larp_loader::DetourError;

use crate::renforts::Detournee;

/// Où sont les choses dans le jeu d'origine, version 1.0.2.1.
mod ou {
    /// L'adresse de la réserve, une fois créée.
    pub const RESERVE: usize = 0x8F2_37C8;
    /// Le numéro de la place par défaut ([`super::AUCUNE`] tant qu'elle n'est pas faite).
    pub const DEFAUT: usize = 0x6BA_7C30;
    /// Les octets de la zone où elle est rangée. Si le tout la dépasse, le jeu s'arrête exprès.
    pub const ZONE: usize = 0x77A_EB18;
    /// Dans ce que reçoit [`super::TAILLER`] : le nombre de ses places.
    pub const PLACES: usize = 0x18;
    /// Dans une matière : son numéro, et à refaire ou non.
    pub const NUMERO: usize = 0x10;
}

/// Les octets d'une place.
const PLACE: u64 = 0x30;
/// Ce que contient la liste des places rendues d'une image (`0x27108` octets, huit d'en-tête).
const PLAFOND: u32 = 40_000;
/// Ce que j'ai relevé : la taille de la zone, le nombre de places d'origine, et les octets que rien n'utilise derrière.
const ZONE: u64 = 47 << 20;
const PLACES: u32 = 20_000;
#[cfg_attr(not(test), allow(dead_code))]
const RESTE: u64 = 10_574_336;
/// En dessous de ce qu'il reste, c'est le secours : plus que le jeu n'a de fils qui en prennent à la fois.
const MARGE: u32 = 64;
/// Le bit d'une matière dont le numéro est à refaire.
const A_REFAIRE: u64 = 1 << 63;
/// Aucune place.
#[cfg(test)]
const AUCUNE: u32 = u32::MAX;

/// `(config, octets, combien)` : range tout dans les deux zones. `push r15; push r14; push r13`.
static TAILLER: Detournee = Detournee::neuve(0xCC_8170, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
/// `(où écrire le numéro) -> la place`. `push r14; push rsi; push rdi; push rbx`.
static PRENDRE: Detournee = Detournee::neuve(0x4F3_FAD0, &[0x41, 0x56, 0x56, 0x57, 0x53]);

/// Où est le jeu en mémoire.
static BASE: AtomicUsize = AtomicUsize::new(0);
static POURCENT: AtomicU32 = AtomicU32::new(0);
static SECOURS: Secours = Secours::neuf();

/// Combien de places au lieu d'`avant`, dans une zone de `zone` octets.
fn places_neuves(avant: u32, zone: u64, pourcent: u32) -> u32 {
    if avant == PLACES && zone == ZONE { (avant * pourcent / 100).min(PLAFOND) } else { avant }
}

/// La réserve du jeu (`atMemoryPool`), par les mots qui servent ici.
#[repr(C)]
struct Reserve {
    /// Un octet par place ; le bit 0 dit qu'elle est prise.
    drapeaux: usize,
    donnees: usize,
    donnees_aussi: usize,
    /// La première place libre (17 bits), combien sont prises (17 bits), et un compteur de changements.
    tete: AtomicU64,
    octets: u32,
    places: u32,
}

impl Reserve {
    fn prises(&self) -> u32 {
        (self.tete.load(Relaxed) >> 17) as u32 & 0x1_FFFF
    }
}

/// Ce qu'a servi la place par défaut.
struct Secours {
    /// Combien de matières l'ont reçue.
    donnees: AtomicU64,
    /// Le plus haut remplissage déjà écrit au journal, en vingtièmes.
    palier: AtomicU32,
    /// Où une matière sans place écrit ses textures.
    brouillon: [AtomicU64; (PLACE / 8) as usize],
}

impl Secours {
    const fn neuf() -> Self {
        Self {
            donnees: AtomicU64::new(0),
            palier: AtomicU32::new(0),
            brouillon: [const { AtomicU64::new(0) }; (PLACE / 8) as usize],
        }
    }

    /// Ce que reçoit une matière quand il ne reste presque plus de place : le numéro `defaut`, et où écrire. `None` : au
    /// jeu d'en prendre une.
    fn place(&self, reserve: &Reserve, defaut: u32) -> Option<(u32, usize)> {
        let (prises, places) = (reserve.prises(), reserve.places);
        self.noter(prises, places);
        if prises + MARGE < places || defaut >= places {
            return None;
        }
        let combien = self.donnees.fetch_add(1, Relaxed) + 1;
        if combien.is_power_of_two() {
            tracing::warn!(
                "réserve des matières (HNH) : pleine ({prises} places prises sur {places}) ; {combien} fois, une matière garde \
                 les textures par défaut en attendant une place, au lieu d'arrêter le jeu"
            );
        }
        Some((defaut, self.brouillon.as_ptr() as usize))
    }

    /// Au journal, chaque vingtième de plus que tout ce qui a été vu.
    fn noter(&self, prises: u32, places: u32) {
        let palier = (u64::from(prises) * 20).checked_div(u64::from(places)).unwrap_or(0) as u32;
        if palier > self.palier.load(Relaxed) && palier > self.palier.fetch_max(palier, Relaxed) {
            tracing::info!("réserve des matières (HNH) : {prises} places prises sur {places} ({} %)", palier * 5);
        }
    }
}

/// Le numéro que `jeu` donne à une matière ; elle reste à refaire si elle l'était et n'a eu que la place par défaut. Une
/// matière sans textures, elle, l'a pour de bon et n'est pas à refaire.
fn numeroter(mot: &AtomicU64, defaut: u32, jeu: impl FnOnce() -> u32) -> u32 {
    let a_refaire = mot.load(Relaxed) & A_REFAIRE != 0;
    let n = jeu();
    if a_refaire && n == defaut {
        mot.fetch_or(A_REFAIRE, Relaxed);
    }
    n
}

/// Devant `+0xcc8170` : le nombre de places, plus grand, dans la copie que son appelant lui donne.
extern "system" fn tailler(config: usize, octets: u64, combien: u32) -> u64 {
    // SAFETY: l'argument de la fonction du jeu, une structure à lui sur sa pile ; un mot du jeu, qu'elle lit aussi ; sa
    // fonction.
    unsafe {
        let places = (config + ou::PLACES) as *mut u32;
        let zone = ((BASE.load(Relaxed) + ou::ZONE) as *const u64).read();
        let avant = places.read();
        let neuves = places_neuves(avant, zone, POURCENT.load(Relaxed));
        places.write(neuves);
        tracing::info!("réserve des matières (HNH) : {neuves} places au lieu de {avant} (zone de {zone} octets)");
        TAILLER.avant::<extern "system" fn(usize, u64, u32) -> u64>()(config, octets, combien)
    }
}

/// Le numéro de la place par défaut du jeu.
fn defaut() -> u32 {
    // SAFETY: un mot de quatre octets du jeu d'origine, écrit une fois, avant la première matière.
    unsafe { AtomicU32::from_ptr((BASE.load(Relaxed) + ou::DEFAUT) as *mut u32) }.load(Relaxed)
}

/// Devant `+0x4f3fad0` : une place, celle par défaut quand la réserve est pleine.
extern "system" fn prendre(ou_numero: *mut u32) -> usize {
    // SAFETY: la réserve du jeu, créée avant qu'il y prenne une place ; où il veut le numéro ; et sa fonction.
    unsafe {
        let reserve = *((BASE.load(Relaxed) + ou::RESERVE) as *const *const Reserve);
        if let Some((numero, ici)) = reserve.as_ref().and_then(|r| SECOURS.place(r, defaut())) {
            ou_numero.write(numero);
            return ici;
        }
        PRENDRE.avant::<extern "system" fn(*mut u32) -> usize>()(ou_numero)
    }
}

/// Autour de `+0x4f3f640`, `(matière) -> son numéro`, pris s'il est à refaire : ce que `jeu`, la fonction du jeu, répond pour
/// cette matière. `heap_events` détourne déjà cette fonction, et une fonction ne prend qu'une accroche : la sienne appelle
/// celle-ci. Sans le réglage, rien de plus que la fonction du jeu.
pub(crate) fn numero(matiere: usize, jeu: impl FnOnce() -> u64) -> u64 {
    if POURCENT.load(Relaxed) == 0 || matiere == 0 {
        return jeu();
    }
    // SAFETY: l'argument de la fonction du jeu, une matière à lui, dont le numéro est un mot de huit octets.
    let mot = unsafe { AtomicU64::from_ptr((matiere + ou::NUMERO) as *mut u64) };
    let mut tout = 0;
    numeroter(mot, defaut(), || {
        tout = jeu();
        tout as u32
    });
    tout
}

/// Ce que dit le réglage : un pourcentage de 100 à 800, ou rien.
fn demande(texte: Option<&str>) -> Option<u32> {
    texte?.trim().parse().ok().filter(|p| (100..=800).contains(p))
}

/// Pose tout, si ce réglage est demandé et que c'est bien ce jeu-là. À appeler avant que le jeu tourne.
pub fn install(blake3_hex: &str, base: usize) {
    let texte = std::env::var("LARP_HNH_RESERVE_MATIERES").ok();
    let Some(pourcent) = demande(texte.as_deref()) else { return };
    if !blake3_hex.eq_ignore_ascii_case(crate::subrender::RETAIL_1_0_2_1_BLAKE3) {
        tracing::warn!("réserve des matières (HNH) : cette version du jeu n'est pas connue ; rien n'est changé");
        return;
    }
    BASE.store(base, Relaxed);
    POURCENT.store(pourcent, Relaxed);
    // SAFETY: le jeu d'origine, d'après son empreinte, en mémoire à `base`, et aucun de ses fils ne tourne encore.
    match unsafe { poser(base, pourcent) } {
        Ok(()) => tracing::info!("réserve des matières (HNH) : {pourcent} % demandés, secours posé"),
        Err(e) => tracing::warn!("réserve des matières (HNH) : pas toutes les accroches : {e}"),
    }
}

/// Celle qui prend une place d'abord : refusée, la réserve garde sa taille et le jeu reste entier. L'accroche du numéro d'une
/// matière est celle de `heap_events`, posée plus tard ([`numero`]) ; sans elle, une matière servie par le secours garde ses
/// textures par défaut.
///
/// # Safety
/// Comme [`larp_loader::detour`] : `base` est le jeu d'origine, et aucun de ses fils ne tourne encore.
unsafe fn poser(base: usize, pourcent: u32) -> Result<(), DetourError> {
    // SAFETY: d'après le contrat ; chaque remplaçante a le type de la fonction dont elle prend la place.
    unsafe {
        PRENDRE.poser(base, prendre as *const () as usize)?;
        if pourcent > 100 {
            TAILLER.poser(base, tailler as *const () as usize)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering::SeqCst};

    /// Une fonction du jeu ne prend qu'une accroche : la deuxième trouve d'autres octets et renonce, et avec elle tout ce qui
    /// devait se poser après. C'est arrivé ici le 29 décembre, avec celle de `heap_events` : le tas n'aurait plus été nourri.
    #[test]
    fn aucune_adresse_n_a_deja_une_autre_accroche() {
        let table = larp_game::hooks::hooks(crate::subrender::RETAIL_1_0_2_1_BLAKE3).expect("la version connue du jeu");
        let table = format!("{table:?}");
        let prises: Vec<usize> = table
            .split("rva: ")
            .skip(1)
            .filter_map(|reste| reste.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
            .collect();
        assert!(prises.len() > 100 && prises.contains(&0x4F3_F640), "{} adresses lues", prises.len());
        for ou in [TAILLER.ou(), PRENDRE.ou()].into_iter().chain(crate::renforts::accroches()) {
            assert!(!prises.contains(&ou), "{ou:#x} a déjà son accroche");
        }
    }

    /// Le numéro que le jeu répond passe tel quel, avec ou sans le réglage ; avec lui, une matière servie par le secours reste à
    /// refaire, et elle seule.
    #[test]
    fn le_numero_d_une_matiere_passe_par_l_accroche_du_tas() {
        let par_defaut = AtomicU32::new(3);
        let matiere: [AtomicU64; 4] = std::array::from_fn(|_| AtomicU64::new(0));
        let (ici, mot) = (matiere.as_ptr() as usize, &matiere[ou::NUMERO / 8]);
        // Ce que fait la fonction du jeu : elle écrit le numéro, sans le bit, et le répond avec d'autres bits au-dessus.
        let jeu = |n: u64| {
            mot.store(n, Relaxed);
            7 << 40 | n
        };
        // Aucun autre essai ne lit ces deux mots.
        for pourcent in [0, 100, 200] {
            BASE.store(par_defaut.as_ptr() as usize - ou::DEFAUT, Relaxed);
            POURCENT.store(pourcent, Relaxed);
            for (avant, n, apres) in [
                (A_REFAIRE | 5, 3, if pourcent > 0 { A_REFAIRE | 3 } else { 3 }),
                (A_REFAIRE | 5, 8, 8),
                (3, 3, 3),
            ] {
                mot.store(avant, Relaxed);
                assert_eq!(numero(ici, || jeu(n)), 7 << 40 | n, "{pourcent} %, {n}");
                assert_eq!(mot.load(Relaxed), apres, "{pourcent} %, {avant:#x} puis {n}");
            }
            assert_eq!(numero(0, || 9), 9, "aucune matière : au jeu de répondre");
        }
        POURCENT.store(0, Relaxed);
    }

    /// Une réserve comme celle du jeu, et ses fonctions qui prennent et rendent une place, instruction pour instruction ;
    /// `prendre` arrête l'essai là où le jeu écrirait à l'adresse zéro.
    struct Faux {
        r: Reserve,
        drapeaux: Vec<AtomicU8>,
        places: Vec<[AtomicU32; 12]>,
        defaut: u32,
    }

    impl Faux {
        fn neuf(n: u32) -> Self {
            let drapeaux: Vec<AtomicU8> = (0..n).map(|_| AtomicU8::new(0)).collect();
            let places: Vec<[AtomicU32; 12]> = (0..n)
                .map(|i| std::array::from_fn(|m| AtomicU32::new(if m > 0 { 0 } else if i + 1 == n { 0x1_FFFF } else { i + 1 })))
                .collect();
            let donnees = places.as_ptr() as usize;
            let r = Reserve {
                drapeaux: drapeaux.as_ptr() as usize,
                donnees,
                donnees_aussi: donnees,
                tete: AtomicU64::new(0),
                octets: PLACE as u32,
                places: n,
            };
            let mut f = Self { r, drapeaux, places, defaut: AUCUNE };
            f.defaut = f.prendre();
            f
        }

        fn prendre(&self) -> u32 {
            let mut t = self.r.tete.load(Relaxed);
            loop {
                let ici = t as u32 & 0x1_FFFF;
                assert_ne!(ici, 0x1_FFFF, "le jeu écrirait à l'adresse zéro");
                let suivante = u64::from(self.places[ici as usize][0].load(Relaxed) & 0x1_FFFF);
                let neuve = suivante | ((t + 0x2_0000) & 0x3_FFFE_0000) | (t & 0xFFFF_FFFC_0000_0000);
                match self.r.tete.compare_exchange_weak(t, neuve, SeqCst, Relaxed) {
                    Ok(_) => {
                        self.drapeaux[ici as usize].fetch_or(1, Relaxed);
                        return ici;
                    }
                    Err(vue) => t = vue,
                }
            }
        }

        /// Rien si le drapeau est éteint.
        fn rendre(&self, n: u32) {
            if self.drapeaux[n as usize].fetch_and(!1, Relaxed) & 1 == 0 {
                return;
            }
            let mut t = self.r.tete.load(Relaxed);
            loop {
                self.places[n as usize][0].store(t as u32 & 0x1_FFFF, Relaxed);
                let neuve = (((t + 0x3_FFFE_0000) & 0x3_FFFE_0000) | u64::from(n))
                    .wrapping_add((t & 0xFFFF_FFFC_0000_0000) + 0x3_FFFE_0000 + 0x2_0000);
                match self.r.tete.compare_exchange_weak(t, neuve, SeqCst, Relaxed) {
                    Ok(_) => return,
                    Err(vue) => t = vue,
                }
            }
        }

        /// Ce que fait le jeu pour une matière, accroches comprises. Rend son numéro.
        fn matiere(&self, s: &Secours, mot: &AtomicU64) -> u32 {
            numeroter(mot, self.defaut, || {
                let m = mot.load(Relaxed);
                let avant = m as u32 & 0x3F_FFFF;
                if m & A_REFAIRE == 0 {
                    return avant;
                }
                if avant != self.defaut {
                    self.rendre(avant);
                }
                let (n, ici) = s.place(&self.r, self.defaut).unwrap_or_else(|| {
                    let n = self.prendre();
                    (n, self.places[n as usize].as_ptr() as usize)
                });
                assert_eq!(n == self.defaut, ici == s.brouillon.as_ptr() as usize, "rien ne s'écrit dans la place par défaut");
                mot.store(u64::from(n), Relaxed);
                n
            })
        }

        /// Une matière que le jeu vient de créer.
        fn neuve(&self) -> AtomicU64 {
            AtomicU64::new(A_REFAIRE | u64::from(self.defaut))
        }
    }

    #[test]
    fn la_reserve_grandit_dans_la_place_que_rien_n_utilise() {
        assert_eq!(places_neuves(PLACES, ZONE, 100), 20_000);
        assert_eq!(places_neuves(PLACES, ZONE, 150), 30_000);
        assert_eq!(places_neuves(PLACES, ZONE, 200), PLAFOND);
        assert_eq!(places_neuves(PLACES, ZONE, 800), PLAFOND);
        assert!(u64::from(PLAFOND - PLACES) * PLACE + 0x1_0000 < RESTE);
        assert_eq!(0x2_7108, 8 + 4 * PLAFOND, "la liste des places rendues");
        // Une autre console, une autre version : rien ne change.
        assert_eq!(places_neuves(PLACES, ZONE - 1, 200), PLACES);
        assert_eq!(places_neuves(12_000, ZONE, 200), 12_000);
    }

    #[test]
    fn le_reglage_est_un_pourcentage_ou_rien() {
        assert_eq!(demande(None), None);
        for non in ["", "0", "1", "99", "801", "deux", "-150"] {
            assert_eq!(demande(Some(non)), None, "{non}");
        }
        assert_eq!(demande(Some("100")), Some(100));
        assert_eq!(demande(Some(" 200 ")), Some(200));
    }

    #[test]
    fn les_mots_de_la_reserve_sont_ou_le_jeu_les_met() {
        assert_eq!(std::mem::offset_of!(Reserve, donnees_aussi), 0x10);
        assert_eq!(std::mem::offset_of!(Reserve, tete), 0x18);
        assert_eq!(std::mem::offset_of!(Reserve, octets), 0x20);
        assert_eq!(std::mem::offset_of!(Reserve, places), 0x24);
        let f = Faux::neuf(1000);
        for _ in 0..299 {
            f.prendre();
        }
        f.rendre(7);
        f.rendre(7);
        assert_eq!(f.r.prises(), 299);
        assert_eq!(f.prendre(), 7);
        assert_eq!(f.r.prises(), 300);
    }

    /// Tant qu'il y a de la place, chaque matière a la sienne ; ensuite celle par défaut, sans rien prendre ; et dès
    /// qu'une place revient, une vraie.
    #[test]
    fn pleine_la_reserve_donne_la_place_par_defaut_puis_de_vraies_places() {
        const N: u32 = 2000;
        let (f, s) = (Faux::neuf(N), Secours::neuf());
        let matieres: Vec<AtomicU64> = (0..N).map(|_| f.neuve()).collect();
        let numeros: Vec<u32> = matieres.iter().map(|m| f.matiere(&s, m)).collect();
        let servies = (N - MARGE - 1) as usize;
        let distincts: std::collections::HashSet<u32> = numeros[..servies].iter().copied().collect();
        assert!(distincts.len() == servies && !distincts.contains(&f.defaut), "chacune la sienne");
        assert!(numeros[servies..].iter().all(|&n| n == f.defaut));
        assert_eq!(f.r.prises() + MARGE, N, "le secours ne prend rien");
        assert_eq!(s.donnees.load(Relaxed), u64::from(MARGE) + 1);
        // Servies, elles ne redemandent rien ; les autres redemandent, sans rien prendre ni rendre.
        for (m, &n) in matieres.iter().zip(&numeros) {
            assert_eq!(f.matiere(&s, m), n);
        }
        assert_eq!(s.donnees.load(Relaxed), 2 * (u64::from(MARGE) + 1));
        assert_eq!(f.r.prises() + MARGE, N);
        f.rendre(numeros[3]);
        assert_eq!(f.matiere(&s, matieres.last().unwrap()), numeros[3], "la place revenue va à une matière qui attendait");
        assert_eq!(f.matiere(&s, &matieres[servies]), f.defaut);
    }

    /// Une matière sans textures garde la place par défaut : elle n'en redemande pas à chaque image.
    #[test]
    fn une_matiere_sans_textures_ne_prend_rien() {
        let (f, s) = (Faux::neuf(1000), Secours::neuf());
        let mot = AtomicU64::new(u64::from(f.defaut));
        assert_eq!(f.matiere(&s, &mot), f.defaut);
        assert_eq!(mot.load(Relaxed), u64::from(f.defaut));
        assert_eq!(f.r.prises(), 1);
    }

    /// Avant que le jeu ait fait sa place par défaut, rien ne remplace une vraie place.
    #[test]
    fn sans_place_par_defaut_c_est_au_jeu_de_repondre() {
        let f = Faux::neuf(100);
        while f.r.prises() < 99 {
            f.prendre();
        }
        assert!(Secours::neuf().place(&f.r, AUCUNE).is_none());
        assert!(Secours::neuf().place(&f.r, f.defaut).is_some());
    }

    /// Huit fils à la fois sur une réserve trop petite : personne n'arrive au bout, et deux n'ont jamais la même place.
    #[test]
    fn huit_fils_ne_vident_jamais_la_reserve() {
        const N: u32 = 4000;
        let (f, s) = (Faux::neuf(N), Secours::neuf());
        let numeros: Vec<Vec<u32>> = std::thread::scope(|t| {
            let (f, s) = (&f, &s);
            let fils: Vec<_> = (0..8usize)
                .map(|k| {
                    t.spawn(move || {
                        let mut miennes: Vec<AtomicU64> = Vec::new();
                        for i in 0..6000usize {
                            miennes.push(f.neuve());
                            f.matiere(s, &miennes[(i * 7 + k) % miennes.len()]);
                            f.matiere(s, miennes.last().unwrap());
                            if (i + k) % 3 == 0 && miennes.len() > 8 {
                                let n = miennes.swap_remove(i % 8).into_inner() as u32 & 0x3F_FFFF;
                                if n != f.defaut {
                                    f.rendre(n);
                                }
                            }
                        }
                        miennes.into_iter().map(|m| m.into_inner() as u32 & 0x3F_FFFF).filter(|&n| n != f.defaut).collect()
                    })
                })
                .collect();
            fils.into_iter().map(|f| f.join().expect("aucun fil n'arrive au bout de la réserve")).collect()
        });
        let toutes: Vec<u32> = numeros.concat();
        let distincts: std::collections::HashSet<u32> = toutes.iter().copied().collect();
        assert_eq!(distincts.len(), toutes.len());
        assert_eq!(f.r.prises() as usize, toutes.len() + 1, "celles des matières, et celle par défaut");
        assert!(s.donnees.load(Relaxed) > 0, "elle a été pleine");
    }
}
