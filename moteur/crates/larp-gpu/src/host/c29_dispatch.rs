//! Hand the drain a contiguous slice of resolved operations. The state
//! machine still decides the exact barriers. Payloads and lifetimes never
//! leave this submission. The reference path keeps its per-wave Vec.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ResolvedOp {
    Upload {
        op_idx: usize,
        into: usize,
    },
    GpuUpload {
        op_idx: usize,
        into: usize,
    },
    Copy {
        op_idx: usize,
        from: usize,
        into: usize,
    },
}
/// Select the path once per submission. The reference owns a Vec,
/// the direct path uses only offsets into the immutable operation log.
/// No optional buffer, profiling or policy lookup per operation.
/// Emit must drain touched and take each corresponding state, in order.
pub(super) fn schedule<S: Copy + Eq>(
    ops: &[ResolvedOp],
    width: usize,
    source: S,
    dest: S,
    direct: bool,
    mut emit: impl FnMut(&mut [Option<S>], &mut Vec<usize>, &[ResolvedOp]),
) {
    if direct {
        batches::<true, _>(ops, width, source, dest, &mut emit);
    } else {
        batches::<false, _>(ops, width, source, dest, &mut emit);
    }
}

#[inline]
fn batches<const BORROW: bool, S: Copy + Eq>(
    ops: &[ResolvedOp],
    width: usize,
    source: S,
    dest: S,
    emit: &mut impl FnMut(&mut [Option<S>], &mut Vec<usize>, &[ResolvedOp]),
) {
    let mut states = vec![None; width];
    let mut touched = Vec::new();
    let mut scratch = Vec::new();
    let mut first = 0;
    for (i, &op) in ops.iter().enumerate() {
        let (from, into) = match op {
            ResolvedOp::Upload { into, .. } | ResolvedOp::GpuUpload { into, .. } => (None, into),
            ResolvedOp::Copy { from, into, .. } => (Some(from), into),
        };
        let alias = from == Some(into);
        let conflict = alias
            || from.is_some_and(|j| states[j].is_some_and(|s| s != source))
            || states[into].is_some_and(|s| s != dest);
        if conflict {
            if BORROW {
                if first < i {
                    emit(&mut states, &mut touched, &ops[first..i]);
                }
                first = i;
            } else if !scratch.is_empty() {
                emit(&mut states, &mut touched, &scratch);
                scratch.clear();
            }
        }
        // A self-copy always starts a group and has no ordinary transition.
        if !alias {
            if let Some(j) = from
                && states[j].is_none()
            {
                states[j] = Some(source);
                touched.push(j);
            }
            if states[into].is_none() {
                states[into] = Some(dest);
                touched.push(into);
            }
        }
        if !BORROW {
            scratch.push(op);
        }
    }
    let tail = if BORROW {
        &ops[first..]
    } else {
        scratch.as_slice()
    };
    if !tail.is_empty() {
        emit(&mut states, &mut touched, tail);
    }
}

#[cfg(test)]
mod tests {
    use super::{ResolvedOp::*, *};
    fn plan(ops: &[ResolvedOp], direct: bool) -> Vec<(Vec<(usize, u8)>, Vec<ResolvedOp>)> {
        let mut out = vec![];
        let mut first = 0;
        schedule(ops, 64, 1, 2, direct, |states, touched, group| {
            assert!(!group.is_empty());
            assert_eq!(std::ptr::eq(group.as_ptr(), ops[first..].as_ptr()), direct);
            assert_eq!(group, &ops[first..first + group.len()]);
            first += group.len();
            let changes = touched
                .drain(..)
                .map(|j| (j, states[j].take().unwrap()))
                .collect();
            out.push((changes, group.to_vec()));
        });
        assert_eq!(first, ops.len());
        out
    }
    #[test]
    fn c29_dispatch_empty_and_single_and_partial() {
        let ops = [
            Upload { op_idx: 1, into: 0 },
            Copy {
                op_idx: 4,
                from: 0,
                into: 1,
            },
            GpuUpload { op_idx: 6, into: 1 },
            Copy {
                op_idx: 8,
                from: 1,
                into: 1,
            },
            Copy {
                op_idx: 9,
                from: 1,
                into: 1,
            },
            Upload {
                op_idx: 10,
                into: 2,
            },
        ];
        for d in [false, true] {
            assert!(plan(&[], d).is_empty());
            assert_eq!(
                plan(&ops, d),
                vec![
                    (vec![(0, 2)], ops[0..1].to_vec()),
                    (vec![(0, 1), (1, 2)], ops[1..3].to_vec()),
                    (vec![], ops[3..4].to_vec()),
                    (vec![(2, 2)], ops[4..].to_vec())
                ]
            );
        }
    }
    #[test]
    fn c29_dispatch_burst_equivalence() {
        let mut seed = 0x2035_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as usize
        };
        let a: Vec<_> = (0..65536)
            .map(|i| {
                let into = next() % 64;
                match next() % 3 {
                    0 => Copy {
                        op_idx: i * 3,
                        from: next() % 64,
                        into,
                    },
                    1 => Upload {
                        op_idx: i * 3,
                        into,
                    },
                    _ => GpuUpload {
                        op_idx: i * 3,
                        into,
                    },
                }
            })
            .collect();
        assert_eq!(plan(&a, true), plan(&a, false));
    }
}
