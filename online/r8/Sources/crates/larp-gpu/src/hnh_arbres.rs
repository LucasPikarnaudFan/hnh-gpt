//! HNH, 30 déc. 2026 : les arbres qui changent de forme devant le joueur.
//!
//! **Pourquoi.** De loin, un arbre est une image plate. Le vrai modèle se montre par-dessus à partir d'une distance fixe
//! D : celle de son espèce, fois l'échelle des distances, fois le facteur de « qualité des arbres » (1, 1,5 ou 2). Il est
//! entier une largeur de fondu plus près, et cette largeur est la même pour tous : 5 m, que rend une fonction du jeu
//! ([`FONDU`]) à ses deux seuls appelants, ceux qui font les lots d'arbres. À 100 km/h, 5 m passent en 0,18 s, soit sept
//! images à 37 par seconde : c'est ce qui « surgit ».
//!
//! **`LARP_HNH_ARBRES_FONDU=<mètres>`**, de 6 à 25 (« 20 », « 20 m ») : cette largeur. Les dix octets de la fonction sont
//! comparés, puis changés avant que le jeu tourne ; rien d'autre n'est touché. À l'image, le vrai modèle commence à se
//! montrer à la même distance et finit plus près du joueur : seuls les arbres de cette bande changent. Le jeu garde
//! l'image plate derrière lui jusqu'à 25 m, fois l'échelle et le facteur, avant D : au-delà de cette largeur, un arbre à
//! moitié montré n'aurait plus rien derrière lui. Absent : les octets du jeu restent, et ses 5 m.
//!
//! **`LARP_HNH_ARBRES_COMPTE=1`** : une ligne par minute, « arbres (HNH ». Elle compte les lots d'arbres (un lot : les
//! arbres d'une espèce sur un carré de terrain) dont le bord passe la distance où le vrai modèle remplace l'image plate, à
//! quelle distance du joueur, et si le vrai modèle était là. Quatre fois par seconde, un fil à nous recopie les tables du
//! jeu par le noyau : une adresse rendue entre-temps donne un refus, jamais un arrêt. Rien n'est écrit chez le jeu.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Le programme du jeu que ces adresses décrivent, et lui seul.
const PROGRAMME: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// La fonction qui rend la largeur du fondu : `vmovss xmm0, [5.0]`, `ret`, puis un octet de bourre.
const FONDU: usize = 0x55B_0330;
const ORIGINE: [u8; 10] = [0xC5, 0xFA, 0x10, 0x05, 0x8C, 0x9F, 0xBA, 0x00, 0xC3, 0xCC];
/// Ce qu'elle rend d'origine, en mètres.
const METRES: f32 = 5.0;
const LARGEURS: std::ops::RangeInclusive<f32> = 6.0..=25.0;

/// Où le jeu tient la caméra, l'échelle des distances et le facteur des arbres de l'image.
const CAMERA: usize = 0x8D7_A9E0;
const ECHELLE: usize = 0xA15_E100;
const FACTEUR: usize = 0x767_6738;
/// Les neuf colonnes des lots qui ont une image plate, seize octets de tête chacune : places, nombre, adresse.
const TABLE: usize = 0x767_6670;
const TETES: usize = 9;
/// Celles qu'on lit : le centre, le rayon, la distance du vrai modèle, le nom du lot.
const COLONNES: [usize; 6] = [0, 1, 2, 3, 5, 8];
/// La réserve des lots, que les noms désignent.
const RESERVE: usize = 0xA9E_C948;

/// Un tour toutes les 250 ms : 7 m à 100 km/h.
const TOUR: Duration = Duration::from_millis(250);
const MINUTE: Duration = Duration::from_secs(60);
/// « Devant lui », en mètres.
const PRES: f32 = 60.0;
/// Un lot encore plat est suivi quand il lui reste moins que ça à faire.
const BIENTOT: f32 = 150.0;
/// Plus que ça en un tour : la caméra a sauté, rien n'a surgi.
const SAUT: f32 = 100.0;
const LOTS_AU_PLUS: usize = 1 << 16;

type Lecture<'a> = dyn Fn(usize, &mut [u8]) -> bool + 'a;

/// Ce que l'interrupteur demande, en mètres ; `None` : le jeu d'origine.
fn largeur(texte: Option<&str>) -> Option<f32> {
    let x: f32 = texte?.trim().trim_end_matches('m').trim_end().replace(',', ".").parse().ok()?;
    (x.is_finite() && x >= *LARGEURS.start()).then(|| x.min(*LARGEURS.end()))
}

/// `mov eax, <mètres>`, `vmovd xmm0, eax`, `ret`.
fn octets(metres: f32) -> [u8; 10] {
    let [a, b, c, d] = metres.to_le_bytes();
    [0xB8, a, b, c, d, 0xC5, 0xF9, 0x6E, 0xC0, 0xC3]
}

/// Pose la largeur demandée ; rend celle qui sert.
fn elargir(
    programme: &str,
    base: usize,
    demande: Option<&str>,
    ecrire: impl FnOnce(usize, &[u8], &[u8]) -> Result<(), String>,
) -> f32 {
    let Some(metres) = largeur(demande) else { return METRES };
    if programme != PROGRAMME {
        tracing::warn!("arbres (HNH) : pas d'adresse pour ce programme ; le fondu du jeu, {METRES} m");
        return METRES;
    }
    match ecrire(base + FONDU, &ORIGINE, &octets(metres)) {
        Ok(()) => {
            tracing::info!("arbres (HNH, LARP_HNH_ARBRES_FONDU) : de l'image plate au vrai modèle en {metres} m au lieu de {METRES}");
            metres
        }
        Err(e) => {
            tracing::warn!("arbres (HNH) : {e} ; le fondu du jeu, {METRES} m");
            METRES
        }
    }
}

/// À appeler à l'installation, l'image du jeu posée à `base`, avant qu'il tourne. `ecrire(adresse, avant, après)` change
/// des octets de code si ce sont bien ceux d'avant.
pub fn poser(programme: &str, base: usize, ecrire: impl FnOnce(usize, &[u8], &[u8]) -> Result<(), String>) {
    let lu = |nom: &str| std::env::var(nom).ok();
    let metres = elargir(programme, base, lu("LARP_HNH_ARBRES_FONDU").as_deref(), ecrire);
    if programme != PROGRAMME || lu("LARP_HNH_ARBRES_COMPTE").is_none_or(|v| v.trim() != "1") {
        return;
    }
    let fil = std::thread::Builder::new().name("hnh-arbres".into()).spawn(move || {
        let depart = Instant::now();
        let mut suivi = Suivi::default();
        loop {
            std::thread::sleep(TOUR);
            suivi.tour(base, &lire, depart.elapsed());
            if let Some(ligne) = suivi.ligne(depart.elapsed(), metres) {
                tracing::info!("{ligne}");
            }
        }
    });
    if let Err(e) = fil {
        tracing::warn!("arbres (HNH) : pas de fil pour compter ({e})");
    }
}

fn lire(adresse: usize, dans: &mut [u8]) -> bool {
    let mut lus = 0;
    // SAFETY: le noyau copie ou refuse, sans jamais fauter ; la destination est à nous.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), adresse as *const _, dans.as_mut_ptr().cast(), dans.len(), &mut lus)
    };
    ok != 0 && lus == dans.len()
}

fn colonne(lire: &Lecture, adresse: usize, n: usize) -> Option<Vec<u32>> {
    let mut o = vec![0; 4 * n];
    lire(adresse, &mut o).then(|| o.chunks_exact(4).map(|m| u32::from_le_bytes([m[0], m[1], m[2], m[3]])).collect())
}

fn mots<const N: usize>(lire: &Lecture, adresse: usize) -> Option<[u32; N]> {
    colonne(lire, adresse, N)?.try_into().ok()
}

fn adresse(lire: &Lecture, ou: usize) -> Option<usize> {
    mots::<2>(lire, ou).map(|[bas, haut]| bas as usize | (haut as usize) << 32)
}

/// Ce que le jeu avait dans ses tables à un tour.
struct Vue {
    camera: [f32; 3],
    echelle: f32,
    facteur: f32,
    /// Dans l'ordre de [`COLONNES`].
    colonnes: Vec<Vec<u32>>,
    /// La réserve : où sont les lots, leur pas, leurs états, le masque d'un lot vivant.
    lots: usize,
    pas: usize,
    etats: usize,
    masque: u32,
}

impl Vue {
    /// `None` : une table change en ce moment, ou le monde n'est pas là.
    fn prendre(base: usize, lire: &Lecture) -> Option<Self> {
        let camera = mots::<3>(lire, base + CAMERA)?.map(f32::from_bits);
        let [echelle] = mots::<1>(lire, base + ECHELLE)?.map(f32::from_bits);
        let [facteur] = mots::<1>(lire, base + FACTEUR)?.map(f32::from_bits);
        if !camera.iter().all(|x| x.abs() < 1e6) || !(0.05..20.0).contains(&(echelle * facteur)) {
            return None;
        }
        let tetes = mots::<{ 4 * TETES }>(lire, base + TABLE)?;
        let n = tetes[1] as usize;
        if n > LOTS_AU_PLUS || COLONNES.iter().any(|c| tetes[4 * c + 1] as usize != n) {
            return None;
        }
        let colonnes: Option<Vec<_>> = COLONNES
            .iter()
            .map(|c| colonne(lire, tetes[4 * c + 2] as usize | (tetes[4 * c + 3] as usize) << 32, n))
            .collect();
        let reserve = adresse(lire, base + RESERVE).filter(|r| *r != 0)?;
        let lots = adresse(lire, reserve).filter(|l| *l != 0)?;
        let [pas] = mots::<1>(lire, reserve + 8)?;
        let etats = adresse(lire, reserve + 0x28)?;
        let [masque] = mots::<1>(lire, reserve + 0x30)?;
        Some(Self { camera, echelle, facteur, colonnes: colonnes?, lots, pas: pas as usize, etats, masque })
    }

    /// Le vrai modèle de ce lot est-il là ? `None` : ce lot n'existe plus.
    fn modele(&self, nom: u32, lire: &Lecture) -> Option<bool> {
        let rang = (nom & 0x1_FFFF) as usize;
        let [etat] = mots::<1>(lire, self.etats + 4 * rang)?;
        if nom == 0x1_FFFF || !etat & self.masque != 0 || etat & 0x7FE_0000 != nom & 0xFFFE_0000 {
            return None;
        }
        match adresse(lire, self.lots + rang * self.pas + 0x28)? {
            0 => Some(false),
            dessin => adresse(lire, dessin + 8).map(|modele| modele != 0),
        }
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

/// Ce qui s'est passé depuis la dernière ligne.
#[derive(Default)]
struct Minute {
    metres: f32,
    /// La distance de chaque passage de l'image plate au vrai modèle.
    passages: Vec<f32>,
    sans_modele: u32,
    arrives: u32,
    arrives_pres: u32,
    plus_long: Duration,
    lots: usize,
    echelle: f32,
    facteur: f32,
    illisibles: u32,
}

#[derive(Default)]
struct Suivi {
    camera: Option<[f32; 3]>,
    /// Les lots encore plats au tour d'avant, et près de changer.
    plats: HashSet<u32>,
    /// Ceux qui ont passé leur distance sans leur modèle, et quand.
    attendus: HashMap<u32, Duration>,
    minute: Minute,
    derniere: Duration,
}

impl Suivi {
    fn tour(&mut self, base: usize, lire: &Lecture, maintenant: Duration) {
        let m = &mut self.minute;
        let Some(vue) = Vue::prendre(base, lire) else {
            m.illisibles += 1;
            return;
        };
        let fait = self.camera.map_or(0.0, |avant| distance(avant, vue.camera));
        self.camera = Some(vue.camera);
        if fait > SAUT {
            self.plats.clear();
            self.attendus.clear();
        } else {
            m.metres += fait;
        }
        (m.lots, m.echelle, m.facteur) = (vue.colonnes[0].len(), vue.echelle, vue.facteur);
        let (mut plats, mut encore) = (HashSet::new(), HashMap::new());
        for i in 0..m.lots {
            let [x, y, z, rayon, pres] = std::array::from_fn(|c| f32::from_bits(vue.colonnes[c][i]));
            let nom = vue.colonnes[5][i];
            let passage = pres * vue.echelle * vue.facteur;
            let bord = (distance([x, y, z], vue.camera) - rayon).max(0.0);
            if !(passage > 0.0 && bord < passage + BIENTOT) {
                continue;
            }
            if bord >= passage {
                plats.insert(nom);
            } else if self.plats.contains(&nom) {
                m.passages.push(passage);
                if vue.modele(nom, lire) == Some(false) {
                    m.sans_modele += 1;
                    encore.insert(nom, maintenant);
                }
            } else if let Some(&depuis) = self.attendus.get(&nom) {
                match vue.modele(nom, lire) {
                    Some(false) => {
                        encore.insert(nom, depuis);
                    }
                    Some(true) => {
                        m.arrives += 1;
                        m.arrives_pres += u32::from(bord < PRES);
                        m.plus_long = m.plus_long.max(maintenant.saturating_sub(depuis));
                    }
                    None => {}
                }
            }
        }
        (self.plats, self.attendus) = (plats, encore);
    }

    fn ligne(&mut self, maintenant: Duration, fondu: f32) -> Option<String> {
        if maintenant.saturating_sub(self.derniere) < MINUTE {
            return None;
        }
        self.derniere = maintenant;
        let Minute { metres, mut passages, sans_modele, arrives, arrives_pres, plus_long, lots, echelle, facteur, illisibles } =
            std::mem::take(&mut self.minute);
        passages.sort_by(f32::total_cmp);
        let n = passages.len();
        let [premier, milieu] = [0, n / 2].map(|k| passages.get(k).copied().unwrap_or(0.0));
        let regle = passages.iter().filter(|d| **d < PRES).count();
        Some(format!(
            "arbres (HNH, LARP_HNH_ARBRES_COMPTE) : {metres:.0} m parcourus ; {n} lots passés du plat au vrai, le milieu à \
             {milieu:.0} m, le plus près à {premier:.0} m, {regle} à moins de {PRES:.0} m (règle du jeu) ; {sans_modele} sans \
             leur modèle à ce moment, {arrives} arrivés après, dont {arrives_pres} à moins de {PRES:.0} m (modèle en retard), \
             {:.2} s au plus ; {lots} lots en tout, échelle x{echelle:.2}, facteur x{facteur:.2}, fondu {fondu} m ; \
             {illisibles} tours illisibles",
            plus_long.as_secs_f32()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BASE: usize = 0x1_4000_0000;
    const POOL: usize = 0x2_0000_0000;
    const LOTS: usize = 0x3_0000_0000;
    const PAS: usize = 0x120;
    const VIVANT: u32 = 0x8000_0000;

    /// Une mémoire de jeu, octet par octet : ce qui n'y est pas se refuse.
    #[derive(Default)]
    struct Faux(BTreeMap<usize, u8>);

    impl Faux {
        fn mets(&mut self, adresse: usize, mots: &[u32]) {
            for (k, o) in mots.iter().flat_map(|m| m.to_le_bytes()).enumerate() {
                self.0.insert(adresse + k, o);
            }
        }

        fn mets_adresse(&mut self, adresse: usize, vers: usize) {
            self.mets(adresse, &[vers as u32, (vers >> 32) as u32]);
        }

        /// La caméra en `x` ; chaque lot sur la même route : où il est, son rayon, sa distance, son modèle là ou non.
        fn monde(x: f32, lots: &[(f32, f32, f32, bool)]) -> Self {
            let mut f = Self::default();
            f.mets(BASE + CAMERA, &[x, 0.0, 0.0].map(f32::to_bits));
            f.mets(BASE + ECHELLE, &[1.0f32.to_bits()]);
            f.mets(BASE + FACTEUR, &[1.5f32.to_bits()]);
            for c in 0..TETES {
                let ici = POOL + 0x1_0000 * (c + 1);
                f.mets(BASE + TABLE + 16 * c, &[64, lots.len() as u32, ici as u32, (ici >> 32) as u32]);
                for (i, l) in lots.iter().enumerate() {
                    let mot = match c {
                        0 => l.0.to_bits(),
                        3 => l.1.to_bits(),
                        5 => l.2.to_bits(),
                        8 => i as u32 | 0x2_0000,
                        _ => 0,
                    };
                    f.mets(ici + 4 * i, &[mot]);
                }
            }
            f.mets_adresse(BASE + RESERVE, POOL);
            f.mets_adresse(POOL, LOTS);
            f.mets(POOL + 8, &[PAS as u32]);
            f.mets_adresse(POOL + 0x28, POOL + 0x100);
            f.mets(POOL + 0x30, &[VIVANT]);
            for (i, l) in lots.iter().enumerate() {
                f.mets(POOL + 0x100 + 4 * i, &[VIVANT | 0x2_0000]);
                f.mets_adresse(LOTS + PAS * i + 0x28, if l.3 { LOTS + 0x10_0000 } else { 0 });
            }
            f.mets_adresse(LOTS + 0x10_0008, 0x4_0000_0000);
            f
        }
    }

    fn tour(s: &mut Suivi, k: u32, monde: &Faux) {
        let lire = |adresse: usize, dans: &mut [u8]| {
            dans.iter_mut().enumerate().all(|(k, o)| monde.0.get(&(adresse + k)).map(|v| *o = *v).is_some())
        };
        s.tour(BASE, &lire, TOUR * k);
    }

    #[test]
    fn eteint_le_jeu_garde_ses_octets() {
        for t in [None, Some(""), Some("0"), Some("5"), Some("5.9 m"), Some("non"), Some("NaN"), Some("inf"), Some("-20")] {
            assert_eq!(largeur(t), None, "{t:?}");
            assert_eq!(elargir(PROGRAMME, BASE, t, |_, _, _| panic!("rien à écrire")), METRES);
        }
        assert_eq!(elargir("00", BASE, Some("20"), |_, _, _| panic!("un autre programme")), METRES);
        assert_eq!(elargir(PROGRAMME, BASE, Some("20"), |_, _, _| Err("autres octets".into())), METRES);
    }

    #[test]
    fn allume_dix_octets_changent_et_eux_seuls() {
        for (t, m) in [("20", 20.0), (" 20 m", 20.0), ("12,5", 12.5), ("6", 6.0), ("25", 25.0)] {
            let mut vu = None;
            let sert = elargir(PROGRAMME, BASE, Some(t), |ou, avant, apres| {
                vu = Some((ou, avant.to_vec(), apres.to_vec()));
                Ok(())
            });
            assert_eq!(sert, m, "{t}");
            assert_eq!(vu, Some((BASE + 0x55B_0330, ORIGINE.to_vec(), octets(m).to_vec())), "{t}");
        }
    }

    #[test]
    fn la_fonction_posee_rend_la_largeur() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        for m in [6.0f32, 12.5, 20.0, 60.0] {
            // SAFETY: une page à nous, assez grande, qui garde nos dix octets : une fonction sans argument qui rend un nombre.
            let rendu = unsafe {
                let page = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
                assert!(!page.is_null());
                page.cast::<[u8; 10]>().write(octets(m));
                std::mem::transmute::<*mut std::ffi::c_void, extern "win64" fn() -> f32>(page)()
            };
            assert_eq!(rendu, m);
        }
    }

    #[test]
    fn un_lot_passe_une_fois_a_sa_distance() {
        let mut s = Suivi::default();
        // Bords à 290 m ; vrais modèles à 150 m et à 45 m.
        for k in 0..30u32 {
            tour(&mut s, k, &Faux::monde(k as f32 * 10.0, &[(300.0, 10.0, 100.0, true), (300.0, 10.0, 30.0, true)]));
        }
        assert_eq!(s.minute.passages, [150.0, 45.0]);
        assert_eq!((s.minute.sans_modele, s.minute.arrives, s.minute.illisibles), (0, 0, 0));
        assert_eq!(s.minute.metres, 290.0);
        assert_eq!(s.ligne(MINUTE / 2, METRES), None);
        let ligne = s.ligne(MINUTE, METRES).unwrap();
        for morceau in ["290 m parcourus ; 2 lots passés", "le plus près à 45 m, 1 à moins de 60 m (règle du jeu)", "x1.50, fondu 5 m"] {
            assert!(ligne.contains(morceau), "{ligne}");
        }
        assert!(s.minute.passages.is_empty(), "la minute d'après repart de zéro");
    }

    #[test]
    fn un_modele_en_retard_se_compte_avec_son_temps() {
        let mut s = Suivi::default();
        for k in 0..30u32 {
            // Passage à 45 m du bord au tour 25 ; le modèle n'est là qu'au tour 28.
            tour(&mut s, k, &Faux::monde(k as f32 * 10.0, &[(300.0, 10.0, 30.0, k >= 28)]));
        }
        let m = &s.minute;
        assert_eq!((m.passages.len(), m.sans_modele, m.arrives, m.arrives_pres), (1, 1, 1, 1));
        assert_eq!(m.plus_long, TOUR * 3);
        assert!(s.attendus.is_empty());
    }

    #[test]
    fn rien_ne_surgit_au_demarrage_ni_apres_un_saut() {
        let mut s = Suivi::default();
        let lots = [(300.0, 10.0, 30.0, false)];
        tour(&mut s, 0, &Faux::monde(280.0, &lots));
        tour(&mut s, 1, &Faux::monde(100.0, &lots));
        tour(&mut s, 2, &Faux::monde(280.0, &lots));
        assert!(s.minute.passages.is_empty());
        assert_eq!((s.minute.sans_modele, s.minute.metres), (0, 0.0));
    }

    #[test]
    fn une_table_qui_change_est_laissee() {
        let mut s = Suivi::default();
        let lots = [(300.0, 10.0, 100.0, false)];
        let mut monde = Faux::monde(100.0, &lots);
        monde.mets(BASE + TABLE + 16 * 8 + 4, &[7]);
        tour(&mut s, 0, &monde);
        tour(&mut s, 1, &Faux::default());
        assert_eq!((s.minute.illisibles, s.camera), (2, None));
        // Un lot rendu par le jeu entre-temps n'est ni là, ni en retard.
        tour(&mut s, 2, &Faux::monde(100.0, &lots));
        let mut monde = Faux::monde(145.0, &lots);
        monde.mets(POOL + 0x100, &[VIVANT | 0x4_0000]);
        tour(&mut s, 3, &monde);
        assert_eq!((s.minute.passages.len(), s.minute.sans_modele), (1, 0));
    }
}
