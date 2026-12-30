//! HNH, 30 decembre 2026 : une prise gardee ne parle qu'a qui lui a deja parle, ou a qui nous avons choisi d'appeler.
//! Un PC relie peut nommer des adresses a iroh, pour percer les box ensemble (trame REACH_OUT) : sans cette garde, un visiteur ferait envoyer
//! des paquets par ce PC ou il veut, appareils de la maison compris. Ce qui n'a pas le droit de partir est laisse tomber, sans erreur.
use std::{
    cell::Cell,
    collections::HashSet,
    net::SocketAddr,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

const MOITIE: usize = 2048;

/// Deux moities : quand la neuve est pleine, la vieille s'oublie. Qui parle encore y revient.
#[derive(Debug, Default)]
struct Connus {
    neufs: HashSet<SocketAddr>,
    vieux: HashSet<SocketAddr>,
}

impl Connus {
    fn mettre(&mut self, a: SocketAddr) {
        if self.neufs.len() >= MOITIE && !self.neufs.contains(&a) {
            self.vieux = std::mem::take(&mut self.neufs);
        }
        self.neufs.insert(a);
    }
    fn a(&self, a: &SocketAddr) -> bool {
        self.neufs.contains(a) || self.vieux.contains(a)
    }
}

thread_local!(static GARDER: Cell<bool> = const { Cell::new(false) });
static APPELES: LazyLock<Mutex<Connus>> = LazyLock::new(Mutex::default);

fn verrou(m: &Mutex<Connus>) -> MutexGuard<'_, Connus> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn simple(a: SocketAddr) -> SocketAddr {
    SocketAddr::new(a.ip().to_canonical(), a.port())
}

/// Les prises que ce fil ouvre ensuite sont gardees, ou ne le sont plus.
pub fn garder_les_prises(oui: bool) {
    GARDER.set(oui);
}

/// Nous avons choisi cette adresse : lui parler le premier est permis.
pub fn appeler(a: SocketAddr) {
    verrou(&APPELES).mettre(simple(a));
}

/// Qui a parle a cette prise. Rien : elle n'est pas gardee.
#[derive(Debug)]
pub(crate) struct Garde(Option<Mutex<Connus>>);

impl Garde {
    pub(crate) fn nouvelle() -> Self {
        Self(GARDER.get().then(Mutex::default))
    }
    pub(crate) fn vu(&self, de: SocketAddr) {
        if let Some(g) = &self.0 {
            verrou(g).mettre(simple(de));
        }
    }
    pub(crate) fn permet(&self, a: SocketAddr) -> bool {
        let a = simple(a);
        self.0.as_ref().is_none_or(|g| verrou(g).a(&a) || verrou(&APPELES).a(&a))
    }
}
