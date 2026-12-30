use std::collections::BTreeMap;
use std::sync::Mutex;

use super::*;
use crate::pieces::hnh_sommets::{Boite as Grille, Format, faux};

const TETE: Nom = (0x5D03_373B, 5042);
/// La place de la peau dans le tas inventé, et celle d'une autre texture.
const PLACE: u32 = 77;
const AUTRE: u32 = 78;

/// Un jeu inventé : des morceaux avec leurs octets, un tas qui nomme deux textures.
#[derive(Default)]
struct Etat {
    morceaux: BTreeMap<u64, (Etendue, Vec<u8>)>,
    tampons: HashMap<u32, u64>,
    illisible: bool,
    /// Le jeu reprend le morceau au milieu de sa lecture.
    repris: bool,
    lectures: u32,
}

#[derive(Clone, Default)]
struct Faux(Arc<Mutex<Etat>>);

impl Faux {
    /// Un morceau de ces octets ; son adresse.
    fn poser(&self, rang: u64, objet: usize, octets: Vec<u8>) -> u64 {
        let adresse = 0x5000_0000 + rang * 0x10_0000;
        let e = Etendue { adresse, rang, jeu: adresse as usize * 2, taille: octets.len(), objet, ecrit: false };
        self.0.lock().unwrap().morceaux.insert(adresse, (e, octets));
        adresse
    }

    fn octets(&self, adresse: u64) -> Vec<u8> {
        self.0.lock().unwrap().morceaux[&adresse].1.clone()
    }
}

impl Monde for Faux {
    fn morceau(&self, adresse: u64) -> Option<Etendue> {
        let g = self.0.lock().unwrap();
        g.morceaux.range(..=adresse).next_back().map(|(_, (e, _))| *e).filter(|e| adresse < e.adresse + e.taille as u64)
    }

    fn voisins(&self, de: &Etendue) -> Vec<Etendue> {
        let g = self.0.lock().unwrap();
        g.morceaux.values().map(|(e, _)| *e).filter(|e| e.rang != de.rang && e.objet == de.objet).collect()
    }

    fn lire(&self, jeu: usize, vers: &mut [u8]) -> bool {
        let mut g = self.0.lock().unwrap();
        g.lectures += 1;
        if g.illisible {
            return false;
        }
        let Some((e, b)) = g.morceaux.values().find(|(e, _)| (e.jeu..e.jeu + e.taille).contains(&jeu)) else { return false };
        let (at, adresse) = (jeu - e.jeu, e.adresse);
        let Some(b) = b.get(at..at + vers.len()) else { return false };
        vers.copy_from_slice(b);
        if g.repris {
            g.morceaux.get_mut(&adresse).unwrap().0.rang += 1000;
        }
        true
    }

    fn texture(&self, _: u64, place: u32) -> Option<Nom> {
        match place {
            PLACE => Some(TETE),
            AUTRE => Some((0x1234_ABCD, 7)),
            _ => None,
        }
    }

    fn tampon(&self, _: u64, place: u32) -> Option<u64> {
        self.0.lock().unwrap().tampons.get(&place).copied()
    }
}

/// Un relevé dans un dossier à lui, effacé à la fin de l'essai.
struct Essai {
    releve: Releve<Faux>,
    monde: Faux,
    racine: PathBuf,
}

impl Drop for Essai {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.racine);
    }
}

fn racine(nom: &str) -> PathBuf {
    let racine = std::env::temp_dir().join(format!("larp-hnh-tete-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&racine);
    racine
}

fn essai(nom: &str) -> Essai {
    let (monde, racine) = (Faux::default(), racine(nom));
    Essai { releve: Releve::ouvrir(monde.clone(), &racine, vec![TETE]).unwrap(), monde, racine }
}

impl Essai {
    fn texte(&self) -> String {
        std::fs::read_to_string(self.racine.join("releve.txt")).unwrap()
    }

    fn lignes(&self, mot: &str) -> Vec<String> {
        self.texte().lines().filter(|l| l.split(' ').next() == Some(mot)).map(str::to_owned).collect()
    }

    fn fichiers(&self) -> Vec<String> {
        let mut noms: Vec<_> =
            std::fs::read_dir(&self.racine).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        noms.retain(|n| n.ends_with(".bin"));
        noms.sort();
        noms
    }
}

fn valeur<'a>(ligne: &'a str, mot: &str) -> Option<&'a str> {
    ligne.split(' ').find_map(|m| m.strip_prefix(mot)?.strip_prefix('='))
}

/// Un maillage de `n` sommets dans la boîte d'une tête, décalé de `ecart` mètres.
fn maillage(n: usize, graine: u64, ecart: f32) -> (Vec<u8>, Vec<u8>) {
    let mut h = faux::Hasard(graine);
    let mut boite: Grille = faux::boite(0);
    boite.coin.iter_mut().for_each(|c| *c += ecart);
    let coins = boite.coins();
    let points: Vec<_> = (0..n).map(|_| h.dans(coins)).collect();
    (faux::sommets(Format::Boite, boite, &points), faux::blocs(n))
}

fn plan(nom: &str) -> Arc<Plan> {
    let lus = programme_de_pixels();
    let sommets = programme_de_maillage();
    let etages = [
        Etage { sorte: "mesh", nom: "MS_VS_PedTransformPreSkinD_00000000", empreinte: "fedcba9876543210", lus: &sommets },
        Etage { sorte: "pixel", nom, empreinte: "0123456789abcdef", lus: &lus },
    ];
    Arc::new(Plan::lire(&etages).unwrap())
}

fn dessin(sommets: u64, bruts: &[u64], places: &[u32], personnage: Option<u32>, image: u64) -> Vu {
    Vu::Dessin(Dessin { plan: plan("PS_DeferredPed"), image, sommets, bruts: bruts.to_vec(), places: places.to_vec(), tas: 0, personnage })
}

const fn lu(kind: ResourceType, root: RootType, place: u32, registre: u32, pas: u32, dwords: u8, slot: u8) -> UsedResource {
    UsedResource { kind, root, table_offset_dwords: place, lower_bound: registre, stride: pas, dwords, user_data: 0, slot }
}

/// Ce que lisent `PS_DeferredPedTexturedNC` et `MS_VS_PedTransformPreSkinD` : les places relevées dans leur code.
fn programme_de_pixels() -> Vec<UsedResource> {
    use ResourceType::{Cbv, Srv};
    use RootType::{Constants, Table};
    vec![
        lu(Srv, Table, 8, 28, 416, 4, 0),
        lu(Srv, Table, 160, 263, 1, 4, 0),
        lu(Srv, Table, 688, 32, 1, 4, 0),
        lu(Srv, Table, 712, 7, 48, 4, 0),
        lu(Srv, Table, 968, 187, 4, 8, 0),
        lu(Srv, Table, 16, 9, 68, 4, 1),
        lu(Cbv, Table, 88, 4, 0, 4, 1),
        lu(Cbv, Table, 0, 7, 0, 4, 2),
        lu(Cbv, Constants, 0, 500, 0, 4, 4),
    ]
}

fn programme_de_maillage() -> Vec<UsedResource> {
    use ResourceType::{Cbv, Srv};
    use RootType::{Constants, Descriptor, Table};
    vec![
        lu(Srv, Table, 160, 260, 1, 4, 0),
        lu(Srv, Table, 712, 7, 48, 4, 0),
        lu(Srv, Table, 0, 8, 128, 4, 1),
        lu(Srv, Table, 16, 9, 68, 4, 1),
        lu(Srv, Table, 24, 78, 1, 4, 1),
        lu(Srv, Descriptor, 0, 0, 1, 4, 3),
        lu(Cbv, Constants, 0, 500, 0, 4, 4),
    ]
}

/// `CS_BlendshapeTranslationsHSSGraphOutputExtract`.
fn programme_des_formes() -> Vec<UsedResource> {
    use ResourceType::{Cbv, Srv, Uav};
    use RootType::{Constants, Table};
    vec![
        lu(Srv, Table, 0, 72, 1, 4, 0),
        lu(Srv, Table, 8, 76, 1, 4, 0),
        lu(Srv, Table, 16, 75, 4, 4, 0),
        lu(Uav, Table, 40, 6, 1, 4, 0),
        lu(Cbv, Table, 56, 5, 0, 4, 0),
        lu(Cbv, Constants, 0, 500, 0, 4, 1),
    ]
}

fn calcul(vues: &[(usize, u64)], places: &[u32]) -> Vu {
    let lus = programme_des_formes();
    let nom = "CS_BlendshapeTranslationsHSSGraphOutputExtract_d48f874f";
    let plan = Plan::lire(&[Etage { sorte: "compute", nom, empreinte: "00112233445566aa", lus: &lus }]).unwrap();
    let vues = vues.iter().map(|&(i, a)| (i, a, 64)).collect();
    Vu::Calcul(Calcul { plan: Arc::new(plan), vues, places: places.to_vec(), tas: 0 })
}

#[test]
fn names_are_read_as_the_other_surveys_write_them() {
    assert_eq!(nom(PEAU), Some(TETE));
    assert_eq!(nom(" 5d03373b-0 "), Some((0x5D03_373B, 0)));
    assert_eq!(en_clair(TETE), PEAU);
    assert_eq!(en_clair((0xAB, 3)), "000000AB-3");
    for faux in ["", "5D03373B", "5D03373-5042", "5D03373B5042", "5D03373B-", "5D03373B-x", "ZZZZZZZZ-1", "5D03373B-5042-1"] {
        assert_eq!(nom(faux), None, "{faux}");
    }
}

#[test]
fn the_plan_finds_what_the_titles_programs_bind_and_leaves_the_rest() {
    let p = plan("PS_DeferredPedTexturedNC_098f3f41");
    assert!(!p.calcul && !p.visage());
    assert_eq!((p.nom.as_str(), p.empreinte.as_str()), ("PS_DeferredPedTexturedNC_098f3f41", "0123456789abcdef"));
    assert_eq!(p.avec, "MS_VS_PedTransformPreSkinD_00000000");
    assert_eq!((&p.sommets[..], &p.racines[..]), (&[3][..], &[4][..]));
    // Les seuls grands tampons du programme de pixels : ceux du programme de maillage n'ont pas de texture.
    assert_eq!(p.matieres, [(0, 160), (0, 688)]);
    assert_eq!(p.constantes, [(1, 88), (2, 0)]);
    assert_eq!((p.fiche, p.instances), (Some((1, 16)), Some((0, 712))));
    assert_eq!(p.vues, [Vue { racine: 1, place: 24, registre: 78, pas: 1, ecrite: false }]);
    let (pixels, sommets, formes) = (programme_de_pixels(), programme_de_maillage(), programme_des_formes());
    let etage = |sorte, nom, lus| Etage { sorte, nom, empreinte: "", lus };
    // Une ombre n'a pas de programme de pixels ; un décor n'est pas un personnage ; sans tampon de sommets, rien à lire.
    assert_eq!(Plan::lire(&[etage("mesh", "MS_VS_PedTransformD", &sommets)]), None);
    assert_eq!(Plan::lire(&[etage("mesh", "MS_VS_Building", &sommets), etage("pixel", "PS_Building", &pixels)]), None);
    assert_eq!(Plan::lire(&[etage("mesh", "MS_VS_Ped", &pixels), etage("pixel", "PS_Ped", &pixels)]), None);
    assert_eq!(Plan::lire(&[]), None);
    let c = Plan::lire(&[etage("compute", "CS_BlendshapeTranslationsHSSGraphOutputExtract_d48f874f", &formes)]).unwrap();
    assert!(c.calcul && c.visage());
    assert_eq!(c.vues.iter().map(|v| (v.registre, v.ecrite)).collect::<Vec<_>>(), [(72, false), (76, false), (75, false), (6, true)]);
    assert_eq!(c.constantes, [(0, 56)]);
    assert!(!Plan::lire(&[etage("compute", "CS_PedStandardSkinning_0_15f19d85", &formes)]).unwrap().visage());
    assert_eq!(Plan::lire(&[etage("compute", "CS_Clouds", &formes)]), None);
}

#[test]
fn a_head_is_known_by_its_skin_and_written_as_the_title_has_it() {
    let mut e = essai("peau");
    let (sommets, blocs) = maillage(50, 1, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets.clone()), e.monde.poser(11, 1, blocs.clone()));
    // Le même dessin sans la peau : rien.
    e.releve.vu(dessin(a, &[b], &[AUTRE, 5], Some(3), 100)).unwrap();
    assert_eq!(e.texte(), "# HNH releve de tete 1\n");
    assert!(e.fichiers().is_empty());
    for image in 101..104 {
        e.releve.vu(dessin(a, &[b], &[5, AUTRE, PLACE], Some(3), image)).unwrap();
    }
    let ligne = &e.lignes("maillage")[..];
    assert_eq!(ligne.len(), 1, "une seule fois : {ligne:?}");
    let ligne = &ligne[0];
    let attendu = [
        ("n", "1"),
        ("genre", "tete"),
        ("programme", "0123456789abcdef"),
        ("groupe", "PS_DeferredPed"),
        ("avec", "MS_VS_PedTransformPreSkinD_00000000"),
        ("texture", PEAU),
        ("personnage", "3"),
        ("sommets", "001-sommets.bin"),
        ("blocs", "002-blocs.bin"),
        ("nombre", "50"),
        ("triangles", "17"),
        ("position", "x24y24z16,8,128"),
        ("normale", "5,4,528"),
        ("uv0", "9,4,728"),
        ("couleur", "0,0,0"),
        ("flux", "0:1,8,128;2:5,4,528;3:9,4,728"),
    ];
    for (mot, voulu) in attendu {
        assert_eq!(valeur(ligne, mot), Some(voulu), "{mot} dans {ligne}");
    }
    assert_eq!(valeur(ligne, "decalage"), None);
    // Les octets du jeu, tels quels, et leur empreinte.
    assert_eq!(std::fs::read(e.racine.join("001-sommets.bin")).unwrap(), sommets);
    assert_eq!(std::fs::read(e.racine.join("002-blocs.bin")).unwrap(), blocs);
    let tampons = e.lignes("tampon");
    assert_eq!(tampons.len(), 2);
    assert_eq!(valeur(&tampons[0], "empreinte"), Some(blake3::hash(&sommets).to_hex().as_str()));
    assert_eq!(valeur(&tampons[0], "taille"), Some(sommets.len().to_string().as_str()));
    assert_eq!(valeur(&tampons[1], "empreinte"), Some(blake3::hash(&blocs).to_hex().as_str()));
    // La boîte est celle des sommets.
    let boite: Vec<f32> = valeur(ligne, "boite").unwrap().split(',').map(|x| x.parse().unwrap()).collect();
    let vraie = Entete::lire(&sommets, sommets.len()).unwrap().bornes(&sommets, 50).unwrap();
    assert!(boite.iter().zip(vraie.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-5), "{boite:?} {vraie:?}");
    assert_eq!(e.lignes("texture").len(), 1);
    assert_eq!(valeur(&e.lignes("texture")[0], "indice"), Some("77"));
    // La peau et l'autre matière du même tampon se disent, une fois chacune.
    assert_eq!(e.lignes("matiere").len(), 1);
    e.releve.vu(dessin(a, &[b], &[AUTRE], Some(3), 104)).unwrap();
    assert_eq!(valeur(&e.lignes("matiere")[1], "textures"), Some("1234ABCD-7"));
    assert_eq!(e.fichiers().len(), 2);
}

#[test]
fn what_was_made_with_the_head_or_drawn_by_its_character_is_written_beside_it() {
    let mut e = essai("voisins");
    let poser = |rang, objet, n, ecart| {
        let (sommets, blocs) = maillage(n, rang, ecart);
        (e.monde.poser(rang, objet, sommets), e.monde.poser(rang + 1, objet, blocs))
    };
    let tete = poser(10, 1, 50, 0.0);
    // Créés avec elle : un autre niveau de détail, et un maillage qui est ailleurs dans le corps.
    let detail = poser(20, 1, 23, 0.0);
    let main = poser(30, 1, 31, 0.6);
    // Ailleurs dans le jeu : les cheveux du même personnage, ses pieds, et la tête d'un autre.
    let cheveux = poser(1000, 2, 40, 0.02);
    let pieds = poser(1100, 2, 41, -0.8);
    let autre = poser(2000, 3, 60, 0.0);
    // Les cheveux passent avant la tête, dans la même image ; ceux-là vus il y a longtemps ne disent rien.
    e.releve.vu(dessin(cheveux.0, &[cheveux.1], &[AUTRE], Some(3), 100)).unwrap();
    e.releve.vu(dessin(autre.0, &[autre.1], &[AUTRE], Some(3), 60)).unwrap();
    e.releve.vu(dessin(tete.0, &[tete.1], &[PLACE], Some(3), 100)).unwrap();
    e.releve.vu(dessin(pieds.0, &[pieds.1], &[AUTRE], Some(3), 101)).unwrap();
    e.releve.vu(dessin(autre.0, &[autre.1], &[AUTRE], Some(4), 101)).unwrap();
    let lignes = e.lignes("maillage");
    let vus: Vec<_> = lignes
        .iter()
        .map(|l| (valeur(l, "genre").unwrap(), valeur(l, "par").unwrap(), valeur(l, "nombre").unwrap(), valeur(l, "triangles").unwrap()))
        .collect();
    assert_eq!(vus, [("tete", "peau", "50", "17"), ("voisin", "ressource", "23", "8"), ("voisin", "personnage", "40", "14")]);
    let ecrit = |a: u64| e.fichiers().iter().any(|f| std::fs::read(e.racine.join(f)).unwrap() == e.monde.octets(a));
    assert!(ecrit(detail.0) && ecrit(detail.1) && ecrit(cheveux.0) && ecrit(cheveux.1));
    assert!(!ecrit(main.0) && !ecrit(pieds.0) && !ecrit(autre.0));
    // Le niveau de détail est dessiné avec la peau un peu plus tard : c'est une tête, et la ligne revient avec le même numéro.
    e.releve.vu(dessin(detail.0, &[detail.1], &[PLACE], Some(3), 200)).unwrap();
    let derniere = e.lignes("maillage").pop().unwrap();
    assert_eq!((valeur(&derniere, "n"), valeur(&derniere, "genre")), (Some("2"), Some("tete")));
    assert_eq!(e.fichiers().len(), 6, "rien d'écrit deux fois");
    // Une tête sans personnage connu n'attire personne.
    let mut e = essai("sans-personnage");
    let (sommets, blocs) = maillage(9, 5, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets), e.monde.poser(11, 1, blocs));
    let (sommets, blocs) = maillage(12, 6, 0.0);
    let (c, d) = (e.monde.poser(500, 2, sommets), e.monde.poser(501, 2, blocs));
    e.releve.vu(dessin(c, &[d], &[AUTRE], None, 100)).unwrap();
    e.releve.vu(dessin(a, &[b], &[PLACE], None, 100)).unwrap();
    assert_eq!(e.lignes("maillage").len(), 1);
}

#[test]
fn a_mesh_with_no_triangles_gets_them_from_a_later_draw_and_two_sets_of_triangles_are_two_meshes() {
    let mut e = essai("triangles");
    let (sommets, blocs) = maillage(30, 1, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets), e.monde.poser(900, 2, blocs));
    e.releve.vu(dessin(a, &[], &[PLACE], None, 1)).unwrap();
    assert_eq!(valeur(&e.lignes("maillage")[0], "blocs"), None);
    assert_eq!(valeur(&e.lignes("maillage")[0], "nombre"), Some("30"));
    e.releve.vu(dessin(a, &[b], &[PLACE], None, 2)).unwrap();
    let lignes = e.lignes("maillage");
    assert_eq!((lignes.len(), valeur(&lignes[1], "n"), valeur(&lignes[1], "triangles")), (2, Some("1"), Some("10")));
    // Les mêmes sommets avec d'autres triangles : un autre maillage, le même fichier de sommets.
    let c = e.monde.poser(901, 2, faux::blocs(12));
    e.releve.vu(dessin(a, &[c], &[PLACE], None, 3)).unwrap();
    let lignes = e.lignes("maillage");
    assert_eq!((valeur(&lignes[2], "n"), valeur(&lignes[2], "sommets")), (Some("2"), Some("001-sommets.bin")));
    assert_eq!(e.fichiers().len(), 3);
    // Des blocs qui nomment un sommet de trop ne sont pas les siens.
    let trop = e.monde.poser(902, 2, faux::blocs(31));
    let (sommets, _) = maillage(30, 2, 0.0);
    let d = e.monde.poser(20, 1, sommets);
    e.releve.vu(dessin(d, &[trop], &[PLACE], None, 4)).unwrap();
    assert_eq!(valeur(e.lignes("maillage").last().unwrap(), "blocs"), None);
}

#[test]
fn what_cannot_be_read_is_tried_ten_times_and_never_half_written() {
    let mut e = essai("illisible");
    let (sommets, blocs) = maillage(20, 1, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets), e.monde.poser(11, 1, blocs));
    e.monde.0.lock().unwrap().illisible = true;
    for image in 0..30 {
        e.releve.vu(dessin(a, &[b], &[PLACE], None, image)).unwrap();
    }
    assert!(e.fichiers().is_empty() && e.lignes("maillage").is_empty());
    assert_eq!(e.lignes("refus").len(), 1, "la même raison ne se dit qu'une fois");
    assert!(e.lignes("refus")[0].ends_with("pourquoi=une_page_n'est_pas_lisible"));
    assert_eq!(e.monde.0.lock().unwrap().lectures, ESSAIS);
    assert!(e.releve.premiere_tete.is_none(), "rien d'écrit : la recherche continue");
    // La carte y écrit ; le jeu le reprend pendant la lecture ; ce ne sont pas des sommets ; il n'y a plus de morceau.
    let mut e = essai("refus");
    let (sommets, _) = maillage(20, 1, 0.0);
    let ecrit = e.monde.poser(10, 1, sommets.clone());
    e.monde.0.lock().unwrap().morceaux.get_mut(&ecrit).unwrap().0.ecrit = true;
    let zeros = e.monde.poser(20, 1, vec![0; 4096]);
    for a in [ecrit, zeros, 0x1234] {
        e.releve.vu(dessin(a, &[], &[PLACE], None, 1)).unwrap();
    }
    let repris = e.monde.poser(30, 1, sommets);
    e.monde.0.lock().unwrap().repris = true;
    e.releve.vu(dessin(repris, &[], &[PLACE], None, 1)).unwrap();
    assert_eq!(e.lignes("refus").len(), 4, "{}", e.texte());
    assert!(e.fichiers().is_empty() && e.lignes("maillage").is_empty());
}

#[test]
fn the_survey_stays_in_its_bounds_and_closes() {
    let mut e = essai("bornes");
    for i in 0..80 {
        let (sommets, blocs) = maillage(5, i, 0.0);
        let (a, b) = (e.monde.poser(1000 * i + 10, i as usize, sommets), e.monde.poser(1000 * i + 11, i as usize, blocs));
        e.releve.vu(dessin(a, &[b], &[PLACE], None, i)).unwrap();
        assert_eq!(e.releve.battre(Instant::now()).unwrap(), i >= 63, "{i}");
    }
    assert_eq!(e.lignes("maillage").len(), MAILLAGES);
    // Tous ont les mêmes triangles : un seul fichier de blocs.
    assert_eq!(e.fichiers().len(), MAILLAGES + 1);
    e.releve.finir().unwrap();
    assert!(e.texte().ends_with(&format!("fin maillages=64 tampons=65 octets={}\n", e.releve.octets)));
    // Plein : le tampon de trop n'est pas écrit, et le relevé se ferme.
    let mut e = essai("plein");
    let (sommets, blocs) = maillage(50, 1, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets), e.monde.poser(11, 1, blocs));
    e.releve.octets = EN_TOUT - 100;
    e.releve.vu(dessin(a, &[b], &[PLACE], None, 1)).unwrap();
    assert!(e.fichiers().is_empty() && e.lignes("maillage").is_empty());
    assert!(e.releve.battre(Instant::now()).unwrap());
    // Un tampon trop gros n'est pas lu.
    let mut e = essai("gros");
    let (mut sommets, _) = maillage(50, 1, 0.0);
    sommets.resize(GROS + 1, 0);
    let a = e.monde.poser(10, 1, sommets);
    e.releve.vu(dessin(a, &[], &[PLACE], None, 1)).unwrap();
    assert_eq!((e.fichiers().len(), e.lignes("refus").len()), (0, 1));
    // Dix minutes après la tête, il se ferme de lui-même, pas avant.
    let mut e = essai("duree");
    let (sommets, _) = maillage(50, 1, 0.0);
    let a = e.monde.poser(10, 1, sommets);
    e.releve.vu(dessin(a, &[], &[PLACE], None, 1)).unwrap();
    let maintenant = Instant::now();
    assert!(!e.releve.battre(maintenant).unwrap() && !e.releve.battre(maintenant + APRES - Duration::from_secs(1)).unwrap());
    assert!(e.releve.battre(maintenant + APRES).unwrap());
}

#[test]
fn without_the_skin_the_face_shapes_name_the_heads() {
    let mut e = essai("candidats");
    let mut adresses = Vec::new();
    for i in 0..12u64 {
        let (sommets, blocs) = maillage(10 + i as usize, i, 0.0);
        adresses.push((e.monde.poser(100 * i + 10, i as usize, sommets), e.monde.poser(100 * i + 11, i as usize, blocs)));
    }
    let debut = Instant::now();
    for (i, &(a, b)) in adresses.iter().enumerate() {
        // Le septième est vu trois fois, et un dessin donne ses triangles et ses textures.
        for _ in 0..if i == 7 { 3 } else { 1 } {
            e.releve.vu(calcul(&[(1, a), (2, 0x9999)], &[])).unwrap();
        }
        e.releve.vu(dessin(a, &[b], &[AUTRE], Some(i as u32), 1)).unwrap();
    }
    assert!(!e.releve.battre(debut + SANS_PEAU / 2).unwrap());
    assert!(e.lignes("maillage").is_empty(), "la peau a encore le temps d'arriver");
    e.releve.battre(debut + SANS_PEAU * 2).unwrap();
    let lignes = e.lignes("maillage");
    assert_eq!(lignes.len(), CANDIDATS);
    assert!(lignes.iter().all(|l| valeur(l, "genre") == Some("candidat") && valeur(l, "par") == Some("formes")));
    assert_eq!((valeur(&lignes[0], "nombre"), valeur(&lignes[0], "textures")), (Some("17"), Some("1234ABCD-7")));
    // Les quatre qui restent sont un second lot, qui attend de nouveau son temps ; après le dernier lot, plus rien n'est retenu.
    for &(a, _) in &adresses {
        e.releve.vu(calcul(&[(1, a)], &[])).unwrap();
    }
    e.releve.battre(debut).unwrap();
    assert_eq!((e.releve.candidats.len(), e.lignes("maillage").len()), (4, CANDIDATS));
    e.releve.battre(Instant::now() + SANS_PEAU * 2).unwrap();
    assert_eq!((e.releve.candidats.len(), e.lignes("maillage").len(), e.releve.lots), (0, 12, 2));
    e.releve.lots = LOTS;
    let (sommets, _) = maillage(9, 99, 0.0);
    let de_trop = e.monde.poser(9000, 99, sommets);
    e.releve.vu(calcul(&[(1, de_trop)], &[])).unwrap();
    assert!(e.releve.candidats.is_empty() && e.releve.premier_candidat.is_none());
    // La peau arrive enfin : le même maillage revient comme la tête, sans fichier de plus.
    let (avant, (a, b)) = (e.fichiers().len(), adresses[7]);
    e.releve.vu(dessin(a, &[b], &[PLACE], None, 5000)).unwrap();
    let derniere = e.lignes("maillage").pop().unwrap();
    assert_eq!((valeur(&derniere, "n"), valeur(&derniere, "genre"), e.fichiers().len()), (Some("1"), Some("tete"), avant));
}

#[test]
fn a_compute_is_tied_to_the_head_and_the_shapes_it_reads_are_written() {
    let mut e = essai("formes");
    let (sommets, blocs) = maillage(50, 1, 0.0);
    let (a, b) = (e.monde.poser(10, 1, sommets), e.monde.poser(11, 1, blocs));
    let formes = e.monde.poser(50, 7, (0..=255).collect());
    e.releve.vu(dessin(a, &[b], &[PLACE], None, 1)).unwrap();
    // t72 est en mémoire du jeu, t76 est la tête, t75 n'est que sur la carte, u6 aussi.
    for _ in 0..3 {
        e.releve.vu(calcul(&[(0, formes), (1, a), (2, 0x9999), (3, 0x8888)], &[])).unwrap();
    }
    let liens = e.lignes("lien");
    let vus: Vec<_> = liens.iter().map(|l| (valeur(l, "place").unwrap(), valeur(l, "octets").unwrap(), valeur(l, "pas").unwrap())).collect();
    assert_eq!(vus, [("t72", "jeu", "1"), ("t76", "jeu", "1"), ("t75", "carte", "4"), ("u6", "carte", "1")]);
    let ligne = e.lignes("tampon").pop().unwrap();
    assert_eq!((valeur(&ligne, "genre"), valeur(&ligne, "place"), valeur(&ligne, "pas")), (Some("formes"), Some("t72"), Some("1")));
    assert_eq!(std::fs::read(e.racine.join(valeur(&ligne, "fichier").unwrap())).unwrap(), e.monde.octets(formes));
    assert_eq!(e.fichiers().len(), 3);
    // La peau du corps nomme ses sommets par une place du tas ; les autres places ne sont pas des tampons de cette tête.
    e.monde.0.lock().unwrap().tampons.extend([(5, a), (6, formes)]);
    let lus = programme_des_formes();
    let nom = "CS_PedStandardSkinning_0_15f19d85";
    let plan = Arc::new(Plan::lire(&[Etage { sorte: "compute", nom, empreinte: "aa", lus: &lus }]).unwrap());
    e.releve.vu(Vu::Calcul(Calcul { plan, vues: vec![], places: vec![4, 5, 6], tas: 0 })).unwrap();
    let dernier = e.lignes("lien").pop().unwrap();
    assert_eq!((valeur(&dernier, "nom"), valeur(&dernier, "place")), (Some(nom), Some("tas")));
    assert_eq!((e.lignes("lien").len(), e.fichiers().len()), (5, 3));
}

#[test]
fn an_older_survey_is_never_written_over() {
    let racine = racine("deja");
    let ouvrir = || Releve::ouvrir(Faux::default(), &racine, vec![TETE]).map(|r| r.dossier.clone());
    assert_eq!(ouvrir().unwrap(), racine);
    std::fs::write(racine.join("releve.txt"), "le premier").unwrap();
    for i in 2..=DOSSIERS {
        assert_eq!(ouvrir().unwrap(), racine.join(i.to_string()));
    }
    assert!(ouvrir().is_err(), "pas plus de dix");
    assert_eq!(std::fs::read_to_string(racine.join("releve.txt")).unwrap(), "le premier");
    std::fs::remove_dir_all(&racine).unwrap();
}

#[test]
fn the_thread_writes_what_it_is_sent_and_closes_the_survey() {
    let (monde, racine) = (Faux::default(), racine("fil"));
    let (sommets, blocs) = maillage(50, 1, 0.0);
    let (a, b) = (monde.poser(10, 1, sommets), monde.poser(11, 1, blocs));
    assert!(lancer(monde.clone(), &racine, "pas-un-nom").is_none());
    assert!(!racine.exists(), "un mauvais nom n'écrit rien");
    let vers = lancer(monde, &racine, " 5D03373B-5042 , 00000001-2").unwrap();
    vers.send(dessin(a, &[b], &[PLACE], None, 1)).unwrap();
    drop(vers);
    let fin = Instant::now() + Duration::from_secs(20);
    let texte = loop {
        let texte = std::fs::read_to_string(racine.join("releve.txt")).unwrap_or_default();
        if texte.contains("\nfin ") || Instant::now() > fin {
            break texte;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(texte.contains("maillage n=1 genre=tete") && texte.contains("fin maillages=1 tampons=2"), "{texte}");
    let _ = std::fs::remove_dir_all(&racine);
}

#[test]
fn a_thread_looks_at_each_draw_once_a_round_and_never_long_in_a_frame() {
    let mut vus = Vus::default();
    vus.image(10);
    for i in 0..100 {
        assert_eq!(vus.neuf(&[1, i, 0]), i < u64::from(PAR_IMAGE), "{i}");
    }
    vus.vus.insert([1, 0, 0]);
    vus.image(11);
    assert!(!vus.neuf(&[1, 0, 0]) && vus.neuf(&[1, 1, 0]) && vus.neuf(&[1, 0, 9]), "déjà vu, pas encore vu, une autre matière");
    vus.image(TOUR);
    assert!(vus.neuf(&[1, 0, 0]), "un nouveau tour");
}

/// Une liaison comme celle du jeu, sans carte : des tables inventées, un tas inventé, et ce que le fil copie.
#[test]
fn a_binding_gives_the_vertex_buffer_the_material_and_the_character() {
    let tas = crate::descriptor::hnh_tas_sans_carte(4096);
    let (debut, places) = tas.places();
    assert_eq!(places, 4096);
    // Trois tables dans le tas : à la place 1000, 2000 et 3000. Une place de table fait huit mots.
    let [globale, du_dessin, de_matiere] = [1000u32, 2000, 3000].map(|i| debut + u64::from(i) * 32);
    let brut = |adresse: u64, mots: usize, place: u64| {
        let ressource = [1, 0, 0, 0, 4 * mots as u32, 0, 1, 0, 0, 0, 0, 0, 0, 0];
        let vue = [39, 1, 0x1688, 0, 0, 0, mots as u32, 0, 1, 0, adresse as u32, (adresse >> 32) as u32, 0, 0, 0, 0];
        crate::descriptor::create_placed_srv(std::ptr::null(), &ressource, &vue, place);
    };
    let constantes = |adresse: u64, octets: u32, place: u64| {
        crate::descriptor::create_cbv(std::ptr::null(), &[adresse as u32, (adresse >> 32) as u32, octets, 0], place);
    };
    // Le grand tampon des matières : la place d'une texture à la matière 64, plus huit octets ; un bloc long à 1024.
    let mut matieres = vec![0u32; 1024];
    (matieres[16 + 2], matieres[16 + 3], matieres[16 + 64]) = (77, 0x3f80_0000, 99);
    let mut blocs = vec![0u32; 2048];
    (blocs[256 + 484], blocs[256 + 1024]) = (78, 98);
    let mut bloc4 = vec![0u32; 64];
    bloc4[7] = 1024;
    let mut fiche = vec![0u32; 17];
    fiche[5] = 2;
    let mut instances = vec![0u32; 12 * 3];
    instances[12 * 2 + 7] = 9 << 16 | 1;
    let ou = |v: &[u32]| v.as_ptr() as u64;
    brut(ou(&blocs), blocs.len(), globale + 160 * 4);
    brut(ou(&matieres), matieres.len(), globale + 688 * 4);
    brut(ou(&instances), instances.len(), globale + 712 * 4);
    brut(ou(&fiche), fiche.len(), du_dessin + 16 * 4);
    constantes(ou(&bloc4), 256, du_dessin + 88 * 4);
    let mut etat = State::default();
    etat.heaps[0] = std::ptr::from_ref(&*tas) as usize;
    etat.graphics = vec![
        Root::Table(globale),
        Root::Table(du_dessin),
        Root::Table(de_matiere),
        Root::View(0x7777_0000, 0),
        Root::Constants(vec![5, 64]),
    ];
    let (plan, mut vus) = (plan("PS_DeferredPedTexturedNC_098f3f41"), Vus::default());
    let (cle, vu) = etat.dessin_a_relever(plan.clone(), 40, &mut vus).unwrap();
    let Vu::Dessin(d) = vu else { panic!("un dessin") };
    assert_eq!((d.sommets, d.image, d.personnage, d.tas), (0x7777_0000, 40, Some(9), debut));
    assert!(d.places.contains(&77) && d.places.contains(&78), "{:?}", d.places);
    // Au-delà de la fenêtre de chacun, et ce qui dépasse le tas : rien.
    assert!(!d.places.contains(&99) && !d.places.contains(&98) && d.places.iter().all(|&p| p != 0 && p < 4096), "{:?}", d.places);
    assert!(d.bruts.is_empty(), "aucun morceau dans cet essai");
    vus.vus.insert(cle);
    assert!(etat.dessin_a_relever(plan.clone(), 40, &mut vus).is_none(), "déjà vu");
    // Une autre matière du même maillage, puis des tables vides ou absentes : rien ne tombe.
    etat.graphics[4] = Root::Constants(vec![5, 128]);
    assert!(etat.dessin_a_relever(plan.clone(), 40, &mut vus).is_some());
    (etat.graphics[0], etat.graphics[1], etat.graphics[4]) = (Root::None, Root::Table(debut), Root::Constants(vec![1]));
    let (_, vu) = etat.dessin_a_relever(plan.clone(), 41, &mut vus).unwrap();
    assert!(matches!(vu, Vu::Dessin(Dessin { personnage: None, ref places, .. }) if places.is_empty()));
    etat.graphics.truncate(3);
    assert!(etat.dessin_a_relever(plan, 41, &mut vus).is_none(), "pas de tampon de sommets");
    // Le fil de fond lit le même tas : ici des tampons, aucune texture.
    assert_eq!(adresse_en(debut, 1000 + 86), Some(ou(&matieres)));
    assert_eq!((adresse_en(debut, 5), Moteur.texture(debut, 1000 + 86)), (None, None));
}

#[test]
fn a_window_of_a_buffer_stops_at_its_end_and_an_unreadable_page_gives_nothing() {
    let mots: Vec<u32> = (0..100).collect();
    let tampon = (mots.as_ptr() as u64, 400);
    let fenetre = |tampon, depart, combien| {
        let mut lus = Vec::new();
        ajouter_mots(tampon, depart, combien, &mut lus);
        lus
    };
    assert_eq!(fenetre(tampon, 0, 3), [0, 1, 2]);
    assert_eq!(fenetre(tampon, 388, 64), [97, 98, 99]);
    assert_eq!(fenetre((tampon.0, 399), 388, 64), [97, 98], "un bout de mot ne compte pas");
    for (depart, combien) in [(400, 1), (404, 1), (u32::MAX, 1), (2, 1), (0, 0)] {
        assert!(fenetre(tampon, depart, combien).is_empty(), "{depart} {combien}");
    }
    // Une adresse que rien ne tient, et une qui déborde.
    assert!(fenetre((0x10, 400), 0, 4).is_empty());
    assert!(fenetre((u64::MAX - 8, 400), 100, 4).is_empty());
}

#[test]
fn nothing_runs_without_the_setting() {
    assert!(std::env::var_os("LARP_HNH_RELEVE_TETE").is_none(), "cet essai veut le réglage absent");
    assert!(!marche() && envoi().is_none());
}

/// Écrit dans `HNH_EXEMPLE_RELEVE` un relevé de données inventées, pour essayer les lecteurs qui sont hors du moteur.
#[test]
#[ignore = "écrit un exemple là où le demande HNH_EXEMPLE_RELEVE"]
fn write_an_example() {
    let dossier = PathBuf::from(std::env::var_os("HNH_EXEMPLE_RELEVE").expect("HNH_EXEMPLE_RELEVE"));
    let monde = Faux::default();
    let mut releve = Releve::ouvrir(monde.clone(), &dossier, vec![TETE]).unwrap();
    for (rang, n, places) in [(10, 5000, [PLACE]), (20, 900, [AUTRE])] {
        let (sommets, blocs) = maillage(n, rang, 0.0);
        let (a, b) = (monde.poser(rang, 1, sommets), monde.poser(rang + 1, 1, blocs));
        releve.vu(dessin(a, &[b], &places, Some(3), 1)).unwrap();
    }
    releve.finir().unwrap();
}
