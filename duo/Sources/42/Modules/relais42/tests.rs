// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn p(x: f32) -> Pose {
    Pose {
        pos: [x, 2., 3.],
        heading: 0.,
        speed: 2.,
        gait: 1,
        actor: 0,
    }
}
fn pair(local: u8) -> (Duo, Duo) {
    (
        Duo::new(local, 17, 31).unwrap(),
        Duo::new(1 - local, 17, 31).unwrap(),
    )
}
fn send(d: &mut Duo, t: u64, x: f32) -> Frame {
    d.send(Some(p(x)), t).unwrap().unwrap()
}

#[test]
fn duo_roles_and_short_arc_between_independent_clocks() {
    for local in 0..=1 {
        let (mut me, mut peer) = pair(local);
        let mut a = p(0.);
        a.heading = 179f32.to_radians();
        let mut b = p(1.);
        b.heading = (-179f32).to_radians();
        b.speed = 4.;
        b.gait = 2;
        let f = peer.send(Some(a), 10_000_000_000).unwrap().unwrap();
        let g = peer.send(Some(b), 10_000_100_000).unwrap().unwrap();
        me.receive(1 - local, &f, 5_000).unwrap();
        me.receive(1 - local, &g, 125_000).unwrap();
        assert_eq!(me.sample(155_000), None); // no local capture
        send(&mut me, 125_000, 20.);
        let r = me.sample(155_000).unwrap();
        assert_eq!((r.actor, r.pos, r.gait, r.speed), (1, [0.5, 2., 3.], 1, 3.));
        assert!((r.heading.abs().to_degrees() - 180.).abs() < 0.001);
        assert_eq!(me.sample(205_000).unwrap().gait, 2);
    }
}
#[test]
fn duo_jump_stale_pause_and_resume() {
    let (mut me, mut peer) = pair(0);
    send(&mut me, 0, 1.);
    me.receive(1, &send(&mut peer, 0, 2.), 0).unwrap();
    me.receive(1, &send(&mut peer, 100_000, 32.), 100_000)
        .unwrap();
    let r = me.sample(199_999).unwrap();
    assert_eq!((r.pos[0], r.gait, r.speed), (2., 0, 0.));
    assert_eq!(me.sample(200_000).unwrap().pos[0], 32.);
    send(&mut me, 400_000, 1.);
    assert!(me.sample(450_000).is_some());
    assert!(me.sample(450_001).is_none());
    me.receive(1, &send(&mut peer, 510_000, 33.), 510_000)
        .unwrap();
    assert!(me.sample(600_000).is_none());
    assert_eq!(me.sample(610_000).unwrap().pos[0], 33.);
    let hidden = peer.send(None, 650_000).unwrap().unwrap();
    assert!(hidden[36..].iter().all(|v| *v == 0));
    me.receive(1, &hidden, 650_000).unwrap();
    assert!(me.sample(650_000).is_none());
    me.receive(1, &send(&mut peer, 700_000, 33.), 700_000)
        .unwrap();
    send(&mut me, 800_000, 1.);
    assert!(me.sample(800_000).is_some());
    assert_eq!(me.send(None, 800_001), Ok(None));
    assert!(me.sample(800_001).is_none());
}
#[test]
fn duo_rejects_bad_frames_without_refreshing_or_poisoning() {
    let (mut me, mut peer) = pair(1);
    send(&mut me, 0, 1.);
    let f = send(&mut peer, 0, 1.);
    let g = send(&mut peer, 100_000, 3.);
    let h = send(&mut peer, 200_000, 4.);
    assert!(me.receive(1, &f, 0).is_err());
    me.receive(0, &f, 0).unwrap();
    for n in 0..58 {
        assert!(me.receive(0, &g[..n], 50_000).is_err());
    }
    assert!(me.receive(0, &[0; 59], 50_000).is_err());
    for idx in [0, 4, 12, 16, 17, 18, 19, 20, 24, 56, 57] {
        let mut bad = g;
        bad[idx] ^= 0xff;
        assert!(me.receive(0, &bad, 100_000).is_err());
    }
    for k in [0u8, 1, 2, 4] {
        let mut bad = g;
        bad[57] = k;
        assert!(me.receive(0, &bad, 100_000).is_err());
    }
    for idx in [36, 40, 44, 48, 52] {
        let mut bad = g;
        bad[idx..idx + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(me.receive(0, &bad, 100_000).is_err());
    }
    let mut bad = g;
    bad[28..32].fill(0);
    assert!(me.receive(0, &bad, 100_000).is_err());
    me.receive(0, &g, 100_000).unwrap();
    assert!(me.receive(0, &g, 150_000).is_err());
    assert!(me.receive(0, &f, 200_000).is_err());
    send(&mut me, 400_000, 1.);
    assert!(me.receive(0, &h, 460_000).is_err());
    assert!(me.sample(460_000).is_none());
}
#[test]
fn duo_session_change_never_recycles_replays() {
    for (slot, s, e) in [(2, 1, 1), (255, 1, 1), (0, 0, 1), (1, 1, 0)] {
        assert!(Duo::new(slot, s, e).is_err());
    }
    let (mut me, mut peer) = pair(0);
    send(&mut me, 0, 1.);
    let old = send(&mut peer, 0, 2.);
    me.receive(1, &old, 0).unwrap();
    assert!(me.restart(17, 31).is_err());
    assert!(me.sample(100_000).is_some());
    me.disconnect();
    assert!(me.sample(100_000).is_none());
    assert_eq!(me.receive(1, &old, 100_000), Err(Error::Disconnected));
    assert!(me.restart(17, 30).is_err());
    for (s, e) in [(17, 32), (18, 1)] {
        me.restart(s, e).unwrap();
        peer.restart(s, e).unwrap();
        send(&mut me, 0, 1.);
        assert!(me.receive(1, &old, 0).is_err());
        assert!(me.sample(100_000).is_none());
        me.receive(1, &send(&mut peer, 0, 3.), 0).unwrap();
        assert_eq!(me.sample(100_000).unwrap().pos[0], 3.);
    }
    assert!(me.restart(17, 31).is_err());
}
#[test]
fn duo_network_rate_does_not_depend_on_render() {
    let mut base = None;
    for fps in [30u64, 60, 120] {
        for fg in [1, 2, 3, 4] {
            let (mut me, mut other) = pair(0);
            let mut sent = Vec::new();
            for frame in 0..fps * 3 {
                let t = frame * 1_000_000 / fps;
                let x = (t as f32) * 0.000001;
                if let Some(b) = me.send(Some(p(x)), t).unwrap() {
                    sent.push(b);
                    other.receive(0, &b, t + 10_000).unwrap();
                }
                let _ = other.send(Some(p(-1.)), t).unwrap();
                for step in 0..fg {
                    let _ = other.sample(t + 10_000 + step * 1_000_000 / (fps * fg));
                }
            }
            assert_eq!(sent.len(), 90);
            assert_eq!(&sent, base.get_or_insert(sent.clone()));
        }
    }
}
#[test]
fn duo_no_clock_rewind_burst_or_wrap() {
    let mut me = Duo::new(0, 7, 9).unwrap();
    send(&mut me, 0, 1.);
    send(&mut me, 2_066_660, 2.);
    assert_eq!(me.send(Some(p(2.)), 2_066_670), Ok(None));
    assert_eq!(me.send(Some(p(2.)), 2_066_660), Err(Error::Clock));
    assert_eq!(me.send(Some(p(2.)), u64::MAX), Err(Error::Exhausted));
    me.restart(7, 10).unwrap();
    me.link.as_mut().unwrap().seq = u32::MAX;
    assert_eq!(me.send(Some(p(2.)), 0), Err(Error::Exhausted));
}
#[test]
fn duo_local_protagonist_only() {
    let (mut me, _) = pair(1);
    for a in [
        Pose { actor: 1, ..p(1.) },
        Pose { gait: 4, ..p(2.) },
        p(f32::NAN),
        p(f32::INFINITY),
        p(100001.),
    ] {
        assert_eq!(me.send(Some(a), 0), Err(Error::InvalidPose));
    }
    let b = send(&mut me, 0, 100000.);
    assert_eq!(&b[..4], b"CM02");
    assert_eq!(&b[12..16], b"HNHC");
    assert_eq!((b[17], b[18], b[19], b[28], b[57]), (3, 1, 1, 1, 3));
}
#[test]
fn duo_c_abi_lifecycle() {
    use ffi::*;
    use std::ptr::null;
    let a = duo_poses_new(0, 42, 1);
    let b = duo_poses_new(1, 42, 1);
    let mut send_a = [0u8; 58];
    let mut send_b = [0u8; 58];
    let mut out = Pose::default();
    assert!(!a.is_null() && !b.is_null());
    // SAFETY: disjoint buffers, typed handles and exactly one free per handle.
    unsafe {
        assert_eq!(duo_poses_send(a, &p(7.), 0, send_a.as_mut_ptr()), 1);
        assert_eq!(duo_poses_send(b, &p(8.), 0, send_b.as_mut_ptr()), 1);
        assert_eq!(duo_poses_receive(a, 1, send_b.as_ptr(), 57, 0), -1);
        assert_eq!(duo_poses_receive(a, 1, send_b.as_ptr(), 58, 0), 1);
        assert_eq!(duo_poses_sample(a, 100_000, &mut out), 1);
        assert_eq!((out.actor, out.pos[0]), (1, 8.));
        assert_eq!(duo_poses_send(a, null(), 100_000, send_a.as_mut_ptr()), 1);
        assert_eq!(duo_poses_sample(a, 100_000, &mut out), 0);
        duo_poses_disconnect(a);
        assert_eq!(duo_poses_sample(a, 100_000, &mut out), 2);
        assert_eq!(duo_poses_restart(a, 42, 1), -1);
        assert_eq!(duo_poses_restart(a, 42, 2), 1);
        duo_poses_free(a);
        duo_poses_free(b);
    }
}

#[test]
fn live_delay_changes_with_arrivals_and_never_extends_visibility() {
    for slot in 0..=1 {
        for jitter in [0u64, 5_000, 20_000, 32_000] {
            let (mut me, mut peer) = pair(slot);
            let mut last = [0.0f32; 2];
            let mut sum = [0.0f64; 2];
            let mut rms = [0.0f64; 2];
            let mut n = 0;
            let mut sent = 1_000_000u64;
            let mut i = 0;
            let mut arrival = sent + 25_000;
            let mut last_rx = 0;
            for step in 0..=1200 {
                let now = 1_000_000 + step * 10_000;
                if now >= arrival {
                    let wire = send(&mut peer, sent, (sent - 1_000_000) as f32 / 250_000.0);
                    me.receive(1 - slot, &wire, arrival).unwrap();
                    last_rx = arrival;
                    sent += 34_000;
                    i += 1;
                    arrival = sent + 25_000 + jitter * ((i * 17) % 11) / 10;
                }
                let _ = me.send(Some(p(0.0)), now).unwrap();
                if step < 100 {
                    continue;
                }
                let observed = [me.sample(now).unwrap(), me.live(now).unwrap()];
                for k in 0..2 {
                    let x = observed[k].pos[0];
                    assert!(x >= last[k] - 0.0001 && x <= (sent - 1_000_000) as f32 / 250_000.0);
                    sum[k] += (now - 1_000_000) as f64 / 1000.0 - x as f64 * 250.0;
                    if n > 0 {
                        rms[k] += (f64::from(x - last[k]) - 0.04).powi(2);
                    }
                    last[k] = x;
                }
                n += 1;
            }
            assert!(me.live(last_rx + 250_001).is_none());
            me.disconnect();
            assert!(me.live(last_rx + 1).is_none());
            if jitter < 10_000 {
                assert!((sum[0] - sum[1]) / n as f64 > 35.0);
            }
            println!(
                "live slot={slot} jitter_us={jitter} n={n} delay_ms={:.2}->{:.2} step_rms_mm={:.3}->{:.3}",
                sum[0] / n as f64,
                sum[1] / n as f64,
                (rms[0] / (n - 1) as f64).sqrt() * 1000.0,
                (rms[1] / (n - 1) as f64).sqrt() * 1000.0
            );
        }
    }
}

#[test]
fn three_hours_of_opposite_clock_drift() {
    for slot in 0..=1 {
        let (mut me, mut peer) = pair(slot);
        let mut old_fail = 0;
        let mut new_fail = 0;
        let mut frozen = 0;
        for i in 0..317_648u64 {
            let t = i * 34_000;
            let f = send(&mut peer, t, (i % 100) as f32 / 100.);
            let jitter = if i == 0 { 80_000 } else { (i * 31 % 19) * 500 };
            let rx = 2_000_000 + t + jitter + if slot == 0 { t / 8000 } else { 0 }
                - if slot == 1 { t / 8000 } else { 0 };
            let rx = rx.max(2_080_000); // A stream preserves order even after a slow first packet.
            let fixed = 2_080_000 + (t / 1000) * 1000;
            if fixed.saturating_sub(rx) > 100_000 || rx.saturating_sub(fixed) > 250_000 {
                old_fail += 1;
            }
            let _ = me.send(Some(p(0.)), rx).unwrap();
            if me.receive(1 - slot, &f, rx).is_err() {
                new_fail += 1;
            }
            if i >= 4 && me.live(rx).is_none() {
                frozen += 1;
            }
        }
        println!(
            "3h 125ppm slot={slot} old_anchor_rejects={old_fail} live_rejects={new_fail} absent={frozen}"
        );
        assert_eq!((new_fail, frozen), (0, 0));
        assert!(old_fail > 0);
    }
}
