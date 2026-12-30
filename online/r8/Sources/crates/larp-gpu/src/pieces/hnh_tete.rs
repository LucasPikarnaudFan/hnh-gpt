//! HNH, 29 déc. 2026 : une autre forme de tête (`LARP_HNH_TETE=<tete.txt>`, coupé par défaut : une case lue par morceau créé).
//!
//! Le moteur copie les octets d'un tampon de sommets vers la carte à sa création ([`super::go_up`]), et tout ce qui lit des
//! sommets lit cette copie-là : le dessin, la peau, les formes de visage, les rayons. C'est à ce moment que les sommets d'une
//! tête sont déplacés, dans la copie seulement : la mémoire du jeu n'est jamais écrite, et le relevé
//! (`crate::draw::hnh_releve_tete`) y lit toujours les vrais octets du jeu.
//!
//! Un maillage n'est touché que si le blake3 de ses octets est exactement celui d'une ligne de `tete.txt`. Chaque sommet va où
//! son déplacement le dit : celui du fichier de la ligne (`deplace=`, un par sommet), sinon celui de la grille en ce point.
//!
//! - **La boîte.** Les positions de 8 octets sont rangées dans la boîte de l'en-tête. Si un sommet en sort, la boîte grandit et
//!   toutes les positions y sont rangées de nouveau : tous les programmes du jeu prennent la boîte dans cet en-tête (LU).
//! - **Les normales.** Un visage avec ses formes refait les siennes à chaque image depuis ses positions (LU,
//!   `CS_ReconstructBlendshapeNormals`). Celles que le tampon contient servent aux autres maillages, et de loin : elles tournent
//!   avec leur tangente selon la pente de la grille.
//! - **Les formes de visage** sont des écarts en mètres, faits par la carte et ajoutés à la position au repos : elles s'ajoutent
//!   à la nouvelle. L'étirement de la peau compare la position du moment à celle-ci, dans ce même tampon (LU, `CS_AccumStretch`).
//! - **Le tri des petits blocs.** Un personnage dont la peau est calculée avant le dessin est trié par ses vrais sommets (LU,
//!   `CS_BatchCullPreSkinnedMeshlets`). Les autres le sont par une boule et un cône de normales par bloc : si la ligne nomme ses
//!   petits blocs (`blocs=`), la boule grandit du plus long déplacement et le cône s'en va.
//!
//! Une faute dans `tete.txt` ou dans un de ses fichiers, et rien n'est posé : une tête à moitié changée serait pire que celle
//! de Jason. Le format est dans le `FORMAT.md` de l'équipe.

use std::array::from_fn;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::ops::{Range, RangeInclusive};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use super::hnh_sommets::{Blocs, Boite, ENTETE, Entete, Format, NORMALES, POSITIONS, mot};

type V3 = [f32; 3];

/// Le plus long déplacement permis, en mètres (et de quoi arrondir).
const LOIN: f32 = 0.030_001;
/// Ce que `tete.txt` peut nommer, et ce que pèsent un tampon et tous les fichiers de déplacements.
const MAILLAGES: usize = 64;
const GRILLES: usize = 8;
const GROS: usize = 16 << 20;
const EN_TOUT: usize = 64 << 20;
/// Les nœuds d'un côté de la grille.
const NOEUDS: RangeInclusive<usize> = 2..=128;
const SIGNE: &[u8] = b"HNHGRI1\n";

fn point(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn croix(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn longueur(a: V3) -> f32 {
    point(a, a).sqrt()
}

fn unite(a: V3) -> Option<V3> {
    let l = longueur(a);
    (l.is_finite() && l > 1e-6).then(|| a.map(|x| x / l))
}

fn poser_mot(b: &mut [u8], at: usize, m: u32) {
    b[at..at + 4].copy_from_slice(&m.to_le_bytes());
}

/// Des déplacements : trois nombres chacun, vrais, et pas plus longs que [`LOIN`].
fn deplacements(b: &[u8]) -> Result<Vec<V3>, &'static str> {
    let lus: Vec<V3> = b.chunks_exact(12).map(|v| from_fn(|k| f32::from_bits(mot(v, 4 * k).unwrap_or(0)))).collect();
    if lus.iter().flatten().any(|x| !x.is_finite()) {
        return Err("une valeur n'est pas un nombre");
    }
    if lus.iter().any(|&d| longueur(d) > LOIN) {
        return Err("un déplacement dépasse 3 cm");
    }
    Ok(lus)
}

// ---- La grille.

/// Un déplacement par nœud d'une grille droite ; nul sur son bord et au-delà.
#[derive(Debug)]
struct Grille {
    n: [usize; 3],
    bas: V3,
    pas: V3,
    noeuds: Vec<V3>,
}

impl Grille {
    fn lire(b: &[u8]) -> Result<Self, &'static str> {
        let b = b.strip_prefix(SIGNE).ok_or("ce n'est pas une grille HNHGRI1")?;
        let nombre = |i: usize| mot(b, 4 * i).ok_or("elle s'arrête avant ses nœuds");
        let (mut n, mut bas, mut haut) = ([0; 3], [0.0f32; 3], [0.0f32; 3]);
        for k in 0..3 {
            n[k] = nombre(k)? as usize;
            bas[k] = f32::from_bits(nombre(3 + k)?);
            haut[k] = f32::from_bits(nombre(6 + k)?);
        }
        if !n.iter().all(|n| NOEUDS.contains(n)) {
            return Err("elle n'a pas de 2 à 128 nœuds par côté");
        }
        let pas: V3 = from_fn(|k| (haut[k] - bas[k]) / (n[k] - 1) as f32);
        if !bas.iter().chain(&pas).all(|x| x.is_finite()) || !pas.iter().all(|&p| p > 0.0) {
            return Err("son coin haut n'est pas au-dessus de son coin bas");
        }
        if b.len() != 36 + 12 * n[0] * n[1] * n[2] {
            return Err("sa taille n'est pas celle de ses nœuds");
        }
        let noeuds = deplacements(&b[36..])?;
        let au_bord = |i: usize| {
            let ou = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
            (0..3).any(|k| ou[k] == 0 || ou[k] == n[k] - 1)
        };
        if noeuds.iter().enumerate().any(|(i, d)| *d != [0.0; 3] && au_bord(i)) {
            return Err("un nœud de son bord bouge");
        }
        Ok(Self { n, bas, pas, noeuds })
    }

    /// Le déplacement en `p` : trilinéaire entre les nœuds, nul hors de la grille.
    fn en(&self, p: V3) -> V3 {
        let (mut case, mut part) = ([0usize; 3], [0.0f32; 3]);
        for k in 0..3 {
            let x = (p[k] - self.bas[k]) / self.pas[k];
            // Ce qui n'est pas un nombre est dehors aussi.
            if !(0.0..=(self.n[k] - 1) as f32).contains(&x) {
                return [0.0; 3];
            }
            case[k] = (x as usize).min(self.n[k] - 2);
            part[k] = x - case[k] as f32;
        }
        let mut d = [0.0f32; 3];
        for coin in 0..8usize {
            let plus: [usize; 3] = from_fn(|k| (coin >> k) & 1);
            let poids: f32 = (0..3).map(|k| if plus[k] == 1 { part[k] } else { 1.0 - part[k] }).product();
            let ici = self.noeuds[(0..3).rev().fold(0, |at, k| at * self.n[k] + case[k] + plus[k])];
            for k in 0..3 {
                d[k] += poids * ici[k];
            }
        }
        d
    }

    /// Ce que devient un petit pas autour de `p` (une ligne par axe d'arrivée), mesuré sur une case de part et d'autre pour ne
    /// pas sauter d'une case à la suivante. Rien si rien n'y bouge.
    fn pente(&self, p: V3) -> Option<[V3; 3]> {
        let mut j: [V3; 3] = from_fn(|i| from_fn(|k| if i == k { 1.0 } else { 0.0 }));
        let mut bouge = false;
        for k in 0..3 {
            let [avant, apres] = [-1.0f32, 1.0].map(|cote| {
                let mut q = p;
                q[k] += cote * self.pas[k];
                self.en(q)
            });
            for i in 0..3 {
                let pente = (apres[i] - avant[i]) / (2.0 * self.pas[k]);
                bouge |= pente != 0.0;
                j[i][k] += pente;
            }
        }
        bouge.then_some(j)
    }
}

// ---- Le mot de normale et de tangente.

/// Une direction sur `bits` bits par nombre, comme les programmes du jeu la déplient.
fn deplier(x: u32, y: u32, bits: u32) -> V3 {
    let sur = |v: u32| v as f32 * (2.0 / ((1u32 << bits) - 1) as f32) - 1.0;
    let (x, y) = (sur(x), sur(y));
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).clamp(0.0, 1.0);
    let vers = |v: f32| if v >= 0.0 { v - t } else { v + t };
    unite([vers(x), vers(y), z]).unwrap_or([0.0, 0.0, 1.0])
}

fn plier(v: V3, bits: u32) -> [u32; 2] {
    let l = v[0].abs() + v[1].abs() + v[2].abs();
    let (x, y) = (v[0] / l, v[1] / l);
    let signe = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = if v[2] >= 0.0 { (x, y) } else { ((1.0 - y.abs()) * signe(x), (1.0 - x.abs()) * signe(y)) };
    let plus = ((1u32 << bits) - 1) as f32;
    [x, y].map(|c| ((c + 1.0) * 0.5 * plus).round().clamp(0.0, plus) as u32)
}

/// Les deux axes autour de `n` d'où part l'angle de la tangente : LU dans `MS_VS_PedTransformPreSkinD`.
fn axes(n: V3) -> [V3; 2] {
    let s = if n[2] >= 0.0 { 1.0 } else { -1.0 };
    let k = 1.0 / (n[2] + s);
    [
        [s * n[0] * n[0] * k - 1.0, s * n[0] * n[1] * k, s * n[0]],
        [n[0] * n[1] * k, n[1] * n[1] * k - s, n[1]],
    ]
}

/// La normale et la tangente d'un mot : bit 31 mis, 10 et 10 bits puis un angle sur 10 ; sinon 8 et 8, puis 7 et 7. Le bit 30
/// dit de quel côté va le troisième axe.
fn lire_repere(m: u32) -> [V3; 2] {
    let bits = |de: u32, combien: u32| (m >> de) & ((1 << combien) - 1);
    if bits(31, 1) == 0 {
        return [deplier(bits(0, 8), bits(8, 8), 8), deplier(bits(16, 7), bits(23, 7), 7)];
    }
    let n = deplier(bits(0, 10), bits(10, 10), 10);
    let (sin, cos) = (bits(20, 10) as f32 * (TAU / 1023.0) - PI).sin_cos();
    let [a, b] = axes(n);
    [n, from_fn(|k| a[k] * cos - b[k] * sin)]
}

/// `m` avec une autre normale et une autre tangente : même format, même côté.
fn ecrire_repere(m: u32, n: V3, t: V3) -> u32 {
    let sorte = m & 0xc000_0000;
    if m >> 31 == 0 {
        let ([x, y], [u, v]) = (plier(n, 8), plier(t, 7));
        return sorte | x | (y << 8) | (u << 16) | (v << 23);
    }
    let [x, y] = plier(n, 10);
    let m = sorte | x | (y << 10);
    // L'angle part des axes de la normale telle qu'elle se relira.
    let [a, b] = axes(lire_repere(m)[0]);
    let angle = (-point(t, b)).atan2(point(t, a));
    m | ((((angle + PI) * (1023.0 / TAU)).round().clamp(0.0, 1023.0) as u32) << 20)
}

/// Le mot après la déformation `j` ([`Grille::pente`]) ; tel quel là où elle retournerait la surface.
fn tourner(m: u32, j: &[V3; 3]) -> u32 {
    let fois = |l: &[V3; 3], v: V3| -> V3 { from_fn(|i| point(l[i], v)) };
    // Une normale suit la transposée de l'inverse, à un facteur près.
    let c = [croix(j[1], j[2]), croix(j[2], j[0]), croix(j[0], j[1])];
    let volume = point(j[0], c[0]);
    if !volume.is_finite() || volume <= 0.05 {
        return m;
    }
    let [n, t] = lire_repere(m);
    let Some(n) = unite(fois(&c, n)) else { return m };
    let t = fois(j, t);
    let trop = point(n, t);
    let Some(t) = unite(from_fn(|k| t[k] - trop * n[k])) else { return m };
    ecrire_repere(m, n, t)
}

// ---- Un maillage.

/// Une ligne `maillage` de `tete.txt`, avec ce que ses fichiers contiennent.
#[derive(Debug)]
struct Maillage {
    nom: String,
    empreinte: [u8; 32],
    taille: usize,
    nombre: usize,
    pas: u32,
    place: u32,
    format: Format,
    grille: Option<Arc<Grille>>,
    /// Un déplacement par sommet : il passe avant la grille, qui ne donne plus que la pente des normales.
    deplace: Option<Vec<V3>>,
    /// L'empreinte et la taille du tampon de ses petits blocs.
    blocs: Option<([u8; 32], usize)>,
}

/// Ce que le journal dit d'un maillage posé.
#[derive(Debug, Default)]
struct Bilan {
    bouges: usize,
    /// Le plus long déplacement, en mètres.
    plus_loin: f32,
    boite_agrandie: bool,
    normales: usize,
}

impl Bilan {
    fn texte(&self, tous: usize) -> String {
        let Self { bouges, plus_loin, boite_agrandie, normales } = self;
        let boite = if *boite_agrandie { "agrandie" } else { "gardée" };
        let mm = plus_loin * 1000.0;
        format!("{bouges} sommets sur {tous} déplacés, de {mm:.1} mm au plus ; boîte {boite} ; {normales} normales tournées")
    }
}

impl Maillage {
    /// Les octets `b` du jeu, qui ont son empreinte, avec ses sommets déplacés.
    fn deplacer(&self, b: &[u8]) -> Result<(Vec<u8>, Bilan), &'static str> {
        const HORS: &str = "un sommet est hors du tampon";
        let e = Entete::lire(b, b.len())?;
        let (flux, tient) = (e.flux[POSITIONS], e.tient(b.len()));
        if (e.format, flux.pas, flux.place) != (self.format, self.pas, self.place) || self.nombre > tient {
            return Err("ses sommets ne sont pas rangés comme sa ligne le dit");
        }
        let (mut vers, mut bilan) = (b.to_vec(), Bilan::default());
        let mut neuves: Vec<(usize, V3)> = Vec::new();
        let normales = Some(e.flux[NORMALES]).filter(|n| {
            let place = n.place as usize;
            n.pas == 4 && place >= ENTETE && place + 4 * self.nombre <= b.len()
        });
        for i in 0..self.nombre {
            let avant = e.position(b, i).ok_or(HORS)?;
            if let (Some(grille), Some(n)) = (&self.grille, normales)
                && let Some(j) = grille.pente(avant)
            {
                let at = n.place as usize + 4 * i;
                let m = mot(b, at).ok_or(HORS)?;
                let tourne = tourner(m, &j);
                bilan.normales += usize::from(tourne != m);
                poser_mot(&mut vers, at, tourne);
            }
            let d = match (&self.deplace, &self.grille) {
                (Some(d), _) => d.get(i).copied().ok_or(HORS)?,
                (None, Some(grille)) => grille.en(avant),
                (None, None) => [0.0; 3],
            };
            let apres: V3 = from_fn(|k| avant[k] + d[k]);
            // Ce qui ne bouge pas garde ses octets, et ce qui n'est pas une position aussi.
            if d != [0.0; 3] && apres.iter().all(|x| x.is_finite()) {
                bilan.bouges += 1;
                bilan.plus_loin = bilan.plus_loin.max(longueur(d));
                neuves.push((i, apres));
            }
        }
        let at = |i: usize| flux.place as usize + flux.pas as usize * i;
        let ranger = |vers: &mut Vec<u8>, boite: &Boite, i: usize, p: V3| -> Option<()> {
            let mots = boite.ecrire(p)?;
            poser_mot(vers, at(i), mots[0]);
            poser_mot(vers, at(i) + 4, mots[1]);
            Some(())
        };
        if self.format == Format::Reels {
            for &(i, p) in &neuves {
                (0..3).for_each(|k| poser_mot(&mut vers, at(i) + 4 * k, p[k].to_bits()));
            }
        } else if neuves.iter().any(|&(i, p)| ranger(&mut vers, &e.boite, i, p).is_none()) {
            // Une boîte plus grande : ses crans ne sont plus les mêmes, toutes les positions y sont rangées de nouveau.
            let [mut bas, mut haut] = e.boite.coins();
            let mut places = (0..tient).map(|i| e.position(b, i)).collect::<Option<Vec<V3>>>().ok_or(HORS)?;
            for &(i, p) in &neuves {
                places[i] = p;
                for k in 0..3 {
                    (bas[k], haut[k]) = (bas[k].min(p[k]), haut[k].max(p[k]));
                }
            }
            let boite = Boite::autour([bas, haut], e.boite.court);
            for (i, &p) in places.iter().enumerate() {
                ranger(&mut vers, &boite, i, p).ok_or("sa nouvelle boîte ne le tient pas")?;
            }
            boite.poser(&mut vers);
            // Ce que les programmes du jeu liront est encore un tampon de sommets.
            Entete::lire(&vers, vers.len())?;
            bilan.boite_agrandie = true;
        }
        Ok((vers, bilan))
    }
}

// ---- Les petits blocs.

/// Un nombre de 16 bits, et le plus petit qui n'est pas au-dessous de `x`, positif.
fn demi(m: u32) -> f32 {
    let (e, f) = ((m >> 10) & 31, (m & 0x3ff) as f32);
    let sans_signe = match e {
        0 => f * 2.0f32.powi(-24),
        31 if f == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1024.0 + f) * 2.0f32.powi(e as i32 - 25),
    };
    if m & 0x8000 == 0 { sans_signe } else { -sans_signe }
}

fn vers_demi(x: f32) -> u32 {
    let (mut bas, mut haut) = (0, 0x7c00);
    while bas < haut {
        let milieu = (bas + haut) / 2;
        if demi(milieu) >= x { haut = milieu } else { bas = milieu + 1 }
    }
    bas
}

/// Les petits blocs d'un maillage dont un sommet bouge d'au plus `de` mètres. LU dans `CS_BatchCullMeshlets` : la moitié haute du
/// premier mot d'un bloc est le rayon de sa boule ; les 18 bits du haut du quatrième sont son cône de normales, zéro s'il n'en a pas.
fn elargir(b: &[u8], de: f32) -> Result<Vec<u8>, &'static str> {
    let nb = Blocs::lire(b)?.blocs;
    let mut vers = b.to_vec();
    if de > 0.0 {
        for at in (0..nb).map(|i| 12 + 16 * i) {
            let (Some(m), Some(cone)) = (mot(b, at), mot(b, at + 12)) else { return Err("ses tables sortent du tampon") };
            let rayon = demi(m >> 16);
            if rayon.is_finite() {
                poser_mot(&mut vers, at, (m & 0xffff) | (vers_demi(rayon.max(0.0) + de) << 16));
            }
            poser_mot(&mut vers, at + 12, cone & 0x3fff);
        }
    }
    Ok(vers)
}

// ---- tete.txt.

/// Ce qu'un tampon est, par l'empreinte de ses octets : les sommets du maillage de ce rang, ou ses petits blocs, que d'autres
/// maillages peuvent avoir aussi, avec le plus long déplacement d'eux tous, en mètres.
#[derive(Clone, Copy, Debug)]
enum Quoi {
    Sommets(usize),
    Blocs(usize, f32),
}

#[derive(Debug, Default)]
struct Tete {
    maillages: Vec<Maillage>,
    quoi: HashMap<[u8; 32], Quoi>,
    /// Les tailles de tous ces tampons, et le nom d'un maillage pour chacune : les autres morceaux ne sont même pas lus.
    tailles: HashMap<usize, String>,
    /// Ce que le journal a déjà dit : le jeu crée souvent les mêmes maillages, une ligne suffit.
    dits: Mutex<HashSet<String>>,
}

/// Le fichier de ce nom à côté de `tete.txt`, et nulle part ailleurs.
fn a_cote(dossier: &Path, nom: &str) -> Result<PathBuf, String> {
    let mut morceaux = Path::new(nom).components();
    match (morceaux.next(), morceaux.next()) {
        (Some(Component::Normal(seul)), None) if seul == nom => Ok(dossier.join(seul)),
        _ => Err(format!("« {nom} » n'est pas un nom de fichier seul")),
    }
}

/// Les octets d'un fichier s'il en a au plus `au_plus`.
fn octets(chemin: &Path, au_plus: usize) -> Result<Vec<u8>, String> {
    let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
    let illisible = |e: std::io::Error| format!("{nom} ne se lit pas ({e})");
    if std::fs::metadata(chemin).map_err(illisible)?.len() > au_plus as u64 {
        return Err(format!("{nom} est trop gros"));
    }
    std::fs::read(chemin).map_err(illisible)
}

fn empreinte(texte: &str) -> Option<[u8; 32]> {
    if texte.len() != 64 || !texte.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut lue = [0; 32];
    for (vers, deux) in lue.iter_mut().zip(texte.as_bytes().chunks_exact(2)) {
        *vers = u8::from_str_radix(std::str::from_utf8(deux).ok()?, 16).ok()?;
    }
    Some(lue)
}

/// Les grilles déjà lues, par leur nom : plusieurs maillages peuvent avoir la même.
type Grilles = HashMap<String, Arc<Grille>>;

fn grille(dossier: &Path, nom: &str, lues: &mut Grilles) -> Result<Arc<Grille>, String> {
    if let Some(deja) = lues.get(nom) {
        return Ok(Arc::clone(deja));
    }
    if lues.len() == GRILLES {
        return Err(format!("plus de {GRILLES} grilles"));
    }
    let au_plus = SIGNE.len() + 36 + 12 * NOEUDS.end().pow(3);
    let b = octets(&a_cote(dossier, nom)?, au_plus)?;
    let lue = Arc::new(Grille::lire(&b).map_err(|e| format!("{nom} : {e}"))?);
    lues.insert(nom.to_owned(), Arc::clone(&lue));
    Ok(lue)
}

const MOTS: [&str; 11] =
    ["empreinte", "taille", "nombre", "pas", "place", "format", "nom", "grille", "deplace", "blocs", "taille_blocs"];

/// Les mots `cle=valeur` d'une ligne `maillage`, chacun une fois.
fn mots(ligne: &str) -> Result<HashMap<&str, &str>, String> {
    let mut lus = HashMap::new();
    for m in ligne.split_whitespace() {
        let (cle, valeur) = m.split_once('=').ok_or_else(|| format!("« {m} » n'est pas un mot=valeur"))?;
        if !MOTS.contains(&cle) {
            return Err(format!("« {cle} » n'est pas un mot connu"));
        }
        if lus.insert(cle, valeur).is_some() {
            return Err(format!("« {cle} » est écrit deux fois"));
        }
    }
    Ok(lus)
}

impl Maillage {
    /// Une ligne `maillage`, sans la grille commune ; `reste` est ce que ses déplacements peuvent encore peser.
    fn lire(ligne: &str, dossier: &Path, lues: &mut Grilles, reste: &mut usize) -> Result<Self, String> {
        let dits = mots(ligne)?;
        let valeur = |cle: &str| dits.get(cle).copied().ok_or_else(|| format!("il manque {cle}="));
        let nombre = |cle: &str| valeur(cle)?.parse::<usize>().map_err(|_| format!("{cle}= n'est pas un nombre"));
        let signe = |cle: &str| empreinte(valeur(cle)?).ok_or_else(|| format!("{cle}= n'est pas une empreinte de 64 chiffres"));
        let nom = valeur("nom")?;
        if nom.is_empty() || nom.chars().count() > 40 {
            return Err("nom= doit avoir de 1 à 40 signes".to_owned());
        }
        let format = match valeur("format")? {
            f if f == Format::Boite.mot() => Format::Boite,
            f if f == Format::Reels.mot() => Format::Reels,
            f => return Err(format!("format={f} n'est pas connu")),
        };
        let (taille, combien, pas, place) = (nombre("taille")?, nombre("nombre")?, nombre("pas")?, nombre("place")?);
        let bon_pas = if format == Format::Boite { 8 } else { 12 };
        if pas != bon_pas {
            return Err(format!("pas={pas} ne va pas avec format={}", format.mot()));
        }
        let fin = combien.checked_mul(pas).and_then(|n| n.checked_add(place));
        if !(ENTETE..=GROS).contains(&taille) || place < ENTETE || combien == 0 || fin.is_none_or(|fin| fin > taille) {
            return Err("ses sommets ne tiennent pas dans son tampon".to_owned());
        }
        let blocs = if dits.contains_key("blocs") || dits.contains_key("taille_blocs") {
            let (empreinte, taille) = (signe("blocs")?, nombre("taille_blocs")?);
            if taille > GROS {
                return Err("ses petits blocs sont trop gros".to_owned());
            }
            Some((empreinte, taille))
        } else {
            None
        };
        let empreinte = signe("empreinte")?;
        let sa_grille = match dits.get("grille") {
            Some(fichier) => Some(grille(dossier, fichier, lues)?),
            None => None,
        };
        let deplace = match dits.get("deplace") {
            Some(fichier) => {
                let b = octets(&a_cote(dossier, fichier)?, *reste)?;
                if b.len() != 12 * combien {
                    return Err(format!("{fichier} n'a pas trois nombres par sommet"));
                }
                *reste -= b.len();
                Some(deplacements(&b).map_err(|e| format!("{fichier} : {e}"))?)
            }
            None => None,
        };
        Ok(Self {
            nom: nom.to_owned(),
            empreinte,
            taille,
            nombre: combien,
            pas: pas as u32,
            place: place as u32,
            format,
            grille: sa_grille,
            deplace,
            blocs,
        })
    }
}

impl Tete {
    /// Tout ce que dit `tete.txt`, ou la première faute.
    fn lire(chemin: &Path) -> Result<Self, String> {
        let texte = String::from_utf8(octets(chemin, 1 << 20)?).map_err(|_| "il n'est pas en UTF-8".to_owned())?;
        let dossier = chemin.parent().unwrap_or(Path::new(""));
        let (mut commune, mut lues, mut reste) = (None, Grilles::new(), EN_TOUT);
        let mut tete = Self::default();
        for (i, ligne) in texte.trim_start_matches('\u{feff}').lines().enumerate() {
            let ligne = ligne.trim();
            if ligne.is_empty() || ligne.starts_with('#') {
                continue;
            }
            let faute = |e: String| format!("ligne {} : {e}", i + 1);
            if let Some(nom) = ligne.strip_prefix("grille=") {
                if commune.is_some() {
                    return Err(faute("une seconde grille commune".to_owned()));
                }
                commune = Some(grille(dossier, nom, &mut lues).map_err(faute)?);
            } else if let Some(mots) = ligne.strip_prefix("maillage ") {
                if tete.maillages.len() == MAILLAGES {
                    return Err(faute(format!("plus de {MAILLAGES} maillages")));
                }
                tete.maillages.push(Maillage::lire(mots, dossier, &mut lues, &mut reste).map_err(faute)?);
            } else {
                return Err(faute("ni grille= ni maillage".to_owned()));
            }
        }
        if tete.maillages.is_empty() {
            return Err("aucun maillage".to_owned());
        }
        for (i, m) in tete.maillages.iter_mut().enumerate() {
            m.grille = m.grille.take().or_else(|| commune.clone());
            let siens = match (&m.deplace, &m.grille) {
                (Some(d), _) => d,
                (None, Some(g)) => &g.noeuds,
                (None, None) => return Err(format!("« {} » n'a ni grille ni déplacements", m.nom)),
            };
            let au_plus = siens.iter().map(|&d| longueur(d)).fold(0.0, f32::max);
            let un_autre = || Err(format!("« {} » a l'empreinte d'un autre", m.nom));
            tete.tailles.entry(m.taille).or_insert_with(|| m.nom.clone());
            if tete.quoi.insert(m.empreinte, Quoi::Sommets(i)).is_some() {
                return un_autre();
            }
            if let Some((empreinte, taille)) = m.blocs {
                tete.tailles.entry(taille).or_insert_with(|| m.nom.clone());
                let de = match tete.quoi.get(&empreinte) {
                    None => au_plus,
                    // Les deux yeux, par exemple : leurs boules tiennent le plus long des deux déplacements.
                    Some(&Quoi::Blocs(_, de)) => au_plus.max(de),
                    Some(Quoi::Sommets(_)) => return un_autre(),
                };
                tete.quoi.insert(empreinte, Quoi::Blocs(i, de));
            }
        }
        Ok(tete)
    }

    /// Une ligne au journal, si elle n'y est pas déjà.
    fn dire(&self, texte: String, refus: bool) {
        if !self.dits.lock().unwrap_or_else(|e| e.into_inner()).insert(texte.clone()) {
            return;
        }
        if refus {
            tracing::warn!("tête (HNH) : {texte}");
        } else {
            tracing::info!("tête (HNH) : {texte}");
        }
    }

    /// Les octets d'un tampon de `taille` octets que `lire` donne, s'il est un de ceux de `tete.txt`.
    fn reconnaitre(&self, taille: usize, lire: impl FnOnce(&mut [u8]) -> bool) -> Option<(Quoi, &Maillage, Vec<u8>)> {
        let nom = self.tailles.get(&taille)?;
        let mut b = vec![0; taille];
        if !lire(&mut b) {
            self.dire(format!("un tampon de la taille de « {nom} » ne se lit pas, laissé tel quel"), true);
            return None;
        }
        let Some(&quoi) = self.quoi.get(blake3::hash(&b).as_bytes()) else {
            self.dire(format!("un tampon a la taille de « {nom} » ({taille} octets) mais pas son empreinte, laissé tel quel"), false);
            return None;
        };
        let (Quoi::Sommets(i) | Quoi::Blocs(i, _)) = quoi;
        Some((quoi, &self.maillages[i], b))
    }

    /// Ce qui va vers la carte à la place des octets du jeu ; rien : ceux du jeu.
    fn poser(&self, taille: usize, lire: impl FnOnce(&mut [u8]) -> bool) -> Option<Vec<u8>> {
        let (quoi, m, b) = self.reconnaitre(taille, lire)?;
        let pose = match quoi {
            Quoi::Sommets(_) => m.deplacer(&b).map(|(vers, bilan)| {
                let dit = bilan.texte(m.nombre);
                (vers, dit)
            }),
            Quoi::Blocs(_, de) => {
                elargir(&b, de).map(|vers| (vers, format!("ses petits blocs, plus larges de {:.1} mm", de * 1000.0)))
            }
        };
        match pose {
            Ok((vers, dit)) => {
                self.dire(format!("« {} » reconnu : {dit}", m.nom), false);
                Some(vers)
            }
            Err(raison) => {
                self.dire(format!("« {} » reconnu mais laissé tel quel : {raison}", m.nom), true);
                None
            }
        }
    }

    /// Dit qu'un de ses maillages n'a pas de morceau : la carte lira les octets du jeu.
    fn manque(&self, taille: usize, lire: impl FnOnce(&mut [u8]) -> bool, raison: &str) {
        if let Some((_, m, _)) = self.reconnaitre(taille, lire) {
            self.dire(format!("« {} » reconnu mais laissé tel quel : {raison}", m.nom), true);
        }
    }

    fn a_refaire(&self, ecrits: Range<usize>, morceau: Range<usize>) -> Range<usize> {
        if self.tailles.contains_key(&morceau.len()) { morceau } else { ecrits }
    }
}

fn tete() -> Option<&'static Tete> {
    static TETE: OnceLock<Option<Tete>> = OnceLock::new();
    TETE.get_or_init(|| {
        let chemin = PathBuf::from(std::env::var_os("LARP_HNH_TETE").filter(|c| !c.is_empty())?);
        match Tete::lire(&chemin) {
            Ok(tete) => {
                tracing::info!("tête (HNH) : {} maillages à changer, dits par {}", tete.maillages.len(), chemin.display());
                Some(tete)
            }
            Err(raison) => {
                tracing::warn!("tête (HNH) : {} : {raison} ; rien n'est changé", chemin.display());
                None
            }
        }
    })
    .as_ref()
}

/// Remplit `vers`, la mémoire d'envoi d'un morceau dont les octets du jeu sont à `jeu`, si c'est un maillage de la tête. Faux :
/// `vers` n'a pas été touché, et le chemin d'avant fait son travail.
pub(super) fn poser(jeu: usize, vers: &mut [u8]) -> bool {
    let Some(tete) = tete() else { return false };
    let Some(b) = tete.poser(vers.len(), |b| crate::host::read_title(jeu as *const u8, b)) else { return false };
    vers.copy_from_slice(&b);
    true
}

/// Le tampon de `taille` octets à `jeu` n'a pas eu de morceau, pour cette `raison` : dit si c'était un maillage de la tête.
pub(super) fn manque(jeu: usize, taille: usize, raison: &str) {
    if let Some(tete) = tete() {
        tete.manque(taille, |b| crate::host::read_title(jeu as *const u8, b), raison);
    }
}

/// Ce qui repart vers la carte quand le jeu réécrit les octets `ecrits` d'un `morceau` : tout le morceau s'il peut être un
/// maillage de la tête, sinon des sommets du jeu se mêleraient aux nôtres.
pub(super) fn a_refaire(ecrits: Range<usize>, morceau: Range<usize>) -> Range<usize> {
    match tete() {
        Some(tete) => tete.a_refaire(ecrits, morceau),
        None => ecrits,
    }
}

#[cfg(test)]
mod tests;
