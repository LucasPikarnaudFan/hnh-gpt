//! Les textures floues ou vides, comptees pendant la partie (HNH),
//! `LARP_HNH_TEXTURES_SUIVI=1` ; coupe par defaut, rien ne change a l'image.
//!
//! Aucun journal ne disait combien de textures du decor etaient moins fines que
//! ce que l'objet le plus proche demande, ni combien de temps. Un fil au plus bas
//! rang relit dix fois par seconde les tables du jeu : ce que chaque objet
//! demande (une bande de distance ; la bande b demande b + 1 niveaux), et ce qui
//! est arrive. Une ligne du journal par minute.
//! - floue : des niveaux sont arrives, moins que demande ;
//! - vide : demandee, rien n'est arrive ;
//! - qui clignote : son niveau change de sens trois fois de suite, chaque fois en
//!   moins de deux secondes.
//!
//! Tout est copie par le noyau, jamais lu en place : une page absente rend une
//! erreur, pas une faute, et chaque indice est borne. Une duree est juste a un
//! releve pres (0,1 s).

use std::time::{Duration, Instant};

const CASES: usize = 1 << 15;
const CASE: usize = 16;
const MAITRES: usize = 1 << 16;
const MAITRE: usize = 16;
const DICTIONNAIRES: usize = 256;
const ENTREE: usize = 8;
const CLASSES: usize = 4096;
const CLASSE: usize = 56;
const PAS: Duration = Duration::from_millis(100);
const LIGNE_MS: u32 = 60_000;
const BATTEMENT_MS: u32 = 2_000;
const VIEILLE_MS: u32 = 5_000;

/// Ou sont les tables du jeu, adresses entieres.
#[derive(Clone, Copy, Debug)]
pub struct Adresses {
    /// Un pointeur vers les cases (+0 texture, +14 niveaux arrives, +15 a laisser).
    pub cases: usize,
    /// Les classes de tailles elles-memes.
    pub classes: usize,
    /// L'etat du mouvement (+0x10 la vitesse, en metres par seconde).
    pub mouvement: usize,
    /// `larp_game::mips::Demandes`.
    pub maitres: usize,
    pub dictionnaires: usize,
}

/// Lance le suivi si l'interrupteur le demande.
pub fn lancer(a: Adresses) {
    if std::env::var("LARP_HNH_TEXTURES_SUIVI").as_deref().map(str::trim) != Ok("1") {
        return;
    }
    let fil = std::thread::Builder::new().name("hnh-textures-suivi".into()).spawn(move || {
        crate::host::background_thread(true);
        suivre(&a);
    });
    match fil {
        Ok(_) => tracing::info!("textures suivies (HNH) : une ligne par minute, dix releves par seconde"),
        Err(e) => tracing::warn!("textures suivies (HNH) : pas de fil ({e})"),
    }
}

/// Copie `vers.len()` octets de notre memoire a `de` ; faux s'il en manque un.
fn lire(de: usize, vers: &mut [u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut lus = 0usize;
    // SAFETY: notre propre programme ; `vers` est a nous et a cette taille ; le
    // noyau refuse une page absente au lieu d'une faute.
    let ok = de != 0
        && unsafe { ReadProcessMemory(GetCurrentProcess(), de as *const _, vers.as_mut_ptr().cast(), vers.len(), &mut lus) } != 0;
    ok && lus == vers.len()
}

fn mot(t: &[u8], i: usize) -> u32 {
    t.get(i..i + 4).map_or(0, |o| u32::from_le_bytes(o.try_into().unwrap_or_default()))
}

fn long(t: &[u8], i: usize) -> u64 {
    u64::from(mot(t, i)) | u64::from(mot(t, i + 4)) << 32
}

/// Le dictionnaire, l'entree et la bande qu'une demande nomme ; `None` : elle ne
/// demande rien.
fn demande(d: u32) -> Option<(usize, usize, u8)> {
    let bande = (d >> 23 & 7) as u8;
    (d != 0 && bande < 4).then_some(((d >> 15 & 255) as usize, (d & 0x7FFF) as usize, bande))
}

/// Les tables du jeu, copiees.
#[derive(Default)]
struct Tables {
    maitres: Vec<u8>,
    cases: Vec<u8>,
    dictionnaires: Vec<Vec<u8>>,
    /// Les niveaux que chaque classe a en tout.
    niveaux: Vec<u8>,
}

impl Tables {
    /// Les entrees a copier de chaque dictionnaire : jusqu'a la derniere demandee.
    fn tailles(&self) -> [usize; DICTIONNAIRES] {
        let mut n = [0; DICTIONNAIRES];
        for (q, k, _) in self.maitres.chunks_exact(MAITRE).filter_map(|m| demande(mot(m, 4))) {
            n[q] = n[q].max(k + 1);
        }
        n
    }

    /// Une copie de l'instant ; faux : une table manque (le jeu charge).
    fn relire(&mut self, a: &Adresses, classes: bool) -> bool {
        let (mut bornes, mut cases, mut pointeurs) = ([0u8; 16], [0u8; 8], [0u8; 8 * DICTIONNAIRES]);
        if !lire(a.maitres, &mut bornes) || !lire(a.cases, &mut cases) || !lire(a.dictionnaires, &mut pointeurs) {
            return false;
        }
        let (debut, fin) = (long(&bornes, 0), long(&bornes, 8));
        let n = fin.saturating_sub(debut) as usize / MAITRE;
        if n == 0 || n > MAITRES {
            return false;
        }
        self.maitres.resize(MAITRE * n, 0);
        self.cases.resize(CASE * CASES, 0);
        if !lire(debut as usize, &mut self.maitres) || !lire(long(&cases, 0) as usize, &mut self.cases) {
            return false;
        }
        let tailles = self.tailles();
        self.dictionnaires.resize_with(DICTIONNAIRES, Vec::new);
        for (q, d) in self.dictionnaires.iter_mut().enumerate() {
            d.resize(ENTREE * tailles[q], 0);
            if !d.is_empty() && !lire(long(&pointeurs, 8 * q) as usize, d) {
                d.clear();
            }
        }
        if classes || self.niveaux.is_empty() {
            let mut t = vec![0u8; CLASSE * CLASSES];
            if !lire(a.classes, &mut t) {
                return false;
            }
            self.niveaux = t.chunks_exact(CLASSE).map(|c| (mot(c, 4) & 7) as u8 + u8::from(mot(c, 0) >= 0x1000_0000)).collect();
        }
        true
    }

    /// Les niveaux que l'objet le plus exigeant demande, par case ; 0 : aucun.
    fn voulus(&self, voulu: &mut Vec<u8>) {
        voulu.clear();
        voulu.resize(CASES, 0);
        for (q, k, bande) in self.maitres.chunks_exact(MAITRE).filter_map(|m| demande(mot(m, 4))) {
            let Some(e) = self.dictionnaires.get(q).and_then(|d| d.get(ENTREE * k..ENTREE * (k + 1))) else { continue };
            let (cle, case) = (mot(e, 0), (mot(e, 4) >> 16) as usize);
            // La case 0 n'est a personne.
            if cle == 0 || case == 0 || case >= CASES {
                continue;
            }
            let a = self.niveaux.get(cle as usize & (CLASSES - 1)).copied().unwrap_or(0);
            voulu[case] = voulu[case].max((bande + 1).min(a));
        }
    }
}

const VIDE: u8 = 1;
const FLOUE: u8 = 2;

#[derive(Clone, Copy, Default)]
struct Case {
    texture: u64,
    niveau: u8,
    /// 0, [`VIDE`] ou [`FLOUE`], et depuis quand.
    genre: u8,
    depuis: u32,
    /// Le dernier changement de niveau, et ceux d'affilee qui l'ont defait.
    sens: i8,
    change: u32,
    battements: u8,
}

/// Les textures d'un genre pendant une minute : a la fois, et leurs attentes
/// finies, en millisecondes.
#[derive(Default)]
struct Attente {
    somme: u64,
    pire: u32,
    pire_a: u32,
    finies: Vec<u32>,
}

impl Attente {
    fn tour(&mut self, n: u32, t: u32) {
        self.somme += u64::from(n);
        if n > self.pire {
            (self.pire, self.pire_a) = (n, t);
        }
    }

    fn texte(&mut self, releves: u32, t: u32) -> String {
        self.finies.sort_unstable();
        let f = &self.finies;
        let c = |p: usize| f.get((f.len() * p / 100).min(f.len().saturating_sub(1))).map_or(0.0, |&ms| f64::from(ms) / 1000.0);
        format!(
            "{:.1} a la fois ({} au pire, {} s avant cette ligne), attente {:.1} s en mediane, {:.1} a 95 %, {:.1} a 99 %, {:.1} au \
             plus, {} de plus d'une seconde sur {}",
            self.somme as f64 / f64::from(releves.max(1)),
            self.pire,
            t.saturating_sub(self.pire_a) / 1000,
            c(50),
            c(95),
            c(99),
            c(100),
            f.iter().filter(|&&ms| ms > 1000).count(),
            f.len()
        )
    }
}

#[derive(Default)]
struct Minute {
    releves: u32,
    cout: Duration,
    vides: Attente,
    floues: Attente,
    /// Floues a la fois : a l'arret ou a pied, en roulant, vite (la somme, les releves).
    vitesses: [(u64, u32); 3],
    battements: u32,
    clignotent: u32,
    /// Floues depuis plus de cinq secondes au dernier releve, et la plus vieille :
    /// son age, sa case, ses niveaux arrives et demandes.
    vieilles: u32,
    doyenne: (u32, usize, u8, u8),
}

struct Suivi {
    cases: Vec<Case>,
    minute: Minute,
}

impl Suivi {
    fn new() -> Self {
        Self { cases: vec![Case::default(); CASES], minute: Minute::default() }
    }

    /// Un releve a `t` millisecondes : ce que les objets demandent, la table des
    /// cases, la vitesse.
    fn tour(&mut self, t: u32, voulu: &[u8], cases: &[u8], vitesse: f32) {
        let m = &mut self.minute;
        let (mut vides, mut floues) = (0, 0);
        (m.vieilles, m.doyenne) = (0, (0, 0, 0, 0));
        for (s, ((c, &v), e)) in cases.chunks_exact(CASE).zip(voulu).zip(&mut self.cases).enumerate().skip(1) {
            let (texture, niveau, a_laisser) = (long(c, 0), c[14], c[15] != 0);
            if e.texture != texture {
                *e = Case { texture, niveau, ..Case::default() };
            } else if niveau != e.niveau {
                let sens = if niveau > e.niveau { 1 } else { -1 };
                let defait = sens == -e.sens && t.saturating_sub(e.change) <= BATTEMENT_MS;
                e.battements = if defait { e.battements.saturating_add(1) } else { 0 };
                m.battements += u32::from(defait);
                m.clignotent += u32::from(defait && e.battements == 3);
                (e.niveau, e.sens, e.change) = (niveau, sens, t);
            }
            let genre = match niveau {
                _ if a_laisser || niveau >= v => 0,
                0 => VIDE,
                _ => FLOUE,
            };
            if genre != e.genre {
                match e.genre {
                    VIDE => m.vides.finies.push(t.saturating_sub(e.depuis)),
                    FLOUE => m.floues.finies.push(t.saturating_sub(e.depuis)),
                    _ => {}
                }
                (e.genre, e.depuis) = (genre, t);
            }
            vides += u32::from(genre == VIDE);
            if genre == FLOUE {
                floues += 1;
                let age = t.saturating_sub(e.depuis);
                m.vieilles += u32::from(age > VIEILLE_MS);
                if age > m.doyenne.0 {
                    m.doyenne = (age, s, niveau, v);
                }
            }
        }
        m.releves += 1;
        m.vides.tour(vides, t);
        m.floues.tour(floues, t);
        crate::hnh_artefacts::textures(vides, floues);
        let allure = &mut m.vitesses[if vitesse >= 28.0 { 2 } else { usize::from(vitesse >= 3.0) }];
        *allure = (allure.0 + u64::from(floues), allure.1 + 1);
    }

    /// La ligne de la minute, puis tout repart ; `None` : rien n'a ete releve.
    fn texte(&mut self, t: u32) -> Option<String> {
        let mut m = std::mem::take(&mut self.minute);
        if m.releves == 0 {
            return None;
        }
        let allure = |i: usize| match m.vitesses[i] {
            (_, 0) => "-".to_owned(),
            (somme, n) => format!("{:.1}", somme as f64 / f64::from(n)),
        };
        let allures = format!("{}, {}, {}", allure(0), allure(1), allure(2));
        let (age, case, arrives, demandes) = m.doyenne;
        Some(format!(
            "textures suivies (HNH) : floues {} ; vides {} ; floues a l'arret, en roulant, a plus de 100 km/h : {allures} ; \
             niveaux defaits en moins de 2 s {}, textures qui clignotent {} ; floues depuis plus de 5 s {} (la plus vieille {:.1} s, \
             case {case}, {arrives} niveaux sur {demandes}) ; {} releves de {} us",
            m.floues.texte(m.releves, t),
            m.vides.texte(m.releves, t),
            m.battements,
            m.clignotent,
            m.vieilles,
            f64::from(age) / 1000.0,
            m.releves,
            (m.cout / m.releves).as_micros()
        ))
    }
}

fn suivre(a: &Adresses) {
    let debut = Instant::now();
    let (mut tables, mut suivi, mut voulu) = (Tables::default(), Suivi::new(), Vec::new());
    let (mut ligne, mut classes, mut pause) = (0u32, true, PAS);
    loop {
        std::thread::sleep(pause);
        let (t, tour) = (debut.elapsed().as_millis() as u32, Instant::now());
        if tables.relire(a, classes) {
            classes = false;
            tables.voulus(&mut voulu);
            let mut v = [0u8; 4];
            let vitesse = if lire(a.mouvement + 0x10, &mut v) { f32::from_le_bytes(v) } else { 0.0 };
            suivi.tour(t, &voulu, &tables.cases, vitesse);
            suivi.minute.cout += tour.elapsed();
        }
        // Jamais plus d'un vingtieme d'un coeur.
        pause = PAS.max(tour.elapsed() * 20);
        if t.saturating_sub(ligne) >= LIGNE_MS {
            (ligne, classes) = (t, true);
            if let Some(texte) = suivi.texte(t) {
                tracing::info!("{texte}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(texture: u64, arrives: u8, a_laisser: u8) -> [u8; CASE] {
        let mut c = [0; CASE];
        c[..8].copy_from_slice(&texture.to_le_bytes());
        (c[14], c[15]) = (arrives, a_laisser);
        c
    }

    fn maitre(bande: u32, dictionnaire: u32, entree: u32) -> [u8; MAITRE] {
        let mut m = [0xEE; MAITRE];
        m[4..8].copy_from_slice(&(bande << 23 | dictionnaire << 15 | entree).to_le_bytes());
        m
    }

    fn entree(cle: u32, case: u16) -> [u8; ENTREE] {
        let mut e = [0xEE; ENTREE];
        e[..4].copy_from_slice(&cle.to_le_bytes());
        e[6..].copy_from_slice(&case.to_le_bytes());
        e
    }

    fn tables() -> Tables {
        let mut t = Tables {
            maitres: [maitre(1, 2, 0), maitre(3, 2, 0), maitre(0, 2, 1), maitre(4, 2, 1), maitre(2, 2, 2), maitre(3, 9, 5), maitre(3, 2, 3)]
                .concat(),
            cases: vec![0; CASE * CASES],
            dictionnaires: vec![Vec::new(); DICTIONNAIRES],
            niveaux: vec![0; CLASSES],
        };
        t.dictionnaires[2] = [entree(7, 10), entree(7, 11), entree(8, 12), entree(0, 13)].concat();
        (t.niveaux[7], t.niveaux[8]) = (4, 2);
        t
    }

    fn poser(t: &mut Tables, s: usize, c: [u8; CASE]) {
        t.cases[CASE * s..CASE * (s + 1)].copy_from_slice(&c);
    }

    #[test]
    fn l_objet_le_plus_exigeant_decide_dans_la_limite_de_la_texture() {
        let t = tables();
        let mut v = Vec::new();
        t.voulus(&mut v);
        assert_eq!(v[10..14], [4, 1, 2, 0]);
        assert_eq!(v.iter().filter(|&&x| x != 0).count(), 3);
        let n = t.tailles();
        assert_eq!((n[2], n[9], n.iter().sum::<usize>()), (4, 6, 10));
        assert_eq!(demande(0), None);
        assert_eq!(demande(4 << 23 | 5), None);
    }

    #[test]
    fn compte_les_floues_les_vides_et_leurs_attentes() {
        let (mut t, mut v, mut s) = (tables(), Vec::new(), Suivi::new());
        t.voulus(&mut v);
        poser(&mut t, 10, case(1, 2, 0));
        poser(&mut t, 11, case(2, 0, 0));
        poser(&mut t, 12, case(3, 1, 1)); // le jeu dit de la laisser
        s.tour(1000, &v, &t.cases, 0.0);
        s.tour(7000, &v, &t.cases, 0.0);
        assert_eq!((s.minute.floues.pire, s.minute.vides.pire, s.minute.vieilles), (1, 1, 1));
        assert_eq!(s.minute.doyenne, (6000, 10, 2, 4));
        poser(&mut t, 10, case(1, 4, 0));
        poser(&mut t, 11, case(2, 1, 0));
        s.tour(7100, &v, &t.cases, 40.0);
        assert_eq!((&s.minute.floues.finies[..], &s.minute.vides.finies[..]), (&[6100][..], &[6100][..]));
        assert_eq!(s.minute.vitesses, [(2, 2), (0, 0), (0, 1)]);
        let l = s.texte(9000).expect("une ligne");
        assert!(l.contains("floues 0.7 a la fois (1 au pire, 8 s avant cette ligne), attente 6.1 s en mediane"), "{l}");
        assert!(l.contains("1.0, -, 0.0 ;") && l.contains("floues depuis plus de 5 s 0"), "{l}");
        assert!(s.texte(9000).is_none());
    }

    /// Un niveau qui va et vient se compte ; une case qui change de texture, ou un
    /// niveau qui monte puis redescend longtemps apres, non.
    #[test]
    fn voit_ce_qui_clignote() {
        let (mut t, v, mut s) = (tables(), vec![0; CASES], Suivi::new());
        for (i, n) in [4u8, 3, 4, 3, 4].into_iter().enumerate() {
            poser(&mut t, 20, case(9, n, 0));
            poser(&mut t, 21, case(100 + i as u64, n, 0));
            poser(&mut t, 22, case(8, n, 0));
            s.tour(100 * i as u32, &v, &t.cases, 5.0);
        }
        assert_eq!((s.minute.battements, s.minute.clignotent), (6, 2));
        let mut s = Suivi::new();
        for (i, n) in [4u8, 3, 4, 3, 4].into_iter().enumerate() {
            poser(&mut t, 20, case(9, n, 0));
            s.tour(3000 * i as u32, &v, &t.cases, 5.0);
        }
        assert_eq!((s.minute.battements, s.minute.clignotent), (0, 0));
    }

    /// Les vraies copies : une table a nous, puis une adresse impossible.
    #[test]
    fn une_adresse_impossible_ne_compte_rien() {
        let mut deux = [0u8; 2];
        assert!(lire([7u8, 9].as_ptr() as usize, &mut deux));
        assert_eq!(deux, [7, 9]);
        assert!(!lire(0, &mut deux));
        assert!(!lire(0x10, &mut deux));
        let zeros = [0u64; DICTIONNAIRES];
        let ici = zeros.as_ptr() as usize;
        let mut t = Tables::default();
        assert!(!t.relire(&Adresses { cases: ici, classes: ici, mouvement: ici, maitres: ici, dictionnaires: ici }, true));
        assert!(!t.relire(&Adresses { cases: 0, classes: 0, mouvement: 0, maitres: 0, dictionnaires: 0 }, true));
    }
}
