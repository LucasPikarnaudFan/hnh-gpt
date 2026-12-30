//! Hors du jeu : un faux Windows et un faux jeu qui se parlent par les mêmes tables de fonctions que les vrais, et des
//! signaux fabriqués pour le calcul. Aucun son n'est joué.

use super::traitement::*;
use super::*;

const FS: f64 = 48_000.0;
const BLOC: usize = 480;

// ---------------------------------------------------------------- un faux Windows

#[derive(Default)]
struct Carnet {
    vivants: i64,
    /// Les voies que Windows annonce, ce qu'il répond quand on lui demande combien d'objets mobiles il accepte (aucun sans
    /// son spatial), et s'il refuse ses tampons.
    natif: u32,
    mobiles: (i32, u32),
    en_panne: bool,
    /// Une entrée par flux ouvert : les voies demandées, et ce que chacune a reçu.
    flux: Vec<(u32, Vec<(u32, Vec<f32>)>)>,
}
type Windows = Arc<Mutex<Carnet>>;

/// Compte les objets vivants : une référence oubliée se voit à la fin.
struct Compte(Windows);
impl Compte {
    fn neuf(w: &Windows) -> Compte {
        w.lock().unwrap().vivants += 1;
        Compte(Arc::clone(w))
    }
}
impl Drop for Compte {
    fn drop(&mut self) {
        self.0.lock().unwrap().vivants -= 1;
    }
}

struct FauxAppareil(Compte);
struct FauxClient(#[allow(dead_code)] Compte);
struct FauxSpatial(Compte);
struct FauxFlux(Compte, Arc<Mutex<Vec<(u32, Box<[f32]>)>>>, u32);
struct FauxVoix(Compte, Arc<Mutex<Vec<(u32, Box<[f32]>)>>>, usize);

unsafe extern "system" fn interdit(_: Objet) -> i32 {
    panic!("fonction que ni le jeu ni nous n'appelons")
}
const NON: *const c_void = interdit as *const c_void;

macro_rules! faux {
    ($type:ty, $table:ident, $n:literal, [$($f:expr),*]) => {
        static $table: Table<$n> = Table([
            interroger::<$type> as *const c_void,
            prendre::<$type> as *const c_void,
            lacher::<$type> as *const c_void,
            $($f),*
        ]);
        impl Corps for $type {
            const INTERFACES: &'static [Guid] = &[];
            fn table() -> *const c_void {
                (&raw const $table).cast()
            }
        }
    };
}
faux!(
    FauxAppareil,
    FAUX_APPAREIL,
    7,
    [faux_ouvrir as *const c_void, NON, NON, NON]
);
faux!(FauxClient, FAUX_CLIENT, 3, []);
faux!(
    FauxSpatial,
    FAUX_SPATIAL,
    11,
    [
        faux_position as *const c_void,
        faux_masque as *const c_void,
        faux_mobiles as *const c_void,
        NON,
        NON,
        NON,
        NON,
        faux_ouvrir_flux as *const c_void
    ]
);
faux!(
    FauxFlux,
    FAUX_FLUX,
    11,
    [
        NON,
        NON,
        NON,
        NON,
        NON,
        faux_commencer as *const c_void,
        faux_finir as *const c_void,
        faux_ouvrir_voix as *const c_void
    ]
);
faux!(
    FauxVoix,
    FAUX_VOIX,
    9,
    [faux_tampon as *const c_void, NON, NON, NON, NON, NON]
);

unsafe extern "system" fn faux_ouvrir(
    this: Objet,
    iid: *const Guid,
    _: u32,
    _: *const c_void,
    sortie: *mut Objet,
) -> i32 {
    unsafe {
        let w = &moi::<FauxAppareil>(this).corps.0.0;
        match *iid {
            IID_CLIENT => sortie.write(neuf(null_mut(), FauxClient(Compte::neuf(w)))),
            IID_SPATIAL => sortie.write(neuf(null_mut(), FauxSpatial(Compte::neuf(w)))),
            _ => return SANS_INTERFACE,
        }
        BON
    }
}

unsafe extern "system" fn faux_position(
    _: Objet,
    _: u32,
    x: *mut f32,
    y: *mut f32,
    z: *mut f32,
) -> i32 {
    unsafe {
        x.write(9.0);
        y.write(9.0);
        z.write(9.0);
        BON
    }
}

unsafe extern "system" fn faux_masque(this: Objet, masque: *mut u32) -> i32 {
    unsafe {
        let w = &moi::<FauxSpatial>(this).corps.0.0;
        masque.write(w.lock().unwrap().natif);
        BON
    }
}

unsafe extern "system" fn faux_mobiles(this: Objet, nombre: *mut u32) -> i32 {
    unsafe {
        let w = &moi::<FauxSpatial>(this).corps.0.0;
        let (hr, mobiles) = w.lock().unwrap().mobiles;
        nombre.write(mobiles);
        hr
    }
}

unsafe extern "system" fn faux_ouvrir_flux(
    this: Objet,
    p: *const Variante,
    iid: *const Guid,
    sortie: *mut Objet,
) -> i32 {
    unsafe {
        let w = &moi::<FauxSpatial>(this).corps.0.0;
        assert_eq!(*iid, IID_FLUX);
        let (demande, fs) = lire_demande(p).expect("la demande du jeu, ou sa copie");
        let (categorie, evenement) = (demande.categorie, demande.evenement as usize);
        assert_eq!((fs, categorie, evenement), (FS, 6, 0x1234));
        // Windows ne prend que les voies qu'il annonce.
        let masque = demande.masque;
        let mut carnet = w.lock().unwrap();
        if masque & !carnet.natif != 0 {
            return SANS_INTERFACE;
        }
        carnet.flux.push((masque, vec![]));
        drop(carnet);
        sortie.write(neuf(
            null_mut(),
            FauxFlux(Compte::neuf(w), Arc::default(), masque),
        ));
        BON
    }
}

unsafe extern "system" fn faux_commencer(this: Objet, mobiles: *mut u32, trames: *mut u32) -> i32 {
    unsafe {
        for (_, tampon) in moi::<FauxFlux>(this).corps.1.lock().unwrap().iter_mut() {
            tampon.fill(0.0);
        }
        mobiles.write(0);
        trames.write(BLOC as u32);
        BON
    }
}

unsafe extern "system" fn faux_finir(this: Objet) -> i32 {
    unsafe {
        let corps = &moi::<FauxFlux>(this).corps;
        let mut carnet = corps.0.0.lock().unwrap();
        let recu = &mut carnet.flux.last_mut().unwrap().1;
        for (rang, (genre, tampon)) in corps.1.lock().unwrap().iter().enumerate() {
            if recu.len() <= rang {
                recu.push((*genre, vec![]));
            }
            recu[rang].1.extend_from_slice(tampon);
        }
        BON
    }
}

unsafe extern "system" fn faux_ouvrir_voix(this: Objet, genre: u32, sortie: *mut Objet) -> i32 {
    unsafe {
        let corps = &moi::<FauxFlux>(this).corps;
        assert!(
            genre.count_ones() == 1 && corps.2 & genre != 0,
            "voie {genre:#x} jamais demandée"
        );
        let mut tampons = corps.1.lock().unwrap();
        assert!(
            tampons.iter().all(|t| t.0 != genre),
            "voie {genre:#x} ouverte deux fois"
        );
        tampons.push((genre, vec![0.0; BLOC].into()));
        sortie.write(neuf(
            null_mut(),
            FauxVoix(
                Compte::neuf(&corps.0.0),
                Arc::clone(&corps.1),
                tampons.len() - 1,
            ),
        ));
        BON
    }
}

unsafe extern "system" fn faux_tampon(this: Objet, tampon: *mut *mut f32, octets: *mut u32) -> i32 {
    unsafe {
        let corps = &moi::<FauxVoix>(this).corps;
        if corps.0.0.lock().unwrap().en_panne {
            return APPAREIL_PERDU;
        }
        tampon.write(corps.1.lock().unwrap()[corps.2].1.as_mut_ptr());
        octets.write((BLOC * 4) as u32);
        BON
    }
}

// ---------------------------------------------------------------- un faux jeu

/// Le jeu, comme son programme le fait : le nombre de canaux, la disposition, le flux, puis une voix par voie.
/// `octets` : « Windows a changé de sortie », « réouverture en cours », « réouverture finie ».
struct Jeu {
    octets: &'static [AtomicU8; 3],
    spatial: Objet,
    flux: Objet,
    voix: Vec<(u32, Objet)>,
    t: usize,
}

impl Jeu {
    fn ouvrir(appareil: Objet, t: usize) -> Jeu {
        unsafe {
            let ouvrir = methode::<Ouvrir>(appareil, 3);
            let mut client = null_mut();
            let stereo = ouvrir(appareil, &IID_CLIENT, 1, std::ptr::null(), &mut client) >= 0;
            relacher(client);
            let masque = if stereo { GAUCHE | DROITE } else { TOUTES };
            let genres: Vec<u32> = (0..32)
                .map(|b| 1 << b)
                .filter(|g| masque & g != 0)
                .collect();
            let mut spatial = null_mut();
            assert_eq!(
                ouvrir(appareil, &IID_SPATIAL, 1, std::ptr::null(), &mut spatial),
                BON
            );
            for &genre in &genres {
                let mut p = [0f32; 3];
                let [x, y, z] = &mut p;
                assert_eq!(
                    methode::<Position>(spatial, 3)(spatial, genre, x, y, z),
                    BON
                );
                let attendu = if stereo {
                    [9.0; 3]
                } else {
                    place_de(genre).unwrap().direction()
                };
                assert_eq!(p, attendu);
            }
            // WAVEFORMATEX : virgule flottante, une voie, 48 kHz, 32 bits.
            let mut format = [0u8; 18];
            format[0..2].copy_from_slice(&3u16.to_le_bytes());
            format[2..4].copy_from_slice(&1u16.to_le_bytes());
            format[4..8].copy_from_slice(&48_000u32.to_le_bytes());
            format[14..16].copy_from_slice(&32u16.to_le_bytes());
            let demande = Demande {
                format: format.as_ptr(),
                masque,
                mobiles_min: 0,
                mobiles_max: 0,
                categorie: 6,
                evenement: 0x1234 as Objet,
                notification: null_mut(),
            };
            let variante = Variante {
                genre: VT_BLOB,
                reserve: [0; 3],
                taille: 0x28,
                octets: (&raw const demande).cast(),
            };
            let mut flux = null_mut();
            assert_eq!(
                methode::<OuvrirFlux>(spatial, 10)(spatial, &variante, &IID_FLUX, &mut flux),
                BON
            );
            Jeu {
                octets: Box::leak(Box::new([0, 0, 1].map(AtomicU8::new))),
                spatial,
                flux,
                voix: genres.into_iter().map(|g| (g, null_mut())).collect(),
                t,
            }
        }
    }

    /// Un bloc de son. `false` : la sortie est perdue, il faut la rouvrir.
    fn bloc(&mut self, signal: &dyn Fn(u32, usize) -> f32) -> bool {
        if self.octets[0].swap(0, Ordering::Relaxed) == 1 {
            return false;
        }
        unsafe {
            let (mut mobiles, mut trames) = (0u32, 0u32);
            let hr = methode::<Commencer>(self.flux, 8)(self.flux, &mut mobiles, &mut trames);
            if hr < 0 {
                assert_eq!(hr, APPAREIL_PERDU);
                return false;
            }
            for (genre, voix) in &mut self.voix {
                if voix.is_null() {
                    assert_eq!(
                        methode::<OuvrirVoix>(self.flux, 10)(self.flux, *genre, voix),
                        BON
                    );
                }
                let (mut tampon, mut octets) = (null_mut::<f32>(), 0u32);
                assert_eq!(
                    methode::<Tampon>(*voix, 3)(*voix, &mut tampon, &mut octets),
                    BON
                );
                assert_eq!(octets, trames * 4);
                for i in 0..trames as usize {
                    tampon.add(i).write(signal(*genre, self.t + i));
                }
            }
            self.t += trames as usize;
            methode::<Agir>(self.flux, 9)(self.flux) >= 0
        }
    }
}

impl Drop for Jeu {
    fn drop(&mut self) {
        unsafe {
            for (_, voix) in &self.voix {
                relacher(*voix);
            }
            relacher(self.flux);
            relacher(self.spatial);
        }
    }
}

/// Une sortie stéréo sans son spatial, comme le vrai Windows la décrit : toutes les voies, et aucun objet mobile.
fn faux_windows() -> (Windows, Objet, &'static Pupitre) {
    let w = Windows::default();
    w.lock().unwrap().natif = 0xF_FFFE;
    let appareil = neuf(null_mut(), FauxAppareil(Compte::neuf(&w)));
    (w, appareil, Box::leak(Box::new(Pupitre::neuf())))
}

/// Ouvre la sortie comme l'accroche le fait ([`crate::spatial_fallback`]).
fn ouvrir(appareil: Objet, pupitre: &'static Pupitre, t: usize) -> Jeu {
    let passage = unsafe { Passage::avec(appareil, pupitre, true) };
    let jeu = Jeu::ouvrir(passage.appareil(), t);
    passage.ouverte(jeu.octets.as_ptr().cast_mut().cast());
    jeu
}

/// Un bruit reproductible, entre -1 et 1.
fn hasard(genre: u32, t: usize) -> f32 {
    let mut x = (t as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(genre) << 40);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) as i32) as f32 / 2_147_483_648.0
}

fn sinus(f: f64, niveau: f64, t: usize) -> f32 {
    (niveau * (2.0 * std::f64::consts::PI * f * t as f64 / FS).sin()) as f32
}

/// Le plus grand saut entre deux échantillons voisins.
fn saut(x: &[f32]) -> f32 {
    x.windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f32::max)
}

/// Au réglage d'origine, le jeu reçoit la sortie de Windows elle-même. Un choix la lui fait rouvrir, une seule fois, et
/// jamais pendant qu'il la rouvre déjà.
#[test]
fn hnh_son_d_origine_rien_a_nous_sur_le_chemin() {
    let (w, appareil, pupitre) = faux_windows();
    let passage = unsafe { Passage::avec(appareil, pupitre, true) };
    assert!(!passage.entoure() && passage.appareil() == appareil);
    drop(passage);
    let mut jeu = ouvrir(appareil, pupitre, 0);
    assert!((0..20).all(|_| jeu.bloc(&hasard)));
    assert_eq!(pupitre.statut(false), "Le son du jeu tel quel.");
    assert!(pupitre.minute().is_none(), "un bloc est passé par nous");
    let voies = w.lock().unwrap().flux[0].1.clone();
    for (genre, x) in &voies {
        assert!(
            x.iter()
                .enumerate()
                .all(|(t, v)| v.to_bits() == hasard(*genre, t).to_bits())
        );
    }

    // Le jeu rouvre déjà sa sortie : la demande attend qu'il ait fini.
    jeu.octets[1].store(1, Ordering::Relaxed);
    pupitre.demander(CASQUE);
    jeu.octets[1].store(0, Ordering::Relaxed);
    jeu.octets[2].store(0, Ordering::Relaxed);
    pupitre.appeler();
    assert!(jeu.bloc(&hasard));
    assert_eq!(
        pupitre.statut(false),
        "Le son du jeu ne passe pas encore par ce réglage."
    );
    jeu.octets[2].store(1, Ordering::Relaxed);
    pupitre.appeler();
    assert!(!jeu.bloc(&hasard));
    drop(jeu);
    jeu = ouvrir(appareil, pupitre, 0);
    assert!(jeu.voix.len() == 12 && (0..20).all(|_| jeu.bloc(&hasard)));
    // La sortie passe par nous : ce signal ne sert plus.
    pupitre.appeler();
    pupitre.demander(ENCEINTES);
    assert_eq!(jeu.octets[0].load(Ordering::Relaxed), 0);
    drop(jeu);

    // Un jeu qui rouvre toujours sans nous n'est pas dérangé plus de trois fois ; une sortie de secours, jamais.
    let sans = unsafe { Passage::avec(appareil, pupitre, false) };
    assert!(!sans.entoure());
    let octets: &'static [AtomicU8; 3] = Box::leak(Box::new([0, 0, 1].map(AtomicU8::new)));
    let mut leves = 0;
    for _ in 0..10 {
        sans.ouverte(octets.as_ptr().cast_mut().cast());
        pupitre.appeler();
        leves += octets[0].swap(0, Ordering::Relaxed);
    }
    assert_eq!(leves, 3);
    sans.ouverte(null_mut());
    pupitre.demander(CASQUE);
    assert_eq!(octets[0].load(Ordering::Relaxed), 0);
    drop(sans);
    unsafe { relacher(appareil) };
    assert_eq!(w.lock().unwrap().vivants, 0);
}

/// Le joueur revient au son d'origine pendant la partie : le jeu garde nos objets, et chaque échantillon passe intact.
#[test]
fn hnh_son_d_origine_les_memes_echantillons_au_bit_pres() {
    // Du bruit, des valeurs à 1 tout juste, des restes infimes, un zéro négatif.
    let signal = |genre: u32, t: usize| match t % 97 {
        0 => 1.0,
        1 => -1.0,
        2 => 1e-41,
        3 => -0.0,
        _ => hasard(genre, t),
    };
    let (w, appareil, pupitre) = faux_windows();
    let mut sans_nous = Jeu::ouvrir(appareil, 0);
    for _ in 0..200 {
        assert!(sans_nous.bloc(&signal));
    }
    drop(sans_nous);
    pupitre.demander(ENCEINTES);
    let mut avec_nous = ouvrir(appareil, pupitre, 0);
    pupitre.demander(ORIGINAL);
    for _ in 0..200 {
        assert!(avec_nous.bloc(&signal));
    }
    drop(avec_nous);
    unsafe { relacher(appareil) };
    let carnet = w.lock().unwrap();
    assert_eq!((carnet.vivants, carnet.flux.len()), (0, 2));
    let bits = |i: usize| -> Vec<(u32, Vec<u32>)> {
        carnet.flux[i]
            .1
            .iter()
            .map(|(g, x)| (*g, x.iter().map(|v| v.to_bits()).collect()))
            .collect()
    };
    assert_eq!(bits(0)[0].1.len(), 200 * BLOC);
    assert!(bits(0) == bits(1), "un échantillon a changé");
    // Les coupures nettes du jeu sont comptées : deux voies, deux valeurs tous les 97 échantillons.
    let ligne = pupitre.minute().unwrap();
    let attendu = 2 * (0..200 * BLOC).filter(|t| t % 97 < 2).count();
    assert!(
        ligne.contains(&format!("{attendu} valeurs coupees")) && ligne.contains("original"),
        "{ligne}"
    );
    assert!(pupitre.minute().is_none());
}

#[test]
fn hnh_son_enceintes_se_mettent_en_place_sans_rouvrir_ni_claquer() {
    let (w, appareil, pupitre) = faux_windows();
    let signal = |_: u32, t: usize| sinus(233.0, 0.5, t);
    pupitre.demander(ENCEINTES);
    let mut jeu = ouvrir(appareil, pupitre, 0);
    for choix in [ORIGINAL, ENCEINTES, ORIGINAL, ENCEINTES] {
        pupitre.demander(choix);
        for _ in 0..20 {
            assert!(jeu.bloc(&signal));
        }
    }
    assert!(
        pupitre.statut(false).starts_with("Enceintes : 2 voies"),
        "{}",
        pupitre.statut(false)
    );
    drop(jeu);
    unsafe { relacher(appareil) };
    let carnet = w.lock().unwrap();
    assert_eq!((carnet.vivants, carnet.flux.len()), (0, 1));
    for (_, x) in &carnet.flux[0].1 {
        // Au réglage d'origine, les blocs d'avant et d'après sont ceux du jeu, au bit près.
        for t in (0..20 * BLOC).chain(42 * BLOC..60 * BLOC) {
            assert_eq!(x[t].to_bits(), signal(0, t).to_bits(), "{t}");
        }
        assert!(
            x[25 * BLOC..39 * BLOC]
                .iter()
                .enumerate()
                .any(|(i, v)| *v != signal(0, 25 * BLOC + i))
        );
        // Le sinus bouge de 0,0153 au plus d'un échantillon à l'autre ; les réglages et leurs fondus, à peine plus.
        println!("saut le plus grand : {:.4}", saut(x));
        assert!(saut(x) < 0.020, "{}", saut(x));
    }
}

#[test]
fn hnh_son_passer_au_casque_rouvre_la_sortie_et_revient_sans_claquer() {
    let (w, appareil, pupitre) = faux_windows();
    let signal = |genre: u32, t: usize| {
        if genre == GRAVES {
            0.0
        } else {
            sinus(200.0, 0.2, t)
        }
    };
    pupitre.demander(ENCEINTES);
    let mut jeu = ouvrir(appareil, pupitre, 0);
    let mut perdues = 0;
    for choix in [ORIGINAL, CASQUE, ORIGINAL, CASQUE, ENCEINTES] {
        pupitre.demander(choix);
        for _ in 0..30 {
            if !jeu.bloc(&signal) {
                perdues += 1;
                let t = jeu.t;
                drop(jeu);
                jeu = ouvrir(appareil, pupitre, t);
                assert!(jeu.bloc(&signal));
            }
        }
        assert_eq!(jeu.voix.len(), if choix == CASQUE { 12 } else { 2 });
        assert_eq!(
            pupitre.statut(false).contains("12 voies"),
            choix == CASQUE,
            "{}",
            pupitre.statut(false)
        );
    }
    drop(jeu);
    unsafe { relacher(appareil) };
    let carnet = w.lock().unwrap();
    assert_eq!((carnet.vivants, carnet.flux.len(), perdues), (0, 5, 4));
    for (i, (masque, voies)) in carnet.flux.iter().enumerate() {
        assert_eq!((*masque, voies.len()), (GAUCHE | DROITE, 2));
        for (_, x) in voies {
            assert!(x.iter().any(|v| v.abs() > 0.1), "sortie {i} muette");
            assert!(saut(x) < 0.05, "sortie {i} : {}", saut(x));
            // Rien ne reste en l'air : une sortie fermée par nous finit au silence, une sortie rouverte en part.
            if i < 4 {
                assert_eq!(*x.last().unwrap(), 0.0, "sortie {i}");
            }
            if i > 0 {
                assert!(
                    x[..10].iter().all(|v| v.abs() < 0.01),
                    "sortie {i} : {:?}",
                    &x[..10]
                );
            }
        }
    }
}

#[test]
fn hnh_son_au_moindre_doute_le_son_d_origine_revient() {
    // Le casque reste muet juste après la réouverture : trois secondes, puis la sortie d'origine, et F10 dit pourquoi.
    let (w, appareil, pupitre) = faux_windows();
    pupitre.demander(ENCEINTES);
    let mut jeu = ouvrir(appareil, pupitre, 0);
    assert!(jeu.bloc(&|_, t| sinus(200.0, 0.5, t)));
    pupitre.demander(CASQUE);
    let (mut perdues, mut blocs) = (0, 0);
    while perdues < 2 && blocs < 1000 {
        let casque = jeu.voix.len() == 12;
        if jeu.bloc(&|_, t| if casque { 0.0 } else { sinus(200.0, 0.5, t) }) {
            blocs += 1;
        } else {
            perdues += 1;
            drop(jeu);
            jeu = ouvrir(appareil, pupitre, 0);
        }
    }
    assert_eq!((perdues, jeu.voix.len()), (2, 2));
    let admis = PATIENCE[usize::from(JOUAIT)];
    assert!((admis..admis + 10).contains(&blocs), "{blocs}");
    assert_eq!(
        (pupitre.choix(), pupitre.statut(false).as_str()),
        (ORIGINAL, REFUS[2][0])
    );
    // Windows ne prend aucun bloc : après trois sorties ouvertes pour rien, le son d'origine, qui passe.
    pupitre.demander(ORIGINAL);
    pupitre.demander(CASQUE);
    w.lock().unwrap().en_panne = true;
    let mut essais = 0;
    while pupitre.refus.load(Ordering::Relaxed) == 0 {
        drop(jeu);
        jeu = ouvrir(appareil, pupitre, 0);
        assert!(jeu.voix.len() == 12 && !jeu.bloc(&|_, _| 0.1));
        essais += 1;
    }
    w.lock().unwrap().en_panne = false;
    assert_eq!(
        (essais, pupitre.choix(), pupitre.statut(false).as_str()),
        (3, ORIGINAL, REFUS[1][0])
    );
    drop(jeu);
    jeu = ouvrir(appareil, pupitre, 0);
    assert!(jeu.voix.len() == 2 && jeu.bloc(&|_, _| 0.1));
    // Une seule panne, puis des blocs qui passent : une sortie débranchée, le casque reste choisi.
    pupitre.demander(ENCEINTES);
    pupitre.demander(CASQUE);
    for _ in 0..4 {
        w.lock().unwrap().en_panne = true;
        drop(jeu);
        jeu = ouvrir(appareil, pupitre, 0);
        assert!(!jeu.bloc(&|_, _| 0.1));
        w.lock().unwrap().en_panne = false;
        drop(jeu);
        jeu = ouvrir(appareil, pupitre, 0);
        assert!(jeu.voix.len() == 12 && jeu.bloc(&|_, _| 0.1));
    }
    assert_eq!(pupitre.choix(), CASQUE);

    // Le jeu ne rouvre pas sa sortie quand on le lui demande : au bout de trois secondes elle reprend, telle quelle.
    pupitre.demander(ORIGINAL);
    assert!(jeu.bloc(&|_, _| 0.1));
    let refuses = (0..1000).take_while(|_| !jeu.bloc(&|_, _| 0.1)).count();
    assert_eq!(refuses, REFUS_MAX as usize);
    assert!((0..10).all(|_| jeu.bloc(&|_, _| 0.1)));

    // Un nouveau choix efface le refus.
    pupitre.demander(ENCEINTES);
    assert_eq!(pupitre.choix(), ENCEINTES);
    drop(jeu);

    // Le jeu n'arrive pas à ouvrir la sortie à travers nous : on la lui rend.
    let mut passage = unsafe { Passage::avec(appareil, pupitre, true) };
    assert!(passage.entoure());
    passage.retirer();
    assert!(!passage.entoure() && passage.appareil() == appareil);
    assert_eq!(
        (pupitre.choix(), pupitre.statut(false).as_str()),
        (ORIGINAL, REFUS[1][0])
    );
    drop(passage);
    let rien = unsafe { Passage::avec(null_mut(), pupitre, true) };
    assert!(rien.appareil().is_null() && !rien.entoure());
    unsafe { relacher(appareil) };
    assert_eq!(w.lock().unwrap().vivants, 0);
}

/// Windows Sonic, ou un vrai cinéma : Windows place déjà les voies. Le jeu les lui donne, rien n'est ajouté par-dessus.
#[test]
fn hnh_son_un_relief_deja_donne_par_windows_reste_seul() {
    let (w, appareil, pupitre) = faux_windows();
    w.lock().unwrap().mobiles = (BON, 112);
    pupitre.demander(CASQUE);
    let mut jeu = ouvrir(appareil, pupitre, 0);
    assert!((0..30).all(|_| jeu.bloc(&hasard)));
    assert_eq!(
        pupitre.statut(false),
        "Casque : Windows place déjà les 12 voies du jeu."
    );
    drop(jeu);
    unsafe { relacher(appareil) };
    let carnet = w.lock().unwrap();
    assert_eq!(
        (carnet.vivants, carnet.flux.len(), carnet.flux[0].1.len()),
        (0, 1, 12)
    );
    for (genre, x) in &carnet.flux[0].1 {
        assert!(
            x.iter()
                .enumerate()
                .all(|(t, v)| v.to_bits() == hasard(*genre, t).to_bits())
        );
    }
}

/// Le vrai Windows annonce toutes les voies, hauteur comprise, même sans son spatial : c'est alors à nous de placer celles du
/// jeu, et Windows ne reçoit que deux voies. De même s'il ne sait pas dire combien d'objets mobiles il accepte.
#[test]
fn hnh_son_sans_son_spatial_le_casque_place_les_voies() {
    let echec = 0x8000_4005_u32 as i32;
    for mobiles in [(BON, 0), (echec, 0), (echec, 112)] {
        let (w, appareil, pupitre) = faux_windows();
        w.lock().unwrap().mobiles = mobiles;
        pupitre.demander(CASQUE);
        let mut jeu = ouvrir(appareil, pupitre, 0);
        assert!((0..30).all(|_| jeu.bloc(&|g, t| hasard(g, t) * 0.1)));
        assert_eq!(
            pupitre.statut(false),
            "Casque : 12 voies du jeu autour de la tête."
        );
        drop(jeu);
        unsafe { relacher(appareil) };
        let carnet = w.lock().unwrap();
        let [(masque, recues)] = &carnet.flux[..] else {
            panic!("une seule ouverture");
        };
        assert_eq!((carnet.vivants, *masque), (0, GAUCHE | DROITE));
        assert_eq!(
            recues.iter().map(|v| v.0).collect::<Vec<_>>(),
            [GAUCHE, DROITE]
        );
        assert!(recues.iter().all(|v| v.1.iter().any(|x| *x != 0.0)));
    }
}

#[test]
fn hnh_son_les_textes_de_f10_tiennent_sur_une_ligne() {
    let pupitre = Pupitre::neuf();
    let mut textes: Vec<String> = REFUS.iter().flatten().map(|t| t.to_string()).collect();
    pupitre.voies.store(12, Ordering::Relaxed);
    pupitre.gain.store(0.01f32.to_bits(), Ordering::Relaxed);
    for choix in [ORIGINAL, CASQUE, ENCEINTES] {
        pupitre.demander(choix);
        for rendu in [false, true] {
            pupitre.rendu.store(rendu, Ordering::Relaxed);
            let [francais, anglais] = [false, true].map(|anglais| pupitre.statut(anglais));
            assert!(francais != anglais && !anglais.contains(" voies"));
            assert_eq!(francais.contains("40,0 dB"), anglais.contains("40.0 dB"));
            textes.extend([francais, anglais]);
        }
    }
    println!("{textes:#?}");
    for texte in textes {
        assert!(texte.chars().count() <= 74, "{texte}");
    }
}

// ---------------------------------------------------------------- le calcul

/// Passe `x` (voie par voie) dans le casque, par blocs de 10 ms ; rend les deux oreilles.
fn au_casque(voies: &[(u32, Vec<f32>)]) -> [Vec<f32>; 2] {
    let mut casque = Casque::neuf(FS);
    let mut sortie = [Vec::new(), Vec::new()];
    for debut in (0..voies[0].1.len()).step_by(BLOC) {
        let entrees: Vec<(u32, f32, &[f32])> = voies
            .iter()
            .map(|(g, x)| (*g, 1.0, &x[debut..debut + BLOC]))
            .collect();
        for (o, x) in sortie.iter_mut().zip(casque.rendre(BLOC, &entrees)) {
            o.extend_from_slice(x);
        }
    }
    sortie
}

/// Passe `x` dans les enceintes, réglage en place depuis le début.
fn aux_enceintes(voies: &[(u32, Vec<f32>)]) -> Vec<Vec<f32>> {
    let mut sur_place = SurPlace::neuf(FS);
    // Trois blocs de silence : la mise en place, puis le fondu.
    for _ in 0..3 {
        let mut rien = vec![[0f32; BLOC]; voies.len()];
        let mut vues: Vec<(u32, &mut [f32])> = voies
            .iter()
            .zip(&mut rien)
            .map(|((g, _), x)| (*g, &mut x[..]))
            .collect();
        assert!(sur_place.passer(Effet::Enceintes, &mut vues));
    }
    let mut sortie: Vec<Vec<f32>> = voies.iter().map(|_| Vec::new()).collect();
    for debut in (0..voies[0].1.len()).step_by(BLOC) {
        let mut blocs: Vec<Vec<f32>> = voies
            .iter()
            .map(|(_, x)| x[debut..debut + BLOC].to_vec())
            .collect();
        let mut vues: Vec<(u32, &mut [f32])> = voies
            .iter()
            .zip(&mut blocs)
            .map(|((g, _), x)| (*g, &mut x[..]))
            .collect();
        assert!(sur_place.passer(Effet::Enceintes, &mut vues));
        for (o, x) in sortie.iter_mut().zip(blocs) {
            o.extend(x);
        }
    }
    sortie
}

/// Un bruit rose : autant d'énergie par octave (somme de sept bruits filtrés, recette de P. Kellet).
fn rose(genre: u32, longueur: usize, niveau: f32) -> Vec<f32> {
    let mut b = [0f32; 7];
    (0..longueur)
        .map(|t| {
            let w = hasard(genre, t);
            b[0] = 0.99886 * b[0] + w * 0.0555179;
            b[1] = 0.99332 * b[1] + w * 0.0750759;
            b[2] = 0.96900 * b[2] + w * 0.1538520;
            b[3] = 0.86650 * b[3] + w * 0.3104856;
            b[4] = 0.55000 * b[4] + w * 0.5329522;
            b[5] = -0.7616 * b[5] - w * 0.0168980;
            let y = b.iter().sum::<f32>() + w * 0.5362;
            b[6] = w * 0.115926;
            y * niveau
        })
        .collect()
}

/// La puissance pesée comme l'oreille (ITU-R BS.1770), toutes voies ensemble, sans la première demi-seconde.
fn puissance(voies: &[Vec<f32>]) -> f64 {
    voies
        .iter()
        .map(|x| {
            let mut y = x.clone();
            for f in [
                Filtre::plateau_haut(FS, 1_682.0, 4.0),
                Filtre::passe_haut(FS, 38.0, 0.5),
            ] {
                Memoire::default().passer(&f, &mut y);
            }
            let y = &y[24_000..];
            y.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / y.len() as f64
        })
        .sum()
}

fn db(x: f64) -> f64 {
    10.0 * x.log10()
}

/// Le gain d'une oreille ou d'une enceinte à la fréquence `f`, en dB, mesuré avec un sinus d'une seconde.
fn gain(x: &[f32], f: f64, niveau: f64) -> f64 {
    let x = &x[24_000..];
    let (mut re, mut im) = (0.0, 0.0);
    for (t, v) in x.iter().enumerate() {
        let w = 2.0 * std::f64::consts::PI * f * t as f64 / FS;
        re += f64::from(*v) * w.cos();
        im += f64::from(*v) * w.sin();
    }
    20.0 * ((re * re + im * im).sqrt() * 2.0 / x.len() as f64 / niveau).log10()
}

const SECONDES: usize = 4 * 48_000;

#[test]
fn hnh_son_le_niveau_moyen_ne_bouge_pas() {
    let bruit = |genre: u32| rose(genre, SECONDES, 0.05);
    let stereo = [(GAUCHE, bruit(GAUCHE)), (DROITE, bruit(DROITE))];
    let mono = [(GAUCHE, bruit(GAUCHE)), (DROITE, bruit(GAUCHE))];
    let avant =
        |v: &[(u32, Vec<f32>)]| puissance(&v.iter().map(|x| x.1.clone()).collect::<Vec<_>>());
    for (nom, voies) in [("stereo", &stereo), ("mono", &mono)] {
        let enceintes = db(puissance(&aux_enceintes(voies)) / avant(voies));
        let casque = db(puissance(&au_casque(voies)) / avant(voies));
        println!("niveau, {nom} : enceintes {enceintes:+.2} dB, casque {casque:+.2} dB");
        assert!(
            enceintes.abs() < 0.5 && casque.abs() < 1.0,
            "{nom} {enceintes} {casque}"
        );
    }
    // Voie par voie, contre la réduction en stéréo que fait le jeu lui-même : une voie de côté entière d'un côté, le
    // centre à 0,707 de chaque côté. Dans les deux cas l'énergie est celle de la voie.
    for place in PLACES.iter().filter(|p| p.genre != GRAVES) {
        let voie = [(place.genre, bruit(place.genre))];
        let casque = db(puissance(&au_casque(&voie)) / avant(&voie));
        println!(
            "niveau, voie {:#x} seule : casque {casque:+.2} dB",
            place.genre
        );
        let marge = if [GAUCHE, DROITE].contains(&place.genre) {
            1.6
        } else {
            0.6
        };
        assert!(casque.abs() < marge, "{:#x} {casque}", place.genre);
    }
    // Toutes les voies à la fois, comme une rue pleine de monde.
    let tout: Vec<(u32, Vec<f32>)> = PLACES
        .iter()
        .filter(|p| p.genre != GRAVES)
        .map(|p| (p.genre, bruit(p.genre)))
        .collect();
    let casque = db(puissance(&au_casque(&tout)) / avant(&tout));
    println!("niveau, onze voies : casque {casque:+.2} dB");
    assert!(casque.abs() < 0.6, "{casque}");
}

#[test]
fn hnh_son_la_reponse_en_frequence_est_modeste() {
    println!(
        "Hz      enceintes  casque : milieu  centre  cote pres  cote loin  arriere pres  haut pres"
    );
    for f in [
        20.0, 30.0, 40.0, 63.0, 100.0, 160.0, 250.0, 400.0, 700.0, 1000.0, 2000.0, 3000.0, 5000.0,
        8000.0, 12000.0, 16000.0,
    ] {
        let onde: Vec<f32> = (0..48_000).map(|t| sinus(f, 0.1, t)).collect();
        let enceintes = gain(
            &aux_enceintes(&[(GAUCHE, onde.clone()), (DROITE, onde.clone())])[0],
            f,
            0.1,
        );
        let mono = au_casque(&[(GAUCHE, onde.clone()), (DROITE, onde.clone())]);
        let milieu = gain(&mono[0], f, 0.1);
        assert!(mono[0] == mono[1], "un son au milieu doit y rester");
        let seule = |genre: u32| au_casque(&[(genre, onde.clone())]).map(|x| gain(&x, f, 0.1));
        let (centre, cote, arriere, haut) = (seule(CENTRE), seule(0x20), seule(0x80), seule(0x200));
        println!(
            "{f:>6}  {enceintes:>+8.2}  {milieu:>+14.2}  {:>+6.2}  {:>+9.2}  {:>+9.2}  {:>+12.2}  {:>+9.2}",
            centre[0], cote[0], cote[1], arriere[0], haut[0]
        );
        // Rien au-delà de 3 dB, sauf sous 30 Hz, qu'on n'entend pas.
        if f >= 30.0 {
            assert!(
                (-3.0..=3.0).contains(&enceintes),
                "enceintes {f} {enceintes}"
            );
            assert!((-3.0..=3.0).contains(&milieu), "casque {f} {milieu}");
        }
        if f >= 1000.0 {
            assert!(cote[0] > cote[1] + 3.0, "{f} {cote:?}");
        }
    }
}

#[test]
fn hnh_son_la_tete_ne_change_pas_l_energie_et_la_gauche_est_le_miroir_de_la_droite() {
    for place in PLACES.iter().filter(|p| p.azimut.abs() >= 45.0) {
        let (proche, loin) = ombre(place.cote());
        assert!((proche * proche + loin * loin - 2.0).abs() < 1e-12 && proche > loin && loin > 0.0);
        let demi = std::f64::consts::FRAC_1_SQRT_2;
        let (proche, loin) = (
            Filtre::passage(FS, 1_248.0, demi, demi * proche),
            Filtre::passage(FS, 1_248.0, demi, demi * loin),
        );
        for f in [20.0, 200.0, 1_000.0, 3_000.0, 10_000.0, 20_000.0] {
            assert!(
                (proche.puissance(FS, f) + loin.puissance(FS, f) - 1.0).abs() < 1e-9,
                "{f}"
            );
        }
    }
    for (gauche, droite) in [
        (GAUCHE, DROITE),
        (0x20, 0x40),
        (0x80, 0x100),
        (0x200, 0x400),
        (0x800, 0x1000),
    ] {
        let bruit = rose(1, 48_000, 0.05);
        let a = au_casque(&[(gauche, bruit.clone())]);
        let b = au_casque(&[(droite, bruit)]);
        assert!(a[0] == b[1] && a[1] == b[0], "{gauche:#x}");
        assert!(a[0] != a[1]);
    }
}

#[test]
fn hnh_son_le_retard_reste_sous_deux_milliemes() {
    let clic = |genre: u32| {
        let mut x = vec![0.0; BLOC];
        x[0] = 0.5;
        au_casque(&[(genre, x)]).map(|o| o.iter().position(|v| v.abs() > 1e-4).unwrap())
    };
    assert_eq!(clic(CENTRE), [AVANCE, AVANCE]);
    // De côté, l'autre oreille entend 31 échantillons plus tard : 0,65 millième de seconde, le tour d'une tête.
    assert_eq!(clic(0x20), [AVANCE, AVANCE + 31]);
    assert_eq!(clic(0x40), [AVANCE + 31, AVANCE]);
    assert!((AVANCE + 31) as f64 / FS < 0.002);
    let mut x = vec![0.0; BLOC];
    x[0] = 0.5;
    let y = aux_enceintes(&[(GAUCHE, x.clone()), (DROITE, x)]);
    assert_eq!(y[0].iter().position(|v| v.abs() > 1e-4), Some(AVANCE));
}

#[test]
fn hnh_son_les_explosions_ne_saturent_jamais() {
    // Le limiteur seul : sous le plafond, il rend le même son au bit près, 64 échantillons plus tard.
    let passer = |x: &[f32]| {
        let mut l = Limiteur::neuf(FS, 1);
        let (mut y, mut bas) = (x.to_vec(), 1f32);
        for bloc in y.chunks_mut(BLOC) {
            let cretes: Vec<f32> = bloc.iter().map(|v| v.abs()).collect();
            l.mesurer(&cretes);
            l.appliquer(0, bloc);
            l.avancer();
            bas = bas.min(l.plus_bas);
        }
        (y, bas)
    };
    let doux: Vec<f32> = (0..9_600).map(|t| hasard(1, t) * 0.88).collect();
    let (y, bas) = passer(&doux);
    assert_eq!(bas, 1.0);
    assert!(
        y[AVANCE..]
            .iter()
            .zip(&doux)
            .all(|(a, b)| a.to_bits() == b.to_bits())
    );

    // Une explosion huit fois trop forte, des clics isolés, un sinus deux fois trop fort, puis du calme.
    let mut fort: Vec<f32> = (0..120_000)
        .map(|t| match t {
            10_000..=20_000 => hasard(2, t) * 8.0,
            30_000 | 30_001 | 31_500 => -5.0,
            40_000..=60_000 => sinus(80.0, 2.0, t),
            _ => sinus(440.0, 0.3, t),
        })
        .collect();
    let (y, bas) = passer(&fort);
    let pic = y.iter().fold(0f32, |m, v| m.max(v.abs()));
    assert!(pic <= PLAFOND * 1.000_01, "{pic}");
    assert!(bas < 0.2, "{bas}");
    // Une seconde après, le son est de nouveau exactement celui d'entrée : rien ne reste écrasé.
    assert!(
        y[108_000..]
            .iter()
            .zip(&fort[108_000 - AVANCE..])
            .all(|(a, b)| a.to_bits() == b.to_bits())
    );

    // Par les deux réglages, avec des graves en plus et des valeurs folles : jamais plus que le plafond.
    fort[50_000] = f32::NAN;
    fort[50_001] = f32::INFINITY;
    fort[50_002] = -1e30;
    let voies: Vec<(u32, Vec<f32>)> = PLACES.iter().map(|p| (p.genre, fort.clone())).collect();
    for oreille in au_casque(&voies).iter().chain(&aux_enceintes(&voies[..4])) {
        let pic = oreille.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(
            oreille.iter().all(|v| v.is_finite()) && pic <= PLAFOND * 1.000_01,
            "{pic}"
        );
        assert!(pic > 0.5);
    }
}

#[test]
fn hnh_son_le_calcul_ne_prend_presque_rien() {
    let voies: Vec<(u32, Vec<f32>)> = PLACES
        .iter()
        .map(|p| (p.genre, rose(p.genre, 48_000, 0.3)))
        .collect();
    let bloc = |f: &dyn Fn()| {
        let depuis = Instant::now();
        f();
        depuis.elapsed().as_secs_f64() * 1e6 / 100.0
    };
    let casque = bloc(&|| {
        au_casque(&voies);
    });
    let enceintes = bloc(&|| {
        aux_enceintes(&voies[..2]);
    });
    println!(
        "par bloc de 10 ms : casque (12 voies) {casque:.0} us, enceintes (2 voies) {enceintes:.0} us"
    );
    // 5 % d'un coeur : 500 us. Sans optimisation du compilateur, la mesure ne veut rien dire.
    if !cfg!(debug_assertions) {
        assert!(casque < 500.0 && enceintes < 500.0);
    }
}

// ---------------------------------------------------------------- le vrai Windows, en silence

/// La vraie sortie de son par défaut de ce PC, ouverte, remplie de zéros et fermée avec les appels du jeu, dans son ordre
/// (`title+0x1E7F580`, `0x43ADE50`, `0x43ADF30`, `0x5BB64A0`) : sans nous, puis à travers [`Passage`]. Rien d'autre que du
/// silence n'y est écrit ; ni volume, ni sortie par défaut, ni réglage de Windows n'est touché.
mod vrai {
    use super::*;
    use std::collections::BTreeMap;
    use std::ptr::null;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserve: *const c_void, mode: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            classe: *const Guid,
            dehors: Objet,
            contexte: u32,
            iid: *const Guid,
            sortie: *mut Objet,
        ) -> i32;
        fn CoTaskMemFree(memoire: Objet);
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(securite: *const c_void, manuel: i32, leve: i32, nom: *const u16) -> Objet;
        fn WaitForSingleObject(objet: Objet, ms: u32) -> u32;
        fn CloseHandle(objet: Objet) -> i32;
    }

    const ENUMERATEUR: Guid = guid(0xbcde0395_e52f_467c_8e3d_c4579291692e);
    const IID_ENUMERATEUR: Guid = guid(0xa95664d2_9614_4f35_a746_de8db63617e6);
    const IID_NIVEAU: Guid = guid(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);
    const IID_HORLOGE: Guid = guid(0xcd63314f_3fba_4a1b_812c_ef96358728e7);
    const FORME: (Guid, u32) = (guid(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), 0);

    type ParDefaut = unsafe extern "system" fn(Objet, u32, u32, *mut Objet) -> i32;
    type Valeur = unsafe extern "system" fn(Objet, *const (Guid, u32), *mut [u64; 3]) -> i32;
    type Format = unsafe extern "system" fn(Objet, u32, *mut Objet) -> i32;
    type Niveau = unsafe extern "system" fn(Objet, *mut f32) -> i32;
    type Grand = unsafe extern "system" fn(Objet, *mut u64) -> i32;
    type Temps = unsafe extern "system" fn(Objet, *mut u64, *mut u64) -> i32;

    /// Chaque réponse, dans l'ordre où elle est venue ; les pareilles sont comptées ensemble.
    #[derive(Default)]
    struct Cahier(Vec<(String, i32, u32)>);

    impl Cahier {
        fn noter(&mut self, appel: &str, hr: i32) -> i32 {
            match self.0.iter_mut().find(|l| l.0 == appel && l.1 == hr) {
                Some(ligne) => ligne.2 += 1,
                None => self.0.push((appel.into(), hr, 1)),
            }
            hr
        }

        fn dire(&self, titre: &str) {
            println!("    {titre} :");
            for (appel, hr, fois) in &self.0 {
                println!("      {hr:#010x} x{fois:<4} {appel}");
            }
        }
    }

    // Entre `Passage` et Windows, un témoin qui passe tout tel quel, note ce que Windows répond, et vérifie que chaque
    // tampon rendu à Windows ne contient que des zéros.
    #[derive(Default)]
    struct Registre {
        cahier: Cahier,
        tampons: u64,
        pas_nuls: u64,
    }
    type Temoin = Arc<Mutex<Registre>>;
    type Tampons = Arc<Mutex<Vec<(usize, usize)>>>;
    struct TemoinAppareil(Compte, Temoin);
    struct TemoinSpatial(Compte, Temoin);
    struct TemoinFlux(Compte, Temoin, Tampons);
    struct TemoinVoix(#[allow(dead_code)] Compte, Temoin, Tampons);

    faux!(
        TemoinAppareil,
        TEMOIN_APPAREIL,
        7,
        [temoin_ouvrir as *const c_void, NON, NON, NON]
    );
    faux!(
        TemoinSpatial,
        TEMOIN_SPATIAL,
        11,
        [
            temoin_position as *const c_void,
            temoin_masque as *const c_void,
            temoin_mobiles as *const c_void,
            temoin_formats as *const c_void,
            NON,
            temoin_accepter as *const c_void,
            NON,
            temoin_ouvrir_flux as *const c_void
        ]
    );
    faux!(
        TemoinFlux,
        TEMOIN_FLUX,
        11,
        [
            NON,
            temoin_service as *const c_void,
            temoin_demarrer as *const c_void,
            temoin_arreter as *const c_void,
            NON,
            temoin_commencer as *const c_void,
            temoin_finir as *const c_void,
            temoin_ouvrir_voix as *const c_void
        ]
    );
    faux!(
        TemoinVoix,
        TEMOIN_VOIX,
        9,
        [temoin_tampon as *const c_void, NON, NON, NON, NON, NON]
    );

    fn note(temoin: &Temoin, appel: &str, hr: i32) -> i32 {
        temoin.lock().unwrap().cahier.noter(appel, hr)
    }

    unsafe extern "system" fn temoin_ouvrir(
        this: Objet,
        iid: *const Guid,
        contexte: u32,
        parametres: *const c_void,
        sortie: *mut Objet,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinAppareil>(this);
            let hr = methode::<Ouvrir>(p.reel, 3)(p.reel, iid, contexte, parametres, sortie);
            let quoi = match *iid {
                IID_CLIENT => "Activate(IAudioClient)",
                IID_SPATIAL => "Activate(ISpatialAudioClient)",
                _ => "Activate(autre)",
            };
            if hr >= 0 && *iid == IID_SPATIAL {
                let corps = TemoinSpatial(Compte::neuf(&p.corps.0.0), Arc::clone(&p.corps.1));
                sortie.write(neuf(*sortie, corps));
            }
            note(&p.corps.1, quoi, hr)
        }
    }

    unsafe extern "system" fn temoin_position(
        this: Objet,
        genre: u32,
        x: *mut f32,
        y: *mut f32,
        z: *mut f32,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let hr = methode::<Position>(p.reel, 3)(p.reel, genre, x, y, z);
            note(&p.corps.1, "GetStaticObjectPosition", hr)
        }
    }

    unsafe extern "system" fn temoin_masque(this: Objet, masque: *mut u32) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let hr = methode::<DonnerNombre>(p.reel, 4)(p.reel, masque);
            let quoi = format!("GetNativeStaticObjectTypeMask -> {:#x}", *masque);
            note(&p.corps.1, &quoi, hr)
        }
    }

    unsafe extern "system" fn temoin_mobiles(this: Objet, nombre: *mut u32) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let hr = methode::<DonnerNombre>(p.reel, 5)(p.reel, nombre);
            let quoi = format!("GetMaxDynamicObjectCount -> {}", *nombre);
            note(&p.corps.1, &quoi, hr)
        }
    }

    unsafe extern "system" fn temoin_formats(this: Objet, sortie: *mut Objet) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let hr = methode::<Donner>(p.reel, 6)(p.reel, sortie);
            note(&p.corps.1, "GetSupportedAudioObjectFormatEnumerator", hr)
        }
    }

    unsafe extern "system" fn temoin_accepter(this: Objet, format: *const c_void) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let hr = methode::<Accepter>(p.reel, 8)(p.reel, format);
            note(&p.corps.1, "IsAudioObjectFormatSupported", hr)
        }
    }

    unsafe extern "system" fn temoin_ouvrir_flux(
        this: Objet,
        variante: *const Variante,
        iid: *const Guid,
        sortie: *mut Objet,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinSpatial>(this);
            let masque = lire_demande(variante).map_or(0, |(d, _)| d.masque);
            let hr = methode::<OuvrirFlux>(p.reel, 10)(p.reel, variante, iid, sortie);
            if hr >= 0 {
                let corps = TemoinFlux(
                    Compte::neuf(&p.corps.0.0),
                    Arc::clone(&p.corps.1),
                    Tampons::default(),
                );
                sortie.write(neuf(*sortie, corps));
            }
            let quoi = format!("ActivateSpatialAudioStream(masque {masque:#x})");
            note(&p.corps.1, &quoi, hr)
        }
    }

    unsafe extern "system" fn temoin_service(
        this: Objet,
        iid: *const Guid,
        sortie: *mut Objet,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            let hr = methode::<Interroger>(p.reel, 4)(p.reel, iid, sortie);
            note(&p.corps.1, "GetService", hr)
        }
    }

    unsafe extern "system" fn temoin_demarrer(this: Objet) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            note(&p.corps.1, "Start", methode::<Agir>(p.reel, 5)(p.reel))
        }
    }

    unsafe extern "system" fn temoin_arreter(this: Objet) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            note(&p.corps.1, "Stop", methode::<Agir>(p.reel, 6)(p.reel))
        }
    }

    unsafe extern "system" fn temoin_commencer(
        this: Objet,
        mobiles: *mut u32,
        trames: *mut u32,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            p.corps.2.lock().unwrap().clear();
            let hr = methode::<Commencer>(p.reel, 8)(p.reel, mobiles, trames);
            note(&p.corps.1, "BeginUpdatingAudioObjects", hr)
        }
    }

    unsafe extern "system" fn temoin_finir(this: Objet) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            for (tampon, longueur) in p.corps.2.lock().unwrap().drain(..) {
                // Le tampon de Windows, encore à nous jusqu'à la fin du bloc.
                let x = std::slice::from_raw_parts_mut(tampon as *mut f32, longueur);
                let mut registre = p.corps.1.lock().unwrap();
                registre.tampons += 1;
                registre.pas_nuls += x.iter().filter(|v| **v != 0.0).count() as u64;
                x.fill(0.0);
            }
            let hr = methode::<Agir>(p.reel, 9)(p.reel);
            note(&p.corps.1, "EndUpdatingAudioObjects", hr)
        }
    }

    unsafe extern "system" fn temoin_ouvrir_voix(
        this: Objet,
        genre: u32,
        sortie: *mut Objet,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinFlux>(this);
            let hr = methode::<OuvrirVoix>(p.reel, 10)(p.reel, genre, sortie);
            if hr >= 0 {
                let corps = TemoinVoix(
                    Compte::neuf(&p.corps.0.0),
                    Arc::clone(&p.corps.1),
                    Arc::clone(&p.corps.2),
                );
                sortie.write(neuf(*sortie, corps));
            }
            let quoi = format!("ActivateSpatialAudioObject({genre:#x})");
            note(&p.corps.1, &quoi, hr)
        }
    }

    unsafe extern "system" fn temoin_tampon(
        this: Objet,
        tampon: *mut *mut f32,
        octets: *mut u32,
    ) -> i32 {
        unsafe {
            let p = moi::<TemoinVoix>(this);
            let hr = methode::<Tampon>(p.reel, 3)(p.reel, tampon, octets);
            if hr >= 0 {
                let vu = (*tampon as usize, *octets as usize / size_of::<f32>());
                p.corps.2.lock().unwrap().push(vu);
            }
            note(&p.corps.1, "GetBuffer", hr)
        }
    }

    /// Une sortie ouverte par les mêmes appels que le jeu.
    struct Sortie {
        spatial: Objet,
        flux: Objet,
        horloge: Objet,
        evenement: Objet,
        frequence: u32,
        voix: Vec<(u32, Objet)>,
        blocs: u32,
        trames: BTreeMap<u32, u32>,
        /// Attentes de 100 ms sans que Windows réclame un bloc, et temps entre deux blocs réclamés.
        attentes_vides: u32,
        dernier: Option<Instant>,
        ecarts: Vec<f64>,
        depart: Option<(u64, Instant)>,
        /// La plus haute crête lue sur la sortie, toutes applications ensemble.
        crete: f32,
    }

    unsafe fn ouvrir_sortie(appareil: Objet, cahier: &mut Cahier) -> Result<Sortie, String> {
        unsafe {
            let ouvrir = methode::<Ouvrir>(appareil, 3);
            let mut client = null_mut();
            // Sans réponse, le jeu compte douze canaux.
            let mut canaux = 12u16;
            let hr = ouvrir(appareil, &IID_CLIENT, 1, null(), &mut client);
            if cahier.noter("Activate(IAudioClient)", hr) >= 0 {
                let mut melange = null_mut();
                let hr = methode::<Donner>(client, 8)(client, &mut melange);
                if cahier.noter("GetMixFormat", hr) >= 0 && !melange.is_null() {
                    let mot = |a: usize| melange.cast::<u8>().add(a).cast::<u16>().read_unaligned();
                    canaux = mot(2);
                    println!(
                        "    sortie de Windows : {canaux} canaux, {} Hz, {} bits",
                        melange.cast::<u8>().add(4).cast::<u32>().read_unaligned(),
                        mot(14)
                    );
                    CoTaskMemFree(melange);
                }
                relacher(client);
            }
            let rate = |quoi: &str, hr: i32| Err(format!("{quoi} : {hr:#010x}"));
            let mut spatial = null_mut();
            let hr = ouvrir(appareil, &IID_SPATIAL, 1, null(), &mut spatial);
            if cahier.noter("Activate(ISpatialAudioClient)", hr) < 0 {
                return rate("Activate(ISpatialAudioClient)", hr);
            }
            let mut formats = null_mut();
            let hr = methode::<Donner>(spatial, 6)(spatial, &mut formats);
            if cahier.noter("GetSupportedAudioObjectFormatEnumerator", hr) < 0 {
                return rate("GetSupportedAudioObjectFormatEnumerator", hr);
            }
            let mut nombre = 0;
            let hr = methode::<DonnerNombre>(formats, 3)(formats, &mut nombre);
            cahier.noter("IAudioFormatEnumerator::GetCount", hr);
            if hr < 0 || nombre == 0 {
                return rate("aucun format", hr);
            }
            let mut format = null_mut();
            let hr = methode::<Format>(formats, 4)(formats, 0, &mut format);
            if cahier.noter("IAudioFormatEnumerator::GetFormat(0)", hr) < 0 {
                return rate("GetFormat(0)", hr);
            }
            let hr = methode::<Accepter>(spatial, 8)(spatial, format);
            cahier.noter("IsAudioObjectFormatSupported", hr);
            let mot = |a: usize| format.cast::<u8>().add(a).cast::<u16>().read_unaligned();
            let frequence = format.cast::<u8>().add(4).cast::<u32>().read_unaligned();
            println!(
                "    format d'une voie : genre {:#x}, {} voie, {frequence} Hz, {} bits, suite {} octets ({nombre} format(s))",
                mot(0),
                mot(2),
                mot(14),
                mot(16)
            );
            // Le choix du jeu : deux canaux, sa stéréo ; douze (ou pas de réponse), son 7.1.4.
            let masque = if canaux == 2 { GAUCHE | DROITE } else { TOUTES };
            let genres: Vec<u32> = (0..32)
                .map(|b| 1 << b)
                .filter(|g| masque & g != 0)
                .collect();
            let evenement = CreateEventW(null(), 0, 0, null());
            assert!(!evenement.is_null());
            let demande = Demande {
                format: format.cast(),
                masque,
                mobiles_min: 0,
                mobiles_max: 0,
                categorie: 6,
                evenement,
                notification: null_mut(),
            };
            let variante = Variante {
                genre: VT_BLOB,
                reserve: [0; 3],
                taille: 0x28,
                octets: (&raw const demande).cast(),
            };
            println!(
                "    le jeu demande {} voies (masque {masque:#x}) ; lire_demande : {}",
                genres.len(),
                if lire_demande(&variante).is_some() {
                    "reconnue"
                } else {
                    "INCONNUE"
                }
            );
            let mut flux = null_mut();
            let hr = methode::<OuvrirFlux>(spatial, 10)(spatial, &variante, &IID_FLUX, &mut flux);
            // Le jeu n'accepte que zéro.
            if cahier.noter("ActivateSpatialAudioStream", hr) != BON {
                relacher(formats);
                relacher(spatial);
                CloseHandle(evenement);
                return rate("ActivateSpatialAudioStream", hr);
            }
            for &genre in &genres {
                let (mut x, mut y, mut z) = (0f32, 0f32, 0f32);
                let hr = methode::<Position>(spatial, 3)(spatial, genre, &mut x, &mut y, &mut z);
                cahier.noter("GetStaticObjectPosition", hr);
            }
            relacher(formats);
            // Pas un appel du jeu : l'horloge de la sortie, en lecture, pour voir si elle avance vraiment.
            let mut horloge = null_mut();
            let hr = methode::<Interroger>(flux, 4)(flux, &IID_HORLOGE, &mut horloge);
            cahier.noter("(horloge) GetService(IAudioClock)", hr);
            if hr < 0 {
                horloge = null_mut();
            }
            let hr = methode::<Agir>(flux, 5)(flux);
            if cahier.noter("Start", hr) < 0 {
                return rate("Start", hr);
            }
            Ok(Sortie {
                spatial,
                flux,
                horloge,
                evenement,
                frequence,
                voix: genres.into_iter().map(|g| (g, null_mut())).collect(),
                blocs: 0,
                trames: BTreeMap::new(),
                attentes_vides: 0,
                dernier: None,
                ecarts: vec![],
                depart: None,
                crete: 0.0,
            })
        }
    }

    impl Sortie {
        fn heure(&self) -> Option<u64> {
            if self.horloge.is_null() {
                return None;
            }
            let (mut position, mut qpc) = (0u64, 0u64);
            let hr =
                unsafe { methode::<Temps>(self.horloge, 4)(self.horloge, &mut position, &mut qpc) };
            (hr >= 0).then_some(position)
        }

        /// `n` blocs de zéros, comme le jeu remplit les siens. Rend le premier refus.
        fn jouer(&mut self, n: u32, cahier: &mut Cahier, niveau: Objet) -> Result<(), i32> {
            let (mut faits, mut vides) = (0, 0);
            while faits < n {
                if unsafe { WaitForSingleObject(self.evenement, 100) } != 0 {
                    self.attentes_vides += 1;
                    vides += 1;
                    if vides >= 20 {
                        println!("    Windows ne réclame plus rien depuis 2 s");
                        return Err(-1);
                    }
                    continue;
                }
                vides = 0;
                let maintenant = Instant::now();
                if let Some(avant) = self.dernier.replace(maintenant) {
                    self.ecarts.push((maintenant - avant).as_secs_f64() * 1e3);
                }
                let mut perdu = None;
                unsafe {
                    let (mut mobiles, mut trames) = (0u32, 0u32);
                    let flux = self.flux;
                    let hr = methode::<Commencer>(flux, 8)(flux, &mut mobiles, &mut trames);
                    if cahier.noter("BeginUpdatingAudioObjects", hr) < 0 {
                        return Err(hr);
                    }
                    *self.trames.entry(trames).or_default() += 1;
                    for (genre, voix) in &mut self.voix {
                        if voix.is_null() {
                            let hr = methode::<OuvrirVoix>(flux, 10)(flux, *genre, voix);
                            if cahier.noter("ActivateSpatialAudioObject", hr) < 0 {
                                *voix = null_mut();
                                perdu = Some(hr);
                                break;
                            }
                        }
                        let (mut tampon, mut octets) = (null_mut::<f32>(), 0u32);
                        let hr = methode::<Tampon>(*voix, 3)(*voix, &mut tampon, &mut octets);
                        if cahier.noter("GetBuffer", hr) < 0 {
                            perdu = Some(hr);
                            break;
                        }
                        assert_eq!(octets, trames * 4, "la taille annoncée au jeu");
                        // Du silence, et rien d'autre.
                        std::ptr::write_bytes(tampon, 0, trames as usize);
                    }
                    let hr = methode::<Agir>(flux, 9)(flux);
                    if cahier.noter("EndUpdatingAudioObjects", hr) < 0 {
                        perdu = perdu.or(Some(hr));
                    }
                    let mut crete = 0f32;
                    if !niveau.is_null() && methode::<Niveau>(niveau, 3)(niveau, &mut crete) >= 0 {
                        self.crete = self.crete.max(crete);
                    }
                }
                if let Some(hr) = perdu {
                    return Err(hr);
                }
                if self.depart.is_none() {
                    self.depart = self.heure().map(|h| (h, Instant::now()));
                }
                self.blocs += 1;
                faits += 1;
            }
            Ok(())
        }

        /// Ce que cette sortie a fait ; le nombre de périodes manquées.
        fn bilan(&self) -> u32 {
            let trames = self.trames.keys().copied().max().unwrap_or(0);
            let periode = f64::from(trames) / f64::from(self.frequence.max(1)) * 1e3;
            // Le premier écart comprend le démarrage de la sortie.
            let ecarts = self.ecarts.get(1..).unwrap_or(&[]);
            let moyenne = ecarts.iter().sum::<f64>() / ecarts.len().max(1) as f64;
            let pire = ecarts.iter().copied().fold(0.0, f64::max);
            let manquees: u32 = ecarts
                .iter()
                .map(|e| ((e / periode).round() as u32).saturating_sub(1))
                .sum();
            println!(
                "    {} blocs de {:?} trames ; période {periode:.2} ms, mesurée {moyenne:.2} ms, pire écart {pire:.2} ms ; \
                 {manquees} période(s) manquée(s), {} attente(s) vide(s) de 100 ms",
                self.blocs, self.trames, self.attentes_vides
            );
            if let (Some((debut, depuis)), Some(fin)) = (self.depart, self.heure()) {
                let mut frequence = 0u64;
                unsafe { methode::<Grand>(self.horloge, 3)(self.horloge, &mut frequence) };
                println!(
                    "    horloge de la sortie : avancée de {:.0} ms en {:.0} ms ; crête de la sortie {:.6}",
                    (fin - debut) as f64 / frequence.max(1) as f64 * 1e3,
                    depuis.elapsed().as_secs_f64() * 1e3,
                    self.crete
                );
            } else {
                println!(
                    "    horloge de la sortie : pas de réponse ; crête {:.6}",
                    self.crete
                );
            }
            manquees + self.attentes_vides
        }

        /// Ferme. `jeu` : comme lui, le client d'abord, puis le flux ; il ne rend jamais ses voix (`title+0x5BB64A0`).
        fn fermer(self, cahier: &mut Cahier, jeu: bool) {
            let lacher = |objet: Objet| unsafe {
                if objet.is_null() {
                    0
                } else {
                    methode::<Compter>(objet, 2)(objet)
                }
            };
            unsafe {
                lacher(self.horloge);
                cahier.noter("Stop", methode::<Agir>(self.flux, 6)(self.flux));
                if jeu {
                    let restes = (lacher(self.spatial), lacher(self.flux));
                    println!(
                        "    fermée, voix oubliées ; références restantes (client, flux) : {restes:?}"
                    );
                } else {
                    for (_, voix) in &self.voix {
                        lacher(*voix);
                    }
                    let restes = (lacher(self.flux), lacher(self.spatial));
                    println!("    fermée ; références restantes (flux, client) : {restes:?}");
                }
                assert_ne!(CloseHandle(self.evenement), 0);
            }
        }
    }

    const NOMS: [&str; 3] = ["Origine", "Casque", "Enceintes"];

    /// Des objets donnés à un autre fil : le jeu ferme et rouvre sa sortie sur un autre que celui qui la remplit.
    struct Donne<T>(T);
    // SAFETY: les objets de Windows et les nôtres acceptent tout fil ; un seul s'en sert à la fois.
    unsafe impl<T> Send for Donne<T> {}

    /// Fait `quoi` sur ce fil, ou sur un fil neuf qu'on attend.
    fn sur_un_fil<T>(autre: bool, quoi: impl FnOnce() -> T) -> T {
        if !autre {
            return quoi();
        }
        let quoi = Donne(quoi);
        std::thread::scope(|fils| {
            let fil = fils.spawn(move || {
                let Donne(quoi) = { quoi };
                unsafe {
                    assert!(CoInitializeEx(null(), 0) >= 0);
                    let fait = Donne(quoi());
                    CoUninitialize();
                    fait
                }
            });
            fil.join().expect("l'autre fil").0
        })
    }

    /// Ce que le jeu voit de sa sortie : l'accroche ouvre à travers nous, il joue `blocs` blocs dans chaque réglage de la
    /// suite, et rouvre sa sortie quand elle est « perdue ». Rend si tout s'est passé comme prévu.
    fn partie(
        appareil: Objet,
        niveau: Objet,
        suite: &[u8],
        blocs: u32,
        a_la_maniere_du_jeu: bool,
        attendu: &str,
    ) -> bool {
        let octets: &'static [AtomicU8; 3] = Box::leak(Box::new([0, 0, 1].map(AtomicU8::new)));
        let mut cahier = Cahier::default();
        let ouvrir = |cahier: &mut Cahier| {
            sur_un_fil(a_la_maniere_du_jeu, || unsafe {
                // Comme l'accroche : entouré pendant l'ouverture, puis relâché.
                let passage = Passage::neuf(appareil);
                println!(
                    "    objet donné au jeu : {}",
                    if passage.entoure() {
                        "le nôtre"
                    } else {
                        "celui de Windows"
                    }
                );
                let sortie = ouvrir_sortie(passage.appareil(), cahier);
                passage.ouverte(octets.as_ptr().cast_mut().cast());
                sortie
            })
        };
        let mut bon = true;
        demander(Some(f64::from(suite[0])));
        let mut sortie = match ouvrir(&mut cahier) {
            Ok(sortie) => sortie,
            Err(raison) => {
                cahier.dire("réponses");
                println!("    NON : {raison}");
                demander(Some(0.0));
                return false;
            }
        };
        for (rang, &choix) in suite.iter().enumerate() {
            println!("   - {}", NOMS[usize::from(choix)]);
            if rang > 0 {
                demander(Some(f64::from(choix)));
            }
            let mut reste = blocs;
            let mut rouvertures = 0;
            while reste > 0 {
                let avant = sortie.blocs;
                // Le jeu regarde d'abord si on lui demande de rouvrir.
                let joue = if octets[0].swap(0, Ordering::Relaxed) == 1 {
                    println!("    « Windows a changé de sortie » : l'octet du jeu est levé");
                    Err(APPAREIL_PERDU)
                } else {
                    sortie.jouer(reste, &mut cahier, niveau)
                };
                reste -= (sortie.blocs - avant).min(reste);
                let Err(hr) = joue else { break };
                rouvertures += 1;
                println!(
                    "    après {} bloc(s), {hr:#010x} : le jeu ferme et rouvre",
                    sortie.blocs - avant
                );
                if hr != APPAREIL_PERDU || rouvertures > 1 || rang == 0 {
                    println!("    NON : ce n'était pas prévu");
                    bon = false;
                    break;
                }
                let coupure = Instant::now();
                sortie.bilan();
                sur_un_fil(a_la_maniere_du_jeu, || {
                    sortie.fermer(&mut cahier, a_la_maniere_du_jeu);
                });
                std::thread::sleep(Duration::from_millis(100));
                sortie = match ouvrir(&mut cahier) {
                    Ok(sortie) => sortie,
                    Err(raison) => {
                        cahier.dire("réponses");
                        println!("    NON : {raison}");
                        demander(Some(0.0));
                        return false;
                    }
                };
                println!(
                    "    rouverte en {:.0} ms, dont 100 d'attente",
                    coupure.elapsed().as_secs_f64() * 1e3
                );
            }
            println!("    statut() : {}", statut());
            bon &= PUPITRE.refus.load(Ordering::Relaxed) == 0;
            bon &= choix != CASQUE || statut() == attendu;
            if !bon {
                break;
            }
        }
        let manquees = sortie.bilan();
        sortie.fermer(&mut cahier, a_la_maniere_du_jeu);
        cahier.dire("réponses au jeu");
        println!("    après fermeture, statut() : {}", statut());
        demander(Some(0.0));
        PUPITRE.appel.store(null_mut(), Ordering::Relaxed);
        println!(
            "    {}",
            match (bon, manquees) {
                (true, 0) => "OUI : ouvert, joué, fermé".to_owned(),
                (true, n) => format!("OUI, avec {n} période(s) manquée(s)"),
                (false, _) => "NON".to_owned(),
            }
        );
        bon
    }

    /// Des zéros restent des zéros à travers nos réglages et leurs réouvertures : prouvé sur le faux Windows avant de
    /// toucher au vrai.
    fn le_silence_reste_du_silence() {
        for (depart, suite) in [(ENCEINTES, CASQUE), (CASQUE, ORIGINAL), (CASQUE, ENCEINTES)] {
            let (w, appareil, pupitre) = faux_windows();
            pupitre.demander(depart);
            let mut jeu = super::ouvrir(appareil, pupitre, 0);
            let rien = |_: u32, _: usize| 0f32;
            assert!((0..300).all(|_| jeu.bloc(&rien)));
            pupitre.demander(suite);
            while jeu.bloc(&rien) {}
            drop(jeu);
            let mut jeu = super::ouvrir(appareil, pupitre, 0);
            assert!((0..300).all(|_| jeu.bloc(&rien)));
            drop(jeu);
            unsafe { relacher(appareil) };
            let carnet = w.lock().unwrap();
            let echantillons: usize = carnet
                .flux
                .iter()
                .flat_map(|f| &f.1)
                .map(|v| v.1.len())
                .sum();
            assert_eq!(carnet.flux.len(), 2);
            assert!(echantillons >= 600 * BLOC, "{echantillons}");
            assert!(
                carnet
                    .flux
                    .iter()
                    .flat_map(|f| &f.1)
                    .all(|v| v.1.iter().all(|e| *e == 0.0))
            );
        }
    }

    /// Ce que Windows annonce de chaque sortie active, sans en ouvrir aucune.
    unsafe fn annoncer(enumerateur: Objet) {
        unsafe {
            let mut sorties = null_mut();
            let hr = methode::<ParDefaut>(enumerateur, 3)(enumerateur, 0, 1, &mut sorties);
            let mut nombre = 0;
            if hr < 0 || methode::<DonnerNombre>(sorties, 3)(sorties, &mut nombre) < 0 {
                println!("sorties actives : {hr:#010x}");
                return;
            }
            for rang in 0..nombre {
                let (mut appareil, mut spatial) = (null_mut(), null_mut());
                if methode::<Format>(sorties, 4)(sorties, rang, &mut appareil) < 0 {
                    continue;
                }
                let hr =
                    methode::<Ouvrir>(appareil, 3)(appareil, &IID_SPATIAL, 1, null(), &mut spatial);
                if hr >= 0 {
                    let (mut masque, mut mobiles) = (0u32, 0u32);
                    let a = methode::<DonnerNombre>(spatial, 4)(spatial, &mut masque);
                    let b = methode::<DonnerNombre>(spatial, 5)(spatial, &mut mobiles);
                    let c = methode::<Disponible>(spatial, 9)(spatial, &IID_FLUX, null());
                    println!(
                        "sortie active {rang} : masque natif {masque:#x} ({a:#010x}), {mobiles} objets mobiles au plus \
                         ({b:#010x}), flux disponible {c:#010x}"
                    );
                    relacher(spatial);
                } else {
                    println!("sortie active {rang} : Activate(ISpatialAudioClient) {hr:#010x}");
                }
                relacher(appareil);
            }
            relacher(sorties);
        }
    }

    #[test]
    #[ignore = "vraie sortie de son de Windows, en silence"]
    fn hnh_son_la_vraie_sortie_de_windows() {
        le_silence_reste_du_silence();
        println!("silence : des zéros restent des zéros dans nos deux réglages (faux Windows)");
        preparer(|texte| println!("    journal : {texte}"));
        unsafe {
            let hr = CoInitializeEx(null(), 0);
            println!("CoInitializeEx {hr:#010x}");
            assert!(hr >= 0);
            let mut enumerateur = null_mut();
            let hr = CoCreateInstance(
                &ENUMERATEUR,
                null_mut(),
                0x17,
                &IID_ENUMERATEUR,
                &mut enumerateur,
            );
            println!("CoCreateInstance(MMDeviceEnumerator) {hr:#010x}");
            assert!(hr >= 0);
            let mut appareil = null_mut();
            let hr = methode::<ParDefaut>(enumerateur, 4)(enumerateur, 0, 0, &mut appareil);
            println!("GetDefaultAudioEndpoint(eRender, eConsole) {hr:#010x}");
            assert!(hr >= 0 && !appareil.is_null());
            let mut etat = 0;
            let hr = methode::<DonnerNombre>(appareil, 6)(appareil, &mut etat);
            println!("état de la sortie : {etat} (1 : active) {hr:#010x}");
            let mut proprietes = null_mut();
            if methode::<Proprietes>(appareil, 4)(appareil, 0, &mut proprietes) >= 0 {
                let mut valeur = [0u64; 3];
                let hr = methode::<Valeur>(proprietes, 5)(proprietes, &FORME, &mut valeur);
                println!(
                    "forme de la sortie : {} (1 haut-parleurs, 3 casque, 5 casque-micro, 9 écran) {hr:#010x}",
                    valeur[1] as u32
                );
                relacher(proprietes);
            }
            let mut niveau = null_mut();
            let hr = methode::<Ouvrir>(appareil, 3)(appareil, &IID_NIVEAU, 1, null(), &mut niveau);
            println!("crête de la sortie, en lecture : {hr:#010x}");
            annoncer(enumerateur);
            // Sans son spatial de Windows, c'est à nous de placer les voies ; sinon, à lui.
            let (mut spatial, mut mobiles) = (null_mut(), 0u32);
            let hr =
                methode::<Ouvrir>(appareil, 3)(appareil, &IID_SPATIAL, 1, null(), &mut spatial);
            assert!(hr >= 0, "{hr:#010x}");
            let hr = methode::<DonnerNombre>(spatial, 5)(spatial, &mut mobiles);
            relacher(spatial);
            let attendu = if hr >= 0 && mobiles > 0 {
                "Casque : Windows place déjà les 12 voies du jeu."
            } else {
                "Casque : 12 voies du jeu autour de la tête."
            };
            println!("sortie par défaut : {mobiles} objets mobiles ; attendu : « {attendu} »");
            let references = |objet: Objet| {
                methode::<Compter>(objet, 1)(objet);
                methode::<Compter>(objet, 2)(objet)
            };
            let avant = references(appareil);

            let mut bilan = Vec::new();
            let mut faire = |nom: &str, suite: &[u8], du_jeu: bool| {
                println!("\n== {nom} (100 blocs par réglage)");
                bilan.push((
                    nom.to_owned(),
                    partie(appareil, niveau, suite, 100, du_jeu, attendu),
                ));
                if let Some(minute) = PUPITRE.minute() {
                    println!("    {minute}");
                }
            };
            faire("Témoin : sans nous", &[ORIGINAL], false);
            faire("Enceintes", &[ENCEINTES], false);
            faire("Casque, 1er passage", &[CASQUE], false);
            faire("Casque, 2e passage", &[CASQUE], false);
            faire(
                "Enceintes, Casque, Origine, Enceintes",
                &[ENCEINTES, CASQUE, ORIGINAL, ENCEINTES],
                false,
            );
            println!(
                "\nréférences sur l'appareil de Windows : {avant} avant, {} après",
                references(appareil)
            );
            assert_eq!(references(appareil), avant, "un objet à nous est resté");
            faire(
                "Origine, Casque, Enceintes, Casque, fermé et rouvert sur un autre fil, comme le jeu",
                &[ORIGINAL, CASQUE, ENCEINTES, CASQUE],
                true,
            );

            // La même chose avec un témoin entre nous et Windows : ses réponses à nous, et ce que nous lui donnons.
            let (compte, temoin) = (Windows::default(), Temoin::default());
            let espion = {
                methode::<Compter>(appareil, 1)(appareil);
                let corps = TemoinAppareil(Compte::neuf(&compte), Arc::clone(&temoin));
                neuf(appareil, corps)
            };
            let nom = "Casque, Enceintes, Casque, Origine, avec un témoin";
            println!("\n== {nom}");
            let suite = [CASQUE, ENCEINTES, CASQUE, ORIGINAL];
            let bon = partie(espion, niveau, &suite, 100, false, attendu);
            if let Some(minute) = PUPITRE.minute() {
                println!("    {minute}");
            }
            relacher(espion);
            {
                let registre = temoin.lock().unwrap();
                registre.cahier.dire("réponses de Windows à nous");
                println!(
                    "    tampons rendus à Windows : {}, échantillons différents de zéro : {} ; objets encore vivants : {}",
                    registre.tampons,
                    registre.pas_nuls,
                    compte.lock().unwrap().vivants
                );
                assert_eq!(registre.pas_nuls, 0);
                assert_eq!(compte.lock().unwrap().vivants, 0);
            }
            bilan.push((nom.into(), bon));

            relacher(niveau);
            relacher(appareil);
            relacher(enumerateur);
            CoUninitialize();
            println!("\nBILAN");
            for (nom, bon) in &bilan {
                println!("  {} {nom}", if *bon { "OUI" } else { "NON" });
            }
            assert!(bilan.iter().all(|b| b.1));
        }
    }
}
