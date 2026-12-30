//! HNH, 28 déc. 2026 : les images que le DLSS génère, présentées par notre fil d'envoi
//! (`LARP_HNH_GENERATION_DERRIERE=1`, coupé par défaut).
//!
//! Avec la génération, le fil du jeu qui présente attend à chaque image que `larp-submit-ahead` ait
//! envoyé tout ce qu'il lui a donné, puis présente lui-même : 5,01 et 0,72 ms par image dans la
//! partie du 28 déc. à 13h44. Sans elle, il sait déjà confier la présentation au fil d'envoi et
//! passer à l'image suivante (`crate::queue`, `present_behind`). Ici, la même chose avec la
//! génération, mais seulement quand rien ne change : le régime établi ([`choisir`]).
//!
//! Ce que le fil du jeu garde, après avoir tout vidé comme avant : allumer, éteindre, changer de
//! nombre, refaire la chaîne d'images à une autre taille, reprendre après une pause ou après que
//! la fenêtre est passée derrière. Ce que le fil d'envoi fait : présenter avec le nombre décidé
//! pour cette image ([`avec_portee`]), même si le menu en a demandé un autre
//! depuis. Une seule présentation en vol, jamais deux : le fil du jeu attend celle d'avant, puis
//! regarde ce qu'elle a laissé, puis décide.
//!
//! Le seul réglage que le kit de NVIDIA reçoit encore du fil d'envoi est la pause d'une image qui
//! ne peut pas être générée (sans entrées ou sans caméra) : on ne le sait qu'au moment de la
//! présenter, et le kit le veut du fil qui présente. C'est le fil du jeu qui rallume.
//!
//! Une faute sur le fil d'envoi ne doit jamais arrêter le jeu, dont tous les envois passent par lui : une
//! présentation qui panique, que Windows refuse ou qui dure plus d'une seconde coupe la pièce pour la partie
//! ([`confiee`], [`refusee`]), et le fil du jeu présente les suivantes comme avant. Ce qui touche à la chaîne
//! d'images (sa taille, la sortie du plein écran) lui reste, même décidé pendant qu'une image est en vol.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::hnh_essais::{Essai, allume, prevu};

/// Où en est la génération quand le fil du jeu présente, la présentation d'avant étant faite
/// ([`crate::dlssfg::regime`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Regime {
    /// Les images que le DLSS doit générer pour chacune du jeu, telles que demandées en ce moment ;
    /// 0 : aucune, ou un autre générateur.
    pub(crate) demande: u32,
    /// Celles qui servent depuis la dernière image, et ce que la couche en dit à ses autres fils.
    pub(crate) sert: u32,
    pub(crate) annonce: u32,
    /// Le générateur en marche est le DLSS.
    pub(crate) dlss: bool,
    /// Ce que le kit a reçu en dernier : allumé, avec tant d'images ; rien s'il est éteint ou en
    /// pause.
    pub(crate) donne: Option<u32>,
    /// Une de ses dernières réponses dit qu'il a montré plus d'une image pour une du jeu.
    pub(crate) montre: bool,
    /// La fenêtre du jeu était devant à la dernière image.
    pub(crate) devant: bool,
}

/// Pourquoi le fil du jeu présente lui-même.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Cause {
    /// Aucune image générée n'est demandée, et aucune ne sert.
    Eteinte = 0,
    /// La génération s'allume, s'éteint ou change de nombre.
    Changement = 1,
    /// Le kit est en pause, ou éteint pour une autre taille ou une reprise : à rallumer.
    Pause = 2,
    /// Il n'a pas encore montré d'image générée depuis une coupure, ou il n'en montre plus.
    Silence = 3,
    /// La fenêtre n'est pas devant, ou ne l'était pas ; ou Windows vient d'y toucher, ou elle est au fil du jeu.
    Fenetre = 4,
    /// La chaîne d'images est à faire, ou à refaire à une autre taille ou dans un autre format.
    Taille = 5,
    /// Un autre mode est en marche : Intel, Frame Warp, la sortie Vulkan, le rendu neuronal.
    Autre = 6,
}

const CAUSES: usize = 7;
const NOMS: [&str; CAUSES] = [
    "éteinte",
    "changement",
    "pause",
    "silence du kit",
    "fenêtre derrière",
    "autre taille",
    "autre mode",
];

/// `LARP_HNH_GENERATION_DERRIERE=1`.
fn demandee() -> bool {
    static DEMANDEE: OnceLock<bool> = OnceLock::new();
    *DEMANDEE.get_or_init(|| {
        std::env::var("LARP_HNH_GENERATION_DERRIERE")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// Elle peut servir pendant cette partie : les entrées de la génération passent par la même file que
/// les présentations.
pub(crate) fn prevue() -> bool {
    (demandee() || prevu(Essai::PresenteFg)) && possible()
}

/// Les envois du jeu partent déjà de `larp-submit-ahead` (`LARP_SUBMIT_AHEAD=1` et
/// `LARP_HNH_DEUX_ETAGES`) : sans cela, rien à lui confier. Demandé seulement si la pièce peut servir.
fn possible() -> bool {
    static POSSIBLE: OnceLock<bool> = OnceLock::new();
    *POSSIBLE.get_or_init(|| {
        let envoi = crate::deuxetages::envoi();
        if envoi {
            tracing::info!(
                "génération derrière (HNH, LARP_HNH_GENERATION_DERRIERE) : avec la génération du DLSS en régime établi, \
                 larp-submit-ahead présente et le fil du jeu passe à l'image suivante"
            );
        } else {
            tracing::warn!(
                "génération derrière (HNH, LARP_HNH_GENERATION_DERRIERE) : il faut LARP_SUBMIT_AHEAD=1 et \
                 LARP_HNH_DEUX_ETAGES=1 ; coupé, le fil du jeu présente comme avant"
            );
        }
        envoi
    })
}

/// Elle s'est coupée pour le reste de la partie ([`Garde`], [`confiee`], [`refusee`]).
static COUPEE: AtomicBool = AtomicBool::new(false);

/// Coupée pour le reste de la partie, dit une fois : le fil du jeu présente la prochaine image comme avant.
fn couper(pourquoi: &str) {
    if !COUPEE.swap(true, Relaxed) {
        crate::hnh_essais::couper(1 << Essai::PresenteFg as u32, pourquoi);
        tracing::warn!(
            "génération derrière (HNH) : {pourquoi} ; coupé pour le reste de la partie, le fil du jeu présente comme avant"
        );
    }
}

/// Elle sert en ce moment.
pub(crate) fn allumee() -> bool {
    (demandee() || allume(Essai::PresenteFg)) && possible() && !COUPEE.load(Relaxed)
}

thread_local! {
    /// Le nombre d'images à générer pour celle que ce fil présente ; rien partout ailleurs.
    static PORTEE: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Le nombre décidé pour l'image que ce fil présente, s'il présente pour le fil du jeu.
pub(crate) fn portee() -> Option<u32> {
    PORTEE.get()
}

/// `presenter` présente une image avec le nombre décidé pour elle, même si le menu en a demandé un
/// autre depuis ; `None` : ce qui est demandé en ce moment, comme toujours.
pub(crate) fn avec_portee<R>(portee: Option<u32>, presenter: impl FnOnce() -> R) -> R {
    /// Rend le nombre d'avant, même si la présentation panique.
    struct Avant(Option<u32>);
    impl Drop for Avant {
        fn drop(&mut self) {
            PORTEE.set(self.0);
        }
    }
    let _avant = Avant(PORTEE.replace(portee));
    presenter()
}

/// Une présentation du fil d'envoi plus longue que cela est une panne : tous les envois du jeu attendent derrière.
const LONGUE: Duration = Duration::from_secs(1);

/// Ce que `larp-submit-ahead` fait d'une image : `presenter`, avec le nombre décidé pour elle. Une faute coupe la
/// pièce ; si c'est une panique, l'image n'est pas montrée et le jeu continue, là où ce fil arrêterait le programme.
/// Une image que [`decider`] n'a pas confiée (`None`) est présentée comme toujours.
pub(crate) fn confiee(
    portee: Option<u32>,
    presenter: impl FnOnce() -> Option<bool>,
) -> Option<bool> {
    if portee.is_none() {
        return presenter();
    }
    let (fait, faute) = surveiller(LONGUE, || avec_portee(portee, presenter));
    if let Some(faute) = faute {
        couper(faute);
    }
    fait
}

/// Ce que `presenter` a montré, et la faute qui doit couper la pièce : une panique, qui s'arrête ici, ou `longue`
/// dépassée.
fn surveiller(
    longue: Duration,
    presenter: impl FnOnce() -> Option<bool>,
) -> (Option<bool>, Option<&'static str>) {
    let debut = Instant::now();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(presenter)) {
        Err(_) => (None, Some("une présentation a paniqué sur le fil d'envoi (le journal des pannes dit où)")),
        Ok(fait) if debut.elapsed() >= longue => {
            (fait, Some("une présentation du fil d'envoi a duré plus d'une seconde"))
        }
        Ok(fait) => (fait, None),
    }
}

/// Windows ou le kit refuse un `Present` : si c'est celui d'une image confiée, la pièce se coupe.
pub(crate) fn refusee() {
    if portee().is_some() {
        couper("une présentation du fil d'envoi a été refusée");
    }
}

/// Le fil du jeu présente `image`, la présentation d'avant étant faite : le nombre d'images à
/// générer si `larp-submit-ahead` peut la présenter, sinon rien (le fil du jeu la présente).
pub(crate) fn decider(image: &crate::resource::HostTexture) -> Option<u32> {
    // La présentation d'avant vient peut-être de la couper, après qu'[`allumee`] a été lu.
    if COUPEE.load(Relaxed) {
        return None;
    }
    let autre = crate::xefg::on()
        || crate::xefg::presents()
        || crate::framewarp::active()
        || crate::streamline::c23::requested()
        || crate::dlss::nr::epoch() != 0;
    let choix = choisir(&crate::dlssfg::regime(), autre, || {
        crate::host::host().ok_or(Cause::Taille)?.chaine_prete(image)
    });
    noter(choix);
    choix.ok()
}

/// Le régime est établi : tout ce qui sert est ce qui est demandé, et le kit le montre. `chaine`
/// (la chaîne d'images convient, la fenêtre est devant) n'est demandé que si tout le reste va.
fn choisir(
    r: &Regime,
    autre: bool,
    chaine: impl FnOnce() -> Result<(), Cause>,
) -> Result<u32, Cause> {
    if r.demande == 0 && r.sert == 0 {
        return Err(Cause::Eteinte);
    }
    if autre {
        return Err(Cause::Autre);
    }
    if !r.dlss || r.demande != r.sert || r.annonce != r.sert {
        return Err(Cause::Changement);
    }
    if r.donne != Some(r.sert) {
        return Err(Cause::Pause);
    }
    if !r.montre {
        return Err(Cause::Silence);
    }
    if !r.devant {
        return Err(Cause::Fenetre);
    }
    chaine()?;
    Ok(r.sert)
}

/// Les images entre deux lignes du journal, et celles sur lesquelles [`Garde`] compte.
const LIGNE: u32 = 600;
/// Les fois où le kit peut se taire juste après une image du fil d'envoi, sur [`LIGNE`] images : une
/// coupure de caméra le fait aussi, mais jamais toutes les vingt images.
const SILENCES: u32 = 30;

/// Ce qui s'est passé depuis la dernière ligne, et si la génération supporte qu'on présente ainsi.
struct Garde {
    /// La dernière image est partie du fil d'envoi.
    derriere: bool,
    images: u32,
    silences: u32,
    confiees: u32,
    gardees: [u32; CAUSES],
}

/// Ce que [`Garde::voir`] demande de dire.
#[derive(Debug, PartialEq, Eq)]
enum Dire {
    Rien,
    Ligne(String),
    /// Le kit se tait trop souvent derrière nous : à couper pour la partie.
    Couper,
}

impl Garde {
    const fn neuve(derriere: bool) -> Self {
        Self { derriere, images: 0, silences: 0, confiees: 0, gardees: [0; CAUSES] }
    }

    fn voir(&mut self, choix: Result<u32, Cause>) -> Dire {
        let avant = std::mem::replace(&mut self.derriere, choix.is_ok());
        match choix {
            Err(Cause::Eteinte) => return Dire::Rien,
            Ok(_) => self.confiees += 1,
            Err(cause) => {
                self.gardees[cause as usize] += 1;
                self.silences += u32::from(avant && cause == Cause::Silence);
            }
        }
        self.images += 1;
        if self.silences > SILENCES {
            return Dire::Couper;
        }
        if self.images < LIGNE {
            return Dire::Rien;
        }
        let phrase = self.phrase();
        *self = Self::neuve(self.derriere);
        Dire::Ligne(phrase)
    }

    fn phrase(&self) -> String {
        let mut phrase = format!("sur {} images, {} présentées par le fil d'envoi", self.images, self.confiees);
        for (nom, n) in NOMS.iter().zip(self.gardees).filter(|&(_, n)| n != 0) {
            phrase.push_str(&format!(" ; {nom} : {n}"));
        }
        phrase
    }
}

fn noter(choix: Result<u32, Cause>) {
    static GARDE: Mutex<Garde> = Mutex::new(Garde::neuve(false));
    static PREMIERE: AtomicU64 = AtomicU64::new(0);
    let dire = GARDE.lock().unwrap_or_else(|e| e.into_inner()).voir(choix);
    if let Ok(generees) = choix
        && PREMIERE.fetch_add(1, Relaxed) == 0
    {
        tracing::info!(generees, "génération derrière (HNH) : première image présentée par le fil d'envoi");
    }
    match dire {
        Dire::Rien => {}
        Dire::Ligne(phrase) => tracing::info!("génération derrière (HNH) : {phrase}"),
        Dire::Couper => couper(&format!(
            "le kit de NVIDIA ne montre plus d'images générées juste après nos présentations, plus de {SILENCES} fois en \
             moins de {LIGNE} images"
        )),
    }
}

/// Le kit de NVIDIA ne promet pas que ses jetons d'image se prennent de plusieurs fils à la fois, et le
/// fil d'envoi en demande maintenant aussi : un à la fois. Rien quand l'interrupteur est coupé.
pub(crate) fn un_jeton_a_la_fois() -> Option<MutexGuard<'static, ()>> {
    static JETON: Mutex<()> = Mutex::new(());
    prevue().then(|| JETON.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Deux images générées, rien ne change.
    const ETABLI: Regime =
        Regime { demande: 2, sert: 2, annonce: 2, dlss: true, donne: Some(2), montre: true, devant: true };

    fn pret() -> Result<(), Cause> {
        Ok(())
    }

    /// Sans la variable, rien n'est demandé : aucun verrou, aucune image confiée.
    #[test]
    fn coupee_par_defaut() {
        if std::env::var_os("LARP_HNH_GENERATION_DERRIERE").is_none() {
            assert!(!prevue());
            assert!(!allumee());
            assert!(un_jeton_a_la_fois().is_none());
        }
    }

    /// Un seul écart au régime établi, et le fil du jeu garde la présentation ; la chaîne d'images
    /// n'est pas regardée pour rien.
    #[test]
    fn seul_le_regime_etabli_passe_derriere() {
        assert_eq!(choisir(&ETABLI, false, pret), Ok(2));
        for n in 1..=3 {
            let r = Regime { demande: n, sert: n, annonce: n, donne: Some(n), ..ETABLI };
            assert_eq!(choisir(&r, false, pret), Ok(n));
        }
        let cas = [
            (Regime { demande: 0, sert: 0, annonce: 0, ..ETABLI }, Cause::Eteinte),
            (Regime::default(), Cause::Eteinte),
            (Regime { demande: 0, ..ETABLI }, Cause::Changement),
            (Regime { demande: 3, ..ETABLI }, Cause::Changement),
            (Regime { sert: 0, annonce: 0, dlss: false, donne: None, ..ETABLI }, Cause::Changement),
            (Regime { annonce: 1, ..ETABLI }, Cause::Changement),
            (Regime { dlss: false, ..ETABLI }, Cause::Changement),
            (Regime { donne: None, ..ETABLI }, Cause::Pause),
            (Regime { donne: Some(1), ..ETABLI }, Cause::Pause),
            (Regime { montre: false, ..ETABLI }, Cause::Silence),
            (Regime { devant: false, ..ETABLI }, Cause::Fenetre),
        ];
        for (r, cause) in cas {
            let jamais = || -> Result<(), Cause> { panic!("la chaîne n'a pas à être regardée : {r:?}") };
            assert_eq!(choisir(&r, false, jamais), Err(cause), "{r:?}");
        }
        assert_eq!(choisir(&ETABLI, true, || panic!("un autre mode suffit")), Err(Cause::Autre));
        for cause in [Cause::Taille, Cause::Fenetre] {
            assert_eq!(choisir(&ETABLI, false, || Err(cause)), Err(cause));
        }
    }

    /// Le kit et la chaîne d'images, comme la couche s'en sert, pour rejouer des parties entières.
    #[derive(Default)]
    struct Kit {
        sert: u32,
        donne: Option<u32>,
        montre: bool,
        taille: u32,
        /// Ce que le fil d'envoi lui a donné comme réglages : la pause seulement.
        pauses_derriere: u32,
        /// Les images présentées, dans l'ordre : numéro, générées, par le fil d'envoi.
        montrees: Vec<(u32, u32, bool)>,
    }

    impl Kit {
        fn regime(&self, demande: u32) -> Regime {
            Regime {
                demande,
                sert: self.sert,
                annonce: self.sert,
                dlss: self.sert != 0,
                donne: self.donne,
                montre: self.montre,
                devant: true,
            }
        }

        /// Présente l'image `n` avec `voulues` images générées ; `entrees` : elle peut l'être.
        fn presenter(&mut self, n: u32, voulues: u32, taille: u32, entrees: bool, derriere: bool) {
            if derriere {
                assert_eq!(taille, self.taille, "image {n} : la chaîne d'images refaite par le fil d'envoi");
                assert_eq!(voulues, self.sert, "image {n} : un autre nombre pris par le fil d'envoi");
            }
            if taille != self.taille {
                self.taille = taille;
                (self.donne, self.montre) = (None, false);
            }
            self.sert = voulues;
            let donne = (voulues != 0 && entrees).then_some(voulues);
            if donne != self.donne {
                assert!(!derriere || donne.is_none(), "image {n} : allumée par le fil d'envoi");
                self.pauses_derriere += u32::from(derriere);
            }
            // Le kit répond pour l'image d'avant : la première après un changement ne dit rien.
            self.montre = donne.is_some() && donne == self.donne;
            self.donne = donne;
            self.montrees.push((n, donne.unwrap_or(0), derriere));
        }
    }

    /// Une partie : le menu change d'avis pendant qu'une présentation est en vol, la taille change, des
    /// images n'ont pas d'entrées. Le fil d'envoi n'allume jamais, ne change jamais le nombre, ne refait
    /// jamais la chaîne ; tout sort dans l'ordre, avec une seule présentation en vol.
    #[test]
    fn une_partie_ou_tout_change() {
        /// Ce que le fil du jeu a mis dans la file : l'image, avec le nombre décidé pour elle.
        type EnVol = (u32, u32, u32, bool);
        for retard in [false, true] {
            let mut kit = Kit { taille: 1440, ..Kit::default() };
            let mut file: VecDeque<EnVol> = VecDeque::new();
            let faire = |kit: &mut Kit, file: &mut VecDeque<EnVol>| {
                while let Some((n, voulues, taille, entrees)) = file.pop_front() {
                    kit.presenter(n, voulues, taille, entrees, true);
                }
            };
            for n in 0..400u32 {
                // Le menu : éteint, ×3, ×2, éteint, ×4. Il change au milieu d'une présentation en vol.
                let demande = [0, 2, 1, 0, 3][(n / 80) as usize];
                let taille = if (150..170).contains(&n) { 1080 } else { 1440 };
                let entrees = !(n % 37 == 5 || (340..350).contains(&n));
                if !retard {
                    faire(&mut kit, &mut file);
                }
                // Le fil du jeu présente : celle d'avant d'abord.
                assert!(file.len() <= 1, "une seule en vol");
                faire(&mut kit, &mut file);
                let chaine = || if taille == kit.taille { Ok(()) } else { Err(Cause::Taille) };
                match choisir(&kit.regime(demande), false, chaine) {
                    Ok(voulues) => file.push_back((n, voulues, taille, entrees)),
                    Err(_) => kit.presenter(n, demande, taille, entrees, false),
                }
            }
            faire(&mut kit, &mut file);
            assert!(kit.montrees.iter().map(|m| m.0).eq(0..400u32), "chaque image une fois, dans l'ordre");
            for &(n, generees, derriere) in &kit.montrees {
                let demande = [0, 2, 1, 0, 3][(n / 80) as usize];
                assert!(generees == 0 || generees == demande, "image {n} : {generees} pour {demande}");
                assert!(!derriere || demande != 0, "image {n} : sans génération, rien ne change");
            }
            let derriere = kit.montrees.iter().filter(|m| m.2).count();
            assert!(derriere > 150, "le régime établi est la règle : {derriere}");
            assert!(kit.pauses_derriere > 0, "les images sans entrées sont bien passées par là");
        }
    }

    /// Le nombre porté ne vaut que pour l'image présentée, sur le fil qui la présente.
    #[test]
    fn le_nombre_porte_ne_sort_pas_de_son_image() {
        assert_eq!(portee(), None);
        let dedans = avec_portee(Some(2), || (portee(), std::thread::spawn(portee).join().unwrap()));
        assert_eq!(dedans, (Some(2), None));
        assert_eq!(portee(), None);
        assert_eq!(avec_portee(None, portee), None);
        // C'est ce que la génération croit demandé, quoi que dise le menu.
        if !crate::xefg::on() {
            assert!(avec_portee(Some(2), crate::dlssfg::dlss_wanted));
            assert!(!avec_portee(Some(0), crate::dlssfg::dlss_wanted));
        }
    }

    /// Une présentation qui panique ne sort pas du fil d'envoi : l'image n'est pas montrée, la faute est dite, et le
    /// nombre porté est rendu. Une présentation trop longue est montrée, et dite aussi.
    #[test]
    fn une_faute_du_fil_d_envoi_ne_sort_pas() {
        let (fait, faute) =
            surveiller(LONGUE, || avec_portee(Some(2), || panic!("essai : une présentation panique")));
        assert_eq!(fait, None);
        assert!(faute.is_some_and(|f| f.contains("paniqué")), "{faute:?}");
        assert_eq!(portee(), None, "le nombre porté est rendu");
        assert_eq!(surveiller(LONGUE, || Some(false)), (Some(false), None));
        let (fait, faute) = surveiller(Duration::ZERO, || Some(true));
        assert_eq!(fait, Some(true));
        assert!(faute.is_some_and(|f| f.contains("seconde")), "{faute:?}");
        // Hors d'une image confiée, un refus ne coupe rien, et rien n'est surveillé.
        refusee();
        assert_eq!(confiee(None, || Some(true)), Some(true));
        assert!(!COUPEE.load(Relaxed));
    }

    /// Des coupures de caméra ne coupent rien ; un kit qui se tait dès qu'on présente derrière, si.
    #[test]
    fn un_kit_qui_se_tait_derriere_coupe_l_essai() {
        let mut garde = Garde::neuve(false);
        let mut lignes = 0;
        for n in 0..6_000u32 {
            // Une coupure toutes les 40 images, deux images sans réponse chaque fois.
            let choix = if n % 40 < 2 { Err(Cause::Silence) } else { Ok(2) };
            match garde.voir(choix) {
                Dire::Couper => panic!("coupé à l'image {n}"),
                Dire::Ligne(phrase) => {
                    lignes += 1;
                    assert_eq!(phrase, "sur 600 images, 570 présentées par le fil d'envoi ; silence du kit : 30");
                }
                Dire::Rien => {}
            }
        }
        assert_eq!(lignes, 10);
        let mut garde = Garde::neuve(false);
        let coupee = (0..600u32).find(|n| garde.voir(if n % 2 == 0 { Ok(1) } else { Err(Cause::Silence) }) == Dire::Couper);
        assert_eq!(coupee, Some(2 * SILENCES + 1));
        // Le silence d'images que le fil du jeu a présentées lui-même ne compte pas.
        let mut garde = Garde::neuve(false);
        assert!((0..599).all(|_| garde.voir(Err(Cause::Silence)) == Dire::Rien));
        // Sans génération, rien n'est compté.
        let mut garde = Garde::neuve(false);
        assert!((0..2_000).all(|_| garde.voir(Err(Cause::Eteinte)) == Dire::Rien));
        assert_eq!(garde.images, 0);
    }
}
