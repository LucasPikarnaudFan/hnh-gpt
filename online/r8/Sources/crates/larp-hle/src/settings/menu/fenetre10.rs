//! HNH, 29 déc. 2026 : les réglages (F10) dans la même fenêtre que le menu de mods (F4), dessinée par
//! `larp_gpu::overlay::hnh_fenetre`.
//!
//! Un adaptateur, rien d'autre : les lignes viennent de la table des réglages et de celle des commandes, chaque changement passe
//! par `change` et `apply_control_choice` comme dans l'ancien panneau. Un réglage neuf n'a rien à écrire ici : sa forme (case,
//! curseur, liste) se déduit de ses choix, et sa page de sa clé. `LARP_HNH_F10=ancien` rend l'ancien panneau, qui revient aussi
//! tout seul si la fenêtre ne peut pas se montrer.
//!
//! Fermé, il coûte la lecture d'un nombre à chaque relevé des touches.

pub(super) mod textes;

use std::fmt::Write as _;
use std::sync::OnceLock;

use larp_gpu::overlay::hnh_fenetre::reglages as fenetre;

use super::*;
use crate::modules::gameinput::hnh_fenetre as souris;
use crate::settings::{Opt, ours, ours_status};

/// Le joueur s'est arrêté sur une valeur : elle s'enregistre. Un curseur qu'on glisse n'écrit donc le fichier qu'une fois.
const ARRET: Duration = Duration::from_millis(250);
/// La fenêtre sait que le jeu la lit toujours.
const BATTEMENT: Duration = Duration::from_millis(500);
/// Ce que le menu dit d'un réglage se relit au moins si souvent.
const RELECTURE: Duration = Duration::from_secs(1);
/// Une phrase reste à lire ce temps.
const PHRASE: Duration = Duration::from_secs(8);
/// Remettre toutes les touches demande deux appuis, l'un après l'autre.
const CONFIRMER: Duration = Duration::from_secs(5);

const TOUT_REMETTRE: &str = "ResetDefaults";

/// Les touches de la fenêtre, et l'action de l'ancien panneau : clavier et manette y arrivent ensemble.
const TOUCHES: [(u32, u8); 8] =
    [(UP, 0x26), (DOWN, 0x28), (LEFT, 0x25), (RIGHT, 0x27), (CONFIRM, 0x0D), (BACK, 0x1B), (PREV_PAGE, 0x21), (NEXT_PAGE, 0x22)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quoi {
    /// Son rang dans `State::opts`.
    Reglage(usize),
    /// Son rang dans `control_rows()`.
    Commande(usize),
}

/// Les valeurs que la fenêtre montre pour une rangée, dans son ordre à elle : 0 le défaut, puis les choix de la table.
#[derive(Debug)]
struct Rangs {
    id: String,
    quoi: Quoi,
    index: Vec<usize>,
}

/// Une valeur choisie, pas encore enregistrée.
#[derive(Clone, Copy, Debug)]
struct Attente {
    quoi: Quoi,
    index: usize,
    depuis: Instant,
    /// Le moteur la montre déjà.
    apercu: bool,
}

#[derive(Default)]
pub(super) struct F10 {
    ouverte: bool,
    /// Elle n'a pas pu s'ouvrir : l'ancien panneau, jusqu'à la fin de la partie.
    refusee: bool,
    francais: bool,
    /// Le dernier ordre fait.
    fait: u32,
    rangs: Vec<Rangs>,
    attente: Option<Attente>,
    /// Numéro, ton, phrase, et quand.
    message: Option<(u32, &'static str, String, Instant)>,
    numero: u32,
    /// La touche en train d'être choisie, et une remise à zéro demandée une fois.
    capture: Option<usize>,
    confirmer: Option<Instant>,
    /// Les touches du clavier déjà enfoncées ; `None` à l'ouverture.
    tenues: Option<Vec<u8>>,
    encore: u32,
    visee: Option<String>,
    ecrite: Option<Instant>,
    battement: Option<Instant>,
    /// Relevés avant de demander à Windows le bon pointeur.
    pointeur: u8,
}

/// Le nouveau F10, sauf demande contraire. Les essais de l'ancien panneau continuent de le voir.
fn neuf() -> bool {
    static NEUF: OnceLock<bool> = OnceLock::new();
    *NEUF.get_or_init(|| !cfg!(test) && !std::env::var("LARP_HNH_F10").is_ok_and(|v| v.trim().eq_ignore_ascii_case("ancien")))
}

/// La langue : celle que le launcher donne, sinon celle du menu de mods, sinon le français.
fn francais() -> bool {
    match std::env::var("LARP_HNH_LANGUE") {
        Ok(l) if l.trim().eq_ignore_ascii_case("en") => false,
        Ok(l) if l.trim().eq_ignore_ascii_case("fr") => true,
        _ => !fenetre::anglais(),
    }
}

/// À chaque relevé des touches, pendant le choix d'une touche aussi : le pointeur, et le signe de vie.
pub(super) fn releve(s: &mut State) {
    let f = &mut s.menu.f10;
    if f.pointeur > 0 {
        f.pointeur -= 1;
        if f.pointeur == 0 {
            souris::revoir_le_pointeur();
        }
    }
    if f.ouverte && f.battement.is_none_or(|t| t.elapsed() >= BATTEMENT) {
        f.battement = Some(Instant::now());
        fenetre::montrer("B");
    }
}

/// Le menu tel qu'il est, dans la fenêtre ; faux : l'ancien panneau.
pub(super) fn montrer(s: &mut State) -> bool {
    if !neuf() || s.menu.f10.refusee {
        return false;
    }
    if !s.menu.f10.ouverte {
        s.menu.f10.francais = francais();
    }
    s.menu.limiter_seen = advisor::generation();
    noter(s);
    let texte = ecrire(s);
    let f = &mut s.menu.f10;
    f.ecrite = Some(Instant::now());
    if f.ouverte {
        fenetre::montrer(&texte);
        return true;
    }
    if !fenetre::ouvrir(&texte) {
        f.refusee = true;
        return false;
    }
    (f.ouverte, f.tenues, f.pointeur, f.battement) = (true, None, 3, f.ecrite);
    souris::au_milieu();
    true
}

/// Le F10 se ferme : ce qui était en train d'être choisi est gardé.
pub(super) fn fermer(s: &mut State) {
    if !std::mem::take(&mut s.menu.f10.ouverte) {
        return;
    }
    for ligne in fenetre::fermer() {
        ordre(s, &ligne);
    }
    poser(s);
    let f = &mut s.menu.f10;
    (f.message, f.capture, f.confirmer, f.pointeur) = (None, None, None, 3);
}

/// Ce que le joueur a fait depuis le dernier relevé ; faux : l'ancien panneau est là.
pub(super) fn agir(s: &mut State, act: u32, pressed: u32, raw_vks: &[u8]) -> bool {
    if !s.menu.f10.ouverte {
        return false;
    }
    let f = &mut s.menu.f10;
    for (action, touche) in TOUCHES {
        if act & action != 0 {
            f.encore = if pressed & action != 0 { 0 } else { f.encore + 1 };
            fenetre::touche(touche, f.encore);
        }
    }
    // Les autres (Début, Fin, une lettre dans une longue liste) : une fois par appui.
    let avant = f.tenues.replace(raw_vks.to_vec());
    for &v in raw_vks.iter().filter(|&&v| avant.as_ref().is_some_and(|a| !a.contains(&v)) && seule(v)) {
        fenetre::touche(v, 0);
    }
    let mut change = false;
    for ligne in fenetre::ordres() {
        if ligne == fenetre::PANNE {
            (s.menu.f10.ouverte, s.menu.f10.refusee) = (false, true);
            poser(s);
            show(s);
            return true;
        }
        if ordre(s, &ligne) {
            close_with(s, BACK_SOURCES);
            return true;
        }
        change = true;
    }
    if s.menu.f10.attente.is_some_and(|a| a.depuis.elapsed() >= ARRET) {
        poser(s);
        change = true;
    }
    let visee = fenetre::visee();
    let f = &mut s.menu.f10;
    if f.visee != visee {
        // Une phrase sur l'ancien réglage ne dit rien du nouveau.
        f.message = f.message.take().filter(|_| f.visee.is_none() || f.capture.is_some());
        (f.visee, change) = (visee, true);
    }
    if f.message.as_ref().is_some_and(|m| m.3.elapsed() >= PHRASE) {
        (f.message, change) = (None, true);
    }
    if change || s.menu.limiter_seen != advisor::generation() || s.menu.f10.ecrite.is_none_or(|t| t.elapsed() >= RELECTURE) {
        show(s);
    }
    true
}

/// Une touche que [`TOUCHES`] ne donne pas déjà, et qui n'est pas à F10, à F7, à la souris ou à Maj, Ctrl et Alt.
fn seule(v: u8) -> bool {
    !matches!(v, 0..=0x07 | 0x09 | 0x0D | 0x10..=0x12 | 0x1B | 0x21 | 0x22 | 0x25..=0x28 | 0x76 | 0x79 | 0xA0..=0xA5)
}

fn dire(s: &mut State, ton: &'static str, phrase: String) {
    let f = &mut s.menu.f10;
    f.numero = f.numero.wrapping_add(1).max(1);
    f.message = Some((f.numero, ton, phrase, Instant::now()));
}

/// Un ordre de la fenêtre ; vrai : elle demande à se fermer.
fn ordre(s: &mut State, ligne: &str) -> bool {
    let mut champs = ligne.split('\t');
    let numero = champs.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    s.menu.f10.fait = numero;
    match (champs.next(), champs.next(), champs.next()) {
        (Some("ferme"), ..) => return true,
        (Some("regler"), Some(id), Some(v)) => regler(s, id, v.parse().unwrap_or(0.0)),
        (Some("agir"), Some(id), _) => appuyer(s, id),
        _ => {}
    }
    false
}

/// La fenêtre donne la valeur de rang `v` à `id`.
fn regler(s: &mut State, id: &str, v: f64) {
    let Some(r) = s.menu.f10.rangs.iter().find(|r| r.id == id) else { return };
    let (quoi, Some(&index)) = (r.quoi, r.index.get(v as usize)) else { return };
    if s.menu.f10.attente.is_some_and(|a| a.quoi != quoi) {
        poser(s);
    }
    s.menu.f10.message = None;
    let (tout_de_suite, apercu) = match quoi {
        Quoi::Reglage(o) => {
            let opt = &s.opts[o];
            if opt.env.is_some() {
                return;
            }
            let forme = forme(opt).0;
            // Un curseur du moteur se voit pendant qu'on le glisse, comme la netteté et le champ de vision de l'ancien panneau.
            let apercu = forme == Forme::Crans && en_direct(opt, s.live);
            if apercu {
                ours(opt.def.target, pick(index).map(|i| opt.def.choices[i].value));
            }
            (forme == Forme::Bascule, apercu)
        }
        Quoi::Commande(c) => (control_rows().get(c).is_some_and(|&r| est_une_case(r)), false),
    };
    s.menu.f10.attente = Some(Attente { quoi, index, depuis: Instant::now(), apercu });
    if tout_de_suite {
        poser(s);
    }
}

/// Un bouton, ou le petit bouton « Défaut » d'une rangée (`id@`).
fn appuyer(s: &mut State, id: &str) {
    let fr = s.menu.f10.francais;
    if id != TOUT_REMETTRE {
        s.menu.f10.confirmer = None;
    }
    if let Some(id) = id.strip_suffix('@') {
        if let Some(Quoi::Reglage(o)) = s.menu.f10.rangs.iter().find(|r| r.id == id).map(|r| r.quoi) {
            poser(s);
            s.menu.f10.attente = Some(Attente { quoi: Quoi::Reglage(o), index: 0, depuis: Instant::now(), apercu: false });
            poser(s);
        }
        return;
    }
    poser(s);
    if !mnk::enabled() {
        dire(s, "non", textes::dit(("La souris et le clavier sont coupés dans bindings.ini.", "Mouse and keyboard are off in bindings.ini."), fr).into());
        return;
    }
    if id == TOUT_REMETTRE {
        if s.menu.f10.confirmer.take().is_some_and(|t| t.elapsed() < CONFIRMER) {
            let (ton, mots) = match mnk::reset_defaults() {
                Ok(_) => ("ok", ("Toutes les touches sont comme au début.", "All keys are back to their defaults.")),
                Err(_) => ("non", ("Impossible d'écrire bindings.ini.", "bindings.ini could not be written.")),
            };
            dire(s, ton, textes::dit(mots, fr).into());
        } else {
            s.menu.f10.confirmer = Some(Instant::now());
            dire(s, "info", textes::dit(("Appuie encore une fois pour tout remettre comme au début.", "Press once more to put everything back."), fr).into());
        }
    } else if let Some(i) = mnk::CONTROLS.iter().position(|c| id.strip_prefix("touche.") == Some(c.key)) {
        s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true, ignored: Vec::new() });
        s.menu.f10.capture = Some(i);
        dire(s, "info", textes::dit(("Appuie sur la nouvelle touche. Échap annule, Suppr l'enlève.", "Press the new key. Esc cancels, Delete clears it."), fr).into());
    }
}

/// Enregistre la valeur choisie, par le même chemin que l'ancien panneau.
fn poser(s: &mut State) {
    let Some(a) = s.menu.f10.attente.take() else { return };
    let fr = s.menu.f10.francais;
    s.menu.note = None;
    match a.quoi {
        Quoi::Commande(c) => {
            let Some(&row) = control_rows().get(c) else { return };
            if a.index == control_current_idx(row) {
                return;
            }
            apply_control_choice(s, row, a.index);
            if s.menu.note.take().is_some_and(|n| n.starts_with("Could not")) {
                dire(s, "non", textes::dit(("Impossible d'écrire bindings.ini.", "bindings.ini could not be written."), fr).into());
            } else {
                let id = format!("{row:?}");
                let (nom, _) = commande(&id, row, fr);
                let suite = if au_demarrage(row) { textes::dit((", au prochain démarrage du jeu", ", at the next start of the game"), fr) } else { "" };
                dire(s, "ok", format!("{nom} : {}{suite}.", textes::reponse(&id, &control_choice_text(row, a.index), fr)));
            }
        }
        Quoi::Reglage(o) => {
            let to = pick(a.index);
            let rendre = |s: &State| {
                if a.apercu {
                    ours(s.opts[o].def.target, s.opts[o].written());
                }
            };
            if s.opts[o].wanted == to {
                rendre(s);
                return;
            }
            if let Err(why) = c21::validate(s, o, to) {
                rendre(s);
                dire(s, "non", textes::etat(why, fr));
                return;
            }
            if hidden(s.opts[o].def, a.index) {
                rendre(s);
                return;
            }
            change(s, o, to);
            if s.menu.note.take().is_some() {
                rendre(s);
                dire(s, "non", textes::dit(("Impossible d'écrire settings.ini : rien n'a changé.", "settings.ini could not be written: nothing changed."), fr).into());
                return;
            }
            let opt = &s.opts[o];
            let suite = match opt.when(s.live) {
                When::Now => "",
                When::Reset => textes::dit((", l'image se recharge", ", the picture reloads"), fr),
                When::Start(_) => textes::dit((", au prochain démarrage du jeu", ", at the next start of the game"), fr),
            };
            let phrase = format!("{} : {}{suite}.", textes::nom(opt.def, fr), textes::valeur(opt.def, &c21::value(opt, to), fr));
            dire(s, "ok", phrase);
        }
    }
}

/// Le choix d'une touche vient de finir (`poll`) : sa phrase anglaise, dite dans la langue de la fenêtre.
fn noter(s: &mut State) {
    let Some(note) = s.menu.note.take() else { return };
    let fr = s.menu.f10.francais;
    let Some(m) = s.menu.f10.capture.take().and_then(|i| mnk::CONTROLS.get(i)) else {
        dire(s, "info", textes::etat(&note, fr));
        return;
    };
    let (_, nom, _) = textes::touche(m.key, (m.label, m.about), fr);
    let (ton, phrase) = if note.starts_with("Rebind cancelled") {
        ("info", textes::dit(("Annulé : la touche d'avant reste.", "Cancelled: the key stays the same."), fr).to_owned())
    } else if note.contains("ould not") {
        ("non", textes::dit(("Impossible d'écrire bindings.ini.", "bindings.ini could not be written."), fr).to_owned())
    } else {
        ("ok", format!("{nom} : {}.", textes::lettres(&mnk::format_binding(m.key), fr)))
    };
    dire(s, ton, phrase);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forme {
    Bascule,
    Crans,
    Liste,
}

/// La forme d'un réglage et les valeurs qu'elle montre, d'après ses seuls choix.
fn forme(opt: &Opt) -> (Forme, Vec<usize>) {
    let def = opt.def;
    let choix = 1..=def.choices.len();
    let defaut = defaut(opt);
    if let [a, b] = def.choices
        && (a.text, b.text) == ("off", "on")
        && defaut.is_some()
    {
        return (Forme::Bascule, vec![1, 2]);
    }
    // Une échelle de nombres ; « off » peut en être le zéro.
    let echelle = |c: &larp_game::settings::Choice| textes::nombre(c.text).is_some() || (c.text == "off" && c.value == 0.0);
    if def.choices.len() >= 5 && def.choices.iter().all(echelle) {
        // Son défaut n'est pas sur l'échelle, ou n'est pas connu : il en est le premier cran.
        return (Forme::Crans, if defaut.is_some() { choix.collect() } else { std::iter::once(0).chain(choix).collect() });
    }
    let garde = index(opt.wanted);
    (Forme::Liste, (0..=def.choices.len()).filter(|&i| i == garde || !hidden(def, i)).collect())
}

/// Le choix que le défaut vaut, si l'un d'eux le vaut.
fn defaut(opt: &Opt) -> Option<usize> {
    let choix = opt.def.choices;
    let valeur = match super::super::layer_default(opt.def.target) {
        Some(t) => match choix.iter().position(|c| c.text == t) {
            Some(i) => return Some(i + 1),
            None => t.parse().ok()?,
        },
        None => opt.title?,
    };
    choix.iter().position(|c| (c.value - valeur).abs() < 1e-4).map(|i| i + 1)
}

/// Le moteur l'applique lui-même, tout de suite.
fn en_direct(opt: &Opt, live: bool) -> bool {
    opt.when(live) == When::Now && !opt.def.target.in_block()
}

fn est_une_case(row: ControlRow) -> bool {
    control_choice_count(row) == 2 && control_choice_text(row, 1) == "on"
}

fn au_demarrage(row: ControlRow) -> bool {
    control_row_view(row).2 == "next start"
}

fn commande(id: &str, row: ControlRow, fr: bool) -> textes::Mots {
    let (nom, _, _, aide) = control_row_view(row);
    textes::commande(id, (nom, aide), fr)
}

/// Une tabulation ou un retour à la ligne couperait le texte en deux.
fn net(t: &str) -> String {
    t.replace(['\t', '\n', '\r'], " ")
}

/// Le texte que la fenêtre lit (`larp_gpu::overlay::hnh_fenetre::modele`), et ce que chaque rang y veut dire.
struct Texte {
    t: String,
    rangs: Vec<Rangs>,
    fr: bool,
}

impl Texte {
    fn page(&mut self, id: &str, icone: &str, nom: textes::Mots, resume: textes::Mots) {
        let _ = writeln!(self.t, "C\t{id}\t{icone}\t{}\t{}", textes::dit(nom, self.fr), textes::dit(resume, self.fr));
    }

    fn section(&mut self, nom: textes::Mots, repliee: bool) {
        let _ = writeln!(self.t, "S\t{}\t{}", textes::dit(nom, self.fr), u8::from(repliee));
    }

    fn rangee(&mut self, id: &str, genre: char, drapeaux: &str, valeur: &str, bouton: Option<textes::Mots>, nom: &str, aide: &str) {
        let bouton = bouton.map_or_else(String::new, |b| format!("{id}@={}", textes::dit(b, self.fr)));
        let _ = writeln!(self.t, "O\t{id}\t{genre}\t{drapeaux}\t{}\t0\t0\t0\t0\t\t{bouton}\t{}\t{}", net(valeur), net(nom), net(aide));
    }

    fn choix(&mut self, id: &str, choix: impl Iterator<Item = String>) {
        let _ = write!(self.t, "L\t{id}");
        for c in choix {
            let _ = write!(self.t, "\t{}", net(&c));
        }
        self.t.push('\n');
    }

    fn reglage(&mut self, s: &State, o: usize) {
        let (opt, fr) = (&s.opts[o], self.fr);
        let def = opt.def;
        let (forme, rangs) = forme(opt);
        let voulu = s.menu.f10.attente.filter(|a| a.quoi == Quoi::Reglage(o)).map_or(index(opt.wanted), |a| a.index);
        let defaut = defaut(opt);
        let vaut = if voulu == 0 { defaut.unwrap_or(0) } else { voulu };
        let mut drapeaux = String::new();
        let mut aide = textes::aide(def, fr);
        match (&opt.env, def.env) {
            (Some((text, _)), Some(var)) => {
                aide = format!("{} {var}={text}.", textes::dit(("Imposé au lancement du jeu :", "Fixed when the game was launched:"), fr));
            }
            _ => drapeaux.push('u'),
        }
        if matches!(opt.when(s.live), When::Start(_)) {
            drapeaux.push('p');
        } else if def.page == Page::Picture && def.about.starts_with("Experimental") {
            drapeaux.push('e');
        }
        match forme {
            Forme::Bascule => self.rangee(def.key, 't', &drapeaux, if vaut == 2 { "1" } else { "0" }, None, &textes::nom(def, fr), &aide),
            Forme::Crans | Forme::Liste => {
                let crans = forme == Forme::Crans;
                if crans && opt.env.is_none() && en_direct(opt, s.live) {
                    drapeaux.push('d');
                }
                let montre = if crans { vaut } else { voulu };
                let rang = rangs.iter().position(|&i| i == montre).unwrap_or(0).to_string();
                // Le retour au défaut : le premier choix d'une liste, un petit bouton à côté d'un curseur qui n'y est pas.
                let bouton = (crans && opt.env.is_none() && voulu != 0 && defaut.is_some_and(|d| d != voulu)).then_some(("Défaut", "Default"));
                self.rangee(def.key, if crans { 'k' } else { 'c' }, &drapeaux, &rang, bouton, &textes::nom(def, fr), &aide);
                self.choix(def.key, rangs.iter().map(|&i| textes::valeur(def, &c21::value(opt, pick(i)), fr)));
            }
        }
        self.rangs.push(Rangs { id: def.key.to_owned(), quoi: Quoi::Reglage(o), index: rangs });
    }

    fn commande(&mut self, s: &State, c: usize, row: ControlRow) {
        let (id, fr) = (format!("{row:?}"), self.fr);
        let (nom, aide) = commande(&id, row, fr);
        let mut drapeaux = if mnk::enabled() { String::from("u") } else { String::new() };
        if au_demarrage(row) {
            drapeaux.push('p');
        }
        let n = control_choice_count(row);
        let quoi = Quoi::Commande(c);
        let rang = s.menu.f10.attente.filter(|a| a.quoi == quoi).map_or_else(|| control_current_idx(row), |a| a.index);
        let genre = match row {
            _ if est_une_case(row) => 't',
            ControlRow::AimSensitivity | ControlRow::StickSensitivity => 'k',
            _ => 'c',
        };
        self.rangee(&id, genre, &drapeaux, &rang.to_string(), None, nom, aide);
        if genre != 't' {
            self.choix(&id, (0..n).map(|i| textes::reponse(&id, &control_choice_text(row, i), fr)));
        }
        self.rangs.push(Rangs { id, quoi, index: (0..n).collect() });
    }

    /// Les réglages de la souris et du clavier, puis toutes les touches.
    fn commandes(&mut self, s: &State) {
        let rows = control_rows();
        self.page("souris", "souris", ("Souris et clavier", "Mouse and keyboard"), ("Vitesse de la souris, conduite et icônes.", "Mouse speed, driving and icons."));
        let place = |row: &ControlRow| match row {
            ControlRow::AimSensitivity | ControlRow::StickSensitivity | ControlRow::InvertY | ControlRow::WheelWeaponSwitch => 0,
            ControlRow::KeyboardDriving | ControlRow::VehicleAutoCenter => 1,
            _ => 2,
        };
        let sections = [("Souris", "Mouse"), ("Au volant", "Driving"), ("À pied et icônes", "On foot and icons")];
        for (n, nom) in sections.into_iter().enumerate() {
            self.section(nom, false);
            for (c, &row) in rows.iter().enumerate().filter(|(_, r)| !matches!(r, ControlRow::Bind(_) | ControlRow::ResetDefaults) && place(r) == n) {
                self.commande(s, c, row);
            }
        }
        self.page("touches", "touches", ("Touches", "Keys"), ("Choisis une touche pour chaque action.", "Choose a key for each action."));
        let fr = self.fr;
        let marche = if mnk::enabled() { "u" } else { "" };
        for (g, &nom) in textes::GROUPES.iter().enumerate() {
            self.section(nom, false);
            for (i, m) in mnk::CONTROLS.iter().enumerate() {
                let (groupe, nom, aide) = textes::touche(m.key, (m.label, m.about), fr);
                if groupe != g {
                    continue;
                }
                let touche = if s.menu.f10.capture == Some(i) {
                    textes::dit(("Appuie…", "Press…"), fr).to_owned()
                } else {
                    textes::lettres(&mnk::format_binding(m.key), fr)
                };
                let aide = format!("{aide} {} {}.", textes::dit(("Au début :", "Default:"), fr), textes::lettres(m.default_text, fr));
                self.rangee(&format!("touche.{}", m.key), 'b', marche, &touche, None, nom, &aide);
            }
        }
        self.section(("Tout remettre", "Start over"), false);
        self.rangee(
            TOUT_REMETTRE,
            'b',
            marche,
            textes::dit(("Remettre", "Reset"), fr),
            None,
            textes::dit(("Souris et touches comme au début", "Mouse and keys as they were"), fr),
            textes::dit(("Rend à la souris et à toutes les touches leurs réglages d'origine. Demande deux appuis.", "Gives the mouse and all the keys their first settings back. Asks twice."), fr),
        );
    }
}

/// Tout le menu, tel qu'il est maintenant.
fn ecrire(s: &mut State) -> String {
    let fr = s.menu.f10.francais;
    let mut t = Texte { t: String::with_capacity(48 << 10), rangs: Vec::with_capacity(s.opts.len() + 8), fr };
    let _ = writeln!(t.t, "V\t2\t{}\t100\t94\t{}\t1", if fr { "fr" } else { "en" }, s.menu.f10.fait);
    let _ = writeln!(t.t, "T\t{}\tF10", textes::dit(("Réglages", "Settings"), fr));
    // Les réglages d'image : ceux que `textes` range, puis les neufs à la suite de leur page.
    let image: Vec<usize> = [PICTURE_PAGE, HDR_FX_PAGE].into_iter().flat_map(|p| on_page(s, p)).collect();
    let nommee = |cle: &str| textes::PAGES.iter().flat_map(|p| p.sections).any(|(_, cles)| cles.contains(&cle));
    let neufs = |page: &str| -> Vec<usize> {
        image.iter().copied().filter(|&o| !nommee(s.opts[o].def.key) && textes::ailleurs(s.opts[o].def.key) == page).collect()
    };
    for page in textes::PAGES {
        let sections: Vec<(textes::Mots, Vec<usize>)> = page
            .sections
            .iter()
            .map(|(nom, cles)| (*nom, cles.iter().filter_map(|c| image.iter().copied().find(|&o| s.opts[o].def.key == *c)).collect()))
            .chain([(("Nouveau", "New"), neufs(page.id))])
            .filter(|(_, l): &(_, Vec<usize>)| !l.is_empty())
            .collect();
        if sections.is_empty() {
            continue;
        }
        t.page(page.id, page.icone, page.nom, page.resume);
        for (nom, options) in sections {
            t.section(if page.sections.is_empty() { page.nom } else { nom }, false);
            options.into_iter().for_each(|o| t.reglage(s, o));
        }
    }
    let autres = neufs("autres");
    if !autres.is_empty() {
        t.page("autres", "reglages", ("Autres", "More"), ("Les nouveaux réglages.", "The new settings."));
        t.section(("Nouveau", "New"), false);
        autres.into_iter().for_each(|o| t.reglage(s, o));
    }
    t.commandes(s);
    let essais = on_page(s, UNTESTED_PAGE);
    if !essais.is_empty() {
        t.page(
            "essais",
            "essais",
            ("Expérimental", "Experimental"),
            ("Les réglages internes du jeu, pas encore vérifiés sur ce PC.", "The game's inner settings, not checked on this PC yet."),
        );
        for (n, &(nom, repliee)) in textes::THEMES.iter().enumerate() {
            let de_ce_theme: Vec<usize> = essais.iter().copied().filter(|&o| textes::theme(s.opts[o].def.key) == n).collect();
            if !de_ce_theme.is_empty() {
                t.section(nom, repliee);
                de_ce_theme.into_iter().for_each(|o| t.reglage(s, o));
            }
        }
    }
    if let Some((n, ton, phrase, _)) = &s.menu.f10.message {
        let _ = writeln!(t.t, "M\t{n}\t{ton}\t{}", net(phrase));
    }
    let _ = writeln!(t.t, "X\t{}", net(&textes::limite(&advisor::limiter().0, fr)));
    if let Some((id, phrase)) = ou_en_est(s, &t.rangs) {
        let _ = writeln!(t.t, "D\t{id}\tinfo\t{}", net(&phrase));
    }
    s.menu.f10.rangs = t.rangs;
    t.t
}

/// Ce que le moteur dit du réglage visé, comme la dernière ligne de l'ancien panneau.
fn ou_en_est(s: &State, rangs: &[Rangs]) -> Option<(String, String)> {
    let fr = s.menu.f10.francais;
    let r = rangs.iter().find(|r| Some(&r.id) == s.menu.f10.visee.as_ref())?;
    let Quoi::Reglage(o) = r.quoi else { return None };
    let opt = &s.opts[o];
    let phrase = if s.manager.is_none() && opt.def.target.in_block() {
        textes::dit(("Cette version du jeu n'est pas reconnue : sans effet.", "This version of the game is not known: no effect."), fr).to_owned()
    } else if opt.env.is_none() && opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_)) {
        let avant = textes::valeur(opt.def, &opt.text(opt.running), fr);
        format!("{} {avant}. {}", textes::dit(("Cette partie :", "This session:"), fr), textes::dit(("Le reste au prochain démarrage.", "The rest at the next start."), fr))
    } else {
        textes::etat(&c21::info(opt).unwrap_or_else(|| ours_status(opt.def)), fr)
    };
    Some((r.id.clone(), phrase)).filter(|(_, p)| !p.is_empty())
}

#[cfg(test)]
mod essais;
