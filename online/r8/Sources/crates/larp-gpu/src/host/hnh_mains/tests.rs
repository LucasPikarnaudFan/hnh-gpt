//! Une carte imitée : des textures à niveaux, leur état, et des listes exécutées dans l'ordre où elles partent.
//! Elle refuse ce que D3D12 refuse : un passage depuis un état où la texture n'est pas, une copie d'une texture
//! qui n'est pas prête à être lue, ou vers une qui ne l'est pas à être écrite.
use super::*;

const NIVEAUX: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Etat {
    Lue,
    Source,
    Dest,
    /// Un repos différent (`Hosted::for_loaded`).
    LueEtSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tex {
    niveaux: [u64; NIVEAUX],
    etat: Etat,
    prete: bool,
    repos: Etat,
}

#[derive(Clone, Debug)]
enum Quoi {
    /// (texture, [(niveau, valeur)])
    Pose(usize, Vec<(usize, u64)>),
    /// (de, vers, [(niveau de, niveau vers)])
    Copie(usize, usize, Vec<(usize, usize)>),
    Montre(usize),
}

enum Ordre {
    Passe(usize, Etat, Etat),
    Fait(usize),
}

fn textures(q: &Quoi) -> Vec<usize> {
    match q {
        Quoi::Pose(t, _) | Quoi::Montre(t) => vec![*t],
        Quoi::Copie(a, b, _) => vec![*b, *a],
    }
}

/// Ce qu'une panne voulue casse.
#[derive(Clone, Copy, PartialEq)]
enum Panne {
    Aucune,
    /// Un morceau croit être le premier à voir ses textures.
    SansRevues,
    /// Les listes partent dans un autre ordre.
    Melees,
    /// Un morceau ne rend pas ses textures au repos.
    SansRepos,
}

/// Les listes d'une suite d'opérations coupée en `fins`, écrites comme [`Morceau::ecrire`].
fn listes(ops: &[Quoi], fins: &[usize], carte: &[Tex], panne: Panne) -> Vec<Vec<Ordre>> {
    let debuts: Vec<usize> = std::iter::once(0).chain(fins[..fins.len() - 1].iter().copied()).collect();
    let cles = debuts.iter().zip(fins).enumerate().flat_map(|(rang, (&de, &a))| {
        ops[de..a].iter().flat_map(move |q| textures(q).into_iter().map(move |t| (rang, t)))
    });
    let revues = if panne == Panne::SansRevues { FastMap::default() } else { revues(cles) };
    let mut sorties: Vec<Vec<Ordre>> = debuts
        .iter()
        .zip(fins)
        .enumerate()
        .map(|(rang, (&de, &a))| {
            let mut vues: Vec<usize> = Vec::new();
            let mut etats = Vec::new();
            let mut trouver = |t: usize| {
                vues.iter().position(|&v| v == t).unwrap_or_else(|| {
                    vues.push(t);
                    let sinon = if carte[t].prete { carte[t].repos } else { Etat::Dest };
                    etats.push(au_depart(&revues, rang, t, sinon, carte[t].repos));
                    vues.len() - 1
                })
            };
            let mut resolus = Vec::new();
            for (op_idx, q) in ops[de..a].iter().enumerate() {
                match q {
                    Quoi::Pose(t, _) => resolus.push(ResolvedOp::Upload { op_idx, into: trouver(*t) }),
                    Quoi::Copie(x, y, _) => {
                        let from = trouver(*x);
                        resolus.push(ResolvedOp::Copy { op_idx, from, into: trouver(*y) });
                    }
                    Quoi::Montre(t) => {
                        trouver(*t);
                    }
                }
            }
            let sortie = std::cell::RefCell::new(Vec::new());
            let depart = etats.clone();
            ecrire(
                &resolus,
                &mut etats,
                |i| if panne == Panne::SansRepos { depart[i] } else { carte[vues[i]].repos },
                [Etat::Source, Etat::Dest],
                |p| sortie.borrow_mut().extend(p.iter().map(|&(i, avant, apres)| Ordre::Passe(vues[i], avant, apres))),
                |op| {
                    let (ResolvedOp::Upload { op_idx, .. } | ResolvedOp::Copy { op_idx, .. } | ResolvedOp::GpuUpload { op_idx, .. }) = op;
                    sortie.borrow_mut().push(Ordre::Fait(de + op_idx));
                },
            );
            sortie.into_inner()
        })
        .collect();
    if panne == Panne::Melees && sorties.len() > 1 {
        sorties.swap(0, 1);
    }
    sorties
}

/// La carte exécute les listes : ce qu'elle a à la fin, ou ce que D3D12 aurait refusé.
fn executer(ops: &[Quoi], listes: &[Vec<Ordre>], mut carte: Vec<Tex>) -> Result<Vec<Tex>, String> {
    for ordre in listes.iter().flatten() {
        match *ordre {
            Ordre::Passe(t, avant, apres) => {
                if carte[t].etat != avant {
                    return Err(format!("la texture {t} est {:?}, pas {avant:?}", carte[t].etat));
                }
                carte[t].etat = apres;
            }
            Ordre::Fait(i) => match &ops[i] {
                Quoi::Pose(t, niveaux) => {
                    if carte[*t].etat != Etat::Dest {
                        return Err(format!("pose dans la texture {t} : {:?}", carte[*t].etat));
                    }
                    niveaux.iter().for_each(|&(n, v)| carte[*t].niveaux[n] = v);
                }
                Quoi::Copie(x, y, niveaux) => {
                    if carte[*x].etat != Etat::Source || carte[*y].etat != Etat::Dest {
                        return Err(format!("copie de {x} ({:?}) vers {y} ({:?})", carte[*x].etat, carte[*y].etat));
                    }
                    for &(a, b) in niveaux {
                        carte[*y].niveaux[b] = carte[*x].niveaux[a];
                    }
                }
                Quoi::Montre(_) => unreachable!(),
            },
        }
    }
    Ok(carte)
}

struct Hasard(u64);
impl Hasard {
    fn n(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

/// Une suite comme celles du jeu : des changements de niveau (une copie de ce qu'on garde, des poses, puis
/// montrée), des premières textures, et des reprises de la même poignée dans la même image.
fn suite(h: &mut Hasard, textures: usize, n: usize) -> (Vec<Tex>, Vec<Quoi>) {
    let carte = (0..textures)
        .map(|t| {
            let repos = if h.n(5) == 0 { Etat::LueEtSource } else { Etat::Lue };
            let prete = h.n(3) != 0;
            Tex {
                niveaux: std::array::from_fn(|i| (t * 100 + i) as u64),
                etat: if prete { repos } else { Etat::Dest },
                prete,
                repos,
            }
        })
        .collect();
    let mut ops = Vec::new();
    let mut valeur = 1_000_000;
    while ops.len() < n {
        let vers = h.n(textures);
        // Une copie d'une texture sur elle-même n'arrive jamais : une nouvelle prend la place de l'ancienne.
        let de = (vers + 1 + h.n(textures - 1)) % textures;
        if h.n(3) == 0 {
            ops.push(Quoi::Copie(de, vers, (0..1 + h.n(NIVEAUX)).map(|_| (h.n(NIVEAUX), h.n(NIVEAUX))).collect()));
        }
        for _ in 0..h.n(3) {
            valeur += 1;
            ops.push(Quoi::Pose(vers, (0..1 + h.n(3)).map(|k| (h.n(NIVEAUX), valeur * 10 + k as u64)).collect()));
        }
        if h.n(4) != 0 {
            ops.push(Quoi::Montre(vers));
        }
    }
    (carte, ops)
}

fn coupes(h: &mut Hasard, n: usize, morceaux: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (1..morceaux).map(|_| 1 + h.n(n - 1)).collect();
    v.push(n);
    v.sort_unstable();
    v.dedup();
    v
}

/// Une seule liste ou plusieurs : les mêmes textures à la fin, dans le même état, sans rien de refusé. Et l'essai voit
/// chacune des trois façons de se tromper.
#[test]
fn a_plusieurs_la_carte_finit_pareil() {
    let mut h = Hasard(29);
    let mut vues = [0usize; 3];
    let mut coupees = 0;
    for tour in 0..4_000 {
        let textures = [2, 5, 40, 400][tour % 4];
        let n = 4 + h.n(300);
        let (carte, ops) = suite(&mut h, textures, n);
        let seule = executer(&ops, &listes(&ops, &[ops.len()], &carte, Panne::Aucune), carte.clone()).expect("le chemin d'avant");
        assert!(seule.iter().zip(&carte).all(|(a, b)| a.etat == a.repos || a == b), "tout au repos, sauf ce que rien n'a touché");
        let morceaux = 2 + h.n(7);
        let fins = coupes(&mut h, ops.len(), morceaux);
        coupees += usize::from(fins.len() > 1);
        assert_eq!(executer(&ops, &listes(&ops, &fins, &carte, Panne::Aucune), carte.clone()).as_ref(), Ok(&seule), "tour {tour}");
        for (vue, panne) in vues.iter_mut().zip([Panne::SansRevues, Panne::Melees, Panne::SansRepos]) {
            *vue += usize::from(executer(&ops, &listes(&ops, &fins, &carte, panne), carte.clone()).as_ref() != Ok(&seule));
        }
    }
    println!("{coupees} suites coupées ; pannes vues : {vues:?}");
    assert!(coupees > 3_900 && vues.iter().all(|&v| v > 1_000), "l'essai doit voir ce qu'on casse : {vues:?}");
}

/// Les morceaux couvrent tout, dans l'ordre, d'un poids voisin ; une petite suite n'est pas coupée.
#[test]
fn les_morceaux_couvrent_tout() {
    assert!(couper([1; 100].into_iter(), 384, 8).is_empty());
    assert!(couper([767].into_iter(), 384, 8).is_empty(), "une seule opération ne se coupe pas");
    assert!(couper(std::iter::empty::<usize>().collect::<Vec<_>>().into_iter(), 384, 8).is_empty());
    let mut h = Hasard(7);
    for _ in 0..2_000 {
        let poids: Vec<usize> = (0..1 + h.n(3_000)).map(|_| 1 + h.n(14)).collect();
        let total: usize = poids.iter().sum();
        let fins = couper(poids.iter().copied(), 384, 8);
        if fins.is_empty() {
            assert!(total < 768 || poids.len() < 2);
            continue;
        }
        assert_eq!(fins.last(), Some(&poids.len()));
        assert!(fins.windows(2).all(|w| w[0] < w[1]) && fins[0] > 0 && fins.len() <= 8);
        let mut debut = 0;
        for &fin in &fins {
            let part: usize = poids[debut..fin].iter().sum();
            assert!(part <= total.div_ceil(fins.len()) + 14 && part + 14 >= total / fins.len(), "{part} sur {total} en {}", fins.len());
            debut = fin;
        }
    }
}

/// Une texture n'est « revue » que si deux morceaux l'ont, et le premier est le bon.
#[test]
fn revue_seulement_dans_un_autre_morceau() {
    let r = revues([(0, 10), (0, 10), (0, 11), (1, 11), (1, 12), (2, 11), (2, 13), (2, 13)].into_iter());
    assert_eq!(r.len(), 1);
    assert_eq!([0, 1, 2].map(|m| au_depart(&r, m, 11, 'n', 'r')), ['n', 'r', 'r']);
    assert_eq!([0, 1, 2].map(|m| au_depart(&r, m, 13, 'n', 'r')), ['n', 'n', 'n']);
}

#[test]
fn le_reglage_et_la_ligne() {
    use super::{Reglage, dire, lire};
    assert!([None, Some("0"), Some(""), Some("oui")].into_iter().all(|v| lire(v) == Reglage::Coupe), "tout le reste est coupé");
    assert!([Some("1"), Some(" on "), Some("true")].into_iter().all(|v| lire(v) == Reglage::Allume));
    assert!(lire(Some("alterne")) == Reglage::Alterne);
    assert_eq!(dire("à plusieurs", [0; 9]), None);
    assert_eq!(
        dire("à plusieurs", [900, 1_400, 100, 2, 4_000, 1_000, 2, 3_000, 700]).as_deref(),
        Some("à plusieurs 2 rafales, 900 opérations, 1400 copies, 100 places, 4.00 ms dont 1.00 pour les places, 4.00 us chacune, la pire 3.00 ms pour 700")
    );
}
