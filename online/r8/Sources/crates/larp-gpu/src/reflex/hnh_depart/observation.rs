//! Observation passive du rendez-vous entre le tour et le rendu. Aucune décision de cadence.
//! Les durées sont des temps écoulés. Le reste du tour peut comprendre d'autres attentes.

use super::{LIGNE, Tour, heures, maintenant};
use std::cell::RefCell;

// Même limite que le trou de place::Depart, appliquée ici au tour seul, sans le sommeil du pilote.
const TOUR_MAX_US: i64 = 200_000;
// En cas de repères indisponibles en continu, garder les totaux et limiter les lignes individuelles.
const SANS_REPERES_MAX: u64 = 4;

thread_local! {
    // Un début n'autorise la lecture des deux heures que sur le fil qui l'a reçu.
    static SONDE: RefCell<Sonde> = RefCell::new(Sonde::default());
}

pub(super) fn commencer(image: u64) {
    SONDE.with(|s| s.borrow_mut().commencer(image, maintenant()));
}

pub(super) fn finir() {
    let Some((bilan, gel)) = SONDE.with(|s| {
        let mut s = s.borrow_mut();
        let (image, debut) = s.debut.take()?;
        let fini = maintenant();
        let [arrive, libre] = heures();
        Some(s.ajouter(image, Tour { debut, arrive, libre, fini }))
    }) else {
        return;
    };
    if let Some(g) = gel {
        g.ecrire();
    }
    if let Some(b) = bilan {
        // En dehors de l'emprunt et après la dernière heure du tour mesuré.
        tracing::info!(
            "hnh depart observation premiere={} derniere={} valides={} invalides={} longs={} incomplets={} \
             tour_us={} avant_us={} attente_us={} apres_us={} hors_attente_us={} attente_max_us={} \
             attente_sup_300us={} hors_attente_sup_60hz={}",
            b.premiere, b.derniere, b.valides, b.invalides, b.longs, b.incomplets,
            b.avant + b.attente + b.apres, b.avant, b.attente, b.apres, b.avant + b.apres,
            b.attente_max, b.attente_sup_300, b.hors_attente_sup_60hz
        );
        if b.longs != 0 {
            let l = b.detail;
            tracing::info!(
                "hnh depart longs premiere={} derniere={} longs={} sans_reperes={} lignes_omises={} \
                 total_us={} max_us={} sans_reperes_us={} avant_us={} attente_us={} apres_us={}",
                b.premiere, b.derniere, b.longs, l.sans_reperes, l.sans_reperes.saturating_sub(SANS_REPERES_MAX),
                l.total, l.maximum, l.sans_reperes_us, l.avant, l.attente, l.apres
            );
        }
    }
}

// Pour un tour long, les deux bornes du tour suffisent à la durée totale.
// Les trois composantes exigent en plus les deux repères internes, dans l'ordre.
struct Gel {
    image: u64,
    debut: i64,
    duree: i64,
    parts: Option<[i64; 3]>,
}

impl Gel {
    fn ecrire(&self) {
        let Self { image, debut, duree, parts } = self;
        if let Some([avant, attente, apres]) = parts {
            tracing::info!(
                "hnh depart gel image={image} debut_qpc_us={debut} tour_us={duree} reperes=1 \
                 avant_us={avant} attente_us={attente} apres_us={apres}"
            );
        } else {
            tracing::info!("hnh depart gel image={image} debut_qpc_us={debut} tour_us={duree} reperes=0");
        }
    }
}

#[derive(Default)]
struct Longs {
    total: i64,
    maximum: i64,
    sans_reperes: u64,
    sans_reperes_us: i64,
    avant: i64,
    attente: i64,
    apres: i64,
}

impl Longs {
    fn noter(&mut self, image: u64, t: Tour, reperes: bool) -> Option<Gel> {
        let duree = t.fini - t.debut;
        self.total = self.total.saturating_add(duree);
        self.maximum = self.maximum.max(duree);
        let parts = if reperes {
            let [avant, attente, apres] = [t.arrive - t.debut, t.libre - t.arrive, t.fini - t.libre];
            self.avant = self.avant.saturating_add(avant);
            self.attente = self.attente.saturating_add(attente);
            self.apres = self.apres.saturating_add(apres);
            Some([avant, attente, apres])
        } else {
            self.sans_reperes += 1;
            self.sans_reperes_us = self.sans_reperes_us.saturating_add(duree);
            if self.sans_reperes > SANS_REPERES_MAX {
                return None;
            }
            None
        };
        Some(Gel { image, debut: t.debut, duree, parts })
    }
}

#[derive(Default)]
struct Sonde {
    debut: Option<(u64, i64)>,
    depuis: Option<i64>,
    bilan: Bilan,
}

#[derive(Default)]
struct Bilan {
    premiere: u64,
    derniere: u64,
    valides: u64,
    invalides: u64,
    longs: u64,
    detail: Longs,
    incomplets: u64,
    avant: i64,
    attente: i64,
    apres: i64,
    attente_max: i64,
    attente_sup_300: u64,
    hors_attente_sup_60hz: u64,
}

impl Sonde {
    fn commencer(&mut self, image: u64, debut: i64) {
        if self.debut.replace((image, debut)).is_some() {
            self.bilan.incomplets += 1;
        }
    }

    fn ajouter(&mut self, image: u64, t: Tour) -> (Option<Bilan>, Option<Gel>) {
        let b = &mut self.bilan;
        if b.valides == 0 && b.invalides == 0 && b.longs == 0 {
            b.premiere = image;
        }
        b.derniere = image;
        let mut gel = None;
        let reperes = t.debut <= t.arrive && t.arrive <= t.libre && t.libre <= t.fini;
        if t.debut <= 0 || t.fini <= t.debut {
            b.invalides += 1;
        } else if t.fini - t.debut > TOUR_MAX_US {
            b.longs += 1;
            gel = b.detail.noter(image, t, reperes);
        } else if !reperes {
            b.invalides += 1;
        } else {
            let attente = t.libre - t.arrive;
            let reste = t.fini - t.debut - attente;
            b.valides += 1;
            b.avant += t.arrive - t.debut;
            b.attente += attente;
            b.apres += t.fini - t.libre;
            b.attente_max = b.attente_max.max(attente);
            // Mesurer aussi les attentes courtes ignorées par le prédicteur.
            b.attente_sup_300 += u64::from(attente > 300);
            b.hors_attente_sup_60hz += u64::from(reste * 60 > 1_000_000);
        }
        // Les erreurs restent visibles même si aucune paire d'heures n'a été utilisable.
        let origine = self.depuis.get_or_insert(t.fini);
        if t.fini < *origine {
            *origine = t.fini;
        }
        if t.fini.saturating_sub(*origine) < LIGNE {
            return (None, gel);
        }
        *origine = t.fini;
        (Some(std::mem::take(b)), gel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tour(debut: i64, avant: i64, attente: i64, apres: i64) -> Tour {
        let arrive = debut + avant;
        let libre = arrive + attente;
        Tour { debut, arrive, libre, fini: libre + apres }
    }

    #[test]
    fn le_reste_et_les_attentes_courtes_sont_comptes() {
        let mut s = Sonde::default();
        for (i, attente) in [0, 300, 301, 6_000].into_iter().enumerate() {
            let t = tour(1 + i as i64 * 30_000, 10_000, attente, 6_666 + (i % 2) as i64);
            assert!(s.ajouter(i as u64, t).0.is_none());
        }
        let b = s.bilan;
        assert_eq!((b.valides, b.avant, b.apres), (4, 40_000, 26_666));
        assert_eq!((b.attente, b.attente_max, b.attente_sup_300), (6_601, 6_000, 2));
        assert_eq!(b.hors_attente_sup_60hz, 2);
    }

    #[test]
    fn les_heures_absentes_perimees_ou_inversees_ne_diluent_pas_la_moyenne() {
        let mut s = Sonde::default();
        for t in [
            tour(0, 2, 0, 1),
            tour(100, -1, 2, 3),
            tour(110, 2, -1, 3),
            tour(120, 2, 2, -1),
            tour(130, 0, 0, 0),
            Tour { debut: 150, arrive: i64::MIN, libre: i64::MAX, fini: 160 },
            tour(200, 1, TOUR_MAX_US, 0),
            tour(300_000, 0, TOUR_MAX_US, 0),
        ] {
            assert!(s.ajouter(0, t).0.is_none());
        }
        let b = s.bilan;
        assert_eq!((b.valides, b.invalides, b.longs), (1, 6, 1));
        assert_eq!((b.avant, b.attente, b.apres), (0, TOUR_MAX_US, 0));
    }

    #[test]
    fn une_fenetre_invalide_est_signalee_et_remise_a_zero() {
        let mut s = Sonde::default();
        s.commencer(1, 5);
        s.commencer(2, 10);
        assert_eq!(s.debut.take(), Some((2, 10)));
        assert!(s.ajouter(2, tour(10, -1, 2, 1)).0.is_none());
        assert!(s.ajouter(3, tour(9 + LIGNE, -1, 2, 1)).0.is_none());
        let b = s.ajouter(4, tour(10 + LIGNE, -1, 2, 1)).0.unwrap();
        assert_eq!((b.premiere, b.derniere, b.invalides, b.valides, b.incomplets), (2, 4, 3, 0, 1));
        let b = s.ajouter(5, tour(10 + 2 * LIGNE, 1, 0, 1)).0.unwrap();
        assert_eq!((b.premiere, b.derniere, b.invalides, b.valides, b.incomplets), (5, 5, 0, 1, 0));
    }

    #[test]
    fn les_quatre_gels_restent_separes_des_tours_ordinaires() {
        let mut s = Sonde::default();
        assert!(s.ajouter(10, tour(1, 10_000, 500, 7_000)).1.is_none());
        let mut somme = 0;
        for (i, duree) in [379_000, 560_000, 980_000, 1_378_000].into_iter().enumerate() {
            let debut = 20_000 + somme;
            let image = 11 + i as u64;
            let (b, g) = s.ajouter(image, tour(debut, 15_000, duree - 32_000, 17_000));
            assert!(b.is_none());
            let g = g.unwrap();
            assert_eq!((g.image, g.debut, g.duree), (image, debut, duree));
            assert_eq!(g.parts, Some([15_000, duree - 32_000, 17_000]));
            somme += duree;
        }
        let b = s.bilan;
        assert_eq!((b.valides, b.longs, b.invalides), (1, 4, 0));
        assert_eq!((b.avant, b.attente, b.apres), (10_000, 500, 7_000));
        let l = b.detail;
        assert_eq!((l.total, l.maximum), (somme, 1_378_000));
        assert_eq!((l.avant, l.attente, l.apres), (60_000, somme - 128_000, 68_000));
    }

    #[test]
    fn un_gel_sans_reperes_garde_seulement_sa_duree_et_les_lignes_sont_bornees() {
        let mut s = Sonde::default();
        for i in 0..8 {
            let debut = 1 + i as i64 * 500_000;
            let t = Tour { debut, arrive: i64::MIN, libre: i64::MAX, fini: debut + 400_000 };
            let (b, g) = s.ajouter(i, t);
            assert!(b.is_none());
            assert_eq!(g.is_some(), i < SANS_REPERES_MAX);
            if let Some(g) = g {
                assert_eq!((g.duree, g.parts), (400_000, None));
            }
        }
        let (b, g) = s.ajouter(9, tour(LIGNE + 1, 1, 399_998, 1));
        assert!(g.is_some());
        let b = b.unwrap();
        assert_eq!((b.valides, b.longs, b.invalides), (0, 9, 0));
        let l = b.detail;
        assert_eq!((l.total, l.sans_reperes, l.sans_reperes_us), (3_600_000, 8, 3_200_000));
        assert_eq!((l.avant, l.attente, l.apres), (1, 399_998, 1));
        assert!(s.ajouter(10, tour(LIGNE + 500_000, -1, 400_001, 0)).1.is_some());
    }

    #[test]
    fn le_seuil_est_strict_et_la_duree_exige_des_bornes_valides() {
        let mut s = Sonde::default();
        assert!(s.ajouter(1, tour(1, 0, TOUR_MAX_US, 0)).1.is_none());
        assert_eq!(s.ajouter(2, tour(300_000, 0, TOUR_MAX_US + 1, 0)).1.unwrap().duree, 200_001);
        assert!(s.ajouter(3, tour(600_000, 0, -1, 0)).1.is_none());
        assert!(s.ajouter(4, Tour { debut: i64::MIN, arrive: 1, libre: 2, fini: 900_000 }).1.is_none());
        assert_eq!((s.bilan.valides, s.bilan.longs, s.bilan.invalides), (1, 1, 2));
    }
}
