//! La place du départ ([`super`]) : quand laisser partir un tour du jeu pour qu'il arrive au rendez-vous juste avant que le
//! fil de rendu soit libre. Des heures en µs d'une même horloge ; ni Windows, ni le jeu, ni la carte ici.
//!
//! La place d'un tour se compte depuis la fin de celui d'avant, l'instant où le fil de rendu commence l'image. Un tour qui a
//! attendu dit exactement où il aurait dû partir : plus tard, de toute son attente. Un tour qui n'a pas attendu dit
//! seulement qu'il ne fallait pas partir plus tard que lui. On prend la plus petite des dernières places, moins une marge :
//! arriver trop tard coûte une image plus longue, arriver un peu tôt ne coûte qu'un peu de retard.

/// Les tours dont on garde la place.
pub const SUIVIS: usize = 4;
/// Ceux d'entre eux qui doivent avoir vraiment attendu : sans cela le pilote tient le jeu, et rien n'est à faire.
const ATTENDUS: u32 = 2;
/// Ce qu'on laisse d'attente, pour les tours un peu plus longs que les derniers.
const MARGE: i64 = 1_500;
/// Une attente plus courte n'en est pas une : le temps d'appeler l'horloge deux fois.
const COURTE: i64 = 300;
/// Un tour arrivé sans attendre aurait dû partir au moins autant plus tôt.
const RECUL: i64 = 500;
/// La place n'avance pas plus d'un tour au suivant : le jeu compte son temps d'un départ à l'autre, un saut se verrait.
const MONTE: i64 = 2_500;
/// Jamais plus, quoi que disent les derniers tours.
pub const AU_PLUS: i64 = 40_000;
/// Plus d'un tour à l'autre : un chargement, une pause. On oublie tout.
const TROU: i64 = 200_000;

/// Les heures d'un tour.
#[derive(Clone, Copy, Debug)]
pub struct Tour {
    /// Il part ; les touches sont lues juste après.
    pub debut: i64,
    /// Il arrive au rendez-vous, puis le fil de rendu est libre.
    pub arrive: i64,
    pub libre: i64,
    pub fini: i64,
}

/// Ce qu'un tour a donné.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suite {
    /// Il a attendu le fil de rendu, autant de µs.
    Attente(i64),
    /// Le fil de rendu était déjà libre.
    Aucune,
    /// Ses heures ne vont pas ensemble, ou rien ne le relie à celui d'avant.
    Oublie,
}

pub struct Depart {
    fini: Option<i64>,
    /// Les dernières places, la plus vieille remplacée la première, et un bit pour celles qu'une attente a données.
    places: [i64; SUIVIS],
    attendus: u32,
    vues: usize,
    /// Celle où le dernier tour est vraiment parti.
    derniere: i64,
}

impl Depart {
    pub const fn neuf() -> Self {
        Self { fini: None, places: [0; SUIVIS], attendus: 0, vues: 0, derniere: 0 }
    }

    fn oublier(&mut self) {
        (self.vues, self.attendus) = (0, 0);
    }

    /// Quand laisser partir un tour prêt à `pret` ; jamais avant, et `pret` s'il n'y a rien à attendre.
    pub fn partir(&self, pret: i64) -> i64 {
        let Some(fini) = self.fini.filter(|&f| pret >= f && self.vues >= SUIVIS) else { return pret };
        if self.attendus.count_ones() < ATTENDUS {
            return pret;
        }
        let place = self.places.iter().copied().fold(i64::MAX, i64::min) - MARGE;
        let place = place.min(self.derniere.max(pret - fini) + MONTE).min(pret - fini + AU_PLUS);
        (fini + place).max(pret)
    }

    pub fn finir(&mut self, t: Tour) -> Suite {
        if !(t.debut <= t.arrive && t.arrive <= t.libre && t.libre <= t.fini) {
            self.fini = None;
            self.oublier();
            return Suite::Oublie;
        }
        let Some(avant) = self.fini.replace(t.fini).filter(|&a| a <= t.debut && t.fini - a <= TROU) else {
            self.oublier();
            return Suite::Oublie;
        };
        self.derniere = t.debut - avant;
        let attente = t.libre - t.arrive;
        let attendu = attente > COURTE;
        let i = self.vues % SUIVIS;
        self.vues += 1;
        self.places[i] = self.derniere + if attendu { attente } else { -RECUL };
        self.attendus = self.attendus & !(1 << i) | u32::from(attendu) << i;
        if attendu { Suite::Attente(attente) } else { Suite::Aucune }
    }
}

#[cfg(test)]
#[path = "essais.rs"]
mod essais;
