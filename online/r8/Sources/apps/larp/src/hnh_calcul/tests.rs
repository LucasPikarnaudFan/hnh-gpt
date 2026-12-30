use super::*;

/// Le jeu prend un numéro (`+0x1C2B7B1`) : le bit libre le plus bas, puis `12 - (lzcnt(bit) - 24)`, sans regarder s'il
/// restait un bit.
fn prendre(masque: &mut u8) -> u8 {
    let bit = *masque & masque.wrapping_neg();
    *masque -= bit;
    12u8.wrapping_sub((u32::from(bit).leading_zeros() as u8).wrapping_sub(24))
}

/// Le jeu décide si un jeton est à un contexte de calcul : `lea ecx, [rax + a]; cmp ecx, b; ja`.
fn vers_les_anneaux(code: &[u8], numero: u32) -> bool {
    let ecx = numero.wrapping_add(code[2] as i8 as i32 as u32);
    ecx > (code[5] as i8 as i32 as u32)
}

#[test]
fn seul_un_exact_allume() {
    for v in [None, Some(""), Some("0"), Some("on"), Some("true"), Some("11")] {
        assert!(!demande_de(v), "{v:?}");
    }
    assert!(demande_de(Some("1")) && demande_de(Some(" 1 ")));
}

#[test]
fn masque_du_jeu_vide_donne_le_numero_d_une_file() {
    // Ce qui casse si on laisse seulement l'interrupteur allumé avec huit fils : les 7e et 8e contextes ont le numéro 4.
    let mut masque = 0x3F;
    let donnes: Vec<u8> = (0..8).map(|_| prendre(&mut masque)).collect();
    assert_eq!(donnes, [5, 6, 7, 8, 9, 10, 4, 4]);
}

#[test]
fn chaque_fil_a_son_numero() {
    for fils in 6..=8 {
        let n = contextes(&CALCUL, fils).unwrap();
        let mut masque = *ecritures(&CALCUL, n, false)[0].3.last().unwrap();
        let donnes: Vec<u8> = (0..fils).map(|_| prendre(&mut masque)).collect();
        assert_eq!(donnes, (5..5 + fils as u8).collect::<Vec<_>>());
        assert!(donnes.iter().all(|&d| (d as usize) < NUMEROS));
    }
    assert!(contextes(&CALCUL, 9).is_err());
}

#[test]
fn les_bornes_prennent_les_contextes_et_rien_d_autre() {
    for site in &CALCUL.bounds {
        for n in 6..=8 {
            let code = borne(&CALCUL, site, n);
            for numero in 0..=255 {
                assert_eq!(vers_les_anneaux(&code, numero), (5..5 + n as u32).contains(&numero), "{n} contextes, numéro {numero}");
            }
        }
    }
}

#[test]
fn six_contextes_rend_les_octets_du_jeu() {
    // Le calcul des octets est juste : pour les six du jeu il redonne exactement les siens.
    for (nom, _, ancien, neuf) in ecritures(&CALCUL, 6, false) {
        assert_eq!(neuf, ancien, "{nom}");
    }
    for (_, _, ancien, neuf) in ecritures(&CALCUL, 8, true) {
        assert!(neuf.len() == ancien.len() && neuf != ancien);
    }
    assert_eq!(ecritures(&CALCUL, 8, false)[1].3, [0xB9, 0x80, 0x10, 0, 0]);
}

#[test]
fn les_anneaux_ajoutes_sont_vides_et_ne_debordent_pas() {
    let mots = CALCUL.ring / 8;
    let mut table = vec![0x1234_5678u64; mots * 9];
    // SAFETY: neuf anneaux, on remplit le 7e et le 8e.
    unsafe { remplir(&CALCUL, table.as_mut_ptr() as usize, 6, 8) };
    assert!(table[..6 * mots].iter().all(|&m| m == 0x1234_5678), "les anneaux du jeu sont touchés");
    assert!(table[8 * mots..].iter().all(|&m| m == 0x1234_5678), "débordement");
    for k in 6..8 {
        let a = &table[k * mots..(k + 1) * mots];
        assert!(a[..CASES].iter().all(|&m| m == CASE_VIDE));
        assert_eq!((a[CASES], a[CASES + 1]), (u64::MAX, 0));
    }
}

#[test]
fn les_derniers_jetons_tiennent_chez_nous() {
    let code = adresse_des_derniers(DERNIERS.as_ptr() as usize);
    assert_eq!((code.len(), code[0], code[1], code[10]), (11, 0x48, 0xB8, 0xC3));
    assert_eq!(u64::from_le_bytes(code[2..10].try_into().unwrap()) as usize, DERNIERS.as_ptr() as usize);
    assert!(DERNIERS.iter().all(|d| d.load(Ordering::Relaxed) == u64::MAX));
}

/// Une image factice : les octets du jeu aux endroits de la table, des zéros ailleurs.
fn image() -> Vec<u8> {
    let c = &CALCUL;
    let sites = [&c.mask, &c.rings, &c.bounds[0], &c.bounds[1], &c.last[0], &c.last[1], &c.particules];
    let fin = sites.iter().map(|s| s.rva + s.old.len()).max().unwrap();
    let mut image = vec![0u8; fin + 64];
    for s in sites {
        image[s.rva..s.rva + s.old.len()].copy_from_slice(s.old);
    }
    image
}

#[test]
fn pose_entiere_puis_anneaux_et_refus_sans_rien_ecrire() {
    let c = &CALCUL;
    // Un seul octet différent : refus, et l'image reste au bit près.
    let mut autre = image();
    autre[c.bounds[1].rva + 5] ^= 1;
    let avant = autre.clone();
    // SAFETY: notre propre mémoire, aussi longue que la table le demande.
    assert!(unsafe { poser(autre.as_mut_ptr() as usize, 8, true) }.is_err());
    assert!(autre == avant, "un refus a écrit quelque chose");
    // Trop de fils : refus avant toute lecture.
    // SAFETY: rien n'est lu ni écrit.
    assert!(unsafe { poser(0, 9, false) }.is_err());
    // Coupé : le constructeur de l'ordonnanceur n'est suivi de rien.
    let mots = c.ring / 8;
    let mut anneaux_du_jeu = vec![7u64; mots * 9];
    let mut objet = vec![0u64; 0x860 / 8];
    objet[c.rings_at / 8] = anneaux_du_jeu.as_mut_ptr() as u64;
    objet[c.first_at / 8] = 5 | 6 << 32;
    let (avant, objet_avant) = (anneaux_du_jeu.clone(), objet.clone());
    // SAFETY: un objet rangé comme celui du jeu.
    unsafe { anneaux(objet.as_mut_ptr() as usize) };
    assert!(anneaux_du_jeu == avant && objet == objet_avant, "coupé, et pourtant quelque chose a changé");

    // L'étape des particules inconnue : refus si l'éclairage est coupé en parts (il faut la retenir), sinon elle ne compte pas.
    let mut autre = image();
    autre[c.particules.rva + 1] ^= 1;
    let avant = autre.clone();
    // SAFETY: notre propre mémoire.
    assert!(unsafe { poser(autre.as_mut_ptr() as usize, 8, true) }.is_err());
    assert!(autre == avant, "un refus a écrit quelque chose");

    let mut jeu = image();
    let base = jeu.as_mut_ptr() as usize;
    // SAFETY: notre propre mémoire.
    assert_eq!(unsafe { poser(base, 8, true) }, Ok(8));
    let lu = |rva: usize, n: usize| jeu[rva..rva + n].to_vec();
    assert_eq!(lu(c.particules.rva, 5), [0x31, 0xC0, 0xC3, 0x90, 0x90], "l'étape des particules partirait à part");
    assert_eq!(lu(c.mask.rva, 7), [0xC6, 0x05, 0xCE, 0x6A, 0x17, 0x05, 0xFF]);
    assert_eq!(lu(c.rings.rva, 5), [0xB9, 0x80, 0x10, 0, 0]);
    for b in &c.bounds {
        assert_eq!(lu(b.rva, 6), [0x8D, 0x48, 0xF3, 0x83, 0xF9, 0xF7]);
    }
    for l in &c.last {
        assert_eq!(jeu[l.rva], 0xE8, "l'adresse des derniers jetons n'est pas détournée");
    }
    // L'ordonnanceur construit après la pose : deux anneaux de plus, les six du jeu intacts, rien au-delà.
    // SAFETY: neuf anneaux de place, huit servis.
    unsafe { anneaux(objet.as_mut_ptr() as usize) };
    assert_eq!(objet[c.first_at / 8], 5 | 8 << 32);
    assert!(anneaux_du_jeu[..6 * mots].iter().all(|&m| m == 7) && anneaux_du_jeu[8 * mots..].iter().all(|&m| m == 7));
    assert_eq!(anneaux_du_jeu[7 * mots], CASE_VIDE);

    // Éclairage entier (`LARP_LIGHTING_SPLIT=0`) : tout est posé et l'étape des particules part à part, comme sur console.
    let mut entier = image();
    // SAFETY: notre propre mémoire.
    assert_eq!(unsafe { poser(entier.as_mut_ptr() as usize, 8, false) }, Ok(8));
    assert_eq!(&entier[c.particules.rva..][..5], c.particules.old);
    assert_eq!(entier[c.mask.rva + 6], 0xFF);
    SERVIS.store(0, Ordering::Release);
}
