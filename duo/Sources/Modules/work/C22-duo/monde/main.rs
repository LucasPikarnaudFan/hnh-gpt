// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(dead_code)]
const MAX: usize = 4;
#[path = "../../C22-V2-integration/acteurs.rs"]
mod acteurs;
#[path = "../../C22-V2-integration/histoire.rs"]
mod histoire;
#[path = "../../C22-V2-integration/mission.rs"]
mod mission;
#[path = "ensemble.rs"]
mod monde;
#[path = "../../C22-reprise-19/A4/reprise.rs"]
mod reprise;
use monde::trajet::garde::{Channel, Guard};

fn apply(g: &mut Guard, line: &str) -> Option<bool> {
    let mut x = line.split_ascii_whitespace();
    let kind = x.next()?;
    let c = Channel {
        peer: x.next()?.parse().ok()?,
        session: x.next()?.parse().ok()?,
        epoch: x.next()?.parse().ok()?,
    };
    let seq: u32 = x.next()?.parse().ok()?;
    if x.next().is_some() {
        return None;
    }
    Some(match kind {
        "up" if seq == 0 => g.open(c),
        "seen" => g.presence(c, seq, true),
        "hide" => g.absent(c, seq),
        "down" if seq == 0 => g.down(c),
        _ => return None,
    })
}
fn main() {
    use std::io::{BufRead, Write};
    let slot = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .and_then(Guard::new);
    let Some(mut g) = slot else {
        std::process::exit(2)
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let accepted = line.len() <= 96 && apply(&mut g, &line) == Some(true);
        assert!(!g.saves() && g.progress() == 0);
        println!("{} {}", if accepted { "ok" } else { "refused" }, g.status());
        if std::io::stdout().flush().is_err() {
            break;
        }
    }
}

#[test]
fn duo_no_remote_game_command() {
    let mut g = Guard::new(0).unwrap();
    assert_eq!(apply(&mut g, "up 1 101 2 0"), Some(true));
    for action in [
        "save", "mission", "object", "seat", "goal", "choice", "camera", "advance", "ready",
    ] {
        assert_eq!(apply(&mut g, &format!("{action} 1 101 2 1")), None);
    }
    assert_eq!(apply(&mut g, "seen 1 101 2 1 extra"), None);
    assert_eq!(apply(&mut g, "seen 1 101 2 1"), Some(true));
    assert_eq!(g.seats(), [None; 2]);
    assert_eq!(g.progress(), 0);
    assert!(!g.saves());
}
