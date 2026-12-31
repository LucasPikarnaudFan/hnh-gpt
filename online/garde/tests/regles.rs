// SPDX-License-Identifier: GPL-3.0-or-later
//! Les vrais deplacements passent ; chaque triche connue se voit ; et personne n'est jamais exclu d'ici.
use hnh_contrat::{JoueurId, permis_dans};
use hnh_garde::*;

const AMI: JoueurId = JoueurId([1; 32]);
const AUTRE: JoueurId = JoueurId([2; 32]);
const PERMIS: JoueurId = JoueurId([8; 32]);
const PAS: u64 = 33;

fn permis(q: &JoueurId) -> bool {
    permis_dans(&[PERMIS], q)
}

/// Un invite et son hote : trente etats par seconde.
struct Essai {
    g: Garde,
    qui: JoueurId,
    ms: u64,
    v: Vu,
    /// Ou l'hote le voit.
    ici: [f32; 3],
    /// Etats que l'hote n'a pas crus.
    tenus: usize,
    avis: Vec<Avis>,
}

impl Essai {
    fn nouveau(qui: JoueurId) -> Self {
        let v = Vu { drapeaux: VIVANT, sante: 1000, ..Vu::default() };
        let mut e = Self { g: Garde::nouvelle(permis), qui, ms: 1_000, v, ici: [0.0; 3], tenus: 0, avis: Vec::new() };
        e.rester(5_000);
        e
    }
    fn dire(&mut self) {
        self.v.temps_ms = self.ms as u32;
        self.ici = self.g.etat(&self.qui, &self.v, self.ms);
        self.tenus += usize::from(self.ici != self.v.pos);
        self.avis.extend(self.g.avis());
    }
    fn rester(&mut self, ms: u64) {
        self.aller([0.0; 3], ms);
    }
    /// En ligne droite a cette vitesse, que son jeu dit ou non selon `v.vitesse`.
    fn aller(&mut self, vite: [f32; 3], ms: u64) {
        let fin = self.ms + ms;
        while self.ms < fin {
            self.ms += PAS;
            for k in 0..3 {
                self.v.pos[k] += vite[k] * PAS as f32 / 1000.0;
            }
            self.dire();
        }
    }
    fn avec_vitesse(&mut self, vite: [f32; 3], ms: u64) {
        self.v.vitesse = vite;
        self.aller(vite, ms);
        self.v.vitesse = [0.0; 3];
    }
    /// D'un coup, `x` metres plus loin.
    fn sauter(&mut self, x: f32) {
        self.ms += PAS;
        self.v.pos[0] += x;
        self.dire();
    }
    fn silence(&mut self, ms: u64) {
        self.ms += ms;
    }
    fn honnete(&self, quoi: &str) {
        assert_eq!((self.tenus, self.avis.len()), (0, 0), "{quoi}");
    }
}

#[test]
fn les_vrais_deplacements_passent() {
    let mut e = Essai::nouveau(AMI);
    e.aller([8.0, 0.0, 0.0], 20_000);
    e.honnete("il court");
    e.aller([0.0, 40.0, 0.0], 60_000);
    e.honnete("debout sur un train : son jeu dit qu'il ne bouge pas");
    e.v.assis = true;
    e.avec_vitesse([75.0, 0.0, 0.0], 60_000);
    e.aller([0.0, 75.0, 0.0], 30_000);
    e.honnete("en voiture, la sienne ou celle d'un autre");
    e.avec_vitesse([140.0, 0.0, 20.0], 60_000);
    e.v.assis = false;
    e.avec_vitesse([100.0, 0.0, -20.0], 2_000);
    e.avec_vitesse([30.0, 0.0, -85.0], 10_000);
    e.avec_vitesse([15.0, 0.0, -5.0], 20_000);
    e.honnete("il saute de l'avion, tombe, puis ouvre son parachute");
    e.avec_vitesse([70.0, 0.0, 0.0], 30_000);
    e.honnete("l'helicoptere d'un personnage du jeu, que la table des sieges ne connait pas");
    e.v.assis = true;
    e.avec_vitesse([70.0, 0.0, 0.0], 5_000);
    e.silence(10_000);
    e.v.pos[0] += 700.0;
    e.avec_vitesse([70.0, 0.0, 0.0], 5_000);
    e.v.assis = false;
    e.honnete("dix secondes sans ligne, en roulant");
    for _ in 0..12 {
        e.v.drapeaux = 0;
        e.v.sante = 0;
        e.rester(6_000);
        e.sauter(2_500.0);
        (e.v.drapeaux, e.v.sante) = (VIVANT, 1000);
        e.rester(35_000);
    }
    e.honnete("mort douze fois, revenu plus loin a chaque fois");
    e.g.deplacement_voulu(e.ms);
    e.rester(3_000);
    e.sauter(-9_000.0);
    e.rester(2_000);
    e.sauter(4_000.0);
    e.honnete("la mission de la partie l'emmene");
    e.rester(30_000);
    e.v.drapeaux |= EN_MISSION;
    e.rester(2_000);
    e.sauter(5_000.0);
    e.rester(30_000);
    e.v.modele = 5;
    e.sauter(-7_000.0);
    e.rester(30_000);
    e.v.drapeaux |= PAUSE;
    e.rester(100);
    e.silence(90_000);
    e.v.drapeaux &= !PAUSE;
    e.rester(1_000);
    e.silence(4_000);
    e.sauter(3_000.0);
    e.honnete("mission de l'histoire, autre heros, menu Pause, chargement");
}

/// Trouve par les soirees : le paquet d'avant la coupure s'est perdu, donc son etat arrive avec le premier d'apres, dix secondes plus loin.
#[test]
fn un_etat_d_avant_la_coupure_n_accuse_pas_celui_d_apres() {
    for (assis, plus_loin) in [(true, 700.0), (false, 80.0), (true, 7_000.0)] {
        let mut e = Essai::nouveau(AMI);
        e.v.assis = assis;
        e.rester(1_000);
        let en_retard = Vu { temps_ms: e.v.temps_ms + 1, ..e.v };
        e.silence(10_000);
        e.g.etat(&AMI, &en_retard, e.ms + PAS);
        e.sauter(plus_loin);
        e.rester(2_000);
        e.honnete("en roulant, a pied, ou apres un chargement");
    }
}

#[test]
fn un_saut_ne_compte_pas_avant_le_temps_du_trajet_puis_l_ami_n_est_pas_fige() {
    let mut e = Essai::nouveau(AMI);
    e.sauter(900.0);
    assert_eq!(e.ici, [0.0; 3], "l'hote et les autres le voient encore la ou il etait");
    e.rester(15_000);
    assert_eq!(e.ici, [0.0; 3], "900 m a pied ne se font pas en quinze secondes");
    e.rester(6_000);
    assert_eq!(e.ici, e.v.pos, "le trajet a pu se faire");
    e.sauter(9_000.0);
    e.rester(29_000);
    assert_ne!(e.ici, e.v.pos);
    e.rester(2_000);
    assert_eq!((e.ici, e.avis.len()), (e.v.pos, 0), "trente secondes au plus, et deux ecarts ne font pas un avertissement");
    // Revenu aussitot sur ses pas : rien n'a bouge.
    e.rester(10_000);
    e.sauter(400.0);
    e.sauter(-400.0);
    assert_eq!(e.ici, e.v.pos);
}

#[test]
fn si_cela_se_repete_un_avertissement_et_jamais_plus() {
    let mut e = Essai::nouveau(AMI);
    for _ in 0..3 {
        assert!(e.avis.is_empty());
        e.sauter(2_000.0);
        e.rester(40_000);
    }
    assert_eq!(e.avis, [Avis { qui: AMI, genre: Genre::Deplacement, fois: 3 }]);
    let dit = e.avis[0].texte("Sam");
    assert!(dit.starts_with("Sam change de place") && dit.contains("C'est toi qui décides"), "{dit}");
    for _ in 0..4 {
        e.sauter(2_000.0);
        e.rester(40_000);
    }
    assert_eq!(e.avis.len(), 1, "une fois toutes les cinq minutes au plus");
    // Un seul de temps en temps : jamais rien.
    let mut e = Essai::nouveau(AMI);
    for _ in 0..12 {
        e.sauter(2_000.0);
        e.rester(330_000);
    }
    assert!(e.avis.is_empty());
}

/// Qui garde ses mods n'est pas juge, chez n'importe quel hote : la liste est la meme partout.
#[test]
fn la_personne_permise_n_est_pas_jugee() {
    let mut e = Essai::nouveau(PERMIS);
    for _ in 0..10 {
        e.sauter(5_000.0);
        e.rester(1_000);
    }
    e.aller([400.0, 0.0, 0.0], 60_000);
    e.honnete("il fait ce qu'il veut");
}

/// Un essai par detour d'un programme modifie : ce qu'il dit ne lui donne que ce qui est ecrit ici.
#[test]
fn les_detours_ne_menent_pas_loin() {
    // Mort un court instant pour etre « emmene » ailleurs.
    let mut e = Essai::nouveau(AMI);
    e.v.drapeaux = 0;
    e.sauter(2_000.0);
    e.v.drapeaux = VIVANT;
    e.rester(500);
    assert_eq!(e.ici, [0.0; 3], "mort une image");
    // Un silence avant chaque saut : trois fois, puis il compte.
    let mut e = Essai::nouveau(AMI);
    for _ in 0..6 {
        e.silence(2_000);
        e.sauter(4_000.0);
        e.rester(40_000);
    }
    assert_eq!((e.avis.len(), e.tenus > 0), (1, true), "le silence n'excuse pas toujours");
    // Une fausse raison a chaque saut : vingt fois en dix minutes, puis elles comptent.
    let mut e = Essai::nouveau(AMI);
    for n in 0..60 {
        e.v.modele = n;
        e.sauter(4_000.0);
        e.rester(9_000);
    }
    assert!(!e.avis.is_empty(), "les raisons s'epuisent");
    // Beaucoup de petits sauts, tous sous la marge : la vitesse, elle, se voit.
    let mut e = Essai::nouveau(AMI);
    for _ in 0..300 {
        e.sauter(10.0);
    }
    assert!(e.tenus > 200, "300 m/s a pied : {}", e.tenus);
    // Il dit aller tres vite : cela ne vaut jamais plus que le plus rapide des avions.
    let mut e = Essai::nouveau(AMI);
    (e.v.vitesse, e.v.assis) = ([500.0, 0.0, 0.0], true);
    e.aller([500.0, 0.0, 0.0], 20_000);
    assert!(e.ici[0] <= 170.0 * 20.0 + 170.0 * 1.5 + 16.0, "{:?}", e.ici);
    // Il date ses etats d'avant : ils ne comptent pas.
    let mut e = Essai::nouveau(AMI);
    let vieux = Vu { temps_ms: 10, pos: [3_000.0, 0.0, 0.0], ..e.v };
    assert_eq!(e.g.etat(&AMI, &vieux, e.ms + 60_000), [0.0; 3]);
    // Des nombres impossibles, si le noyau en laissait passer : tenus, sans panique.
    e.v.pos[0] = f32::NAN;
    e.rester(1_000);
    assert_eq!(e.ici, [0.0; 3]);
    // Sortir et revenir aussitot n'efface rien : ce qui est compte l'est par sa cle.
    let mut e = Essai::nouveau(AMI);
    for _ in 0..3 {
        e.sauter(3_000.0);
        e.rester(31_000);
        e.silence(1_000);
    }
    assert_eq!(e.avis.len(), 1);
}

/// `secondes` de coups : dix par seconde, `force` chacun ; son jeu retire `perdu` a chaque fois.
fn mitrailler(e: &mut Essai, suite: &mut u32, secondes: u64, coup: Coup, perdu: u16) {
    for _ in 0..secondes * 10 {
        *suite += 1;
        e.g.coup(&AUTRE, &AMI, &Coup { suite: *suite, ..coup }, e.ms);
        e.v.sante = e.v.sante.saturating_sub(perdu);
        if e.v.sante == 0 {
            e.v.drapeaux = 0;
            e.rester(4_000);
            (e.v.drapeaux, e.v.sante) = (VIVANT, 1000);
        }
        e.rester(100);
    }
}

#[test]
fn celui_que_rien_ne_blesse_se_voit() {
    let balle = Coup { suite: 0, de_pres: false, force: 90.0, distance: 40.0 };
    let mut suite = 0;
    let mut e = Essai::nouveau(AMI);
    mitrailler(&mut e, &mut suite, 60, balle, 90);
    mitrailler(&mut e, &mut suite, 60, balle, 25);
    e.honnete("il est blesse, meurt et revient");
    let mut e = Essai::nouveau(AMI);
    mitrailler(&mut e, &mut suite, 60, balle, 0);
    assert_eq!(e.avis, [Avis { qui: AMI, genre: Genre::Vie, fois: 3 }]);
    assert!(e.avis[0].texte("Sam").contains("jamais blessé"));
    // Ce que son jeu a le droit de refuser ne l'accuse pas : trop loin, trop vieux, de retour a la vie, dans une scene, en pause.
    let mut e = Essai::nouveau(AMI);
    mitrailler(&mut e, &mut suite, 60, Coup { distance: 420.0, ..balle }, 0);
    mitrailler(&mut e, &mut suite, 60, Coup { de_pres: true, distance: 9.0, ..balle }, 0);
    e.v.drapeaux |= EN_MISSION;
    mitrailler(&mut e, &mut suite, 60, balle, 0);
    e.v.drapeaux = VIVANT;
    for _ in 0..600 {
        e.g.coup(&AUTRE, &AMI, &Coup { suite, ..balle }, e.ms);
        e.rester(100);
    }
    for faux in [f32::NAN, f32::INFINITY, -1.0] {
        e.g.coup(&AUTRE, &AMI, &Coup { suite: u32::MAX, distance: faux, force: faux, ..balle }, e.ms);
    }
    e.rester(10_000);
    e.honnete("de faux coups n'accusent personne");
}

/// L'hote amene un ami : son jeu met du temps a le faire, puis le ramene parfois d'ou il vient. Trois fois et plus en dix minutes.
#[test]
fn celui_que_l_hote_amene_n_est_pas_suspect() {
    let mut e = Essai::nouveau(AMI);
    for k in 0..6 {
        e.g.geste(&AMI, Geste::Amener, e.ms);
        // Il s'arrete, descend de voiture, puis change de place ; sans sol la-bas, il revient huit secondes plus tard.
        e.rester(12_500);
        e.sauter(6_000.0);
        e.rester(8_200);
        if k % 2 == 0 {
            e.sauter(-6_000.0);
        }
        e.rester(60_000);
    }
    e.honnete("il est vu la-bas tout de suite, a chaque fois");
    // L'ordre a une fin, et ne vaut que pour celui qu'il nomme.
    e.sauter(6_000.0);
    assert_eq!(e.tenus, 1, "ce saut-la, personne ne l'a demande");
    let mut autre = Essai::nouveau(AUTRE);
    autre.g.geste(&AMI, Geste::Amener, autre.ms);
    autre.rester(1_000);
    autre.sauter(6_000.0);
    assert_eq!(autre.tenus, 1);
}

/// L'hote rend un ami invincible, ou le soigne sans cesse : ne jamais etre blesse est alors normal. Eteint, tout compte de nouveau.
#[test]
fn celui_que_l_hote_protege_n_est_pas_suspect() {
    let balle = Coup { suite: 0, de_pres: false, force: 90.0, distance: 40.0 };
    let mut suite = 0;
    let mut e = Essai::nouveau(AMI);
    // Quelques balles juste avant : le compte deja commence s'arrete aussi.
    mitrailler(&mut e, &mut suite, 3, balle, 0);
    e.g.geste(&AMI, Geste::Proteger(true), e.ms);
    mitrailler(&mut e, &mut suite, 60, balle, 0);
    // Une chute l'a tue quand meme : revenu, il est encore protege.
    e.v.drapeaux = 0;
    e.rester(4_000);
    e.v.drapeaux = VIVANT;
    e.rester(6_000);
    mitrailler(&mut e, &mut suite, 60, balle, 0);
    // Son jeu apprend la fin quatre secondes plus tard ; ensuite, il est blesse comme tout le monde.
    e.g.geste(&AMI, Geste::Proteger(false), e.ms);
    mitrailler(&mut e, &mut suite, 4, balle, 0);
    mitrailler(&mut e, &mut suite, 20, balle, 90);
    e.honnete("invincible par l'hote");
    for _ in 0..20 {
        e.g.geste(&AMI, Geste::Soigner, e.ms);
        mitrailler(&mut e, &mut suite, 4, balle, 0);
    }
    e.honnete("soigne sans cesse : ses blessures ne se voient jamais");
    mitrailler(&mut e, &mut suite, 60, balle, 0);
    assert_eq!(e.avis, [Avis { qui: AMI, genre: Genre::Vie, fois: 3 }], "l'hote ne fait plus rien, et rien ne le blesse");
}

/// Les vraies mesures de `trainer.hpp` : deux fois l'allure du sprint (14 m/s), et dix metres de haut (14 m/s au depart). La garde les laisse deja
/// passer, meme quand son jeu ne dit pas sa vitesse.
#[test]
fn courir_et_sauter_plus_fort_ne_se_signale_pas() {
    for dite in [true, false] {
        let mut e = Essai::nouveau(AMI);
        for _ in 0..40 {
            for z in [14.0, 7.0, 0.0, -7.0, -14.0] {
                let vite = [14.0, 0.0, z];
                if dite { e.avec_vitesse(vite, 560) } else { e.aller(vite, 560) }
            }
        }
        e.honnete("course rapide et super saut");
    }
}
