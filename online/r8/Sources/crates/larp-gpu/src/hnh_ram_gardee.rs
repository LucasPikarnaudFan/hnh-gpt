//! Plancher de mémoire vive du jeu (HNH, `LARP_HNH_MEMOIRE_GARDEE`), éteint par défaut : sans
//! demande, aucun fil n'est lancé, rien n'est lu, et le moteur fait exactement ce qu'il faisait.
//!
//! **Pourquoi.** Le 28 déc. 2026 à 17:13, navigateur ouvert, Windows a repris au jeu jusqu'à
//! 4,3 Go de mémoire vive (de 13,9 à 9,9 Go). Une page reprise, une fois oubliée de la mémoire
//! libre, est relue du disque quand le jeu la retouche, et le fil attend : 17 gels avant 18:03, 71
//! après. Le lien n'est PAS prouvé (la carte se remplissait en même temps), et `crate::hnh_ram` a
//! déjà vu 4 Go de pages froides : ceci est donc un essai, pas une correction.
//!
//! **Quoi.** 180 s après la fin des programmes du démarrage (la même accroche que
//! `crate::hnh_ram::after_pipelines`), un fil à part demande à Windows de ne plus descendre sous
//! un plancher pour CE programme (`SetProcessWorkingSetSizeEx`, plancher ferme, plafond libre).
//! Rien n'est réservé, écrit ni chargé : Windows choisit autrement à qui reprendre des pages.
//! Aucun octet du jeu ne change, donc l'image non plus. Tout disparaît avec le programme, et rien
//! d'autre du système n'est touché. Le droit nécessaire (`SeIncreaseWorkingSetPrivilege`, que
//! tout utilisateur possède) est allumé par `kernel32` lui-même le temps de l'appel. Si Windows
//! refuse : une ligne de journal, et la partie continue sans plancher.
//!
//! **Combien.** Voir [`calculer`]. Ensuite, toutes les 30 s ([`Garde::regarder`]) : si la mémoire
//! libre du PC reste sous 700 Mo pendant 2 minutes (ou passe sous 300 Mo), le plancher baisse de
//! 1 Go, car Windows et les autres programmes doivent vivre ; il remonte de 1 Go seulement après
//! 10 minutes au-dessus de 3 Go, jamais plus haut que le calcul du départ.
//!
//! **Ce que le plancher n'arrête pas** : une purge demandée exprès (`K32EmptyWorkingSet`, donc
//! `LARP_HNH_RAM_FROIDE` ou un « nettoyeur de mémoire ») vide quand même le programme.
//!
//! **Valeurs.** Absent, vide, `0`, `off`, `false`, `no` : rien du tout. `1`, `on`, `true`, `yes` :
//! automatique. Un nombre d'au moins 4096 : le plancher voulu, en Mo. `mesure` : la ligne de
//! journal seulement, sans plancher (le côté « sans » d'une comparaison). Le reste : une ligne
//! d'avertissement, et rien.

use std::sync::Once;
use std::time::{Duration, Instant};

use crate::hnh_ram::{Held, held};

/// L'interrupteur.
const INTERRUPTEUR: &str = "LARP_HNH_MEMOIRE_GARDEE";

const MO: u64 = 1 << 20;
const GO: u64 = 1 << 30;

/// Le calcul automatique ne demande jamais plus.
const PLUS_GRAND: u64 = 13 * GO;
/// Sous ce plancher, presque rien d'utile n'est protégé : autant n'en avoir aucun.
const PLUS_PETIT: u64 = 4 * GO;
/// Ce que le calcul automatique laisse à Windows, au pilote et aux autres programmes.
const POUR_LES_AUTRES: u64 = 12 * GO;
/// Jusqu'à cette mémoire en tout, pas de plancher automatique.
const PETIT_PC: u64 = 16 * GO;
/// Ce qui doit rester libre une fois le plancher rempli, quand il est posé ou remonté.
const MARGE: u64 = 3 * GO / 2;

/// Le pas d'une baisse et d'une remontée.
const PAS: u64 = GO;
/// Mémoire libre du PC sous laquelle le plancher baisse, si elle y reste [`BAS_PENDANT`].
const LIBRE_BAS: u64 = 700 * MO;
const BAS_PENDANT: Duration = Duration::from_secs(120);
/// Mémoire libre du PC sous laquelle le plancher baisse tout de suite.
const LIBRE_URGENT: u64 = 300 * MO;
/// Mémoire libre du PC au-dessus de laquelle il remonte, si elle y reste [`HAUT_PENDANT`].
const LIBRE_HAUT: u64 = 3 * GO;
const HAUT_PENDANT: Duration = Duration::from_secs(600);

/// Quand la mémoire du jeu est lue après le chargement ; la dernière lecture sert au calcul.
const LECTURES: [Duration; 2] = [Duration::from_secs(60), Duration::from_secs(180)];
/// Le temps entre deux regards, et combien de regards font une ligne de journal.
const REGARD: Duration = Duration::from_secs(30);
const REGARDS_PAR_LIGNE: u32 = 2;

/// Ce que l'interrupteur demande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Demande {
    /// Rien du tout.
    Eteint,
    /// La ligne de journal, sans plancher.
    Mesure,
    /// Le plancher calculé.
    Auto,
    /// Ce plancher, en octets.
    Octets(u64),
}

/// Lit l'interrupteur ; `None` pour une valeur qui ne veut rien dire.
fn lire(texte: Option<&str>) -> Option<Demande> {
    let Some(texte) = texte else {
        return Some(Demande::Eteint);
    };
    match texte.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" | "no" => Some(Demande::Eteint),
        "1" | "on" | "true" | "yes" => Some(Demande::Auto),
        "mesure" => Some(Demande::Mesure),
        nombre => {
            let mo = nombre.parse::<u64>().ok()?;
            (PLUS_PETIT / MO..=1 << 20)
                .contains(&mo)
                .then(|| Demande::Octets(mo * MO))
        }
    }
}

/// Le plancher à demander, en octets ; `Err` dit pourquoi il n'y en a pas.
///
/// Automatique : le plus petit de la mémoire vive que le jeu tient (`m`, lue 180 s après le
/// chargement), de la mémoire du PC moins 12 Go, et de 13 Go. Sur un PC de 32 Go : 13 Go au plus.
/// Rien sur un PC de 16 Go ou moins : il ne resterait que 4 Go à garder pour un jeu qui en tient
/// 13 ici. Ses pages doivent sortir de toute façon, et un plancher ferme ferait payer Windows, le
/// pilote et le cache des fichiers du jeu à la place.
///
/// Demandé à la main ou calculé, jamais plus que ce que le PC peut encore donner : sa mémoire
/// libre et ce que le jeu tient déjà, moins 1,5 Go.
fn calculer(demande: Demande, totale: u64, m: Held) -> Result<u64, &'static str> {
    if totale == 0 || m.working_set == 0 || m.available == 0 {
        return Err("Windows n'a pas donné la mémoire utilisée");
    }
    let voulu = match demande {
        Demande::Eteint | Demande::Mesure => return Err("mesure seulement"),
        Demande::Octets(octets) => octets,
        Demande::Auto if totale <= PETIT_PC => return Err("PC de 16 Go ou moins"),
        Demande::Auto => m.working_set.min(totale - POUR_LES_AUTRES).min(PLUS_GRAND),
    };
    let plancher = voulu.min(permis(m)) / MO * MO;
    if plancher < PLUS_PETIT {
        return Err("pas assez de mémoire à garder (moins de 4 Go)");
    }
    Ok(plancher)
}

/// Le plus grand plancher que le PC supporte en ce moment.
fn permis(m: Held) -> u64 {
    (m.available + m.working_set).saturating_sub(MARGE)
}

/// Le plancher au fil de la partie. Rien ici ne parle à Windows.
#[derive(Debug)]
struct Garde {
    /// Ce que le calcul du départ a donné : jamais dépassé.
    voulu: u64,
    /// Ce qui est demandé à Windows en ce moment ; 0 : plus de plancher.
    plancher: u64,
    /// Depuis quand la mémoire libre est sous [`LIBRE_BAS`], ou au-dessus de [`LIBRE_HAUT`].
    bas_depuis: Option<Duration>,
    haut_depuis: Option<Duration>,
}

impl Garde {
    fn new(voulu: u64) -> Self {
        Self {
            voulu,
            plancher: voulu,
            bas_depuis: None,
            haut_depuis: None,
        }
    }

    /// Un regard, au temps `maintenant` : le plancher à demander s'il doit changer (0 : l'enlever).
    fn regarder(&mut self, maintenant: Duration, m: Held) -> Option<u64> {
        let depuis = |debut: &mut Option<Duration>| {
            maintenant.saturating_sub(*debut.get_or_insert(maintenant))
        };
        // Un zéro veut dire que Windows n'a pas répondu : aucune décision là-dessus.
        let connue = m.available != 0 && m.working_set != 0;
        if connue && m.available < LIBRE_BAS {
            self.haut_depuis = None;
            let dure = depuis(&mut self.bas_depuis);
            if self.plancher != 0 && (dure >= BAS_PENDANT || m.available < LIBRE_URGENT) {
                self.bas_depuis = Some(maintenant);
                let baisse = self.plancher.saturating_sub(PAS);
                self.plancher = if baisse < PLUS_PETIT { 0 } else { baisse };
                return Some(self.plancher);
            }
        } else if connue && m.available > LIBRE_HAUT {
            self.bas_depuis = None;
            if depuis(&mut self.haut_depuis) >= HAUT_PENDANT && self.plancher < self.voulu {
                self.haut_depuis = Some(maintenant);
                let suivant = (self.plancher + PAS).max(PLUS_PETIT);
                let remonte = suivant.min(self.voulu).min(permis(m) / MO * MO);
                if remonte > self.plancher && remonte >= PLUS_PETIT {
                    self.plancher = remonte;
                    return Some(remonte);
                }
            }
        } else {
            self.bas_depuis = None;
            self.haut_depuis = None;
        }
        None
    }
}

/// Ce que Windows garantit à un programme : plancher, plafond (en octets) et leur fermeté.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limites {
    plancher: usize,
    plafond: usize,
    drapeaux: u32,
}

impl Limites {
    /// Celles de notre programme en ce moment.
    fn lues() -> std::io::Result<Self> {
        use windows_sys::Win32::System::Memory::GetProcessWorkingSetSizeEx;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut l = Self {
            plancher: 0,
            plafond: 0,
            drapeaux: 0,
        };
        // SAFETY: notre programme, et trois places de la bonne taille que l'appel remplit.
        let lu = unsafe {
            GetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                &mut l.plancher,
                &mut l.plafond,
                &mut l.drapeaux,
            )
        } != 0;
        if lu {
            Ok(l)
        } else {
            Err(std::io::Error::last_os_error())
        }
    }

    /// Un plancher ferme de `octets`, sans plafond ferme.
    fn ferme(octets: u64, totale: u64) -> Self {
        use windows_sys::Win32::System::Memory::{
            QUOTA_LIMITS_HARDWS_MAX_DISABLE, QUOTA_LIMITS_HARDWS_MIN_ENABLE,
        };
        Self {
            plancher: octets as usize,
            plafond: totale as usize,
            drapeaux: QUOTA_LIMITS_HARDWS_MIN_ENABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
        }
    }

    /// Enlève le plancher. Jamais `origine` telle quelle : un plafond plus petit que ce que le jeu
    /// tient fait rendre le surplus tout de suite (mesuré sur un petit programme : 61 Mo puis 2,8 Mo
    /// avec les 1,4 Mo d'origine ; 49,8 puis 49,8 Mo avec ce plafond-ci).
    fn sans_plancher(origine: Self, totale: u64) -> Self {
        use windows_sys::Win32::System::Memory::{
            QUOTA_LIMITS_HARDWS_MAX_DISABLE, QUOTA_LIMITS_HARDWS_MIN_DISABLE,
        };
        Self {
            plancher: origine.plancher,
            plafond: totale as usize,
            drapeaux: QUOTA_LIMITS_HARDWS_MIN_DISABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
        }
    }

    /// Les demande à Windows pour notre programme.
    fn poser(self) -> std::io::Result<()> {
        use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: notre programme seulement ; l'appel change ce que Windows lui garde en mémoire
        // vive, il n'alloue, ne libère et n'écrit rien chez lui.
        let fait = unsafe {
            SetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                self.plancher,
                self.plafond,
                self.drapeaux,
            )
        } != 0;
        if fait {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
}

/// La mémoire vive du PC en octets, 0 si Windows ne la donne pas.
fn memoire_du_pc() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: une structure de la taille annoncée, que l'appel remplit.
    let lu = unsafe { GlobalMemoryStatusEx(&mut m) } != 0;
    if lu { m.ullTotalPhys } else { 0 }
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    /// Ce que Windows sait du PC : la classe voulue, une place, sa taille, les octets rendus.
    fn NtQuerySystemInformation(
        classe: u32,
        place: *mut core::ffi::c_void,
        octets: u32,
        rendus: *mut u32,
    ) -> i32;
}

/// Combien de fois, depuis son début, un fil de notre programme a attendu une page relue du
/// disque ; `None` si Windows ne le dit pas. Quelques millisecondes, sur le fil de mesure.
pub(crate) fn relues() -> Option<u32> {
    const LES_PROGRAMMES: u32 = 5;
    const TROP_PETIT: i32 = 0xC000_0004_u32 as i32;
    let mut place = vec![0u8; 1 << 20];
    for _ in 0..4 {
        let mut rendus = 0u32;
        // SAFETY: une place de la taille annoncée, que l'appel remplit.
        let etat = unsafe {
            NtQuerySystemInformation(
                LES_PROGRAMMES,
                place.as_mut_ptr().cast(),
                place.len() as u32,
                &mut rendus,
            )
        };
        if etat >= 0 {
            return relues_dans(
                &place[..(rendus as usize).min(place.len())],
                std::process::id(),
            );
        }
        if etat != TROP_PETIT || place.len() >= 32 << 20 {
            return None;
        }
        let taille = (rendus as usize).max(place.len()) + (1 << 20);
        place.resize(taille.min(32 << 20), 0);
    }
    None
}

/// Le compte du programme `moi` dans la liste de Windows (`SYSTEM_PROCESS_INFORMATION`, en
/// 64 bits) : l'écart jusqu'au programme suivant à 0 (0 : le dernier), les pages attendues du
/// disque à 16, le numéro du programme à 80.
fn relues_dans(liste: &[u8], moi: u32) -> Option<u32> {
    let mot = |ou: usize| -> Option<u32> {
        Some(u32::from_ne_bytes(liste.get(ou..ou + 4)?.try_into().ok()?))
    };
    let mut debut = 0usize;
    loop {
        if mot(debut + 80)? == moi {
            return mot(debut + 16);
        }
        match mot(debut)? {
            0 => return None,
            ecart => debut += ecart as usize,
        }
    }
}

fn mb(octets: u64) -> u64 {
    octets / MO
}

/// À appeler quand les programmes du démarrage sont prêts, à côté de
/// `crate::hnh_ram::after_pipelines` : le premier appel lance le fil si l'interrupteur le
/// demande, et rend la main tout de suite.
pub(crate) fn apres_le_chargement() {
    static LANCE: Once = Once::new();
    LANCE.call_once(|| {
        let texte = std::env::var(INTERRUPTEUR).ok();
        let demande = lire(texte.as_deref()).unwrap_or_else(|| {
            tracing::warn!(
                valeur = texte.as_deref().unwrap_or(""),
                "{INTERRUPTEUR} : attendu 0, 1, mesure ou un nombre de Mo d'au moins 4096 ; rien"
            );
            Demande::Eteint
        });
        if demande == Demande::Eteint {
            return;
        }
        let fil = std::thread::Builder::new()
            .name("hnh-memoire".into())
            .spawn(move || suivre(demande));
        if let Err(erreur) = fil {
            tracing::warn!(%erreur, "mémoire gardée (HNH) : pas de fil, rien n'est demandé");
        }
    });
}

/// Le fil à part : il dort, regarde toutes les 30 s, et ne partage aucun verrou avec le jeu.
fn suivre(demande: Demande) {
    let debut = Instant::now();
    let mut m = held();
    for quand in LECTURES {
        std::thread::sleep(quand.saturating_sub(debut.elapsed()));
        m = held();
        tracing::info!(
            apres_s = quand.as_secs(),
            jeu_mb = mb(m.working_set),
            engagee_mb = mb(m.private),
            libre_mb = mb(m.available),
            "mémoire gardée (HNH) : le jeu après le chargement"
        );
    }
    let totale = memoire_du_pc();
    let mut posee = premier_plancher(demande, totale, m);
    let mut avant = relues();
    let mut regards = 0u32;
    loop {
        std::thread::sleep(REGARD);
        let m = held();
        if let Some((garde, origine)) = &mut posee {
            let ancien = garde.plancher;
            if let Some(nouveau) = garde.regarder(debut.elapsed(), m) {
                let limites = if nouveau == 0 {
                    Limites::sans_plancher(*origine, totale)
                } else {
                    Limites::ferme(nouveau, totale)
                };
                match limites.poser() {
                    Ok(()) => tracing::info!(
                        de_mb = mb(ancien),
                        a_mb = mb(nouveau),
                        jeu_mb = mb(m.working_set),
                        libre_mb = mb(m.available),
                        "mémoire gardée (HNH) : plancher changé d'après la mémoire libre du PC"
                    ),
                    Err(erreur) => {
                        garde.plancher = ancien;
                        tracing::warn!(
                            %erreur,
                            de_mb = mb(ancien),
                            a_mb = mb(nouveau),
                            "mémoire gardée (HNH) : Windows refuse le changement, l'ancien reste"
                        );
                    }
                }
            }
        }
        regards = regards.wrapping_add(1);
        if regards % REGARDS_PAR_LIGNE == 0 {
            let maintenant = relues();
            let minute = avant.zip(maintenant).map(|(a, b)| b.wrapping_sub(a));
            avant = maintenant;
            tracing::info!(
                jeu_mb = mb(m.working_set),
                plancher_mb = mb(posee.as_ref().map_or(0, |(garde, _)| garde.plancher)),
                libre_mb = mb(m.available),
                // Ce que Windows compte au programme, la mémoire de la carte comprise.
                engagee_mb = mb(m.private),
                relues = %minute.map_or_else(|| "NA".to_string(), |n| n.to_string()),
                // Le moteur garde moins d'avance quand le PC a peu de mémoire libre : une partie qui y passe
                // la moitié du temps ne se compare pas à une partie qui n'y passe pas.
                moteur_economise = crate::heaps::low_ram(),
                "mémoire gardée (HNH), par minute"
            );
        }
    }
}

/// Calcule et pose le premier plancher. Rend de quoi le suivre et ce que Windows avait donné au
/// programme avant nous ; `None` s'il n'y en a pas (la raison est au journal).
fn premier_plancher(demande: Demande, totale: u64, m: Held) -> Option<(Garde, Limites)> {
    let plancher = match calculer(demande, totale, m) {
        Ok(plancher) => plancher,
        Err(pourquoi) => {
            tracing::info!(
                pc_mb = mb(totale),
                "mémoire gardée (HNH) : pas de plancher, {pourquoi}"
            );
            return None;
        }
    };
    let pose = Limites::lues()
        .and_then(|origine| Limites::ferme(plancher, totale).poser().map(|()| origine));
    match pose {
        Ok(origine) => {
            tracing::info!(
                plancher_mb = mb(plancher),
                jeu_mb = mb(m.working_set),
                libre_mb = mb(m.available),
                pc_mb = mb(totale),
                "mémoire gardée (HNH, {INTERRUPTEUR}) : plancher posé pour le jeu"
            );
            Some((Garde::new(plancher), origine))
        }
        Err(erreur) => {
            tracing::warn!(
                %erreur,
                plancher_mb = mb(plancher),
                "mémoire gardée (HNH) : Windows refuse le plancher, la partie continue sans"
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tient(jeu_mo: u64, libre_mo: u64) -> Held {
        Held {
            working_set: jeu_mo * MO,
            private: 0,
            available: libre_mo * MO,
        }
    }

    #[test]
    fn les_mots_de_l_interrupteur() {
        assert_eq!(lire(None), Some(Demande::Eteint));
        for eteint in ["", " ", "0", "off", "OFF", "false", "no"] {
            assert_eq!(lire(Some(eteint)), Some(Demande::Eteint), "{eteint:?}");
        }
        for auto in ["1", " 1 ", "on", "On", "true", "yes"] {
            assert_eq!(lire(Some(auto)), Some(Demande::Auto), "{auto:?}");
        }
        assert_eq!(lire(Some("mesure")), Some(Demande::Mesure));
        assert_eq!(lire(Some("4096")), Some(Demande::Octets(4 * GO)));
        assert_eq!(lire(Some(" 13000 ")), Some(Demande::Octets(13000 * MO)));
        // 13 : des Go écrits à la place des Mo. Rien plutôt qu'un plancher de 13 Mo.
        for faux in [
            "2",
            "13",
            "4095",
            "1048577",
            "18446744073709551615",
            "-1",
            "13Go",
        ] {
            assert_eq!(lire(Some(faux)), None, "{faux:?}");
        }
    }

    /// Un PC de 32 Go tel que Windows l'annonce ici (32 549 Mo), aux chiffres lus 180 s après
    /// l'arrivée dans le monde dans les deux parties du 28 déc. 2026.
    #[test]
    fn le_calcul_sur_un_pc_de_32_go() {
        let pc = 32549 * MO;
        // 17:13 : la mémoire libre commande (762 + 13570 - 1536).
        assert_eq!(
            calculer(Demande::Auto, pc, tient(13570, 762)),
            Ok(12796 * MO)
        );
        // 21:37 : la limite de 13 Go commande.
        assert_eq!(calculer(Demande::Auto, pc, tient(13974, 1579)), Ok(13 * GO));
        // Un jeu qui tient moins : ce qu'il tient.
        assert_eq!(
            calculer(Demande::Auto, pc, tient(9000, 6000)),
            Ok(9000 * MO)
        );
    }

    #[test]
    fn le_calcul_sur_les_autres_pc() {
        // 24 Go : la mémoire du PC moins 12 Go.
        assert_eq!(
            calculer(Demande::Auto, 24400 * MO, tient(13500, 3000)),
            Ok(12112 * MO)
        );
        // 64 Go : 13 Go suffisent.
        assert_eq!(
            calculer(Demande::Auto, 65200 * MO, tient(15000, 30000)),
            Ok(13 * GO)
        );
        // 16 Go ou moins : rien, même avec de la place.
        assert!(calculer(Demande::Auto, 16 * GO, tient(9000, 6000)).is_err());
        assert!(calculer(Demande::Auto, 16200 * MO, tient(9000, 3000)).is_err());
        // Moins de 4 Go à garder : rien.
        assert!(calculer(Demande::Auto, 32549 * MO, tient(5000, 300)).is_err());
        // Windows n'a pas répondu : rien.
        for m in [tient(0, 6000), tient(13000, 0)] {
            assert!(calculer(Demande::Auto, 32549 * MO, m).is_err());
        }
        assert!(calculer(Demande::Auto, 0, tient(13000, 6000)).is_err());
    }

    #[test]
    fn un_nombre_demande_garde_la_marge_du_pc() {
        let pc = 32549 * MO;
        assert_eq!(
            calculer(Demande::Octets(10000 * MO), pc, tient(13570, 762)),
            Ok(10000 * MO)
        );
        assert_eq!(
            calculer(Demande::Octets(20 * GO), pc, tient(13570, 762)),
            Ok(12796 * MO)
        );
        assert!(calculer(Demande::Mesure, pc, tient(13570, 762)).is_err());
    }

    /// Un regard toutes les 30 s avec cette mémoire libre ; rend chaque changement avec sa seconde.
    fn passer(garde: &mut Garde, des: u64, libres_mo: &[u64]) -> Vec<(u64, u64)> {
        let mut changes = Vec::new();
        for (i, &libre) in libres_mo.iter().enumerate() {
            let t = des + 30 * i as u64;
            if let Some(p) = garde.regarder(Duration::from_secs(t), tient(13000, libre)) {
                assert_eq!(p, garde.plancher);
                changes.push((t, p / MO));
            }
        }
        changes
    }

    #[test]
    fn le_plancher_baisse_apres_deux_minutes_sans_memoire() {
        let mut garde = Garde::new(13 * GO);
        // Un creux plus court que 2 minutes, puis un autre : rien.
        assert!(
            passer(
                &mut garde,
                0,
                &[600, 600, 600, 600, 900, 600, 600, 600, 600]
            )
            .is_empty()
        );
        // Resté bas : 1 Go toutes les 2 minutes.
        let mut garde = Garde::new(13 * GO);
        assert_eq!(
            passer(&mut garde, 0, &[600; 9]),
            [(120, 12288), (240, 11264)]
        );
        // Presque plus rien de libre : tout de suite, à chaque regard.
        let mut garde = Garde::new(13 * GO);
        assert_eq!(
            passer(&mut garde, 0, &[299, 299]),
            [(0, 12288), (30, 11264)]
        );
    }

    #[test]
    fn le_plancher_s_enleve_plutot_que_de_passer_sous_4_go() {
        let mut garde = Garde::new(5 * GO + 100 * MO);
        assert_eq!(
            passer(&mut garde, 0, &[100, 100, 100, 100]),
            [(0, 4196), (30, 0)]
        );
        // Enlevé : une baisse de plus n'a rien à faire ; la remontée repart de 4 Go.
        let haut = passer(&mut garde, 120, &[4000; 41]);
        assert_eq!(haut, [(720, 4096), (1320, 5120)]);
    }

    #[test]
    fn le_plancher_remonte_apres_dix_minutes_et_jamais_plus_haut_qu_au_depart() {
        let mut garde = Garde::new(13 * GO);
        assert_eq!(passer(&mut garde, 0, &[600; 5]), [(120, 12288)]);
        // Neuf minutes et demie au-dessus de 3 Go, un creux, puis dix minutes : une remontée.
        assert!(passer(&mut garde, 150, &[4000; 20]).is_empty());
        assert!(passer(&mut garde, 750, &[2000]).is_empty());
        assert_eq!(passer(&mut garde, 780, &[4000; 21]), [(1380, 13312)]);
        // Revenu au départ : plus rien, même longtemps.
        assert!(passer(&mut garde, 1410, &[9000; 60]).is_empty());
    }

    #[test]
    fn une_memoire_inconnue_ne_decide_rien() {
        let mut garde = Garde::new(13 * GO);
        assert!(passer(&mut garde, 0, &[600, 600, 600, 600, 0, 600, 600, 600, 600]).is_empty());
        assert_eq!(garde.plancher, 13 * GO);
    }

    /// La liste de Windows, à la main : trois programmes, le nôtre au milieu.
    #[test]
    fn le_compte_des_pages_relues_est_celui_de_notre_programme() {
        let mut liste = vec![0u8; 3 * 256];
        let mut ecrire = |ou: usize, mot: u32| {
            liste[ou..ou + 4].copy_from_slice(&mot.to_ne_bytes());
        };
        for (i, (numero, compte)) in [(4, 11), (4321, 70364), (99, 33)].into_iter().enumerate() {
            ecrire(256 * i, if i == 2 { 0 } else { 256 });
            ecrire(256 * i + 16, compte);
            ecrire(256 * i + 80, numero);
        }
        assert_eq!(relues_dans(&liste, 4321), Some(70364));
        assert_eq!(relues_dans(&liste, 99), Some(33));
        assert_eq!(relues_dans(&liste, 7), None);
        // Une liste coupée ou vide : inconnu, sans lire dehors.
        assert_eq!(relues_dans(&liste[..300], 4321), None);
        assert_eq!(relues_dans(&[], 4321), None);
    }

    #[test]
    fn windows_donne_le_compte_de_ce_programme() {
        let premier = relues().expect("Windows donne la liste des programmes");
        let second = relues().expect("et la redonne");
        assert!(second >= premier);
    }

    /// Les vrais appels, sur le programme d'essai seulement : un petit plancher, puis la remise.
    #[test]
    fn windows_accepte_le_plancher_et_la_remise() {
        let origine = Limites::lues().expect("Windows donne nos limites");
        let ferme = Limites::ferme(64 * MO, memoire_du_pc());
        ferme
            .poser()
            .expect("Windows accepte un petit plancher ferme");
        assert_eq!(Limites::lues().expect("relues"), ferme);
        let enleve = Limites::sans_plancher(origine, memoire_du_pc());
        enleve.poser().expect("Windows accepte de l'enlever");
        assert_eq!(Limites::lues().expect("relues"), enleve);
    }

    #[test]
    fn enlever_le_plancher_garde_un_plafond_large() {
        let origine = Limites { plancher: 204_800, plafond: 1_413_120, drapeaux: 10 };
        let voulu = Limites { plafond: (32549 * MO) as usize, ..origine };
        assert_eq!(Limites::sans_plancher(origine, 32549 * MO), voulu);
    }
}
