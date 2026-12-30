//! HNH, 29 déc. 2026 : « Tenir la cadence » ([`larp_gpu::hnh_regulateur`], `LARP_HNH_REGULATEUR`, coupé par défaut), du côté
//! du jeu : ce qui multiplie la foule, le trafic et la distance d'affichage du joueur lui est donné ici, à l'image près.
//!
//! Rien n'est écrit dans `settings.ini`, et F10 montre toujours le choix du joueur. La foule et le trafic passent par les
//! nombres que nos détours lisent ([`crate::population`]) ; la distance, par le gestionnaire de réglages du jeu, comme un
//! choix du menu qui vaut tout de suite. Menu, carte du monde, pause, cinématique et chargement rendent tout.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use larp_gpu::hnh_regulateur::{en_service, loi::Arret, niveaux};

use super::QUEUED;

/// La part de la distance d'affichage du joueur que le jeu a reçue, ou va recevoir.
static DISTANCE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
/// Elle vient de changer : à donner au gestionnaire de réglages.
static A_DONNER: AtomicBool = AtomicBool::new(false);

/// À chaque image, là où le jeu accepte une nouvelle valeur ([`super::asking`]).
#[inline]
pub(super) fn tourner() {
    if en_service() {
        if !crate::mouselook::installed() {
            static DIT: std::sync::Once = std::sync::Once::new();
            DIT.call_once(|| {
                tracing::warn!(
                    "cadence (HNH) : sans la visée à la souris du moteur (NativeAim), ni les menus ni les cinématiques ne se \
                     voient : ils gardent les niveaux du moment"
                );
            });
        }
        regler(niveaux(arret()));
    }
}

/// Ce que le jeu montre à la place de la partie, d'après ses propres écrans, que la visée à la souris sait lire.
fn arret() -> Option<Arret> {
    raison(crate::mouselook::menu_or_paused(), crate::vehicle::is_cinematic_camera_active)
}

fn raison(ecran: Option<&str>, cinematique: impl FnOnce() -> bool) -> Option<Arret> {
    match ecran {
        Some("no_local_player") => Some(Arret::Chargement),
        Some(_) => Some(Arret::Menu),
        None => cinematique().then_some(Arret::Cinematique),
    }
}

fn regler(n: larp_gpu::hnh_regulateur::loi::Niveaux) {
    crate::population::regler(n.foule, n.trafic);
    if DISTANCE.swap(n.dessin.to_bits(), Ordering::AcqRel) != n.dessin.to_bits() {
        A_DONNER.store(true, Ordering::Release);
        QUEUED.store(true, Ordering::Release);
    }
}

/// La distance que le jeu doit recevoir pour ce choix du joueur (`None` : il n'en a pas fait). Part entière : son choix, tel
/// quel, donc le chemin d'avant.
pub(super) fn distance(choix: Option<f64>) -> Option<f64> {
    let part = f32::from_bits(DISTANCE.load(Ordering::Acquire));
    if part == 1.0 { choix } else { Some(choix.unwrap_or(1.0) * f64::from(part)) }
}

/// La part qui attend d'être donnée, une fois.
pub(super) fn a_donner() -> Option<f32> {
    A_DONNER.swap(false, Ordering::AcqRel).then(|| f32::from_bits(DISTANCE.load(Ordering::Acquire)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Opt, apply_draw_scale, draw_scale_value, file, get, options};
    use larp_game::settings::{BLOCK_SIZE, Target};
    use larp_gpu::hnh_regulateur::loi::Niveaux;

    #[test]
    fn chaque_ecran_du_jeu_a_sa_raison() {
        for ecran in ["map", "frontend", "user_pause", "menu_pause", "sys_pause", "pause_menu", "shop_menu", "extra_pause", "modal"] {
            assert_eq!(raison(Some(ecran), || panic!("un menu suffit")), Some(Arret::Menu), "{ecran}");
        }
        assert_eq!(raison(Some("no_local_player"), || false), Some(Arret::Chargement));
        assert_eq!(raison(None, || true), Some(Arret::Cinematique));
        assert_eq!(raison(None, || false), None);
    }

    /// La part multiplie la distance du joueur, ou celle du jeu s'il n'en a pas choisi, et la part entière rend le chemin
    /// d'avant : le bloc du jeu revient à ce qu'il était, et le choix du joueur n'a jamais bougé. Dans un programme à part :
    /// la part est la même pour tous les essais.
    #[test]
    fn la_distance_multiplie_le_choix_du_joueur_et_revient() {
        const ENFANT: &str = "LARP_TEST_HNH_REGULATEUR_DISTANCE";
        if std::env::var_os(ENFANT).is_none() {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(ENFANT, "1")
                .env_remove("LARP_DRAW_SCALE")
                .output()
                .unwrap();
            let dit = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success() && dit.contains("1 passed;"), "{dit}{}", String::from_utf8_lossy(&sortie.stderr));
            return;
        }
        let lire = |bloc: *const u8, opts: &[Opt], cle: &str| {
            let o = opts.iter().find(|o| o.def.key == cle).unwrap();
            // SAFETY: un bloc de la bonne taille, et un champ de la table.
            unsafe { get(bloc, o.def.target) }.unwrap()
        };
        for (texte, choix) in [("[picture]\n", None), ("[picture]\ndraw_scale = 150%\n", Some(1.5)), ("[picture]\ndraw_scale = 50%\n", Some(0.5))] {
            let fichier = file::File::parse(texte);
            let mut opts = options(&std::path::PathBuf::new(), &fichier);
            for o in &mut opts {
                o.title = Some(match o.def.key {
                    "lod_scale" => 1.25,
                    "small_cull_threshold" => 0.5,
                    _ => 1.0,
                });
            }
            let voulus: Vec<_> = opts.iter().map(|o| o.wanted).collect();
            let mut place = vec![0u128; BLOCK_SIZE.div_ceil(16)];
            let bloc = place.as_mut_ptr().cast::<u8>();
            // SAFETY: notre bloc, de la taille de celui du jeu, à nous seuls.
            let donner = |opts: &[Opt]| unsafe { apply_draw_scale(bloc, opts, draw_scale_value(opts)) };

            donner(&opts);
            let avant = lire(bloc, &opts, "lod_scale");
            assert_eq!((draw_scale_value(&opts), a_donner()), (choix, None));
            for part in [0.95_f32, 0.7] {
                regler(Niveaux { foule: 1.0, trafic: 1.0, dessin: part });
                assert!(QUEUED.swap(false, Ordering::AcqRel), "le jeu ne saurait pas qu'un changement attend");
                assert_eq!((a_donner(), a_donner()), (Some(part), None), "une seule fois");
                regler(Niveaux { foule: 1.0, trafic: 1.0, dessin: part });
                assert_eq!(a_donner(), None, "rien n'a changé");
                let demande = draw_scale_value(&opts).unwrap();
                assert!((demande - choix.unwrap_or(1.0) * f64::from(part)).abs() < 1e-9, "{demande}");
                donner(&opts);
                let lod = lire(bloc, &opts, "lod_scale");
                assert!((lod - avant * f64::from(part)).abs() < 1e-5, "{lod} au lieu de {avant} × {part}");
            }
            regler(Niveaux::PLEINS);
            assert_eq!((a_donner(), draw_scale_value(&opts)), (Some(1.0), choix));
            donner(&opts);
            assert_eq!(lire(bloc, &opts, "lod_scale"), avant);
            assert_eq!(lire(bloc, &opts, "small_cull_threshold"), if choix == Some(0.5) { 1.0 } else { 0.5 });
            assert_eq!(opts.iter().map(|o| o.wanted).collect::<Vec<_>>(), voulus);
            assert_eq!(fichier.text(), texte);
            assert!(opts.iter().any(|o| o.def.target == Target::DrawScale));
            QUEUED.store(false, Ordering::Release);
        }
    }
}
