//! Optional wake-up for HNH's own input worker. A token contains a timestamp
//! only. The existing sampler remains the only source of input state.
use super::c16_durees::{self, Compteur};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, SyncSender, sync_channel},
};
use std::time::{Duration, Instant};

const QUIET: Duration = Duration::from_millis(2);
static TX: OnceLock<SyncSender<(Instant, u64)>> = OnceLock::new();
static ALLOW: AtomicBool = AtomicBool::new(false);

fn enabled(value: Option<&str>, scripted: bool) -> bool {
    !scripted && value == Some("reactif")
}

pub(super) fn ready() -> bool {
    ALLOW.load(Ordering::Acquire)
}

pub(super) fn sources(physical: bool) {
    if TX.get().is_some() {
        let on = !physical;
        if ALLOW.load(Ordering::Relaxed) != on && ALLOW.swap(on, Ordering::AcqRel) != on {
            super::c16_delivery::invalidate();
        }
    }
}

pub(super) fn wake() {
    if ready() {
        if let Some(tx) = TX.get() {
            // At most one outstanding reminder. Never wait for capacity.
            let _ = tx.try_send((Instant::now(), super::c16_delivery::generation()));
        }
    }
}

pub(super) struct Wake {
    rx: Receiver<(Instant, u64)>,
    early: bool,
    periodic: Option<Instant>,
    measure: bool,
    counter: Compteur,
    sampling: Compteur,
    before_poll: Option<Instant>,
    last_report: Instant,
}

fn channel() -> (SyncSender<(Instant, u64)>, Wake) {
    let (tx, rx) = sync_channel(1);
    (
        tx,
        Wake {
            rx,
            periodic: None,
            early: true,
            measure: false,
            counter: Compteur::new(),
            sampling: Compteur::new(),
            before_poll: None,
            last_report: Instant::now(),
        },
    )
}

pub(super) fn attach() -> Option<Wake> {
    let scripted = std::env::var_os("LARP_INPUT_SCRIPT").is_some();
    let early = enabled(
        std::env::var("HNH_GPT_INPUT_WAKE").ok().as_deref(),
        scripted,
    ) || (super::hnh_vite::on() && !scripted);
    let measure = c16_durees::actif() && !scripted;
    if !early && !measure {
        return None;
    }
    let (tx, mut worker) = channel();
    worker.early = early;
    worker.measure = measure;
    TX.set(tx).ok()?;
    Some(worker)
}

fn remaining(since_last: Duration, ordinary: Duration) -> Duration {
    QUIET.min(ordinary).saturating_sub(since_last)
}

pub(super) fn wait_after_edge(elapsed: Duration, until_regular: Duration) -> Duration {
    let slack = until_regular.saturating_sub(elapsed);
    let floor = remaining(elapsed, until_regular);
    if slack.saturating_sub(floor) < QUIET {
        slack
    } else {
        floor
    }
}

impl Wake {
    pub(super) fn wait(&mut self, ordinary: Duration) {
        let start = Instant::now();
        let early = self.early && ready();
        // An early keyboard poll must not postpone the original periodic poll.
        // Consume an expired deadline once, never replay a backlog.
        let deadline = self
            .periodic
            .take()
            .filter(|_| early)
            .unwrap_or(start + ordinary);
        let budget = deadline.saturating_duration_since(start);
        let event = if early {
            self.rx.recv_timeout(budget).ok()
        } else {
            std::thread::sleep(ordinary);
            None
        };
        if event.is_some() {
            let rest = wait_after_edge(start.elapsed(), budget);
            if !rest.is_zero() {
                std::thread::sleep(rest);
            }
            if Instant::now() < deadline {
                self.periodic = Some(deadline);
            }
        }
        // Drain at most one more pending signal. The hardware state and tap
        // retention are owned only by the existing poll following this wait.
        let pending = self.rx.try_recv().ok();
        let current = super::c16_delivery::generation();
        let live = |&(_, e): &(Instant, u64)| e == current;
        let first = event.filter(live).or(pending.filter(live)).map(|(t, _)| t);
        if self.measure && ready() {
            self.counter.profondeur(usize::from(first.is_some()));
            self.before_poll = Some(Instant::now());
            if let Some(t) = first {
                self.counter.duree(t.elapsed());
            }
        }
    }

    // Only after the input poll. Aggregate latency is from the first accepted
    // notification to worker resumption, not key-to-display or button history.
    pub(super) fn finish_poll(&mut self) {
        if let Some(t) = self.before_poll.take() {
            self.sampling.duree(t.elapsed());
        }
    }
    pub(super) fn report(&mut self) {
        self.finish_poll();
        if self.measure && self.last_report.elapsed() >= Duration::from_secs(30) {
            self.last_report = Instant::now();
            if !self.counter.suffisant() {
                return;
            }
            let b = self.counter.clore();
            let p = self.sampling.clore();
            #[cfg(not(test))]
            tracing::info!(
                early=self.early, n=b.n_durees, total_ns=?b.somme_ns, peak_ns=?b.max_ns,
                polls=b.n_profondeurs, pending=?b.somme_profondeurs, max_pending=?b.max_profondeur,
                bins=?b.hist_ns, saturated=b.sature || p.sature,
                poll_n=p.n_durees, poll_ns=?p.somme_ns, poll_max_ns=?p.max_ns, poll_bins=?p.hist_ns, "hnh c16 notification aggregate"
            );
            #[cfg(test)]
            let _ = (b, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_by_default_and_for_scripts() {
        for v in [None, Some(""), Some("1"), Some("0"), Some("reactive")] {
            assert!(!enabled(v, false));
        }
        assert!(!enabled(Some("reactif"), true));
        assert!(enabled(Some("reactif"), false));
    }
    #[test]
    fn extra_wakes_preserve_periodic_sampling() {
        let d = Duration::from_micros;
        assert_eq!(wait_after_edge(d(200), d(8000)), d(1800));
        assert_eq!(wait_after_edge(d(6000), d(8000)), d(0));
        assert_eq!(wait_after_edge(d(6001), d(8000)), d(1999));
        assert_eq!(wait_after_edge(d(1), d(1500)), d(1499));
        assert_eq!(wait_after_edge(d(9000), d(8000)), d(0));
        for t in 0..8000 {
            let end = d(t) + wait_after_edge(d(t), d(8000));
            assert!(end == d(8000) || (d(2000)..=d(6000)).contains(&end));
        }
    }
    #[test]
    fn bounds_never_extend_the_period() {
        for normal in [0u64, 500, 2000, 8000] {
            for at in 0..=normal {
                let elapsed = Duration::from_micros(at);
                let period = Duration::from_micros(normal);
                let next = elapsed + remaining(elapsed, period);
                assert!(next <= period);
                assert_eq!(next, elapsed.max(QUIET.min(period)));
            }
        }
        assert_eq!(
            remaining(Duration::from_secs(2), Duration::from_millis(8)),
            Duration::ZERO
        );
    }
    #[test]
    fn burst_is_one_request_and_next_wake_survives() {
        let (tx, mut w) = channel();
        let base = (Instant::now(), super::super::c16_delivery::generation());
        tx.try_send(base).unwrap();
        for _ in 0..8000 {
            assert!(tx.try_send(base).is_err());
        }
        w.wait(Duration::ZERO);
        assert!(w.rx.try_recv().is_err());
        tx.try_send(base).unwrap();
        assert_eq!(w.rx.try_recv(), Ok(base));
    }
    /// These tests set the one shared `ALLOW`: never two at once.
    static SEUL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[test]
    fn only_a_signal_is_measured() {
        let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, mut w) = channel();
        ALLOW.store(true, Ordering::Release);
        w.measure = true;
        w.early = false;
        w.wait(Duration::ZERO);
        w.report();
        tx.try_send((Instant::now(), super::super::c16_delivery::generation()))
            .unwrap();
        w.wait(Duration::ZERO);
        w.report();
        ALLOW.store(false, Ordering::Release);
        w.last_report = Instant::now() - Duration::from_secs(31);
        w.report();
        let b = w.counter.clore();
        assert_eq!(b.n_profondeurs, 2);
        assert_eq!(b.n_durees, 1);
        assert_eq!(b.somme_profondeurs, 1);
        assert_eq!(w.sampling.clore().n_durees, 2);
    }
    #[test]
    fn stale_notification_is_not_measured() {
        let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, mut w) = channel();
        ALLOW.store(true, Ordering::Release);
        w.measure = true;
        w.early = false;
        tx.try_send((
            Instant::now(),
            super::super::c16_delivery::generation().wrapping_sub(1),
        ))
        .unwrap();
        w.wait(Duration::ZERO);
        ALLOW.store(false, Ordering::Release);
        assert_eq!(w.counter.clore().n_durees, 0);
    }
    #[test]
    fn idle_does_not_invent_an_input() {
        let (_tx, mut w) = channel();
        w.wait(Duration::ZERO);
        assert!(w.rx.try_recv().is_err());
    }
}
