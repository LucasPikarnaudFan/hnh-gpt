//! HNH, 29 déc. 2026 : une rafale de textures écrite à plusieurs (`LARP_HNH_TEXTURES_MAINS=1`, coupé
//! par défaut ; `alterne` : une rafale sur deux, et le journal dit ce que chaque chemin a pris).
//!
//! Quand le décor se charge, le jeu fait arriver 1 000 à 2 000 textures dans une même image.
//! [`Host::mips_send`] les pose alors une à une, dans une seule liste, sur notre fil d'envoi, et le jeu
//! attend ce fil : 20 à 45 ms dans les pires images de la partie du 29 décembre (02h09), contre 1,5
//! d'habitude. C'est du processeur, pas une attente, et cela suit le NOMBRE des textures, pas leurs octets.
//!
//! Ici, la même suite d'opérations est coupée en morceaux qui se suivent. Chacun est écrit dans sa propre
//! liste, par les fils gardés de [`crate::shadow::wide_for_each`] et par le fil d'envoi ; les listes
//! partent ensuite dans l'ordre des morceaux, à la place exacte où partait la liste unique. La carte fait
//! donc les mêmes copies, dans le même ordre, avant les mêmes listes du jeu : rien n'est retardé ni
//! laissé pour l'image suivante (une première texture ne peut pas attendre : elle serait montrée vide).
//!
//! Chaque morceau rend ses textures au repos. Quand une texture revient dans un morceau plus loin, elle y
//! commence donc au repos ([`revues`]) ; sinon, dans l'état où l'envoi l'a trouvée, comme avant.
//!
//! Ce qui se dit au registre et ce qui est rendu se fait après, sur le fil d'envoi, comme avant et dans le
//! même ordre. Une petite suite, ou une conversion par la carte (`LARP_GPU_DETILE`), garde le chemin d'avant.
//!
//! Les places du tas de vues qui montrent ces textures, et celles que le jeu vient d'écrire pour elles, sont
//! refaites à plusieurs aussi ([`refaire`]) : dans une image ordinaire, c'est déjà la moitié de cette étape.
//! Chacune l'est sous son verrou, à partir de ce que le jeu y a écrit, comme quand un de ses fils l'écrit ou
//! qu'un de nos traducteurs la lit ; aucune ne dépend d'une autre.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::c29_dispatch::ResolvedOp;
use super::*;
use crate::mips::Op;
use crate::texevents::Hosted;

/// Le poids d'un morceau (des copies et des opérations, 0,1 à 0,3 ms en jeu), et le plus de morceaux :
/// une liste de plus coûte quelques microsecondes au fil d'envoi et à la carte.
const POIDS: usize = 384;
const MORCEAUX: usize = 8;
/// Les places qu'une main refait d'affilée.
const PLACES: usize = 48;

/// Le réglage : jamais, toujours, ou une rafale sur deux ([`Etape`]).
#[derive(Clone, Copy, PartialEq)]
enum Reglage {
    Coupe,
    Allume,
    Alterne,
}

fn lire(v: Option<&str>) -> Reglage {
    match v.map(str::trim) {
        Some("1" | "on" | "true") => Reglage::Allume,
        Some("alterne") => Reglage::Alterne,
        _ => Reglage::Coupe,
    }
}

/// Les rafales passées : `alterne` prend le chemin neuf pour les impaires.
static TOUR: AtomicU64 = AtomicU64::new(0);

/// Le chemin neuf, pour l'étape en cours. Le fil d'envoi seul le demande, et ne change de tour qu'à la fin d'une étape.
fn allume() -> bool {
    #[cfg(test)]
    if let Some(oui) = *ESSAI.lock().unwrap_or_else(|e| e.into_inner()) {
        return oui;
    }
    static REGLAGE: OnceLock<Reglage> = OnceLock::new();
    let reglage = *REGLAGE.get_or_init(|| {
        let r = lire(std::env::var("LARP_HNH_TEXTURES_MAINS").ok().as_deref());
        if r != Reglage::Coupe {
            let comment = if r == Reglage::Alterne { ", une sur deux" } else { "" };
            tracing::info!("rafales de textures écrites à plusieurs{comment} (HNH, LARP_HNH_TEXTURES_MAINS)");
        }
        r
    });
    reglage == Reglage::Allume || reglage == Reglage::Alterne && TOUR.load(Relaxed) % 2 == 1
}

/// Les essais changent de chemin d'un tour à l'autre.
#[cfg(test)]
pub(crate) static ESSAI: Mutex<Option<bool>> = Mutex::new(None);
/// Et le cassent exprès : une texture revue oublie qu'elle est au repos.
#[cfg(test)]
pub(crate) static PANNE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ce qu'une opération coûte à écrire, à peu près : ses copies, et la recherche de ses textures.
fn poids(op: &Op) -> usize {
    match op {
        Op::Upload { copies, .. } => 2 + copies.len(),
        Op::Copy { subresources, .. } => 3 + subresources.len(),
        Op::GpuUpload { .. } | Op::Shows { .. } => 1,
    }
}

/// Où finit chaque morceau : des opérations qui se suivent, d'un poids voisin. Moins de deux : la suite ne
/// vaut pas la peine d'être coupée.
fn couper(poids: impl ExactSizeIterator<Item = usize> + Clone, un: usize, plus: usize) -> Vec<usize> {
    let (n, total) = (poids.len(), poids.clone().sum::<usize>());
    let morceaux = (total / un.max(1)).min(plus).min(n);
    if morceaux < 2 {
        return Vec::new();
    }
    let mut fins = Vec::with_capacity(morceaux);
    let mut vu = 0;
    for (i, p) in poids.enumerate() {
        vu += p;
        if vu * morceaux >= total * (fins.len() + 1) && fins.len() + 1 < morceaux && i + 1 < n {
            fins.push(i + 1);
        }
    }
    fins.push(n);
    fins
}

/// Les textures qui reviennent dans plusieurs morceaux, et le premier où elles sont : quand un autre
/// commence, il les a laissées au repos.
fn revues(cles: impl Iterator<Item = (usize, usize)>) -> FastMap<usize, usize> {
    use std::collections::hash_map::Entry;
    let mut premier: FastMap<usize, usize> = FastMap::default();
    let mut revues = FastMap::default();
    for (morceau, cle) in cles {
        match premier.entry(cle) {
            Entry::Vacant(e) => {
                e.insert(morceau);
            }
            Entry::Occupied(e) if *e.get() != morceau => {
                revues.insert(cle, *e.get());
            }
            Entry::Occupied(_) => {}
        }
    }
    revues
}

/// L'état où une texture est quand son morceau commence.
fn au_depart<S>(revues: &FastMap<usize, usize>, morceau: usize, cle: usize, sinon: S, repos: S) -> S {
    if revues.get(&cle).is_some_and(|&premier| premier < morceau) { repos } else { sinon }
}

/// Écrit un morceau : avant chaque vague de copies, les états qu'elle veut ; à la fin, tout au repos. Les
/// vagues sont celles du chemin d'avant ([`super::c29_dispatch::schedule`]).
fn ecrire<S: Copy + Eq>(
    ops: &[ResolvedOp],
    etats: &mut [S],
    repos: impl Fn(usize) -> S,
    [source, dest]: [S; 2],
    mut passer: impl FnMut(&[(usize, S, S)]),
    mut copier: impl FnMut(ResolvedOp),
) {
    let mut a_passer: Vec<(usize, S, S)> = Vec::new();
    super::hnh_lots::schedule_pc(ops, etats.len(), source, dest, true, |voulus, touches, vague| {
        for &i in touches {
            if let Some(voulu) = voulus[i].take()
                && etats[i] != voulu
            {
                a_passer.push((i, std::mem::replace(&mut etats[i], voulu), voulu));
            }
        }
        if !a_passer.is_empty() {
            passer(&a_passer);
            a_passer.clear();
        }
        vague.iter().for_each(|&op| copier(op));
    });
    for (i, etat) in etats.iter_mut().enumerate() {
        let repos = repos(i);
        if *etat != repos {
            a_passer.push((i, std::mem::replace(etat, repos), repos));
        }
    }
    if !a_passer.is_empty() {
        passer(&a_passer);
    }
}

/// Un morceau, et la liste ouverte où l'écrire.
struct Morceau {
    rang: usize,
    ops: Vec<Op>,
    liste: ID3D12GraphicsCommandList,
    revues: Arc<FastMap<usize, usize>>,
    /// La fermer aussi (sinon le fil d'envoi y met encore une marque de temps).
    fermer: bool,
}

/// Un morceau écrit : ce que le fil d'envoi en fait ensuite.
struct Ecrit {
    /// Les poignées qui montrent leur texture, dans l'ordre.
    montre: Vec<(u64, Arc<Hosted>)>,
    /// Les textures et les tampons de sa liste, tenus jusqu'à ce que l'envoi soit compté.
    vues: Vec<Arc<Hosted>>,
    tampons: Vec<ID3D12Resource>,
    ferme: windows::core::Result<()>,
}

// SAFETY: les objets de D3D12 passent d'un fil à l'autre ; la liste n'est tenue que par un fil à la fois :
// le fil d'envoi l'ouvre, une main l'écrit, et il ne la reprend qu'après elle ([`Host::mips_send_mains`]).
unsafe impl Send for Morceau {}
// SAFETY: comme ci-dessus.
unsafe impl Send for Ecrit {}

impl Morceau {
    fn ecrire(self) -> Ecrit {
        const SOURCE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_SOURCE;
        const DEST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_DEST;
        let Self { rang, ops, liste, revues, fermer } = self;
        // Chaque texture, avec son objet : tenu par les opérations, donc sans le compter une fois de plus.
        let mut vues: Vec<(&Arc<Hosted>, &ID3D12Resource)> = Vec::new();
        let mut index: FastMap<usize, usize> = FastMap::default();
        let mut etats = Vec::new();
        let mut trouver = |hosted| -> Option<usize> {
            let cle = std::ptr::from_ref::<Hosted>(Arc::as_ref(hosted)) as usize;
            let vue = mip_texture_slot(
                &mut vues,
                &mut index,
                cle,
                |(h, _)| Arc::as_ptr(h) as usize,
                || Some((hosted, hosted.texture(crate::texevents::Maker::Drain)?)),
            )?;
            if vue == etats.len() {
                let sinon = if hosted.ready() { hosted.rest() } else { DEST };
                etats.push(au_depart(&revues, rang, cle, sinon, hosted.rest()));
            }
            Some(vue)
        };
        let mut resolus = Vec::with_capacity(ops.len());
        let mut tampons: Vec<ID3D12Resource> = Vec::new();
        for (op_idx, op) in ops.iter().enumerate() {
            match op {
                Op::Upload { into, buffer, .. } => {
                    // Les lectures se partagent quelques grands tampons.
                    if !tampons.iter().rev().take(8).any(|t| t == buffer) {
                        tampons.push(buffer.clone());
                    }
                    if let Some(into) = trouver(into) {
                        resolus.push(ResolvedOp::Upload { op_idx, into });
                    }
                }
                Op::Copy { from, into, .. } => {
                    if let (Some(from), Some(into)) = (trouver(from), trouver(into)) {
                        resolus.push(ResolvedOp::Copy { op_idx, from, into });
                    }
                }
                Op::Shows { hosted, .. } => {
                    let _ = trouver(hosted);
                }
                // Jamais ici ([`Host::mips_mains`]).
                Op::GpuUpload { .. } => unreachable!("une conversion par la carte garde le chemin d'avant"),
            }
        }
        let place = |texture: &ID3D12Resource, sous: u32| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: un pointeur prêté ; la liste ne le rend jamais.
            pResource: unsafe { std::mem::transmute_copy(texture) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: sous },
        };
        let mut barrieres = Vec::new();
        ecrire(
            &resolus,
            &mut etats,
            |i| vues[i].0.rest(),
            [SOURCE, DEST],
            |passages| {
                barrieres.clear();
                barrieres.extend(passages.iter().map(|&(i, avant, apres)| transition(vues[i].1, avant, apres)));
                // SAFETY: la liste est ouverte et à cette main seule ; des textures vivantes.
                unsafe { liste.ResourceBarrier(&barrieres) };
            },
            |op| match op {
                ResolvedOp::Upload { op_idx, into } => {
                    let Op::Upload { buffer, copies, .. } = &ops[op_idx] else { return };
                    for &(sous, empreinte) in copies {
                        let de = D3D12_TEXTURE_COPY_LOCATION {
                            // SAFETY: comme dans `place`.
                            pResource: unsafe { std::mem::transmute_copy(buffer) },
                            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: empreinte },
                        };
                        // SAFETY: une texture et un tampon vivants (rendu après cet envoi), une empreinte dedans.
                        unsafe { liste.CopyTextureRegion(&place(vues[into].1, sous), 0, 0, 0, &de, None) };
                    }
                }
                ResolvedOp::Copy { op_idx, from, into } => {
                    let Op::Copy { subresources, .. } = &ops[op_idx] else { return };
                    for &(source, dest) in subresources {
                        // SAFETY: deux textures vivantes, des niveaux dedans.
                        unsafe {
                            liste.CopyTextureRegion(&place(vues[into].1, dest), 0, 0, 0, &place(vues[from].1, source), None);
                        }
                    }
                }
                ResolvedOp::GpuUpload { .. } => {}
            },
        );
        // SAFETY: la liste ouverte, à cette main seule.
        let ferme = if fermer { crate::submitzones::host(|| unsafe { liste.Close() }) } else { Ok(()) };
        let vues = vues.iter().map(|(h, _)| Arc::clone(h)).collect();
        // Le reste des opérations est rendu ici : des milliers de petites réservations de moins à rendre par le fil d'envoi.
        let montre = ops
            .into_iter()
            .filter_map(|op| match op {
                Op::Shows { handle, hosted } => Some((handle, hosted)),
                _ => None,
            })
            .collect();
        Ecrit { montre, vues, tampons, ferme }
    }
}

impl Host {
    /// Où couper `ops` pour les écrire à plusieurs ; vide : le chemin d'avant.
    pub(super) fn mips_mains(&self, ops: &[Op]) -> Vec<usize> {
        if !allume() || ops.len() < 64 || ops.iter().any(|op| matches!(op, Op::GpuUpload { .. })) {
            return Vec::new();
        }
        couper(ops.iter().map(poids), POIDS, MORCEAUX)
    }

    /// [`Host::mips_send`] pour une rafale coupée en `fins` ([`Host::mips_mains`]).
    pub(super) fn mips_send_mains(&self, number: u64, mut ops: Vec<Op>, fins: &[usize], mut coalesce: Option<&mut PreludeSends>) {
        let _zone = larp_tracy::zone!("mips: the handles' copies, by several threads");
        let ahead = coalesce.is_none();
        self.graphics_send(crate::queues::SEND_MIP_HANDLES, |_| false);
        let cle = |h: &Arc<Hosted>| Arc::as_ptr(h) as usize;
        let debuts = std::iter::once(0).chain(fins.iter().copied());
        let revues = revues(debuts.zip(fins).enumerate().flat_map(|(rang, (de, &a))| {
            ops[de..a].iter().flat_map(move |op| {
                let (une, autre) = match op {
                    Op::Upload { into, .. } | Op::GpuUpload { into, .. } => (into, None),
                    Op::Copy { from, into, .. } => (into, Some(from)),
                    Op::Shows { hosted, .. } => (hosted, None),
                };
                std::iter::once(une).chain(autre).map(move |h| (rang, cle(h)))
            })
        }));
        #[cfg(test)]
        let revues = if PANNE.load(Relaxed) { FastMap::default() } else { revues };
        let revues = Arc::new(revues);
        // Une marque de temps se pose sur le fil d'envoi, au début et à la fin d'une liste.
        let fermer = !(larp_tracy::ON || crate::cardzones::summed());
        let mut parts: Vec<Vec<Op>> = fins[..fins.len() - 1].iter().rev().map(|&fin| ops.split_off(fin)).collect();
        parts.push(ops);
        let mut listes = Vec::with_capacity(fins.len());
        let mut morceaux = Vec::with_capacity(fins.len());
        for (rang, ops) in parts.into_iter().rev().enumerate() {
            let Some((lease, liste)) = self.small_list() else {
                fail(format_args!("no host list for the mip handles' copies"));
            };
            crate::cardzones::layer(&liste, ahead, "layer: mip handles' copies");
            morceaux.push(Morceau { rang, ops, liste: liste.clone(), revues: revues.clone(), fermer });
            listes.push((lease, liste));
        }
        let ecrits: Arc<Vec<Mutex<Option<Ecrit>>>> = Arc::new(morceaux.iter().map(|_| Mutex::new(None)).collect());
        let rendus = ecrits.clone();
        crate::shadow::wide_for_each(morceaux, move |m: Morceau| {
            let rang = m.rang;
            let ecrit = m.ecrire();
            *rendus[rang].lock().unwrap_or_else(|e| e.into_inner()) = Some(ecrit);
        });
        let ecrits: Vec<Ecrit> = ecrits
            .iter()
            .map(|e| e.lock().unwrap_or_else(|e| e.into_inner()).take().expect("chaque morceau est écrit"))
            .collect();
        let envoye = (|| -> windows::core::Result<()> {
            let mut partent = Vec::with_capacity(listes.len());
            for ((_, liste), ecrit) in listes.iter().zip(&ecrits) {
                ecrit.ferme.clone()?;
                if !fermer {
                    crate::cardzones::layer_close(liste);
                    // SAFETY: écrite, et plus tenue par sa main.
                    crate::submitzones::host(|| unsafe { liste.Close() })?;
                }
                partent.push(Some(liste.cast::<ID3D12CommandList>()?));
            }
            match coalesce.as_deref_mut() {
                Some(batch) => partent.into_iter().flatten().for_each(|liste| batch.push(liste)),
                // SAFETY: des listes fermées, de cette file, gardées jusqu'à la fin de cet envoi ([`keep_small`]).
                None => crate::submitzones::host(|| unsafe {
                    crate::residency::execute(&self.queues[crate::queues::GRAPHICS], &partent);
                }),
            }
            Ok(())
        })();
        if let Err(e) = envoye {
            fail(format_args!("the mip handles' copies could not be sent ({e})"));
        }
        // Ce qui suit est l'ordre du chemin d'avant, morceau après morceau.
        let (mut shows, mut tampons, mut tenues) = (Vec::new(), Vec::new(), Vec::new());
        for ecrit in ecrits {
            ecrit.vues.iter().for_each(|h| h.drained());
            tenues.push(ecrit.vues);
            shows.extend(ecrit.montre);
            tampons.extend(ecrit.tampons);
        }
        for (_, hosted) in &shows {
            hosted.set_sent(number);
        }
        crate::texevents::handles_sent(&shows);
        let handles: Vec<u64> = shows.iter().map(|(handle, _)| *handle).collect();
        if let Some(batch) = coalesce.as_deref_mut() {
            batch.mips_sent.extend_from_slice(&handles);
        } else {
            crate::mips::sent(&handles);
        }
        if ahead {
            self.card_sent(crate::queues::GRAPHICS);
        }
        for (lease, liste) in listes {
            if !ahead {
                crate::cardzones::layer_prepend(&liste, crate::queues::GRAPHICS);
            }
            keep_small(number, (lease, liste), Vec::new());
        }
        retire_unique_upload_buffers(tampons);
        drop((tenues, shows));
        montrer(&handles);
    }
}

/// Refait les places qui montrent les poignées envoyées.
pub(super) fn montrer(handles: &[u64]) {
    let places = crate::texevents::slots_showing_batch(handles);
    crate::mips::remade(places.len() as u64);
    refaire(places);
}

/// Le lot possède le vecteur des places. Les mains reçoivent seulement les bornes
/// de leurs tranches et lisent le même vecteur, sans recopier ses éléments.
fn tranches_places(n: usize) -> Vec<std::ops::Range<usize>> {
    (0..n).step_by(PLACES).map(|de| de..de.saturating_add(PLACES).min(n)).collect()
}

#[test]
fn tranches_des_vues_sans_copie() {
    for n in [0, 1, 47, 48, 49, 191, 192, 193, 1_000, 2_000, 6_904] {
        let places: Vec<u64> = (0..n as u64).rev().collect();
        let tranches = tranches_places(n);
        assert_eq!(tranches.len(), places.chunks(PLACES).len());
        for (tranche, avant) in tranches.into_iter().zip(places.chunks(PLACES)) {
            assert!(std::ptr::eq(&places[tranche], avant));
        }
    }
}

/// Refait des places du tas de vues depuis ce que le jeu y a écrit, à plusieurs quand il y en a beaucoup.
pub(super) fn refaire(places: Vec<u64>) {
    if places.is_empty() {
        return;
    }
    let (debut, n) = (Instant::now(), places.len());
    let une = |place| crate::descriptor::remake(place, crate::descriptor::host::By::Drain);
    if n >= 4 * PLACES && allume() {
        crate::shadow::wide_for_each(tranches_places(n), move |part| {
            places[part].iter().copied().for_each(une);
        });
    } else {
        places.into_iter().for_each(une);
    }
    IMAGE[PLACES_REFAITES].fetch_add(n as u64, Relaxed);
    IMAGE[US_PLACES].fetch_add(debut.elapsed().as_micros() as u64, Relaxed);
}

/// Ce que les textures ont demandé au fil d'envoi pour l'image en cours (la ligne « hitch ») : opérations, copies de
/// niveaux, places refaites, suites écrites à plusieurs, µs de l'étape entière ([`Host::texture_send`]), µs des places.
static IMAGE: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
const OPS: usize = 0;
const COPIES: usize = 1;
const PLACES_REFAITES: usize = 2;
const A_PLUSIEURS: usize = 3;
const US: usize = 4;
const US_PLACES: usize = 5;

/// Depuis la dernière ligne du journal, la même chose pour les étapes de [`GROSSE`] opérations et places et plus ; puis
/// leur nombre, la pire en µs et ce qu'elle portait. Le chemin d'avant, puis le neuf.
static RAFALES: [[AtomicU64; 9]; 2] = [const { [const { AtomicU64::new(0) }; 9] }; 2];
const COMBIEN: usize = 6;
const PIRE: usize = 7;
const DE_LA_PIRE: usize = 8;
/// Une rafale : assez pour être coupée. Une image ordinaire en porte dix fois moins.
const GROSSE: u64 = 2 * POIDS as u64;

/// Ce que `ops` demande.
pub(super) fn compter(ops: &[Op], mains: bool) {
    let copies: usize = ops
        .iter()
        .map(|op| match op {
            Op::Upload { copies, .. } => copies.len(),
            Op::Copy { subresources, .. } => subresources.len(),
            Op::GpuUpload { .. } => 1,
            Op::Shows { .. } => 0,
        })
        .sum();
    for (c, n) in [(OPS, ops.len() as u64), (COPIES, copies as u64), (A_PLUSIEURS, u64::from(mains))] {
        IMAGE[c].fetch_add(n, Relaxed);
    }
}

/// L'étape des textures d'un envoi, du début à la fin.
pub(super) struct Etape {
    debut: Instant,
    avant: [u64; 6],
}

pub(super) fn etape() -> Etape {
    Etape { debut: Instant::now(), avant: IMAGE.each_ref().map(|c| c.load(Relaxed)) }
}

impl Drop for Etape {
    fn drop(&mut self) {
        let us = self.debut.elapsed().as_micros() as u64;
        IMAGE[US].fetch_add(us, Relaxed);
        // Une image a pu finir au milieu : elle a repris ses comptes.
        let faits: [u64; 6] = std::array::from_fn(|c| {
            let apres = IMAGE[c].load(Relaxed);
            if c == US { us } else { apres.checked_sub(self.avant[c]).unwrap_or(apres) }
        });
        let porte = faits[OPS] + faits[PLACES_REFAITES];
        if porte < GROSSE {
            return;
        }
        let rafales = &RAFALES[usize::from(allume())];
        rafales[COMBIEN].fetch_add(1, Relaxed);
        faits.iter().zip(rafales).for_each(|(n, c)| {
            c.fetch_add(*n, Relaxed);
        });
        if rafales[PIRE].fetch_max(us, Relaxed) < us {
            rafales[DE_LA_PIRE].store(porte, Relaxed);
        }
        TOUR.fetch_add(1, Relaxed);
    }
}

/// L'image finit : ce que ses textures ont demandé, pour la ligne « hitch » (rien : aucune).
pub(crate) fn image() -> String {
    let i = IMAGE.each_ref().map(|c| c.swap(0, Relaxed));
    if i[OPS] + i[PLACES_REFAITES] == 0 {
        return String::new();
    }
    let ms = |c: usize| i[c] as f64 / 1e3;
    format!(
        " tex_ops={} tex_copies={} tex_places={} tex_ms={:.2} tex_places_ms={:.2} tex_mains={}",
        i[OPS],
        i[COPIES],
        i[PLACES_REFAITES],
        ms(US),
        ms(US_PLACES),
        i[A_PLUSIEURS]
    )
}

/// La ligne du journal, toutes les dix secondes au plus, quand des rafales sont passées.
pub(super) fn ligne() {
    static AVANT: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut avant = AVANT.lock().unwrap_or_else(|e| e.into_inner());
        if avant.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return;
        }
        *avant = Some(Instant::now());
    }
    let dites: Vec<String> = ["chemin d'avant", "à plusieurs"]
        .into_iter()
        .zip(&RAFALES)
        .filter_map(|(quoi, r)| dire(quoi, r.each_ref().map(|c| c.swap(0, Relaxed))))
        .collect();
    if !dites.is_empty() {
        tracing::info!("rafales de textures (HNH) : {}", dites.join(" ; "));
    }
}

/// Un chemin, pour la ligne du journal ; rien : aucune rafale n'est passée par lui.
fn dire(quoi: &str, r: [u64; 9]) -> Option<String> {
    let ms = |c: usize| r[c] as f64 / 1e3;
    (r[COMBIEN] != 0).then(|| {
        format!(
            "{quoi} {} rafales, {} opérations, {} copies, {} places, {:.2} ms dont {:.2} pour les places, {:.2} us chacune, la pire {:.2} ms pour {}",
            r[COMBIEN],
            r[OPS],
            r[COPIES],
            r[PLACES_REFAITES],
            ms(US),
            ms(US_PLACES),
            r[US] as f64 / (r[OPS] + r[PLACES_REFAITES]).max(1) as f64,
            ms(PIRE),
            r[DE_LA_PIRE],
        )
    })
}

#[cfg(test)]
mod tests;
