// SPDX-License-Identifier: GPL-3.0-or-later
//! Broad phase over one immutable copy list. A bit only rules OUT a match.
//! Keep exact address checks, owner checks, multiplicity and original order.
use std::cell::{Cell, OnceCell};
use std::sync::LazyLock;
type Row = (usize, usize, usize);
const GROUP: usize = 16;
const LIMIT: usize = 8192;
static ACTIVE: LazyLock<bool> =
    LazyLock::new(|| std::env::var("LARP_HNH_C35_RANGES").as_deref() == Ok("1"));
static ORDERED: LazyLock<bool> =
    LazyLock::new(|| std::env::var("LARP_HNH_C36_ORDERED").as_deref() == Ok("1"));
struct Block {
    lo: usize,
    hi: usize,
    pages: u64,
}
pub(super) struct Flights<'a> {
    pub(super) rows: &'a [Row],
    pub(super) enabled: bool,
    calls: Cell<u8>,
    dense: Cell<u8>,
    blocks: OnceCell<Vec<Block>>,
    ordered: Cell<bool>,
}
#[inline]
fn mask(a: usize, b: usize) -> u64 {
    if b <= a {
        return u64::MAX;
    }
    let first = a >> 16;
    let delta = ((b - 1) >> 16) - first;
    if delta >= 63 {
        return u64::MAX;
    }
    ((1u64 << (delta + 1)) - 1).rotate_left((first & 63) as u32)
}
impl<'a> Flights<'a> {
    pub(super) fn new(rows: &'a [Row]) -> Self {
        Self {
            rows,
            enabled: *ACTIVE,
            calls: Cell::new(0),
            dense: Cell::new(0),
            blocks: OnceCell::new(),
            ordered: Cell::new(false),
        }
    }
    fn prepare(&self) -> Option<&[Block]> {
        if !self.enabled || !(96..=LIMIT).contains(&self.rows.len()) {
            return None;
        }
        if self.dense.get() >= 3 {
            return None;
        }
        if let Some(b) = self.blocks.get() {
            return Some(b);
        }
        let count = self.calls.get() + 1;
        self.calls.set(count);
        if count < 12 {
            return None;
        }
        Some(self.blocks.get_or_init(|| {
            let blocks: Vec<Block> = self.rows
                .chunks(GROUP)
                .map(|part| {
                    let mut r = Block {
                        lo: usize::MAX,
                        hi: 0,
                        pages: 0,
                    };
                    for &(_, a, b) in part {
                        r.lo = r.lo.min(a);
                        r.hi = r.hi.max(b);
                        r.pages |= mask(a, b);
                    }
                    r
                })
                .collect();
            // The input is immutable. No sort and no additional allocation.
            // Both bounds must be monotone, including the final short block.
            self.ordered.set(blocks.len() >= 24 && *ORDERED && blocks.windows(2)
                .all(|w| w[0].lo <= w[1].lo && w[0].hi <= w[1].hi));
            blocks
        }))
    }
    #[inline]
    pub(super) fn visit<E>(
        &self,
        mine: usize,
        from: usize,
        to: usize,
        mut f: impl FnMut(Row) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut scan = |rows: &[Row]| {
            for &(o, a, b) in rows {
                if o != mine && a < to && from < b {
                    f((o, a, b))?;
                }
            }
            Ok(())
        };
        if let Some(blocks) = self.prepare() {
            let pages = mask(from, to);
            let mut candidates = 0;
            let (start, end) = if self.ordered.get() {
                let start = blocks.partition_point(|b| b.hi <= from);
                if start == blocks.len() || blocks[start].lo >= to { return Ok(()); }
                let end = start + blocks[start..].partition_point(|b| b.lo < to);
                (start, end)
            } else {
                (0, blocks.len())
            };
            for (p, block) in self.rows[start * GROUP..].chunks(GROUP).zip(&blocks[start..end]) {
                if block.lo < to && from < block.hi && block.pages & pages != 0 {
                    candidates += 1;
                    scan(p)?;
                }
            }
            // Repeated low selectivity means these masks cost more than they
            // save. Bypass them for the remainder of this snapshot only.
            self.dense.set(if candidates * 4 >= blocks.len() * 3 {
                self.dense.get() + 1
            } else {
                0
            });
            Ok(())
        } else {
            scan(self.rows)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_matches_full_scan() {
        for n in [383,384,385,511,1024,8191,8192] {
            for layout in 0..4 {
                let rows = (0..n).map(|i| {
                    let a = if layout == 1 { (i/20)*65536 } else { i*4096 };
                    let b = if layout == 2 && i == 30 { usize::MAX }
                        else if layout == 3 && i > n/2 { 10 } else { a+131072 };
                    (i%37, a, b)
                }).collect::<Vec<_>>();
                let mut idx=Flights::new(&rows);
                idx.enabled=true;
                for i in 0..300 {
                    let a=match i%10 {0=>usize::MAX,1=>0,_=>(i*31%n)*4096};
                    let b=match i%9 {0=>a,1=>0,2=>usize::MAX,_=>a.saturating_add(10000)};
                    let want=rows.iter().copied().filter(|&(o,l,h)|o!=i%37&&l<b&&a<h).collect::<Vec<_>>();
                    let mut got=Vec::new();
                    idx.visit(i%37,a,b,|r| {got.push(r);Ok::<(),()>(())}).unwrap();
                    assert_eq!(got,want);
                    if i==12 && layout==0 && n>=384 && *ORDERED {assert!(idx.ordered.get());}
                }
            }
        }
    }
    #[test]
    fn exact_and_stable() {
        let mut seed = 35usize;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 19
        };
        for n in [0, 1, 16, 95, 96, 97, 128, 255, 577, 4096, 8192, 8193] {
            let rows: Vec<_> = (0..n)
                .map(|i| {
                    let a = match i % 29 {
                        0 => usize::MAX - 90,
                        1 => 0,
                        _ => next() % 0x80000000,
                    };
                    (i % 37, a, a.saturating_add(next() % 200000))
                })
                .collect();
            for on in [false, true] {
                let mut idx = Flights::new(&rows);
                idx.enabled = on;
                for i in 0..560 {
                    let a = match i % 20 {
                        0 => usize::MAX - 10,
                        1 => 0,
                        2 => 0x3fffff,
                        _ => next() % 0x80000000,
                    };
                    let b = match i % 17 {
                        0 => a,
                        1 => usize::MAX,
                        2 => 0,
                        _ => a.saturating_add(next() % 400000),
                    };
                    let mine = next() % 37;
                    let want: Vec<_> = rows
                        .iter()
                        .copied()
                        .filter(|&(o, l, h)| o != mine && l < b && a < h)
                        .collect();
                    let mut got = Vec::new();
                    idx.visit(mine, a, b, |row| {
                        got.push(row);
                        Ok::<_, ()>(())
                    })
                    .unwrap();
                    assert_eq!(got, want);
                    let first = idx.visit(mine, a, b, Err).err();
                    assert_eq!(first, want.first().copied());
                }
                assert_eq!(idx.blocks.get().is_some(), on && (96..=LIMIT).contains(&n));
            }
        }
    }
    #[test]
    fn bypass_dense() {
        let rows = [(0, 0, 4_000); 256];
        let mut idx = Flights::new(&rows);
        idx.enabled = true;
        for _ in 0..15 {
            let mut visits = 0;
            idx.visit(5, 5, 20, |_| {
                visits += 1;
                Ok::<_, ()>(())
            })
            .unwrap();
            assert_eq!(visits, rows.len());
        }
        assert!(idx.prepare().is_none());
        assert_eq!(idx.dense.get(), 3);
    }
    #[test]
    fn boundary() {
        assert_eq!(mask(0, 65536), 1);
        assert_eq!(mask(65535, 65537), 3);
        assert_eq!(mask(63 << 16, (64 << 16) + 1), (1 << 63) | 1);
        assert_eq!(mask(0, 64 << 16), u64::MAX);
    }
}
