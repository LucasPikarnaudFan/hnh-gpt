// SPDX-License-Identifier: GPL-3.0-or-later
//! Synchronous one-line local control. No sockets or filesystem.
use duo_poses::{Duo, Frame, Pose};
use std::io::{self, BufRead, Write};

#[cfg(windows)]
fn clock() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount64() -> u64;
    }
    // SAFETY: no parameters or borrowed memory.
    format!("clock {}", unsafe { GetTickCount64() })
}
#[cfg(not(windows))]
fn clock() -> String {
    "err clock".to_string()
}

fn frame(s: &str) -> Option<Frame> {
    if !s.is_ascii() || s.len() != 116 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut result = [0; 58];
    for (i, b) in result.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(result)
}

fn command(state: &mut Option<Duo>, line: &str) -> Option<String> {
    let v: Vec<_> = line.split_ascii_whitespace().collect();
    let parts = v.as_slice();
    match *parts {
        ["clock"] => return Some(clock()),
        ["open", local, s, e] => {
            let slot = local.parse().ok()?;
            let session = s.parse().ok()?;
            let epoch = e.parse().ok()?;
            if let Some(d) = state {
                if d.connected() || d.local() != slot {
                    return Some("err Admission".into());
                }
                if let Err(e) = d.restart(session, epoch) {
                    return Some(format!("err {e:?}"));
                }
            } else {
                match Duo::new(slot, session, epoch) {
                    Ok(d) => *state = Some(d),
                    Err(e) => return Some(format!("err {e:?}")),
                }
            }
            return Some("ok".into());
        }
        ["down"] => {
            if let Some(d) = state {
                d.disconnect();
            }
            return Some("ok".into());
        }
        _ => (),
    }
    let Some(d) = state.as_mut() else {
        return Some("err Disconnected".into());
    };
    let status = |r: Result<(), duo_poses::Error>| {
        r.map_or_else(|e| format!("err {e:?}"), |_| "ok".to_string())
    };
    Some(match *parts {
        ["restart", s, e] => status(d.restart(s.parse().ok()?, e.parse().ok()?)),
        ["rx", t, peer, hex] => {
            status(d.receive(peer.parse().ok()?, &frame(hex)?, t.parse().ok()?))
        }
        [mode @ ("sample" | "live"), t] => {
            let now = t.parse().ok()?;
            if !d.connected() {
                "disconnected".into()
            } else if let Some(p) = if mode == "live" {
                d.live(now)
            } else {
                d.sample(now)
            } {
                let [x, y, z] = p.pos;
                format!(
                    "pose {x} {y} {z} {} {} {} {}",
                    p.heading, p.speed, p.gait, p.actor
                )
            } else {
                "remove".into()
            }
        }
        ["tx", t, ref args @ ..] => {
            let capture = match args {
                ["-"] => None,
                [x, y, z, h, s, g] => Some(Pose {
                    pos: [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?],
                    heading: h.parse().ok()?,
                    speed: s.parse().ok()?,
                    gait: g.parse().ok()?,
                    actor: 0,
                }),
                _ => return None,
            };
            match d.send(capture, t.parse().ok()?) {
                Ok(Some(out)) => {
                    use std::fmt::Write as _;
                    let mut line = String::from("frame ");
                    for b in out {
                        write!(&mut line, "{b:02x}").ok()?;
                    }
                    line
                }
                Ok(None) => "none".into(),
                Err(e) => format!("err {e:?}"),
            }
        }
        _ => return None,
    })
}
fn main() -> io::Result<()> {
    let mut state = None;
    let mut out = io::stdout().lock();
    let mut input = io::stdin().lock();
    let mut line = Vec::with_capacity(513);
    loop {
        use std::io::Read;
        line.clear();
        let n = (&mut input).take(513).read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n > 512 {
            if line.last() != Some(&b'\n') {
                input.skip_until(b'\n')?;
            }
            writeln!(out, "err line")?;
        } else if line.is_ascii() {
            let s = std::str::from_utf8(&line).unwrap().trim();
            if s == "quit" {
                writeln!(out, "bye")?;
                out.flush()?;
                break;
            }
            writeln!(
                out,
                "{}",
                command(&mut state, s).unwrap_or_else(|| "err syntax".into())
            )?;
        } else {
            writeln!(out, "err syntax")?;
        }
        out.flush()?;
    }
    Ok(())
}
