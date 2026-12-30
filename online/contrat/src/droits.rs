// SPDX-License-Identifier: GPL-3.0-or-later
//! Les mods pendant une partie en ligne : qui garde les siens, et ce qu'une partie a le droit de demander.
//! La liste des identites est posee a la CONSTRUCTION (`HNH_CLES_MODS` : 64 chiffres chacune, separees par une virgule, sans espace), et
//! seulement la : ni un message, ni un fichier, ni une variable posee au lancement n'y changent rien. Vide : personne. Mal ecrite : la
//! construction s'arrete, plutot que de laisser croire a une liste. Une identite ne se declare pas : la liaison chiffree l'a prouvee.
use crate::{ExigenceMod, JoueurId, ModPret, Refus};

const CHIFFRES: usize = 64;
const LISTE: &str = match option_env!("HNH_CLES_MODS") {
    Some(l) => l,
    None => "",
};
static CLES: [JoueurId; combien(LISTE)] = lire(LISTE);

/// Ce joueur garde-t-il ses mods pendant une partie en ligne ?
pub fn mods_permis(qui: &JoueurId) -> bool {
    permis_dans(&CLES, qui)
}

/// La meme regle avec une liste donnee : pour les essais.
pub fn permis_dans(liste: &[JoueurId], qui: &JoueurId) -> bool {
    liste.contains(qui)
}

/// Qui n'est pas permis joue sans aucun mod a lui : chacun de ceux qu'il a doit etre de ceux que la partie demande, au contenu pres.
pub fn sans_mods_a_lui(demandes: &[ExigenceMod], siens: &[ModPret]) -> Result<(), Refus> {
    let de_la_partie = |s: &ModPret| demandes.iter().any(|d| d.id == s.id && d.version == s.version && d.empreinte == s.empreinte);
    if siens.iter().all(de_la_partie) {
        return Ok(());
    }
    let dit = "Tes mods sont coupés pendant cette partie en ligne. Prends le profil « Sans mods », ou laisse « Préparer et rejoindre » en faire un propre : ton profil à toi ne change pas.";
    Err(Refus::nouveau("mods.coupes", dit))
}

/// Les mods communs d'une partie ne sont suivis que si une personne permise les a choisis (`choisis`) : son hote.
pub fn mods_de_la_partie(demandes: &[ExigenceMod], choisis: bool) -> Result<(), Refus> {
    if demandes.is_empty() || choisis {
        return Ok(());
    }
    Err(Refus::nouveau("mods.partie", "Cette partie demande des mods que ton HNH n'accepte pas. Demande à l'hôte de la rouvrir sans mods."))
}

const fn combien(t: &str) -> usize {
    if t.is_empty() {
        return 0;
    }
    assert!((t.len() + 1) % (CHIFFRES + 1) == 0, "HNH_CLES_MODS : des identites de 64 chiffres, separees par une virgule, sans espace");
    (t.len() + 1) / (CHIFFRES + 1)
}

const fn lire<const N: usize>(t: &str) -> [JoueurId; N] {
    let b = t.as_bytes();
    let mut r = [JoueurId([0; 32]); N];
    let mut i = 0;
    while i < N {
        let debut = i * (CHIFFRES + 1);
        assert!(i == 0 || b[debut - 1] == b',', "HNH_CLES_MODS : une virgule entre deux identites");
        let mut k = 0;
        while k < 32 {
            r[i].0[k] = chiffre(b[debut + 2 * k]) << 4 | chiffre(b[debut + 2 * k + 1]);
            k += 1;
        }
        i += 1;
    }
    r
}

const fn chiffre(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => panic!("HNH_CLES_MODS : seulement 0 a 9 et a a f"),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::{Empreinte, RoleMod, Version};
    use std::panic::catch_unwind;

    fn cle(n: u8) -> String {
        JoueurId([n; 32]).to_string()
    }

    #[test]
    fn la_liste_se_lit_a_la_construction_ou_l_arrete() {
        assert_eq!(combien(""), 0);
        let deux = format!("{},{}", cle(0x1f), cle(0xa0));
        assert_eq!(combien(&deux), 2);
        assert_eq!(lire::<2>(&deux), [JoueurId([0x1f; 32]), JoueurId([0xa0; 32])]);
        assert_eq!(lire::<1>(&cle(0x5c))[0], cle(0x5c).parse().unwrap(), "la meme lecture que partout ailleurs");
        for faux in [cle(1)[1..].to_owned(), format!("{},", cle(1)), format!(",{}", cle(1)), format!(" {}", cle(1)), format!("{}\n", cle(1)), "oui".into(), "*".into()] {
            assert!(catch_unwind(|| combien(&faux)).is_err(), "{faux:?}");
        }
        for faux in [cle(0xab).to_uppercase(), format!("{};{}", cle(1), cle(2)), format!("{}g", &cle(1)[1..])] {
            let n = combien(&faux);
            assert!(catch_unwind(|| if n == 1 { lire::<1>(&faux).len() } else { lire::<2>(&faux).len() }).is_err(), "{faux:?}");
        }
    }

    /// La liste de cette construction-ci est celle de `HNH_CLES_MODS` ; pas posee : vide, donc personne.
    #[test]
    fn vide_personne_n_est_permis() {
        assert_eq!(CLES.len(), combien(LISTE));
        for n in 0..=255u8 {
            let j = JoueurId([n; 32]);
            assert_eq!(mods_permis(&j), LISTE.contains(&j.to_string()));
            assert!(!permis_dans(&[], &j));
        }
        assert!(permis_dans(&[JoueurId([1; 32]), JoueurId([2; 32])], &JoueurId([2; 32])));
        let mut voisine = [2; 32];
        voisine[31] = 3;
        assert!(!permis_dans(&[JoueurId([2; 32])], &JoueurId(voisine)), "presque la bonne cle n'est pas la bonne");
    }

    #[test]
    fn un_mod_a_soi_se_voit_meme_deguise() {
        let demande = |id: &str, e: u8| ExigenceMod {
            id: id.into(), nom: id.into(), role: RoleMod::Commun, version: Version(1, 2, 0), empreinte: Empreinte([e; 32]), dependances: vec![],
            parametres: Default::default(), sauvegarde: 0, redistribuable: true, octets: 1,
        };
        let sien = |id: &str, version: Version, e: u8| ModPret { id: id.into(), version, empreinte: Empreinte([e; 32]) };
        let partie = [demande("hnh.convoi", 1)];
        let bon = sien("hnh.convoi", Version(1, 2, 0), 1);
        assert_eq!(sans_mods_a_lui(&partie, &[]), Ok(()));
        assert_eq!(sans_mods_a_lui(&partie, std::slice::from_ref(&bon)), Ok(()));
        // Un autre mod ; le meme nom, un autre numero ; le meme numero, d'autres fichiers.
        for faux in [sien("hnh.triche", Version(1, 2, 0), 1), sien("hnh.convoi", Version(1, 3, 0), 1), sien("hnh.convoi", Version(1, 2, 0), 9)] {
            let r = sans_mods_a_lui(&partie, &[bon.clone(), faux]).unwrap_err();
            assert!(r.code == "mods.coupes" && r.texte.starts_with("Tes mods sont coupés pendant cette partie en ligne."), "{r}");
        }
        assert_eq!(sans_mods_a_lui(&[], &[bon]).unwrap_err().code, "mods.coupes");

        assert_eq!(mods_de_la_partie(&[], false), Ok(()), "une partie sans mods est ouverte a tous");
        assert_eq!(mods_de_la_partie(&partie, true), Ok(()));
        assert_eq!(mods_de_la_partie(&partie, false).unwrap_err().code, "mods.partie");
    }
}
