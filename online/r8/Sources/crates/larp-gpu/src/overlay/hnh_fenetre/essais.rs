//! Les essais de la fenêtre : la souris, le clavier, la saisie, et l'image elle-même.
//!
//! `HNH_MENU_IMAGES=<dossier>` : écrit une image par catégorie, par langue et par écran, à regarder. `HNH_MENU_TEXTES=<dossier>`
//! (`fr.txt` et `en.txt`, écrits par les essais du menu) : avec les vraies pages, sinon avec celles d'ici.

use std::path::PathBuf;

use super::*;

pub(super) const FR: &str = "V\t2\tfr\t100\t94\t0\t1\n\
C\tjoueur\tjoueur\tJoueur\tVie, mouvement et capacités.\n\
S\tVie\t0\n\
O\tplayer.god\tt\tu\t1\t0\t1\t1\t0\t\t\tGod mode (invincible)\tRien ne peut te blesser ni te tuer.\n\
O\tplayer.health\tn\tu\t160\t0\t200\t5\t0\t\t\tSanté\tTa vie, à la valeur que tu veux.\n\
O\tplayer.heal\tb\tu\tSoigner\t0\t0\t0\t0\t\t\tSe soigner\tRend toute la vie d’un coup.\n\
S\tMouvement\t0\n\
O\tplayer.moverate\tn\tud\t1\t0.2\t5\t0.1\t1\t×\t\tVitesse de course\tPlus vite ou plus lentement que d’habitude.\n\
O\ttp.noclip\tt\tue\t0\t0\t1\t1\t0\t\t\tNoclip (voler à travers les murs)\tZ et S : avancer et reculer. Espace et Ctrl : monter et descendre.\n\
S\tRarement utiles\t1\n\
O\tplayer.stoptasks\tb\te\tArrêter\t0\t0\t0\t0\t\t\tArrêter toute action\tÀ garder pour un personnage bloqué.\n\
C\tvehicules\tvehicules\tVéhicules\tFaire apparaître, réparer, conduire.\n\
S\tFaire apparaître\t0\n\
O\tspawn.model\tc\tu\t1\t0\t0\t1\t0\t\tspawn.vehicle=Faire apparaître\tVéhicule\tChoisis-le dans la liste, puis fais-le apparaître devant toi.\n\
L\tspawn.model\tBanshee\tBuffalo\tCheetah\tComet\tDominator\tFaggio\tFutura Vélo\tInfernus\tJester\tMule 3\tOracle\tPhoenix\tSultan\tTurismo\tVoltic\n\
O\tspawn.distance\tn\tus\t8\t1\t50\t1\t0\tm\t\tDistance\tÀ combien de mètres devant toi.\n\
S\tMon véhicule\t0\n\
O\tveh.repair\tb\tu\tRéparer\t0\t0\t0\t0\t\t\tRéparer le véhicule\tCarrosserie, moteur et pneus comme neufs.\n\
O\tveh.speed\tn\tuds\t0\t0\t400\t10\t0\tkm/h\t\tVitesse\tLance le véhicule à cette vitesse.\n\
M\t3\tok\tRéparation demandée.\n\
X\tX 1204  Y −388  Z 21   ·   0 km/h\n";

pub(super) fn etat_de(texte: &str) -> Etat {
    let mut e = Etat::new();
    assert!(e.recevoir(texte, Instant::now()));
    e.ouvrir(Instant::now());
    e.ordres.clear();
    // Un essai lent n'est pas un silence du menu.
    e.vu = Some(Instant::now() + Duration::from_secs(3600));
    e
}

/// Dessine, et prend ce que le dessin a appris, comme le fait le fil. Le menu vient de parler.
pub(super) fn dessiner(e: &mut Etat, p: &mut police::Polices, ecran: [u32; 2]) -> toile::Toile {
    let t = Instant::now();
    e.vu = e.vu.map(|v| v.max(t));
    let (t, mise, defile, liste) = dessin::peindre(e, p, ecran, t);
    if let Some(d) = e.defile.get_mut(e.page) {
        *d = defile;
    }
    e.suivre = false;
    if let (Some(l), Some(d)) = (&mut e.liste, liste) {
        (l.defile, l.suivre) = (d, false);
    }
    e.mise = Arc::new(mise);
    t
}

pub(super) const GRAND: [u32; 2] = [2560, 1440];

pub(super) fn milieu(e: &Etat, c: &Cible) -> (f32, f32) {
    // La plus haute dans l'empilement, et visible.
    let b = e.mise.zones.iter().rev().find(|(b, x)| x == c && b.h > 0.0).unwrap_or_else(|| panic!("{c:?} n'est pas à l'image")).0;
    (b.x + b.l * 0.5, b.milieu())
}

pub(super) fn cliquer(e: &mut Etat, c: &Cible) {
    let (x, y) = milieu(e, c);
    let t = Instant::now();
    e.a_la_souris = true;
    e.bouger(x, y, t);
    e.appuyer(x, y, t);
    e.relacher(t);
}

fn id(s: &str) -> String {
    s.to_owned()
}

#[test]
fn la_souris_coche_appuie_et_glisse() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    dessiner(&mut e, &mut p, GRAND);
    // L'interrupteur, et son nom : les deux le changent. L'image le montre sans attendre le menu.
    cliquer(&mut e, &Cible::Commande(id("player.god")));
    assert_eq!(e.ordres, ["2\tregler\tplayer.god\t0"]);
    assert_eq!(e.valeur(e.option("player.god").unwrap()), 0.0);
    cliquer(&mut e, &Cible::Rangee(id("player.god")));
    assert_eq!(e.ordres.pop().unwrap(), "3\tregler\tplayer.god\t1");
    // Un bouton agit ; son nom, non : on peut lire son aide sans rien lancer.
    e.ordres.clear();
    cliquer(&mut e, &Cible::Commande(id("player.heal")));
    assert_eq!(e.ordres, ["4\tagir\tplayer.heal"]);
    let (x, y) = e.mise.zones.iter().find(|(_, c)| *c == Cible::Rangee(id("player.heal"))).map(|(b, _)| (b.x + 30.0, b.milieu())).unwrap();
    e.appuyer(x, y, Instant::now());
    e.relacher(Instant::now());
    assert_eq!((e.ordres.len(), e.visee.as_deref()), (1, Some("player.heal")));
    // Une option que le jeu ne permet pas encore ne part jamais.
    e.ordres.clear();
    cliquer(&mut e, &Cible::Repli);
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Commande(id("player.stoptasks")));
    assert!(e.ordres.is_empty());
}

#[test]
fn un_curseur_se_glisse() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    dessiner(&mut e, &mut p, GRAND);
    let (_, x0, l) = e.mise.pistes.iter().find(|q| q.0 == "player.health").cloned().unwrap();
    let y = milieu(&e, &Cible::Piste(id("player.health"))).1;
    let t = Instant::now();
    // Sans « direct », la valeur ne part qu'une fois, à la fin ; l'image la suit tout le temps.
    e.appuyer(x0 + l * 0.5, y, t);
    assert_eq!((e.ordres.len(), e.valeur(e.option("player.health").unwrap())), (0, 100.0));
    e.bouger(x0 + l * 0.75, y + 300.0, t + Duration::from_millis(20));
    assert_eq!(e.valeur(e.option("player.health").unwrap()), 150.0);
    e.bouger(x0 + l * 9.0, y, t + Duration::from_millis(400));
    e.relacher(t + Duration::from_millis(410));
    assert_eq!(e.ordres, ["2\tregler\tplayer.health\t200"]);
    // Avec, elle part pendant qu'on glisse, mais pas à chaque pixel.
    e.ordres.clear();
    let (_, x0, l) = e.mise.pistes.iter().find(|q| q.0 == "player.moverate").cloned().unwrap();
    let y = milieu(&e, &Cible::Piste(id("player.moverate"))).1;
    e.appuyer(x0, y, t);
    for k in 1..=100 {
        e.bouger(x0 + l * k as f32 / 100.0, y, t + Duration::from_millis(k * 5));
    }
    e.relacher(t + Duration::from_millis(505));
    assert!(e.ordres.len() >= 4 && e.ordres.len() <= 8, "{:?}", e.ordres);
    assert!(e.ordres.last().unwrap().ends_with("\tregler\tplayer.moverate\t5"));
    // Fermée pendant qu'on tient le curseur : la dernière valeur part, rien ne reste tenu.
    e.appuyer(x0, y, t);
    e.bouger(x0 + l * 0.5, y, t + Duration::from_millis(1));
    e.fermer(t + Duration::from_millis(2));
    assert!(e.prise.is_none() && !e.ouverte && e.ordres.last().unwrap().ends_with("\tferme"));
    assert!(e.ordres[e.ordres.len() - 2].ends_with("\tregler\tplayer.moverate\t2.6"), "{:?}", e.ordres);
}

/// F10 ou une autre fenêtre a mangé la fin d'un glissé : le clic suivant le finit, et sa valeur part.
#[test]
fn un_glisse_dont_la_fin_se_perd() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    dessiner(&mut e, &mut p, GRAND);
    let (_, x0, l) = e.mise.pistes.iter().find(|q| q.0 == "player.health").cloned().unwrap();
    let y = milieu(&e, &Cible::Piste(id("player.health"))).1;
    let t = Instant::now();
    e.appuyer(x0 + l * 0.5, y, t);
    assert!(e.ordres.is_empty() && e.attendues.iter().any(|a| a.ordre == EN_MAIN));
    let (x, y) = milieu(&e, &Cible::Page(1));
    e.appuyer(x, y, t);
    assert_eq!((&e.ordres[..], e.page), (&[id("2\tregler\tplayer.health\t100")][..], 1));
    e.relacher(t);
    assert!(e.prise.is_none() && e.attendues.iter().all(|a| a.ordre != EN_MAIN));
}

/// Le menu se cache (jeu en chargement, garde-fou), ou une faute : elle se ferme, et rien de ce qu'on tenait ne part.
#[test]
fn abandonnee_elle_n_envoie_rien() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    dessiner(&mut e, &mut p, GRAND);
    let (_, x0, l) = e.mise.pistes.iter().find(|q| q.0 == "player.health").cloned().unwrap();
    let y = milieu(&e, &Cible::Piste(id("player.health"))).1;
    let t = Instant::now();
    e.appuyer(x0 + l * 0.5, y, t);
    assert_eq!(e.valeur(e.option("player.health").unwrap()), 100.0);
    e.abandonner();
    assert_eq!(e.ordres, ["2\tferme"]);
    assert!(!e.ouverte && e.prise.is_none());
    assert_eq!(e.valeur(e.option("player.health").unwrap()), 160.0, "ce que dit le menu");
    // Une valeur à moitié tapée non plus.
    e.ouvrir(t);
    e.taper("player.health", t);
    e.touche(b'5', 0, t);
    e.ordres.clear();
    e.abandonner();
    assert_eq!((e.saisie.is_none(), &e.ordres[..]), (true, &[id("4\tferme")][..]));
}

/// Le menu garde les ordres d'une pause et les fait tous à la reprise : un bouton n'en envoie pas, et le dit.
#[test]
fn en_pause_un_bouton_n_envoie_rien() {
    let mut e = etat_de(FR);
    let t = Instant::now();
    e.vu = Some(t);
    for _ in 0..4 {
        e.agir("player.heal", t + MUET);
    }
    assert!(e.ordres.is_empty() && e.dit.as_ref().unwrap().0.starts_with("Le jeu était en attente"));
    // Une case, oui : seule la dernière valeur compte.
    e.regler("player.god", 0.0, t + MUET);
    assert_eq!(e.ordres.len(), 1);
    // Il reparle : la phrase se lit encore, et le bouton marche.
    assert!(e.recevoir("B", t + MUET * 2) && e.dit.is_some());
    e.agir("player.heal", t + MUET * 2);
    assert!(e.ordres.last().unwrap().ends_with("\tagir\tplayer.heal"));
}

/// Les plus longues phrases du menu se lisent en entier.
#[test]
fn un_long_resultat_tient() {
    let mut p = police::Polices::new();
    for phrase in [
        "Argent : le don n’est pas passé, tu as toujours 12 500 000 $ ; j’ai mis 65 535 $ sur la personne la plus proche : dépouille-la.",
        "Cash: the gift did not go through, you still have $12,500,000; I put $65,535 on the nearest person: rob them.",
        "Argent : le don n’est pas passé, tu as toujours 12 500 000 $ ; recommence près d’un passant, je mettrai la somme sur lui.",
        "Tout est éteint. Réglages remis : 24. Pas remis : Vitesse maximale, Verrouillage des portes, Précision de tir.",
        "Outils : 4 débloqués, 2 l’étaient déjà, 1 non : le jeu ne connaît pas ce déblocage.",
    ] {
        for ecran in [GRAND, [1920, 1080], [1280, 720]] {
            let mut e = etat_de(&FR.replace("Réparation demandée.", phrase));
            assert_eq!(e.modele.as_ref().unwrap().message.as_ref().unwrap().2, phrase);
            dessiner(&mut e, &mut p, ecran);
            assert!(!e.mise.coupes.iter().any(|c| c == phrase), "{ecran:?} : {phrase}");
        }
    }
}

fn taper(e: &mut Etat, touches: &[u8]) {
    for &v in touches {
        assert!(e.veut(v), "{v:#x}");
        e.touche(v, 0, Instant::now());
    }
}

#[test]
fn une_valeur_se_tape() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Valeur(id("player.moverate")));
    assert_eq!(e.saisie.as_ref().unwrap().texte, "1,0");
    // Le premier chiffre remplace ; une lettre ne fait rien, mais ne va pas au jeu.
    taper(&mut e, &[b'2', 0xBC, b'5', b'W']);
    assert_eq!(e.saisie.as_ref().unwrap().texte, "2,5");
    assert!(e.veut(b'W') && e.ordres.is_empty());
    taper(&mut e, &[vk::ENTREE]);
    assert_eq!((e.saisie.is_none(), e.ordres.pop().unwrap()), (true, id("2\tregler\tplayer.moverate\t2.5")));
    assert!(!e.veut(b'W'), "la saisie finie, les lettres sont au jeu");
    // Trop grand : ramené à la borne, et la fenêtre dit laquelle.
    cliquer(&mut e, &Cible::Valeur(id("player.health")));
    taper(&mut e, &[0x69, 0x69, 0x69, 0x69, vk::ENTREE]);
    assert_eq!(e.ordres.pop().unwrap(), "3\tregler\tplayer.health\t200");
    assert_eq!(e.dit.as_ref().unwrap().0, "« Santé » va de 0 à 200.");
    // Un nombre entier n'a pas de virgule, un seul moins, et Échap laisse comme avant.
    cliquer(&mut e, &Cible::Valeur(id("player.health")));
    taper(&mut e, &[0xBD, 0xBD, 0x31, 0x6E, 0x32, vk::RETOUR]);
    assert_eq!(e.saisie.as_ref().unwrap().texte, "-1");
    taper(&mut e, &[vk::ECHAP]);
    assert!(e.saisie.is_none() && e.ouverte && e.ordres.is_empty());
    // Pas un nombre : la case le montre et reste ; cliquer ailleurs laisse tomber.
    cliquer(&mut e, &Cible::Valeur(id("player.health")));
    taper(&mut e, &[vk::SUPPR, vk::ENTREE]);
    assert!(e.saisie.as_ref().unwrap().faux && e.ordres.is_empty());
    cliquer(&mut e, &Cible::Commande(id("player.heal")));
    assert!(e.saisie.is_none());
    assert_eq!(e.ordres, ["4\tagir\tplayer.heal"]);
    // Cliquer ailleurs prend une valeur qui en est une.
    cliquer(&mut e, &Cible::Valeur(id("player.health")));
    taper(&mut e, &[b'4', b'2']);
    cliquer(&mut e, &Cible::Page(1));
    assert!(e.ordres.last().unwrap().ends_with("\tregler\tplayer.health\t42") && e.page == 1);
}

#[test]
fn les_fleches_suffisent() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    let t = Instant::now();
    let touche = |e: &mut Etat, v: u8| e.touche(v, 0, t);
    // Des catégories à la page, puis d'une rangée à l'autre ; la rangée visée reste à l'image.
    touche(&mut e, vk::BAS);
    assert_eq!((e.page, e.zone), (1, Zone::Colonne));
    touche(&mut e, vk::HAUT);
    touche(&mut e, vk::ENTREE);
    assert_eq!((e.zone, e.visee.as_deref()), (Zone::Page, Some("player.god")));
    touche(&mut e, vk::ENTREE);
    assert_eq!(e.ordres.pop().unwrap(), "2\tregler\tplayer.god\t0");
    touche(&mut e, vk::PAVE_2);
    touche(&mut e, vk::DROITE);
    assert_eq!(e.ordres.pop().unwrap(), "3\tregler\tplayer.health\t165");
    e.touche(vk::DROITE, 30, t);
    assert_eq!(e.ordres.pop().unwrap(), "4\tregler\tplayer.health\t190", "tenue, elle va plus vite");
    e.touche(vk::DROITE, 90, t);
    assert_eq!(e.ordres.pop().unwrap(), "5\tregler\tplayer.health\t200", "et s'arrête au bout");
    // Entrée sur un nombre ouvre la saisie.
    touche(&mut e, vk::PAVE_5);
    assert!(e.saisie.is_some());
    touche(&mut e, vk::ECHAP);
    // Retour ramène aux catégories, puis ferme.
    touche(&mut e, vk::RETOUR);
    assert_eq!((e.zone, e.ouverte), (Zone::Colonne, true));
    touche(&mut e, vk::PAGE_APRES);
    touche(&mut e, vk::DROITE);
    // La liste : ouvrir, chercher, prendre ; Entrée de nouveau lance le bouton de la rangée.
    touche(&mut e, vk::ENTREE);
    assert!(e.liste.is_some());
    dessiner(&mut e, &mut p, GRAND);
    taper(&mut e, &[b'V', b'E', b'L', b'O']);
    assert_eq!(e.gardes(e.liste.as_ref().unwrap()), [6]);
    taper(&mut e, &[vk::ENTREE]);
    assert_eq!(e.ordres.pop().unwrap(), "6\tregler\tspawn.model\t6");
    assert_eq!((e.sous, e.visee.as_deref()), (1, Some("spawn.model")));
    touche(&mut e, vk::ENTREE);
    assert_eq!(e.ordres.pop().unwrap(), "7\tagir\tspawn.vehicle");
    touche(&mut e, vk::GAUCHE);
    assert_eq!(e.sous, 0);
    touche(&mut e, vk::GAUCHE);
    assert_eq!(e.ordres.pop().unwrap(), "8\tregler\tspawn.model\t5");
    // Le bas de la liste, une recherche vide, et Échap : la fenêtre reste.
    touche(&mut e, vk::GAUCHE);
    e.derouler("spawn.model");
    dessiner(&mut e, &mut p, GRAND);
    taper(&mut e, &[vk::FIN, b'Z', b'Z', vk::BAS, vk::ENTREE, vk::RETOUR, vk::RETOUR, vk::ECHAP]);
    assert!(e.liste.is_none() && e.ouverte);
    touche(&mut e, vk::ECHAP);
    assert!(!e.ouverte);
    assert!(e.ordres.last().unwrap().ends_with("\tferme"));
}

#[test]
fn la_liste_se_prend_a_la_souris() {
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    e.aller_page(1);
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Commande(id("spawn.model")));
    assert!(e.liste.is_some());
    dessiner(&mut e, &mut p, GRAND);
    // Ce qui est dessous ne se clique plus à travers elle ; la molette la fait défiler, pas la page.
    let avant = e.mise.liste_max;
    assert!(avant > 0.0);
    e.molette(-20.0);
    assert_eq!(e.liste.as_ref().unwrap().defile, avant);
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Choix(14));
    assert_eq!(e.ordres, ["2\tregler\tspawn.model\t14"]);
    // Un clic au dehors la ferme sans rien choisir, et ne clique rien d'autre.
    cliquer(&mut e, &Cible::Commande(id("spawn.model")));
    dessiner(&mut e, &mut p, GRAND);
    let (x, y) = milieu(&e, &Cible::Page(0));
    e.appuyer(x, y, Instant::now());
    e.relacher(Instant::now());
    assert!(e.liste.is_none() && e.page == 1 && e.ordres.len() == 1);
    // Les flèches de chaque côté, et le bouton.
    cliquer(&mut e, &Cible::Apres(id("spawn.model")));
    cliquer(&mut e, &Cible::Bouton(id("spawn.model"), 0));
    assert_eq!(e.ordres[1..], [id("3\tregler\tspawn.model\t0"), id("4\tagir\tspawn.vehicle")]);
}

#[test]
fn le_menu_a_le_dernier_mot() {
    let mut e = etat_de(FR);
    let t = Instant::now();
    e.regler("player.god", 0.0, t);
    // Le menu n'a pas encore exécuté l'ordre : la valeur choisie reste. Une fois fait, la sienne revient.
    let ordre = e.ordre;
    assert!(e.recevoir(&FR.replacen("\t0\t1\n", &format!("\t{}\t1\n", ordre - 1), 1), t));
    assert_eq!(e.valeur(e.option("player.god").unwrap()), 0.0);
    assert!(e.recevoir(&FR.replacen("\t0\t1\n", &format!("\t{ordre}\t1\n"), 1), t));
    assert_eq!(e.valeur(e.option("player.god").unwrap()), 1.0, "le jeu a refusé : on le voit");
    // Un ordre jamais exécuté s'oublie.
    e.regler("player.god", 0.0, t);
    e.vieillir(t + ATTENTE);
    assert!(e.attendues.is_empty());
    // « B » : toujours là, rien à redessiner ; un silence se voit, et la nouvelle suivante aussi.
    assert!(!e.recevoir("B", t));
    assert!(e.vivant(t + Duration::from_millis(1400)) && !e.vivant(t + MUET));
    assert!(e.recevoir("B", t + Duration::from_secs(5)));
    // Une option partie pendant qu'on la vise, qu'on la tape ou qu'on la déroule.
    e.visee = Some(id("player.health"));
    e.taper("player.health", t);
    assert!(e.recevoir("V\t2\tfr\t100\t94\t0\t1\nC\ta\ta\tA\tB\n", t));
    assert!(e.visee.is_none() && e.saisie.is_none() && e.page == 0);
    e.touche(vk::BAS, 0, t);
    e.touche(vk::ENTREE, 0, t);
    // Des ordres absurdes ne partent pas.
    e.ordres.clear();
    e.regler("nulle.part", 3.0, t);
    e.agir("nulle.part", t);
    e.commander("nulle.part", t);
    assert!(e.ordres.len() <= 1, "{:?}", e.ordres);
}

/// Une page qui apparaît ou qui part (les options à l'essai qu'on cache) ne fait pas changer de page.
#[test]
fn la_page_se_garde_par_son_nom() {
    let mut e = etat_de(FR);
    let t = Instant::now();
    let police = "C\tpolice\tpolice\tPolice\tÉtoiles.\nS\tÉtoiles\t0\nO\tplayer.neverwanted\tt\tu\t0\t0\t1\t1\t0\t\t\tJamais recherché\tAucune étoile.\n";
    let trois = FR.replacen("C\tvehicules", &format!("{police}C\tvehicules"), 1);
    e.aller_page(1);
    e.deplies.insert(0);
    e.defile[1] = 40.0;
    assert!(e.recevoir(&trois, t));
    assert_eq!((e.page().unwrap().id.as_str(), &e.defile[..]), ("vehicules", &[0.0, 0.0, 40.0][..]));
    assert!(e.deplies.contains(&0) && e.deplies.len() == 1);
    assert!(e.recevoir(FR, t));
    assert_eq!((e.page().unwrap().id.as_str(), &e.defile[..]), ("vehicules", &[0.0, 40.0][..]));
    // Celle qu'on lisait est partie : la première.
    let (debut, fin) = (FR.find("C\tvehicules").unwrap(), FR.find("M\t3").unwrap());
    assert!(e.recevoir(&format!("{}{}", &FR[..debut], &FR[fin..]), t));
    assert_eq!((e.page().unwrap().id.as_str(), e.defile.len()), ("joueur", 1));
}

#[test]
fn les_valeurs_absurdes_ne_partent_pas() {
    let mut e = etat_de(FR);
    let t = Instant::now();
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300] {
        e.regler("player.health", v, t);
        e.regler("spawn.model", v, t);
        e.regler("player.god", v, t);
    }
    for o in &e.ordres {
        let v: f64 = o.rsplit('\t').next().unwrap().parse().unwrap();
        assert!(v.is_finite() && (0.0..=200.0).contains(&v), "{o}");
    }
}

#[test]
fn la_fenetre_reste_a_l_ecran() {
    let taille = [1452.0, 952.0];
    assert_eq!(carte::coin_de(None, GRAND, taille), (554.0, 244.0));
    // Un écran plus petit qu'elle ne fait pas de faute.
    carte::coin_de(Some((5.0, 5.0)), [320, 200], taille);
    let mut p = police::Polices::new();
    let mut e = etat_de(FR);
    for ecran in [[640, 360], [1280, 720], [3840, 2160], [5120, 1440], [1080, 1920]] {
        let t = dessiner(&mut e, &mut p, ecran);
        assert!(t.l <= ecran[0] as usize + 60 && t.h <= ecran[1] as usize + 60, "{ecran:?} : {} x {}", t.l, t.h);
    }
}

#[test]
fn elle_ne_se_redessine_que_si_elle_change() {
    let mut e = etat_de(FR);
    let avant = e.clone();
    assert!(memes(&avant, &e));
    e.touche(vk::BAS, 0, Instant::now());
    assert!(!memes(&avant, &e));
    // Sans modèle, elle se dessine aussi : le jeu démarre.
    let mut p = police::Polices::new();
    let mut vide = Etat::new();
    vide.ouvrir(Instant::now());
    let t = dessiner(&mut vide, &mut p, GRAND);
    assert!(t.px.iter().any(|c| c[3] > 200));
    vide.touche(vk::ENTREE, 0, Instant::now());
    vide.touche(vk::BAS, 0, Instant::now());
    vide.appuyer(700.0, 400.0, Instant::now());
    vide.molette(3.0);
    // Une couleur ne dépasse jamais sa transparence : c'est ce que la carte attend.
    assert!(t.px.iter().all(|c| c[..3].iter().all(|&v| v <= c[3])));
}

// ---------------------------------------------------------------- les images à regarder

fn morceau(png: &mut Vec<u8>, sorte: &[u8; 4], donnees: &[u8]) {
    png.extend((donnees.len() as u32).to_be_bytes());
    let debut = png.len();
    png.extend(sorte);
    png.extend(donnees);
    let mut somme = !0u32;
    for &b in &png[debut..] {
        somme ^= u32::from(b);
        for _ in 0..8 {
            somme = (somme >> 1) ^ (0xedb8_8320 & (somme & 1).wrapping_neg());
        }
    }
    png.extend((!somme).to_be_bytes());
}

pub(super) fn png(l: usize, h: usize, rvb: &[u8]) -> Vec<u8> {
    let mut brut = Vec::with_capacity((l * 3 + 1) * h);
    for rangee in rvb.chunks_exact(l * 3) {
        // Chaque pixel moins son voisin de gauche : se comprime bien mieux.
        brut.push(1);
        for (k, &v) in rangee.iter().enumerate() {
            brut.push(v.wrapping_sub(if k >= 3 { rangee[k - 3] } else { 0 }));
        }
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut tete = Vec::new();
    tete.extend((l as u32).to_be_bytes());
    tete.extend((h as u32).to_be_bytes());
    tete.extend([8, 2, 0, 0, 0]);
    morceau(&mut png, b"IHDR", &tete);
    let mut serre = vec![0u8; zlib_rs::compress_bound(brut.len())];
    let (idat, rc) = zlib_rs::compress_slice(&mut serre, &brut, zlib_rs::DeflateConfig::new(6));
    assert_eq!(rc, zlib_rs::ReturnCode::Ok);
    morceau(&mut png, b"IDAT", idat);
    morceau(&mut png, b"IEND", &[]);
    png
}

/// Un faux paysage, clair en haut et mouvementé en bas : le pire pour lire par-dessus.
fn paysage(l: usize, h: usize) -> Vec<u8> {
    let mut rvb = Vec::with_capacity(l * h * 3);
    for y in 0..h {
        for x in 0..l {
            let (u, v) = (x as f32 / l as f32, y as f32 / h as f32);
            let ciel = [1.0 - v * 0.2, 0.78 - v * 0.35, 0.62 + v * 0.1];
            let tour = ((u * 23.0).floor() * 1.7).sin() * 0.16 + 0.52;
            let c = if v > tour {
                let fenetre = ((u * 230.0).fract() > 0.55 && (v * 130.0).fract() > 0.5) as u8 as f32;
                let k = 0.16 + 0.05 * ((u * 23.0).floor() % 3.0);
                [k + fenetre * 0.7, k + fenetre * 0.5, k * 1.5 + fenetre * 0.25]
            } else {
                ciel
            };
            rvb.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    rvb
}

fn composer(fond: &mut [u8], l: usize, h: usize, t: &toile::Toile, x: i32, y: i32) {
    for (j, rangee) in t.px.chunks_exact(t.l).enumerate() {
        for (i, px) in rangee.iter().enumerate() {
            let (px_, py) = (x + i as i32, y + j as i32);
            if px_ >= 0 && py >= 0 && (px_ as usize) < l && (py as usize) < h {
                let a = &mut fond[(py as usize * l + px_ as usize) * 3..][..3];
                for k in 0..3 {
                    a[k] = (u32::from(px[k]) + (u32::from(a[k]) * (255 - u32::from(px[3])) + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}

/// L'image de l'écran entier, la fenêtre posée comme en jeu, et le pointeur s'il y en a un.
fn ecran_entier(t: &toile::Toile, ecran: [u32; 2], place: places::Place, souris: Option<(f32, f32)>) -> Vec<u8> {
    let [l, h] = ecran.map(|v| v as usize);
    let mut fond = paysage(l, h);
    let (x, y) = carte::coin_de(place, ecran, [t.l as f32, t.h as f32]);
    composer(&mut fond, l, h, t, x as i32, y as i32);
    if let Some((sx, sy)) = souris {
        let p = dessin::pointeur((h / 36).max(24));
        composer(&mut fond, l, h, &p, (x + sx) as i32, (y + sy) as i32);
    }
    fond
}

fn textes() -> Vec<(&'static str, String)> {
    match std::env::var_os("HNH_MENU_TEXTES").map(PathBuf::from) {
        Some(d) => ["fr", "en"].into_iter().map(|l| (l, std::fs::read_to_string(d.join(format!("{l}.txt"))).expect("le texte du menu"))).collect(),
        None => vec![("fr", FR.to_owned())],
    }
}

/// Chaque page, dépliée ou non, ne coupe aucun nom à sa taille normale.
#[test]
fn rien_ne_deborde() {
    let mut p = police::Polices::new();
    for (langue, texte) in textes() {
        let mut e = etat_de(&texte);
        for ecran in [GRAND, [1920, 1080]] {
            for page in 0..e.modele.as_ref().unwrap().pages.len() {
                e.aller_page(page);
                e.deplies.insert(page);
                // De haut en bas, un écran à la fois : tout y passe.
                e.defile.fill(0.0);
                loop {
                    dessiner(&mut e, &mut p, ecran);
                    assert!(e.mise.coupes.is_empty(), "{langue} {ecran:?} page {page} : {:?}", e.mise.coupes);
                    if e.defile[page] >= e.mise.defile_max {
                        break;
                    }
                    e.molette(-4.0);
                }
                // Et chaque liste ouverte, chaque aide, chaque case où l'on tape.
                for option in e.arrets() {
                    (e.zone, e.visee, e.suivre) = (Zone::Page, Some(option.clone()), true);
                    e.derouler(&option);
                    e.taper(&option, Instant::now());
                    dessiner(&mut e, &mut p, ecran);
                    assert!(e.mise.coupes.is_empty(), "{langue} {ecran:?} {option} : {:?}", e.mise.coupes);
                    (e.liste, e.saisie) = (None, None);
                    dessiner(&mut e, &mut p, ecran);
                    assert!(e.mise.coupes.is_empty(), "{langue} {ecran:?} {option} : {:?}", e.mise.coupes);
                }
            }
        }
    }
}

/// Écrit les images, si on le demande.
#[test]
fn les_images_a_regarder() {
    let Some(dossier) = std::env::var_os("HNH_MENU_IMAGES").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&dossier).unwrap();
    let mut p = police::Polices::new();
    for (langue, texte) in textes() {
        for ecran in [GRAND, [1920, 1080]] {
            let mut e = etat_de(&texte);
            let place = std::cell::Cell::new(None);
            let ecrire = |nom: &str, t: &toile::Toile, souris: Option<(f32, f32)>| {
                let rvb = ecran_entier(t, ecran, place.get(), souris);
                let nom = format!("{langue}-{}-{nom}.png", ecran[1]);
                std::fs::write(dossier.join(nom), png(ecran[0] as usize, ecran[1] as usize, &rvb)).unwrap();
            };
            let pages: Vec<String> = e.modele.as_ref().unwrap().pages.iter().map(|p| p.id.clone()).collect();
            // Combien coûte un dessin de la fenêtre, page après page, une fois les lettres connues.
            let mut temps = Vec::new();
            for k in (0..pages.len()).cycle().take(pages.len() * 6) {
                e.aller_page(k);
                let debut = Instant::now();
                dessiner(&mut e, &mut p, ecran);
                temps.push(debut.elapsed().as_secs_f64() * 1000.0);
            }
            let mut suite = temps.split_off(pages.len());
            suite.sort_by(f64::total_cmp);
            let dit = format!("{langue} {ecran:?} : milieu {:.1} ms, pire {:.1} ms\n", suite[suite.len() / 2], suite[suite.len() - 1]);
            std::fs::write(dossier.join(format!("{langue}-{}-temps.txt", ecran[1])), dit).unwrap();
            for (k, page) in pages.iter().enumerate() {
                e.aller_page(k);
                e.zone = Zone::Page;
                e.visee = e.arrets().into_iter().nth(1);
                let t = dessiner(&mut e, &mut p, ecran);
                ecrire(&format!("{}-{page}", k + 1), &t, None);
                if e.modele.as_ref().unwrap().pages[k].sections.iter().any(|s| s.avancee) || e.mise.defile_max > 0.0 {
                    // Le bas de la page, tout déplié.
                    e.deplies.insert(k);
                    e.visee = e.arrets().pop();
                    dessiner(&mut e, &mut p, ecran);
                    e.molette(-1000.0);
                    let t = dessiner(&mut e, &mut p, ecran);
                    ecrire(&format!("{}-{page}-bas", k + 1), &t, None);
                    e.deplies.remove(&k);
                }
            }
            // Une liste ouverte, une valeur qui se tape, à la souris.
            let choix = e.modele.as_ref().unwrap().pages.iter().enumerate().find_map(|(k, p)| {
                p.sections.iter().filter(|s| !s.avancee).flat_map(|s| &s.options).filter(|o| o.choix.len() > CHERCHER).map(|o| (k, o.id.clone())).next()
            });
            if let Some((k, option)) = choix {
                e.aller_page(k);
                e.zone = Zone::Page;
                e.defile.fill(0.0);
                e.visee = Some(option.clone());
                e.suivre = true;
                dessiner(&mut e, &mut p, ecran);
                e.derouler(&option);
                dessiner(&mut e, &mut p, ecran);
                let n = e.mise.zones.iter().filter_map(|(_, c)| if let Cible::Choix(k) = c { Some(*k) } else { None }).nth(3).unwrap_or(0);
                let ici = milieu(&e, &Cible::Choix(n));
                e.a_la_souris = true;
                e.bouger(ici.0, ici.1, Instant::now());
                let t = dessiner(&mut e, &mut p, ecran);
                ecrire("liste", &t, Some(ici));
                e.liste = None;
            }
            e.aller_page(0);
            e.defile.fill(0.0);
            dessiner(&mut e, &mut p, ecran);
            if let Some(Cible::Valeur(option)) = e.mise.zones.iter().map(|z| z.1.clone()).find(|c| matches!(c, Cible::Valeur(_))) {
                let ici = milieu(&e, &Cible::Valeur(option.clone()));
                cliquer(&mut e, &Cible::Valeur(option));
                e.touche(b'7', 0, Instant::now());
                e.touche(b'5', 0, Instant::now());
                e.a_la_souris = true;
                let t = dessiner(&mut e, &mut p, ecran);
                ecrire("saisie", &t, Some(ici));
            }
            // Tirée par sa barre vers un bord : elle s'arrête à l'écran, et le pied dit comment faire.
            let mut e = etat_de(&texte);
            dessiner(&mut e, &mut p, ecran);
            let ici = milieu(&e, &Cible::Barre);
            e.a_la_souris = true;
            e.bouger(ici.0, ici.1, Instant::now());
            let t = dessiner(&mut e, &mut p, ecran);
            place.set(Some((0.0, 0.42)));
            ecrire("deplacee", &t, Some(ici));
            place.set(None);
            let mut vide = Etat::new();
            vide.anglais = langue == "en";
            vide.ouvrir(Instant::now());
            let t = dessiner(&mut vide, &mut p, ecran);
            ecrire("attente", &t, None);
        }
    }
}

#[test]
fn studio_online_ouverture_clics_et_reprise() {
    let source = concat!(
        "V\t2\tfr\t100\t95\t0\t1\nA\tcreateur\t1\n",
        "C\tonline\tjoueur\tEn ligne\tMa session\n",
        "C\tcreateur\tjoueur\tMon personnage\tPersonnalise ton apparence sur ce PC.\n",
        "S\tVisage et coiffure\t0\n");
    let mut modele=source.to_owned();
    for (n, nom, choix) in [
        (8,"Visage","Origine\tVisage 02"),(2,"Coiffure","Origine\tRideau\tCourte\tMi-longue"),
        (12,"Couleur des cheveux","Origine\tChâtain"),(5,"Sourcils","Origine\tForme 02"),
        (6,"Couleur des sourcils","Origine\tBrun"),(1,"Corpulence","Origine\t+1"),
        (3,"Musculature","Origine\t+1"),(9,"Haut","Origine\tT-shirt"),
        (10,"Pantalon","Origine\tJean"),(11,"Chaussures","Origine\tBaskets"),(4,"Collier","Origine\tChaîne")
    ] {
        if n==1 { modele.push_str("S\tSilhouette\t0\n"); }
        if n==9 { modele.push_str("S\tTenue\t0\n"); }
        modele.push_str(&format!("O\tonline.perso.trait.{n}\tc\tue\t0\t0\t1\t1\t0\t\t\t{nom}\tClique pour ouvrir la liste.\nL\tonline.perso.trait.{n}\t{choix}\n"));
    }
    modele.push_str("S\tMon choix\t0\nO\tonline.perso.apercu\tb\tue\tAperçu\t0\t0\t0\t0\t\t\tEssayer mes choix\tVoir le résultat.\nO\tonline.perso.enregistrer\tb\tue\tEnregistrer\t0\t0\t0\t0\t\t\tGarder ce personnage\tMémoriser sur ce PC.\n");
    let mut p=police::Polices::new();
    for ecran in [[1280,720],[1920,1080],GRAND,[3440,1440]] {
        let t=Instant::now();
        let mut e=Etat::new();
        e.recevoir(&modele,t);
        assert!(!e.proposer_creation(&modele,false,t));
        assert!(e.proposer_creation(&modele,true,t));
        assert!(e.ouverte&&e.atelier());
        assert_eq!(e.ordres.len(),1);
        assert!(!e.proposer_creation(&modele,true,t));
        let toile=dessiner(&mut e,&mut p,ecran);
        let coin=carte::coin_de(e.emplacement(),ecran,[toile.l as f32,toile.h as f32]);
        assert!(coin.0>ecran[0] as f32*0.55);
        assert!(toile.h<=ecran[1] as usize);
        if let Some(dir)=std::env::var_os("HNH_STUDIO_APERCU") {
            let mut pixels=vec![15;toile.l*toile.h*3];
            composer(&mut pixels,toile.l,toile.h,&toile,0,0);
            std::fs::write(PathBuf::from(dir).join(format!("studio-{}.png",ecran[0])),png(toile.l,toile.h,&pixels)).unwrap();
        }
        let id="online.perso.trait.2".to_owned();
        cliquer(&mut e,&Cible::Commande(id.clone()));
        assert!(e.liste.is_some());
        dessiner(&mut e,&mut p,ecran);
        cliquer(&mut e,&Cible::Choix(1));
        assert!(e.ordres.last().unwrap().contains("\tregler\tonline.perso.trait.2\t1"));
        dessiner(&mut e,&mut p,ecran);
        for id in ["apercu","enregistrer"]{
            cliquer(&mut e,&Cible::Commande(format!("online.perso.{id}")));
            assert!(e.ordres.last().unwrap().ends_with(&format!("\tagir\tonline.perso.{id}")));
        }
        e.fermer(t);
        assert!(!e.proposer_creation(&modele,true,t));
        assert!(!e.ouverte);
        e.recevoir("V\t2\tfr\t100\t95\t4\t1\nC\tonline\tjoueur\tEn ligne\tMa session\nC\tcreateur\tjoueur\tMon personnage\t...\nS\tMoi\t0\nO\tonline.perso.ouvrir\tb\tue\tModifier\t0\t0\t0\t0\t\t\tMon personnage\tAide\n",t);
        assert!(e.page().is_some_and(|p|p.id=="online"));
    }
}
