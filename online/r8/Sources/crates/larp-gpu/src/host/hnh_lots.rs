//! Préparation des lots de textures sans liste temporaire pour les petites séries.
//! Même ordre des opérations et des transitions. Aucun objet graphique n'est conservé.
use super::c29_dispatch::{ResolvedOp, schedule};
use std::sync::OnceLock;

const COURT: usize = 64;

pub(super) fn schedule_pc<S: Copy + Eq>(
    ops: &[ResolvedOp],
    width: usize,
    source: S,
    dest: S,
    direct: bool,
    mut emit: impl FnMut(&mut [Option<S>], &[usize], &[ResolvedOp]),
) {
    if ops.is_empty() {
        return;
    }
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    if width <= COURT
        && *ACTIVE.get_or_init(|| std::env::var("LARP_HNH_LOTS_TEXTURES").as_deref() == Ok("1"))
    {
        lots(ops, width, source, dest, &mut emit);
    } else {
        schedule(
            ops,
            width,
            source,
            dest,
            direct,
            |states, touched, group| {
                emit(states, touched, group);
                touched.clear();
            },
        );
    }
}

fn lots<S: Copy + Eq>(
    ops: &[ResolvedOp],
    width: usize,
    source: S,
    dest: S,
    emit: &mut impl FnMut(&mut [Option<S>], &[usize], &[ResolvedOp]),
) {
    debug_assert!(width <= COURT);
    let mut local = [None; COURT];
    let states = &mut local[..width];
    let mut touched = [0usize; COURT];
    let (mut begin, mut n) = (0, 0);
    for (i, &op) in ops.iter().enumerate() {
        let (from, into) = match op {
            ResolvedOp::Upload { into, .. } | ResolvedOp::GpuUpload { into, .. } => (None, into),
            ResolvedOp::Copy { from, into, .. } => (Some(from), into),
        };
        let alias = from == Some(into);
        if alias
            || from.is_some_and(|j| states[j].is_some_and(|s| s != source))
            || states[into].is_some_and(|s| s != dest)
        {
            if begin < i {
                emit(states, &touched[..n], &ops[begin..i]);
                n = 0;
            }
            begin = i;
        }
        // Une copie sur place ouvre son propre groupe sans transition ordinaire.
        if alias {
            continue;
        }
        if let Some(j) = from
            && states[j].is_none()
        {
            states[j] = Some(source);
            touched[n] = j;
            n += 1;
        }
        if states[into].is_none() {
            states[into] = Some(dest);
            touched[n] = into;
            n += 1;
        }
    }
    if begin < ops.len() {
        emit(states, &touched[..n], &ops[begin..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResolvedOp::*;

    type Vague = (Vec<(usize, u32)>, Vec<ResolvedOp>);

    fn plan(ops: &[ResolvedOp], width: usize, mode: usize) -> Vec<Vague> {
        let mut out = vec![];
        let mut offset = 0;
        let mut emit = |states: &mut [Option<u32>], touched: &[usize], group: &[ResolvedOp]| {
            assert_eq!(states.len(), width);
            assert!(!group.is_empty());
            assert_eq!(group, &ops[offset..offset + group.len()]);
            if mode == 2 || mode == 4 {
                assert_eq!(group.as_ptr(), ops[offset..].as_ptr());
            }
            if mode == 3 && width > COURT {
                assert_ne!(group.as_ptr(), ops[offset..].as_ptr());
            }
            offset += group.len();
            let changes = touched
                .iter()
                .map(|&i| (i, states[i].take().unwrap()))
                .collect();
            out.push((changes, group.to_vec()));
        };
        match mode {
            0 | 1 => schedule(ops, width, 1, 2, mode == 1, |s, t, g| {
                emit(s, t, g);
                t.clear();
            }),
            2 => lots(ops, width, 1, 2, &mut emit),
            _ => schedule_pc(ops, width, 1, 2, mode == 4, &mut emit),
        }
        assert_eq!(offset, ops.len());
        out
    }

    fn compare(ops: &[ResolvedOp], width: usize) {
        let reference = plan(ops, width, 0);
        for mode in 1..=4 {
            if mode == 2 && width > COURT {
                continue;
            }
            assert_eq!(reference, plan(ops, width, mode));
        }
    }

    #[test]
    fn cas_limites_et_copies_sur_place() {
        compare(&[], 0);
        let mut v: Vec<_> = (0..64)
            .map(|into| Upload {
                op_idx: into * 2,
                into,
            })
            .collect();
        v.extend([
            Copy {
                op_idx: 128,
                from: 63,
                into: 0,
            },
            Copy {
                op_idx: 129,
                from: 0,
                into: 0,
            },
            Copy {
                op_idx: 130,
                from: 0,
                into: 0,
            },
            GpuUpload {
                op_idx: 131,
                into: 0,
            },
        ]);
        compare(&v, 64);
    }

    #[test]
    fn equivalence_des_transitions() {
        let mut seed = 983001u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as usize
        };
        for width in [1, 2, 3, 7, 31, 32, 63, 64, 65, 66, 128, 1024] {
            for size in [1, 2, 15, 64, 65, 512, 3000] {
                let v: Vec<_> = (0..size)
                    .map(|op_idx| {
                        let into = next() % width;
                        match next() % 4 {
                            0 => Upload { op_idx, into },
                            1 => GpuUpload { op_idx, into },
                            _ => Copy {
                                op_idx,
                                from: next() % width,
                                into,
                            },
                        }
                    })
                    .collect();
                compare(&v, width);
            }
        }
    }
}
