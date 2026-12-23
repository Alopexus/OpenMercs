//! **The co-op lobby's messages** (ADR 0222 §10, protocol 25): what passes
//! between the commander's lobby and a player's client between missions, on
//! the lobby's own connection. The mission itself is a match as any other
//! (`msg`), on a second connection the lobby's [`CoopNotice::Launching`]
//! points to.
//!
//! The career's own records cross as **opaque bytes** the career's codec
//! writes (a Mech, the company's inventory), so this crate stays free of the
//! campaign's types; each is bounded, as every length here is.

use crate::bits::{BitError, BitReader, BitWriter};
use crate::msg::{Hash, MAX_CHAT_BYTES, MAX_NAME_BYTES};

/// The longest Mech record a roster row carries.
pub const MAX_MECH_RECORD: usize = 16 * 1024;
/// The longest inventory record a lobby's state carries.
pub const MAX_INVENTORY_RECORD: usize = 64 * 1024;
/// The most rows a roster has: the crew's eight.
pub const MAX_ROSTER: usize = 8;
/// The most Mechs the bay lists: the hangar's twelve.
pub const MAX_BAY: usize = 12;
/// The most edits one refit carries.
pub const MAX_EDITS: usize = 512;
/// The longest briefing text.
pub const MAX_BRIEFING: usize = 8 * 1024;
/// The longest line of text otherwise (a refusal's reason, a contract's
/// name, a Mech's designation).
pub const MAX_LINE: usize = 200;
/// The most lines a debrief carries: the commander and three.
pub const MAX_DEBRIEF: usize = 4;

/// A player's first message to the lobby: who they are, proved as a
/// match's hello proves it (`msg::ClientHello`), and the lobby's password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoopHello {
    pub protocol: u16,
    pub build: String,
    pub addons: Hash,
    pub prj_hash: Hash,
    pub display_name: String,
    pub public_key: [u8; 32],
    pub proof: [u8; 64],
    pub password: Hash,
}

/// One Mechlab edit, as the career's `coop::LabEdit` names it: its kind and
/// up to three arguments, read back by the commander's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireEdit {
    pub kind: u8,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

/// What a player asks of the lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoopRequest {
    Hello(Box<CoopHello>),
    /// Ask the commander for the bay's Mech with this identity.
    AskMech {
        mech: i32,
    },
    /// Their own Mech refitted by these edits, in order.
    Refit {
        edits: Vec<WireEdit>,
    },
    Ready(bool),
    Chat(String),
}

/// Why the lobby turned a player away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoopRefusal {
    Protocol,
    Build,
    Archive,
    Password,
    Proof,
    /// The crew holds its eight.
    CrewFull,
    /// The commander turned them away.
    NotAdmitted,
    /// The lance's three places are all taken by players.
    LanceFull,
    /// A mission is in flight; join between missions.
    MissionUnderWay,
    /// This key is already connected.
    AlreadyHere,
    Addons,
}

/// One row of the lance's roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterRow {
    /// The crew record's identity.
    pub crew: i32,
    pub name: String,
    /// The commander's row.
    pub commander: bool,
    /// A player's (as against the career's own AI pilot's).
    pub player: bool,
    pub connected: bool,
    pub ready: bool,
    /// Their Mech's identity and designation, if they have one; the loan's
    /// name under no Mech's identity (-1) with [`Self::loan`].
    pub mech: Option<(i32, String)>,
    /// The commander has no Mech for them: they fly the loan (protocol 34).
    pub loan: bool,
    /// What their refit allowance has left this contract; `None` unlimited.
    pub allowance_left: Option<i32>,
}

/// One Mech of the bay, as a player sees it to ask for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BayRow {
    pub mech: i32,
    pub designation: String,
    /// Who crews it, by name; empty when nobody.
    pub crewed_by: String,
}

/// **The lobby as one player sees it**, sent whenever it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoopState {
    pub company: String,
    pub balance: i32,
    pub roster: Vec<RosterRow>,
    pub bay: Vec<BayRow>,
    /// The contract the commander has chosen and its briefing, once chosen.
    pub contract: Option<(String, String)>,
    /// **The player's own Mech**, the career's record of it, for their
    /// Mechlab; empty when they have none.
    pub own_mech: Vec<u8>,
    /// The company's inventory, the career's record of it, that their
    /// Mechlab draws from.
    pub inventory: Vec<u8>,
    /// Whether a refit may be sent now (the Mechlab's service, no mission in
    /// flight, the commander's own Mechlab closed).
    pub refits_open: bool,
}

/// How a player's Mech came home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechHome {
    Whole,
    /// Destroyed (its head), home for repair.
    Destroyed,
    /// Its centre torso zeroed: lost.
    Lost,
    /// Not flown: they flew the contract's own Mech, as the four scenes
    /// that author their own player have the commander, and sig2's and
    /// sig4's guests (ADR 0222 §12); theirs stayed home as it was.
    Contract,
    /// They flew the loan, which is nobody's: whole or lost, nothing comes
    /// home and nothing is owed (protocol 34).
    Loan,
}

/// One line of the shared debrief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebriefLine {
    pub name: String,
    pub kills: u32,
    pub mech: MechHome,
}

/// What the lobby tells a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoopNotice {
    /// Admitted: their crew record's identity.
    Welcome {
        protocol: u16,
        crew: i32,
    },
    /// Waiting for the commander to admit a new player.
    Waiting,
    Refused(CoopRefusal),
    State(Box<CoopState>),
    /// A refit's answer: its cost when committed, else the reason.
    Refit(Result<i32, String>),
    /// **A mission is launching**: connect to the match on the lobby's own
    /// address at this port, whose certificate has this fingerprint.
    Launching {
        port: u16,
        fingerprint: Hash,
        scene: String,
    },
    /// The mission is over and settled.
    Debrief {
        success: bool,
        lines: Vec<DebriefLine>,
    },
    /// The commander called the mission off and nothing of it is recorded:
    /// the contract can be flown again (protocol 34).
    CalledOff,
    Chat {
        from: String,
        text: String,
    },
}

fn write_i32(w: &mut BitWriter, value: i32) {
    w.write_var_signed(i64::from(value));
}

fn read_i32(r: &mut BitReader) -> Result<i32, BitError> {
    i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
}

fn read_count(r: &mut BitReader, max: usize) -> Result<usize, BitError> {
    usize::try_from(r.read_var_max(max as u64)?).map_err(|_| BitError::TooLong)
}

fn write_option_i32(w: &mut BitWriter, value: Option<i32>) {
    w.write_bool(value.is_some());
    if let Some(value) = value {
        write_i32(w, value);
    }
}

fn read_option_i32(r: &mut BitReader) -> Result<Option<i32>, BitError> {
    Ok(if r.read_bool()? {
        Some(read_i32(r)?)
    } else {
        None
    })
}

fn end(r: &BitReader) -> Result<(), BitError> {
    // A message is whole bytes; more than the last byte's padding left over
    // is a message this build does not know.
    if r.remaining_bits() >= 8 {
        Err(BitError::Invalid)
    } else {
        Ok(())
    }
}

impl CoopRequest {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        match self {
            Self::Hello(h) => {
                w.write_bits(0, 3);
                w.write_u16(h.protocol);
                w.write_str(&h.build);
                w.write_raw(&h.addons);
                w.write_raw(&h.prj_hash);
                w.write_str(&h.display_name);
                w.write_raw(&h.public_key);
                w.write_raw(&h.proof);
                w.write_raw(&h.password);
            }
            Self::AskMech { mech } => {
                w.write_bits(1, 3);
                write_i32(&mut w, *mech);
            }
            Self::Refit { edits } => {
                w.write_bits(2, 3);
                w.write_var(edits.len().min(MAX_EDITS) as u64);
                for edit in edits.iter().take(MAX_EDITS) {
                    w.write_u8(edit.kind);
                    write_i32(&mut w, edit.a);
                    write_i32(&mut w, edit.b);
                    write_i32(&mut w, edit.c);
                }
            }
            Self::Ready(ready) => {
                w.write_bits(3, 3);
                w.write_bool(*ready);
            }
            Self::Chat(text) => {
                w.write_bits(4, 3);
                w.write_str(text);
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        let message = match r.read_bits(3)? {
            0 => Self::Hello(Box::new(CoopHello {
                protocol: r.read_u16()?,
                build: r.read_str(64)?,
                addons: r.read_array()?,
                prj_hash: r.read_array()?,
                // A generous bound; the lobby refuses a name over
                // MAX_NAME_BYTES with an explanation, as the match does.
                display_name: r.read_str(256)?,
                public_key: r.read_array()?,
                proof: r.read_array()?,
                password: r.read_array()?,
            })),
            1 => Self::AskMech {
                mech: read_i32(&mut r)?,
            },
            2 => {
                let count = read_count(&mut r, MAX_EDITS)?;
                let mut edits = Vec::with_capacity(count);
                for _ in 0..count {
                    edits.push(WireEdit {
                        kind: r.read_u8()?,
                        a: read_i32(&mut r)?,
                        b: read_i32(&mut r)?,
                        c: read_i32(&mut r)?,
                    });
                }
                Self::Refit { edits }
            }
            3 => Self::Ready(r.read_bool()?),
            4 => Self::Chat(r.read_str(MAX_CHAT_BYTES)?),
            _ => return Err(BitError::Invalid),
        };
        end(&r)?;
        Ok(message)
    }
}

impl CoopRefusal {
    const ALL: [Self; 11] = [
        Self::Protocol,
        Self::Build,
        Self::Archive,
        Self::Password,
        Self::Proof,
        Self::CrewFull,
        Self::NotAdmitted,
        Self::LanceFull,
        Self::MissionUnderWay,
        Self::AlreadyHere,
        Self::Addons,
    ];

    fn code(self) -> u8 {
        Self::ALL.iter().position(|r| *r == self).unwrap_or(0) as u8
    }

    fn from_code(code: u8) -> Result<Self, BitError> {
        Self::ALL
            .get(usize::from(code))
            .copied()
            .ok_or(BitError::Invalid)
    }

    /// What a player is shown.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::Protocol => "The commander's game speaks another protocol.",
            Self::Build => "The commander runs another build of the game.",
            Self::Archive => "The commander's game files differ from yours.",
            Self::Password => "The password is wrong.",
            Self::Proof => "Your identity could not be proved.",
            Self::CrewFull => "The commander's crew is full.",
            Self::NotAdmitted => "The commander did not admit you.",
            Self::LanceFull => "The lance's places are all taken.",
            Self::MissionUnderWay => "A mission is under way; join between missions.",
            Self::Addons => "Gameplay ADDONS differ. Return to ADDONS and restart.",
            Self::AlreadyHere => "You are already in this lobby.",
        }
    }
}

impl MechHome {
    fn code(self) -> u64 {
        match self {
            Self::Whole => 0,
            Self::Destroyed => 1,
            Self::Lost => 2,
            Self::Contract => 3,
            Self::Loan => 4,
        }
    }

    fn from_code(code: u64) -> Result<Self, BitError> {
        Ok(match code {
            0 => Self::Whole,
            1 => Self::Destroyed,
            2 => Self::Lost,
            3 => Self::Contract,
            4 => Self::Loan,
            _ => return Err(BitError::Invalid),
        })
    }
}

fn write_state(w: &mut BitWriter, s: &CoopState) {
    w.write_str(&s.company);
    write_i32(w, s.balance);
    w.write_var(s.roster.len().min(MAX_ROSTER) as u64);
    for row in s.roster.iter().take(MAX_ROSTER) {
        write_i32(w, row.crew);
        w.write_str(&row.name);
        w.write_bool(row.commander);
        w.write_bool(row.player);
        w.write_bool(row.connected);
        w.write_bool(row.ready);
        w.write_bool(row.mech.is_some());
        if let Some((mech, designation)) = &row.mech {
            write_i32(w, *mech);
            w.write_str(designation);
        }
        w.write_bool(row.loan);
        write_option_i32(w, row.allowance_left);
    }
    w.write_var(s.bay.len().min(MAX_BAY) as u64);
    for row in s.bay.iter().take(MAX_BAY) {
        write_i32(w, row.mech);
        w.write_str(&row.designation);
        w.write_str(&row.crewed_by);
    }
    w.write_bool(s.contract.is_some());
    if let Some((name, briefing)) = &s.contract {
        w.write_str(name);
        w.write_str(briefing);
    }
    w.write_bytes(&s.own_mech);
    w.write_bytes(&s.inventory);
    w.write_bool(s.refits_open);
}

fn read_state(r: &mut BitReader) -> Result<CoopState, BitError> {
    let company = r.read_str(MAX_LINE)?;
    let balance = read_i32(r)?;
    let count = read_count(r, MAX_ROSTER)?;
    let mut roster = Vec::with_capacity(count);
    for _ in 0..count {
        roster.push(RosterRow {
            crew: read_i32(r)?,
            name: r.read_str(MAX_NAME_BYTES)?,
            commander: r.read_bool()?,
            player: r.read_bool()?,
            connected: r.read_bool()?,
            ready: r.read_bool()?,
            mech: if r.read_bool()? {
                Some((read_i32(r)?, r.read_str(MAX_LINE)?))
            } else {
                None
            },
            loan: r.read_bool()?,
            allowance_left: read_option_i32(r)?,
        });
    }
    let count = read_count(r, MAX_BAY)?;
    let mut bay = Vec::with_capacity(count);
    for _ in 0..count {
        bay.push(BayRow {
            mech: read_i32(r)?,
            designation: r.read_str(MAX_LINE)?,
            crewed_by: r.read_str(MAX_NAME_BYTES)?,
        });
    }
    let contract = if r.read_bool()? {
        Some((r.read_str(MAX_LINE)?, r.read_str(MAX_BRIEFING)?))
    } else {
        None
    };
    Ok(CoopState {
        company,
        balance,
        roster,
        bay,
        contract,
        own_mech: r.read_bytes(MAX_MECH_RECORD)?,
        inventory: r.read_bytes(MAX_INVENTORY_RECORD)?,
        refits_open: r.read_bool()?,
    })
}

impl CoopNotice {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        match self {
            Self::Welcome { protocol, crew } => {
                w.write_bits(0, 4);
                w.write_u16(*protocol);
                write_i32(&mut w, *crew);
            }
            Self::Waiting => w.write_bits(1, 4),
            Self::Refused(reason) => {
                w.write_bits(2, 4);
                w.write_u8(reason.code());
            }
            Self::State(state) => {
                w.write_bits(3, 4);
                write_state(&mut w, state);
            }
            Self::Refit(answer) => {
                w.write_bits(4, 4);
                match answer {
                    Ok(cost) => {
                        w.write_bool(true);
                        write_i32(&mut w, *cost);
                    }
                    Err(reason) => {
                        w.write_bool(false);
                        w.write_str(reason);
                    }
                }
            }
            Self::Launching {
                port,
                fingerprint,
                scene,
            } => {
                w.write_bits(5, 4);
                w.write_u16(*port);
                w.write_raw(fingerprint);
                w.write_str(scene);
            }
            Self::Debrief { success, lines } => {
                w.write_bits(6, 4);
                w.write_bool(*success);
                w.write_var(lines.len().min(MAX_DEBRIEF) as u64);
                for line in lines.iter().take(MAX_DEBRIEF) {
                    w.write_str(&line.name);
                    w.write_var(u64::from(line.kills));
                    w.write_bits(line.mech.code(), 3);
                }
            }
            Self::CalledOff => w.write_bits(8, 4),
            Self::Chat { from, text } => {
                w.write_bits(7, 4);
                w.write_str(from);
                w.write_str(text);
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        let message = match r.read_bits(4)? {
            0 => Self::Welcome {
                protocol: r.read_u16()?,
                crew: read_i32(&mut r)?,
            },
            1 => Self::Waiting,
            2 => Self::Refused(CoopRefusal::from_code(r.read_u8()?)?),
            3 => Self::State(Box::new(read_state(&mut r)?)),
            4 => Self::Refit(if r.read_bool()? {
                Ok(read_i32(&mut r)?)
            } else {
                Err(r.read_str(MAX_LINE)?)
            }),
            5 => Self::Launching {
                port: r.read_u16()?,
                fingerprint: r.read_array()?,
                scene: r.read_str(MAX_LINE)?,
            },
            6 => {
                let success = r.read_bool()?;
                let count = read_count(&mut r, MAX_DEBRIEF)?;
                let mut lines = Vec::with_capacity(count);
                for _ in 0..count {
                    lines.push(DebriefLine {
                        name: r.read_str(MAX_NAME_BYTES)?,
                        kills: u32::try_from(r.read_var_max(u64::from(u32::MAX))?)
                            .map_err(|_| BitError::TooLong)?,
                        mech: MechHome::from_code(r.read_bits(3)?)?,
                    });
                }
                Self::Debrief { success, lines }
            }
            7 => Self::Chat {
                from: r.read_str(MAX_NAME_BYTES)?,
                text: r.read_str(MAX_CHAT_BYTES)?,
            },
            8 => Self::CalledOff,
            _ => return Err(BitError::Invalid),
        };
        end(&r)?;
        Ok(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests() -> Vec<CoopRequest> {
        vec![
            CoopRequest::Hello(Box::new(CoopHello {
                protocol: crate::msg::PROTOCOL_VERSION,
                build: "abc123".into(),
                addons: [9; 32],
                prj_hash: [3; 32],
                display_name: "Natasha".into(),
                public_key: [4; 32],
                proof: [5; 64],
                password: [0; 32],
            })),
            CoopRequest::AskMech { mech: 12 },
            CoopRequest::Refit {
                edits: vec![
                    WireEdit {
                        kind: 1,
                        a: 2,
                        b: 0,
                        c: -1,
                    },
                    WireEdit {
                        kind: 3,
                        a: 400,
                        b: i32::MIN,
                        c: i32::MAX,
                    },
                ],
            },
            CoopRequest::Refit { edits: Vec::new() },
            CoopRequest::Ready(true),
            CoopRequest::Ready(false),
            CoopRequest::Chat("form on me".into()),
        ]
    }

    fn state() -> CoopState {
        CoopState {
            company: "Hanson's Roughriders".into(),
            balance: -5,
            roster: vec![
                RosterRow {
                    crew: 0,
                    name: "Commander".into(),
                    commander: true,
                    player: false,
                    connected: true,
                    ready: true,
                    mech: Some((3, "TBR-Prime".into())),
                    loan: false,
                    allowance_left: None,
                },
                RosterRow {
                    crew: 7,
                    name: "Natasha".into(),
                    commander: false,
                    player: true,
                    connected: false,
                    ready: false,
                    mech: Some((-1, "Savannah Master".into())),
                    loan: true,
                    allowance_left: Some(250_000),
                },
            ],
            bay: vec![BayRow {
                mech: 3,
                designation: "TBR-Prime".into(),
                crewed_by: "Commander".into(),
            }],
            contract: Some(("Escort".into(), "Guard the convoy.".into())),
            own_mech: vec![1, 2, 3],
            inventory: vec![9; 300],
            refits_open: true,
        }
    }

    fn notices() -> Vec<CoopNotice> {
        let mut lines = vec![
            DebriefLine {
                name: "Natasha".into(),
                kills: 3,
                mech: MechHome::Destroyed,
            },
            DebriefLine {
                name: "Kurt".into(),
                kills: 0,
                mech: MechHome::Lost,
            },
        ];
        lines.push(DebriefLine {
            name: "Commander".into(),
            kills: 1,
            mech: MechHome::Loan,
        });
        lines.push(DebriefLine {
            name: "Mitch".into(),
            kills: 2,
            mech: MechHome::Contract,
        });
        let mut notices = vec![
            CoopNotice::Welcome {
                protocol: crate::msg::PROTOCOL_VERSION,
                crew: 7,
            },
            CoopNotice::Waiting,
            CoopNotice::State(Box::new(state())),
            CoopNotice::State(Box::new(CoopState {
                contract: None,
                ..state()
            })),
            CoopNotice::Refit(Ok(12_500)),
            CoopNotice::Refit(Err("Over the allowance.".into())),
            CoopNotice::Launching {
                port: 47101,
                fingerprint: [8; 32],
                scene: "bet1scn1".into(),
            },
            CoopNotice::Debrief {
                success: true,
                lines,
            },
            CoopNotice::Chat {
                from: "Commander".into(),
                text: "Launching.".into(),
            },
            CoopNotice::CalledOff,
        ];
        notices.extend(CoopRefusal::ALL.map(CoopNotice::Refused));
        notices
    }

    #[test]
    fn every_request_round_trips() {
        for request in requests() {
            let bytes = request.encode();
            assert_eq!(CoopRequest::decode(&bytes), Ok(request));
        }
    }

    #[test]
    fn every_notice_round_trips() {
        for notice in notices() {
            let bytes = notice.encode();
            assert_eq!(CoopNotice::decode(&bytes), Ok(notice));
        }
    }

    #[test]
    fn a_truncated_or_padded_message_is_refused() {
        for request in requests() {
            let bytes = request.encode();
            for cut in 0..bytes.len() {
                assert!(
                    CoopRequest::decode(&bytes[..cut]).is_err(),
                    "{request:?} at {cut}"
                );
            }
            let mut long = bytes.clone();
            long.push(0);
            assert!(CoopRequest::decode(&long).is_err(), "{request:?} padded");
        }
        for notice in notices() {
            let bytes = notice.encode();
            // A message ending on a byte boundary may decode at its last
            // byte's cut only if every field is still there; none does.
            for cut in 0..bytes.len() {
                assert!(
                    CoopNotice::decode(&bytes[..cut]).is_err(),
                    "{notice:?} at {cut}"
                );
            }
            let mut long = bytes.clone();
            long.push(0);
            assert!(CoopNotice::decode(&long).is_err(), "{notice:?} padded");
        }
    }

    #[test]
    fn a_hostile_count_is_refused_before_it_allocates() {
        let mut w = BitWriter::new();
        w.write_bits(2, 3);
        w.write_var(MAX_EDITS as u64 + 1);
        assert_eq!(CoopRequest::decode(&w.finish()), Err(BitError::TooLong));
        let mut w = BitWriter::new();
        w.write_bits(3, 4);
        w.write_str("Unit");
        w.write_var_signed(0);
        w.write_var(MAX_ROSTER as u64 + 1);
        assert_eq!(CoopNotice::decode(&w.finish()), Err(BitError::TooLong));
    }

    #[test]
    fn an_unknown_refusal_is_refused_and_every_home_code_is_one() {
        let mut w = BitWriter::new();
        w.write_bits(2, 4);
        w.write_u8(CoopRefusal::ALL.len() as u8);
        assert_eq!(CoopNotice::decode(&w.finish()), Err(BitError::Invalid));
        // Three bits for the home since protocol 34, five codes used.
        let home = |code: u64| {
            let mut w = BitWriter::new();
            w.write_bits(6, 4);
            w.write_bool(true);
            w.write_var(1);
            w.write_str("x");
            w.write_var(0);
            w.write_bits(code, 3);
            CoopNotice::decode(&w.finish()).map(|notice| match notice {
                CoopNotice::Debrief { lines, .. } => lines[0].mech,
                other => panic!("{other:?}"),
            })
        };
        assert_eq!(
            (0..8).map(home).collect::<Vec<_>>(),
            [
                Ok(MechHome::Whole),
                Ok(MechHome::Destroyed),
                Ok(MechHome::Lost),
                Ok(MechHome::Contract),
                Ok(MechHome::Loan),
                Err(BitError::Invalid),
                Err(BitError::Invalid),
                Err(BitError::Invalid),
            ]
        );
    }
}
