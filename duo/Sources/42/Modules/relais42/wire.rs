//! (HNH build) The coop's step B (task 131, `C:\GTA6-PC\journal\equipes\coop.md`,
//! the plan of step B): the packets the PCs of the house exchange, and how
//! a packet received is checked before anything of it is kept.
//!
//! UDP, little-endian, one fixed size per kind, behind a header of 16
//! bytes: `HNHC`, the version (1), the kind, the sender's place, the place
//! the packet is about, the party's code (six digits) and the host's
//! session (a number it draws at its start).
//!
//! | kind | bytes | sent by | what |
//! |---|---|---|---|
//! | 1 hello | 33 | a PC that joins | "I am here", with its name |
//! | 2 welcome | 33 | the host | the place it gives, its name, its session |
//! | 3 state | 46 | everyone | a player's state, 30 times a second |
//! | 4 name | 33 | everyone | a player's name, once a second (it keeps the link) |
//! | 5 bye | 16 | everyone | the end of a session; from the host, a player gone |
//! | 6 refusal | 17 | the host | why a hello or a packet is refused |
//!
//! Place 0 is the host's; the host gives the others theirs (1 to 7), and
//! passes on to each what the others send (from 0, about the sender).
//!
//! Nothing received is ever run: a packet is only copied into numbers and
//! a name of printable ASCII, each checked (its size, version, kind, places,
//! code, and the bounds of every number); anything else is refused and
//! counted. Only the PCs of the house are heard ([`of_the_house`]).
//!
//! This file uses the standard library only, so that it is tried on its
//! own as well as in the crate.

use std::net::IpAddr;

/// The first four bytes of every packet.
pub(super) const MAGIC: [u8; 4] = *b"HNHC";
/// The packets' version: a PC of another version is refused.
pub(super) const VERSION: u8 = 1;
/// The header's size.
pub(super) const HEADER: usize = 16;
/// The longest name, in bytes (printable ASCII).
pub(super) const NAME_MOST: usize = 16;
/// The size of a hello, a welcome and a name.
pub(super) const NAMED: usize = HEADER + 1 + NAME_MOST;
/// The size of a state.
pub(super) const STATE: usize = HEADER + 30;
/// The size of a bye.
pub(super) const BYE: usize = HEADER;
/// The size of a refusal.
pub(super) const REFUSAL: usize = HEADER + 1;
/// The longest packet: anything longer is refused.
pub(super) const LONGEST: usize = STATE;
/// The most players a party can have, the host counted (places 0 to 7).
pub(super) const MOST_PLAYERS: usize = 8;
/// The host's place.
pub(super) const HOST: u8 = 0;
/// No place yet: a hello's places.
pub(super) const NO_PLACE: u8 = 0xFF;
/// The highest code (six digits).
pub(super) const CODE_MOST: u32 = 999_999;
/// A state's bounds: metres across the ground, metres up or down, the
/// heading's radians, metres a second.
const FLAT_MOST_M: f32 = 100_000.0;
const HEIGHT_MOST_M: f32 = 10_000.0;
const HEADING_MOST: f32 = 7.0;
const SPEED_MOST: f32 = 100.0;
/// A state's flags: on foot (in no seat); in play (out of pauses, menus
/// and the map).
pub(super) const FOOT: u8 = 1;
pub(super) const PLAY: u8 = 2;
const FLAGS: u8 = FOOT | PLAY;
/// The highest gait: 0 still, 1 a walk, 2 a run, 3 a sprint.
pub(super) const GAIT_MOST: u8 = 3;

/// A packet's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Hello,
    Welcome,
    State,
    Name,
    Bye,
    Refusal,
}

impl Kind {
    const ALL: [Kind; 6] = [
        Kind::Hello,
        Kind::Welcome,
        Kind::State,
        Kind::Name,
        Kind::Bye,
        Kind::Refusal,
    ];

    pub fn byte(self) -> u8 {
        match self {
            Kind::Hello => 1,
            Kind::Welcome => 2,
            Kind::State => 3,
            Kind::Name => 4,
            Kind::Bye => 5,
            Kind::Refusal => 6,
        }
    }

    fn of(byte: u8) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.byte() == byte)
    }

    /// Its exact size.
    pub fn size(self) -> usize {
        match self {
            Kind::Hello | Kind::Welcome | Kind::Name => NAMED,
            Kind::State => STATE,
            Kind::Bye => BYE,
            Kind::Refusal => REFUSAL,
        }
    }
}

/// A player's name: 1 to 16 bytes of printable ASCII.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Name {
    len: u8,
    bytes: [u8; NAME_MOST],
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl Name {
    /// The name of a player not yet known.
    pub const UNKNOWN: Name = Name {
        len: 1,
        bytes: [b'?', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    };

    /// A name from any text (a setting): blanks trimmed, the French
    /// letters with an accent without it, any other character that is not
    /// printable ASCII made `_`, cut at 16 bytes; `default` if nothing is
    /// left.
    pub fn from_text(text: &str, default: &str) -> Name {
        let mut name = Name {
            len: 0,
            bytes: [0; NAME_MOST],
        };
        for c in text.trim().chars() {
            if usize::from(name.len) == NAME_MOST {
                break;
            }
            name.bytes[usize::from(name.len)] = plain(c);
            name.len += 1;
        }
        // No blank at the end once cut.
        while name.len > 0 && name.bytes[usize::from(name.len) - 1] == b' ' {
            name.len -= 1;
            name.bytes[usize::from(name.len)] = 0;
        }
        if name.len == 0 && !default.is_empty() {
            Name::from_text(default, "")
        } else {
            name
        }
    }

    pub fn as_str(&self) -> &str {
        // Printable ASCII only (`from_text`, `check`): always UTF-8.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or("?")
    }

    /// The name as one word of a line: blanks and `=` made `_`.
    pub fn word(&self) -> String {
        self.as_str()
            .chars()
            .map(|c| if c == ' ' || c == '=' { '_' } else { c })
            .collect()
    }

    /// A name received: `len` then 16 bytes; `None` unless 1 to 16 bytes
    /// of printable ASCII followed by zeros.
    fn check(len: u8, bytes: &[u8]) -> Result<Name, Refused> {
        let n = usize::from(len);
        if !(1..=NAME_MOST).contains(&n) || bytes.len() != NAME_MOST {
            return Err(Refused::Name);
        }
        if !bytes[..n].iter().all(|b| (0x20..=0x7E).contains(b)) {
            return Err(Refused::Name);
        }
        if bytes[n..].iter().any(|&b| b != 0) {
            return Err(Refused::Name);
        }
        let mut name = Name {
            len,
            bytes: [0; NAME_MOST],
        };
        name.bytes.copy_from_slice(bytes);
        Ok(name)
    }
}

/// `c` as one byte of printable ASCII: itself, the letter under a French
/// accent, or `_`.
fn plain(c: char) -> u8 {
    if (' '..='~').contains(&c) {
        return c as u8;
    }
    let letter = match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'À' | 'Â' | 'Ä' | 'Á' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'î' | 'ï' | 'í' => 'i',
        'Î' | 'Ï' | 'Í' => 'I',
        'ô' | 'ö' | 'ó' => 'o',
        'Ô' | 'Ö' | 'Ó' => 'O',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'Ù' | 'Û' | 'Ü' | 'Ú' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ÿ' => 'y',
        _ => '_',
    };
    letter as u8
}

/// A player's state, as sent 30 times a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct State {
    /// Its number, one more each state the sender sends.
    pub seq: u32,
    /// When the sender read it: milliseconds on the sender's clock (since
    /// its module started).
    pub t_ms: u32,
    /// Metres, in the world (the cells counted in).
    pub pos: [f32; 3],
    /// The direction faced, radians (the title's heading).
    pub heading: f32,
    /// Metres a second, across the ground.
    pub speed: f32,
    /// 0 still, 1 a walk, 2 a run, 3 a sprint.
    pub gait: u8,
    /// [`FOOT`], [`PLAY`].
    pub flags: u8,
}

/// Why the host refuses: a hello with another code, a party full, a
/// packet of a session that is not (or no longer) its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    Code,
    Full,
    Session,
}

impl Why {
    fn byte(self) -> u8 {
        match self {
            Why::Code => 1,
            Why::Full => 2,
            Why::Session => 3,
        }
    }

    fn of(byte: u8) -> Option<Why> {
        [Why::Code, Why::Full, Why::Session]
            .into_iter()
            .find(|w| w.byte() == byte)
    }

    pub fn word(self) -> &'static str {
        match self {
            Why::Code => "code",
            Why::Full => "plein",
            Why::Session => "session",
        }
    }
}

/// What a packet carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Body {
    Hello(Name),
    Welcome(Name),
    State(State),
    Name(Name),
    Bye,
    Refusal(Why),
}

/// A packet: its header (but the kind, its body's) and its body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Packet {
    /// The sender's place ([`NO_PLACE`] in a hello).
    pub from: u8,
    /// The place it is about: the sender's, the place a welcome gives, or
    /// the player the host passes on.
    pub about: u8,
    pub code: u32,
    /// The host's session (0 in a hello).
    pub session: u32,
    pub body: Body,
}

impl Packet {
    pub fn kind(&self) -> Kind {
        match self.body {
            Body::Hello(_) => Kind::Hello,
            Body::Welcome(_) => Kind::Welcome,
            Body::State(_) => Kind::State,
            Body::Name(_) => Kind::Name,
            Body::Bye => Kind::Bye,
            Body::Refusal(_) => Kind::Refusal,
        }
    }
}

/// Why a packet received is not kept (each counted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// Shorter than a header.
    Short,
    /// Longer than the longest packet.
    Long,
    /// Not `HNHC`.
    Magic,
    Version,
    Kind,
    /// Not the size of its kind.
    Size,
    /// A place out of the party, or not the sender's.
    Place,
    /// Not the party's code, or more than six digits.
    Code,
    /// A number not finite or out of its bounds, a gait, flags or a reason
    /// unknown.
    Value,
    Name,
    /// From an address not of the house.
    Address,
    /// From a PC not in the party (but a hello).
    Stranger,
    /// Of another session than the host's.
    Session,
    /// A kind this side never takes (a welcome to the host...).
    Unexpected,
    /// A state no later than one kept.
    Old,
}

impl Refused {
    pub const ALL: [Refused; 15] = [
        Refused::Short,
        Refused::Long,
        Refused::Magic,
        Refused::Version,
        Refused::Kind,
        Refused::Size,
        Refused::Place,
        Refused::Code,
        Refused::Value,
        Refused::Name,
        Refused::Address,
        Refused::Stranger,
        Refused::Session,
        Refused::Unexpected,
        Refused::Old,
    ];

    pub fn index(self) -> usize {
        Refused::ALL.iter().position(|&r| r == self).unwrap_or(0)
    }

    pub fn word(self) -> &'static str {
        match self {
            Refused::Short => "court",
            Refused::Long => "long",
            Refused::Magic => "marque",
            Refused::Version => "version",
            Refused::Kind => "genre",
            Refused::Size => "taille",
            Refused::Place => "place",
            Refused::Code => "code",
            Refused::Value => "valeur",
            Refused::Name => "nom",
            Refused::Address => "adresse",
            Refused::Stranger => "inconnu",
            Refused::Session => "session",
            Refused::Unexpected => "inattendu",
            Refused::Old => "vieux",
        }
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The packet `b` holds, every field checked; why not, if not.
pub(super) fn decode(b: &[u8]) -> Result<Packet, Refused> {
    if b.len() < HEADER {
        return Err(Refused::Short);
    }
    if b.len() > LONGEST {
        return Err(Refused::Long);
    }
    if b[..4] != MAGIC {
        return Err(Refused::Magic);
    }
    if b[4] != VERSION {
        return Err(Refused::Version);
    }
    let kind = Kind::of(b[5]).ok_or(Refused::Kind)?;
    if b.len() != kind.size() {
        return Err(Refused::Size);
    }
    let (from, about, code, session) = (b[6], b[7], u32_at(b, 8), u32_at(b, 12));
    if code > CODE_MOST {
        return Err(Refused::Code);
    }
    let in_party = |p: u8| usize::from(p) < MOST_PLAYERS;
    let places_hold = match kind {
        // Not yet in the party: no place, no session.
        Kind::Hello => from == NO_PLACE && about == NO_PLACE && session == 0,
        _ => in_party(from) && in_party(about),
    };
    if !places_hold {
        return Err(Refused::Place);
    }
    let body = match kind {
        Kind::Hello => Body::Hello(Name::check(b[16], &b[17..NAMED])?),
        Kind::Welcome => Body::Welcome(Name::check(b[16], &b[17..NAMED])?),
        Kind::Name => Body::Name(Name::check(b[16], &b[17..NAMED])?),
        Kind::Bye => Body::Bye,
        Kind::Refusal => Body::Refusal(Why::of(b[16]).ok_or(Refused::Value)?),
        Kind::State => {
            let s = State {
                seq: u32_at(b, 16),
                t_ms: u32_at(b, 20),
                pos: [f32_at(b, 24), f32_at(b, 28), f32_at(b, 32)],
                heading: f32_at(b, 36),
                speed: f32_at(b, 40),
                gait: b[44],
                flags: b[45],
            };
            if !state_holds(&s) {
                return Err(Refused::Value);
            }
            Body::State(s)
        }
    };
    Ok(Packet {
        from,
        about,
        code,
        session,
        body,
    })
}

/// Every number of `s` finite and within its bounds, its gait and flags
/// known.
pub(super) fn state_holds(s: &State) -> bool {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    within(s.pos[0], FLAT_MOST_M)
        && within(s.pos[1], FLAT_MOST_M)
        && within(s.pos[2], HEIGHT_MOST_M)
        && within(s.heading, HEADING_MOST)
        && within(s.speed, SPEED_MOST)
        && s.speed >= 0.0
        && s.gait <= GAIT_MOST
        && s.flags & !FLAGS == 0
}

/// Writes `p` into `out`: its size. Its numbers are sent as they are (a
/// state that does not hold is refused at the other end).
pub(super) fn encode(p: &Packet, out: &mut [u8; LONGEST]) -> usize {
    let kind = p.kind();
    out.fill(0);
    out[..4].copy_from_slice(&MAGIC);
    out[4] = VERSION;
    out[5] = kind.byte();
    out[6] = p.from;
    out[7] = p.about;
    out[8..12].copy_from_slice(&p.code.to_le_bytes());
    out[12..16].copy_from_slice(&p.session.to_le_bytes());
    match p.body {
        Body::Hello(n) | Body::Welcome(n) | Body::Name(n) => {
            out[16] = n.len;
            out[17..NAMED].copy_from_slice(&n.bytes);
        }
        Body::State(s) => {
            out[16..20].copy_from_slice(&s.seq.to_le_bytes());
            out[20..24].copy_from_slice(&s.t_ms.to_le_bytes());
            for (i, v) in s.pos.iter().enumerate() {
                out[24 + 4 * i..28 + 4 * i].copy_from_slice(&v.to_le_bytes());
            }
            out[36..40].copy_from_slice(&s.heading.to_le_bytes());
            out[40..44].copy_from_slice(&s.speed.to_le_bytes());
            out[44] = s.gait;
            out[45] = s.flags;
        }
        Body::Bye => {}
        Body::Refusal(w) => out[16] = w.byte(),
    }
    kind.size()
}

/// An address of the house: a private network's (10.x, 172.16 to 31.x,
/// 192.168.x), this PC's own (127.x) or a cable's between two PCs
/// (169.254.x). Any other (the Internet's, IPv6's) is refused.
pub(super) fn of_the_house(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn state() -> State {
        State {
            seq: 7,
            t_ms: 12_345,
            pos: [-1234.5, 678.25, 31.0],
            heading: 1.25,
            speed: 4.5,
            gait: 2,
            flags: FOOT | PLAY,
        }
    }

    fn packet(body: Body) -> Packet {
        let (from, about, session) = if matches!(body, Body::Hello(_)) {
            (NO_PLACE, NO_PLACE, 0)
        } else {
            (HOST, 1, 0xDEAD_BEEF)
        };
        Packet {
            from,
            about,
            code: 123_456,
            session,
            body,
        }
    }

    fn bytes(p: &Packet) -> Vec<u8> {
        let mut out = [0u8; LONGEST];
        let n = encode(p, &mut out);
        out[..n].to_vec()
    }

    #[test]
    fn every_kind_goes_and_comes_back_whole() {
        let name = Name::from_text("Joueur 2", "joueur");
        for body in [
            Body::Hello(name),
            Body::Welcome(name),
            Body::State(state()),
            Body::Name(name),
            Body::Bye,
            Body::Refusal(Why::Code),
            Body::Refusal(Why::Full),
            Body::Refusal(Why::Session),
        ] {
            let p = packet(body);
            let b = bytes(&p);
            assert_eq!(b.len(), p.kind().size());
            assert_eq!(decode(&b), Ok(p), "{body:?}");
        }
        // The sizes of the plan: about 40 bytes a state.
        assert_eq!((NAMED, STATE, BYE, REFUSAL), (33, 46, 16, 17));
    }

    #[test]
    fn a_packet_too_short_too_long_or_of_another_size_is_refused() {
        let b = bytes(&packet(Body::State(state())));
        assert_eq!(decode(&[]), Err(Refused::Short));
        assert_eq!(decode(&b[..HEADER - 1]), Err(Refused::Short));
        let mut long = b.clone();
        long.push(0);
        assert_eq!(decode(&long), Err(Refused::Long));
        assert_eq!(decode(&vec![0u8; 1500]), Err(Refused::Long));
        assert_eq!(decode(&b[..STATE - 1]), Err(Refused::Size));
        // A bye of the size of a name.
        let mut bye = bytes(&packet(Body::Bye));
        bye.resize(NAMED, 0);
        assert_eq!(decode(&bye), Err(Refused::Size));
    }

    #[test]
    fn a_wrong_magic_version_kind_code_or_place_is_refused() {
        let good = bytes(&packet(Body::State(state())));
        let with = |at: usize, v: u8| {
            let mut b = good.clone();
            b[at] = v;
            decode(&b)
        };
        assert_eq!(with(0, b'X'), Err(Refused::Magic));
        assert_eq!(with(4, 2), Err(Refused::Version));
        assert_eq!(with(4, 0), Err(Refused::Version));
        assert_eq!(with(5, 0), Err(Refused::Kind));
        assert_eq!(with(5, 7), Err(Refused::Kind));
        assert_eq!(with(6, 8), Err(Refused::Place));
        assert_eq!(with(7, NO_PLACE), Err(Refused::Place));
        // A code over six digits.
        let mut b = good.clone();
        b[8..12].copy_from_slice(&1_000_000u32.to_le_bytes());
        assert_eq!(decode(&b), Err(Refused::Code));
        // A hello with a place or a session.
        let hello = bytes(&packet(Body::Hello(Name::from_text("a", ""))));
        let mut h = hello.clone();
        h[6] = 1;
        assert_eq!(decode(&h), Err(Refused::Place));
        let mut h = hello;
        h[12] = 1;
        assert_eq!(decode(&h), Err(Refused::Place));
    }

    #[test]
    fn a_state_out_of_its_bounds_is_refused() {
        for bad in [
            State {
                pos: [f32::NAN, 0.0, 0.0],
                ..state()
            },
            State {
                pos: [0.0, f32::INFINITY, 0.0],
                ..state()
            },
            State {
                pos: [100_001.0, 0.0, 0.0],
                ..state()
            },
            State {
                pos: [0.0, 0.0, -10_001.0],
                ..state()
            },
            State {
                heading: f32::NAN,
                ..state()
            },
            State {
                heading: 8.0,
                ..state()
            },
            State {
                speed: -0.5,
                ..state()
            },
            State {
                speed: 1.0e9,
                ..state()
            },
            State { gait: 4, ..state() },
            State {
                flags: 4,
                ..state()
            },
            State {
                flags: 0x80 | FOOT,
                ..state()
            },
        ] {
            assert_eq!(
                decode(&bytes(&packet(Body::State(bad)))),
                Err(Refused::Value),
                "{bad:?}"
            );
        }
        let mut b = bytes(&packet(Body::Refusal(Why::Code)));
        b[16] = 9;
        assert_eq!(decode(&b), Err(Refused::Value));
    }

    #[test]
    fn a_name_is_printable_ascii_of_1_to_16_bytes() {
        let good = bytes(&packet(Body::Name(Name::from_text("abc", ""))));
        let with = |at: usize, v: u8| {
            let mut b = good.clone();
            b[at] = v;
            decode(&b)
        };
        assert_eq!(with(16, 0), Err(Refused::Name));
        assert_eq!(with(16, 17), Err(Refused::Name));
        // A control character, a byte past ASCII, a byte after the name.
        assert_eq!(with(17, b'\n'), Err(Refused::Name));
        assert_eq!(with(18, 0xC3), Err(Refused::Name));
        assert_eq!(with(20, b'x'), Err(Refused::Name));
        // From a setting: accents dropped, the rest made `_`, cut at 16.
        assert_eq!(Name::from_text("  Léo  ", "x").as_str(), "Leo");
        assert_eq!(Name::from_text("Ça va\tbien?", "x").as_str(), "Ca va_bien?");
        assert_eq!(Name::from_text("日本", "x").as_str(), "__");
        assert_eq!(
            Name::from_text("un nom bien trop long", "x").as_str(),
            "un nom bien trop"
        );
        assert_eq!(
            Name::from_text("un nom bien tro long", "x").as_str(),
            "un nom bien tro"
        );
        assert_eq!(Name::from_text("   ", "joueur").as_str(), "joueur");
        assert_eq!(Name::UNKNOWN.as_str(), "?");
    }

    #[test]
    fn only_the_house_is_heard() {
        for ip in [
            "192.168.1.20",
            "10.0.0.5",
            "172.16.0.1",
            "172.31.255.254",
            "127.0.0.1",
            "169.254.10.2",
        ] {
            assert!(of_the_house(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "172.32.0.1",
            "172.15.0.1",
            "100.64.0.1",
            "26.10.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
        ] {
            assert!(!of_the_house(ip.parse().unwrap()), "{ip}");
        }
        assert!(!of_the_house(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(!of_the_house(IpAddr::V6(
            Ipv4Addr::new(192, 168, 1, 2).to_ipv6_mapped()
        )));
    }

    #[test]
    fn noise_is_refused_and_never_panics() {
        // A small generator of ours (no crate): every length up to 64, many
        // contents, and every one-byte change of a good packet.
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut kept = 0;
        for n in 0..=64usize {
            for _ in 0..200 {
                let b: Vec<u8> = (0..n).map(|_| next() as u8).collect();
                if decode(&b).is_ok() {
                    kept += 1;
                }
            }
        }
        assert_eq!(kept, 0, "noise was taken for a packet");
        let good = bytes(&packet(Body::State(state())));
        for at in 0..good.len() {
            for v in [0u8, 1, 0x7F, 0x80, 0xFF] {
                let mut b = good.clone();
                b[at] = v;
                if let Ok(Packet {
                    body: Body::State(s),
                    ..
                }) = decode(&b)
                {
                    assert!(state_holds(&s));
                }
            }
        }
    }
}
