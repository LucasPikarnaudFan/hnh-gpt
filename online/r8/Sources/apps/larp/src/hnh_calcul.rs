//! HNH : la file de calcul du jeu gardée avec les fils d'enregistrement ajoutés (`LARP_HNH_CALCUL_A_PART=1`,
//! coupé par défaut : rien d'ici n'est alors posé).
//!
//! Le jeu enregistre une partie de ses calculs dans un second contexte par fil (`cctx`) et les envoie sur ses files de
//! calcul pendant que l'autre file dessine. Au-delà de cinq fils, VODKA coupe tout ce calcul à part. La raison, lue
//! dans le programme : chaque contexte de calcul a un numéro, pris dans un octet de six bits (numéros 5 à 10). Le
//! septième contexte trouve le masque vide, et le jeu, qui ne le vérifie pas, lui donne le numéro 4 : celui d'une de
//! ses files. Ses jetons sont alors attendus sur la mauvaise file.
//!
//! Ce qui dépend de ce numéro, et ce qu'on en fait ici (tout avant que le jeu ne tourne) :
//! 1. le masque : un bit par fil (huit au plus, c'est un octet) ;
//! 2. les anneaux de l'ordonnanceur (64 jetons par contexte) : faits plus longs, les nouveaux remplis comme les siens ;
//! 3. les deux bornes « 5 à 10 » qui envoient un jeton vers ces anneaux : élargies ;
//! 4. le mot « dernier jeton » de chaque numéro : onze mots, puis d'autres données ; les deux instructions qui en
//!    prennent l'adresse la prennent chez nous.
//!
//! Avec l'éclairage coupé en parts (`LARP_LIGHTING_SPLIT`, allumé d'origine), une étape reste sur la file de dessin :
//! celle des particules. Elle part tout à la fin de l'éclairage, sur le contexte de calcul du fil. Coupé, ce fil n'a pas
//! enregistré le début, qui pose sur ce contexte des textures communes (`+0x205970`, `+0x50CC660`) que la coupe ne
//! repose que sur le contexte de dessin. Les deux autres étapes de l'éclairage partent de la première part, qui commence
//! comme l'étape entière ; la phase 11 coupée (`LARP_P11_SPLIT`) a ses deux points à part dans sa première part aussi.
//! Ces coupes restent donc.
//!
//! Tout ou rien : un point qui ne correspond pas défait les autres, et le calcul à part reste coupé comme avant.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use larp_game::hnh_calcul::{Calcul, CALCUL};
use larp_game::subrender::Site;

/// Les numéros qu'un jeton de ce module peut porter (0 à 15) ; le plus haut servi est 12.
const NUMEROS: usize = 16;
/// Une case d'anneau vide, comme le jeu la fait : jeton pas encore donné, personne n'attend.
const CASE_VIDE: u64 = 0xFF00_0000_0000_0000;
const CASES: usize = 64;

/// Le dernier jeton de chaque numéro, à la place des onze mots du jeu.
static DERNIERS: [AtomicU64; NUMEROS] = [const { AtomicU64::new(u64::MAX) }; NUMEROS];

/// Combien de contextes de calcul sont servis (0 : coupé, rien n'est changé).
static SERVIS: AtomicUsize = AtomicUsize::new(0);

/// `LARP_HNH_CALCUL_A_PART` : seul `1` exact l'allume.
fn demande_de(valeur: Option<&str>) -> bool {
    valeur.map(str::trim) == Some("1")
}

pub(crate) fn demande() -> bool {
    demande_de(std::env::var("LARP_HNH_CALCUL_A_PART").ok().as_deref())
}

/// Pour la ligne du journal : `on` seulement si tout est posé.
pub(crate) fn etat() -> &'static str {
    if SERVIS.load(Ordering::Acquire) == 0 { "off" } else { "on" }
}

/// Les contextes à servir pour `fils` fils d'enregistrement (un chacun, jamais moins que le jeu), ou pourquoi non.
fn contextes(c: &Calcul, fils: usize) -> Result<usize, String> {
    if fils > 8 {
        return Err(format!("{fils} fils : le masque des contextes de calcul est un octet, huit au plus"));
    }
    let n = fils.max(c.built);
    if c.first as usize + n > NUMEROS {
        return Err(format!("{n} contextes : le dernier numéro dépasse {NUMEROS}"));
    }
    Ok(n)
}

/// Une instruction à réécrire : où, les octets attendus, les nouveaux.
type Ecriture = (&'static str, usize, &'static [u8], Vec<u8>);

/// Les octets de fin d'une instruction remplacés.
fn fin(site: &Site, derniers: &[u8]) -> Vec<u8> {
    let mut neuf = site.old.to_vec();
    let a = neuf.len() - derniers.len();
    neuf[a..].copy_from_slice(derniers);
    neuf
}

/// `lea ecx, [rax - haut]; cmp ecx, -(n + 1)` : vrai pour les numéros `first` à `first + n - 1`.
fn borne(c: &Calcul, site: &Site, n: usize) -> Vec<u8> {
    let mut neuf = site.old.to_vec();
    neuf[2] = (-((c.first as usize + n) as i32)) as i8 as u8;
    neuf[5] = (-(n as i32 + 1)) as i8 as u8;
    neuf
}

/// « Non » : `xor eax, eax; ret`, à la place de `mov ecx, 8` (le saut qui suit n'est plus atteint).
const NON: [u8; 5] = [0x31, 0xC0, 0xC3, 0x90, 0x90];

/// Tout ce qui est réécrit en place pour `n` contextes ; `coupe` : l'éclairage est enregistré en parts.
fn ecritures(c: &Calcul, n: usize, coupe: bool) -> Vec<Ecriture> {
    let mut e = vec![
        ("le masque des contextes de calcul", c.mask.rva, c.mask.old, fin(&c.mask, &[((1u32 << n) - 1) as u8])),
        ("la taille des anneaux", c.rings.rva, c.rings.old, fin(&c.rings, &((c.ring * n) as u32).to_le_bytes())),
        ("la borne de lecture d'un jeton", c.bounds[0].rva, c.bounds[0].old, borne(c, &c.bounds[0], n)),
        ("la borne d'attente d'un jeton", c.bounds[1].rva, c.bounds[1].old, borne(c, &c.bounds[1], n)),
    ];
    if coupe {
        e.push(("l'étape des particules", c.particules.rva, c.particules.old, NON.to_vec()));
    }
    e
}

/// `mov rax, adresse; ret`, à la place de `lea rax, [derniers jetons]`.
fn adresse_des_derniers(table: usize) -> Vec<u8> {
    let mut code = vec![0x48, 0xB8];
    code.extend((table as u64).to_le_bytes());
    code.push(0xC3);
    code
}

/// Pose tout pour `fils` fils ; `coupe` : l'éclairage est enregistré en parts, l'étape des particules reste alors sur la
/// file de dessin. Rend le nombre de contextes servis ; en cas d'erreur, ce qui était écrit est remis et l'appelant coupe
/// le calcul à part comme avant.
///
/// # Safety
/// `base` est l'image exacte de la table, projetée, et aucun code du jeu n'a encore tourné.
pub(crate) unsafe fn poser(base: usize, fils: usize, coupe: bool) -> Result<usize, String> {
    let c = &CALCUL;
    let n = contextes(c, fils)?;
    // D'abord tout relire : rien n'est écrit si un seul point diffère.
    let sites = [&c.mask, &c.rings, &c.bounds[0], &c.bounds[1], &c.last[0], &c.last[1], &c.particules];
    for site in &sites[..if coupe { 7 } else { 6 }] {
        // SAFETY: du code projeté, par contrat.
        if unsafe { std::slice::from_raw_parts((base + site.rva) as *const u8, site.old.len()) } != site.old {
            return Err(format!("autres octets à jeu+{:#x}", site.rva));
        }
    }
    let mut faites: Vec<Ecriture> = Vec::new();
    let mut echec = None;
    for e in ecritures(c, n, coupe) {
        // SAFETY: par contrat ; les octets d'avant sont comparés.
        if let Err(err) = unsafe { larp_loader::patch(base + e.1, e.2, &e.3) } {
            echec = Some(format!("{} à jeu+{:#x} : {err}", e.0, e.1));
            break;
        }
        faites.push(e);
    }
    let mut detournees = 0;
    if echec.is_none() {
        let code = adresse_des_derniers(DERNIERS.as_ptr() as usize);
        for site in &c.last {
            // SAFETY: par contrat ; l'instruction ne change que rax, l'appel aussi.
            if let Err(err) = unsafe { larp_loader::call_stub(base + site.rva, site.old, &code) } {
                echec = Some(format!("les derniers jetons à jeu+{:#x} : {err}", site.rva));
                break;
            }
            detournees += 1;
        }
    }
    let Some(echec) = echec else {
        SERVIS.store(n, Ordering::Release);
        return Ok(n);
    };
    for (_, rva, ancien, neuf) in faites.into_iter().rev() {
        // SAFETY: nos propres octets, remis comme ils étaient. Les deux `lea` déjà détournés restent : chez nous, les
        // onze mots du jeu tiennent aussi, donc ils servent pareil.
        let _ = unsafe { larp_loader::patch(base + rva, &neuf, ancien) };
    }
    Err(format!("{echec} (remis comme avant, {detournees} adresse(s) gardée(s) chez nous)"))
}

/// Après le constructeur de l'ordonnanceur (`this`) : les anneaux des contextes ajoutés, remplis comme les siens.
///
/// # Safety
/// `this` sort du constructeur du jeu, et [`poser`] a réussi avant (les anneaux sont alloués assez longs).
pub(crate) unsafe fn anneaux(this: usize) {
    let n = SERVIS.load(Ordering::Acquire);
    if n == 0 || this == 0 {
        return;
    }
    let c = &CALCUL;
    // SAFETY: par contrat.
    unsafe {
        let premier = ((this + c.first_at) as *const u8).read();
        let construits = ((this + c.count_at) as *const u32).read() as usize;
        let table = ((this + c.rings_at) as *const usize).read();
        assert!(premier == c.first && construits == c.built && table != 0, "ordonnanceur de calcul inattendu : {premier}, {construits}");
        remplir(c, table, construits, n);
        ((this + c.count_at) as *mut u32).write(n as u32);
    }
}

/// Les anneaux `de..a` vides : 64 cases sans jeton, rien de fini (-1), rien de pris (0).
///
/// # Safety
/// `table` a la place de `a` anneaux.
unsafe fn remplir(c: &Calcul, table: usize, de: usize, a: usize) {
    for k in de..a {
        let anneau = table + k * c.ring;
        // SAFETY: par contrat.
        unsafe {
            for case in 0..CASES {
                ((anneau + case * 8) as *mut u64).write(CASE_VIDE);
            }
            ((anneau + c.done_at) as *mut u64).write(u64::MAX);
            ((anneau + c.taken_at) as *mut u64).write(0);
        }
    }
}

#[cfg(test)]
#[path = "hnh_calcul/tests.rs"]
mod tests;
