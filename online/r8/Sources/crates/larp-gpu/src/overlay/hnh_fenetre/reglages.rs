//! Le menu des réglages (F10) dans la même fenêtre que le menu de mods (F4). Celui qui tient les réglages
//! (`larp_hle::settings`) donne ses pages, passe les touches, et vient prendre les ordres à chacun de ses relevés : rien
//! ici ne l'appelle, et fermée elle ne coûte rien.

use super::*;

/// Une faute a fermé la fenêtre : F10 garde son ancien panneau jusqu'à la fin de la partie.
static EN_PANNE: AtomicBool = AtomicBool::new(false);
/// L'ordre rendu dans ce cas, à la place de « ferme ».
pub const PANNE: &str = "0\tpanne";

/// L'ouvre avec ces pages ; le menu de mods, s'il était ouvert, se ferme. Faux : elle ne peut pas se montrer.
pub fn ouvrir(texte: &str) -> bool {
    if IMPOSSIBLE.load(Relaxed) || EN_PANNE.load(Relaxed) {
        return false;
    }
    let t = Instant::now();
    let mut e = etat();
    lire(&mut e, texte, t);
    if e.reglages.modele.is_none() {
        return false;
    }
    if e.mods.ouverte {
        e.mods.fermer(t);
    }
    e.reglages.ouvrir_a_sa_ligne(t);
    suite(e, true);
    peintre();
    !IMPOSSIBLE.load(Relaxed)
}

/// Ses pages du moment, ou « B » : toujours là, rien de neuf.
pub fn montrer(texte: &str) {
    let mut e = etat();
    let change = lire(&mut e, texte, Instant::now()) && e.reglages.ouverte;
    suite(e, change);
}

/// La ferme, et rend les ordres pas encore pris : une valeur tapée ou glissée part avec.
pub fn fermer() -> Vec<String> {
    let mut e = etat();
    if e.reglages.ouverte {
        e.reglages.fermer(Instant::now());
    }
    let ordres = std::mem::take(&mut e.reglages.ordres);
    suite(e, true);
    ordres
}

/// Les ordres donnés depuis la dernière fois.
pub fn ordres() -> Vec<String> {
    std::mem::take(&mut etat().reglages.ordres)
}

/// Une touche, appuyée ou répétée pour la `encore`-ième fois. La manette passe par les mêmes.
pub fn touche(v: u8, encore: u32) {
    let mut e = etat();
    if e.reglages.ouverte {
        e.reglages.touche_des_reglages(v, encore, Instant::now());
        suite(e, true);
    }
}

pub fn ouverts() -> bool {
    REGLAGES.load(Relaxed)
}

/// L'option dont l'explication se lit en ce moment.
pub fn visee() -> Option<String> {
    let e = etat();
    e.reglages.visee.clone().filter(|_| e.reglages.zone == Zone::Page)
}

/// Le menu de mods parle anglais : les réglages aussi.
pub fn anglais() -> bool {
    etat().mods.anglais
}

/// Une faute, pendant qu'elle est ouverte : elle rend la main à l'ancien panneau.
pub(super) fn panne() {
    let mut e = etat();
    if e.reglages.ouverte {
        EN_PANNE.store(true, Relaxed);
        e.reglages.abandonner();
        // À la place de « ferme » : ce que le joueur a déjà choisi part quand même, avant.
        e.reglages.ordres.pop();
        e.reglages.ordres.push(PANNE.to_owned());
        suite(e, true);
    }
}

fn lire(e: &mut Deux, texte: &str, t: Instant) -> bool {
    let change = e.reglages.recevoir(texte, t);
    // La taille et la transparence choisies dans le menu de mods valent pour les deux.
    if let (true, Some(m), Some(r)) = (change, &e.mods.modele, &mut e.reglages.modele)
        && (r.taille, r.opacite) != (m.taille, m.opacite)
    {
        let r = Arc::make_mut(r);
        (r.taille, r.opacite) = (m.taille, m.opacite);
    }
    change
}

impl Etat {
    /// Comme l'ancien panneau : les flèches y choisissent un réglage tout de suite, le dernier regardé s'il est encore là.
    pub(super) fn ouvrir_a_sa_ligne(&mut self, t: Instant) {
        let avant = self.visee.take();
        self.ouvrir(t);
        self.ordres.clear();
        match avant.filter(|id| self.arrets().contains(id)) {
            Some(id) => (self.zone, self.visee, self.suivre) = (Zone::Page, Some(id), true),
            None => self.entrer(),
        }
    }

    pub(super) fn touche_des_reglages(&mut self, v: u8, encore: u32, t: Instant) {
        let a_elle = self.saisie.is_some() || self.liste.is_some();
        self.touche(v, encore, t);
        // Une autre page s'ouvre sur son premier réglage.
        if !a_elle && matches!(v, vk::PAGE_AVANT | vk::PAGE_APRES) {
            self.entrer();
        }
    }
}
