//! The menus' mouse against made-up menus: the title's objects at their
//! offsets, in memory of the test's, and stand-ins for its routines.

use super::super::menumouse::{pad, window_message};
use super::super::{A, B, DOWN, UP};
use super::*;

/// The counts, the click and the managers are the process's: one at a time.
static SEUL: Mutex<()> = Mutex::new(());

struct Seul(#[allow(dead_code)] MutexGuard<'static, ()>);

fn seul() -> Seul {
    let seul = lock(&SEUL);
    A_MOI.set(true);
    Seul(seul)
}

impl Drop for Seul {
    fn drop(&mut self) {
        A_MOI.set(false);
    }
}

/// This thread runs the one test the click belongs to.
pub(super) fn a_moi() -> bool {
    A_MOI.get()
}

const BASE: u64 = 0x1_4000_0000;
/// Kept past a widget's own fields: its frame, and its focus node.
const CADRE: u64 = 0x200;
const NOEUD: u64 = 0x210;
const NOEUD_GENRE: u64 = 0x218;

thread_local! {
    static A_MOI: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The title's routines that selected something, in order.
    static DITS: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The title selects nothing it is told to.
    static SOURD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn dits() -> Vec<&'static str> {
    DITS.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

fn dire(quoi: &'static str) {
    DITS.with(|d| d.borrow_mut().push(quoi));
}

unsafe fn poser<T>(a: u64, v: T) {
    unsafe { (a as *mut T).write_unaligned(v) }
}

const G: [(u64, u64, u64, u64, u64); 2] =
    // children, how many, path, items, parent
    [(0x60, 0x68, 0x78, 0x1a8, 0x70), (0x58, 0x60, 0x70, 0x198, 0x68)];

unsafe extern "C" fn cadre(w: u64, r: *mut [f32; 4]) {
    unsafe { *r = ((w + CADRE) as *const [f32; 4]).read_unaligned() }
}

unsafe extern "C" fn choisissable(w: u64) -> u8 {
    unsafe { u8_a(w + 0x154) }
}

unsafe fn noeud_de(w: u64, genre: u64) -> u64 {
    unsafe { if u64_a(w + NOEUD_GENRE) == genre { u64_a(w + NOEUD) } else { 0 } }
}

unsafe fn contenu(w: u64, genre: usize) -> u8 {
    unsafe {
        let n = noeud_de(w, genre as u64);
        if n == 0 {
            return 0;
        }
        let g = G[genre];
        let nombre = u64::from(u16_a(n + g.1));
        if nombre == 0 {
            return u8::from(u32_a(n + g.3) != 0);
        }
        (0..nombre).any(|i| contenu(u64_a(u64_a(u64_a(u64_a(n + g.0) + i * 8) + 0x30) + 0x10), genre) != 0).into()
    }
}

unsafe extern "C" fn contenu0(w: u64) -> u8 {
    unsafe { contenu(w, 0) }
}

unsafe extern "C" fn contenu1(w: u64) -> u8 {
    unsafe { contenu(w, 1) }
}

unsafe extern "C" fn visiter(w: u64, f: *const Foncteur) {
    unsafe {
        let (nombre, enfants) = (u32_a(w + 0x16c), u64_a(w + 0x170));
        for i in 0..u64::from(nombre) {
            if ((*f).appeler)((*f).contexte, u64_a(enfants + i * 8)) == 1 {
                return;
            }
        }
    }
}

unsafe extern "C" fn place(l: u64, w: u64, a: *mut i32, b: *mut i32, c: *mut i32, d: *mut i32) {
    unsafe {
        let i = (0..u32_a(l + 0x16c)).position(|i| u64_a(u64_a(l + 0x170) + u64::from(i) * 8) == w).unwrap() as i32;
        (*a, *b, *c, *d) = (i, i, i + 100, i + 200);
    }
}

unsafe extern "C" fn resoudre(chemin: u64, longueur: u64, _vue: u64) -> u64 {
    unsafe { if longueur == 0 { 0 } else { u64_a(chemin) } }
}

unsafe fn enfant(n: u64, genre: usize) -> u64 {
    unsafe {
        let w = resoudre(u64_a(n + G[genre].2), u64_a(n + G[genre].2 + 8), 0);
        if w == 0 { 0 } else { noeud_de(w, genre as u64) }
    }
}

unsafe extern "C" fn enfant0(n: u64) -> u64 {
    unsafe { enfant(n, 0) }
}

unsafe extern "C" fn enfant1(n: u64) -> u64 {
    unsafe { enfant(n, 1) }
}

unsafe fn chemin(p: u64, w: u64) {
    unsafe {
        poser(p, p + 0x10);
        poser(p + 8, 1u64);
        poser(p + 0x10, w);
    }
}

unsafe extern "C" fn poser_chemin(p: u64, _vue: u64, w: u64, rang: i32, sous: i32) {
    dire("same list");
    if SOURD.get() {
        return;
    }
    unsafe {
        chemin(p, w);
        poser(p + 0xd8, rang);
        poser(p + 0xdc, sous);
    }
}

unsafe extern "C" fn id0_0(n: u64, v: i32) {
    unsafe { poser(n + 0x19c, v) }
}
unsafe extern "C" fn id1_0(n: u64, v: i32) {
    unsafe { poser(n + 0x1a0, v) }
}
unsafe extern "C" fn id0_1(n: u64, v: i32) {
    unsafe { poser(n + 0x190, v) }
}
unsafe extern "C" fn id1_1(n: u64, v: i32) {
    unsafe { poser(n + 0x194, v) }
}
unsafe extern "C" fn actif0(n: u64, v: u8) {
    unsafe { poser(n + 0x1b1, v) }
}
unsafe extern "C" fn actif1(n: u64, v: u8) {
    unsafe { poser(n + 0x19d, v) }
}

unsafe fn proche(n: u64, p: [f32; 2], genre: usize) -> u8 {
    dire("another list");
    if SOURD.get() {
        return 0;
    }
    unsafe {
        let l = u64_a(u64_a(n + 0x30) + 0x10);
        let mut mieux = (f32::MAX, 0);
        for i in 0..u64::from(u32_a(l + 0x16c)) {
            let w = u64_a(u64_a(l + 0x170) + i * 8);
            if choisissable(w) == 0 {
                continue;
            }
            let c = ((w + CADRE) as *const [f32; 4]).read_unaligned();
            let d = (c[0] + c[2] * 0.5 - p[0]).powi(2) + (c[1] + c[3] * 0.5 - p[1]).powi(2);
            if d < mieux.0 {
                mieux = (d, w);
            }
        }
        chemin(n + G[genre].2, mieux.1);
        // Then the focus from the root down.
        let mut n = n;
        while u64_a(n + G[genre].4) != 0 {
            let parent = u64_a(n + G[genre].4);
            chemin(parent + G[genre].2, u64_a(u64_a(n + 0x30) + 0x10));
            n = parent;
        }
        1
    }
}

unsafe extern "C" fn proche0(n: u64, p: *const [f32; 2]) -> u8 {
    unsafe { proche(n, *p, 0) }
}
unsafe extern "C" fn proche1(n: u64, p: *const [f32; 2]) -> u8 {
    unsafe { proche(n, *p, 1) }
}

fn faux_jeu() -> Jeu {
    let genre = |i: usize| Genre {
        enfants: G[i].0,
        nombre: G[i].1,
        chemin: G[i].2,
        contenu: G[i].3,
        a_du_contenu: [contenu0, contenu1][i],
        enfant_courant: [enfant0, enfant1][i],
        poser_id0: [id0_0, id0_1][i],
        poser_id1: [id1_0, id1_1][i],
        activer: [actif0, actif1][i],
        plus_proche: [proche0, proche1][i],
    };
    Jeu {
        base: BASE,
        genres: [genre(0), genre(1)],
        cadre,
        choisissable,
        visiter,
        place,
        resoudre,
        poser_chemin,
        copier: 0,
        defaire: 0,
    }
}

/// A view and what is in it.
struct Menu {
    blocs: Vec<Box<[u64]>>,
    vue: u64,
    genre: usize,
    gestionnaires: Vec<u64>,
}

impl Drop for Menu {
    fn drop(&mut self) {
        for g in &self.gestionnaires {
            mourir(*g);
        }
    }
}

impl Menu {
    fn neuf(genre: usize) -> Self {
        let mut m = Menu { blocs: Vec::new(), vue: 0, genre, gestionnaires: Vec::new() };
        m.vue = m.bloc(0x1400);
        let liste = m.bloc(8 * 8000);
        unsafe { poser(m.vue + 0x12e8, liste) };
        let dessus = m.vue + 0x18;
        m.widget_a(dessus, 0, 0x100, [0.0, 0.0, 1920.0, 1080.0]);
        m
    }

    fn bloc(&mut self, octets: usize) -> u64 {
        self.blocs.push(vec![0u64; octets / 8].into_boxed_slice());
        self.blocs.last().unwrap().as_ptr() as u64
    }

    fn widget_a(&mut self, w: u64, parent: u64, nom: u32, cadre: [f32; 4]) {
        unsafe {
            poser(w, BASE + 0x61a_1ac0);
            poser(w + 0x70, parent);
            poser(w + 0x134, nom);
            poser(w + 0x153, 1u8);
            poser(w + 0x155, 1u8);
            poser(w + CADRE, cadre);
            let n = u32_a(self.vue + 0x12e4);
            poser(u64_a(self.vue + 0x12e8) + u64::from(n) * 8, w);
            poser(self.vue + 0x12e4, n + 1);
            poser(w + 0x130, n);
            if parent != 0 {
                let n = u32_a(parent + 0x16c);
                if u64_a(parent + 0x170) == 0 {
                    let enfants = self.bloc(8 * 6000);
                    poser(parent + 0x170, enfants);
                }
                poser(u64_a(parent + 0x170) + u64::from(n) * 8, w);
                poser(parent + 0x16c, n + 1);
            }
        }
    }

    fn widget(&mut self, parent: u64, nom: u32, cadre: [f32; 4]) -> u64 {
        let w = self.bloc(0x300);
        self.widget_a(w, parent, nom, cadre);
        w
    }

    fn case(&mut self, liste: u64, nom: u32, cadre: [f32; 4]) -> u64 {
        let w = self.widget(liste, nom, cadre);
        unsafe {
            poser(w + 0x154, 1u8);
            let n = noeud_de(liste, self.genre as u64);
            poser(n + G[self.genre].3, u32_a(n + G[self.genre].3) + 1);
        }
        w
    }

    fn noeud(&mut self, w: u64, parent: u64) -> u64 {
        let (n, porte, saisie) = (self.bloc(0x200), self.bloc(0x20), self.bloc(0x28));
        let g = G[self.genre];
        unsafe {
            poser(porte + 0x10, w);
            poser(n + 0x30, porte);
            poser(saisie + 0x20, 1u8);
            poser(n + 0x48, saisie);
            poser(w + NOEUD, n);
            poser(w + NOEUD_GENRE, self.genre as u64);
            if parent != 0 {
                poser(n + g.4, parent);
                let i = u16_a(parent + g.1);
                if i == 0 {
                    let enfants = self.bloc(8 * 16);
                    poser(parent + g.0, enfants);
                }
                poser(u64_a(parent + g.0) + u64::from(i) * 8, n);
                poser(parent + g.1, i + 1);
            }
        }
        n
    }

    fn choisir(&self, noeud: u64, w: u64) {
        unsafe { chemin(noeud + G[self.genre].2, w) }
    }

    /// A layer manager on `w` whose top layer has the one screen `racine`.
    fn couches(&mut self, w: u64, racine: u64) -> u64 {
        let (g, liste, couche, enveloppes, enveloppe) =
            (self.bloc(0x70), self.bloc(0x20), self.bloc(0x40), self.bloc(0x10), self.bloc(0x10));
        unsafe {
            poser(g, BASE + COUCHES_TABLE as u64);
            poser(g + 0x10, w);
            poser(g + 0x5c, 2u32);
            poser(g + 0x60, liste);
            // Below it, a layer that must not be read.
            poser(liste, 0x10u64);
            poser(liste + 8, couche);
            poser(couche + 0x2c, 1u32);
            poser(couche + 0x30, enveloppes);
            poser(enveloppes, enveloppe);
            poser(enveloppe, racine);
            poser(enveloppe + 8, self.genre as u8);
        }
        naitre(g);
        self.gestionnaires.push(g);
        g
    }
}

/// The pause menu's like: a bar of tabs, a list with a row that cannot be
/// selected, one hidden, one scrolled out of the list, and a second panel.
struct Pause {
    m: Menu,
    racine: u64,
    onglets: [u64; 4],
    rangs: Vec<u64>,
    boutons: [u64; 2],
}

fn pause(genre: usize) -> Pause {
    let mut m = Menu::neuf(genre);
    let dessus = m.vue + 0x18;
    let page = m.widget(dessus, 0x200, [0.0, 0.0, 1920.0, 1080.0]);
    let racine = m.noeud(page, 0);
    let barre = m.widget(page, 0x300, [100.0, 40.0, 1200.0, 60.0]);
    let n_barre = m.noeud(barre, racine);
    let onglets = [0, 1, 2, 3].map(|i| m.case(barre, 0x310 + i, [100.0 + 300.0 * i as f32, 40.0, 290.0, 60.0]));
    let liste = m.widget(page, 0x400, [100.0, 200.0, 400.0, 300.0]);
    let n_liste = m.noeud(liste, racine);
    let rangs: Vec<u64> =
        (0..6).map(|i| m.case(liste, 0x410 + i, [100.0, 200.0 + 60.0 * i as f32, 400.0, 50.0])).collect();
    let panneau = m.widget(page, 0x500, [700.0, 200.0, 800.0, 500.0]);
    let n_panneau = m.noeud(panneau, racine);
    let boutons = [0, 1].map(|i| m.case(panneau, 0x510 + i, [720.0, 220.0 + 100.0 * i as f32, 300.0, 80.0]));
    unsafe {
        // Row 2 is a heading, row 3 is not shown; row 5 is below the list.
        poser(rangs[2] + 0x154, 0u8);
        poser(rangs[3] + 0x155, 0u8);
        poser(rangs[5] + CADRE, [100.0f32, 560.0, 400.0, 50.0]);
    }
    m.choisir(n_barre, onglets[0]);
    m.choisir(n_liste, rangs[0]);
    m.choisir(n_panneau, boutons[0]);
    m.choisir(racine, liste);
    m.couches(page, racine);
    // A manager being made is left alone 50 ms.
    std::thread::sleep(Duration::from_millis(60));
    Pause { m, racine, onglets, rangs, boutons }
}

/// A run of frames over one view.
struct Images<'a> {
    jeu: Jeu,
    i: Interface,
    p: &'a Pause,
    survol: u64,
    fleche: [f32; 2],
    modale: bool,
}

impl<'a> Images<'a> {
    fn neuves(p: &'a Pause) -> Self {
        for n in &COMPTES {
            n.store(0, Relaxed);
        }
        oublier();
        dits();
        SOURD.set(false);
        let (survol, fleche) = (7, [0.5, 0.95]);
        let mut s = Images { jeu: faux_jeu(), i: Interface::neuve(), p, survol, fleche, modale: false };
        // Past the menu's first turns: what comes next is newer.
        for _ in 0..4 {
            s.image();
        }
        s
    }

    fn autour(&self) -> Autour {
        Autour { survol: self.survol, fleche: self.fleche, modale: self.modale }
    }

    fn image(&mut self) {
        self.mettre_a_jour(self.p.m.vue);
    }

    fn mettre_a_jour(&mut self, vue: u64) {
        let autour = self.autour();
        vue_rencontree();
        unsafe { self.i.vue(&self.jeu, vue, &autour) }
    }

    /// A click at a point, held, and the two frames its answer takes: is A
    /// pressed?
    fn cliquer(&mut self, x: f32, y: f32) -> bool {
        self.survol += 1;
        self.fleche = [x / 1920.0, y / 1080.0];
        assert!(demander(self.fleche), "the title's views are met: they are asked");
        assert!(!bouton_a(true), "A pressed before the interface was asked");
        self.image();
        assert!(!bouton_a(true), "A pressed before every view was asked");
        self.image();
        bouton_a(true)
    }

    /// The title reads A, the button goes up, and the title acts on it.
    fn finir(&mut self) {
        lu(A);
        std::thread::sleep(Duration::from_millis(85));
        assert!(!bouton_a(false), "read, and its 80 ms over: A goes up");
        for _ in 0..=TOURS_TENUS {
            self.image();
        }
        dits();
    }

    /// Moves the arrow to a point of the 1920x1080 view, and a frame passes.
    fn aller(&mut self, x: f32, y: f32) -> u64 {
        self.survol += 1;
        self.fleche = [x / 1920.0, y / 1080.0];
        self.image();
        self.choisie()
    }

    fn choisie(&self) -> u64 {
        unsafe { self.jeu.courante(self.p.m.genre, self.p.racine, self.p.m.vue).1 }
    }
}

fn oublier() {
    lock(&DEMANDE).clic = Clic::Rien;
    CLIC_ATTENDU.store(0, Release);
    APPUYE.store(false, Relaxed);
    TENUE.store(LIBRE, Relaxed);
}

#[test]
fn the_arrow_selects_what_is_under_it_and_nothing_else() {
    let _seul = seul();
    for genre in 0..2 {
        let p = pause(genre);
        let mut s = Images::neuves(&p);
        // A menu opens under a still arrow: the keys' selection stays.
        assert_eq!((s.choisie(), dits()), (p.rangs[0], vec![]));

        // Another row of the list the focus is in: the d-pad's own writes.
        assert_eq!((s.aller(300.0, 280.0), dits()), (p.rangs[1], vec!["same list"]));
        let n = unsafe { s.jeu.courante(genre, p.racine, p.m.vue).0 };
        let (id0, id1) = [(0x19c, 0x1a0), (0x190, 0x194)][genre];
        assert_eq!(unsafe { (u32_a(n + id0), u32_a(n + id1)) }, (101, 201));
        // Moving within it asks the title nothing more.
        assert_eq!((s.aller(310.0, 285.0), dits()), (p.rangs[1], vec![]));

        // A button of the other panel, then back to the list.
        assert_eq!((s.aller(800.0, 340.0), dits()), (p.boutons[1], vec!["another list"]));
        assert_eq!((s.aller(300.0, 460.0), dits()), (p.rangs[4], vec!["another list"]));

        // A heading, a row not shown, one scrolled out of its list, the void.
        for (x, y) in [(300.0, 345.0), (300.0, 400.0), (300.0, 580.0), (1700.0, 900.0)] {
            assert_eq!((s.aller(x, y), dits()), (p.rangs[4], vec![]), "{x},{y}");
        }
        // The tab bar is left alone by an arrow that only passes.
        assert_eq!((s.aller(500.0, 70.0), dits()), (p.rangs[4], vec![]));
        s.i.fin_de_question();
        assert_eq!(
            [N::Choisies, N::DejaChoisies, N::Refusees, N::SansCase, N::HorsDuCadre, N::Onglets].map(compte),
            [3, 1, 0, 3, 1, 1]
        );

        // The keys move the selection: a mouse that shivers leaves it to them.
        p.m.choisir(n, p.rangs[0]);
        s.aller(300.0, 280.0);
        p.m.choisir(n, p.rangs[0]);
        dits();
        assert_eq!((s.aller(301.0, 280.5), dits()), (p.rangs[0], vec![]));
        assert_eq!((s.aller(304.0, 280.5), dits()), (p.rangs[1], vec!["same list"]));
    }
}

#[test]
fn a_click_presses_a_on_the_item_under_it_and_nowhere_else() {
    let _seul = seul();
    for genre in 0..2 {
        let p = pause(genre);
        let mut s = Images::neuves(&p);
        // On an item: selected first, then A.
        assert!(s.cliquer(800.0, 340.0));
        assert_eq!((s.choisie(), dits()), (p.boutons[1], vec!["another list"]));
        s.finir();

        // On nothing, on a row scrolled out of its list, on a heading.
        for (x, y) in [(1700.0, 900.0), (300.0, 580.0), (300.0, 345.0)] {
            assert!(!s.cliquer(x, y), "{x},{y}");
            assert_eq!(clic_attendu(), None);
            assert_eq!((s.choisie(), dits()), (p.boutons[1], vec![]));
        }

        // A tab: the first click goes to it, a second one presses A on it.
        assert!(!s.cliquer(800.0, 70.0));
        assert_eq!((s.choisie(), dits()), (p.onglets[2], vec!["another list"]));
        assert!(s.cliquer(800.0, 70.0));
        assert_eq!((s.choisie(), dits()), (p.onglets[2], vec![]));
        s.finir();
        assert_eq!(
            [N::Clics, N::Valides, N::ClicsOnglet, N::Vides, N::Fermes, N::SansChoix].map(compte),
            [6, 2, 1, 3, 0, 0]
        );
    }
}

/// Review S1: the item under the arrow is refused, "Delete" stays selected:
/// however many clicks, A is never pressed.
#[test]
fn an_item_the_title_refuses_is_never_pressed_for_another() {
    let _seul = seul();
    let p = pause(0);
    let mut s = Images::neuves(&p);
    SOURD.set(true);
    for n in 1..=8 {
        assert!(!s.cliquer(800.0, 340.0), "click {n}");
        assert_eq!((s.choisie(), compte(N::ClicsRefuses)), (p.rangs[0], n));
    }
    SOURD.set(false);
    assert!(s.cliquer(800.0, 340.0));
    oublier();
}

/// Review S2, once answered: the mouse goes on before the title has read A, and
/// the item A was pressed on stays the one selected.
#[test]
fn the_selection_stays_until_the_title_has_acted_on_a() {
    let _seul = seul();
    let p = pause(0);
    let mut s = Images::neuves(&p);
    assert!(s.cliquer(800.0, 340.0));
    dits();
    std::thread::sleep(Duration::from_millis(85));
    assert!(bouton_a(false), "not read yet: still down");
    assert_eq!((s.aller(300.0, 280.0), dits()), (p.boutons[1], vec![]));
    // A second click before that is not one more A.
    demander(s.fleche);
    assert_eq!((clic_attendu(), compte(N::Ignores)), (None, 1));
    lu(B);
    s.image();
    assert!(bouton_a(false));
    // Read: the title's own update acts on it first.
    lu(A | B);
    assert!(!bouton_a(false));
    for _ in 0..TOURS_TENUS {
        assert_eq!((s.aller(300.0, 280.0), dits()), (p.boutons[1], vec![]));
    }
    assert_eq!((s.aller(300.0, 280.0), dits()), (p.rangs[1], vec!["another list"]));
}

/// Review S3: "A: yes, B: no", a window of the title's without items. A click on
/// "no" is not a yes, nor one as the screen under it goes off. Elsewhere, and on
/// a menu where no item was ever known, A as without the switch: a click is
/// never worth less than there.
#[test]
fn a_click_where_no_item_is_known_is_as_before_but_under_a_window() {
    let _seul = seul();
    let p = pause(0);
    let saisie = unsafe { u64_a(p.racine + 0x48) + 0x20 };
    // Its items known, then gone; then a menu that never had one.
    for connu in [true, false] {
        let mut s = Images::neuves(&p);
        unsafe { p.rangs.iter().chain(&p.onglets).chain(&p.boutons).for_each(|w| poser(w + 0x154, 0u8)) };
        assert_eq!(s.i.pages.iter().any(|p| p.cases != 0), connu);
        assert!(s.cliquer(300.0, 280.0));
        s.finir();
        s.modale = true;
        assert_eq!(s.cliquer(300.0, 280.0), !connu);
        oublier();
        s.modale = false;
        unsafe { poser(saisie, 0u8) };
        assert_eq!(s.cliquer(300.0, 280.0), !connu);
        oublier();
        unsafe { poser(saisie, 1u8) };
        assert_eq!([N::Vides, N::Fermes, N::SansChoix].map(compte), if connu { [0, 2, 1] } else { [0, 0, 3] });
    }
}

/// The title's workers take the views in another order every frame, and a click
/// falls anywhere in one: every view is asked all the same, and the newest page
/// with an item there answers.
#[test]
fn a_click_is_answered_whatever_the_order_the_views_come_in() {
    let _seul = seul();
    let (p, q) = (pause(0), pause(0));
    let couches = q.m.gestionnaires[0] + 0x5c;
    unsafe { poser(couches, 0u32) };
    let mut s = Images::neuves(&p);
    // The newer page, in a view of its own, among views without any.
    unsafe { poser(couches, 2u32) };
    let vides = [0, 1, 2].map(|_| Menu::neuf(0));
    let mut vues: Vec<u64> = vides.iter().map(|m| m.vue).chain([p.m.vue, q.m.vue]).collect();
    for _ in 0..3 {
        vues.iter().for_each(|v| s.mettre_a_jour(*v));
    }
    let jeu = faux_jeu();
    let choisie = |p: &Pause| unsafe { jeu.courante(0, p.racine, p.m.vue).1 };
    let mut hasard = 0x9e37_79b9_u32;
    let mut tirer = move |n: usize| {
        hasard ^= hasard << 13;
        hasard ^= hasard >> 17;
        hasard ^= hasard << 5;
        hasard as usize % n
    };
    for clic in 0..200 {
        for page in [&p, &q] {
            page.m.choisir(page.racine, unsafe { u64_a(page.rangs[0] + 0x70) });
        }
        let quand = tirer(vues.len());
        let mut a = false;
        for image in 0..4 {
            for i in (1..vues.len()).rev() {
                vues.swap(i, tirer(i + 1));
            }
            for (i, vue) in vues.iter().enumerate() {
                if (image, i) == (0, quand) {
                    s.fleche = [800.0 / 1920.0, 340.0 / 1080.0];
                    assert!(demander(s.fleche));
                }
                s.mettre_a_jour(*vue);
                a = bouton_a(true);
            }
        }
        assert_eq!((a, choisie(&p), choisie(&q)), (true, p.rangs[0], q.boutons[1]), "click {clic}");
        oublier();
    }
    assert_eq!([N::Clics, N::Valides, N::Vides, N::SansChoix].map(compte), [200, 200, 0, 0]);
}

/// Review S4: a confirmation over a page still active, both with an item under
/// the arrow. The page's manager is asked first; the confirmation answers.
#[test]
fn the_newest_screen_with_an_item_there_answers() {
    let _seul = seul();
    // The confirmation's place in the table is before the page's, or after.
    for avant in [true, false] {
        if avant {
            naitre(0x1_0000);
        }
        let mut p = pause(0);
        mourir(0x1_0000);
        let boite = p.m.widget(p.m.vue + 0x18, 0x900, [50.0, 150.0, 600.0, 400.0]);
        let racine = p.m.noeud(boite, 0);
        let [oui, non] = [100.0, 320.0].map(|x| p.m.case(boite, 0x910, [x, 260.0, 200.0, 50.0]));
        p.m.choisir(racine, oui);
        let g = p.m.couches(boite, racine);
        unsafe { poser(g + 0x5c, 0u32) };
        // Long enough for the page to be older than a window by its margin.
        std::thread::sleep(Duration::from_millis(60 + MODALE_MS));
        let mut s = Images::neuves(&p);
        let la = |s: &Images| unsafe { s.jeu.courante(0, racine, p.m.vue).1 };
        unsafe { poser(g + 0x5c, 2u32) };
        s.image();
        // On "no", over the page's second row.
        assert!(s.cliquer(350.0, 280.0));
        assert_eq!((la(&s), s.choisie()), (non, p.rangs[0]));
        s.finir();
        // The title says it is a window: the page under it is out of reach,
        // by the arrow and by a click.
        s.modale = true;
        assert_eq!((s.aller(800.0, 340.0), dits()), (p.rangs[0], vec![]));
        assert!(!s.cliquer(800.0, 340.0));
        assert_eq!((s.choisie(), compte(N::Vides)), (p.rangs[0], 1));
        assert!(s.cliquer(150.0, 280.0));
        assert_eq!((la(&s), s.choisie()), (oui, p.rangs[0]));
        oublier();
    }
}

#[test]
fn lists_whose_input_is_off_and_frames_that_frame_nothing() {
    let _seul = seul();
    let p = pause(0);
    let mut s = Images::neuves(&p);
    let liste = unsafe { u64_a(p.rangs[0] + 0x70) };
    let n = unsafe { u64_a(liste + NOEUD) };
    // A list whose input is off is not selected in, and the log knows.
    unsafe { poser(u64_a(n + 0x48) + 0x20, 0u8) };
    assert_eq!((s.aller(300.0, 280.0), dits()), (p.rangs[0], vec![]));
    s.i.fin_de_question();
    assert_eq!([N::Muettes, N::Choisies].map(compte), [1, 0]);
    unsafe { poser(u64_a(n + 0x48) + 0x20, 1u8) };
    // Back on, it is selected in again.
    assert_eq!((s.aller(300.0, 460.0), dits()), (p.rangs[4], vec!["same list"]));
    // A list's frame that holds none of its items says nothing of them.
    unsafe { poser(liste + CADRE, [100.0f32, 200.0, 10.0, 5.0]) };
    assert_eq!((s.aller(300.0, 280.0), dits()), (p.rangs[1], vec!["same list"]));
}

#[test]
fn a_manager_unmade_or_of_another_view_is_not_read() {
    let _seul = seul();
    // Another among them cannot even be read.
    naitre(0x1_0000);
    let p = pause(0);
    let mut s = Images::neuves(&p);
    // Another view's update looks at nothing of this one.
    let autre = Menu::neuf(0);
    let autour = Autour { survol: 99, fleche: [300.0 / 1920.0, 280.0 / 1080.0], ..s.autour() };
    unsafe { s.i.vue(&s.jeu, autre.vue, &autour) };
    assert_eq!((s.choisie(), dits()), (p.rangs[0], vec![]));
    // Its layers gone, then the manager itself.
    let g = p.m.gestionnaires[0];
    unsafe { poser(g + 0x5c, 0u32) };
    assert_eq!((s.aller(300.0, 280.0), dits()), (p.rangs[0], vec![]));
    unsafe { poser(g + 0x5c, 2u32) };
    mourir(g);
    assert_eq!((s.aller(300.0, 460.0), dits()), (p.rangs[0], vec![]));
    assert!(VIVANTS.iter().all(|v| v.load(Relaxed) != g));

    // Its page goes to another view, and its own is no longer updated.
    let p = pause(0);
    let mut s = Images::neuves(&p);
    let page = unsafe { u64_a(u64_a(p.rangs[0] + 0x70) + 0x70) };
    unsafe { poser(page + 0x70, autre.vue + 0x18) };
    std::thread::sleep(Duration::from_millis(SOMMET_MS + 10));
    unsafe { s.i.vue(&s.jeu, autre.vue, &autour) };
    assert_eq!((s.choisie(), dits()), (p.rangs[1], vec!["same list"]));
    mourir(0x1_0000);
}

/// Review S2: the game stalls between the click and the interface's answer.
#[test]
fn a_click_waits_out_a_stall_and_is_dropped_after_a_second() {
    let mut d = Demande { clic: Clic::Rien, id: 0 };
    let t = Instant::now();
    let ms = |n: u64| t + Duration::from_millis(n);
    let ici = [0.1, 0.2];
    let suite = |a| (a, Issue::Suite);
    // A stall of 300 ms, of 999: no A until the answer, then on the item.
    let un = d.demander(ici, t).unwrap();
    for n in [0, 250, 300, 999] {
        assert_eq!(d.bouton_a(true, true, ms(n)), suite(false), "{n} ms");
    }
    assert!(d.repondre(un, true, ms(999)));
    assert_eq!(d.bouton_a(false, true, ms(1078)), suite(true));
    // Not read yet: down past its 80 ms, and another click is left alone.
    assert_eq!(d.bouton_a(false, true, ms(2900)), suite(true));
    assert_eq!(d.demander(ici, ms(2900)), None);
    d.lire();
    assert_eq!(d.bouton_a(true, true, ms(9000)), suite(true), "held as long as the button");
    assert_eq!(d.bouton_a(false, true, ms(9001)), suite(false));

    // No answer in a second: nothing, then or later.
    let deux = d.demander(ici, ms(10_000)).unwrap();
    assert!(!d.repondre(un, true, ms(10_001)), "another click's answer");
    assert_eq!(d.bouton_a(true, true, ms(11_000)), (false, Issue::Abandonne));
    assert!(!d.repondre(deux, true, ms(11_001)), "too late");
    assert_eq!(d.bouton_a(true, true, ms(11_300)), suite(false));

    // An A the title never reads is let go; a refused click never presses.
    let trois = d.demander(ici, ms(12_000)).unwrap();
    assert!(d.repondre(trois, true, ms(12_000)));
    assert_eq!(d.bouton_a(true, true, ms(13_999)), suite(true));
    assert_eq!(d.bouton_a(true, true, ms(14_000)), (false, Issue::NonLu));
    let quatre = d.demander(ici, ms(15_000)).unwrap();
    assert!(d.repondre(quatre, false, ms(15_010)));
    assert_eq!(d.bouton_a(true, true, ms(15_300)), suite(false));

    // The title's views stop being met while it waits: as before.
    d.demander(ici, ms(20_000)).unwrap();
    assert_eq!(d.bouton_a(true, true, ms(20_299)), suite(false));
    assert_eq!(d.bouton_a(true, false, ms(20_300)), (true, Issue::CommeAvant));
    assert_eq!(d.bouton_a(true, false, ms(20_900)), suite(true));
    assert_eq!(d.bouton_a(false, false, ms(20_901)), suite(false));
}

/// The net's edges: the views stop on a menu whose title goes on reading its
/// pad, and the whole game stalls.
#[test]
fn a_click_is_as_before_where_the_views_stopped_but_not_in_a_stall() {
    let _seul = seul();
    for n in &COMPTES {
        n.store(0, Relaxed);
    }
    oublier();
    let ici = [0.5, 0.5];
    let attendre = || std::thread::sleep(Duration::from_millis(FILET_MS + 10));
    // None since the menu opened: nothing to ask.
    VUE_MS.store(0, Release);
    assert!(!demander(ici));
    // Met: asked. Then none for 300 ms, and the title has read its pad.
    vue_rencontree();
    assert!(demander(ici));
    attendre();
    lu(0);
    lu(0);
    assert!(!bouton_a(true), "two reads: the game may be stalling");
    lu(0);
    assert!(bouton_a(true));
    assert_eq!((clic_attendu(), [N::Clics, N::SansReponse, N::Abandonnes].map(compte)), (None, [2, 2, 0]));
    // The next click does not even wait.
    assert!(!demander(ici));
    assert!(!bouton_a(true), "its A is the window's, as before");
    // A stall: the title reads nothing, the click waits, and the views answer.
    vue_rencontree();
    attendre();
    assert!(demander(ici));
    assert!(!bouton_a(true));
    let (id, _) = clic_attendu().unwrap();
    vue_rencontree();
    assert!(repondre(id, true));
    assert!(bouton_a(false));
    assert_eq!([N::Clics, N::SansReponse, N::Abandonnes].map(compte), [4, 3, 0]);
    oublier();
}

#[test]
fn the_arrow_is_asked_for_as_a_menu_opens_and_closes() {
    let mut f = Fleche { menus: false, depuis: None, postes: 0 };
    let t = Instant::now();
    let ms = |n: u64| t + Duration::from_millis(n);
    let posees = |f: &mut Fleche, menus, de: u64, a: u64| (de..a).filter(|n| f.due(menus, ms(*n)).is_some()).collect::<Vec<_>>();
    assert_eq!(posees(&mut f, false, 0, 50), []);
    assert_eq!(posees(&mut f, true, 50, 1000), [50, 170, 450]);
    assert_eq!(posees(&mut f, false, 1000, 2000), [1000, 1120, 1400]);
    // Closed again at once: only the last change counts.
    assert_eq!(posees(&mut f, true, 2000, 2050), [2000]);
    assert_eq!(posees(&mut f, false, 2050, 3000), [2050, 2170, 2450]);
    // The map from the pause menu, no world between: asked again.
    assert_eq!(posees(&mut f, true, 3000, 4000), [3000, 3120, 3400]);
    f.recommencer(ms(4000));
    assert_eq!(posees(&mut f, true, 4000, 5000), [4000, 4120, 4400]);
}

#[test]
fn a_survey_is_taken_a_few_widgets_a_frame_and_no_more_than_its_limit() {
    let _seul = seul();
    let p = {
        let mut p = pause(0);
        let page = unsafe { u64_a(p.rangs[0] + 0x70) };
        for i in 0..5000 {
            let w = p.m.widget(page, 0x1000 + i, [i as f32, 900.0, 5.0, 5.0]);
            unsafe { poser(w + 0x155, u8::from(i % 5 != 0)) };
        }
        p
    };
    let jeu = faux_jeu();
    let couche = unsafe { u64_a(u64_a(p.m.gestionnaires[0] + 0x60) + 8) };
    let mut r = Releve::neuf();
    unsafe { r.commencer(&jeu, p.m.vue, 0xabcd, couche, 1) };
    let mut avant = 0;
    let f = loop {
        // Another view's update does not move it on.
        assert!(unsafe { r.avancer(&jeu, 0x1_0000) }.is_none());
        match unsafe { r.avancer(&jeu, p.m.vue) } {
            Some(f) => break f,
            None => {
                let e = r.en_cours.as_ref().unwrap();
                assert!(e.fichier.rangs.len() - avant <= GARDES_PAR_IMAGE);
                avant = e.fichier.rangs.len();
            }
        }
    };
    assert_eq!((f.rangs.len(), f.coupe), (RANGS, true));
    assert!((13..20).contains(&f.images), "{} frames", f.images);
    assert!(r.en_cours.is_none());

    let texte = f.texte();
    assert_eq!(texte.lines().filter(|l| l.starts_with("W\t")).count(), RANGS);
    // The focus tree: the page, its three lists and what each has selected.
    let noeuds: Vec<&str> = texte.lines().filter(|l| l.starts_with("F\t")).collect();
    let i = |w: u64| unsafe { u32_a(w + 0x130) };
    let liste = unsafe { u64_a(p.rangs[0] + 0x70) };
    assert_eq!(noeuds.len(), 4, "{noeuds:?}");
    assert_eq!(noeuds[2], format!("F\t1\t0\t1\t{}\t0\t6\t{}", i(liste), i(p.rangs[0])));
    assert!(texte.contains(&format!("W\t{}\t{}\t0x61a1ac0\t00000410\t100.0\t200.0\t400.0\t50.0\t1\t", i(p.rangs[0]), i(liste))));

    // A menu closed on it: what there is goes, and it can be taken again.
    r.faits.push((0x100, 0xabcd));
    unsafe { r.commencer(&jeu, p.m.vue, 0xabcd, couche, 1) };
    unsafe { r.avancer(&jeu, p.m.vue) };
    r.interrompre();
    assert!(r.en_cours.is_none() && r.faits.is_empty());
    assert_eq!(r.commences, 2);
}

#[test]
fn the_line_at_a_menu_s_end_says_what_happened() {
    let _seul = seul();
    let p = pause(0);
    let mut s = Images::neuves(&p);
    s.aller(300.0, 280.0);
    s.aller(1700.0, 900.0);
    let faits = [(N::Mouvements, 120), (N::Clics, 3), (N::Droits, 1), (N::Crans, 4)];
    let vues = [(N::EnTravaux, 240), (N::Images, 238), (N::Manquees, 2)];
    for (n, v) in faits.into_iter().chain(vues) {
        COMPTES[n as usize].store(v, Relaxed);
    }
    let ecrans = s.i.fermer();
    FLECHE_VUE.store(1, Relaxed);
    let (ouverte, dite) = (Instant::now(), Instant::now());
    let session = Session { mode: 1, ouverte, raisons: vec!["user_pause", "pause_menu"], dite };
    let t = ligne_de_session(&session, "closed", Duration::from_millis(12_340), &ecrans);
    for bout in [
        "menu closed: user_pause+pause_menu, 12.3 s, arrow shown, 120 moves, 1 right clicks, 4 wheel notches",
        "1 items selected, 0 already so, 0 refused by the title, 1 times none",
        "3 clicks:",
        "1 pages [",
        ": 10 items, 1 selected, 0 refused, 0 clicked]",
        ", 1 in the views met, 1 with a screen",
        "views met: 0 by the title's one thread, 240 by its workers, 2 passed over",
    ] {
        assert!(t.contains(bout), "{bout:?} is not in {t:?}");
    }
    COMPTES[N::EnTravaux as usize].store(0, Relaxed);
    let t = ligne_de_session(&session, "closed", Duration::from_millis(12_340), &ecrans);
    assert!(t.contains("NO VIEW MET"), "{t}");
    let carte = Session { mode: 2, raisons: vec!["map"], ..session };
    let t = ligne_de_session(&carte, "still open", Duration::from_secs(5), "");
    assert!(t.starts_with("map still open: map, 5.0 s, arrow shown, 120 moves"), "{t}");
}

const ENFANT: &str = "HNH_ESSAI_SOURIS";

/// Runs one test again in a process of its own, as the switch is read once:
/// the first of `mot` is the switch, unless `absent`.
fn dans_un_enfant(nom: &str, mot: &str) {
    dans_un_enfant_avec(nom, mot, None);
}

/// And `releve` the folder of the surveys.
fn dans_un_enfant_avec(nom: &str, mot: &str, releve: Option<&std::path::Path>) {
    let mut enfant = std::process::Command::new(std::env::current_exe().unwrap());
    let nom = format!("modules::gameinput::hnh_souris::tests::{nom}");
    enfant.args(["--exact", &nom, "--nocapture"]).env(ENFANT, mot);
    enfant.env_remove("LARP_HNH_SOURIS_MENUS").env_remove("LARP_HNH_MENU_RELEVE");
    if mot != "absent" {
        enfant.env("LARP_HNH_SOURIS_MENUS", mot.split(' ').next().unwrap());
    }
    if let Some(dossier) = releve {
        enfant.env("LARP_HNH_MENU_RELEVE", dossier);
    }
    let out = enfant.output().unwrap();
    let dit = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{mot}: {dit}{}", String::from_utf8_lossy(&out.stderr));
    assert!(dit.contains("1 passed"), "{mot}: the child ran no test: {dit}");
}

/// The player's game of 30 Dec. 2026, from its log: the views are met on the
/// loading screens, then the pause menu is opened 20 times in the world and
/// none is met there. His 47 clicks waited a second each and pressed nothing.
/// Now each presses A as without the switch: at the poll after it, and 80 ms.
#[test]
fn his_47_clicks_where_no_view_is_met_press_a_as_without_the_switch() {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    /// The clicks of each opening of `pause_menu+sys_pause`, in order.
    const PAUSES: [u32; 20] = [14, 3, 0, 0, 8, 4, 0, 0, 3, 1, 3, 3, 2, 1, 1, 1, 1, 0, 2, 0];
    assert_eq!(PAUSES.iter().sum::<u32>(), 47);
    if std::env::var(ENFANT).is_err() {
        return dans_un_enfant("his_47_clicks_where_no_view_is_met_press_a_as_without_the_switch", "1");
    }
    let _seul = seul();
    EN_PLACE.store(true, Release);
    let message = |m: u32, w: usize| window_message(UiMode::Menu, std::ptr::null_mut(), m, w, 0);
    let ecran = |mode: UiMode| {
        pad(mode, 0);
        suivre(mode);
        // The title reads its pad on every one of these screens.
        (0..5).for_each(|_| lu(0));
    };
    // SAFETY: plain numbers.
    let mut regs: Regs = unsafe { std::mem::zeroed() };
    regs.r8 = 3;
    // The two loading screens, and the views met there.
    for vues in [627, 2223] {
        ecran(UiMode::Menu);
        // SAFETY: the title's routines are not known here: the view is only met.
        (0..vues).for_each(|_| unsafe { vue_en_ligne(&mut regs) });
        assert!(repond());
        ecran(UiMode::None);
    }
    for (i, clics) in PAUSES.into_iter().enumerate() {
        ecran(UiMode::Menu);
        for clic in 1..=clics {
            assert!(message(wm::WM_LBUTTONDOWN, 1));
            let tenu = pad(UiMode::Menu, 1 << 1).buttons;
            assert!(message(wm::WM_LBUTTONUP, 0));
            let lache = pad(UiMode::Menu, 0).buttons;
            std::thread::sleep(Duration::from_millis(85));
            let apres = pad(UiMode::Menu, 0).buttons;
            assert_eq!([tenu, lache, apres], [A, A, 0], "opening {}, click {clic}", i + 1);
        }
        assert_eq!([N::Clics, N::SansReponse, N::Abandonnes].map(compte), [clics, clics, 0]);
        ecran(UiMode::None);
    }
}

/// In the world each view is a job of the title's workers, several at once:
/// through the hook itself, a click selects what is under it and presses A on
/// that alone. It is the player's pause menu and shops, their views now met.
#[test]
fn clicks_in_the_world_while_the_workers_update_every_view_at_once() {
    if std::env::var(ENFANT).is_err() {
        return dans_un_enfant("clicks_in_the_world_while_the_workers_update_every_view_at_once", "1");
    }
    /// One view's job: bit 0 of `quoi` its update, bit 1 its drawing.
    fn travail(vue: u64, quoi: u64) {
        // SAFETY: plain numbers, and a view of this test's.
        unsafe {
            let mut regs: Regs = std::mem::zeroed();
            (regs.rcx, regs.r8) = (vue, quoi);
            vue_en_travaux(&mut regs);
        }
    }
    let _seul = seul();
    assert!(JEU.set(faux_jeu()).is_ok());
    EN_PLACE.store(true, Release);
    let p = pause(0);
    let vides: Vec<Menu> = (0..5).map(|_| Menu::neuf(0)).collect();
    let vues: Vec<u64> = vides.iter().map(|m| m.vue).chain([p.m.vue]).collect();
    let jeu = faux_jeu();
    let choisie = || unsafe { jeu.courante(0, p.racine, p.m.vue).1 };
    let image = || {
        std::thread::scope(|s| {
            for vue in &vues {
                s.spawn(move || travail(*vue, 3));
            }
        });
    };
    let la = [([300.0 / 1920.0, 280.0 / 1080.0], p.rangs[1]), ([800.0 / 1920.0, 340.0 / 1080.0], p.boutons[1])];
    suivre(UiMode::Menu);
    (0..4).for_each(|_| image());
    for clic in 0..12 {
        let (place, case) = la[clic % 2];
        assert!(demander(place), "the views are met: they are asked");
        let images = (0..40).take_while(|_| !bouton_a(true)).inspect(|_| image()).count();
        assert!((2..40).contains(&images), "click {clic}: {images} frames");
        assert_eq!(choisie(), case, "click {clic}");
        lu(A);
        std::thread::sleep(Duration::from_millis(85));
        assert!(!bouton_a(false));
        (0..=TOURS_TENUS).for_each(|_| image());
    }
    let perdus = [N::Vides, N::ClicsRefuses, N::Fermes, N::SansReponse, N::Abandonnes, N::Ignores, N::SansChoix];
    assert_eq!((compte(N::Clics), compte(N::Valides), perdus.map(compte)), (12, 12, [0; 7]));
    assert_eq!((compte(N::EnLigne), compte(N::EnTravaux) % vues.len() as u32), (0, 0));

    // A drawing alone is not an update.
    let avant = compte(N::EnTravaux);
    travail(p.m.vue, 2);
    assert_eq!(compte(N::EnTravaux), avant);

    // The page's view passed over for a frame, another's update having the lock
    // past the limit: the click is not answered without it.
    vues.iter().chain(&vues[..5]).for_each(|v| travail(*v, 3));
    let manquees = compte(N::Manquees);
    let prise = lock(&INTERFACE);
    travail(p.m.vue, 3);
    drop(prise);
    assert_eq!(compte(N::Manquees), manquees + 1);
    travail(vues[0], 3);
    assert!(demander(la[0].0));
    vues[1..5].iter().chain(&vues[..2]).for_each(|v| travail(*v, 3));
    assert!(!bouton_a(true), "answered without the view passed over");
    travail(p.m.vue, 3);
    vues.iter().for_each(|v| travail(*v, 3));
    assert!(bouton_a(true));
    assert_eq!(choisie(), la[0].1);
}

/// A menu where nothing is known leaves a file all the same: one with no view
/// met, and one whose views have no page known.
#[test]
fn a_menu_where_nothing_is_known_is_surveyed_all_the_same() {
    let dossier = std::env::temp_dir().join("hnh-essai-souris-releve");
    let fichiers = ["menu-91-none-00000000.tsv", "menu-01-none-00000000.tsv"].map(|nom| dossier.join(nom));
    if std::env::var(ENFANT).is_err() {
        let _ = std::fs::remove_dir_all(&dossier);
        dans_un_enfant_avec("a_menu_where_nothing_is_known_is_surveyed_all_the_same", "1", Some(&dossier));
        let [sans_vue, vue] = fichiers.map(|f| std::fs::read_to_string(f).unwrap());
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(sans_vue.contains("# nothing known on this menu; NO VIEW MET"), "{sans_vue}");
        for bout in [
            "reason none, view 00000100, screens 00000000\n# 4 widgets in the view, 1 hidden, 3 here, over 1 frames\n",
            "# nothing known on this menu; views met: 0 by the title's one thread, ",
            "\nV\t00000100\t",
            "\nM\t",
            "\nW\t1\t0\t0x61a1ac0\t00000700\t",
        ] {
            assert!(vue.contains(bout), "{bout:?} is not in {vue}");
        }
        return;
    }
    let _seul = seul();
    assert!(JEU.set(faux_jeu()).is_ok());
    EN_PLACE.store(true, Release);
    // A page, in a view that is not updated; and a view without a page.
    let _p = pause(0);
    let mut autre = Menu::neuf(0);
    let [_, _, cache] = [0, 1, 2].map(|i| autre.widget(autre.vue + 0x18, 0x700 + i, [10.0, 10.0, 50.0, 50.0]));
    unsafe { poser(cache + 0x155, 0u8) };
    // SAFETY: plain numbers.
    let mut regs: Regs = unsafe { std::mem::zeroed() };
    (regs.rcx, regs.r8) = (autre.vue, 3);
    for rencontree in [false, true] {
        suivre(UiMode::Menu);
        let ouverte = Instant::now();
        while ouverte.elapsed() < Duration::from_millis(SANS_PAGE_MS + 200) {
            if rencontree {
                // SAFETY: a view of this test's.
                unsafe { vue_en_travaux(&mut regs) };
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        suivre(UiMode::None);
    }
    // They are written by a thread of their own.
    let ecrit = |f: &PathBuf| std::fs::metadata(f).is_ok_and(|m| m.len() != 0);
    (0..500).take_while(|_| !fichiers.iter().all(ecrit)).for_each(|_| std::thread::sleep(Duration::from_millis(10)));

    // The map from a menu, no world between: its arrow is looked at as well.
    suivre(UiMode::Menu);
    FLECHE_A_REVOIR.store(false, Release);
    suivre(UiMode::Map);
    assert!(FLECHE_A_REVOIR.load(Acquire));
}

/// The window's messages and the poll, in a process of their own by word of
/// the switch: absent, or any word but `1`, the menus' mouse is the one there
/// was, and so it is with `1` when the title's code was not the one expected.
#[test]
fn without_the_switch_the_menus_mouse_is_the_one_there_was() {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    let Ok(mot) = std::env::var(ENFANT) else {
        for mot in ["absent", "0", "bidon", "1", "1 en place"] {
            dans_un_enfant("without_the_switch_the_menus_mouse_is_the_one_there_was", mot);
        }
        return;
    };

    let en_place_ici = mot == "1 en place";
    assert_eq!(actif(), mot.starts_with('1'));
    assert!(!en_place());
    EN_PLACE.store(en_place_ici, Release);
    const GAUCHE: u32 = 1 << 1;
    const DROIT: u32 = 1 << 2;
    let message = |m: u32, w: usize| window_message(UiMode::Menu, std::ptr::null_mut(), m, w, 0);
    let pause = |ms| std::thread::sleep(Duration::from_millis(ms));

    if actif() {
        // Review S5: the interface's thread runs the title's code under its
        // lock. The poll does not wait for it: the menu opens at the next.
        let interface = lock(&INTERFACE);
        suivre(UiMode::Menu);
        assert!(lock(&SESSION).is_none());
        drop(interface);
    }
    // A left click: A at once and as long as it is held; and 80 ms at least.
    // So it is with the hooks in too, as no view is met here (the net).
    suivre(UiMode::Menu);
    assert_eq!(lock(&SESSION).is_some(), actif());
    assert!(message(wm::WM_LBUTTONDOWN, 1));
    assert_eq!(pad(UiMode::Menu, GAUCHE).buttons, A);
    pause(100);
    assert_eq!(pad(UiMode::Menu, GAUCHE).buttons, A);
    assert!(message(wm::WM_LBUTTONUP, 0));
    assert_eq!(pad(UiMode::Menu, 0).buttons, 0);
    assert!(message(wm::WM_LBUTTONDOWN, 1) && message(wm::WM_LBUTTONUP, 0));
    assert_eq!(pad(UiMode::Menu, 0).buttons, A);
    pause(100);
    assert_eq!(pad(UiMode::Menu, 0).buttons, 0);
    if en_place_ici {
        // A click still waiting as the menu closes is not one in the next.
        vue_rencontree();
        assert!(message(wm::WM_LBUTTONDOWN, 1));
        assert_eq!(pad(UiMode::Menu, GAUCHE).buttons, 0);
        assert_eq!(pad(UiMode::None, 0).buttons, 0);
        pause(100);
        assert_eq!(pad(UiMode::Menu, 0).buttons, 0);
        // Views met and no answer: the click is dropped after a second.
        vue_rencontree();
        assert!(message(wm::WM_LBUTTONDOWN, 1));
        for _ in 0..6 {
            pause(200);
            vue_rencontree();
            assert_eq!(pad(UiMode::Menu, GAUCHE).buttons, 0);
        }
        assert_eq!([N::SansReponse, N::Abandonnes].map(compte), [2, 1]);
    }

    // The right button is B and the wheel the d-pad, whatever the word.
    assert!(message(wm::WM_RBUTTONDOWN, 2));
    assert_eq!(pad(UiMode::Menu, DROIT).buttons, B);
    assert!(message(wm::WM_RBUTTONUP, 0));
    pause(100);
    assert!(message(wm::WM_MOUSEWHEEL, 120 << 16));
    assert_eq!(pad(UiMode::Menu, 0).buttons, UP);
    pause(80);
    assert_eq!(pad(UiMode::Menu, 0).buttons, 0);
    pause(50);
    assert!(message(wm::WM_MOUSEWHEEL, ((-120i32 as u32 as usize) & 0xffff) << 16));
    assert_eq!(pad(UiMode::Menu, 0).buttons, DOWN);

    // Off, nothing here was touched: no menu followed, nothing counted.
    let compte_de = [N::Clics, N::Droits, N::Crans].map(compte);
    if actif() {
        assert_eq!(MODE.load(Relaxed), 1);
        assert_eq!(compte_de, [if en_place_ici { 4 } else { 2 }, 1, 2]);
    } else {
        assert_eq!(MODE.load(Relaxed), 0);
        assert!(lock(&SESSION).is_none());
        assert_eq!(compte_de, [0, 0, 0]);
        fleche(std::ptr::null_mut(), true);
        assert!(!lock(&FLECHE).menus);
    }
}
