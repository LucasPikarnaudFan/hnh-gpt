use super::super::{Shader, Translated, gpt1917};
use super::*;
use larp_shader::emit::{HostShader, UserData};
use larp_shader::{ResourceType, RootType, UsedResource};

struct Tirage(u64);
impl Tirage {
    fn moins_de(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn programme(t: &mut Tirage) -> Arc<Shader> {
    let host = HostShader {
        stage: larp_shader::HwStage::Ps,
        dxil: Vec::new(),
        user_data: (0..t.moins_de(20)).map(|k| UserData { index: k as u32, slot: k as u8 % 4, root: RootType::Constants, dword: k as u32 }).collect(),
        samplers: Vec::new(),
        static_samplers: Vec::new(),
        root_cbvs: Vec::new(),
        root_srvs: Vec::new(),
        root_uavs: Vec::new(),
        root_indexed_views: Vec::new(),
        half_views: Vec::new(),
        half_accesses: 0,
        lds_meetings: [0; 2],
        constant_reads: Vec::new(),
        slot_views: Vec::new(),
        promoted_cbvs: Vec::new(),
        promoted_srvs: Vec::new(),
        promoted_table_srvs: Vec::new(),
        promoted_bundle: 0,
        promoted_samplers: Vec::new(),
        promoted_table_uavs: Vec::new(),
        raw_uav_shift_base: 0,
        packed_shifts: false,
    };
    let used = (0..t.moins_de(24))
        .map(|k| UsedResource {
            kind: ResourceType::Srv,
            root: RootType::Table,
            table_offset_dwords: k as u32 * 8,
            lower_bound: k as u32,
            stride: 0,
            dwords: 8,
            user_data: 0,
            slot: (k % 3) as u8,
        })
        .collect();
    let translated = OnceLock::new();
    let _ = translated.set(Some(Translated {
        host,
        used,
        stores: false,
        stores_by_address: false,
        stores_images: false,
        threads: None,
        replaced: false,
        dxil: std::sync::Mutex::new(None),
        reloading: gpt1917::Slot::default(),
        plan: OnceLock::new(),
    }));
    Arc::new(Shader {
        stage: "pixel",
        hash: "0123456789abcdef".to_owned(),
        cull: false,
        container: Vec::new(),
        builder_spilled: OnceLock::new(),
        translated,
        compile_started: Default::default(),
        unreplaced: OnceLock::new(),
        quad: OnceLock::new(),
    })
}

fn etage(t: &mut Tirage) -> host::Stage {
    let shader = programme(t);
    let plan = shader.translated().expect("un programme traduit").plan();
    let mut liste = |n: u64| (0..t.moins_de(n)).map(|k| k as u32).collect::<Vec<_>>();
    let entrees = liste(8);
    host::Stage {
        user_data: None,
        root_cbvs: liste(4).into_iter().map(|k| (k as u8, k)).collect(),
        promoted_cbvs: liste(6).into_iter().map(|k| (k as u8, k, k)).collect(),
        promoted_srvs: liste(6).into_iter().map(|k| (k as u8, 0, k, k, k)).collect(),
        promoted_table_srvs: liste(6).into_iter().map(|k| (k as u8, 0, k, 2, k)).collect(),
        promoted_bundle: (!entrees.is_empty()).then(|| host::BundlePlan {
            param: 1,
            count: entrees.len() as u8,
            entries: entrees.iter().map(|&k| (k as u8, 0, 0, k, 2)).collect(),
        }),
        promoted_samplers: Vec::new(),
        promoted_table_uavs: liste(3).into_iter().map(|k| (k as u8, 0, k, 2, k)).collect(),
        promoted_uav_bundle: None,
        root_srvs: liste(4).into_iter().map(|k| (k as u8, k)).collect(),
        root_uavs: liste(4).into_iter().map(|k| (k as u8, k)).collect(),
        walks_listed: false,
        heap_structures: false,
        quad: false,
        fallback: false,
        lean: false,
        plan,
        shader,
    }
}

/// Chaque objet que la liaison d'un étage lit a sa première ligne dans le relevé, tant qu'il reste de la place.
#[test]
fn le_releve_a_les_lignes_que_la_liaison_lit() {
    let mut t = Tirage(0x1D_EA_5);
    let mut plus = 0;
    for _ in 0..300 {
        let s = etage(&mut t);
        let objet = Box::new([0u64; 40]);
        let mut r = Releve::de(objet.as_ptr() as usize);
        r.etage(&s);
        assert!(r.n < LIGNES, "un etage seul tient : {}", r.n);
        plus = plus.max(r.n);
        let a = |ou: usize| {
            let d = (ou / 64) as i64 - (objet.as_ptr() as usize / 64) as i64;
            i32::try_from(d).is_err() || d == 0 || r.lignes[..r.n].contains(&(d as i32))
        };
        fn tete<T>(l: &[T]) -> Option<usize> {
            (!l.is_empty()).then(|| l.as_ptr() as usize)
        }
        let mut lues = vec![
            std::ptr::from_ref(&s) as usize,
            &raw const s.plan.tables as usize,
            Arc::as_ptr(&s.plan) as usize,
            s.shader.hash.as_ptr() as usize,
            &raw const s.shader.hash as usize,
            &raw const s.translated().stores as usize,
            &raw const s.translated().host.user_data as usize,
        ];
        lues.extend([tete(&s.root_cbvs), tete(&s.promoted_cbvs), tete(&s.promoted_srvs), tete(&s.promoted_table_srvs)].into_iter().flatten());
        lues.extend([tete(&s.promoted_table_uavs), tete(&s.root_srvs), tete(&s.root_uavs), tete(&s.plan.tables)].into_iter().flatten());
        lues.extend(s.promoted_bundle.iter().map(|b| b.entries.as_ptr() as usize));
        lues.extend(tete(&s.translated().host.user_data));
        for p in &s.plan.tables {
            lues.extend([tete(&p.named), tete(&p.named_bits), tete(&p.slot_bits)].into_iter().flatten());
        }
        for ou in lues {
            assert!(a(ou), "une ligne lue manque au releve");
        }
        // Aucune deux fois, aucune nulle au milieu : 0 finit la liste.
        for (k, d) in r.lignes[..r.n].iter().enumerate() {
            assert!(*d != 0 && !r.lignes[..k].contains(d));
        }
        assert!(r.lignes[r.n..].iter().all(|&d| d == 0));
    }
    println!("lignes d'un etage, au plus : {plus} ; Stage {}, Plan {}, TablePlan {}, Pipeline {} octets",
        size_of::<host::Stage>(), size_of::<host::Plan>(), size_of::<host::TablePlan>(), size_of::<Pipeline>());
    assert!(plus > 20, "des etages trop petits pour que l'essai vaille : {plus}");
}

#[test]
fn un_releve_reste_dans_sa_place() {
    let mut r = Releve::de(0x10_0000);
    r.bloc(0x10_0000, 64, usize::MAX);
    assert_eq!(r.n, 0, "l'objet lui-meme est demande a part");
    r.bloc(0x10_0040, 0, usize::MAX);
    assert_eq!(r.n, 0);
    r.bloc(0x10_007F, 2, usize::MAX);
    assert_eq!(r.lignes[..2], [1, 2]);
    r.bloc(0x0F_FFC0, 64, 1);
    assert_eq!(r.lignes[..3], [1, 2, -1]);
    // Trop loin pour une distance.
    r.bloc(0x7FFF_0000_0000, 64, 1);
    assert_eq!(r.n, 3);
    r.bloc(0x20_0000, 1 << 20, 5);
    assert_eq!(r.n, 8, "le plafond tient");
    r.bloc(0x40_0000, 1 << 20, usize::MAX);
    assert_eq!(r.n, LIGNES, "le reste est laisse");
    r.bloc(0x80_0000, 64, 1);
    assert_eq!(r.n, LIGNES);
    // Un pipeline nul ne mène à rien.
    demander(std::ptr::null());
}
