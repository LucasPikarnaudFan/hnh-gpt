//! HNH, 29 déc. 2026, `LARP_HNH_AVANCE` ([`crate::draw::hnh_avance`]) : les lignes de mémoire que les liaisons d'un
//! pipeline lisent, relevées une fois et demandées ensemble au cache quand le jeu le choisit.
//!
//! Un pipeline tient dans une trentaine de petits objets faits à des moments différents : le nôtre, ses étages, leur
//! programme, le plan de leurs tables, et une dizaine de listes par étage. Ils ne changent plus une fois faits. Leur
//! relevé est gardé dans l'objet du jeu, à côté de ce que la liaison y lit déjà : une seule attente au lieu d'une
//! par objet.

use super::{Pipeline, This, host, make, pipeline};
use crate::descriptor::stage::hnh_avance::lire;
use std::sync::{Arc, OnceLock};

/// Le plus de lignes retenues d'un pipeline (deux étages y tiennent) ; les suivantes se lisent comme avant.
const LIGNES: usize = 123;

/// Les lignes d'un pipeline, une fois relevées.
#[derive(Default)]
pub(super) struct Lignes(OnceLock<Retenues>);

struct Retenues {
    /// Les deux objets de D3D12, dont la liaison lit le début. Leur adresse : ils sont dans la mémoire de Windows, trop
    /// loin de la nôtre pour une distance. (La liaison écrit aussi dans leur compte de références. Il est 256 octets plus
    /// haut dans la version de Windows, MESURÉ sur la carte logicielle ; rien ne dit où dans celle du jeu : pas demandé.)
    objets: [usize; 2],
    /// Les nôtres, chacune par sa distance, en lignes de 64 octets, à l'objet du jeu ; 0 finit la liste.
    lignes: [i32; LIGNES],
}

/// Les lignes qu'on relève, sans doublon, dans l'ordre où elles servent.
struct Releve {
    objet: usize,
    n: usize,
    lignes: [i32; LIGNES],
}

impl Releve {
    fn de(objet: usize) -> Releve {
        Releve { objet, n: 0, lignes: [0; LIGNES] }
    }

    /// Les lignes des `octets` octets à partir de `ou`, `plafond` au plus.
    fn bloc(&mut self, ou: usize, octets: usize, plafond: usize) {
        if octets == 0 {
            return;
        }
        let (premiere, derniere) = (ou / 64, (ou + octets - 1) / 64);
        for l in (premiere..=derniere).take(plafond) {
            let d = (l as i64).wrapping_sub((self.objet / 64) as i64);
            // (Hors de portée, ou l'objet lui-même : demandé à part.)
            let Ok(d) = i32::try_from(d) else { continue };
            if d == 0 || self.lignes[..self.n].contains(&d) {
                continue;
            }
            let Some(place) = self.lignes.get_mut(self.n) else { return };
            *place = d;
            self.n += 1;
        }
    }

    fn champ<T>(&mut self, x: &T) {
        self.bloc(std::ptr::from_ref(x) as usize, size_of::<T>(), usize::MAX);
    }

    fn liste<T>(&mut self, l: &[T], plafond: usize) {
        self.bloc(l.as_ptr() as usize, size_of_val(l), plafond);
    }

    fn plan(&mut self, plan: &host::Plan) {
        self.champ(plan);
        if let Some((ou, octets)) = plan.packet.as_ref().map(crate::c32_bind::Program::hnh_place) {
            self.bloc(ou, octets, 2);
        }
        self.liste(&plan.tables, 8);
        for t in &plan.tables {
            self.liste(&t.named, 2);
            self.liste(&t.named_bits, 1);
            self.liste(&t.slot_bits, 1);
            self.liste(&t.halves, 1);
            self.liste(&t.half_dwords, 1);
            self.liste(&t.indexed, 1);
        }
        if !plan.lists {
            self.liste(&plan.table_used, 2);
        }
    }

    fn etage(&mut self, s: &host::Stage) {
        self.champ(s);
        self.plan(&s.plan);
        self.liste(&s.root_cbvs, 1);
        self.liste(&s.promoted_cbvs, 2);
        self.liste(&s.promoted_srvs, 2);
        self.liste(&s.promoted_table_srvs, 2);
        self.liste(&s.promoted_samplers, 1);
        self.liste(&s.promoted_table_uavs, 1);
        for b in [&s.promoted_bundle, &s.promoted_uav_bundle].into_iter().flatten() {
            self.liste(&b.entries, 2);
        }
        self.liste(&s.root_srvs, 1);
        self.liste(&s.root_uavs, 1);
        self.champ(&s.shader.hash);
        self.liste(s.shader.hash.as_bytes(), 1);
        let t = s.translated();
        self.champ(&t.host.user_data);
        self.liste(&t.host.user_data, 3);
        self.champ(&t.host.half_views);
        self.champ(&t.host.packed_shifts);
        self.champ(&t.stores);
        self.champ(&t.stores_by_address);
        // Le mot qui dit que le programme est traduit : au bout de sa place.
        let place = &s.shader.translated;
        self.bloc(std::ptr::from_ref(place) as usize + size_of_val(place) - 8, 8, 1);
    }
}

/// Le relevé des lignes de `p`, dont le pipeline de la carte est `host`.
fn relever(p: &Pipeline, host: &host::HostPipeline) -> Retenues {
    use windows::core::Interface;
    let mut r = Releve::de(std::ptr::from_ref(p) as usize);
    r.bloc(Arc::as_ptr(&p.host) as usize, size_of::<make::Pending>(), 12);
    r.liste(&p.shaders, 1);
    for s in &host.stages {
        r.etage(s);
    }
    Retenues { objets: [host.pso.as_raw() as usize, host.root.as_raw() as usize], lignes: r.lignes }
}

/// Le jeu choisit le pipeline `this` : tout ce que ses liaisons lisent de lui, demandé au cache.
pub(crate) fn demander(this: This) {
    if this.is_null() {
        return;
    }
    let objet = this as usize;
    for k in 0..size_of::<Pipeline>().div_ceil(64) {
        lire(objet + k * 64);
    }
    let p = pipeline(this);
    let lignes = match p.lignes.0.get() {
        Some(l) => l,
        None => {
            // Pas encore fait : la liaison dira quoi en faire.
            let Some(host) = make::peek(&p.host) else { return };
            p.lignes.0.get_or_init(|| relever(p, host))
        }
    };
    lignes.objets.into_iter().for_each(lire);
    for &d in lignes.lignes.iter().take_while(|&&d| d != 0) {
        lire((objet as i64 + i64::from(d) * 64) as usize);
    }
}

#[cfg(test)]
mod essais;
