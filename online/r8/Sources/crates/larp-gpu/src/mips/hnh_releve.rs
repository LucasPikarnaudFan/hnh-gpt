//! HNH, 28 déc. 2026 : relevé des textures que le jeu charge, avec leur nom ([`super::Name`]) et un petit niveau de chacune
//! (`LARP_HNH_RELEVE_TEXTURES=<fichier neuf>`, coupé par défaut : rien n'est lu, copié ni écrit).
//!
//! Pour changer l'apparence d'un personnage, il faut savoir lesquelles des milliers de textures l'habillent. Les noms en clair
//! ne sont pas dans le jeu, mais une image se reconnaît, et une tenue arrive au moment où il l'enfile : chaque texture est
//! donc gardée une fois, avec l'heure et une petite image, à regarder après la partie.
//!
//! Le petit niveau est déplié une seconde fois, sur le fil qui vient de déplier la texture (quelques microsecondes pour 64 x 64
//! points) ; un fil à part écrit. S'il prend du retard, la texture attend la prochaine fois que le jeu la charge.
//!
//! Les textures que la liste du joueur nomme ([`super::hnh_apparence`]) sont en plus gardées en entier, dans un second fichier à
//! côté (`textures-entieres.bin` pour `textures.bin`, mêmes fiches, une par niveau, avant tout changement de couleur) : de quoi
//! les repeindre finement après la partie. Sans liste, ce fichier n'existe pas.
//!
//! Ces fichiers contiennent des images du jeu : ils ne quittent pas ce PC.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_formats::texture::{Dimension, Layout};

use super::{Name, place, relocated};

const ENTETE: &[u8; 8] = b"HNHTEX1\n";
/// Le plus grand côté, en points, du niveau gardé.
const COTE: u32 = 64;
/// Les fiches qui peuvent attendre le fil d'écriture, et ce qu'une partie peut écrire en tout.
const ATTENTE: usize = 512;
const EN_TOUT: u64 = 512 << 20;
const POUSSER: Duration = Duration::from_secs(5);

struct Fiche {
    path: u32,
    index: u32,
    format: u32,
    /// De la texture entière, en points.
    taille: [u32; 2],
    niveaux: u32,
    /// Celui qui suit, et sa taille en points.
    niveau: u32,
    petite: [u32; 2],
    ms: u32,
    octets: Vec<u8>,
}

impl Fiche {
    /// Dix mots de 32 bits, le dernier est le nombre d'octets, puis les octets, rangée par rangée, sans bourrage.
    fn ecrire(&self, vers: &mut impl Write) -> std::io::Result<u64> {
        let mots = [
            self.path,
            self.index,
            self.format,
            self.taille[0],
            self.taille[1],
            self.niveaux << 16 | self.niveau,
            self.petite[0],
            self.petite[1],
            self.ms,
            self.octets.len() as u32,
        ];
        for mot in mots {
            vers.write_all(&mot.to_le_bytes())?;
        }
        vers.write_all(&self.octets)?;
        Ok((mots.len() * 4 + self.octets.len()) as u64)
    }
}

struct Releve {
    /// Le nom de chaque texture gardée, et le niveau pour celles qui le sont en entier (0 sinon).
    vues: Mutex<HashSet<(u32, u32, u32)>>,
    vers: SyncSender<Fiche>,
    debut: Instant,
}

fn fichier() -> Option<PathBuf> {
    std::env::var_os("LARP_HNH_RELEVE_TEXTURES").filter(|f| !f.is_empty()).map(PathBuf::from)
}

fn releve() -> Option<&'static Releve> {
    static RELEVE: OnceLock<Option<Releve>> = OnceLock::new();
    RELEVE.get_or_init(|| ouvrir(&fichier()?, ATTENTE)).as_ref()
}

/// Le second fichier, ouvert seulement quand une texture nommée arrive. Moins de fiches attendent : elles sont grosses.
fn releve_entier() -> Option<&'static Releve> {
    static ENTIER: OnceLock<Option<Releve>> = OnceLock::new();
    ENTIER.get_or_init(|| ouvrir(&a_cote(&fichier()?), ATTENTE / 8)).as_ref()
}

/// `textures-entieres.bin` pour `textures.bin`.
fn a_cote(fichier: &Path) -> PathBuf {
    let mut nom = fichier.file_stem().unwrap_or_default().to_owned();
    nom.push("-entieres");
    if let Some(suite) = fichier.extension() {
        nom.push(".");
        nom.push(suite);
    }
    fichier.with_file_name(nom)
}

fn ouvrir(fichier: &Path, attente: usize) -> Option<Releve> {
    let ouvert = File::options().write(true).create_new(true).open(fichier).and_then(|mut f| {
        f.write_all(ENTETE)?;
        Ok(f)
    });
    let vers = match ouvert {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("relevé des textures (HNH) : {} ne s'ouvre pas ({e}) ; pas de relevé", fichier.display());
            return None;
        }
    };
    let (envoi, arrivee) = sync_channel(attente);
    std::thread::Builder::new()
        .name("hnh-releve-textures".into())
        .spawn(move || {
            crate::host::background_thread(true);
            if let Err(e) = noter(&arrivee, &mut BufWriter::new(vers)) {
                tracing::warn!("relevé des textures (HNH) : arrêté ({e})");
            }
        })
        .ok()?;
    tracing::info!("relevé des textures (HNH) : dans {}", fichier.display());
    Some(Releve { vues: Mutex::default(), vers: envoi, debut: Instant::now() })
}

/// Écrit ce qui arrive, et pousse au disque toutes les cinq secondes : un jeu qui se ferme mal ne perd presque rien.
fn noter(arrivee: &Receiver<Fiche>, vers: &mut impl Write) -> std::io::Result<()> {
    let (mut octets, mut textures, mut pousse) = (0u64, 0u64, Instant::now());
    let mut dites = 0;
    loop {
        let fini = match arrivee.recv_timeout(POUSSER) {
            Ok(fiche) => {
                octets += fiche.ecrire(vers)?;
                textures += 1;
                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        if fini || pousse.elapsed() >= POUSSER {
            vers.flush()?;
            pousse = Instant::now();
        }
        if textures >= dites + 1000 {
            dites = textures;
            tracing::info!("relevé des textures (HNH) : {textures} textures, {} Mio", octets >> 20);
        }
        if fini || octets >= EN_TOUT {
            return vers.flush();
        }
    }
}

/// Le plus grand niveau de `new` qui tient dans [`COTE`] points ; `layout` commence au niveau `shift` du jeu.
fn a_garder(layout: &Layout, shift: u32, new: (u32, u32)) -> Option<u32> {
    let d = &layout.desc;
    if d.dimension != Dimension::Tex2d || layout.thick || d.samples != 1 {
        return None;
    }
    (new.0.max(shift)..new.1.min(d.mips + shift)).find(|n| (d.width >> (n - shift)).max(d.height >> (n - shift)) <= COTE)
}

/// Les rangées de ce niveau, de la première tranche, lues dans un tampon qui tient l'image du jeu à partir d'`offset`.
fn deplier(layout: &Layout, shift: u32, niveau: u32, offset: u64, bytes: &[u8]) -> Option<Vec<u8>> {
    let len = bytes.len() as u64;
    let ici = niveau - shift;
    let (a, b) = place(layout, ici, 0);
    if a < offset || b > offset + len {
        return None;
    }
    let m = layout.mips.get(ici as usize)?;
    let rangee = m.width as usize * layout.desc.element_bytes as usize;
    let mut octets = vec![0u8; rangee * m.height as usize];
    let plan = octets.len();
    let entier = offset == 0 && len >= layout.size;
    let sorti = if entier {
        layout.detile(bytes, ici, 0, &mut octets, rangee, plan)
    } else {
        relocated(layout, 0, offset, len, &[(niveau, 0)], shift).detile(bytes, ici, 0, &mut octets, rangee, plan)
    };
    sorti.is_ok().then_some(octets)
}

/// Les niveaux `new` de cette texture viennent d'arriver : `bytes` tient l'image du jeu à partir d'`offset`, rangée comme
/// `layout`, dont le premier niveau est le niveau `shift` du jeu.
pub(super) fn vue(nom: Name, (layout, shift): (&Layout, u32), new: (u32, u32), offset: u64, bytes: &[u8], format: u32) {
    let Some(r) = releve() else { return };
    let Some(niveau) = a_garder(layout, shift, new) else { return };
    garder(r, nom, 0, (layout, shift), niveau, offset, bytes, format);
}

/// La même chose pour une texture que la liste du joueur nomme : chaque niveau plus grand que [`COTE`], dans le second fichier.
pub(super) fn entiere(nom: Name, (layout, shift): (&Layout, u32), new: (u32, u32), offset: u64, bytes: &[u8], format: u32) {
    let Some(r) = releve_entier() else { return };
    let d = &layout.desc;
    if d.dimension != Dimension::Tex2d || layout.thick || d.samples != 1 {
        return;
    }
    for niveau in (new.0.max(shift)..new.1.min(d.mips + shift)).take_while(|n| (d.width >> (n - shift)).max(d.height >> (n - shift)) > COTE) {
        garder(r, nom, niveau + 1, (layout, shift), niveau, offset, bytes, format);
    }
}

/// Garde ce niveau, une seule fois par `nom` et `quoi`.
#[allow(clippy::too_many_arguments)]
fn garder(r: &Releve, nom: Name, quoi: u32, (layout, shift): (&Layout, u32), niveau: u32, offset: u64, bytes: &[u8], format: u32) {
    let cle = (nom.path, nom.index, quoi);
    let mut vues = r.vues.lock().unwrap_or_else(|e| e.into_inner());
    if !vues.insert(cle) {
        return;
    }
    drop(vues);
    let d = &layout.desc;
    let partie = deplier(layout, shift, niveau, offset, bytes).is_some_and(|octets| {
        let fiche = Fiche {
            path: nom.path,
            index: nom.index,
            format,
            taille: [d.width << shift, d.height << shift],
            niveaux: d.mips + shift,
            niveau,
            petite: [(d.width >> (niveau - shift)).max(1), (d.height >> (niveau - shift)).max(1)],
            ms: r.debut.elapsed().as_millis().min(u128::from(u32::MAX)) as u32,
            octets,
        };
        r.vers.try_send(fiche).is_ok()
    });
    if !partie {
        r.vues.lock().unwrap_or_else(|e| e.into_inner()).remove(&cle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_formats::texture::{Desc, Swizzle};

    fn bc7(cote: u32, mips: u32) -> Layout {
        Layout::new(&Desc {
            dimension: Dimension::Tex2d,
            width: cote,
            height: cote / 2,
            depth: 1,
            mips,
            element_bytes: 16,
            block: 4,
            samples: 1,
            swizzle: Swizzle::SW_64KB_S,
        })
        .expect("une texture ordinaire")
    }

    /// Un niveau écrit comme le jeu le range, dans l'image entière.
    fn image(l: &Layout, niveau: u32) -> (Vec<u8>, Vec<u8>) {
        let m = &l.mips[niveau as usize];
        let rangee = m.width as usize * 16;
        let droit: Vec<u8> = (0..rangee * m.height as usize).map(|i| (i * 7 + i / 251) as u8).collect();
        let mut range = vec![0u8; l.size as usize];
        l.tile(&mut range, niveau, 0, &droit, rangee, droit.len()).expect("rangé");
        (range, droit)
    }

    /// Le petit niveau est le bon, et ses octets aussi : dans l'image entière, dans un morceau, et avec une image décalée.
    #[test]
    fn le_petit_niveau_se_retrouve_partout() {
        let l = bc7(1024, 11);
        assert_eq!(a_garder(&l, 0, (0, 11)), Some(4));
        assert_eq!(a_garder(&l, 0, (6, 11)), Some(6));
        assert_eq!(a_garder(&l, 0, (0, 4)), None, "rien d'assez petit n'est arrivé : la prochaine fois");
        let (range, droit) = image(&l, 4);
        assert_eq!(deplier(&l, 0, 4, 0, &range).as_deref(), Some(&droit[..]));
        let (a, b) = place(&l, 4, 0);
        assert_eq!(deplier(&l, 0, 4, a, &range[a as usize..b as usize]).as_deref(), Some(&droit[..]), "le morceau seul");
        assert_eq!(deplier(&l, 0, 4, a + 1, &range[a as usize + 1..b as usize]), None, "il manque un octet");
        // La même texture vue à partir de son niveau 2 : son niveau 4 y est le niveau 2.
        let petite = bc7(256, 9);
        assert_eq!(a_garder(&petite, 2, (2, 11)), Some(4));
        let (range, droit) = image(&petite, 2);
        assert_eq!(deplier(&petite, 2, 4, 0, &range).as_deref(), Some(&droit[..]));
    }

    /// Les grands niveaux d'une texture nommée sont gardés une fois chacun, d'où qu'ils arrivent ; les petits n'y sont pas.
    #[test]
    fn une_texture_nommee_est_gardee_en_entier() {
        assert_eq!(a_cote(Path::new("parties/a/textures.bin")), Path::new("parties/a/textures-entieres.bin"));
        assert_eq!(a_cote(Path::new("sans")), Path::new("sans-entieres"));
        let l = bc7(512, 10);
        let (envoi, arrivee) = sync_channel(16);
        let r = Releve { vues: Mutex::default(), vers: envoi, debut: Instant::now() };
        let nom = Name { path: 0xA1B2_C3D4, index: 7, first: 0 };
        let (range, droit) = image(&l, 0);
        let (a, b) = place(&l, 0, 0);
        for _ in 0..2 {
            garder(&r, nom, 1, (&l, 0), 0, a, &range[a as usize..b as usize], 98);
        }
        garder(&r, nom, 0, (&l, 0), 3, 0, &range, 98);
        // Un morceau où ce niveau n'est pas entier : la prochaine fois.
        garder(&r, nom, 2, (&l, 0), 1, a, &range[a as usize..b as usize], 98);
        assert_eq!(r.vues.lock().unwrap().len(), 2);
        drop(r);
        let fiches: Vec<Fiche> = arrivee.iter().collect();
        assert_eq!(fiches.iter().map(|f| (f.index, f.niveau, f.petite)).collect::<Vec<_>>(), [(7, 0, [512, 256]), (7, 3, [64, 32])]);
        assert!(fiches[0].octets == droit && fiches[0].taille == [512, 256] && fiches[0].niveaux == 10);
    }

    /// Une fiche se relit, et le fil d'écriture pousse tout avant de finir.
    #[test]
    fn une_fiche_se_relit() {
        let (envoi, arrivee) = sync_channel(4);
        let fiche = |index| Fiche {
            path: 0xA1B2_C3D4,
            index,
            format: 98,
            taille: [1024, 512],
            niveaux: 11,
            niveau: 4,
            petite: [64, 32],
            ms: 1234,
            octets: vec![index as u8; 16 * 8 * 16],
        };
        envoi.send(fiche(1)).unwrap();
        envoi.send(fiche(2)).unwrap();
        drop(envoi);
        let mut sortie = Vec::new();
        noter(&arrivee, &mut sortie).unwrap();
        let mots: Vec<u32> = sortie[..40].chunks(4).map(|m| u32::from_le_bytes(m.try_into().unwrap())).collect();
        assert_eq!(mots, [0xA1B2_C3D4, 1, 98, 1024, 512, 11 << 16 | 4, 64, 32, 1234, 2048]);
        assert_eq!(sortie.len(), 2 * (40 + 2048));
        assert_eq!((sortie[40], sortie[40 + 2048 + 4], sortie[2 * 40 + 2048]), (1, 2, 2));
    }
}
