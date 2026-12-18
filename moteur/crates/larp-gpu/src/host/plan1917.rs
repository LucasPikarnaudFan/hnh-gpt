//! HNH lab, no game input. Only the test target may export this fixture.
use super::copy_stream::{prepare, Upload};

fn fixture(i: usize) -> Upload {
    let patch = i >= 2048;
    let shift = usize::from(i < 128 && i % 2 == 1) * 64;
    let at = if patch { ((i-2048)*3%2048)*512+128 } else { i*512-shift };
    Upload {
        to: 1, from: 2, at: at as u64,
        offset: (i * 512 - shift) as u64,
        len: if patch {128} else {448}, class: 1,
    }
}

#[test]
fn gpt1917_transfer_fixture() {
    let mut spans = Vec::new();
    prepare(3072, fixture).emit(fixture, |_, dst, src, size| spans.push((src, dst, size)));
    spans.sort_unstable_by_key(|r| r.1);
    let extent = 3072*512;
    let mut expected = vec![None;extent];
    let mut got = vec![None;extent];
    for i in 0..3072 {
        let c = fixture(i);
        for j in 0..c.len { expected[(c.at+j) as usize] = Some(c.offset+j); }
    }
    for &(src, dst, size) in &spans {
        assert_eq!((src | dst | size) % 4, 0);
        assert!(size>0 && src+size<=extent as u64);
        for j in 0..size {
            assert!(got[(dst+j) as usize].replace(src+j).is_none());
        }
    }
    if let Some(i)=got.iter().zip(&expected).position(|(a,b)|a!=b) {
        panic!("source mismatch at byte {i}");
    }
    if std::env::var("HNH_SYNTHETIC_1917").as_deref()==Ok("1") {
        println!("\nHNH_PLAN {}",spans.len());
        for (src,dst,size) in spans { println!("HNH_REGION {src} {dst} {size}"); }
    }
}
