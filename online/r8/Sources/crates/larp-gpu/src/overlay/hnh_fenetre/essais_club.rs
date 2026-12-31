//! Les essais des lignes du HNH Club : Entrée sur une carte, le point de couleur, le nombre à côté de la page, le nom de la fenêtre, la page
//! où elle s'ouvre.

use super::essais::{GRAND, dessiner, etat_de};
use super::*;

const CLUB: &str = "V\t2\tfr\t100\t94\t0\t1\nC\tonline\tmonde\tHNH Club\tAna · 2 joueurs\nS\tDans la partie\t0\n\
O\tonline.joueur.1\ti\tu\t50 m\t0\t0\t0\t0\t\tonline.mots.1=Message|online.plus.1=Plus\tZoé · à pied\tMembre.\n\
P\tonline.joueur.1\t54F4E3\n\
O\tonline.etat\ti\tu\touverte\t0\t0\t0\t0\t\t\tEn ce moment\tTout va bien.\n\
O\tonline.annonces\tt\tu\t1\t0\t1\t1\t0\t\t\tMe dire quand un ami se connecte\tUn mot discret.\n";

#[test]
fn entree_sur_une_carte_va_a_son_premier_bouton() {
    let mut e = etat_de(CLUB);
    let t = Instant::now();
    (e.zone, e.visee, e.sous) = (Zone::Page, Some("online.joueur.1".to_owned()), 0);
    e.touche(vk::ENTREE, 0, t);
    assert!(e.sous == 1 && e.ordres.is_empty(), "le premier appui ne fait que choisir");
    e.touche(vk::ENTREE, 0, t);
    assert!(e.ordres.iter().any(|o| format!("{o:?}").contains("online.mots.1")), "{:?}", e.ordres);
    // Sans bouton, elle n'a toujours rien à faire.
    (e.visee, e.sous) = (Some("online.etat".to_owned()), 0);
    e.ordres.clear();
    e.touche(vk::ENTREE, 0, t);
    assert!(e.sous == 0 && e.ordres.is_empty());
}

#[test]
fn le_point_se_dessine_et_le_compte_remplace_celui_des_options() {
    let mut p = police::Polices::new();
    let sans = CLUB.replace("P\tonline.joueur.1\t54F4E3\n", "");
    let image = |p: &mut police::Polices, texte: &str| {
        let t = dessiner(&mut etat_de(texte), p, GRAND);
        t.px.clone()
    };
    let (avec_point, sans_point) = (image(&mut p, CLUB), image(&mut p, &sans));
    assert!(avec_point != sans_point);
    // Un compte de zéro : aucun nombre, même avec des options allumées ; un compte de un : le même dessin qu'une option.
    let (zero, un) = (image(&mut p, &format!("{CLUB}N\tonline\t0\n")), image(&mut p, &format!("{CLUB}N\tonline\t1\n")));
    assert!(zero != avec_point && un == avec_point);
}

#[test]
fn un_autre_nom_ne_change_que_la_barre_du_haut() {
    let mut p = police::Polices::new();
    let mut image = |suite: &str| {
        let mut e = etat_de(&format!("{CLUB}{suite}"));
        let t = dessiner(&mut e, &mut p, GRAND);
        let barre = e.mise.zones.iter().find(|z| z.1 == Cible::Barre).unwrap().0;
        (t.l * barre.bas().ceil() as usize, t.px.clone())
    };
    let (sous, sans) = image("");
    assert!(sous > 0 && sous < sans.len());
    // Le nom d'avant, dit en toutes lettres : la même image au point près, avec le compte, les aides et le pied.
    assert!(image("T\tMods\tF4\n").1 == sans);
    let club = image("T\tClub\tF4\n").1;
    assert!(club != sans && club[sous..] == sans[sous..]);
    // Une autre touche : ce sont les réglages, et tout cela change.
    assert!(image("T\tMods\tF10\n").1[sous..] != sans[sous..]);
}

#[test]
fn pendant_une_partie_elle_se_rouvre_sur_le_club() {
    let t = Instant::now();
    let toutes = format!("{CLUB}C\tarmes\tarmes\tArmes\tMes armes.\nS\tMunitions\t0\nO\tarmes.plein\tb\tu\tRemplir\t0\t0\t0\t0\t\t\tTout remplir\tPartout.\n");
    let mut e = etat_de(&toutes);
    e.aller_page(1);
    assert_eq!(e.page().unwrap().id, "armes");
    e.fermer(t);
    // Fermée, le menu n'envoie plus que la page commune (hnh_fenetre.hpp, Repliee) ; rouverte, toutes.
    e.recevoir(CLUB, t);
    e.ouvrir(t);
    e.recevoir(&toutes, t);
    assert_eq!(e.page().unwrap().id, "online");
}
