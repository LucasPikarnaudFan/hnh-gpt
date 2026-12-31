// SPDX-License-Identifier: GPL-3.0-or-later
//! Tout se passe dans des dossiers temporaires : jamais le jeu, jamais les vrais mods du joueur.
use crate::{
    disque::{Panne, parcourir},
    *,
};
use hnh_contrat::{Empreinte, ExigenceMod, Exigences, Id, RoleMod, Version};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// Un PC a lui tout seul. `p` se ferme avant que son dossier s'efface.
struct Banc {
    p: Profils,
    d: TempDir,
}

fn ouvrir(d: &Path) -> Profils {
    Profils::ouvrir(&d.join("mods"), "1.0.2.1", "2026.12.30").unwrap()
}

fn banc() -> Banc {
    let d = tempfile::tempdir().unwrap();
    Banc { p: ouvrir(d.path()), d }
}

fn rouvrir(b: Banc) -> Banc {
    let Banc { p, d } = b;
    drop(p);
    Banc { p: ouvrir(d.path()), d }
}

impl Banc {
    fn ici(&self, chemin: &str) -> PathBuf {
        self.d.path().join(chemin)
    }

    fn poser(&mut self, id: &str, version: &str, champs: Value) -> Mod {
        let m = mod_neuf(&self.ici("sources"), id, version, champs);
        self.p.importer(&m, &lecteur).unwrap()
    }

    fn profil(&mut self, nom: &str, ids: &[&str]) {
        self.p.creer(nom, None).unwrap();
        for id in ids {
            self.p.regler(nom, id, &allumer(true)).unwrap();
        }
    }

    /// Les problemes d'un profil neuf fait de ces mods, et ce qu'ils empechent.
    fn codes(&mut self, ids: &[&str]) -> Vec<&'static str> {
        let nom = format!("P{}", self.p.liste().len());
        self.profil(&nom, ids);
        let pbs = self.p.verifier(&nom).unwrap();
        assert!(pbs.iter().all(|p| p.texte.ends_with('.') && p.quoi_faire.ends_with('.') && !p.mods.is_empty()), "{pbs:?}");
        let bloquant = pbs.iter().any(|p| p.gravite == Gravite::Bloquant);
        assert_eq!(code(self.p.activer(&nom)), if bloquant { "profil.conflit" } else { "" }, "{pbs:?}");
        assert_eq!(code(self.p.exigences(&nom)), if pbs.is_empty() { "" } else { "profil.hors_ligne" }, "{pbs:?}");
        pbs.iter().map(|p| p.code).collect()
    }
}

fn code<T>(r: Result<T, Refus>) -> String {
    r.err().map_or_else(String::new, |r| r.code)
}

fn allumer(confirme: bool) -> Changement {
    Changement { actif: Some(true), confirme, ..Default::default() }
}

fn valeur(cle: &str, v: Value) -> Changement {
    Changement { parametres: Some(BTreeMap::from([(cle.to_owned(), v)])), ..Default::default() }
}

/// Le travail d'apimods : lire le contenu et dire ce qu'il fait vraiment.
fn lecteur(o: &[u8]) -> Result<Portee, Refus> {
    let v: Value = serde_json::from_slice(o).map_err(|_| faux("mod.illisible", "Contenu illisible."))?;
    Ok(Portee { id: v["id"].as_str().unwrap_or_default().into(), commune: v["commune"] == true })
}

fn asi() -> Vec<u8> {
    [b"MZ".as_slice(), &[0; 64], b"shvi_plugin_load"].concat()
}

/// Un dossier de mod comme un createur le donne : une fiche simple plus `champs`, son contenu, le tout scelle.
fn mod_neuf(ici: &Path, id: &str, version: &str, champs: Value) -> PathBuf {
    let d = ici.join(Id::tire().to_string());
    let mut f = json!({"id": id, "nom": id, "auteur": "Essai", "version": version, "api_mods": "1.0.0", "role": "commun", "genre": "declaratif", "licence": "GPL-3.0"});
    for (c, v) in champs.as_object().unwrap() {
        f[c] = v.clone();
    }
    fs::create_dir_all(d.join("plugins")).unwrap();
    if f["genre"] == "greffon" {
        fs::write(d.join("plugins/pareil.asi"), asi()).unwrap();
    } else {
        fs::remove_dir(d.join("plugins")).unwrap();
        let commune = f["role"] == "commun";
        fs::write(d.join("contenu.json"), json!({"id": id, "commune": commune}).to_string()).unwrap();
    }
    fs::write(d.join("mod.json"), f.to_string()).unwrap();
    sceller(&d).unwrap();
    d
}

/// Un reglage qui change la partie, un autre qui ne change que ce PC.
fn reglable() -> Value {
    json!({"nom": "Convoi", "parametres": {
        "arrivees": {"nom": "Arrivées", "type": "entier", "min": 1, "max": 9, "defaut": 3, "partie": true},
        "teinte": {"nom": "Teinte", "type": "couleur", "defaut": "#ffffff"},
    }})
}

fn personnel() -> Value {
    json!({"role": "personnel", "parametres": {"teinte": {"nom": "Teinte", "type": "couleur", "defaut": "#ffffff", "partageable": false}}})
}

/// Tous les fichiers d'un dossier, octet par octet.
fn photo(d: &Path) -> BTreeMap<String, Vec<u8>> {
    parcourir(d, false, 10_000, u64::MAX).unwrap().into_iter().map(|(c, _)| (c.clone(), fs::read(d.join(c)).unwrap())).collect()
}

fn ids(p: &Profils, nom: &str) -> Vec<String> {
    p.profil(nom).unwrap().actifs().map(|c| c.id.clone()).collect()
}

fn statuts(l: &[Ligne]) -> Vec<(Statut, bool)> {
    l.iter().map(|l| (l.statut, l.bloque)).collect()
}

#[test]
fn une_fiche_mal_ecrite_est_refusee() {
    let fichier = |c: &str, octets: u64| json!({"chemin": c, "octets": octets, "empreinte": "00".repeat(32)});
    let bonne = json!({
        "id": "hnh.convoi", "nom": "Convoi", "auteur": "HNH", "version": "1.2.0", "api_mods": "1.0.0", "role": "commun", "genre": "declaratif", "licence": "GPL-3.0",
        "fichiers": [fichier("contenu.json", 3)], "parametres": reglable()["parametres"],
    });
    let lire = |v: &Value| Manifeste::lire(v.to_string().as_bytes());
    let avec = |champ: &str, v: Value| {
        let mut m = bonne.clone();
        m[champ] = v;
        code(lire(&m))
    };
    lire(&bonne).unwrap();
    Manifeste::lire(format!("\u{feff}{bonne}").as_bytes()).expect("le Bloc-notes ajoute une marque au debut");

    let long = format!("hnh.{}", "a".repeat(60));
    for id in ["convoi", "", "Hnh.convoi", "hnh.", ".convoi", "hnh..convoi", "hnh/../x", "hnh.con", "nul.convoi", "hnh.com1", "hnh.été", "a.b c", &long] {
        assert_eq!(avec("id", json!(id)), "mod.fiche", "{id}");
    }
    let avec_fichier = |c: &str| avec("fichiers", json!([fichier("contenu.json", 3), fichier(c, 3)]));
    assert_eq!(avec_fichier("sons/cloche.wav"), "");
    for c in [
        "../x.json", "a/../x.json", "/x.json", "C:/x.json", "x.json:cache", "a\\x.json", "con.json", "a/nul.txt", "x.json ", "x.json.", "a//b.json", ".cache/x.json", "mod.json",
        "MOD.JSON", "a/b/c/d/e/f/g.json", "",
    ] {
        assert_eq!(avec_fichier(c), "mod.chemin", "{c:?}");
    }
    for c in ["x.exe", "x.dll", "x.lua", "x", "x.asi", "plugins/x.asi", "x.ini", "CONTENU.json"] {
        assert_eq!(avec_fichier(c), "mod.fichier", "{c}");
    }
    assert_eq!(avec("fichiers", json!([fichier("CONTENU.json", 3)])), "mod.fiche", "l'API des mods ne lirait pas ce fichier-la");
    assert_eq!(avec("fichiers", json!([])), "mod.fiche");
    for trop in [vec![fichier("contenu.json", u64::MAX)], (0..5).map(|i| fichier(&format!("{i}.png"), 16 << 20)).collect(), (0..257).map(|i| fichier(&format!("{i}.png"), 1)).collect()] {
        assert_eq!(avec("fichiers", json!(trop)), "mod.lourd");
    }

    for v in ["1.0.1", "2.0.0", "0.9.0"] {
        assert_eq!(avec("api_mods", json!(v)), "mod.api", "{v}");
    }
    for n in ["", "  ", "a\nb", "a\u{202e}b", &"a".repeat(49)] {
        assert_eq!(avec("nom", json!(n)), "texte.faux", "{n:?}");
    }
    assert_eq!(avec("role", json!("personnel")), "mod.portee", "un reglage change la partie");
    assert_eq!(avec("role", json!("chef")), "mod.fiche");
    assert!(lire(&{ let mut m = bonne.clone(); m["surprise"] = json!(1); m }).unwrap_err().texte.contains("surprise"));
    assert!(lire(&{ let mut m = bonne.clone(); m.as_object_mut().unwrap().remove("licence"); m }).unwrap_err().texte.contains("licence"));
    let dep = |id: &str| json!({"id": id, "version": "1.0.0"});
    for d in [json!([dep("hnh.convoi")]), json!([dep("hnh.a"), dep("hnh.a")]), json!([dep("../a")])] {
        assert_eq!(avec("dependances", d), "mod.fiche");
    }
    for p in [
        json!({"nom": "X", "type": "entier", "min": 1, "max": 9, "defaut": 10}),
        json!({"nom": "X", "type": "entier", "min": 1, "max": 9, "defaut": 2.5}),
        json!({"nom": "X", "type": "entier", "defaut": 3}),
        json!({"nom": "X", "type": "choix", "defaut": "a"}),
        json!({"nom": "X", "type": "couleur", "defaut": "rouge"}),
        json!({"nom": "X", "type": "texte", "defaut": "libre"}),
    ] {
        assert_eq!(avec("parametres", json!({"x": p})), "mod.fiche", "{p}");
    }
    for faux in [&b"{"[..], b"", b"\xff\xfe", "[".repeat(10_000).as_bytes()] {
        assert_eq!(code(Manifeste::lire(faux)), "mod.fiche");
    }
    assert_eq!(code(Manifeste::lire(&[b' '; 70_000])), "mod.lourd");

    let greffon = |role: &str, c: &str| {
        let mut m = bonne.clone();
        (m["genre"], m["role"], m["fichiers"]) = (json!("greffon"), json!(role), json!([fichier("plugins/x.asi", 3), fichier(c, 3)]));
        code(lire(&m))
    };
    assert_eq!(greffon("commun", "x.ini"), "");
    assert_eq!(greffon("personnel", "x.ini"), "mod.portee", "un programme peut tout changer, quoi qu'il dise");
    assert_eq!(greffon("commun", "plugins/y.dll"), "mod.fichier");
    for pris in ["plugins/trainer.asi", "Plugins/Trainer.ASI", "hnh_armes.txt", "natives/1.json", "trainer_autorun.txt"] {
        assert_eq!(greffon("commun", pris), "mod.chemin", "{pris} est au menu de HNH");
    }
}

#[test]
fn un_mod_s_importe_une_fois_et_se_retrouve_apres_fermeture() {
    let mut b = banc();
    let source = mod_neuf(&b.ici("sources"), "hnh.convoi", "1.0.0", reglable());
    let avant = photo(&source);
    let p = b.p.importer(&source, &lecteur).unwrap();
    assert!(p.en_ligne && p.octets > 0);
    assert_eq!(b.p.importer(&source, &lecteur).unwrap(), p, "deux fois : le meme");
    assert_eq!(photo(&source), avant, "l'original n'est pas touche");
    b.poser("hnh.convoi", "1.10.0", json!({}));
    b.poser("hnh.convoi", "1.9.0", json!({}));
    let b = rouvrir(b);
    let versions: Vec<_> = b.p.bibliotheque().versions("hnh.convoi").map(|q| q.manifeste.version).collect();
    assert_eq!(versions, [Version(1, 10, 0), Version(1, 9, 0), Version(1, 0, 0)], "la plus recente d'abord, 10 apres 9");
    assert_eq!(b.p.bibliotheque().trouver("hnh.convoi", Version(1, 0, 0), &p.empreinte), Some(&p));
    assert_eq!(b.p.actif(), SANS_MODS, "importer n'active rien");
}

#[cfg(windows)]
fn jonction(lien: &Path, vers: &Path) {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("cmd");
    c.args(["/C", "mklink", "/J"]).arg(lien).arg(vers).creation_flags(0x0800_0000);
    assert!(c.output().unwrap().status.success());
}

#[test]
fn un_paquet_abime_ou_menteur_ne_laisse_rien() {
    let mut b = banc();
    let ecrire = |m: &Path, c: &str, o: &[u8]| fs::write(m.join(c), o).unwrap();
    let resceller = |m: &Path| drop(sceller(m).unwrap());
    let cas: [(&str, &str, &dyn Fn(&Path)); 12] = [
        ("un octet change", "mod.abime", &|m| {
            let mut o = fs::read(m.join("contenu.json")).unwrap();
            o[3] ^= 1;
            ecrire(m, "contenu.json", &o);
        }),
        ("coupe", "mod.abime", &|m| ecrire(m, "contenu.json", b"{")),
        ("plus long", "mod.abime", &|m| ecrire(m, "contenu.json", &[b' '; 5000])),
        ("fichier absent", "mod.incomplet", &|m| fs::remove_file(m.join("contenu.json")).unwrap()),
        ("fichier en plus", "mod.en_trop", &|m| ecrire(m, "note.txt", b"x")),
        ("nom interdit", "mod.chemin", &|m| ecrire(m, "été.txt", b"x")),
        ("trop de fichiers", "mod.lourd", &|m| (0..300).for_each(|i| ecrire(m, &format!("{i}.txt"), b"x"))),
        ("programme sous un faux nom", "mod.programme", &|m| {
            ecrire(m, "image.png", b"MZ\x90\x00");
            resceller(m);
        }),
        ("change la partie sans le dire", "mod.portee", &|m| {
            ecrire(m, "contenu.json", br#"{"id": "hnh.lisibilite", "commune": true}"#);
            resceller(m);
        }),
        ("un defi chez l'hote seul", "mod.portee", &|m| {
            let f = String::from_utf8(fs::read(m.join("mod.json")).unwrap()).unwrap().replace("\"personnel\"", "\"hote\"");
            ecrire(m, "mod.json", f.as_bytes());
            ecrire(m, "contenu.json", br#"{"id": "hnh.lisibilite", "commune": true}"#);
            resceller(m);
        }),
        ("deux ids", "mod.fiche", &|m| {
            ecrire(m, "contenu.json", br#"{"id": "hnh.autre"}"#);
            resceller(m);
        }),
        ("contenu illisible", "mod.illisible", &|m| {
            ecrire(m, "contenu.json", b"?");
            resceller(m);
        }),
    ];
    for (nom, attendu, abimer) in cas {
        let m = mod_neuf(&b.ici("sources"), "hnh.lisibilite", "1.0.0", personnel());
        abimer(&m);
        assert_eq!(code(b.p.importer(&m, &lecteur)), attendu, "{nom}");
    }
    let reserve = mod_neuf(&b.ici("sources"), "inconnu.x", "1.0.0", json!({}));
    assert_eq!(code(b.p.importer(&reserve, &lecteur)), "mod.fiche");
    #[cfg(windows)]
    {
        fs::create_dir_all(b.ici("prive")).unwrap();
        fs::write(b.ici("prive/secret.txt"), "x").unwrap();
        let m = mod_neuf(&b.ici("sources"), "hnh.lien", "1.0.0", json!({}));
        jonction(&m.join("dehors"), &b.ici("prive"));
        assert_eq!(code(b.p.importer(&m, &lecteur)), "mod.lien");
        jonction(&b.ici("raccourci"), &m);
        assert_eq!(code(b.p.importer(&b.ici("raccourci"), &lecteur)), "mod.dossier");
    }
    assert_eq!(code(b.p.importer(&b.ici("nulle part"), &lecteur)), "disque");
    assert!(b.p.bibliotheque().mods().is_empty());
    assert!(photo(&b.ici("mods/bibliotheque")).is_empty() && photo(&b.ici("mods/preparation")).is_empty());
}

#[test]
fn un_import_coupe_a_chaque_etape_est_entier_ou_absent() {
    for panne in [Panne::Coupure as fn(u32) -> Panne, Panne::Plein] {
        for n in 0.. {
            let mut b = banc();
            b.poser("hnh.base", "1.0.0", json!({}));
            let source = mod_neuf(&b.ici("sources"), "hnh.convoi", "1.0.0", json!({}));
            b.p.biblio.disque.panne.set(panne(n));
            let r = b.p.importer(&source, &lecteur);
            let reste = b.p.biblio.disque.panne.replace(Panne::Jamais);
            if reste == Panne::Jamais {
                assert_eq!(photo(&b.ici("mods/preparation")).len(), 0, "disque plein a l'etape {n} : tout est range");
            }
            let mut b = rouvrir(b);
            assert_eq!(b.p.bibliotheque().mods().len(), if r.is_ok() { 2 } else { 1 }, "etape {n}");
            assert!(b.p.bibliotheque().mods().iter().all(|p| b.p.bibliotheque().fichiers(p).all(|f| f.is_ok())), "etape {n}");
            assert!(photo(&b.ici("mods/preparation")).is_empty());
            b.p.importer(&source, &lecteur).expect("et ca se refait");
            if matches!(reste, Panne::Coupure(_) | Panne::Plein(_)) {
                assert!(r.is_ok() && n > 5, "la coupure n'est jamais arrivee, etape {n}");
                break;
            }
            assert!(r.is_err(), "etape {n}");
        }
    }
}

#[test]
fn un_mod_abime_dans_la_bibliotheque_ne_se_charge_pas_et_se_repare() {
    let mut b = banc();
    let source = mod_neuf(&b.ici("sources"), "hnh.convoi", "1.0.0", json!({}));
    b.p.importer(&source, &lecteur).unwrap();
    b.profil("Soir", &["hnh.convoi"]);
    let contenu = photo(&b.ici("mods/bibliotheque")).into_keys().find(|c| c.ends_with("contenu.json")).unwrap();
    fs::write(b.ici("mods/bibliotheque").join(contenu), "{}").unwrap();
    assert_eq!(code(b.p.activer("Soir")), "mod.abime");
    assert_eq!(b.p.actif(), SANS_MODS);
    b.p.importer(&source, &lecteur).unwrap();
    b.p.activer("Soir").unwrap();
    assert_eq!(rouvrir(b).p.controler().unwrap().mods.len(), 1);
}

#[test]
fn un_greffon_reste_en_solo_et_demande_l_accord() {
    let mut b = banc();
    let source = b.ici("Mods de quelqu-un");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("Super Mod.asi"), asi()).unwrap();
    fs::write(source.join("super.ini"), "a=1").unwrap();
    let p = b.p.importer(&source, &lecteur).unwrap();
    let id = p.manifeste.id.clone();
    assert_eq!((id.as_str(), p.en_ligne), ("inconnu.super-mod", false));
    assert_eq!(p.manifeste.fichiers.iter().map(|f| f.chemin.as_str()).collect::<Vec<_>>(), ["plugins/Super Mod.asi", "super.ini"]);

    b.p.creer("Solo", None).unwrap();
    assert_eq!(code(b.p.regler("Solo", &id, &allumer(false))), "greffon.accord");
    assert!(b.p.profil("Solo").unwrap().mods.is_empty(), "un refus ne change rien");
    b.p.regler("Solo", &id, &allumer(true)).unwrap();
    b.p.activer("Solo").unwrap();
    let d = b.p.dossier_actif().unwrap();
    assert!(d.join("shvi/plugins/Super Mod.asi").is_file(), "range comme son chargeur l'attend");
    assert_eq!(code(b.p.exigences("Solo")), "profil.hors_ligne");
    fs::write(d.join("shvi/Réglages (1).log"), "x").unwrap();
    b.p.controler().expect("un greffon a le droit d'ecrire ses reglages");
    fs::write(d.join("shvi/plugins/intrus.asi"), asi()).unwrap();
    assert_eq!(code(b.p.controler()), "profil.abime", "un programme de plus, jamais");

    let texte = b.p.exporter("Solo").unwrap();
    assert!(!texte.contains("quelqu"));
    let recu = b.p.importer_texte(&texte).unwrap();
    assert_eq!(code(b.p.activer(&recu)), "profil.conflit", "un texte recu ne donne pas l'accord");
    b.p.regler(&recu, &id, &allumer(true)).unwrap();
    b.p.activer(&recu).expect("le joueur, lui, peut le donner");
    b.p.regler("Solo", &id, &Changement { actif: Some(false), ..Default::default() }).unwrap();
    assert_eq!(code(b.p.regler("Solo", &id, &allumer(false))), "greffon.accord", "coupe puis rallume : on redemande");

    for (nom, octets, attendu) in [("gta5.asi", b"MZ rien de connu".to_vec(), "mod.autre_jeu"), ("trainer.asi", asi(), "mod.chemin"), ("notes.txt", b"x".to_vec(), "mod.format")] {
        let d = b.ici("divers").join(nom.replace('.', "-"));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(nom), octets).unwrap();
        assert_eq!(code(b.p.importer(&d, &lecteur)), attendu, "{nom}");
    }
}

#[test]
fn sans_mods_est_toujours_la_et_ne_change_jamais() {
    let mut b = banc();
    b.poser("hnh.convoi", "1.0.0", json!({}));
    for nom in [SANS_MODS, "sans mods", " SANS MODS "] {
        assert_eq!(code(b.p.creer(nom, None)), "profil.pris");
        assert_eq!(code(b.p.renommer(nom, "Autre")), "profil.fixe");
        assert_eq!(code(b.p.supprimer(nom)), "profil.fixe");
        assert_eq!(code(b.p.regler(nom, "hnh.convoi", &allumer(true))), "profil.fixe");
        b.p.activer(nom).unwrap();
        assert!(b.p.profil(nom).unwrap().mods.is_empty() && b.p.exigences(nom).unwrap().mods.is_empty());
    }
    b.p.creer("Copie", Some(SANS_MODS)).unwrap();
    let l = b.p.liste();
    assert!(l[0].nom == SANS_MODS && l[0].sans_mods && l[0].actif && l[0].a_jour && !l[1].sans_mods && !l[1].actif);
    assert!(b.p.controler().unwrap().mods.is_empty() && b.p.dossier_actif().is_none());
}

#[test]
fn creer_dupliquer_renommer_regler_comparer() {
    let mut b = banc();
    b.poser("hnh.a", "1.0.0", reglable());
    b.poser("hnh.b", "1.0.0", json!({}));
    b.profil("Soirée", &["hnh.a", "hnh.b"]);
    let original = b.p.profil("Soirée").unwrap();
    assert_eq!(code(b.p.creer("SOIRÉE", None)), "profil.pris");
    for nom in ["", " ", "a\nb", &"a".repeat(41)] {
        assert_eq!(code(b.p.creer(nom, None)), "texte.faux", "{nom:?}");
    }
    b.p.creer("Copie", Some("Soirée")).unwrap();
    assert_eq!(statuts(&b.p.comparer_profils("Soirée", "Copie").unwrap()), [(Statut::Pret, false); 2]);
    b.p.regler("Copie", "hnh.b", &Changement { rang: Some(0), ..Default::default() }).unwrap();
    b.p.regler("Copie", "hnh.a", &valeur("arrivees", json!(5))).unwrap();
    assert_eq!(statuts(&b.p.comparer_profils("Soirée", "Copie").unwrap()), [(Statut::Reglage, false), (Statut::Pret, false), (Statut::Ordre, false)]);
    assert_eq!(code(b.p.regler("Copie", "hnh.a", &valeur("arrivees", json!(10)))), "reglage.hors_bornes");
    assert_eq!(code(b.p.regler("Copie", "hnh.a", &valeur("arrivees", json!("5")))), "reglage.hors_bornes");
    assert_eq!(code(b.p.regler("Copie", "hnh.a", &valeur("vitesse", json!(1)))), "reglage.inconnu");
    assert_eq!(code(b.p.regler("Copie", "hnh.absent", &allumer(true))), "mod.absent");
    assert_eq!(b.p.profil("Copie").unwrap().mods[1].parametres, BTreeMap::from([("arrivees".into(), json!(5))]), "les refus n'ont rien change");
    b.p.regler("Copie", "hnh.a", &valeur("arrivees", Value::Null)).unwrap();
    assert!(b.p.profil("Copie").unwrap().mods[1].parametres.is_empty(), "retour a la valeur d'origine");
    assert_eq!(b.p.profil("Soirée").unwrap(), original, "l'original n'a pas bouge");

    b.p.activer("Copie").unwrap();
    assert_eq!(code(b.p.supprimer("Copie")), "profil.actif");
    assert_eq!(code(b.p.renommer("Copie", "soirée")), "profil.pris");
    b.p.renommer("Copie", "COPIE").unwrap();
    assert_eq!(b.p.actif(), "COPIE");
    let mut b = rouvrir(b);
    assert_eq!(b.p.actif(), "COPIE");
    b.p.regler("copie", "hnh.b", &Changement { actif: Some(false), ..Default::default() }).unwrap();
    let copie = b.p.liste().into_iter().find(|p| p.nom == "COPIE").unwrap();
    assert!(copie.actif && !copie.a_jour && copie.mods.len() == 2, "coupe, mais toujours la ; a activer de nouveau");
    assert_eq!(b.p.controler().unwrap().mods.len(), 2, "le dossier actif ne change pas sous les pieds du jeu");
    b.p.activer(SANS_MODS).unwrap();
    b.p.supprimer("COPIE").unwrap();
    assert_eq!(code(b.p.profil("COPIE")), "profil.absent");
    assert_eq!(b.p.bibliotheque().mods().len(), 2, "les mods restent");
    assert_eq!(b.p.precedent().unwrap(), SANS_MODS, "un profil supprime ne revient pas");
}

#[test]
fn changer_de_version_garde_les_reglages_qui_existent_encore() {
    let mut b = banc();
    let vieux = b.poser("hnh.convoi", "1.0.0", reglable());
    b.profil("Soir", &["hnh.convoi"]);
    b.p.regler("Soir", "hnh.convoi", &valeur("arrivees", json!(9))).unwrap();
    b.p.regler("Soir", "hnh.convoi", &valeur("teinte", json!("#ff0000"))).unwrap();
    let mut court = reglable();
    court["parametres"]["arrivees"]["max"] = json!(5);
    let neuf = b.poser("hnh.convoi", "2.0.0", court);
    assert_eq!(b.p.profil("Soir").unwrap().mods[0].empreinte, vieux.empreinte, "importer ne change aucun profil");
    b.p.regler("Soir", "hnh.convoi", &Changement { empreinte: Some(neuf.empreinte), ..Default::default() }).unwrap();
    let c = b.p.profil("Soir").unwrap().mods.remove(0);
    assert_eq!((c.version, c.actif, c.parametres), (Version(2, 0, 0), true, BTreeMap::from([("teinte".into(), json!("#ff0000"))])));
}

#[test]
fn activer_ne_melange_jamais_deux_profils() {
    let mut b = banc();
    b.poser("hnh.a", "1.0.0", reglable());
    b.poser("hnh.b", "1.0.0", json!({}));
    b.profil("Un", &["hnh.a"]);
    b.profil("Deux", &["hnh.b"]);
    b.p.activer("Un").unwrap();
    let un = photo(&b.p.dossier_actif().unwrap());
    assert_eq!(b.p.controler().unwrap().mods[0].parametres.len(), 2, "le jeu recoit toutes les valeurs, celles d'origine comprises");
    b.p.activer("Deux").unwrap();
    let deux = photo(&b.p.dossier_actif().unwrap());
    assert!(deux.keys().all(|c| !c.contains("hnh.a")) && deux.keys().any(|c| c.contains("hnh.b")));
    assert_eq!(b.p.precedent().unwrap(), "Un");
    assert_eq!(photo(&b.p.dossier_actif().unwrap()), un);
    assert_eq!(b.p.precedent().unwrap(), "Deux");
    b.p.activer(SANS_MODS).unwrap();
    b.p.activer(SANS_MODS).unwrap();
    assert!(b.p.dossier_actif().is_none(), "sans mods : rien ne se charge");
    assert_eq!(b.p.precedent().unwrap(), "Deux", "cliquer deux fois sur « Sans mods » n'oublie pas le precedent");
    b.p.activer("Un").unwrap();
    let mut b = rouvrir(b);
    assert_eq!(b.p.actif(), "Un");
    assert_eq!(photo(&b.p.dossier_actif().unwrap()), un);
    assert_eq!(fs::read_dir(b.ici("mods/profils/prets")).unwrap().count(), 2, "l'actif et le precedent, rien d'autre");
    fs::write(b.p.dossier_actif().unwrap().join("mods/hnh.a/contenu.json"), "{}").unwrap();
    assert_eq!(code(b.p.controler()), "profil.abime");
    b.p.activer("Un").expect("l'activer de nouveau le refait");
    b.p.controler().unwrap();
    assert_eq!(b.p.precedent().unwrap(), "Deux", "pas le dossier abime");
}

#[test]
fn une_activation_coupee_laisse_l_ancien_profil_bon() {
    for panne in [Panne::Coupure as fn(u32) -> Panne, Panne::Plein] {
        for n in 0.. {
            let mut b = banc();
            b.poser("hnh.a", "1.0.0", json!({}));
            b.poser("hnh.b", "1.0.0", json!({}));
            b.profil("Un", &["hnh.a"]);
            b.profil("Deux", &["hnh.a", "hnh.b"]);
            b.p.activer("Un").unwrap();
            let (biblio, un) = (photo(&b.ici("mods/bibliotheque")), photo(&b.p.dossier_actif().unwrap()));
            b.p.biblio.disque.panne.set(panne(n));
            let r = b.p.activer("Deux");
            let reste = b.p.biblio.disque.panne.replace(Panne::Jamais);
            let attendu = if r.is_ok() { "Deux" } else { "Un" };
            assert_eq!(b.p.actif(), attendu, "etape {n}");
            let mut b = rouvrir(b);
            assert_eq!(b.p.actif(), attendu, "etape {n}, apres un plantage");
            b.p.controler().unwrap();
            if r.is_err() {
                assert_eq!(photo(&b.p.dossier_actif().unwrap()), un, "etape {n}");
            }
            assert_eq!(photo(&b.ici("mods/bibliotheque")), biblio);
            assert_eq!((ids(&b.p, "Un").len(), ids(&b.p, "Deux").len()), (1, 2), "les profils sont tous la, etape {n}");
            assert!(fs::read_dir(b.ici("mods/profils/prets")).unwrap().count() <= 2, "etape {n} : les restes sont balayes");
            b.p.activer("Deux").expect("et ca se refait");
            assert_eq!(b.p.controler().unwrap().mods.len(), 2);
            if matches!(reste, Panne::Coupure(_) | Panne::Plein(_)) {
                assert!(r.is_ok() && n > 8, "etape {n}");
                break;
            }
        }
    }
}

#[test]
fn un_etat_abime_rend_le_dernier_bon() {
    let abimer = |p: PathBuf| {
        let mut o = fs::read(&p).unwrap();
        let milieu = o.len() / 2;
        o[milieu] ^= 1;
        fs::write(p, o).unwrap();
    };
    let mut b = banc();
    b.poser("hnh.a", "1.0.0", json!({}));
    b.profil("Un", &["hnh.a"]);
    b.p.activer("Un").unwrap();
    b.p.creer("Deux", None).unwrap();
    abimer(b.ici("mods/profils/profils.etat"));
    let mut b = rouvrir(b);
    assert_eq!((b.p.actif(), b.p.liste().len()), ("Un", 2), "seul le dernier changement est perdu");
    b.p.controler().unwrap();
    b.p.creer("Trois", None).unwrap();
    let b = rouvrir(b);
    assert_eq!(b.p.liste().len(), 3);
    abimer(b.ici("mods/profils/profils.etat"));
    abimer(b.ici("mods/profils/profils.avant"));
    let b = rouvrir(b);
    assert_eq!((b.p.actif(), b.p.liste().len(), b.p.bibliotheque().mods().len()), (SANS_MODS, 1, 1), "sans mods marche toujours, et les mods restent");
    let gardes = fs::read_dir(b.ici("mods/profils")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("profils.abime-")).count();
    assert_eq!(gardes, 2, "les fichiers abimes sont gardes a cote");
}

#[test]
fn deux_operations_a_la_fois_ne_se_marchent_pas_dessus() {
    let b = banc();
    assert_eq!(code(Profils::ouvrir(&b.ici("mods"), "", "")), "mods.occupe");
}

#[test]
fn chaque_conflit_a_sa_phrase_et_sa_solution() {
    let mut b = banc();
    let dep = |id: &str, v: &str| json!({"dependances": [{"id": id, "version": v}]});
    b.poser("hnh.base", "1.0.0", json!({}));
    b.poser("hnh.suite", "1.0.0", dep("hnh.base", "1.0.0"));
    b.poser("hnh.exigeant", "1.0.0", dep("hnh.base", "2.0.0"));
    b.poser("hnh.seul", "1.0.0", dep("hnh.ailleurs", "1.0.0"));
    b.poser("hnh.x", "1.0.0", dep("hnh.y", "1.0.0"));
    b.poser("hnh.y", "1.0.0", dep("hnh.z", "1.0.0"));
    b.poser("hnh.z", "1.0.0", dep("hnh.x", "1.0.0"));
    b.poser("hnh.ville", "1.0.0", json!({"ressources": ["carte.ville"]}));
    b.poser("hnh.quartier", "1.0.0", json!({"ressources": ["carte.port", "carte.ville"]}));
    b.poser("hnh.ennemi", "1.0.0", json!({"conflits": ["hnh.base"]}));
    b.poser("hnh.perso", "1.0.0", personnel());
    b.poser("hnh.lie", "1.0.0", dep("hnh.perso", "1.0.0"));
    b.poser("tiers.un", "1.0.0", json!({"genre": "greffon"}));
    b.poser("tiers.deux", "1.0.0", json!({"genre": "greffon"}));
    assert!(b.codes(&["hnh.base", "hnh.suite", "hnh.ville", "hnh.perso"]).is_empty());
    assert_eq!(b.codes(&["hnh.suite", "hnh.base"]), ["ordre"]);
    assert_eq!(b.codes(&["hnh.suite"]), ["dependance"]);
    assert_eq!(b.codes(&["hnh.seul"]), ["dependance"]);
    assert_eq!(b.codes(&["hnh.base", "hnh.exigeant"]), ["dependance_vieille"]);
    assert_eq!(b.codes(&["hnh.x", "hnh.y", "hnh.z", "hnh.base"]), ["boucle"]);
    assert_eq!(b.codes(&["hnh.ville", "hnh.quartier"]), ["ressource"]);
    assert_eq!(b.codes(&["hnh.base", "hnh.ennemi"]), ["conflit"]);
    assert_eq!(b.codes(&["hnh.ennemi", "hnh.base"]), ["conflit"]);
    assert_eq!(b.codes(&["hnh.perso", "hnh.lie"]), ["dependance_personnelle"]);
    assert_eq!(b.codes(&["tiers.un"]), ["solo"]);
    assert_eq!(b.codes(&["tiers.un", "tiers.deux"]), ["solo", "solo", "fichier"]);
    let texte = json!({"hnh_profil": 1, "mods": [{"id": "hnh.perdu", "version": "1.0.0", "empreinte": "ab".repeat(32), "actif": true, "parametres": {}}]}).to_string();
    let nom = b.p.importer_texte(&texte).unwrap();
    assert_eq!(b.p.verifier(&nom).unwrap()[0].code, "absent");
}

#[test]
fn un_mod_personnel_n_est_jamais_dans_les_exigences() {
    let mut b = banc();
    b.poser("hnh.convoi", "1.2.0", reglable());
    b.poser("hnh.lisibilite", "1.0.0", personnel());
    b.profil("Hôte", &["hnh.lisibilite", "hnh.convoi"]);
    let e = b.p.exigences("Hôte").unwrap();
    assert_eq!(e.mods.len(), 1);
    assert!(!serde_json::to_string(&e).unwrap().contains("lisibilite"));
    assert_eq!(e.mods[0].parametres, BTreeMap::from([("arrivees".into(), json!(3))]), "la teinte ne regarde que ce PC");
    b.p.regler("Hôte", "hnh.lisibilite", &valeur("teinte", json!("#000000"))).unwrap();
    b.p.regler("Hôte", "hnh.convoi", &valeur("teinte", json!("#000000"))).unwrap();
    assert_eq!(b.p.exigences("Hôte").unwrap().empreinte(), e.empreinte(), "une couleur ne fait pas une nouvelle campagne");
    b.p.regler("Hôte", "hnh.convoi", &valeur("arrivees", json!(5))).unwrap();
    assert_ne!(b.p.exigences("Hôte").unwrap().empreinte(), e.empreinte());
}

#[test]
fn ce_que_la_partie_dit_d_un_mod_d_ici_ne_compte_pas() {
    let (mut hote, mut ami) = (banc(), banc());
    hote.poser("hnh.tenue", "2.0.0", json!({"role": "apparence"}));
    hote.profil("P", &["hnh.tenue"]);
    let demande = |id: &str, version, empreinte| {
        let mut e = hote.p.exigences("P").unwrap();
        e.mods[0] = ExigenceMod { id: id.into(), version, empreinte, ..e.mods[0].clone() };
        e
    };
    // Un mod personnel, nomme « apparence » par l'hote, devine juste ou non : il ne lui repond jamais.
    let mien = ami.poser("hnh.lisibilite", "1.0.0", personnel());
    ami.profil("Moi", &["hnh.lisibilite"]);
    ami.p.activer("Moi").unwrap();
    for (version, empreinte) in [(Version(2, 0, 0), hote.p.exigences("P").unwrap().mods[0].empreinte), (Version(1, 0, 0), mien.empreinte)] {
        let e = demande("hnh.lisibilite", version, empreinte);
        assert_eq!(statuts(&ami.p.comparer(&e, "Moi").unwrap()), [(Statut::Repli, false)]);
        assert!(ami.p.entrer(&e).unwrap().is_empty(), "ni sa version, ni son empreinte");
    }
    // Un programme actif, nomme pareil, ferme toujours la porte.
    ami.poser("tiers.un", "1.0.0", json!({"genre": "greffon"}));
    ami.p.regler("Moi", "tiers.un", &allumer(true)).unwrap();
    let l = ami.p.comparer(&demande("tiers.un", Version(2, 0, 0), Empreinte([7; 32])), "Moi").unwrap();
    assert_eq!(statuts(&l), [(Statut::Interdit, true)]);
}

#[test]
fn comparer_dit_ligne_par_ligne_ce_qui_separe() {
    let (mut hote, mut ami) = (banc(), banc());
    hote.poser("hnh.convoi", "1.2.0", reglable());
    hote.profil("P", &["hnh.convoi"]);
    let e = hote.p.exigences("P").unwrap();
    let l = ami.p.comparer(&e, SANS_MODS).unwrap();
    assert_eq!(statuts(&l), [(Statut::Manquant, true)]);
    assert_eq!((l[0].octets, l[0].ici.as_deref(), l[0].la.as_deref()), (e.mods[0].octets, None, Some("1.2.0")));

    ami.poser("hnh.convoi", "1.1.0", reglable());
    ami.profil("Moi", &["hnh.convoi"]);
    let l = ami.p.comparer(&e, "Moi").unwrap();
    assert_eq!(statuts(&l), [(Statut::AutreVersion, true)]);
    assert!(l[0].quoi_faire.starts_with("Convoi 1.2.0 requis, 1.1.0 installé.") && l[0].quoi_faire.contains("depuis sa source"), "{}", l[0].quoi_faire);

    let mut autre = reglable();
    autre["description"] = json!("Pas les mêmes fichiers.");
    let faux_jumeau = ami.poser("hnh.convoi", "1.2.0", autre);
    ami.p.regler("Moi", "hnh.convoi", &Changement { empreinte: Some(faux_jumeau.empreinte), ..Default::default() }).unwrap();
    assert_eq!(statuts(&ami.p.comparer(&e, "Moi").unwrap()), [(Statut::AutreContenu, true)]);

    let vrai = ami.poser("hnh.convoi", "1.2.0", reglable());
    assert_eq!(vrai.empreinte, e.mods[0].empreinte, "le meme paquet donne la meme empreinte sur deux PC");
    let l = ami.p.comparer(&e, SANS_MODS).unwrap();
    assert_eq!((statuts(&l), l[0].octets), (vec![(Statut::Manquant, true)], 0), "il est deja dans la bibliotheque");
    ami.p.regler("Moi", "hnh.convoi", &Changement { empreinte: Some(vrai.empreinte), ..Default::default() }).unwrap();
    assert_eq!(statuts(&ami.p.comparer(&e, "Moi").unwrap()), [(Statut::Pret, false)]);

    hote.p.regler("P", "hnh.convoi", &valeur("arrivees", json!(5))).unwrap();
    let l = ami.p.comparer(&hote.p.exigences("P").unwrap(), "Moi").unwrap();
    assert_eq!(statuts(&l), [(Statut::Reglage, true)]);
    assert_eq!((l[0].ici.as_deref(), l[0].la.as_deref()), (Some("Arrivées : 3"), Some("Arrivées : 5")));

    ami.poser("hnh.lisibilite", "1.0.0", personnel());
    ami.p.regler("Moi", "hnh.lisibilite", &allumer(false)).unwrap();
    assert_eq!(statuts(&ami.p.comparer(&e, "Moi").unwrap()), [(Statut::Pret, false)], "une palette locale reste permise");
    ami.poser("hnh.meteo", "1.0.0", json!({}));
    ami.p.regler("Moi", "hnh.meteo", &allumer(false)).unwrap();
    assert_eq!(statuts(&ami.p.comparer(&e, "Moi").unwrap()), [(Statut::Pret, false), (Statut::Interdit, true)]);

    let mut ailleurs = e.clone();
    (ailleurs.jeu, ailleurs.hnh) = ("1.0.3".into(), "autre".into());
    let l = ami.p.comparer(&ailleurs, SANS_MODS).unwrap();
    assert_eq!(statuts(&l)[..2], [(Statut::AutreVersion, true), (Statut::AutreVersion, true)], "deux versions de HNH ne jouent pas ensemble");
}

#[test]
fn l_ordre_les_dependances_et_le_facultatif() {
    let (mut hote, mut ami) = (banc(), banc());
    let tout = |b: &mut Banc| {
        b.poser("hnh.base", "1.0.0", json!({}));
        b.poser("hnh.suite", "1.0.0", json!({"dependances": [{"id": "hnh.base", "version": "1.0.0"}]}));
        b.poser("hnh.autre", "1.0.0", json!({}));
    };
    tout(&mut hote);
    tout(&mut ami);
    hote.poser("hnh.tenue", "1.0.0", json!({"role": "apparence"}));
    hote.poser("hnh.regles", "1.0.0", json!({"role": "hote"}));
    hote.profil("P", &["hnh.base", "hnh.suite", "hnh.autre", "hnh.tenue", "hnh.regles"]);
    let e = hote.p.exigences("P").unwrap();
    ami.profil("Moi", &["hnh.base", "hnh.autre", "hnh.suite"]);
    let l = ami.p.comparer(&e, "Moi").unwrap();
    let pret = (Statut::Pret, false);
    assert_eq!(statuts(&l), [pret, pret, pret, (Statut::Repli, false), (Statut::Manquant, false), (Statut::Ordre, true)]);
    assert_eq!(l[5].la.as_deref(), Some("hnh.base, hnh.suite, hnh.autre"));

    let r = ami.p.preparer(&e, "Moi").unwrap();
    assert_eq!(statuts(&r.a_faire), [(Statut::Repli, false), (Statut::Manquant, false)], "facultatif : on entre quand meme, prevenu");
    let nom = r.profil.unwrap();
    assert_eq!(ids(&ami.p, &nom), ["hnh.base", "hnh.suite", "hnh.autre"]);
    ami.p.activer(&nom).unwrap();
    assert_eq!(ami.p.entrer(&e).unwrap().len(), 3);
    assert_eq!(code(ami.p.peut_heberger(&e)), "exigences.non", "sans les regles de l'hote, pas de releve");
    hote.p.activer("P").unwrap();
    hote.p.peut_heberger(&e).unwrap();

    let mut mal = e.clone();
    mal.mods.remove(0);
    assert!(statuts(&ami.p.comparer(&mal, SANS_MODS).unwrap()).contains(&(Statut::Dependance, true)), "l'hote a oublie la base");
    let mut mal = e.clone();
    mal.mods.swap(0, 1);
    assert!(statuts(&ami.p.comparer(&mal, SANS_MODS).unwrap()).contains(&(Statut::Ordre, true)));
    assert_eq!(ami.p.preparer(&mal, SANS_MODS).unwrap().profil, None);
}

#[test]
fn preparer_fait_un_profil_a_part_et_n_active_rien() {
    let (mut hote, mut ami) = (banc(), banc());
    hote.poser("hnh.convoi", "1.2.0", reglable());
    hote.profil("P", &["hnh.convoi"]);
    hote.p.regler("P", "hnh.convoi", &valeur("arrivees", json!(5))).unwrap();
    let e = hote.p.exigences("P").unwrap();

    ami.poser("hnh.convoi", "1.1.0", reglable());
    ami.poser("hnh.lisibilite", "1.0.0", personnel());
    ami.poser("hnh.genant", "1.0.0", json!({"role": "personnel", "conflits": ["hnh.convoi"]}));
    ami.poser("hnh.meteo", "1.0.0", json!({}));
    ami.poser("tiers.un", "1.0.0", json!({"genre": "greffon"}));
    ami.profil("Moi", &["hnh.convoi", "hnh.lisibilite", "hnh.meteo", "tiers.un"]);
    ami.p.activer("Moi").unwrap();
    let (avant, combien) = (ami.p.profil("Moi").unwrap(), ami.p.liste().len());

    let r = ami.p.preparer(&e, "Moi").unwrap();
    assert_eq!((r.profil, statuts(&r.a_faire)), (None, vec![(Statut::AutreVersion, true)]), "il manque la 1.2.0 : rien n'est cree");
    assert_eq!(ami.p.liste().len(), combien);

    ami.poser("hnh.convoi", "1.2.0", reglable());
    let nom = ami.p.preparer(&e, "Moi").unwrap().profil.unwrap();
    assert_eq!(ids(&ami.p, &nom), ["hnh.convoi", "hnh.lisibilite"], "ses mods personnels le suivent, ni la meteo ni le programme");
    assert_eq!((ami.p.profil("Moi").unwrap(), ami.p.actif()), (avant, "Moi"), "son profil et ce qui est actif n'ont pas bouge");
    assert!(ami.p.comparer(&e, &nom).unwrap().iter().all(|l| l.statut == Statut::Pret));
    assert_eq!(ami.p.preparer(&e, "Moi").unwrap().profil.as_ref(), Some(&nom), "deux clics : un seul profil");

    assert_eq!(code(ami.p.entrer(&e)), "exigences.non", "prepare n'est pas actif");
    ami.p.activer(&nom).unwrap();
    let dit = ami.p.entrer(&e).unwrap();
    assert_eq!(dit.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["hnh.convoi"], "l'hote n'apprend rien du reste");
    hote.p.regler("P", "hnh.convoi", &valeur("arrivees", json!(6))).unwrap();
    assert_eq!(code(ami.p.entrer(&hote.p.exigences("P").unwrap())), "exigences.non", "l'hote a change ses regles entre-temps");
    ami.p.regler(&nom, "hnh.convoi", &valeur("arrivees", json!(1))).unwrap();
    ami.p.entrer(&e).expect("ce qui compte est ce qui est charge, pas ce qui est coche depuis");
    assert_eq!(ami.p.precedent().unwrap(), "Moi", "et il retrouve le sien en un clic");

    ami.p.creer("Gêne", None).unwrap();
    ami.p.regler("Gêne", "hnh.genant", &allumer(false)).unwrap();
    let r = ami.p.preparer(&e, "Gêne").unwrap();
    assert_eq!((ids(&ami.p, &r.profil.unwrap()), statuts(&r.a_faire)), (vec!["hnh.convoi".to_owned()], vec![(Statut::Interdit, false)]), "coupe, et on le dit");
    let vide = Exigences { mods: vec![], ..e };
    assert_eq!(ami.p.preparer(&vide, "Gêne").unwrap().profil.as_deref(), Some("Gêne"), "il convient deja : pas de copie");
    assert_eq!(ami.p.preparer(&vide, "Moi").unwrap().profil.as_deref(), Some("En ligne : mes mods personnels"));
    assert_eq!(ami.p.preparer(&vide, SANS_MODS).unwrap().profil.as_deref(), Some(SANS_MODS));
}

#[test]
fn qui_joue_sans_ses_mods_n_a_que_ceux_de_la_partie() {
    let mut b = banc();
    b.poser("hnh.convoi", "1.0.0", reglable());
    b.poser("hnh.lisible", "1.0.0", personnel());
    b.profil("Hote", &["hnh.convoi"]);
    b.profil("Moi", &["hnh.lisible"]);
    let e = b.p.exigences("Hote").unwrap();
    let r = b.p.preparer_propre(&e, "Moi").unwrap();
    let propre = r.profil.unwrap();
    assert_eq!(ids(&b.p, &propre), ["hnh.convoi"]);
    assert!(r.a_faire.iter().any(|l| l.id == "hnh.lisible" && !l.bloque && l.quoi_faire.starts_with("Coupé pendant cette partie")), "{:?}", r.a_faire);
    let garde = b.p.preparer(&e, "Moi").unwrap().profil.unwrap();
    assert_eq!(ids(&b.p, &garde), ["hnh.convoi", "hnh.lisible"], "les autres gardent leurs mods personnels");
    assert_eq!(ids(&b.p, "Moi"), ["hnh.lisible"], "le profil de depart ne change jamais");
    // Relu sur le disque, sous chaque profil : la partie avec le mod, puis la partie sans mods.
    for (profil, avec, sans) in [(&garde[..], "mods.coupes", "mods.coupes"), ("Moi", "mods.coupes", "mods.coupes"), (&propre[..], "", "mods.coupes"), (SANS_MODS, "", "")] {
        b.p.activer(profil).unwrap();
        assert_eq!((code(b.p.sans_les_miens(&e.mods)), code(b.p.sans_les_miens(&[]))), (avec.into(), sans.into()), "{profil}");
    }
    let vide = Exigences { mods: Vec::new(), ..e };
    assert_eq!(b.p.preparer_propre(&vide, "Moi").unwrap().profil.as_deref(), Some(SANS_MODS));
}

#[test]
fn une_partie_ne_peut_pas_tout_demander() {
    let (mut hote, mut ami) = (banc(), banc());
    hote.poser("hnh.convoi", "1.2.0", reglable());
    hote.profil("P", &["hnh.convoi"]);
    let e = hote.p.exigences("P").unwrap();
    ami.poser("hnh.convoi", "1.2.0", reglable());
    let greffon = ami.poser("tiers.un", "1.0.0", json!({"genre": "greffon"}));

    let mut programme = e.clone();
    programme.mods[0] = ExigenceMod { id: "tiers.un".into(), version: Version(1, 0, 0), empreinte: greffon.empreinte, parametres: BTreeMap::new(), ..programme.mods[0].clone() };
    assert_eq!(statuts(&ami.p.comparer(&programme, SANS_MODS).unwrap()), [(Statut::Interdit, true)], "un programme ne se demande pas");
    assert_eq!(ami.p.preparer(&programme, SANS_MODS).unwrap().profil, None);
    for (cle, v) in [("arrivees", json!(99)), ("teinte", json!("#ffffff")), ("vitesse", json!(1))] {
        let mut regles = e.clone();
        regles.mods[0].parametres.insert(cle.into(), v);
        assert_eq!(statuts(&ami.p.comparer(&regles, SANS_MODS).unwrap()), [(Statut::Interdit, true)], "{cle}");
        assert_eq!(ami.p.preparer(&regles, SANS_MODS).unwrap().profil, None);
    }

    let fausse = |f: &dyn Fn(&mut Exigences)| {
        let mut x = e.clone();
        f(&mut x);
        code(ami.p.comparer(&x, SANS_MODS))
    };
    let cas: [&dyn Fn(&mut Exigences); 11] = [
        &|x| x.mods[0].role = RoleMod::Personnel,
        &|x| x.mods[0].id = "../../secret".into(),
        &|x| x.mods[0].id = "inconnu.x".into(),
        &|x| x.mods[0].nom = "a\u{202e}b".into(),
        &|x| x.mods[0].octets = u64::MAX,
        &|x| x.mods[0].dependances = vec![("C:/x".into(), Version(1, 0, 0))],
        &|x| x.mods[0].parametres = BTreeMap::from([("arrivees".into(), json!("a".repeat(5000)))]),
        &|x| x.mods[0].parametres = BTreeMap::from([("arrivees".into(), json!({"a": [1]}))]),
        &|x| x.mods.push(x.mods[0].clone()),
        &|x| x.mods = (0..65).map(|i| ExigenceMod { id: format!("hnh.m{i}"), ..x.mods[0].clone() }).collect(),
        &|x| x.jeu = "a\nb".into(),
    ];
    for (i, f) in cas.into_iter().enumerate() {
        assert_eq!(fausse(f), "exigence.fausse", "cas {i}");
    }
    assert_eq!(ami.p.liste().len(), 1, "aucun profil n'est ne de tout ca");
}

#[test]
fn un_profil_partage_ne_dit_rien_de_ce_pc() {
    let (mut b, mut ami) = (banc(), banc());
    for x in [&mut b, &mut ami] {
        x.poser("hnh.convoi", "1.2.0", reglable());
        x.poser("hnh.lisibilite", "1.0.0", personnel());
    }
    b.profil("Nom Privé", &["hnh.lisibilite", "hnh.convoi"]);
    b.p.regler("Nom Privé", "hnh.convoi", &valeur("arrivees", json!(7))).unwrap();
    b.p.regler("Nom Privé", "hnh.lisibilite", &valeur("teinte", json!("#123456"))).unwrap();
    let texte = b.p.exporter("Nom Privé").unwrap();
    for prive in ["Privé", "123456", "\\", "contenu.json", "auteur"] {
        assert!(!texte.contains(prive), "{prive} dans {texte}");
    }
    let nom = ami.p.importer_texte(&texte).unwrap();
    assert_eq!((nom.as_str(), ami.p.actif()), ("Profil importé", SANS_MODS));
    assert_eq!(ids(&ami.p, &nom), ["hnh.lisibilite", "hnh.convoi"], "dans le meme ordre");
    assert_eq!(ami.p.exigences(&nom).unwrap(), b.p.exigences("Nom Privé").unwrap());
    assert_eq!(ami.p.importer_texte(&texte).unwrap(), "Profil importé 2");

    let un = |id: &str| json!({"id": id, "version": "1.0.0", "empreinte": "ab".repeat(32), "actif": true, "parametres": {}});
    let accord = { let mut m = un("a.b"); m["accord"] = json!(true); m };
    for faux in [
        "".to_owned(), "{".into(), " ".repeat(70_000), "[".repeat(5000), json!({"hnh_profil": 2, "mods": []}).to_string(), json!({"hnh_profil": 1, "mods": [un("../x")]}).to_string(),
        json!({"hnh_profil": 1, "mods": [un("a.b"), un("a.b")]}).to_string(), json!({"hnh_profil": 1, "mods": [accord]}).to_string(),
        json!({"hnh_profil": 1, "mods": (0..65).map(|i| un(&format!("a.m{i}"))).collect::<Vec<_>>()}).to_string(),
    ] {
        assert_eq!(code(ami.p.importer_texte(&faux)), "profil.texte", "{}", &faux[..faux.len().min(80)]);
    }
}

#[test]
fn on_ne_remplit_pas_le_disque_de_profils() {
    let mut b = banc();
    (0..32).for_each(|i| b.p.creer(&format!("P{i}"), None).unwrap());
    assert_eq!(code(b.p.creer("De trop", None)), "profil.trop");
    assert_eq!(b.p.liste().len(), 33);
}
