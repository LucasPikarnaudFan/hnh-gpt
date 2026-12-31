// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce qu'on verifie a la porte, et le nettoyage de tout texte venu d'un autre PC.
use hnh_contrat::{Entree, Exigences, JoueurId, ModPret, PROTOCOLE, Participant, Refus, RoleMod, nom_propre};
use std::collections::BTreeSet;

pub(crate) const PLACES_MAX: u8 = 32;
pub(crate) const MODS_MAX: usize = 512;
const MESSAGE_MAX: usize = 240;

/// Ce PC peut-il entrer avec ce qu'il annonce ? Un mod commun doit etre exactement le meme ; une apparence qui manque a un repli.
/// Un mod de l'hote n'est demande qu'a celui qui prend la suite (`pour_heberger`).
pub(crate) fn verifier(x: &Exigences, e: &Entree) -> Result<(), Refus> {
    nom_propre(&e.nom)?;
    if e.protocole != PROTOCOLE {
        return Err(Refus::nouveau("protocole", "Vos deux versions de HNH Online ne se comprennent pas. Mettez-vous à jour tous les deux."));
    }
    // Le texte entier : la version du launcher et la marque de ses fichiers en ligne. Deux jeux de fichiers differents ne se montrent pas pareil.
    if e.hnh != x.hnh {
        return Err(Refus::nouveau("version", "Vos deux HNH n'ont pas la même version. Mettez vos deux launchers à jour, puis réessayez."));
    }
    if e.jeu != x.jeu {
        return Err(Refus::nouveau("jeu.version", format!("Version du jeu {} requise, {} installée.", phrase(&x.jeu, 24), phrase(&e.jeu, 24))));
    }
    if e.mods.len() > MODS_MAX {
        return Err(Refus::nouveau("mods.trop", "Trop de mods annoncés."));
    }
    accorder(x, &e.mods, &[RoleMod::Commun])
}

/// Ce qu'il faut en plus pour prendre la suite de l'hote.
pub(crate) fn pour_heberger(x: &Exigences, mods: &[ModPret]) -> Result<(), Refus> {
    accorder(x, mods, &[RoleMod::Commun, RoleMod::Hote])
}

fn accorder(x: &Exigences, mods: &[ModPret], roles: &[RoleMod]) -> Result<(), Refus> {
    let ecarts: Vec<String> = x.mods.iter().filter(|m| roles.contains(&m.role)).filter_map(|m| {
        let nom = phrase(&m.nom, 40);
        let mut miens = mods.iter().filter(|p| p.id == m.id).peekable();
        if miens.peek().is_none() {
            return Some(format!("{nom} {} manque", m.version));
        }
        let autre = miens.find(|p| p.version != m.version || p.empreinte != m.empreinte)?;
        Some(if autre.version == m.version {
            format!("{nom} {} n'a pas le même contenu", m.version)
        } else {
            format!("{nom} {} requis, {} installé", m.version, autre.version)
        })
    }).collect();
    if ecarts.is_empty() {
        return Ok(());
    }
    let suite = if ecarts.len() > 3 { format!(" ; et {} de plus", ecarts.len() - 3) } else { String::new() };
    Err(Refus::nouveau("mods.differents", format!("Mods à accorder : {}{suite}.", ecarts[..ecarts.len().min(3)].join(" ; "))))
}

/// Un texte venu d'ailleurs : une ligne, sans caractere cache, `max` caracteres au plus.
pub(crate) fn phrase(t: &str, max: usize) -> String {
    let t: String = t.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !hnh_contrat::cachee(*c)).take(max).collect();
    t.trim().to_owned()
}

/// Un message du chat : 1 a 240 caracteres visibles.
pub(crate) fn message(t: &str) -> Option<String> {
    if t.len() > 16 * MESSAGE_MAX {
        return None;
    }
    let p = phrase(t, MESSAGE_MAX + 1);
    (1..=MESSAGE_MAX).contains(&p.chars().count()).then_some(p)
}

/// La liste des joueurs dite par un hote : bornee, sans double, avec lui et moi dedans. Un nom qui ne va pas est remplace.
pub(crate) fn liste(mut l: Vec<Participant>, moi: &JoueurId, hote: &JoueurId) -> Option<Vec<Participant>> {
    let uniques = |n: usize| n == l.len();
    let bonne = l.len() <= PLACES_MAX as usize
        && uniques(l.iter().map(|p| p.id).collect::<BTreeSet<_>>().len())
        && uniques(l.iter().map(|p| p.place).collect::<BTreeSet<_>>().len())
        && [moi, hote].iter().all(|q| l.iter().any(|p| p.id == **q));
    if !bonne {
        return None;
    }
    for p in &mut l {
        p.nom = nom_propre(&p.nom).unwrap_or_else(|_| format!("Joueur {}", u32::from(p.place) + 1));
    }
    l.sort_by_key(|p| p.place);
    Some(l)
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_contrat::{Empreinte, ExigenceMod, Version};

    fn un_mod(id: &str, role: RoleMod) -> ExigenceMod {
        ExigenceMod {
            id: id.into(), nom: id.into(), role, version: Version(1, 2, 0), empreinte: Empreinte([1; 32]), dependances: vec![],
            parametres: Default::default(), sauvegarde: 0, redistribuable: true, octets: 1,
        }
    }
    fn pret(id: &str, version: Version, e: u8) -> ModPret { ModPret { id: id.into(), version, empreinte: Empreinte([e; 32]) } }

    #[test]
    fn les_mods_se_comparent_role_par_role() {
        let x = Exigences {
            jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0),
            mods: vec![un_mod("Convoi", RoleMod::Commun), un_mod("Peinture", RoleMod::Apparence), un_mod("Trafic", RoleMod::Hote)],
        };
        let e = |mods| Entree { nom: "Léa".into(), protocole: PROTOCOLE, jeu: "1".into(), hnh: "1".into(), mods };
        let bon = pret("Convoi", Version(1, 2, 0), 1);
        assert_eq!(verifier(&x, &e(vec![bon.clone()])), Ok(()), "sans l'apparence ni le mod de l'hote");
        assert_eq!(pour_heberger(&x, std::slice::from_ref(&bon)).unwrap_err().texte, "Mods à accorder : Trafic 1.2.0 manque.");
        assert_eq!(pour_heberger(&x, &[bon.clone(), pret("Trafic", Version(1, 2, 0), 1)]), Ok(()));
        for (mods, dit) in [
            (vec![], "Convoi 1.2.0 manque"),
            (vec![pret("Convoi", Version(1, 1, 0), 1)], "Convoi 1.2.0 requis, 1.1.0 installé"),
            (vec![pret("Convoi", Version(1, 2, 0), 9)], "Convoi 1.2.0 n'a pas le même contenu"),
            (vec![bon.clone(), pret("Convoi", Version(1, 2, 0), 9)], "Convoi 1.2.0 n'a pas le même contenu"),
        ] {
            let r = verifier(&x, &e(mods)).unwrap_err();
            assert_eq!((r.code.as_str(), r.texte), ("mods.differents", format!("Mods à accorder : {dit}.")));
        }
        assert_eq!(verifier(&x, &Entree { protocole: 1, ..e(vec![bon.clone()]) }).unwrap_err().code, "protocole");
        assert_eq!(verifier(&x, &Entree { jeu: "2".into(), ..e(vec![bon.clone()]) }).unwrap_err().code, "jeu.version");
        for hnh in ["1.16.1", "1-3fa2b1c4", ""] {
            let r = verifier(&x, &Entree { hnh: hnh.into(), jeu: "2".into(), ..e(vec![]) }).unwrap_err();
            assert!(r.code == "version" && r.texte.contains("Mettez vos deux launchers à jour"), "avant tout le reste : c'est la premiere chose a faire. {r}");
        }
        assert_eq!(verifier(&x, &Entree { nom: "a\u{202e}b".into(), ..e(vec![bon.clone()]) }).unwrap_err().code, "nom.faux");
        assert_eq!(verifier(&x, &e(vec![bon; MODS_MAX + 1])).unwrap_err().code, "mods.trop");
        let cinq = Exigences { mods: (0..5).map(|i| un_mod(&format!("m{i}"), RoleMod::Commun)).collect(), ..x };
        assert!(verifier(&cinq, &e(vec![])).unwrap_err().texte.ends_with("m2 1.2.0 manque ; et 2 de plus."));
    }

    #[test]
    fn un_texte_du_dehors_est_nettoye() {
        assert_eq!(phrase("  a\tb\n\u{202e}c\u{200b}d\u{7}  ", 99), "a b cd");
        assert_eq!(phrase("abcdef", 3), "abc");
        assert_eq!(message(&"é".repeat(240)).unwrap().chars().count(), 240);
        for faux in [String::new(), " \n ".into(), "\u{200b}".into(), "é".repeat(241), "a".repeat(9999)] {
            assert_eq!(message(&faux), None);
        }
    }

    #[test]
    fn une_liste_fausse_est_refusee() {
        let j = |i: u8, place: u8| Participant { id: JoueurId([i; 32]), place, nom: "\n".into(), role: hnh_contrat::Role::Membre, present: true };
        let (a, b) = (JoueurId([1; 32]), JoueurId([2; 32]));
        let l = liste(vec![j(2, 1), j(1, 0)], &a, &b).unwrap();
        assert_eq!((l[0].id, l[0].nom.as_str(), l[1].nom.as_str()), (a, "Joueur 1", "Joueur 2"));
        for faux in [vec![], vec![j(1, 0)], vec![j(1, 0), j(2, 0)], vec![j(1, 0), j(2, 1), j(2, 2)], (0..40).map(|i| j(i, i)).collect()] {
            assert_eq!(liste(faux, &a, &b), None);
        }
    }
}
