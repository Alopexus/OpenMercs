//! The messages, their fields and their channels.
//!
//! Two channels per connection (ADR 0112): **datagrams**, unreliable and
//! unordered, for input and snapshots (and voice later); and one
//! **reliable ordered stream** each way for the handshake, orders, chat and
//! the lobby. Every message is bit-packed by hand ([`crate::bits`]).
//!
//! Who receives each server message is [`crate::audience`]'s business; the
//! types here are built so that what a player is not entitled to know has
//! no field to travel in: [`ActorState`] holds no heat, ammunition, loadout
//! or internal damage; no message holds an address; a lobby player is a
//! slot, a display name, a team and a Mech.

use crate::bits::{BitError, BitReader, BitWriter};
use crate::damage::OwnDamage;
use crate::delta::{ActorId, DeltaReceiver, DeltaSender, View};
use crate::motion::OwnMotion;

/// Bumped on any change to a message's layout. The handshake refuses a
/// mismatch (strict at first, the plan's *The handshake*). 3: the pilot's
/// own status carries its Mech's movement state ([`OwnStatus::motion`]).
/// 4: [`Order::Regenerate`], the pilot's own ending ([`OwnStatus::ending`])
/// and the match's end ([`ServerReliable::MatchEnded`]). 5: the welcome's
/// seats on a MercNet map ([`ServerWelcome::seats`]). 6: the movement
/// state against the baseline's ([`OwnMotion::write_delta`]). 7: the
/// server's dropped time ([`Snapshot::dropped`]). 8: the pilot's own
/// missile lock ([`OwnStatus::lock`]) and a guided shot's target
/// ([`FireEvent::target`]). 9: whether a shot is its weapon cycle's first
/// ([`FireEvent::first_of_cycle`]), what single player sounds a weapon by.
/// 10: the match's scores ([`ServerReliable::Scores`]). 11: the match's
/// pilot slots in the welcome ([`ServerWelcome::pilot_slots`]), so a
/// watcher knows he is one; on another branch, his Mech's damage. 12: both,
/// with his Mech's damage ([`OwnStatus::damage`]) and what the server tells
/// him of it ([`Event::Told`]); on another branch, whether each pilot is in
/// the match. 13: all of these, with whether each pilot is in the match
/// ([`ScoreLine::presence`]): silent, or gone; on another branch, the sounds
/// and lines only the server makes him hear and the AI's locks on him. 14:
/// all of these, with the sounds and lines only the server makes him hear
/// ([`Cue::Sound`], [`Cue::Line`], [`Cue::Spoken`]) and the AI actors
/// holding a missile lock on him ([`OwnStatus::locked_on_by`]). 15: a
/// leaver's entry kept on the board once his slot is another's
/// ([`Presence::Left`], [`ScoreLeader::Left`], ADR 0127). 16: an actor's
/// power-down bit in its drawn states (the server's `FLAG_DORMANT`, ADR
/// 0132), so the client's copy shows the AI on the radar as the server's
/// does; on other branches, sixteen pilots score, and the view lag. 17:
/// the power-down bit with sixteen pilots scoring (ADR 0133), so a board
/// carries up to [`MAX_SCORE_LINES`], sixteen live lines and sixteen
/// closed ones. 18: all of these, with how far behind his input a pilot
/// saw the others ([`InputPacket::view_lag`], ADR 0135), what the
/// server's lag compensation rewinds his shots by. 19: the world's
/// scenery (ADR 0142): the statics the server destroyed
/// ([`ServerReliable::Scenery`]) and where its moving scenery stands
/// ([`Snapshot::scenery`]); a team game's success ([`ServerReliable::Success`],
/// the original's `SU`) and the winning team ([`MatchEnd::Won`]); on
/// other branches, the Mech in the hello, and the password. 20: all of
/// these, with the Mech a pilot asks for in his hello
/// ([`ClientHello::mech`], ADR 0141), which the server seats him in when a
/// free slot flies it. 21: all of these, with the server's password proved
/// in the hello ([`ClientHello::password`]) and a refusal for a wrong one
/// and for a banned key ([`RefuseReason::Password`],
/// [`RefuseReason::Banned`]; ADR 0143). 22: all of these, with LAN
/// discovery's reply saying where the game plays (`discovery`'s
/// `ServerInfo::game_families` and `game_ips`, its format's version 2;
/// ADR 0141), so a client joins a server bound to `0.0.0.0` at an IPv4
/// address and not at the IPv6 group reply's link-local one. 23: no message
/// changes; the ground does (item 6 of the next ten): the MercNet maps have
/// floor rows, so under a ruleset whose relief is on (Enhanced's) the
/// server simulates ground relief on them, built by relief recipe 8, which
/// holds the arenas `FAL1`, `FRE7`, `FRE8` and `FREA` flat (and the Solaris
/// arenas and space stations again); a Classic-rules match stays on the
/// original's flat floor. Each side builds the ground by its own recipe, so
/// a client before 23 would predict over other ground than the server's.
/// 24: no message changes; the world's collision does (ADR 0203, the
/// owner's net game on FREB): under rules other than Classic's a MercNet
/// map's box collider turned off the world's axes (26 of FREB's bridge
/// decks) stops a shot and holds a Mech up by its own frame's box, the deck
/// it draws, where both original builds' world box reached up to 29.5 m
/// beside it; Classic's keeps that box. A client before 24 would predict
/// against the boxes the server no longer has.
/// 25: the co-op campaign (ADR 0222): the co-op lobby's messages
/// ([`crate::coop`], on the lobby's own connection); a match's messages are
/// as at 24 so far. A client before 25 cannot join a co-op lobby.
/// 26: `TOGGLE_AMS` (`Order::ToggleAms`, the anti-missile system's toggle,
/// `RULE` 112, ADR 0227). A client before 26 cannot send it, and a server
/// before 26 refuses it.
/// 27: no message layout changes; the welcome's `packages` are filled
/// (ADR 0251, the owner's D15 of checklist 4): a server started with a
/// folder of remade packages (`mercs-server --packages`) collides with the
/// map's sheets that a package pairs with, and names each in the welcome
/// ([`PackageHash::of_sheet`]); a client must hold and install the same
/// set or be refused ([`RefuseReason::Packages`]). A client before 27
/// echoes whatever the welcome names and predicts over the archive's
/// sheets, so it is refused by the version instead (as each bump does).
/// 28 adds the authoritative team-chat capability in the welcome.
/// It also adds gameplay ADDONS preflight, checked again in both hellos before admission.
/// 29: the alignment of the legs to the torso in the input
/// ([`InputState::feet_to_torso`]).
/// 30 (tester feedback item 32): a net game and a co-op mission fly each
/// weapon group's own fire mode under Enhanced's rules (`RULE` 135 and
/// 137), as single player does. The input carries every held group key
/// ([`InputState::fire_groups`]) and the pilot's own status his groups' modes
/// ([`OwnStatus::groups`], [`OwnGroups`]), which his prediction reconciles
/// with; the co-op lobby's Mech record carries its modes (its record's
/// version 2). Items 29 (a weapon in several groups), 30 (a hovercraft's
/// strafe) and the join's own design extend these messages on 30, before
/// any release: see [`OwnGroups`], [`InputState`] and [`ClientHello`].
/// Client, launcher and server are built together from here.
/// 31 (ADR 0287): a seated design says what it wears ([`SlotDesign::livery`]):
/// the scheme, unit number and windscreen coating the server read from the
/// joiner's design file, so every client draws his Mech in them. A 30
/// client could not read the message, so the two are refused each other at
/// the hello.
/// 32 (`RULE` 147, ADR 0319): a pilot's MASC. The input carries its press
/// ([`InputState::toggle_masc`]) and his own movement state whether it is on
/// and where his walk cycle stands ([`crate::motion::MotionMasc`]), since
/// its push follows the stride; without them a prediction would part from the
/// server at every step. A 31 client could read neither.
/// 33 (`RULE` 148, ADR 0320): the MASC's gauge in a pilot's own movement
/// state ([`crate::motion::MotionMasc::charge`]).
/// 34 (ADR 0332): a co-op lobby's roster row says a player flies the loan
/// ([`crate::coop::RosterRow::loan`]) and the debrief that he flew it
/// ([`crate::coop::MechHome::Loan`]). A match's own messages are 33's.
pub const PROTOCOL_VERSION: u16 = 34;

/// The server's simulation tick (182 Hz).
pub type Tick = u32;
/// A player's slot in the match, `0..MAX_PLAYERS`.
pub type Slot = u8;
pub type Team = u8;
/// A SHA-256.
pub type Hash = [u8; 32];

pub const MAX_PLAYERS: usize = 16;
/// **The most lines a score board carries** (protocol 16, ADR 0133): a live
/// line for each of [`MAX_PLAYERS`] slots and as many leavers' closed
/// entries (ADR 0127).
pub const MAX_SCORE_LINES: usize = 2 * MAX_PLAYERS;
pub const MAX_NAME_BYTES: usize = 32;
/// The longest Mech a hello asks for ([`ClientHello::mech`]), bytes, as
/// [`LobbyRequest::ChooseMech`] reads one.
pub const MAX_MECH_BYTES: usize = 64;
/// **The largest design a hello carries** ([`ClientHello::design`]) or a
/// slot's design the server tells ([`SlotDesign::mech`]), bytes: a design
/// file's own limit (`mercs_server::design`'s, 16 KiB), well under the
/// launch's.
pub const MAX_DESIGN_BYTES: usize = 16 * 1024;
/// The longest name a seated design's livery carries ([`SlotLivery`]),
/// bytes: a livery's own limit (`mercs_campaign::livery::NAME_MAX`).
pub const MAX_LIVERY_NAME_BYTES: usize = 32;
pub const MAX_CHAT_BYTES: usize = 200;
/// Bounds on what a hostile peer can make the receiver allocate.
pub const MAX_LAUNCH_BYTES: usize = 64 * 1024;
pub const MAX_PACKAGES: usize = 64;
pub const MAX_INPUTS_PER_PACKET: usize = 255;
pub const MAX_EVENTS: usize = 1024;
/// **The most a snapshot datagram may hold**: a QUIC datagram on a
/// 1,280-byte path (the least IPv6 allows; QUIC starts at 1,200) carries a
/// little under 1,200 bytes, and a larger one is dropped by the sender.
/// [`EventResend::encode_snapshot`] carries no more events than fit.
pub const SNAPSHOT_BUDGET: usize = 1_150;

/// `text` cut to at most `max` bytes on a character boundary.
fn clip(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn write_hash(w: &mut BitWriter, h: &Hash) {
    w.write_raw(h);
}

fn read_hash(r: &mut BitReader) -> Result<Hash, BitError> {
    r.read_array()
}

fn write_opt_u8(w: &mut BitWriter, v: Option<u8>) {
    w.write_bool(v.is_some());
    if let Some(v) = v {
        w.write_u8(v);
    }
}

fn read_opt_u8(r: &mut BitReader) -> Result<Option<u8>, BitError> {
    Ok(if r.read_bool()? {
        Some(r.read_u8()?)
    } else {
        None
    })
}

fn write_opt_u32(w: &mut BitWriter, v: Option<u32>) {
    w.write_bool(v.is_some());
    if let Some(v) = v {
        w.write_var(u64::from(v));
    }
}

fn read_opt_u32(r: &mut BitReader) -> Result<Option<u32>, BitError> {
    Ok(if r.read_bool()? {
        Some(u32::try_from(r.read_var()?).map_err(|_| BitError::Invalid)?)
    } else {
        None
    })
}

fn read_u32_var(r: &mut BitReader) -> Result<u32, BitError> {
    u32::try_from(r.read_var()?).map_err(|_| BitError::Invalid)
}

fn read_i32_var(r: &mut BitReader) -> Result<i32, BitError> {
    i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
}

// ---------------------------------------------------------------- handshake

/// A remade package a match uses, by name and content hash (ADR 0049,
/// "Which remake a shared game uses").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageHash {
    pub name: String,
    pub hash: Hash,
}

/// The domain [`PackageHash::of_sheet`] hashes under.
pub const SHEET_HASH_DOMAIN: &[u8] = b"openmercs-net-sheet/1";

impl PackageHash {
    /// **A remade terrain sheet a match collides with** (protocol 27, ADR
    /// 0251): named `<POLY>-<geometry key>`, hashed over what the
    /// simulation takes from the package and nothing it only draws: the
    /// `POLY`, the key, the digest of its collision triangles
    /// (`mercs_assets::geometry_key::collision_digest`, every block's
    /// triangles as the session's reader reads them), the seat its
    /// placements were moved to (`None` where none moved) and the triangles
    /// a chunk holds. Two packages that collide alike agree, whatever their
    /// images, texels, normals or levels of detail; two that differ in a
    /// single corner's bits do not.
    #[must_use]
    pub fn of_sheet(
        poly: &str,
        key: &str,
        collision_digest: &str,
        seat: Option<i32>,
        chunk_triangles: usize,
    ) -> Self {
        let mut bytes = SHEET_HASH_DOMAIN.to_vec();
        for part in [poly, key, collision_digest] {
            bytes.extend_from_slice(&(part.len() as u32).to_le_bytes());
            bytes.extend_from_slice(part.as_bytes());
        }
        match seat {
            None => bytes.push(0),
            Some(seat) => {
                bytes.push(1);
                bytes.extend_from_slice(&seat.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&(chunk_triangles as u32).to_le_bytes());
        Self {
            name: format!("{poly}-{key}"),
            hash: crate::identity::sha256(&bytes),
        }
    }
}

fn write_packages(w: &mut BitWriter, p: &[PackageHash]) {
    w.write_var(p.len() as u64);
    for p in p {
        w.write_str(&p.name);
        write_hash(w, &p.hash);
    }
}

fn read_packages(r: &mut BitReader) -> Result<Vec<PackageHash>, BitError> {
    let n = r.read_var_max(MAX_PACKAGES as u64)? as usize;
    (0..n)
        .map(|_| {
            Ok(PackageHash {
                name: r.read_str(128)?,
                hash: read_hash(r)?,
            })
        })
        .collect()
}

/// The client's first message. Client to server, reliable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientHello {
    pub protocol: u16,
    /// The build's identity (the commit); strict match at first.
    pub build: String,
    /// SHA-256 of the player's `MW2.PRJ`. The 16-bit and 8-bit trees carry
    /// different archives, and a mismatch is refused.
    pub addons: Hash,
    pub prj_hash: Hash,
    /// What other players see. At most [`MAX_NAME_BYTES`] of UTF-8.
    pub display_name: String,
    /// **The Mech he asks to fly** (protocol 19, ADR 0141): a configuration
    /// (`cat00std`), or empty for the server's choice. The match is
    /// assembled before anyone joins, so this chooses among the seats: the
    /// server seats him in a free slot that flies it, or else gives him the
    /// next free slot, whose Mech the welcome says. At most
    /// [`MAX_MECH_BYTES`].
    pub mech: String,
    /// The player's identity: an Ed25519 public key the client made on
    /// first run (`crate::identity`). No accounts.
    pub public_key: [u8; 32],
    /// The key's signature over this connection's exported keying
    /// material, proving the client holds the private key without a round
    /// trip and binding the proof to this connection.
    pub proof: [u8; 64],
    /// **The server's password, proved** (protocol 19, ADR 0143):
    /// `mercs_net::identity::password_proof` over this connection's keying
    /// material, never the password itself; all zeros when the player gave
    /// none.
    ///
    pub password: Hash,
    /// **The design he asks to fly** (protocol 30, the owner's decision of
    /// 17 December): a Mechlab design file's bytes (`mercs_server::design`:
    /// the stock configuration it is made from, its hash, the lab's edits in
    /// order and the weapons' groups), at most [`MAX_DESIGN_BYTES`]; `None`
    /// for a stock Mech, which is the hello as before with one bit more. The
    /// server never takes the Mech from it: it builds the stock
    /// configuration and does the edits again under the lab's rules, and
    /// refuses a design it does not allow or that does not replay
    /// ([`RefuseReason::Design`]). [`Self::mech`] names the design's base.
    pub design: Option<Vec<u8>>,
}

/// The server's answer to an acceptable hello. Server to that client only,
/// reliable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerWelcome {
    pub team_chat: bool,
    pub protocol: u16,
    pub build: String,
    pub prj_hash: Hash,
    /// The map's archive name in `Missions\` (the client must hold it;
    /// original files are never sent between players, ADR 0001).
    pub map: String,
    /// SHA-256 of the map's `.MWM`.
    pub mwm_hash: Hash,
    /// The remade packages the match's rules use.
    pub packages: Vec<PackageHash>,
    /// `mercs_campaign::save::encode_launch`'s bytes: the match's launch.
    pub launch: Vec<u8>,
    /// `mercs_campaign::save::encode_ruleset`'s bytes: the match's rules. A
    /// client's own ruleset and levers do not reach a net game's simulation.
    pub ruleset: Vec<u8>,
    pub slot: Slot,
    pub team: Team,
    /// The server's tick now, the client's first estimate of the clock.
    pub tick: Tick,
    /// **On a MercNet map, every seat as the server assembled the match**
    /// (in slot order), so a client assembles the same match to predict
    /// with (`net_game::assemble_map`); empty on a scene of the archive,
    /// whose settings alone seat its pilots. Protocol 5.
    pub seats: Vec<WelcomeSeat>,
    /// **The match's pilot slots**: a [`Self::slot`] at or past them is a
    /// watcher's, who flies no Mech (the server's watcher places follow its
    /// pilots'). Protocol 11.
    pub pilot_slots: u8,
    /// **Whether the server seats a joiner's own design** (protocol 30,
    /// `mercs-server --custom-designs`); `false`: stock configurations only.
    pub custom_designs: bool,
    /// **Every pilot slot that flies a design** as the server seated it,
    /// the joiner's own among them: a client builds each into its copy of
    /// the match before it predicts, so its Mechs are the server's.
    pub designs: Vec<SlotDesign>,
}

/// **A pilot slot's design as the server seated it** (protocol 30): the
/// Mech record the server derived from the joiner's design
/// (`mercs_campaign::save::encode_coop_mech`: configuration, fire modes and
/// weapon sets), never the joiner's own bytes; a slot that flies its stock
/// configuration again after another's design is told that Mech's record.
/// Carried in the welcome
/// ([`ServerWelcome::designs`]) and, when it changes in the match, on its
/// own ([`ServerReliable::Design`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlotDesign {
    pub slot: Slot,
    pub mech: Vec<u8>,
    /// **What the design wears** (protocol 31, ADR 0287), as the server
    /// read it from the joiner's design file and held it to what the game
    /// offers; `None` for a design with no livery and a stock Mech again.
    pub livery: Option<SlotLivery>,
}

/// **A seated design's livery** (protocol 31, ADR 0287): its camouflage
/// scheme, its unit number and its windscreen coating, each `None` where the
/// design leaves it to the default (`mercs_campaign::livery::Livery`'s
/// fields; this crate does not know the campaign's types).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlotLivery {
    pub scheme: Option<String>,
    pub number: Option<u8>,
    pub visor: Option<String>,
}

fn write_slot_design(w: &mut BitWriter, d: &SlotDesign) {
    w.write_u8(d.slot);
    w.write_bytes(&d.mech);
    w.write_bool(d.livery.is_some());
    if let Some(livery) = &d.livery {
        for name in [&livery.scheme, &livery.visor] {
            w.write_bool(name.is_some());
            if let Some(name) = name {
                w.write_str(name);
            }
        }
        w.write_bool(livery.number.is_some());
        if let Some(number) = livery.number {
            w.write_u8(number);
        }
    }
}

fn read_slot_design(r: &mut BitReader) -> Result<SlotDesign, BitError> {
    let slot = r.read_u8()?;
    let mech = r.read_bytes(MAX_DESIGN_BYTES)?;
    let livery = if r.read_bool()? {
        let mut name = || -> Result<Option<String>, BitError> {
            Ok(if r.read_bool()? {
                Some(r.read_str(MAX_LIVERY_NAME_BYTES)?)
            } else {
                None
            })
        };
        let scheme = name()?;
        let visor = name()?;
        let number = if r.read_bool()? {
            Some(r.read_u8()?)
        } else {
            None
        };
        Some(SlotLivery {
            scheme,
            number,
            visor,
        })
    } else {
        None
    };
    Ok(SlotDesign { slot, mech, livery })
}

impl ServerWelcome {
    /// Whether the welcome seats a watcher, not a pilot.
    #[must_use]
    pub fn watching(&self) -> bool {
        self.slot >= self.pilot_slots
    }
}

/// One seat of a match on a MercNet map: the group whose start it takes,
/// the chassis and configuration it flies, and what the HUD calls it
/// (`mercs_assets::mwm::Seat`, field for field).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WelcomeSeat {
    pub group: u8,
    pub chassis: String,
    pub configuration: String,
    pub label: String,
}

/// The client holds the map and packages the welcome named. Client to
/// server, reliable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientReady {
    pub mwm_hash: Hash,
    pub packages: Vec<PackageHash>,
}

/// Why a connection was refused, each with a plain explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefuseReason {
    Protocol = 0,
    Build = 1,
    /// `MW2.PRJ` differs (the 16-bit and 8-bit trees, or a modified file).
    Archive = 2,
    /// The map's `.MWM` differs or is missing.
    Map = 3,
    Packages = 4,
    Full = 5,
    BadName = 6,
    /// The identity proof did not verify.
    Identity = 7,
    /// The server asks for a password, and the hello's is missing or wrong
    /// (protocol 19).
    Password = 8,
    /// The host banned this identity key (protocol 19).
    Banned = 9,
    /// **The hello's design is not seated** (protocol 30): the server flies
    /// stock configurations only, or the design breaks the Mechlab's rules
    /// or does not replay; the particulars say which, in the lab's words.
    Design = 10,
}

impl RefuseReason {
    pub const ALL: [Self; 11] = [
        Self::Protocol,
        Self::Build,
        Self::Archive,
        Self::Map,
        Self::Packages,
        Self::Full,
        Self::BadName,
        Self::Identity,
        Self::Password,
        Self::Banned,
        Self::Design,
    ];

    pub fn explain(self) -> &'static str {
        match self {
            Self::Protocol => "The server speaks a different version of the network protocol.",
            Self::Build => "The server runs a different build of the game; both must match.",
            Self::Archive => {
                "Your MW2.PRJ differs from the server's: the two need the same game \
                 files (the 8-bit and 16-bit versions carry different archives)."
            }
            Self::Map => {
                "Your copy of this map's archive differs from the server's, or is missing."
            }
            Self::Packages => {
                "The match uses remade packages your copy does not have or that differ."
            }
            Self::Full => "The server is full.",
            Self::BadName => "That display name is empty, too long or already taken.",
            Self::Identity => "Your identity key could not be verified.",
            Self::Password => "The server asks for a password, and yours is missing or wrong.",
            Self::Banned => "The server's host has banned you from this server.",
            Self::Design => {
                "The server will not seat your Mech design: it flies stock configurations \
                 only, or the design breaks the Mechlab's rules."
            }
        }
    }
}

/// Server to that client only, reliable, then the connection closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub reason: RefuseReason,
    /// Particulars (which package, which build).
    pub detail: String,
}

/// What a server checks a hello against.
#[derive(Debug, Clone)]
pub struct HandshakeTerms {
    pub build: String,
    pub prj_hash: Hash,
    pub mwm_hash: Hash,
    pub packages: Vec<PackageHash>,
}

impl HandshakeTerms {
    /// The checks before anything else (the plan's *The handshake*): the
    /// protocol, the build, the archive, the name. The proof is checked by
    /// the caller, which holds the connection's keying material.
    pub fn check_hello(&self, hello: &ClientHello) -> Result<(), Refusal> {
        let refuse = |reason, detail: String| Err(Refusal { reason, detail });
        if hello.protocol != PROTOCOL_VERSION {
            return refuse(
                RefuseReason::Protocol,
                format!("server {PROTOCOL_VERSION}, client {}", hello.protocol),
            );
        }
        if hello.build != self.build {
            return refuse(
                RefuseReason::Build,
                format!("server {}, client {}", self.build, hello.build),
            );
        }
        if hello.prj_hash != self.prj_hash {
            return refuse(RefuseReason::Archive, String::new());
        }
        let name = hello.display_name.trim();
        if name.is_empty() || hello.display_name.len() > MAX_NAME_BYTES {
            return refuse(RefuseReason::BadName, String::new());
        }
        Ok(())
    }

    pub fn check_ready(&self, ready: &ClientReady) -> Result<(), Refusal> {
        if ready.mwm_hash != self.mwm_hash {
            return Err(Refusal {
                reason: RefuseReason::Map,
                detail: String::new(),
            });
        }
        for p in &self.packages {
            if !ready.packages.contains(p) {
                return Err(Refusal {
                    reason: RefuseReason::Packages,
                    detail: p.name.clone(),
                });
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- input

/// One tick's input, mirroring `mercs_app::input::ActionState` field for
/// field (a later layer maps them).
///
/// **Where protocol 30's later pieces go** (item 30, not built here): a
/// hovercraft's signed sideways drive is a fifth axis after
/// [`Self::torso_tilt`], written as the others are ([`write_axis`]: two bits
/// at rest), and widens [`Self::bits_eq`]. Item 29's grid presses are
/// [`Self::group_grid`], written last.
///
/// **Lossless.** The client predicts its own Mech with the input it
/// sampled, so the server must step with bit-identical input or every
/// prediction drifts. The axes travel as their `f32` bits, with short codes
/// for the values a keyboard produces (`+0`, `+1`, `-1`): two bits for a
/// key-driven axis, 34 for an analogue one. Nothing is rounded, so no path
/// on either side has to remember to round (ADR 0112).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputState {
    pub throttle: f32,
    pub reverse: bool,
    pub turn: f32,
    pub torso_pan: f32,
    pub torso_tilt: f32,
    /// **The sideways demand** (protocol 30, item 30): `ActionState::strafe`,
    /// a hovercraft seat's under `RULE` 143 (ADR 0283), so a co-op guest's
    /// Pegasus strafes on the server as in his prediction. A fifth axis after
    /// [`Self::torso_tilt`]: two bits at rest.
    pub strafe: f32,
    pub jump: bool,
    pub fire: bool,
    pub fire_group: Option<u8>,
    /// **Every group key held, a bit a group** (bit 0 group 1; protocol 30,
    /// item 32): `ActionState::fire_groups`, what `RULE` 137's keys together
    /// read (ADR 0272), so a net game under Enhanced fires each held group
    /// in its own mode as single player does. Eight bits after a flag, one
    /// bit when no key is held.
    pub fire_groups: u8,
    pub fire_all: bool,
    pub fire_current_group: bool,
    pub next_weapon_group: bool,
    pub toggle_group_fire: bool,
    pub assign_weapon_group: Option<u8>,
    pub jump_left: bool,
    pub jump_right: bool,
    pub jump_forward: bool,
    pub jump_backward: bool,
    /// Align the legs to the torso, a one-shot press (protocol 29).
    pub feet_to_torso: bool,
    /// **The weapon grid's presses, a bit a request** (protocol 30, item
    /// 29): `ActionState::group_grid`, the cell cursor's four steps and its
    /// toggle, which `RULE` 142 reads (ADR 0282). A flag after
    /// [`Self::fire_groups`], then five bits when one is pressed: one bit
    /// an input otherwise.
    pub group_grid: u8,
    /// Engage or disengage the MASC, a one-shot press (protocol 32): the
    /// thirteenth button.
    pub toggle_masc: bool,
}

fn write_axis(w: &mut BitWriter, v: f32) {
    let bits = v.to_bits();
    if bits == 0.0f32.to_bits() {
        w.write_bits(0, 2);
    } else if bits == 1.0f32.to_bits() {
        w.write_bits(1, 2);
    } else if bits == (-1.0f32).to_bits() {
        w.write_bits(2, 2);
    } else {
        w.write_bits(3, 2);
        w.write_u32(bits);
    }
}

fn read_axis(r: &mut BitReader) -> Result<f32, BitError> {
    Ok(match r.read_bits(2)? {
        0 => 0.0,
        1 => 1.0,
        2 => -1.0,
        _ => f32::from_bits(r.read_u32()?),
    })
}

impl InputState {
    /// Bit-exact equality (`-0.0` differs from `0.0`, a `NaN` equals
    /// itself), which is what "the same input" means to the simulation.
    pub fn bits_eq(&self, other: &Self) -> bool {
        let axes =
            |s: &Self| [s.throttle, s.turn, s.torso_pan, s.torso_tilt, s.strafe].map(f32::to_bits);
        axes(self) == axes(other)
            && self.buttons() == other.buttons()
            && self.fire_group == other.fire_group
            && self.fire_groups == other.fire_groups
            && self.assign_weapon_group == other.assign_weapon_group
            && self.group_grid == other.group_grid
    }

    fn buttons(&self) -> u64 {
        let b = [
            self.reverse,
            self.jump,
            self.fire,
            self.fire_all,
            self.fire_current_group,
            self.next_weapon_group,
            self.toggle_group_fire,
            self.jump_left,
            self.jump_right,
            self.jump_forward,
            self.jump_backward,
            self.feet_to_torso,
            self.toggle_masc,
        ];
        b.iter()
            .enumerate()
            .fold(0, |acc, (i, &on)| acc | (u64::from(on) << i))
    }

    pub fn write(&self, w: &mut BitWriter) {
        for a in [
            self.throttle,
            self.turn,
            self.torso_pan,
            self.torso_tilt,
            self.strafe,
        ] {
            write_axis(w, a);
        }
        w.write_bits(self.buttons(), 13);
        write_opt_u8(w, self.fire_group);
        write_opt_u8(w, self.assign_weapon_group);
        write_opt_u8(w, (self.fire_groups != 0).then_some(self.fire_groups));
        let grid = self.group_grid & GRID_BITS;
        w.write_bool(grid != 0);
        if grid != 0 {
            w.write_bits(u64::from(grid), 5);
        }
    }

    pub fn read(r: &mut BitReader) -> Result<Self, BitError> {
        let throttle = read_axis(r)?;
        let turn = read_axis(r)?;
        let torso_pan = read_axis(r)?;
        let torso_tilt = read_axis(r)?;
        let strafe = read_axis(r)?;
        let b = r.read_bits(13)?;
        let on = |i: u32| b >> i & 1 != 0;
        Ok(Self {
            throttle,
            turn,
            torso_pan,
            torso_tilt,
            strafe,
            reverse: on(0),
            jump: on(1),
            fire: on(2),
            fire_all: on(3),
            fire_current_group: on(4),
            next_weapon_group: on(5),
            toggle_group_fire: on(6),
            jump_left: on(7),
            jump_right: on(8),
            jump_forward: on(9),
            jump_backward: on(10),
            feet_to_torso: on(11),
            toggle_masc: on(12),
            fire_group: read_opt_u8(r)?,
            assign_weapon_group: read_opt_u8(r)?,
            fire_groups: read_opt_u8(r)?.unwrap_or(0),
            group_grid: if r.read_bool()? {
                r.read_bits(5)? as u8
            } else {
                0
            },
        })
    }
}

/// The five grid presses [`InputState::group_grid`] carries.
const GRID_BITS: u8 = 0b1_1111;

/// The client's input packet: every tick's input the server has not
/// acknowledged, oldest first, ending at `newest_tick`. Client to server,
/// a datagram, up to 60 a second. It also acknowledges the newest snapshot
/// the client decoded, which is the server's next delta baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct InputPacket {
    pub snapshot_ack: Option<u32>,
    pub newest_tick: Tick,
    /// `inputs[i]` is for tick `newest_tick + 1 - inputs.len() + i`.
    pub inputs: Vec<InputState>,
    /// **How far behind his input he saw the others** (protocol 16, ADR
    /// 0135): `newest_tick` less the tick the client drew every other actor
    /// at (its interpolator's render tick) for the step of that input,
    /// rounded to whole ticks. The server's lag compensation tests his
    /// direct-fire shots against the actors as they stood that many ticks
    /// before the step that takes each input, within its cap. `None` while
    /// the client draws nobody.
    pub view_lag: Option<u16>,
}

impl InputPacket {
    /// A tick's input equal to the one before it costs one bit.
    pub fn write(&self, w: &mut BitWriter) {
        write_opt_u32(w, self.snapshot_ack);
        w.write_u32(self.newest_tick);
        write_opt_u32(w, self.view_lag.map(u32::from));
        let n = self.inputs.len().min(MAX_INPUTS_PER_PACKET);
        let inputs = &self.inputs[self.inputs.len() - n..];
        w.write_u8(n as u8);
        let mut prev: Option<&InputState> = None;
        for i in inputs {
            if let Some(p) = prev {
                let same = p.bits_eq(i);
                w.write_bool(same);
                if same {
                    prev = Some(i);
                    continue;
                }
            }
            i.write(w);
            prev = Some(i);
        }
    }

    pub fn read(r: &mut BitReader) -> Result<Self, BitError> {
        let snapshot_ack = read_opt_u32(r)?;
        let newest_tick = r.read_u32()?;
        let view_lag = read_opt_u32(r)?
            .map(|lag| u16::try_from(lag).map_err(|_| BitError::Invalid))
            .transpose()?;
        let n = r.read_u8()? as usize;
        let mut inputs: Vec<InputState> = Vec::with_capacity(n);
        for k in 0..n {
            let same = k > 0 && r.read_bool()?;
            let i = if same {
                inputs[k - 1]
            } else {
                InputState::read(r)?
            };
            inputs.push(i);
        }
        if n > 0 && (newest_tick as u64) + 1 < n as u64 {
            return Err(BitError::Invalid);
        }
        Ok(Self {
            snapshot_ack,
            newest_tick,
            inputs,
            view_lag,
        })
    }

    /// **The view lag of an input for `tick` stepped while the others were
    /// drawn at `render_tick`** ([`Self::view_lag`]): the whole ticks
    /// between them, none below zero.
    #[must_use]
    pub fn view_lag_of(tick: Tick, render_tick: f64) -> u16 {
        (f64::from(tick) - render_tick)
            .round()
            .clamp(0.0, f64::from(u16::MAX)) as u16
    }

    /// The tick of `inputs[i]`.
    pub fn tick_of(&self, i: usize) -> Tick {
        self.newest_tick + 1 - self.inputs.len() as Tick + i as Tick
    }
}

// ---------------------------------------------------------------- orders

/// A discrete order, mirroring `SimInput` in
/// `crates/mercs-client/src/flight_record.rs` without its `Viewer` (the
/// effects' eye is the client's own presentation and never crosses the
/// wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    SelectWeapon(Option<u32>),
    TargetNearest,
    TargetNext,
    TargetPrevious,
    TargetAtReticle,
    TargetFriendly,
    ClearTarget,
    Inspect,
    NavPoint {
        forward: bool,
    },
    Autopilot,
    PowerToggle,
    ShutdownOverride,
    JettisonAmmo,
    Eject,
    AddressPoint(i32),
    IssueOrder {
        addressee: i32,
        command: u32,
    },
    ChangeFormation(u32),
    /// **Seat me again** (the viewpoint hold's `SPACEBAR` under the match's
    /// regeneration option; ADR 0113 section 7). Protocol 4.
    Regenerate,
    /// **`TOGGLE_AMS`**: park or wake the anti-missile system (`RULE` 112,
    /// ADR 0227). Protocol 26.
    ToggleAms,
}

impl Order {
    fn write(&self, w: &mut BitWriter) {
        let tag = |w: &mut BitWriter, t: u64| w.write_bits(t, 5);
        match *self {
            Self::SelectWeapon(s) => {
                tag(w, 0);
                write_opt_u32(w, s);
            }
            Self::TargetNearest => tag(w, 1),
            Self::TargetNext => tag(w, 2),
            Self::TargetPrevious => tag(w, 3),
            Self::TargetAtReticle => tag(w, 4),
            Self::TargetFriendly => tag(w, 5),
            Self::ClearTarget => tag(w, 6),
            Self::Inspect => tag(w, 7),
            Self::NavPoint { forward } => {
                tag(w, 8);
                w.write_bool(forward);
            }
            Self::Autopilot => tag(w, 9),
            Self::PowerToggle => tag(w, 10),
            Self::ShutdownOverride => tag(w, 11),
            Self::JettisonAmmo => tag(w, 12),
            Self::Eject => tag(w, 13),
            Self::AddressPoint(p) => {
                tag(w, 14);
                w.write_var_signed(i64::from(p));
            }
            Self::IssueOrder { addressee, command } => {
                tag(w, 15);
                w.write_var_signed(i64::from(addressee));
                w.write_var(u64::from(command));
            }
            Self::ChangeFormation(f) => {
                tag(w, 16);
                w.write_var(u64::from(f));
            }
            Self::Regenerate => tag(w, 17),
            Self::ToggleAms => tag(w, 18),
        }
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        Ok(match r.read_bits(5)? {
            0 => Self::SelectWeapon(read_opt_u32(r)?),
            1 => Self::TargetNearest,
            2 => Self::TargetNext,
            3 => Self::TargetPrevious,
            4 => Self::TargetAtReticle,
            5 => Self::TargetFriendly,
            6 => Self::ClearTarget,
            7 => Self::Inspect,
            8 => Self::NavPoint {
                forward: r.read_bool()?,
            },
            9 => Self::Autopilot,
            10 => Self::PowerToggle,
            11 => Self::ShutdownOverride,
            12 => Self::JettisonAmmo,
            13 => Self::Eject,
            14 => Self::AddressPoint(read_i32_var(r)?),
            15 => Self::IssueOrder {
                addressee: read_i32_var(r)?,
                command: read_u32_var(r)?,
            },
            16 => Self::ChangeFormation(read_u32_var(r)?),
            17 => Self::Regenerate,
            18 => Self::ToggleAms,
            _ => return Err(BitError::Invalid),
        })
    }
}

// ---------------------------------------------------------------- chat, lobby

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatScope {
    All,
    Team,
}

/// A match chat line occupies one plain text field. Strip control characters,
/// Unicode line separators and direction overrides, including from callsigns
/// when displaying them. Apply at each trust boundary, including the client
/// of a third-party host. The codec bounds lengths separately.
#[must_use]
pub fn chat_character(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// A line from a player. Client to server, reliable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSend {
    pub scope: ChatScope,
    pub text: String,
}

/// A line relayed, naming the sender by slot only. Server to everyone for
/// [`ChatScope::All`], to the sender's team for [`ChatScope::Team`]
/// ([`crate::audience`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRelay {
    pub from: Slot,
    pub scope: ChatScope,
    pub text: String,
}

/// A player as the lobby shows them: a slot, a display name, a team and a
/// Mech. **No address and no key** (*People*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyPlayer {
    pub slot: Slot,
    pub name: String,
    pub team: Team,
    /// The chosen Mech's chassis and variant as the lobby names it.
    pub mech: String,
    pub ready: bool,
}

/// The lobby. Server to every player, reliable, on change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyState {
    pub map: String,
    /// The game mode, as the host options number it.
    pub mode: u8,
    pub players: Vec<LobbyPlayer>,
}

/// A player's change to their own lobby entry. Client to server, reliable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyRequest {
    SetTeam(Team),
    ChooseMech(String),
    SetReady(bool),
}

// ---------------------------------------------------------------- reliable

/// Everything a client sends on its reliable stream.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientReliable {
    Hello(Box<ClientHello>),
    Ready(ClientReady),
    /// An order on press, stamped with the tick it was given on.
    Order {
        tick: Tick,
        order: Order,
    },
    Chat(ChatSend),
    Lobby(LobbyRequest),
    /// **A downed co-op pilot asks to watch another** (protocol 25, ADR
    /// 0222 §8): the next living player (`true`) or the previous.
    Watch {
        forward: bool,
    },
}

/// Everything a server sends on a client's reliable stream.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerReliable {
    Welcome(ServerWelcome),
    Refusal(Refusal),
    Chat(ChatRelay),
    Lobby(LobbyState),
    /// **The match is over** (protocol 4): sent to every client when the
    /// simulation's sequencer ends the match, by its objectives or by its
    /// host (`MissionRuntime::end_match`); the connection closes after it.
    MatchEnded(MatchEnd),
    /// **The match's scores** (protocol 10): sent to every playing client
    /// whenever a score or a kills line changes, and to a client on its
    /// joining the match. The stream is ordered, so the last board before
    /// [`Self::MatchEnded`] is the final one.
    Scores(ScoreBoard),
    /// **Statics the server destroyed** (protocol 19, ADR 0142): the
    /// scenery pieces a hit destroyed (`MissionRuntime::scenery`'s
    /// indices), each a static's, in the order they fell; the pieces their
    /// removal took with them follow on the client as they did on the
    /// server. Sent to every client in the match as they fall, and every
    /// one fallen so far to a client on its joining.
    Scenery(Vec<u32>),
    /// **A success** (protocol 19, the original's `SU`, `0x1002264E`): the
    /// pilot in this slot's group's goals succeeded. Every client but his
    /// posts "'<his name>' successful." (`0x1002268E`); sent once a match,
    /// and never ends anyone's match.
    Success(Slot),
    /// **A lance order to a person** (protocol 25, ADR 0222 §8): the
    /// commander gave his lance an order and this player flies one of the
    /// places it names; shown on his message bar in the lance's voice, and
    /// for an order on a target, that target marked. Not enforced.
    LanceOrder(LanceOrder),
    /// **A pilot slot's design changed** (protocol 30): a joiner was seated
    /// in his design, or a newcomer in the slot flies its stock
    /// configuration again. Sent to every client in the match; a joiner
    /// learns the designs flown when he comes from his welcome.
    Design(SlotDesign),
}

/// A lance order as a person is told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanceOrder {
    /// The commander's slot.
    pub from: Slot,
    /// The command computer's command (`mercs_sim::command_computer`).
    pub command: u32,
    /// Whom he gave it to: a formation slot, or `0` for the whole lance
    /// (`command_computer::ALL_POINTS`), so the person hears the report
    /// single player's lance makes for it (C12h).
    pub addressee: i32,
    /// The commander's target as he gave it, if he held one.
    pub target: Option<ActorId>,
}

/// The most statics one [`ServerReliable::Scenery`] names.
pub const MAX_SCENERY_DESTROYED: usize = 4096;
/// The most path tasks one snapshot poses ([`Snapshot::scenery`]).
pub const MAX_SCENERY_POSES: usize = 16;

/// **Where one piece of moving scenery stands** (protocol 19, ADR 0142): a
/// path task (`MissionRuntime::path_tasks`'s index), its carried transform's
/// three rows and whether its pose is a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneryPose {
    pub task: u16,
    pub rows: [[f32; 4]; 3],
    pub unposed: bool,
}

impl SceneryPose {
    fn write(&self, w: &mut BitWriter) {
        w.write_var(u64::from(self.task));
        w.write_bool(self.unposed);
        for row in &self.rows {
            for v in row {
                w.write_u32(v.to_bits());
            }
        }
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        let task =
            u16::try_from(r.read_var_max(u64::from(u16::MAX))?).map_err(|_| BitError::Invalid)?;
        let unposed = r.read_bool()?;
        let mut rows = [[0.0; 4]; 3];
        for row in &mut rows {
            for v in row.iter_mut() {
                *v = f32::from_bits(r.read_u32()?);
            }
        }
        Ok(Self {
            task,
            rows,
            unposed,
        })
    }
}

/// The match's scores, as the simulation's kill matrix tallies them
/// (`mercs_sim::score`): one line per pilot seat that has been flown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScoreBoard {
    pub players: Vec<ScoreLine>,
    /// Who leads: `None` in a team game (the sim's `leader()` names no
    /// one there) or before anyone has played.
    pub leader: Option<ScoreLeader>,
}

/// One pilot's score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreLine {
    pub slot: Slot,
    /// Its display name; empty for a seat whose pilot never joined.
    pub name: String,
    /// The match's score: kills of other players less own losses, as the
    /// kill matrix sums it.
    pub score: i32,
    /// The HUD's kills line (element 29, `Kills: %i`): everything the
    /// pilot destroyed, players or not, less own losses.
    pub kills: i32,
    /// Whether his client is in the match (protocol 12).
    pub presence: Presence,
}

/// **Whether a pilot's client is in the match** ([`ScoreLine::presence`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Presence {
    /// Flying: his client is heard.
    Here,
    /// Not heard for the original's 910 units (`mercs-server`'s
    /// `SILENT_AFTER`): off the radar, passed through, no target.
    Silent,
    /// No client flies the seat: he left, or nobody ever joined it.
    #[default]
    Gone,
    /// **He left early** (protocol 15, ADR 0127): his slot's rejoin grace
    /// ran out, so his entry is closed and kept for the match's report as
    /// it stood, and the slot's next pilot has a line of his own. Such
    /// lines follow the board's live ones; [`ScoreBoard::line`] passes
    /// them.
    Left,
}

/// The score's leader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreLeader {
    /// The live line of this slot.
    Player(Slot),
    /// Two or more players share the top score.
    Tie,
    /// **A pilot who left early leads** (protocol 15): the board's line at
    /// this index, a [`Presence::Left`] one (his slot may be another's
    /// now).
    Left(u8),
}

impl ScoreBoard {
    fn write(&self, w: &mut BitWriter) {
        w.write_var(self.players.len() as u64);
        for p in &self.players {
            w.write_u8(p.slot);
            w.write_str(&p.name);
            w.write_var_signed(i64::from(p.score));
            w.write_var_signed(i64::from(p.kills));
            w.write_bits(
                match p.presence {
                    Presence::Here => 0,
                    Presence::Silent => 1,
                    Presence::Gone => 2,
                    Presence::Left => 3,
                },
                2,
            );
        }
        match self.leader {
            None => w.write_bits(0, 2),
            Some(ScoreLeader::Player(s)) => {
                w.write_bits(1, 2);
                w.write_u8(s);
            }
            Some(ScoreLeader::Tie) => w.write_bits(2, 2),
            Some(ScoreLeader::Left(i)) => {
                w.write_bits(3, 2);
                w.write_u8(i);
            }
        }
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        fn read_i32(r: &mut BitReader) -> Result<i32, BitError> {
            i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
        }
        let n = r.read_var_max(MAX_SCORE_LINES as u64)? as usize;
        let players = (0..n)
            .map(|_| {
                Ok(ScoreLine {
                    slot: r.read_u8()?,
                    name: r.read_str(MAX_NAME_BYTES)?,
                    score: read_i32(r)?,
                    kills: read_i32(r)?,
                    presence: match r.read_bits(2)? {
                        0 => Presence::Here,
                        1 => Presence::Silent,
                        2 => Presence::Gone,
                        _ => Presence::Left,
                    },
                })
            })
            .collect::<Result<Vec<ScoreLine>, BitError>>()?;
        let leader = match r.read_bits(2)? {
            0 => None,
            1 => Some(ScoreLeader::Player(r.read_u8()?)),
            2 => Some(ScoreLeader::Tie),
            _ => {
                let i = r.read_u8()?;
                if players
                    .get(usize::from(i))
                    .is_none_or(|l| l.presence != Presence::Left)
                {
                    return Err(BitError::Invalid);
                }
                Some(ScoreLeader::Left(i))
            }
        };
        Ok(Self { players, leader })
    }

    /// The live line of the pilot in `slot`, if the board has one (not a
    /// [`Presence::Left`] line of a pilot who flew it before).
    pub fn line(&self, slot: Slot) -> Option<&ScoreLine> {
        self.players
            .iter()
            .find(|p| p.slot == slot && p.presence != Presence::Left)
    }

    /// **The leader's line**: a [`ScoreLeader::Player`]'s live line or a
    /// [`ScoreLeader::Left`]'s closed one; `None` for a tie or no leader.
    pub fn leader_line(&self) -> Option<&ScoreLine> {
        match self.leader? {
            ScoreLeader::Player(slot) => self.line(slot),
            ScoreLeader::Left(i) => self.players.get(usize::from(i)),
            ScoreLeader::Tie => None,
        }
    }
}

/// Why a match ended, as [`ServerReliable::MatchEnded`] says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchEnd {
    /// Its objectives (the player's group's star reached a terminal status).
    Objectives,
    /// Its host ended it (`EndReason::Host`).
    Host,
    /// **Its objectives, and this team's goals succeeded** (protocol 19,
    /// ADR 0142): a team game's winner (the team is its group; squad A is
    /// 0).
    Won(Team),
}

fn write_scope(w: &mut BitWriter, s: ChatScope) {
    w.write_bool(s == ChatScope::Team);
}

fn read_scope(r: &mut BitReader) -> Result<ChatScope, BitError> {
    Ok(if r.read_bool()? {
        ChatScope::Team
    } else {
        ChatScope::All
    })
}

impl ClientReliable {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        match self {
            Self::Hello(h) => {
                w.write_bits(0, 3);
                w.write_u16(h.protocol);
                w.write_str(&h.build);
                w.write_raw(&h.addons);
                write_hash(&mut w, &h.prj_hash);
                w.write_str(&h.display_name);
                w.write_str(clip(&h.mech, MAX_MECH_BYTES));
                w.write_raw(&h.public_key);
                w.write_raw(&h.proof);
                write_hash(&mut w, &h.password);
                w.write_bool(h.design.is_some());
                if let Some(design) = &h.design {
                    w.write_bytes(design);
                }
            }
            Self::Ready(r) => {
                w.write_bits(1, 3);
                write_hash(&mut w, &r.mwm_hash);
                write_packages(&mut w, &r.packages);
            }
            Self::Order { tick, order } => {
                w.write_bits(2, 3);
                w.write_u32(*tick);
                order.write(&mut w);
            }
            Self::Chat(c) => {
                w.write_bits(3, 3);
                write_scope(&mut w, c.scope);
                w.write_str(&c.text);
            }
            Self::Lobby(l) => {
                w.write_bits(4, 3);
                match l {
                    LobbyRequest::SetTeam(t) => {
                        w.write_bits(0, 2);
                        w.write_u8(*t);
                    }
                    LobbyRequest::ChooseMech(m) => {
                        w.write_bits(1, 2);
                        w.write_str(m);
                    }
                    LobbyRequest::SetReady(b) => {
                        w.write_bits(2, 2);
                        w.write_bool(*b);
                    }
                }
            }
            Self::Watch { forward } => {
                w.write_bits(5, 3);
                w.write_bool(*forward);
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        Ok(match r.read_bits(3)? {
            0 => Self::Hello(Box::new(ClientHello {
                protocol: r.read_u16()?,
                build: r.read_str(64)?,
                addons: r.read_array()?,
                prj_hash: read_hash(&mut r)?,
                // Read up to a generous bound; the handshake refuses a
                // name over MAX_NAME_BYTES with an explanation.
                display_name: r.read_str(256)?,
                mech: r.read_str(MAX_MECH_BYTES)?,
                public_key: r.read_array()?,
                proof: r.read_array()?,
                password: read_hash(&mut r)?,
                design: if r.read_bool()? {
                    Some(r.read_bytes(MAX_DESIGN_BYTES)?)
                } else {
                    None
                },
            })),
            1 => Self::Ready(ClientReady {
                mwm_hash: read_hash(&mut r)?,
                packages: read_packages(&mut r)?,
            }),
            2 => Self::Order {
                tick: r.read_u32()?,
                order: Order::read(&mut r)?,
            },
            3 => Self::Chat(ChatSend {
                scope: read_scope(&mut r)?,
                text: r.read_str(MAX_CHAT_BYTES)?,
            }),
            4 => Self::Lobby(match r.read_bits(2)? {
                0 => LobbyRequest::SetTeam(r.read_u8()?),
                1 => LobbyRequest::ChooseMech(r.read_str(64)?),
                2 => LobbyRequest::SetReady(r.read_bool()?),
                _ => return Err(BitError::Invalid),
            }),
            5 => Self::Watch {
                forward: r.read_bool()?,
            },
            _ => return Err(BitError::Invalid),
        })
    }
}

impl ServerReliable {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        match self {
            Self::Welcome(s) => {
                w.write_bits(0, 3);
                w.write_u16(s.protocol);
                w.write_str(&s.build);
                write_hash(&mut w, &s.prj_hash);
                w.write_str(&s.map);
                write_hash(&mut w, &s.mwm_hash);
                write_packages(&mut w, &s.packages);
                w.write_bytes(&s.launch);
                w.write_bytes(&s.ruleset);
                w.write_u8(s.slot);
                w.write_u8(s.team);
                w.write_u32(s.tick);
                w.write_var(s.seats.len() as u64);
                for seat in &s.seats {
                    w.write_u8(seat.group);
                    w.write_str(&seat.chassis);
                    w.write_str(&seat.configuration);
                    w.write_str(&seat.label);
                }
                w.write_u8(s.pilot_slots);
                w.write_bool(s.team_chat);
                w.write_bool(s.custom_designs);
                w.write_var(s.designs.len() as u64);
                for d in &s.designs {
                    write_slot_design(&mut w, d);
                }
            }
            Self::Refusal(f) => {
                w.write_bits(1, 3);
                w.write_bits(f.reason as u64, 4);
                w.write_str(&f.detail);
            }
            Self::Chat(c) => {
                w.write_bits(2, 3);
                w.write_u8(c.from);
                write_scope(&mut w, c.scope);
                w.write_str(&c.text);
            }
            Self::Lobby(l) => {
                w.write_bits(3, 3);
                w.write_str(&l.map);
                w.write_u8(l.mode);
                w.write_var(l.players.len() as u64);
                for p in &l.players {
                    w.write_u8(p.slot);
                    w.write_str(&p.name);
                    w.write_u8(p.team);
                    w.write_str(&p.mech);
                    w.write_bool(p.ready);
                }
            }
            Self::MatchEnded(end) => {
                w.write_bits(4, 3);
                w.write_bool(*end == MatchEnd::Host);
                match end {
                    MatchEnd::Host => {}
                    MatchEnd::Won(team) => {
                        w.write_bool(true);
                        w.write_u8(*team);
                    }
                    MatchEnd::Objectives => w.write_bool(false),
                }
            }
            Self::Scores(board) => {
                w.write_bits(5, 3);
                board.write(&mut w);
            }
            Self::Scenery(destroyed) => {
                w.write_bits(6, 3);
                w.write_var(destroyed.len() as u64);
                for &index in destroyed {
                    w.write_var(u64::from(index));
                }
            }
            // Tag 7 is followed by four more bits, room for later kinds.
            Self::LanceOrder(order) => {
                w.write_bits(7, 3);
                w.write_bits(1, 4);
                w.write_u8(order.from);
                w.write_var(u64::from(order.command));
                w.write_var_signed(i64::from(order.addressee));
                w.write_bool(order.target.is_some());
                if let Some(target) = order.target {
                    w.write_var(u64::from(target));
                }
            }
            Self::Success(slot) => {
                w.write_bits(7, 3);
                w.write_bits(0, 4);
                w.write_u8(*slot);
            }
            Self::Design(d) => {
                w.write_bits(7, 3);
                w.write_bits(2, 4);
                write_slot_design(&mut w, d);
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        Ok(match r.read_bits(3)? {
            0 => Self::Welcome(ServerWelcome {
                protocol: r.read_u16()?,
                build: r.read_str(64)?,
                prj_hash: read_hash(&mut r)?,
                map: r.read_str(128)?,
                mwm_hash: read_hash(&mut r)?,
                packages: read_packages(&mut r)?,
                launch: r.read_bytes(MAX_LAUNCH_BYTES)?,
                ruleset: r.read_bytes(MAX_LAUNCH_BYTES)?,
                slot: r.read_u8()?,
                team: r.read_u8()?,
                tick: r.read_u32()?,
                seats: {
                    let n = r.read_var_max(MAX_PLAYERS as u64)? as usize;
                    (0..n)
                        .map(|_| {
                            Ok(WelcomeSeat {
                                group: r.read_u8()?,
                                chassis: r.read_str(32)?,
                                configuration: r.read_str(32)?,
                                label: r.read_str(64)?,
                            })
                        })
                        .collect::<Result<_, BitError>>()?
                },
                pilot_slots: r.read_u8()?,
                team_chat: r.read_bool()?,
                custom_designs: r.read_bool()?,
                designs: {
                    let n = r.read_var_max(MAX_PLAYERS as u64)? as usize;
                    (0..n)
                        .map(|_| read_slot_design(&mut r))
                        .collect::<Result<_, BitError>>()?
                },
            }),
            1 => Self::Refusal(Refusal {
                reason: *RefuseReason::ALL
                    .get(r.read_bits(4)? as usize)
                    .ok_or(BitError::Invalid)?,
                detail: r.read_str(256)?,
            }),
            2 => Self::Chat(ChatRelay {
                from: r.read_u8()?,
                scope: read_scope(&mut r)?,
                text: r.read_str(MAX_CHAT_BYTES)?,
            }),
            3 => {
                let map = r.read_str(128)?;
                let mode = r.read_u8()?;
                let n = r.read_var_max(MAX_PLAYERS as u64)? as usize;
                let players = (0..n)
                    .map(|_| {
                        Ok(LobbyPlayer {
                            slot: r.read_u8()?,
                            name: r.read_str(MAX_NAME_BYTES)?,
                            team: r.read_u8()?,
                            mech: r.read_str(64)?,
                            ready: r.read_bool()?,
                        })
                    })
                    .collect::<Result<_, BitError>>()?;
                Self::Lobby(LobbyState { map, mode, players })
            }
            4 => Self::MatchEnded(if r.read_bool()? {
                MatchEnd::Host
            } else if r.read_bool()? {
                MatchEnd::Won(r.read_u8()?)
            } else {
                MatchEnd::Objectives
            }),
            5 => Self::Scores(ScoreBoard::read(&mut r)?),
            6 => {
                let n = r.read_var_max(MAX_SCENERY_DESTROYED as u64)? as usize;
                Self::Scenery(
                    (0..n)
                        .map(|_| read_u32_var(&mut r))
                        .collect::<Result<_, _>>()?,
                )
            }
            _ => match r.read_bits(4)? {
                0 => Self::Success(r.read_u8()?),
                1 => Self::LanceOrder(LanceOrder {
                    from: r.read_u8()?,
                    command: read_u32_var(&mut r)?,
                    addressee: read_i32_var(&mut r)?,
                    target: if r.read_bool()? {
                        Some(read_u32_var(&mut r)?)
                    } else {
                        None
                    },
                }),
                2 => Self::Design(read_slot_design(&mut r)?),
                _ => return Err(BitError::Invalid),
            },
        })
    }
}

// ---------------------------------------------------------------- snapshot

/// The player's own Mech's private state: sent in full to that player
/// only, inside their snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnStatus {
    pub heat: u16,
    /// Rounds per ammunition bin.
    pub ammo: Vec<u16>,
    /// Each weapon's recycle, as a fraction of its cycle in 8 bits.
    pub weapon_cycles: Vec<u8>,
    /// Armour and internal structure per section.
    pub armour: Vec<u16>,
    pub internal: Vec<u16>,
    /// **The Mech's movement state at the snapshot's tick**, exact, which
    /// the client's prediction reconciles with ([`crate::motion`]; ADR
    /// 0112, *Prediction and reconciliation*). Protocol 3.
    pub motion: Option<OwnMotion>,
    /// **The pilot's own ending** (ADR 0113 section 7): flying, down,
    /// watching, or watching with regeneration offered. Protocol 4.
    pub ending: PilotEnding,
    /// **His missile lock as the server's simulation earns it**
    /// (`mercs_sim::target_lock::TargetLock`): what the HUD's lock reticle
    /// and its progress, the lock tones and the firing path read. Protocol 8.
    pub lock: OwnLock,
    /// **His Mech's damage, exact** ([`crate::damage`]): what the client's
    /// prediction is told, so it neither fires a lost weapon nor draws on
    /// an emptied bin (ADR 0117). Protocol 11.
    pub damage: OwnDamage,
    /// **The AI actors holding a missile lock on him**
    /// (`MissionRuntime::ai_locked_on`), what the Enhanced HUD's LOCKED ON
    /// warning reads; the client's copy holds no AI's lock (ADR 0117).
    /// Protocol 13.
    pub locked_on_by: Vec<ActorId>,
    /// **His weapon groups as the server's simulation holds them**
    /// (protocol 30, item 32): each group's fire mode and the whole Mech's
    /// toggle, which his prediction steps from his own `\` at once and
    /// reconciles with, and his HUD's group squares follow.
    pub groups: OwnGroups,
}

/// **A pilot's weapon groups, as his own status tells him** (protocol 30,
/// item 32): the simulation's `Pilot::group_fire_by_group` and
/// `Pilot::chain_fire`.
///
/// **And under `RULE` 142** (item 29, ADR 0282; [`SharedGroups`]) each
/// weapon's set of groups and the grid's cell cursor, which his prediction
/// steps from his own grid presses and compares as it compares the modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnGroups {
    /// Each group's mode under a mode a group (`RULE` 135 on), a bit a
    /// group (bit 0 group 1): set, group fire; clear, chain fire.
    pub group_fire: u8,
    /// The whole Mech's chain fire and group fire toggle, what every other
    /// rule reads (Classic's net game among them).
    pub chain_fire: bool,
    /// **The weapons' sets and the grid cursor** under `RULE` 142 (item
    /// 29); `None` under every other rule, one bit on the wire.
    pub shared: Option<SharedGroups>,
}

/// **A pilot's shared groups, as his own status tells him** (protocol 30,
/// item 29, `RULE` 142): each weapon's `WeaponSlot::groups` in slot order
/// and the Mech's `GridCursor`, whole, so a prediction stepped from them
/// moves the cursor as the server's does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedGroups {
    /// Each weapon's groups, a bit a group (five bits on the wire), in slot
    /// order; at most [`MAX_SHARED_SLOTS`].
    pub sets: Vec<u8>,
    /// The cursor's weapon row, `None` before any.
    pub row: Option<u16>,
    /// The cursor's group column, `0..5`.
    pub column: u8,
    /// The selection the row last followed.
    pub followed: Option<u16>,
}

/// The most weapons [`SharedGroups::sets`] carries (a Mech's slots).
pub const MAX_SHARED_SLOTS: usize = 64;

impl Default for OwnGroups {
    /// The start's: every group in chain fire, and the whole Mech's toggle
    /// in chain fire (the shipped state).
    fn default() -> Self {
        Self {
            group_fire: 0,
            chain_fire: true,
            shared: None,
        }
    }
}

fn write_opt_var(w: &mut BitWriter, value: Option<u16>) {
    w.write_bool(value.is_some());
    if let Some(value) = value {
        w.write_var(u64::from(value));
    }
}

fn read_opt_var(r: &mut BitReader) -> Result<Option<u16>, BitError> {
    Ok(if r.read_bool()? {
        Some(u16::try_from(r.read_var()?).map_err(|_| BitError::TooLong)?)
    } else {
        None
    })
}

impl OwnGroups {
    fn write(&self, w: &mut BitWriter) {
        w.write_bits(u64::from(self.group_fire), 5);
        w.write_bool(self.chain_fire);
        w.write_bool(self.shared.is_some());
        if let Some(shared) = &self.shared {
            let sets = &shared.sets[..shared.sets.len().min(MAX_SHARED_SLOTS)];
            w.write_var(sets.len() as u64);
            for set in sets {
                w.write_bits(u64::from(*set & 0b1_1111), 5);
            }
            write_opt_var(w, shared.row);
            w.write_bits(u64::from(shared.column), 3);
            write_opt_var(w, shared.followed);
        }
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        let group_fire = r.read_bits(5)? as u8;
        let chain_fire = r.read_bool()?;
        let shared = if r.read_bool()? {
            let count = r.read_var()?;
            if count > MAX_SHARED_SLOTS as u64 {
                return Err(BitError::TooLong);
            }
            let sets = (0..count)
                .map(|_| r.read_bits(5).map(|set| set as u8))
                .collect::<Result<Vec<_>, _>>()?;
            Some(SharedGroups {
                sets,
                row: read_opt_var(r)?,
                column: r.read_bits(3)? as u8,
                followed: read_opt_var(r)?,
            })
        } else {
            None
        };
        Ok(Self {
            group_fire,
            chain_fire,
            shared,
        })
    }
}

/// The most AI actors [`OwnStatus::locked_on_by`] carries.
pub const MAX_LOCKED_ON: usize = 64;

/// The pilot's missile lock: the dwell and the three bits the HUD draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OwnLock {
    /// The dwell, counting down to zero while the aim holds (at most
    /// `mercs_sim::target_lock::LOCK_DWELL_TICKS`).
    pub dwell_ticks: u16,
    /// Acquiring, or holding a lock.
    pub acquiring: bool,
    /// The lock is made.
    pub locked: bool,
    /// The aim is inside the cone this instant.
    pub in_cone: bool,
}

impl OwnLock {
    fn write(self, w: &mut BitWriter) {
        w.write_var(u64::from(self.dwell_ticks));
        w.write_bool(self.acquiring);
        w.write_bool(self.locked);
        w.write_bool(self.in_cone);
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        Ok(Self {
            dwell_ticks: u16::try_from(r.read_var()?).map_err(|_| BitError::Invalid)?,
            acquiring: r.read_bool()?,
            locked: r.read_bool()?,
            in_cone: r.read_bool()?,
        })
    }
}

/// Where a pilot's own ending has got to, as his snapshot says it (the
/// simulation's `PilotEnd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PilotEnding {
    /// He flies.
    #[default]
    Flying,
    /// Dead or ejected, the exiting banner up, the networked timer running.
    Down,
    /// At the viewpoint hold, watching.
    Watching,
    /// Watching, and the match regenerates: [`Order::Regenerate`] seats him
    /// again.
    RegenerationOffered,
}

impl PilotEnding {
    const ALL: [Self; 4] = [
        Self::Flying,
        Self::Down,
        Self::Watching,
        Self::RegenerationOffered,
    ];

    fn write(self, w: &mut BitWriter) {
        w.write_bits(self as u64, 2);
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        Ok(Self::ALL[r.read_bits(2)? as usize])
    }
}

/// The locked target's damage at the detail the target pane shows: sent to
/// a player whose lock is on it, and nobody else.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TargetStatus {
    pub target: ActorId,
    /// Per section, as the pane's fraction in 8 bits.
    pub armour: Vec<u8>,
    pub internal: Vec<u8>,
}

/// A weapon fired: the client draws the shot and simulates its visuals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FireEvent {
    /// The server's event number, so a repeated event is drawn once.
    pub id: u32,
    pub tick: Tick,
    pub shooter: ActorId,
    /// The weapon's index on the shooter.
    pub weapon: u8,
    /// Where it was aimed, [`crate::quant::POSITION`] per axis.
    pub aim: [u32; 3],
    /// **What a guided shot steers at**: the target its weapon latched
    /// from its pilot's lock (the simulation's seeker id: an actor's wire
    /// id, or a scenery target's), which everyone who sees the missile
    /// sees it turn toward. `None` for every other shot. Protocol 8.
    pub target: Option<u32>,
    /// **The first projectile of its weapon's firing cycle**
    /// (`mercs_sim::mech::FiredShot::first_of_cycle`): single player
    /// sounds a weapon once a cycle, for this one (an LRM 20's first
    /// missile, each of a laser's shots), an `AMS` for every one; the
    /// cycle's other projectiles leave on later ticks. Protocol 9.
    pub first_of_cycle: bool,
}

/// Something hit: where, and what kind of impact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImpactEvent {
    pub id: u32,
    pub tick: Tick,
    pub position: [u32; 3],
    pub kind: u8,
    pub target: Option<ActorId>,
    /// The shooter, for relevance when the impact hit nothing.
    pub shooter: ActorId,
}

/// **Something the server tells one pilot of his own Mech** (ADR 0117,
/// protocol 11): a cue his own client's prediction cannot make, because
/// another actor, or the server's whole match, made it. To him alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToldEvent {
    pub id: u32,
    pub tick: Tick,
    /// The pilot told.
    pub slot: Slot,
    pub cue: Cue,
}

/// What a [`ToldEvent`] tells. Floats travel as their bits, exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// A blow on his Mech (`mercs_sim::mission_runtime::PlayerHit`): its
    /// damage and heat, and the section it struck.
    Hit { damage: u32, heat: u32, section: u8 },
    /// A jolt of his cockpit view asked for by a projectile striking him
    /// (`PlayerJolt`, `JoltCause::Projectile`): the vector it hands the
    /// jolt.
    Jolt { vector: [u32; 3] },
    /// A palette dip taken (`Pilot::palette_dips`' rise), its length in
    /// ticks.
    Dip { ticks: u32 },
    /// A sound asked for him (`mercs_sim::audio::SoundRequest`) that only
    /// the server makes (protocol 13): its resource, its options word, and
    /// where ([`crate::quant::POSITION`]), or at him.
    Sound {
        resource: i32,
        options: u16,
        at: Option<[u32; 3]>,
    },
    /// A computer line posted to him (`mercs_sim::messages::Posted`) that
    /// only the server posts (protocol 13): its line, its tail (0 none, 1 a
    /// suffix, 2 a component) and the tail's index.
    Line { line: u16, tail: u8, index: u16 },
    /// A line spoken to him that is no computer line (an objective's
    /// announcement), its clips (protocol 13).
    Spoken { head: i32, tail: Option<i32> },
}

impl Cue {
    fn write(&self, w: &mut BitWriter) {
        match *self {
            Self::Hit {
                damage,
                heat,
                section,
            } => {
                w.write_bits(0, 3);
                w.write_u32(damage);
                w.write_u32(heat);
                w.write_u8(section);
            }
            Self::Jolt { vector } => {
                w.write_bits(1, 3);
                for c in vector {
                    w.write_u32(c);
                }
            }
            Self::Dip { ticks } => {
                w.write_bits(2, 3);
                w.write_var(u64::from(ticks));
            }
            Self::Sound {
                resource,
                options,
                at,
            } => {
                w.write_bits(3, 3);
                w.write_var_signed(i64::from(resource));
                w.write_u16(options);
                w.write_bool(at.is_some());
                if let Some(p) = at {
                    for c in p {
                        w.write_bits(u64::from(c & 0xff_ffff), 24);
                    }
                }
            }
            Self::Line { line, tail, index } => {
                w.write_bits(4, 3);
                w.write_var(u64::from(line));
                w.write_bits(u64::from(tail), 2);
                w.write_var(u64::from(index));
            }
            Self::Spoken { head, tail } => {
                w.write_bits(5, 3);
                w.write_var_signed(i64::from(head));
                w.write_bool(tail.is_some());
                if let Some(t) = tail {
                    w.write_var_signed(i64::from(t));
                }
            }
        }
    }

    fn read(r: &mut BitReader) -> Result<Self, BitError> {
        fn i32_of(r: &mut BitReader) -> Result<i32, BitError> {
            i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
        }
        fn u16_of(r: &mut BitReader) -> Result<u16, BitError> {
            u16::try_from(r.read_var()?).map_err(|_| BitError::Invalid)
        }
        fn u24(r: &mut BitReader) -> Result<u32, BitError> {
            u32::try_from(r.read_bits(24)?).map_err(|_| BitError::Invalid)
        }
        Ok(match r.read_bits(3)? {
            0 => Self::Hit {
                damage: r.read_u32()?,
                heat: r.read_u32()?,
                section: r.read_u8()?,
            },
            1 => Self::Jolt {
                vector: [r.read_u32()?, r.read_u32()?, r.read_u32()?],
            },
            2 => Self::Dip {
                ticks: read_u32_var(r)?,
            },
            3 => Self::Sound {
                resource: i32_of(r)?,
                options: r.read_u16()?,
                at: if r.read_bool()? {
                    Some([u24(r)?, u24(r)?, u24(r)?])
                } else {
                    None
                },
            },
            4 => {
                let line = u16_of(r)?;
                let tail = u8::try_from(r.read_bits(2)?).map_err(|_| BitError::Invalid)?;
                if tail > 2 {
                    return Err(BitError::Invalid);
                }
                Self::Line {
                    line,
                    tail,
                    index: u16_of(r)?,
                }
            }
            5 => Self::Spoken {
                head: i32_of(r)?,
                tail: if r.read_bool()? {
                    Some(i32_of(r)?)
                } else {
                    None
                },
            },
            _ => return Err(BitError::Invalid),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Fire(FireEvent),
    Impact(ImpactEvent),
    /// To one pilot, of his own Mech (protocol 11).
    Told(ToldEvent),
}

impl Event {
    pub fn id(&self) -> u32 {
        match self {
            Self::Fire(f) => f.id,
            Self::Impact(i) => i.id,
            Self::Told(t) => t.id,
        }
    }

    fn write(&self, w: &mut BitWriter, snapshot_tick: Tick) {
        let tick_back = |w: &mut BitWriter, t: Tick| {
            w.write_var_signed(i64::from(snapshot_tick) - i64::from(t));
        };
        let pos = |w: &mut BitWriter, p: &[u32; 3]| {
            for &c in p {
                w.write_bits(u64::from(c & 0xff_ffff), 24);
            }
        };
        match self {
            Self::Fire(f) => {
                w.write_bool(false);
                w.write_bool(false);
                tick_back(w, f.tick);
                w.write_var(u64::from(f.shooter));
                w.write_u8(f.weapon);
                pos(w, &f.aim);
                write_opt_u32(w, f.target);
                w.write_bool(f.first_of_cycle);
            }
            Self::Impact(i) => {
                w.write_bool(true);
                tick_back(w, i.tick);
                pos(w, &i.position);
                w.write_u8(i.kind);
                write_opt_u32(w, i.target);
                w.write_var(u64::from(i.shooter));
            }
            Self::Told(t) => {
                w.write_bool(false);
                w.write_bool(true);
                tick_back(w, t.tick);
                w.write_u8(t.slot);
                t.cue.write(w);
            }
        }
    }

    fn read(r: &mut BitReader, id: u32, snapshot_tick: Tick) -> Result<Self, BitError> {
        let impact = r.read_bool()?;
        let told = !impact && r.read_bool()?;
        let back = r.read_var_signed()?;
        let tick = u32::try_from(i64::from(snapshot_tick) - back).map_err(|_| BitError::Invalid)?;
        let pos = |r: &mut BitReader| -> Result<[u32; 3], BitError> {
            Ok([
                r.read_bits(24)? as u32,
                r.read_bits(24)? as u32,
                r.read_bits(24)? as u32,
            ])
        };
        Ok(if told {
            Self::Told(ToldEvent {
                id,
                tick,
                slot: r.read_u8()?,
                cue: Cue::read(r)?,
            })
        } else if impact {
            Self::Impact(ImpactEvent {
                id,
                tick,
                position: pos(r)?,
                kind: r.read_u8()?,
                target: read_opt_u32(r)?,
                shooter: read_u32_var(r)?,
            })
        } else {
            Self::Fire(FireEvent {
                id,
                tick,
                shooter: read_u32_var(r)?,
                weapon: r.read_u8()?,
                aim: pos(r)?,
                target: read_opt_u32(r)?,
                first_of_cycle: r.read_bool()?,
            })
        })
    }
}

/// The server's side of one client's events: each is carried in every
/// snapshot until a snapshot that carried it is acknowledged (the plan's
/// "repeated until acknowledged").
#[derive(Debug, Clone, Default)]
pub struct EventResend {
    pending: std::collections::VecDeque<Event>,
    /// The highest event id each sent snapshot carried.
    carried: std::collections::VecDeque<(u32, u32)>,
}

impl EventResend {
    /// An event for this client (already filtered by its audience). Ids
    /// must rise.
    pub fn push(&mut self, event: Event) {
        self.pending.push_back(event);
    }

    /// The events snapshot `seq` carries: every one not yet acknowledged,
    /// at most [`MAX_EVENTS`], however large the datagram grows (the
    /// server sends with [`Self::encode_snapshot`]).
    pub fn for_snapshot(&mut self, seq: u32) -> Vec<Event> {
        let events = self.unacknowledged();
        self.carry(seq, &events);
        events
    }

    /// Every pending event, the oldest dropped past [`MAX_EVENTS`].
    fn unacknowledged(&mut self) -> Vec<Event> {
        while self.pending.len() > MAX_EVENTS {
            self.pending.pop_front();
        }
        self.pending.iter().copied().collect()
    }

    /// Snapshot `seq` carries `events`, a run from the oldest pending.
    fn carry(&mut self, seq: u32, events: &[Event]) {
        if let Some(last) = events.last() {
            self.carried.push_back((seq, last.id()));
            if self.carried.len() > 256 {
                self.carried.pop_front();
            }
        }
    }

    /// **`snapshot` encoded with the events it can carry**: the pending
    /// ones from the oldest, as many as keep the datagram within `budget`
    /// bytes ([`Snapshot::encode_within`]; `snapshot.events` is left
    /// holding them). The rest follow in later snapshots as these are
    /// acknowledged. Only a run from the oldest is ever carried, so the
    /// client's [`EventDedup`], which delivers ids above the last it
    /// delivered, never skips one. A burst larger than one datagram (a big
    /// volley) arrives over a few round trips instead of making every later
    /// snapshot too large to send (which QUIC drops, so nothing was
    /// acknowledged and the client's picture stopped for good).
    pub fn encode_snapshot(
        &mut self,
        snapshot: &mut Snapshot,
        sender: &mut DeltaSender,
        budget: usize,
    ) -> Vec<u8> {
        snapshot.events = self.unacknowledged();
        let bytes = snapshot.encode_within(sender, budget);
        self.carry(snapshot.seq, &snapshot.events);
        bytes
    }

    /// Snapshot `seq` was acknowledged: what it carried has arrived.
    pub fn acknowledge(&mut self, seq: u32) {
        let Some(&(_, up_to)) = self.carried.iter().rev().find(|(s, _)| *s <= seq) else {
            return;
        };
        while self.pending.front().is_some_and(|e| e.id() <= up_to) {
            self.pending.pop_front();
        }
        self.carried.retain(|(s, _)| *s > seq);
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }
}

/// The client's side: each event delivered once, whatever order and how
/// many times the snapshots carrying it arrive.
#[derive(Debug, Clone, Copy, Default)]
pub struct EventDedup {
    last: Option<u32>,
}

impl EventDedup {
    /// The events not delivered before, in order.
    pub fn fresh(&mut self, events: &[Event]) -> Vec<Event> {
        let out: Vec<Event> = events
            .iter()
            .filter(|e| self.last.is_none_or(|l| e.id() > l))
            .copied()
            .collect();
        if let Some(e) = out.last() {
            self.last = Some(e.id());
        }
        out
    }
}

/// One client's snapshot: the server's tick, the newest input it stepped
/// for this client (reconciliation's anchor), the relevant actors, the
/// events since the client's baseline, and the private blocks this client
/// is entitled to. Server to that client only, a datagram, 30 a second.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub seq: u32,
    pub tick: Tick,
    pub input_ack: Option<Tick>,
    /// How many ticks the server has stepped with this client's last input
    /// repeated (its input late or lost: `clock::InputQueue`'s rule), in
    /// all; for a pilot whose inputs the server has begun taking. What a
    /// client cannot tell from `input_ack`, which a later input covers.
    /// Protocol 2.
    pub input_repeats: Option<u32>,
    /// **The ticks the server has dropped in all**: each time its host fell
    /// more than 250 ms behind and stepped on from where it was, rather
    /// than catching up. A client's clock re-anchors when it rises
    /// (`clock::ServerClock`). Protocol 7.
    pub dropped: u32,
    /// **Where the moving scenery stands** (protocol 19, ADR 0142): the
    /// path tasks the server has moved lately, at most
    /// [`MAX_SCENERY_POSES`]; one not named stands where it last stood.
    pub scenery: Vec<SceneryPose>,
    pub view: View,
    pub events: Vec<Event>,
    pub own: Option<OwnStatus>,
    pub target: Option<TargetStatus>,
    /// **The player a downed co-op pilot watches** (protocol 25, ADR 0222
    /// §8): that pilot's actor and his cockpit's figures, for the watcher's
    /// cockpit or chase view with that pilot's HUD; `None` otherwise.
    pub watched: Option<WatchedStatus>,
}

/// **What a co-op spectator is shown of the pilot he watches**: his actor
/// (in the snapshot's view) and the figures his HUD draws.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchedStatus {
    pub actor: ActorId,
    pub heat: u16,
    pub ammo: Vec<u16>,
    pub weapon_cycles: Vec<u8>,
    pub armour: Vec<u16>,
    pub internal: Vec<u16>,
}

/// The datagram kinds, three bits.
const DATAGRAM_INPUT: u64 = 0;
const DATAGRAM_SNAPSHOT: u64 = 1;

fn write_u16s(w: &mut BitWriter, v: &[u16]) {
    w.write_var(v.len() as u64);
    for &x in v {
        w.write_u16(x);
    }
}

fn read_u16s(r: &mut BitReader) -> Result<Vec<u16>, BitError> {
    let n = r.read_var_max(64)? as usize;
    (0..n).map(|_| r.read_u16()).collect()
}

fn write_u8s(w: &mut BitWriter, v: &[u8]) {
    w.write_var(v.len() as u64);
    for &x in v {
        w.write_u8(x);
    }
}

fn read_u8s(r: &mut BitReader) -> Result<Vec<u8>, BitError> {
    let n = r.read_var_max(64)? as usize;
    (0..n).map(|_| r.read_u8()).collect()
}

impl Snapshot {
    /// Encode against `sender`'s acknowledged baseline, and record it.
    pub fn encode(&self, sender: &mut DeltaSender) -> Vec<u8> {
        self.encode_events(sender, usize::MAX).0
    }

    /// **[`Self::encode`] within `budget` bytes**, by carrying only the
    /// first of [`Self::events`] that fit (the rest are taken out of
    /// `self.events`); the snapshot is encoded whole when it fits. Without
    /// events a snapshot may still be larger than `budget` (a view or
    /// private blocks that large): it is encoded anyway.
    pub fn encode_within(&mut self, sender: &mut DeltaSender, budget: usize) -> Vec<u8> {
        let (bytes, carried) = self.encode_events(sender, budget);
        self.events.truncate(carried);
        bytes
    }

    /// The datagram and how many of the events it carries: as many from
    /// the first as keep it within `budget` bytes. Each event is written as
    /// a gap from the one before, so the first `n` events cost the same
    /// bits whether or not more follow.
    fn encode_events(&self, sender: &mut DeltaSender, budget: usize) -> (Vec<u8>, usize) {
        // The baseline's movement state, which the acknowledgement fixes
        // before the view is written.
        let base_motion = sender.baseline_motion().copied();
        let base_damage = sender.baseline_damage().cloned();
        let mut w = BitWriter::new();
        w.write_bits(DATAGRAM_SNAPSHOT, 3);
        w.write_u32(self.seq);
        w.write_u32(self.tick);
        write_opt_u32(&mut w, self.input_ack.map(|t| self.tick.wrapping_sub(t)));
        write_opt_u32(&mut w, self.input_repeats);
        w.write_var(u64::from(self.dropped));
        w.write_var(self.scenery.len() as u64);
        for pose in &self.scenery {
            pose.write(&mut w);
        }
        sender.write(self.seq, &self.view, &mut w);
        let write_event = |w: &mut BitWriter, last: Option<u32>, e: &Event| {
            // Ids rise; each as a gap from the one before.
            let gap = match last {
                None => u64::from(e.id()),
                Some(l) => u64::from(e.id().wrapping_sub(l)),
            };
            w.write_var(gap);
            e.write(w, self.tick);
        };
        let mut carried = self.events.len();
        if budget != usize::MAX {
            let bits = |f: &dyn Fn(&mut BitWriter)| {
                let mut s = BitWriter::new();
                f(&mut s);
                s.bit_len()
            };
            let room = budget.saturating_mul(8);
            let mut used = w.bit_len()
                + bits(&|s| self.write_private(s, base_motion.as_ref(), base_damage.as_ref()));
            let mut last = None;
            carried = 0;
            for (i, e) in self.events.iter().enumerate() {
                let next = used + bits(&|s| write_event(s, last, e));
                if next + bits(&|s| s.write_var(i as u64 + 1)) > room {
                    break;
                }
                used = next;
                last = Some(e.id());
                carried = i + 1;
            }
        }
        w.write_var(carried as u64);
        let mut last = None;
        for e in &self.events[..carried] {
            write_event(&mut w, last, e);
            last = Some(e.id());
        }
        self.write_private(&mut w, base_motion.as_ref(), base_damage.as_ref());
        sender.keep_motion(self.seq, self.own.as_ref().and_then(|o| o.motion));
        sender.keep_damage(self.seq, self.own.as_ref().map(|o| o.damage.clone()));
        (w.finish(), carried)
    }

    /// The pilot's own block and the target pane, the movement state and
    /// the damage against `base_motion` and `base_damage` when the baseline
    /// has them.
    fn write_private(
        &self,
        w: &mut BitWriter,
        base_motion: Option<&OwnMotion>,
        base_damage: Option<&OwnDamage>,
    ) {
        w.write_bool(self.own.is_some());
        if let Some(o) = &self.own {
            w.write_u16(o.heat);
            write_u16s(w, &o.ammo);
            write_u8s(w, &o.weapon_cycles);
            write_u16s(w, &o.armour);
            write_u16s(w, &o.internal);
            w.write_bool(o.motion.is_some());
            if let Some(m) = &o.motion {
                w.write_bool(base_motion.is_some());
                match base_motion {
                    Some(base) => m.write_delta(base, w),
                    None => m.write(w),
                }
            }
            o.ending.write(w);
            o.lock.write(w);
            o.damage.write(base_damage, w);
            w.write_var(o.locked_on_by.len() as u64);
            for id in &o.locked_on_by {
                w.write_var(u64::from(*id));
            }
            o.groups.write(w);
        }
        w.write_bool(self.target.is_some());
        if let Some(t) = &self.target {
            w.write_var(u64::from(t.target));
            write_u8s(w, &t.armour);
            write_u8s(w, &t.internal);
        }
        w.write_bool(self.watched.is_some());
        if let Some(watched) = &self.watched {
            w.write_var(u64::from(watched.actor));
            w.write_u16(watched.heat);
            write_u16s(w, &watched.ammo);
            write_u8s(w, &watched.weapon_cycles);
            write_u16s(w, &watched.armour);
            write_u16s(w, &watched.internal);
        }
    }

    /// Decode a snapshot datagram with the client's received views.
    pub fn decode(bytes: &[u8], receiver: &mut DeltaReceiver) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        if r.read_bits(3)? != DATAGRAM_SNAPSHOT {
            return Err(BitError::Invalid);
        }
        let seq = r.read_u32()?;
        let tick = r.read_u32()?;
        let input_ack = read_opt_u32(&mut r)?.map(|back| tick.wrapping_sub(back));
        let input_repeats = read_opt_u32(&mut r)?;
        let dropped = read_u32_var(&mut r)?;
        let poses = r.read_var_max(MAX_SCENERY_POSES as u64)? as usize;
        let scenery = (0..poses)
            .map(|_| SceneryPose::read(&mut r))
            .collect::<Result<Vec<_>, _>>()?;
        let view = receiver.read(seq, &mut r)?.clone();
        let n = r.read_var_max(MAX_EVENTS as u64)? as usize;
        let mut events = Vec::with_capacity(n);
        let mut last: Option<u32> = None;
        for _ in 0..n {
            let gap = read_u32_var(&mut r)?;
            let id = match last {
                None => gap,
                Some(l) => l.wrapping_add(gap),
            };
            last = Some(id);
            events.push(Event::read(&mut r, id, tick)?);
        }
        let own = if r.read_bool()? {
            Some(OwnStatus {
                heat: r.read_u16()?,
                ammo: read_u16s(&mut r)?,
                weapon_cycles: read_u8s(&mut r)?,
                armour: read_u16s(&mut r)?,
                internal: read_u16s(&mut r)?,
                motion: if !r.read_bool()? {
                    None
                } else if r.read_bool()? {
                    let base = receiver.baseline_motion().ok_or(BitError::Invalid)?;
                    Some(OwnMotion::read_delta(base, &mut r)?)
                } else {
                    Some(OwnMotion::read(&mut r)?)
                },
                ending: PilotEnding::read(&mut r)?,
                lock: OwnLock::read(&mut r)?,
                damage: OwnDamage::read(receiver.baseline_damage(), &mut r)?,
                locked_on_by: {
                    let n = r.read_var_max(MAX_LOCKED_ON as u64)? as usize;
                    (0..n)
                        .map(|_| read_u32_var(&mut r))
                        .collect::<Result<_, _>>()?
                },
                groups: OwnGroups::read(&mut r)?,
            })
        } else {
            None
        };
        let target = if r.read_bool()? {
            Some(TargetStatus {
                target: read_u32_var(&mut r)?,
                armour: read_u8s(&mut r)?,
                internal: read_u8s(&mut r)?,
            })
        } else {
            None
        };
        let watched = if r.read_bool()? {
            Some(WatchedStatus {
                actor: read_u32_var(&mut r)?,
                heat: r.read_u16()?,
                ammo: read_u16s(&mut r)?,
                weapon_cycles: read_u8s(&mut r)?,
                armour: read_u16s(&mut r)?,
                internal: read_u16s(&mut r)?,
            })
        } else {
            None
        };
        receiver.keep_motion(seq, own.as_ref().and_then(|o| o.motion));
        receiver.keep_damage(seq, own.as_ref().map(|o| o.damage.clone()));
        Ok(Self {
            seq,
            tick,
            input_ack,
            input_repeats,
            dropped,
            scenery,
            view,
            events,
            own,
            target,
            watched,
        })
    }
}

impl InputPacket {
    /// The input packet as a datagram.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        w.write_bits(DATAGRAM_INPUT, 3);
        self.write(&mut w);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BitError> {
        let mut r = BitReader::new(bytes);
        if r.read_bits(3)? != DATAGRAM_INPUT {
            return Err(BitError::Invalid);
        }
        Self::read(&mut r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delta::ActorState;
    use crate::test_rng::Lcg;

    fn hash(b: u8) -> Hash {
        [b; 32]
    }

    #[test]
    fn reliable_messages_round_trip() {
        let client = [
            ClientReliable::Hello(Box::new(ClientHello {
                protocol: PROTOCOL_VERSION,
                build: "c966c0f2".into(),
                addons: [7; 32],
                prj_hash: hash(1),
                display_name: "Hanson".into(),
                mech: "tbr00std".into(),
                public_key: [7; 32],
                proof: [9; 64],
                password: [4; 32],
                design: None,
            })),
            ClientReliable::Ready(ClientReady {
                mwm_hash: hash(2),
                packages: vec![PackageHash {
                    name: "timberwolf".into(),
                    hash: hash(3),
                }],
            }),
            ClientReliable::Order {
                tick: 12345,
                order: Order::IssueOrder {
                    addressee: -1,
                    command: 4,
                },
            },
            ClientReliable::Order {
                tick: 1,
                order: Order::SelectWeapon(None),
            },
            ClientReliable::Order {
                tick: 2,
                order: Order::Regenerate,
            },
            ClientReliable::Chat(ChatSend {
                scope: ChatScope::Team,
                text: "flank left".into(),
            }),
            ClientReliable::Lobby(LobbyRequest::ChooseMech("Timber Wolf Prime".into())),
            ClientReliable::Lobby(LobbyRequest::SetReady(true)),
            ClientReliable::Watch { forward: true },
            ClientReliable::Watch { forward: false },
        ];
        for m in client {
            assert_eq!(ClientReliable::decode(&m.encode()).unwrap(), m);
        }
        let server = [
            ServerReliable::Welcome(ServerWelcome {
                team_chat: true,
                protocol: PROTOCOL_VERSION,
                build: "c966c0f2".into(),
                prj_hash: hash(1),
                map: "NETMAP01.MWM".into(),
                mwm_hash: hash(2),
                packages: vec![],
                launch: (0..2000).map(|i| i as u8).collect(),
                ruleset: vec![1, 2, 3],
                slot: 3,
                team: 1,
                tick: 99,
                seats: vec![
                    WelcomeSeat {
                        group: 0,
                        chassis: "timbrwlf".into(),
                        configuration: "tbr00std".into(),
                        label: "Pilot 0".into(),
                    },
                    WelcomeSeat::default(),
                ],
                pilot_slots: 8,
                custom_designs: false,
                designs: Vec::new(),
            }),
            ServerReliable::Refusal(Refusal {
                reason: RefuseReason::Archive,
                detail: String::new(),
            }),
            ServerReliable::Chat(ChatRelay {
                from: 2,
                scope: ChatScope::All,
                text: "gg".into(),
            }),
            ServerReliable::Lobby(LobbyState {
                map: "NETMAP01".into(),
                mode: 2,
                players: vec![LobbyPlayer {
                    slot: 0,
                    name: "Hanson".into(),
                    team: 0,
                    mech: "Timber Wolf".into(),
                    ready: false,
                }],
            }),
            ServerReliable::MatchEnded(MatchEnd::Host),
            ServerReliable::MatchEnded(MatchEnd::Objectives),
            ServerReliable::MatchEnded(MatchEnd::Won(1)),
            ServerReliable::Scores(ScoreBoard::default()),
            ServerReliable::Scenery(vec![]),
            ServerReliable::Scenery(vec![412, 7, 4095]),
            ServerReliable::Success(3),
            ServerReliable::LanceOrder(LanceOrder {
                from: 0,
                command: 2,
                addressee: 1,
                target: Some(517),
            }),
            ServerReliable::LanceOrder(LanceOrder {
                from: 0,
                command: 3,
                addressee: 0,
                target: None,
            }),
        ];
        for m in server {
            assert_eq!(ServerReliable::decode(&m.encode()).unwrap(), m);
        }
    }

    fn board(n: usize, leader: Option<ScoreLeader>) -> ScoreBoard {
        ScoreBoard {
            players: (0..n)
                .map(|i| ScoreLine {
                    slot: i as Slot,
                    name: if i == 1 {
                        "x".repeat(MAX_NAME_BYTES)
                    } else {
                        format!("Pilot {i}")
                    },
                    score: i as i32 - 3,
                    kills: if i == 2 { i32::MIN } else { i as i32 * 1000 },
                    presence: [
                        Presence::Here,
                        Presence::Silent,
                        Presence::Gone,
                        Presence::Left,
                    ][i % 4],
                })
                .collect(),
            leader,
        }
    }

    /// A board crosses intact with a leader, a tie, no leader, negative
    /// scores, extreme kills lines, a full-length name, sixteen lines and
    /// a full board's thirty-two (sixteen live, sixteen closed).
    #[test]
    fn scores_round_trip() {
        for b in [
            board(2, Some(ScoreLeader::Player(1))),
            board(3, Some(ScoreLeader::Tie)),
            board(4, None),
            board(MAX_PLAYERS, Some(ScoreLeader::Player(15))),
            board(MAX_PLAYERS, Some(ScoreLeader::Left(15))),
            board(MAX_SCORE_LINES, Some(ScoreLeader::Left(31))),
        ] {
            let m = ServerReliable::Scores(b);
            assert_eq!(ServerReliable::decode(&m.encode()).unwrap(), m);
        }
    }

    /// **A leaver's closed line beside his slot's new pilot** (protocol
    /// 15): `line` finds the live one, `leader_line` the closed one when it
    /// leads.
    #[test]
    fn a_closed_line_beside_the_live_one() {
        let mut b = board(2, None);
        b.players[1].slot = 0;
        b.players[1].presence = Presence::Left;
        b.players[0].presence = Presence::Here;
        assert_eq!(b.line(0).unwrap().name, "Pilot 0");
        b.leader = Some(ScoreLeader::Left(1));
        assert_eq!(b.leader_line().unwrap().presence, Presence::Left);
        b.leader = Some(ScoreLeader::Player(0));
        assert_eq!(b.leader_line().unwrap().name, "Pilot 0");
    }

    /// More lines than a board holds, a name over the bound or a leader tag
    /// past the last are refused.
    #[test]
    fn scores_refuse_what_no_server_sends() {
        let too_many = ServerReliable::Scores(board(MAX_SCORE_LINES + 1, None));
        assert!(ServerReliable::decode(&too_many.encode()).is_err());
        let mut long = board(1, None);
        long.players[0].name = "y".repeat(MAX_NAME_BYTES + 1);
        assert!(ServerReliable::decode(&ServerReliable::Scores(long).encode()).is_err());
        let mut w = BitWriter::new();
        w.write_bits(5, 3);
        w.write_var(0);
        w.write_bits(3, 2);
        assert!(ServerReliable::decode(&w.finish()).is_err());
        let mut w = BitWriter::new();
        w.write_bits(5, 3);
        w.write_var(1);
        w.write_u8(0);
        w.write_str("A");
        w.write_var_signed(i64::from(i32::MAX) + 1);
        w.write_var_signed(0);
        w.write_bits(0, 2);
        w.write_bits(0, 2);
        assert!(ServerReliable::decode(&w.finish()).is_err());
        // A leader that left early naming a live line, or no line.
        for (presence, index) in [(2, 0), (3, 1)] {
            let mut w = BitWriter::new();
            w.write_bits(5, 3);
            w.write_var(1);
            w.write_u8(0);
            w.write_str("A");
            w.write_var_signed(0);
            w.write_var_signed(0);
            w.write_bits(presence, 2);
            w.write_bits(3, 2);
            w.write_u8(index);
            assert!(ServerReliable::decode(&w.finish()).is_err());
        }
    }

    /// Through 30 % loss of snapshots and of acknowledgements, and
    /// reordering, every event is delivered exactly once, in order.
    #[test]
    fn events_repeat_until_acknowledged_and_arrive_once() {
        let mut rng = Lcg(24);
        let mut tx = EventResend::default();
        let mut rx = EventDedup::default();
        let mut next_id = 1u32;
        let mut delivered = Vec::new();
        let mut in_flight: Vec<(u32, Vec<Event>)> = Vec::new();
        for seq in 1..=2000u32 {
            for _ in 0..(rng.next() % 3) {
                tx.push(Event::Fire(FireEvent {
                    id: next_id,
                    tick: seq,
                    shooter: 1,
                    weapon: 0,
                    aim: [0; 3],
                    target: None,
                    first_of_cycle: true,
                }));
                next_id += 1;
            }
            in_flight.push((seq, tx.for_snapshot(seq)));
            // Deliver a random packet in flight (reordering), losing some.
            while in_flight.len() > 2 || (seq == 2000 && !in_flight.is_empty()) {
                let i = (rng.next() % in_flight.len() as u64) as usize;
                let (s, events) = in_flight.remove(i);
                if rng.next() % 10 < 3 {
                    continue;
                }
                delivered.extend(rx.fresh(&events).iter().map(Event::id));
                if rng.next() % 10 >= 3 {
                    tx.acknowledge(s);
                }
            }
        }
        // Flush: a final clean exchange.
        for seq in 2001..2010u32 {
            let events = tx.for_snapshot(seq);
            delivered.extend(rx.fresh(&events).iter().map(Event::id));
            tx.acknowledge(seq);
        }
        assert_eq!(delivered, (1..next_id).collect::<Vec<_>>());
        assert_eq!(tx.pending(), 0);
    }

    #[test]
    fn every_order_round_trips() {
        let orders = [
            Order::SelectWeapon(Some(3)),
            Order::SelectWeapon(None),
            Order::TargetNearest,
            Order::TargetNext,
            Order::TargetPrevious,
            Order::TargetAtReticle,
            Order::TargetFriendly,
            Order::ClearTarget,
            Order::Inspect,
            Order::NavPoint { forward: true },
            Order::NavPoint { forward: false },
            Order::Autopilot,
            Order::PowerToggle,
            Order::ShutdownOverride,
            Order::JettisonAmmo,
            Order::Eject,
            Order::AddressPoint(-3),
            Order::IssueOrder {
                addressee: 2,
                command: 7,
            },
            Order::ChangeFormation(1),
            Order::ToggleAms,
        ];
        for o in orders {
            let m = ClientReliable::Order { tick: 5, order: o };
            assert_eq!(ClientReliable::decode(&m.encode()).unwrap(), m);
        }
    }

    fn random_axis(rng: &mut Lcg) -> f32 {
        match rng.next() % 6 {
            0 => 0.0,
            1 => 1.0,
            2 => -1.0,
            3 => -0.0,
            4 => f32::from_bits(rng.next() as u32), // any bits at all, NaNs included
            _ => rng.range(-1.0, 1.0) as f32,
        }
    }

    fn random_input(rng: &mut Lcg) -> InputState {
        let b = rng.next();
        let on = |i: u32| b >> i & 1 != 0;
        InputState {
            throttle: random_axis(rng),
            turn: random_axis(rng),
            torso_pan: random_axis(rng),
            torso_tilt: random_axis(rng),
            strafe: random_axis(rng),
            reverse: on(0),
            jump: on(1),
            fire: on(2),
            fire_all: on(3),
            fire_current_group: on(4),
            next_weapon_group: on(5),
            toggle_group_fire: on(6),
            jump_left: on(7),
            jump_right: on(8),
            jump_forward: on(9),
            jump_backward: on(10),
            fire_group: on(11).then_some((b >> 16) as u8),
            assign_weapon_group: on(12).then_some((b >> 24) as u8),
            feet_to_torso: on(13),
            toggle_masc: on(48),
            fire_groups: if on(14) { (b >> 32) as u8 } else { 0 },
            group_grid: if on(15) {
                (b >> 40) as u8 & 0b1_1111
            } else {
                0
            },
        }
    }

    /// The trap the brief names: the server must step with the input the
    /// client predicted with, to the bit. Every axis comes back with the
    /// same bits, the sign of zero and any NaN's payload included.
    #[test]
    fn input_is_bit_identical_after_the_wire() {
        let mut rng = Lcg(21);
        for _ in 0..2000 {
            let n = (rng.next() % 40) as usize;
            let mut inputs = Vec::with_capacity(n);
            for _ in 0..n {
                // Runs of equal ticks, as a frame's input spans three.
                if !inputs.is_empty() && rng.next() % 3 != 0 {
                    let last: InputState = *inputs.last().unwrap();
                    inputs.push(last);
                } else {
                    inputs.push(random_input(&mut rng));
                }
            }
            let p = InputPacket {
                snapshot_ack: (rng.next() % 2 == 0).then_some(rng.next() as u32),
                newest_tick: 1000 + rng.next() as u16 as u32,
                inputs,
                view_lag: (rng.next() % 3 != 0).then_some(rng.next() as u16 % 400),
            };
            let back = InputPacket::decode(&p.encode()).unwrap();
            assert_eq!(back.snapshot_ack, p.snapshot_ack);
            assert_eq!(back.newest_tick, p.newest_tick);
            assert_eq!(back.view_lag, p.view_lag);
            assert_eq!(back.inputs.len(), p.inputs.len());
            for (a, b) in p.inputs.iter().zip(&back.inputs) {
                assert!(a.bits_eq(b), "{a:?} came back {b:?}");
            }
        }
        // -0.0 is not +0.0 to the fingerprint, and not to the wire.
        let i = InputState {
            turn: -0.0,
            ..Default::default()
        };
        let back = InputPacket::decode(
            &InputPacket {
                snapshot_ack: None,
                newest_tick: 0,
                inputs: vec![i],
                view_lag: None,
            }
            .encode(),
        )
        .unwrap();
        assert_eq!(back.inputs[0].turn.to_bits(), (-0.0f32).to_bits());
    }

    /// Input bandwidth, the plan's 3 to 4 KB/s up: 60 packets a second,
    /// each repeating the unacknowledged ticks (182 Hz, so about three
    /// ticks a frame share one input). Printed with `--nocapture`.
    #[test]
    fn input_packet_sizes() {
        let mut rng = Lcg(22);
        let ticks_per_frame = 3;
        for (label, analogue) in [("keyboard", false), ("four analogue axes", true)] {
            for unacked_frames in [1usize, 3, 10] {
                let mut inputs = Vec::new();
                for _ in 0..unacked_frames {
                    let mut i = random_input(&mut rng);
                    for a in [
                        &mut i.throttle,
                        &mut i.turn,
                        &mut i.torso_pan,
                        &mut i.torso_tilt,
                        &mut i.strafe,
                    ] {
                        *a = if analogue {
                            rng.range(-0.99, 0.99) as f32
                        } else {
                            [0.0, 1.0, -1.0][(rng.next() % 3) as usize]
                        };
                    }
                    for _ in 0..ticks_per_frame {
                        inputs.push(i);
                    }
                }
                // A frame's alignment bit (protocol 29) and its held group
                // keys (protocol 30): a flag, and a byte when one is held;
                // the grid's presses (item 29): a flag, and five bits; the
                // sideways demand (item 30), a fifth axis, two bits; the
                // MASC's press (protocol 32), a button.
                let late_bits: usize = inputs
                    .iter()
                    .step_by(ticks_per_frame)
                    .map(|i| {
                        6 + if i.fire_groups != 0 { 8 } else { 0 }
                            + if i.group_grid != 0 { 5 } else { 0 }
                    })
                    .sum();
                let p = InputPacket {
                    snapshot_ack: Some(4000),
                    newest_tick: 100_000,
                    inputs,
                    view_lag: Some(40),
                };
                let bytes = p.encode().len();
                println!(
                    "input, {label}, {unacked_frames} frames unacknowledged: {bytes} bytes, {} B/s at 60 Hz",
                    bytes * 60
                );
                // The header's 8, the view lag's byte (protocol 16: its
                // presence bit and a one-byte var for a lag under 128
                // ticks), 4 a frame's input, and a frame's later fields
                // (the alignment's press, protocol 29: the twelfth button;
                // the held group keys, protocol 30; the grid's flag, item
                // 29).
                if !analogue {
                    assert!(
                        bytes <= 8 + 1 + 4 * unacked_frames + late_bits.div_ceil(8),
                        "{bytes}"
                    );
                }
            }
        }
    }

    #[test]
    fn snapshots_round_trip_with_events_and_private_blocks() {
        let mut tx = DeltaSender::new(32);
        let mut rx = DeltaReceiver::new(32);
        let view: View = [
            (4, ActorState::default()),
            (
                9,
                ActorState {
                    class: 3,
                    ..Default::default()
                },
            ),
        ]
        .into_iter()
        .collect();
        let s = Snapshot {
            watched: Some(WatchedStatus {
                actor: 519,
                heat: 312,
                ammo: vec![20, 0, 7],
                weapon_cycles: vec![0, 90, 255],
                armour: vec![40, 0, 12, 12, 9, 9, 30, 30],
                internal: vec![9, 0, 20, 14, 10, 10, 18, 18],
            }),
            seq: 1,
            tick: 5000,
            input_ack: Some(4990),
            input_repeats: Some(3),
            dropped: 182,
            scenery: vec![
                SceneryPose {
                    task: 2,
                    rows: [
                        [1.0, 0.0, 0.0, 1234.5],
                        [0.0, 0.5, -0.25, -7.0],
                        [0.0, 0.25, 0.5, 9.0e5],
                    ],
                    unposed: false,
                },
                SceneryPose {
                    task: 300,
                    rows: [[-3.5, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4]],
                    unposed: true,
                },
            ],
            view,
            events: vec![
                Event::Fire(FireEvent {
                    id: 70,
                    tick: 4995,
                    shooter: 4,
                    weapon: 2,
                    aim: [1, 2, 3],
                    target: Some(9),
                    first_of_cycle: true,
                }),
                Event::Fire(FireEvent {
                    id: 71,
                    tick: 4996,
                    shooter: 4,
                    weapon: 3,
                    aim: [4, 5, 6],
                    target: None,
                    first_of_cycle: false,
                }),
                Event::Impact(ImpactEvent {
                    id: 72,
                    tick: 5001,
                    position: [0xff_ffff, 0, 5],
                    kind: 1,
                    target: Some(9),
                    shooter: 4,
                }),
                Event::Told(ToldEvent {
                    id: 73,
                    tick: 5001,
                    slot: 2,
                    cue: Cue::Hit {
                        damage: 0.75f32.to_bits(),
                        heat: 2.0f32.to_bits(),
                        section: 3,
                    },
                }),
                Event::Told(ToldEvent {
                    id: 74,
                    tick: 5002,
                    slot: 2,
                    cue: Cue::Jolt {
                        vector: [1.0f32.to_bits(), (-0.5f32).to_bits(), 0],
                    },
                }),
                Event::Told(ToldEvent {
                    id: 75,
                    tick: 5003,
                    slot: 2,
                    cue: Cue::Dip { ticks: 12 },
                }),
                Event::Told(ToldEvent {
                    id: 76,
                    tick: 5003,
                    slot: 2,
                    cue: Cue::Sound {
                        resource: 257,
                        options: 0x0100,
                        at: Some([8_388_608, 0xff_ffff, 0]),
                    },
                }),
                Event::Told(ToldEvent {
                    id: 77,
                    tick: 5003,
                    slot: 2,
                    cue: Cue::Sound {
                        resource: -1,
                        options: 0,
                        at: None,
                    },
                }),
                Event::Told(ToldEvent {
                    id: 78,
                    tick: 5004,
                    slot: 2,
                    cue: Cue::Line {
                        line: 41,
                        tail: 2,
                        index: 7,
                    },
                }),
                Event::Told(ToldEvent {
                    id: 79,
                    tick: 5004,
                    slot: 2,
                    cue: Cue::Spoken {
                        head: 607,
                        tail: Some(-3),
                    },
                }),
                Event::Told(ToldEvent {
                    id: 80,
                    tick: 5004,
                    slot: 2,
                    cue: Cue::Spoken {
                        head: 178,
                        tail: None,
                    },
                }),
            ],
            own: Some(OwnStatus {
                heat: 300,
                ammo: vec![20, 0],
                weapon_cycles: vec![255, 0, 128],
                armour: vec![10; 8],
                internal: vec![5; 8],
                motion: Some(crate::motion::OwnMotion {
                    ticks: 4_000,
                    position: [1.5, -2.25, 3.0],
                    heading: 90.0,
                    flags: OwnMotion::FLAG_SUPPORTED,
                    ..Default::default()
                }),
                ending: PilotEnding::RegenerationOffered,
                lock: OwnLock {
                    dwell_ticks: 361,
                    acquiring: true,
                    locked: false,
                    in_cone: true,
                },
                damage: OwnDamage {
                    sections: vec![[1, 2, 3]; 8],
                    weapons: 0b100,
                    criticals: vec![0xfff; 8],
                    jump_jets: 4,
                    rounds: vec![20, 0],
                    ..OwnDamage::default()
                },
                locked_on_by: vec![523, 70_000],
                groups: OwnGroups {
                    group_fire: 0b1_0010,
                    chain_fire: false,
                    // Item 29's sets and cursor (`RULE` 142): a weapon in
                    // two groups, one in none, one in group 5.
                    shared: Some(SharedGroups {
                        sets: vec![0b0_0101, 0, 0b1_0000],
                        row: Some(1),
                        column: 4,
                        followed: None,
                    }),
                },
            }),
            target: Some(TargetStatus {
                target: 9,
                armour: vec![200; 8],
                internal: vec![255; 8],
            }),
        };
        let bytes = s.encode(&mut tx);
        assert_eq!(Snapshot::decode(&bytes, &mut rx).unwrap(), s);
        let bare = Snapshot {
            seq: 2,
            tick: 5006,
            ..Default::default()
        };
        tx.acknowledge(1);
        let bytes = bare.encode(&mut tx);
        assert_eq!(Snapshot::decode(&bytes, &mut rx).unwrap(), bare);
    }

    /// **A snapshot within a budget** carries the first events that fit,
    /// exactly: never over the budget (but where nothing could fit), and
    /// one more event would have been. It decodes to what it says it
    /// carried, the private blocks after the events intact.
    #[test]
    fn a_snapshot_within_a_budget_carries_as_many_events_as_fit() {
        let mut id = 5u32;
        let events: Vec<Event> = (0..400u32)
            .map(|n| {
                // Gaps of 1 to 300, so an id's gap takes one or two bytes.
                id += 1 + n % 3 + if n % 50 == 0 { 300 } else { 0 };
                if n % 3 == 0 {
                    Event::Impact(ImpactEvent {
                        id,
                        tick: 5000 - n % 7,
                        position: [n * 1_001, n, 0xff_0000 - n],
                        kind: (n % 5) as u8,
                        target: (n % 2 == 0).then_some(n % 9),
                        shooter: n % 11,
                    })
                } else {
                    Event::Fire(FireEvent {
                        id,
                        tick: 5000,
                        shooter: n % 11,
                        weapon: (n % 6) as u8,
                        aim: [n * 77, 3, n],
                        target: (n % 4 == 0).then_some(n % 9),
                        first_of_cycle: n % 2 == 0,
                    })
                }
            })
            .collect();
        let full = Snapshot {
            seq: 3,
            tick: 5000,
            input_ack: Some(4990),
            view: [(4, ActorState::default())].into_iter().collect(),
            events,
            own: Some(OwnStatus {
                heat: 300,
                ammo: vec![20, 0],
                armour: vec![10; 8],
                internal: vec![5; 8],
                ..Default::default()
            }),
            target: Some(TargetStatus {
                target: 9,
                armour: vec![200; 8],
                internal: vec![255; 8],
            }),
            ..Default::default()
        };
        let whole = full.encode(&mut DeltaSender::new(32)).len();
        let mut carried_some = 0;
        for budget in (20..whole + 40).step_by(13) {
            let mut s = full.clone();
            let bytes = s.encode_within(&mut DeltaSender::new(32), budget);
            let n = s.events.len();
            assert_eq!(s.events[..], full.events[..n], "a run from the first");
            assert!(bytes.len() <= budget || n == 0, "{budget}: {}", bytes.len());
            if n < full.events.len() {
                let mut more = full.clone();
                more.events.truncate(n + 1);
                let over = more.encode(&mut DeltaSender::new(32)).len();
                assert!(over > budget, "{budget}: {n} carried, {} fit", n + 1);
            } else {
                assert_eq!(bytes.len(), whole);
            }
            assert_eq!(
                Snapshot::decode(&bytes, &mut DeltaReceiver::new(32)).unwrap(),
                s
            );
            carried_some += usize::from(n > 0 && n < full.events.len());
        }
        assert!(carried_some > 50, "{carried_some}");
    }

    /// **The movement state against the acknowledged snapshot's**
    /// (protocol 6): a pilot walking, 30 % of the snapshots lost and the
    /// acknowledgements late, every snapshot that arrives decodes to the
    /// server's state bit for bit, against whichever baseline the server
    /// chose; a snapshot whose baseline carried no state goes in full.
    #[test]
    fn the_movement_state_rides_the_baseline_through_loss() {
        let mut rng = Lcg(31);
        let mut tx = DeltaSender::new(32);
        let mut rx = DeltaReceiver::new(32);
        let mut m = OwnMotion {
            ticks: 1_000,
            position: [1_234.5, 87.25, -55_000.125],
            heading: 90.0,
            flags: OwnMotion::FLAG_SUPPORTED,
            ..Default::default()
        };
        let mut arrived = 0u32;
        let mut acks = std::collections::VecDeque::new();
        for seq in 1..=600u32 {
            m.ticks += 6;
            m.position[0] += 3.0 + (rng.next() % 100) as f32 / 37.0;
            m.position[2] -= 1.5;
            m.integrated = m.position;
            m.previous_heading = m.heading;
            m.heading = (m.heading + 0.25) % 360.0;
            m.velocity = [0.5, 0.0, -0.25 - (seq % 7) as f32 / 64.0];
            m.ramps[0].last_tick = m.ticks - 1;
            let s = Snapshot {
                seq,
                tick: 5_000 + 6 * seq,
                own: Some(OwnStatus {
                    motion: (seq % 50 != 0).then_some(m),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let bytes = s.encode(&mut tx);
            if rng.next() % 10 < 3 {
                continue;
            }
            let back = Snapshot::decode(&bytes, &mut rx).expect("decodes");
            assert_eq!(back, s, "snapshot {seq}");
            arrived += 1;
            acks.push_back(seq);
            if acks.len() > 3 {
                tx.acknowledge(acks.pop_front().expect("an ack"));
            }
        }
        assert!(arrived > 350, "{arrived}");
    }

    #[test]
    fn hostile_messages_are_errors_not_panics() {
        let mut rng = Lcg(23);
        let mut rx = DeltaReceiver::new(4);
        for _ in 0..20_000 {
            let len = (rng.next() % 64) as usize;
            let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            let _ = ClientReliable::decode(&bytes);
            let _ = ServerReliable::decode(&bytes);
            let _ = InputPacket::decode(&bytes);
            let _ = Snapshot::decode(&bytes, &mut rx);
        }
    }

    #[test]
    fn the_handshake_refuses_each_mismatch_with_its_reason() {
        let terms = HandshakeTerms {
            build: "b1".into(),
            prj_hash: hash(1),
            mwm_hash: hash(2),
            packages: vec![PackageHash {
                name: "p".into(),
                hash: hash(3),
            }],
        };
        let ok = ClientHello {
            protocol: PROTOCOL_VERSION,
            build: "b1".into(),
            addons: [7; 32],
            prj_hash: hash(1),
            display_name: "Pilot".into(),
            mech: String::new(),
            public_key: [0; 32],
            proof: [0; 64],
            password: [0; 32],
            design: None,
        };
        assert!(terms.check_hello(&ok).is_ok());
        let reason = |h: ClientHello| terms.check_hello(&h).unwrap_err().reason;
        assert_eq!(
            reason(ClientHello {
                protocol: PROTOCOL_VERSION + 1,
                ..ok.clone()
            }),
            RefuseReason::Protocol
        );
        assert_eq!(
            reason(ClientHello {
                build: "b2".into(),
                ..ok.clone()
            }),
            RefuseReason::Build
        );
        assert_eq!(
            reason(ClientHello {
                prj_hash: hash(9),
                ..ok.clone()
            }),
            RefuseReason::Archive
        );
        assert_eq!(
            reason(ClientHello {
                display_name: " ".into(),
                ..ok.clone()
            }),
            RefuseReason::BadName
        );
        assert_eq!(
            reason(ClientHello {
                display_name: "x".repeat(33),
                ..ok.clone()
            }),
            RefuseReason::BadName
        );
        let ready = ClientReady {
            mwm_hash: hash(2),
            packages: terms.packages.clone(),
        };
        assert!(terms.check_ready(&ready).is_ok());
        assert_eq!(
            terms
                .check_ready(&ClientReady {
                    mwm_hash: hash(8),
                    ..ready.clone()
                })
                .unwrap_err()
                .reason,
            RefuseReason::Map
        );
        assert_eq!(
            terms
                .check_ready(&ClientReady {
                    packages: vec![],
                    ..ready.clone()
                })
                .unwrap_err()
                .reason,
            RefuseReason::Packages
        );
        // ADR 0251: a server's sheets, by what the simulation reads. The
        // same collision agrees; another corner, seat or chunk does not,
        // and a client holding such a set is refused, naming the sheet.
        let digest = "ab".repeat(32);
        let key = "cd".repeat(32);
        let sheet = |digest: &str, seat, chunk| {
            PackageHash::of_sheet("TL1SIGCB", &key, digest, seat, chunk)
        };
        let ours = sheet(&digest, None, 4_096);
        assert_eq!(ours, sheet(&digest, None, 4_096));
        assert_eq!(ours.name, format!("TL1SIGCB-{key}"));
        assert!(ours.name.len() <= 128);
        for other in [
            sheet(&"ef".repeat(32), None, 4_096),
            sheet(&digest, Some(0), 4_096),
            sheet(&digest, None, 2_048),
        ] {
            assert_eq!(other.name, ours.name);
            assert_ne!(other.hash, ours.hash);
            let terms = HandshakeTerms {
                packages: vec![ours.clone()],
                ..terms.clone()
            };
            let refusal = terms
                .check_ready(&ClientReady {
                    packages: vec![other],
                    ..ready.clone()
                })
                .unwrap_err();
            assert_eq!(refusal.reason, RefuseReason::Packages);
            assert_eq!(refusal.detail, ours.name);
        }
        for r in RefuseReason::ALL {
            assert!(!r.explain().is_empty());
        }
    }

    /// **Protocol 34 and 33 refuse each other** (ADR 0332: the co-op loan in
    /// a lobby's roster, which a 33 client cannot read; before it, the MASC's
    /// gauge, 33 against 32): a server of either side refuses a hello of the
    /// other by the protocol, saying both numbers, whatever else matches.
    #[test]
    fn protocol_34_and_33_refuse_each_other() {
        assert_eq!(PROTOCOL_VERSION, 34, "the loan's one protocol change");
        let terms = HandshakeTerms {
            build: "b1".into(),
            prj_hash: hash(1),
            mwm_hash: hash(2),
            packages: Vec::new(),
        };
        let hello = |protocol| ClientHello {
            protocol,
            build: "b1".into(),
            addons: [7; 32],
            prj_hash: hash(1),
            display_name: "Pilot".into(),
            mech: String::new(),
            public_key: [0; 32],
            proof: [0; 64],
            password: [0; 32],
            design: None,
        };
        assert!(terms.check_hello(&hello(34)).is_ok());
        let refused = terms.check_hello(&hello(33)).unwrap_err();
        assert_eq!(refused.reason, RefuseReason::Protocol);
        assert_eq!(refused.detail, "server 34, client 33");
        // The hello crosses the wire with its number: a 33 client's
        // reaches a 34 server as 33.
        let m = ClientReliable::Hello(Box::new(hello(33)));
        let ClientReliable::Hello(back) = ClientReliable::decode(&m.encode()).unwrap() else {
            panic!("a hello");
        };
        assert_eq!(back.protocol, 33);
    }

    /// **The join carries an optional design** (protocol 30, the owner's
    /// decision of 17 December): a hello without one is the hello as before
    /// with one bit more; with one, its bytes cross whole, and one past
    /// [`MAX_DESIGN_BYTES`] does not decode. The refusal for a design has
    /// its own reason in the same four bits. The welcome says whether the
    /// server seats designs and which slots fly one, and a slot's design
    /// changing in the match is a message of its own.
    #[test]
    fn a_join_carries_an_optional_design() {
        let hello = |design: Option<Vec<u8>>| ClientHello {
            protocol: PROTOCOL_VERSION,
            build: "b1".into(),
            addons: [7; 32],
            prj_hash: hash(1),
            display_name: "Pilot".into(),
            mech: "tbr00std".into(),
            public_key: [0; 32],
            proof: [0; 64],
            password: [0; 32],
            design,
        };
        let plain = ClientReliable::Hello(Box::new(hello(None)));
        assert_eq!(ClientReliable::decode(&plain.encode()).unwrap(), plain);
        let design: Vec<u8> = (0..900).map(|i| (i * 7) as u8).collect();
        let with = ClientReliable::Hello(Box::new(hello(Some(design.clone()))));
        assert_eq!(ClientReliable::decode(&with.encode()).unwrap(), with);
        assert!(with.encode().len() >= plain.encode().len() + design.len());
        // Bounded: one byte past the limit is refused by the reader.
        let huge = ClientReliable::Hello(Box::new(hello(Some(vec![1; MAX_DESIGN_BYTES + 1]))));
        assert!(ClientReliable::decode(&huge.encode()).is_err());
        let most = ClientReliable::Hello(Box::new(hello(Some(vec![1; MAX_DESIGN_BYTES]))));
        assert_eq!(ClientReliable::decode(&most.encode()).unwrap(), most);

        // The refusal, in the four bits, with its explanation.
        assert!(RefuseReason::ALL.contains(&RefuseReason::Design));
        assert_eq!(RefuseReason::Design as u8, 10);
        let refused = ServerReliable::Refusal(Refusal {
            reason: RefuseReason::Design,
            detail: "This server flies stock configurations only.".into(),
        });
        assert_eq!(ServerReliable::decode(&refused.encode()).unwrap(), refused);
        assert!(!RefuseReason::Design.explain().is_empty());

        // The welcome's designs, and a slot's design in the match.
        let welcome = ServerReliable::Welcome(ServerWelcome {
            team_chat: false,
            protocol: PROTOCOL_VERSION,
            build: "b1".into(),
            prj_hash: hash(1),
            map: "bet1scn1".into(),
            mwm_hash: hash(2),
            packages: vec![],
            launch: vec![1, 2, 3],
            ruleset: vec![4],
            slot: 1,
            team: 0,
            tick: 7,
            seats: vec![],
            pilot_slots: 2,
            custom_designs: true,
            designs: vec![SlotDesign {
                slot: 0,
                mech: vec![9; 300],
                livery: None,
            }],
        });
        assert_eq!(ServerReliable::decode(&welcome.encode()).unwrap(), welcome);
        for message in [
            ServerReliable::Design(SlotDesign {
                slot: 3,
                mech: vec![5; 40],
                livery: None,
            }),
            // Back to the slot's own configuration.
            ServerReliable::Design(SlotDesign {
                slot: 3,
                mech: Vec::new(),
                livery: None,
            }),
        ] {
            assert_eq!(ServerReliable::decode(&message.encode()).unwrap(), message);
        }
    }

    /// **A seated design says what it wears** (protocol 31, ADR 0287): the
    /// scheme, the number and the coating the server read from the joiner's
    /// design cross with the Mech record, in the welcome and on their own,
    /// each choice or its default; a design with no livery crosses with
    /// none. A name longer than a livery's is not read.
    #[test]
    fn a_seated_design_says_what_it_wears() {
        let painted = SlotDesign {
            slot: 2,
            mech: vec![7; 60],
            livery: Some(SlotLivery {
                scheme: Some("tiger desert".into()),
                number: Some(42),
                visor: Some("gold".into()),
            }),
        };
        let partial = SlotDesign {
            slot: 1,
            mech: vec![3; 20],
            livery: Some(SlotLivery {
                scheme: None,
                number: None,
                visor: Some("dark".into()),
            }),
        };
        let plain = SlotDesign {
            slot: 0,
            mech: vec![1; 10],
            livery: None,
        };
        for design in [&painted, &partial, &plain] {
            let message = ServerReliable::Design(design.clone());
            assert_eq!(ServerReliable::decode(&message.encode()).unwrap(), message);
        }
        let too_long = ServerReliable::Design(SlotDesign {
            livery: Some(SlotLivery {
                scheme: Some("x".repeat(MAX_LIVERY_NAME_BYTES + 1)),
                ..SlotLivery::default()
            }),
            ..painted
        });
        assert!(ServerReliable::decode(&too_long.encode()).is_err());
    }
}
