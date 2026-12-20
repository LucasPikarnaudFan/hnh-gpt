// SPDX-License-Identifier: GPL-3.0-or-later
//! Index of a *single* immutable set of outstanding PC writes. Never retains
//! a resource, a handle or even a numeric owner beyond this submission.
//! Source order of copies, barriers and waits is not changed.
use std::cell::{Cell,OnceCell};
use std::sync::atomic::{AtomicU64,Ordering::Relaxed};

type Row=(usize,usize,usize); // owner, start, end. Owner 0 is a real read-back.
const MIN:usize=96;
const MAX:usize=8192;
const WARM:usize=48;
static BUILT:AtomicU64=AtomicU64::new(0);
static LOOKUPS:AtomicU64=AtomicU64::new(0);
static SPANS:AtomicU64=AtomicU64::new(0);
pub(super) fn stats()->[u64;3]{
    [BUILT.swap(0,Relaxed),LOOKUPS.swap(0,Relaxed),SPANS.swap(0,Relaxed)]
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Hit { Empty, One(usize), Many }

#[derive(Clone,Copy)]
struct Prefix {
    start:usize,
    owner:usize,
    end:usize,
    second:usize,
}
fn build(rows:&[Row])->Vec<Prefix>{
    let mut index:Vec<_>=rows.iter().map(|&(owner,start,end)|Prefix{start,owner,end,second:0}).collect();
    index.sort_unstable_by_key(|r|r.start);
    let mut best=0;
    let mut end=0;
    let mut second=0;
    for r in &mut index {
        // Keep the longest end and the longest end belonging to any
        // different owner. Repeated copies by one owner are not a conflict.
        if r.owner==best {
            end=end.max(r.end);
        } else if r.end>end {
            second=end;
            best=r.owner;
            end=r.end;
        } else {
            second=second.max(r.end);
        }
        r.owner=best;
        r.end=end;
        r.second=second;
    }
    index
}
#[inline]
fn lookup(index:&[Prefix],from:usize,to:usize)->Hit{
    // All starts strictly below 'to' are in this prefix. An end exactly
    // equal to 'from' does not overlap. Preserve these two comparisons
    // literally, even for an empty query supplied by an earlier stage.
    let boundary=index.partition_point(|p| p.start<to);
    if boundary==0 {return Hit::Empty}
    let r=&index[boundary-1];
    if r.end<=from {Hit::Empty}
    else if r.second>from {Hit::Many}
    else {Hit::One(r.owner)}
}

pub(super) struct Owners<'a>{
    rows:&'a [Row],
    enabled:bool,
    calls:Cell<usize>,
    index:OnceCell<Vec<Prefix>>,
}
impl<'a> Owners<'a>{
    pub(super) fn new(rows:&'a [Row],active:bool)->Self{
        Self {rows,enabled:active&&(MIN..=MAX).contains(&rows.len()),calls:Cell::new(0),index:OnceCell::new()}
    }
    #[inline]
    fn fast(&self,from:usize,to:usize)->Option<Hit>{
        if !self.enabled{return None}
        let calls=self.calls.get();
        if calls<WARM{return None}
        self.calls.set(calls.saturating_add(1));
        let index=self.index.get_or_init(||build(self.rows));
        Some(lookup(index,from,to))
    }
    #[inline]
    pub(super) fn one(&self,from:usize,to:usize)->Option<usize>{
        if let Some(hit)=self.fast(from,to){
            return match hit {Hit::One(owner)=>Some(owner),_=>None}
        }
        let mut first=None;
        for &(owner,a,b) in self.rows {
            if a<to&&from<b {
                if let Some(o)=first { if o!=owner {return None} }
                else {first=Some(owner)}
            }
        }
        // Count only full scans. Early conflicts already win with a linear
        // walk, even in a large snapshot with thousands of queries.
        if self.enabled {self.calls.set(self.calls.get()+1);}
        first
    }
    #[inline]
    pub(super) fn other(&self,owner:usize,from:usize,to:usize)->bool{
        if let Some(hit)=self.fast(from,to) {
            return match hit {Hit::One(o)=>o!=owner,Hit::Many=>true,Hit::Empty=>false}
        }
        if self.rows.iter().any(|&(o,a,b)|o!=owner&&a<to&&from<b){return true}
        if self.enabled {self.calls.set(self.calls.get()+1);}
        false
    }
}
impl Drop for Owners<'_>{
    fn drop(&mut self){
        if self.index.get().is_some(){
            BUILT.fetch_add(1,Relaxed);
            SPANS.fetch_add(self.rows.len() as u64,Relaxed);
            LOOKUPS.fetch_add(self.calls.get().saturating_sub(WARM) as u64,Relaxed);
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn check(rows:&[Row],queries:&[(usize,usize)]) {
        let r=Owners::new(rows,true);
        let original=Owners::new(rows,false);
        for &(from,to) in queries {
            assert_eq!(r.one(from,to),original.one(from,to));
            for owner in [0,1,3,7,usize::MAX]{
                assert_eq!(r.other(owner,from,to),original.other(owner,from,to));
            }
        }
        assert!(original.index.get().is_none());
        if !(MIN..=MAX).contains(&rows.len()){assert!(r.index.get().is_none())}
        else {
            // Force construction even on artificially overlapping sets.
            for _ in 0..=WARM {assert!(!r.other(0,usize::MAX,usize::MAX));}
            assert!(r.index.get().is_some());
            for &(a,b) in queries {assert_eq!(r.one(a,b),original.one(a,b));}
        }
    }
    #[test]
    fn early_conflicts_stay_linear(){
        let rows:Vec<_>=(0..2048).map(|i|(i%2,0,50)).collect();
        let idx=Owners::new(&rows,true);
        for _ in 0..2048 {assert_eq!(idx.one(1,2),None);assert!(idx.other(0,1,2));}
        assert!(idx.index.get().is_none());
    }
    #[test]
    fn different_owners_equal_ends_and_readback(){
        let mut rows=vec![(0,1,8),(3,4,8),(3,6,9),(3,11,15),(3,11,15),(7,15,16),(usize::MAX,17,usize::MAX)];
        rows.resize(MIN,(3,6,9));
        let mut queries:Vec<_>=(0..23).flat_map(|i|(0..23).map(move|j|(i,j))).collect();
        queries.extend([(0,usize::MAX),(usize::MAX-1,usize::MAX),(usize::MAX,usize::MAX)]);
        check(&rows,&queries);
        rows.reverse();
        check(&rows,&queries);
    }
    #[test]
    fn sparse_overlap_and_threshold_equivalence(){
        let mut seed=1001_u64;
        let mut next=|| {seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);(seed>>20) as usize};
        for n in [0,1,MIN-1,MIN,257,1024,MAX,MAX+1]{
            let mut rows=Vec::new();
            for _ in 0..n {let s=next()%65536;rows.push((next()%8,s,s+next()%128));}
            let q:Vec<_>=(0..1000).map(|_|{let a=next()%70000;(a,a+next()%96)}).collect();
            check(&rows,&q);
        }
    }
    #[test]
    fn no_reuse_across_submissions(){
        for owner in [1,9,0,1]{
            let rows=vec![(owner,0,40);128];
            let idx=Owners::new(&rows,true);
            for _ in 0..WARM {assert_eq!(idx.one(1,2),Some(owner))}
            assert!(idx.index.get().is_none());
            assert!(!idx.other(owner,0,1));
            assert_eq!(idx.one(40,41),None);
        }
    }
}
