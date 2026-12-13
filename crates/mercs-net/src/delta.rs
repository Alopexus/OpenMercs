//! The snapshot's delta encoder: per actor, per field, against the last
//! snapshot the client acknowledged.
//!
//! A [`View`] is what one client may see at one tick: the public state of
//! every relevant actor, keyed by the server's actor id. A delta against a
//! baseline view writes only the actors that changed, and of each only the
//! fields that changed:
//!
//! - an actor in both views with every field equal is not written at all;
//! - an actor in both with some fields changed is written as a field mask,
//!   each changed field as a short signed difference when it fits and in
//!   full when it does not;
//! - an actor new to the view is written in full;
//! - an actor gone from the view is written as its id alone (*An actor
//!   leaving relevance is removed by id; its position is not kept warm*).
//!
//! The baseline must be one the client holds, so it is the last snapshot
//! the client **acknowledged** ([`DeltaSender`]); a client that has
//! acknowledged nothing recent is sent a full view.
//!
//! Each side also keeps, with each snapshot's view, **the pilot's own
//! movement state** it carried ([`crate::motion::OwnMotion`], protocol 5),
//! so the next is written against the baseline's
//! ([`DeltaSender::baseline_motion`], [`DeltaReceiver::baseline_motion`]),
//! and **his Mech's damage** ([`crate::damage::OwnDamage`], protocol 11) the
//! same way ([`DeltaSender::baseline_damage`],
//! [`DeltaReceiver::baseline_damage`]).

use std::collections::{BTreeMap, VecDeque};

use crate::bits::{BitError, BitReader, BitWriter, unzigzag, zigzag};
use crate::damage::OwnDamage;
use crate::motion::OwnMotion;

/// What a snapshot carried of the pilot's own Mech, kept with its view:
/// what the next is written against.
#[derive(Debug, Clone, Default)]
struct Kept {
    motion: Option<OwnMotion>,
    damage: Option<OwnDamage>,
}

/// The server's identifier for an actor, stable while it lives.
pub type ActorId = u32;

/// The public state of one actor as drawn by other clients: quantised
/// codes (see [`crate::quant`]), never floats, so equality is exact and a
/// field either changed or did not.
///
/// What is **not** here is the point (*Only what a player is entitled to
/// know*): no heat, ammunition, loadout, armour or internal damage. Those
/// travel in [`crate::msg::OwnStatus`] to the player who owns the Mech and
/// in [`crate::msg::TargetStatus`] to a player who has it locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActorState {
    /// What to draw: a chassis or object class index the launch defines.
    pub class: u16,
    /// [`crate::quant::POSITION`] per axis, 24 bits.
    pub position: [u32; 3],
    /// [`crate::quant::VELOCITY`] per axis, 16 bits.
    pub velocity: [u16; 3],
    /// [`crate::quant::HEADING`], 16 bits.
    pub heading: u16,
    /// [`crate::quant::TORSO_ANGLE`], 12 bits.
    pub torso_yaw: u16,
    /// [`crate::quant::TORSO_ANGLE`], 12 bits.
    pub torso_pitch: u16,
    /// [`crate::quant::ANIMATION_PHASE`], 8 bits.
    pub phase: u8,
    /// Drawn states as bits (jumping, jets lit, shut down, fallen,
    /// destroyed...); a later layer names them.
    pub flags: u8,
    /// Visible damage, two bits a section (intact, damaged, destroyed) for
    /// eight sections: what is drawn (a lost arm, a smoking torso), not the
    /// armour and structure behind it.
    pub visible_damage: u16,
}

/// How a field is written: its full width, and the width of the signed
/// difference tried first (0 for none: a changed field goes in full).
#[derive(Debug, Clone, Copy)]
struct FieldCodec {
    bits: u32,
    small: u32,
    /// Differences taken around the field's range (an angle or phase).
    cyclic: bool,
}

impl FieldCodec {
    const fn new(bits: u32, small: u32, cyclic: bool) -> Self {
        Self {
            bits,
            small,
            cyclic,
        }
    }

    fn difference(&self, base: u64, value: u64) -> i64 {
        let d = value as i64 - base as i64;
        if self.cyclic {
            // Wrap into [-2^(bits-1), 2^(bits-1)).
            let range = 1i64 << self.bits;
            let half = range / 2;
            (d + half).rem_euclid(range) - half
        } else {
            d
        }
    }

    fn apply(&self, base: u64, difference: i64) -> Result<u64, BitError> {
        let v = base as i64 + difference;
        if self.cyclic {
            Ok(v.rem_euclid(1i64 << self.bits) as u64)
        } else if v < 0 || v >= (1i64 << self.bits) {
            Err(BitError::Invalid)
        } else {
            Ok(v as u64)
        }
    }

    /// The changed field: `0` and the zigzagged difference in `small` bits
    /// when it fits, else `1` and the value in full. (The changed bit
    /// before it is the mask's.)
    fn write(&self, w: &mut BitWriter, base: u64, value: u64) {
        if self.small > 0 {
            let z = zigzag(self.difference(base, value));
            if z < 1u64 << self.small {
                w.write_bool(false);
                w.write_bits(z, self.small);
                return;
            }
            w.write_bool(true);
        }
        w.write_bits(value, self.bits);
    }

    fn read(&self, r: &mut BitReader, base: u64) -> Result<u64, BitError> {
        if self.small > 0 && !r.read_bool()? {
            let d = unzigzag(r.read_bits(self.small)?);
            return self.apply(base, d);
        }
        r.read_bits(self.bits)
    }
}

/// The fields of [`ActorState`] in wire order, with their codecs. The
/// short differences are sized for a baseline up to about six snapshots
/// old at 30 Hz (the acknowledged snapshot at 150 ms of round trip): a
/// position moves under 5.1 m (a running Mech covers about 1.4 m a
/// snapshot), a heading turns under 2.8 degrees a snapshot's worth.
const FIELDS: [FieldCodec; 13] = [
    FieldCodec::new(16, 0, false),  // class
    FieldCodec::new(24, 10, false), // position x
    FieldCodec::new(24, 10, false), // position y
    FieldCodec::new(24, 10, false), // position z
    FieldCodec::new(16, 8, false),  // velocity x
    FieldCodec::new(16, 8, false),  // velocity y
    FieldCodec::new(16, 8, false),  // velocity z
    FieldCodec::new(16, 11, true),  // heading
    FieldCodec::new(12, 7, true),   // torso yaw
    FieldCodec::new(12, 7, true),   // torso pitch
    FieldCodec::new(8, 6, true),    // animation phase
    FieldCodec::new(8, 0, false),   // flags
    FieldCodec::new(16, 0, false),  // visible damage
];

impl ActorState {
    fn fields(&self) -> [u64; 13] {
        [
            u64::from(self.class),
            u64::from(self.position[0]),
            u64::from(self.position[1]),
            u64::from(self.position[2]),
            u64::from(self.velocity[0]),
            u64::from(self.velocity[1]),
            u64::from(self.velocity[2]),
            u64::from(self.heading),
            u64::from(self.torso_yaw),
            u64::from(self.torso_pitch),
            u64::from(self.phase),
            u64::from(self.flags),
            u64::from(self.visible_damage),
        ]
    }

    fn from_fields(f: [u64; 13]) -> Self {
        Self {
            class: f[0] as u16,
            position: [f[1] as u32, f[2] as u32, f[3] as u32],
            velocity: [f[4] as u16, f[5] as u16, f[6] as u16],
            heading: f[7] as u16,
            torso_yaw: f[8] as u16,
            torso_pitch: f[9] as u16,
            phase: f[10] as u8,
            flags: f[11] as u8,
            visible_damage: f[12] as u16,
        }
    }

    /// Mask out bits above each field's width, so a caller's out-of-range
    /// code cannot widen a field on the wire.
    pub fn masked(self) -> Self {
        let mut f = self.fields();
        for (v, c) in f.iter_mut().zip(FIELDS) {
            *v &= (1u64 << c.bits) - 1;
        }
        Self::from_fields(f)
    }

    /// Every field in full: 208 bits, 26 bytes.
    pub fn write_full(&self, w: &mut BitWriter) {
        for (v, c) in self.masked().fields().into_iter().zip(FIELDS) {
            w.write_bits(v, c.bits);
        }
    }

    pub fn read_full(r: &mut BitReader) -> Result<Self, BitError> {
        let mut f = [0u64; 13];
        for (v, c) in f.iter_mut().zip(FIELDS) {
            *v = r.read_bits(c.bits)?;
        }
        Ok(Self::from_fields(f))
    }

    /// `false` (nothing written) when equal to `base`.
    pub fn write_delta(&self, base: &Self, w: &mut BitWriter) -> bool {
        let (cur, old) = (self.masked().fields(), base.masked().fields());
        if cur == old {
            return false;
        }
        for i in 0..FIELDS.len() {
            let changed = cur[i] != old[i];
            w.write_bool(changed);
            if changed {
                FIELDS[i].write(w, old[i], cur[i]);
            }
        }
        true
    }

    pub fn read_delta(base: &Self, r: &mut BitReader) -> Result<Self, BitError> {
        let old = base.masked().fields();
        let mut f = old;
        for i in 0..FIELDS.len() {
            if r.read_bool()? {
                f[i] = FIELDS[i].read(r, old[i])?;
            }
        }
        Ok(Self::from_fields(f))
    }
}

/// What one client sees at one tick: every relevant actor's public state.
pub type View = BTreeMap<ActorId, ActorState>;

/// A record's kind, two bits.
const OP_CHANGED: u64 = 0;
const OP_NEW: u64 = 1;
const OP_REMOVED: u64 = 2;
const OP_END: u64 = 3;

/// The most actors a view may hold, so a hostile packet cannot make the
/// receiver allocate without bound.
pub const MAX_ACTORS: usize = 4096;

/// Write `current` as a delta against `base` (or in full against an empty
/// baseline): records in id order, each a two-bit kind and the id as a gap
/// from the previous record's.
pub fn write_view_delta(base: &View, current: &View, w: &mut BitWriter) {
    let mut last: Option<ActorId> = None;
    let mut record = |w: &mut BitWriter, op: u64, id: ActorId| {
        w.write_bits(op, 2);
        let gap = match last {
            None => u64::from(id),
            Some(prev) => u64::from(id - prev - 1),
        };
        w.write_var(gap);
        last = Some(id);
    };
    let mut b = base.iter().peekable();
    let mut c = current.iter().peekable();
    loop {
        match (b.peek(), c.peek()) {
            (None, None) => break,
            (Some(&(&bid, _)), None) => {
                record(w, OP_REMOVED, bid);
                b.next();
            }
            (None, Some(&(&cid, state))) => {
                record(w, OP_NEW, cid);
                state.write_full(w);
                c.next();
            }
            (Some(&(&bid, old)), Some(&(&cid, state))) => {
                if bid < cid {
                    record(w, OP_REMOVED, bid);
                    b.next();
                } else if cid < bid {
                    record(w, OP_NEW, cid);
                    state.write_full(w);
                    c.next();
                } else {
                    if state.masked() != old.masked() {
                        record(w, OP_CHANGED, cid);
                        state.write_delta(old, w);
                    }
                    b.next();
                    c.next();
                }
            }
        }
    }
    w.write_bits(OP_END, 2);
}

/// Read what [`write_view_delta`] wrote against the same `base`.
pub fn read_view_delta(base: &View, r: &mut BitReader) -> Result<View, BitError> {
    let mut view = base.clone();
    let mut last: Option<ActorId> = None;
    loop {
        let op = r.read_bits(2)?;
        if op == OP_END {
            return Ok(view);
        }
        let gap = r.read_var()?;
        let id = match last {
            None => gap,
            Some(prev) => u64::from(prev) + 1 + gap,
        };
        let id = ActorId::try_from(id).map_err(|_| BitError::Invalid)?;
        last = Some(id);
        match op {
            OP_CHANGED => {
                let old = view.get(&id).ok_or(BitError::Invalid)?;
                let new = ActorState::read_delta(old, r)?;
                view.insert(id, new);
            }
            OP_NEW => {
                if view.len() >= MAX_ACTORS {
                    return Err(BitError::TooLong);
                }
                view.insert(id, ActorState::read_full(r)?);
            }
            _ => {
                view.remove(&id).ok_or(BitError::Invalid)?;
            }
        }
    }
}

/// The server's side for one client: the views it sent, by snapshot
/// number, and the newest the client acknowledged.
#[derive(Debug, Clone)]
pub struct DeltaSender {
    sent: VecDeque<(u32, View, Kept)>,
    acked: Option<u32>,
    /// Views kept; a baseline older than this is gone and the next
    /// snapshot goes in full.
    window: usize,
    /// The movement state written against the baseline's (protocol 6);
    /// off, in full every time (a measurement's control).
    motion_delta: bool,
}

impl DeltaSender {
    /// `window` snapshots kept (32 is about a second at 30 Hz).
    pub fn new(window: usize) -> Self {
        Self {
            sent: VecDeque::with_capacity(window),
            acked: None,
            motion_delta: true,
            window: window.max(1),
        }
    }

    /// The client acknowledged snapshot `seq`. Older or unknown
    /// acknowledgements are ignored.
    pub fn acknowledge(&mut self, seq: u32) {
        if self.acked.is_some_and(|a| seq <= a) {
            return;
        }
        if self.sent.iter().any(|(s, _, _)| *s == seq) {
            self.acked = Some(seq);
        }
    }

    /// The baseline the next snapshot will be written against.
    pub fn baseline(&self) -> Option<u32> {
        let acked = self.acked?;
        self.sent
            .iter()
            .any(|(s, _, _)| *s == acked)
            .then_some(acked)
    }

    /// The movement state the baseline carried, if it carried one: what
    /// the next snapshot's is written against.
    pub fn baseline_motion(&self) -> Option<&OwnMotion> {
        if !self.motion_delta {
            return None;
        }
        let b = self.baseline()?;
        self.sent
            .iter()
            .find(|(s, _, _)| *s == b)
            .and_then(|(_, _, k)| k.motion.as_ref())
    }

    /// The damage the baseline carried, if it carried one: what the next
    /// snapshot's is written against.
    pub fn baseline_damage(&self) -> Option<&OwnDamage> {
        let b = self.baseline()?;
        self.sent
            .iter()
            .find(|(s, _, _)| *s == b)
            .and_then(|(_, _, k)| k.damage.as_ref())
    }

    /// Keep `damage` with snapshot `seq`, the one just written.
    pub fn keep_damage(&mut self, seq: u32, damage: Option<OwnDamage>) {
        if let Some(entry) = self.sent.iter_mut().find(|(s, _, _)| *s == seq) {
            entry.2.damage = damage;
        }
    }

    /// **Write the movement state in full every time** (`false`), as
    /// protocol 3 did: the control for measuring what the baseline saves.
    /// The receiver reads either.
    pub fn set_motion_delta(&mut self, on: bool) {
        self.motion_delta = on;
    }

    /// Keep `motion` with snapshot `seq`, the one just written.
    pub fn keep_motion(&mut self, seq: u32, motion: Option<OwnMotion>) {
        if let Some(entry) = self.sent.iter_mut().find(|(s, _, _)| *s == seq) {
            entry.2.motion = motion;
        }
    }

    /// Write snapshot `seq` of `view`: the baseline's number (`0` bit for
    /// none), then the records. `seq` must increase.
    pub fn write(&mut self, seq: u32, view: &View, w: &mut BitWriter) {
        let empty = View::new();
        let base = match self.baseline() {
            Some(b) => {
                w.write_bool(true);
                w.write_u32(b);
                &self
                    .sent
                    .iter()
                    .find(|(s, _, _)| *s == b)
                    .expect("baseline kept")
                    .1
            }
            None => {
                w.write_bool(false);
                &empty
            }
        };
        write_view_delta(base, view, w);
        if self.sent.len() == self.window {
            self.sent.pop_front();
        }
        self.sent.push_back((seq, view.clone(), Kept::default()));
    }
}

/// The client's side: the views it decoded, by snapshot number, any of
/// which the server may name as a baseline.
#[derive(Debug, Clone)]
pub struct DeltaReceiver {
    received: VecDeque<(u32, View, Kept)>,
    window: usize,
    /// The movement state the baseline of the snapshot last read carried.
    base_motion: Option<OwnMotion>,
    /// And its damage.
    base_damage: Option<OwnDamage>,
}

impl DeltaReceiver {
    pub fn new(window: usize) -> Self {
        Self {
            received: VecDeque::with_capacity(window),
            window: window.max(1),
            base_motion: None,
            base_damage: None,
        }
    }

    /// Decode snapshot `seq`. A snapshot whose baseline this side no longer
    /// holds is an error (dropped; the server falls back to a full view
    /// when acknowledgements stop). Returns the view.
    pub fn read(&mut self, seq: u32, r: &mut BitReader) -> Result<&View, BitError> {
        let empty = View::new();
        let mut baseline = None;
        let base = if r.read_bool()? {
            let b = r.read_u32()?;
            baseline = Some(b);
            &self
                .received
                .iter()
                .find(|(s, _, _)| *s == b)
                .ok_or(BitError::Invalid)?
                .1
        } else {
            &empty
        };
        let view = read_view_delta(base, r)?;
        // The baseline read, before the window may drop it.
        let base = baseline.and_then(|b| {
            self.received
                .iter()
                .find(|(s, _, _)| *s == b)
                .map(|(_, _, k)| k.clone())
        });
        let (base_motion, base_damage) = base.map_or((None, None), |k| (k.motion, k.damage));
        if self.received.len() == self.window {
            self.received.pop_front();
        }
        self.received.push_back((seq, view, Kept::default()));
        self.base_motion = base_motion;
        self.base_damage = base_damage;
        Ok(&self.received.back().expect("just pushed").1)
    }

    /// The movement state the baseline of the snapshot last read carried:
    /// what its own is written against.
    pub fn baseline_motion(&self) -> Option<&OwnMotion> {
        self.base_motion.as_ref()
    }

    /// Keep `motion` with snapshot `seq`, the one just read.
    pub fn keep_motion(&mut self, seq: u32, motion: Option<OwnMotion>) {
        if let Some(entry) = self.received.iter_mut().find(|(s, _, _)| *s == seq) {
            entry.2.motion = motion;
        }
    }

    /// The damage the baseline of the snapshot last read carried: what its
    /// own is written against.
    pub fn baseline_damage(&self) -> Option<&OwnDamage> {
        self.base_damage.as_ref()
    }

    /// Keep `damage` with snapshot `seq`, the one just read.
    pub fn keep_damage(&mut self, seq: u32, damage: Option<OwnDamage>) {
        if let Some(entry) = self.received.iter_mut().find(|(s, _, _)| *s == seq) {
            entry.2.damage = damage;
        }
    }

    /// The newest snapshot decoded, which is what the client acknowledges.
    pub fn newest(&self) -> Option<u32> {
        self.received.iter().map(|(s, _, _)| *s).max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quant;
    use crate::test_rng::Lcg;

    fn random_state(rng: &mut Lcg) -> ActorState {
        ActorState {
            class: rng.next() as u16,
            position: [0; 3].map(|_| (rng.next() & 0xff_ffff) as u32),
            velocity: [0; 3].map(|_| rng.next() as u16),
            heading: rng.next() as u16,
            torso_yaw: (rng.next() & 0xfff) as u16,
            torso_pitch: (rng.next() & 0xfff) as u16,
            phase: rng.next() as u8,
            flags: rng.next() as u8,
            visible_damage: rng.next() as u16,
        }
    }

    /// Change a few fields, some by a little and some by a lot.
    fn perturb(s: ActorState, rng: &mut Lcg) -> ActorState {
        let mut f = s.fields();
        for (i, c) in FIELDS.iter().enumerate() {
            match rng.next() % 4 {
                0 => {}
                1 => {
                    let d = (rng.next() % 9) as i64 - 4;
                    f[i] = (f[i] as i64 + d).rem_euclid(1 << c.bits) as u64;
                }
                2 => f[i] = rng.next() & ((1 << c.bits) - 1),
                _ => {
                    // Across the wrap for cyclic fields, to the edge for
                    // linear ones.
                    f[i] = if rng.next() % 2 == 0 {
                        0
                    } else {
                        (1 << c.bits) - 1
                    };
                }
            }
        }
        ActorState::from_fields(f)
    }

    #[test]
    fn a_full_actor_is_26_bytes_and_round_trips() {
        let mut rng = Lcg(11);
        for _ in 0..1000 {
            let s = random_state(&mut rng);
            let mut w = BitWriter::new();
            s.write_full(&mut w);
            assert_eq!(w.bit_len(), 208);
            let bytes = w.finish();
            assert_eq!(
                ActorState::read_full(&mut BitReader::new(&bytes)).unwrap(),
                s
            );
        }
    }

    #[test]
    fn field_deltas_round_trip_including_wraps_and_edges() {
        let mut rng = Lcg(12);
        for _ in 0..20_000 {
            let base = random_state(&mut rng);
            let cur = perturb(base, &mut rng);
            let mut w = BitWriter::new();
            let wrote = cur.write_delta(&base, &mut w);
            assert_eq!(wrote, cur != base);
            let bytes = w.finish();
            if wrote {
                let back = ActorState::read_delta(&base, &mut BitReader::new(&bytes)).unwrap();
                assert_eq!(back, cur);
            }
        }
    }

    fn random_view(rng: &mut Lcg, n: usize) -> View {
        (0..n)
            .map(|_| ((rng.next() % 300) as u32, random_state(rng)))
            .collect()
    }

    #[test]
    fn view_deltas_carry_changes_additions_and_removals() {
        let mut rng = Lcg(13);
        for _ in 0..2000 {
            let n = (rng.next() % 20) as usize;
            let base = random_view(&mut rng, n);
            let mut cur = View::new();
            for (&id, &s) in &base {
                if rng.next() % 5 != 0 {
                    cur.insert(id, perturb(s, &mut rng));
                }
            }
            let n = (rng.next() % 6) as usize;
            for (id, s) in random_view(&mut rng, n) {
                cur.insert(id, s);
            }
            let mut w = BitWriter::new();
            write_view_delta(&base, &cur, &mut w);
            let bytes = w.finish();
            let back = read_view_delta(&base, &mut BitReader::new(&bytes)).unwrap();
            assert_eq!(back, cur);
            // Full (against nothing) round-trips too.
            let mut w = BitWriter::new();
            write_view_delta(&View::new(), &cur, &mut w);
            let bytes = w.finish();
            let back = read_view_delta(&View::new(), &mut BitReader::new(&bytes)).unwrap();
            assert_eq!(back, cur);
        }
    }

    #[test]
    fn an_unchanged_view_is_two_bits() {
        let mut rng = Lcg(14);
        let v = random_view(&mut rng, 10);
        let mut w = BitWriter::new();
        write_view_delta(&v, &v, &mut w);
        assert_eq!(w.bit_len(), 2);
    }

    #[test]
    fn hostile_deltas_are_errors() {
        // A change to an actor the baseline lacks.
        let mut w = BitWriter::new();
        w.write_bits(OP_CHANGED, 2);
        w.write_var(5);
        let bytes = w.finish();
        assert!(read_view_delta(&View::new(), &mut BitReader::new(&bytes)).is_err());
        // Garbage never panics.
        let mut rng = Lcg(15);
        let base = random_view(&mut rng, 8);
        for _ in 0..5000 {
            let len = (rng.next() % 40) as usize;
            let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            let _ = read_view_delta(&base, &mut BitReader::new(&bytes));
        }
    }

    #[test]
    fn sender_and_receiver_agree_through_loss_and_fall_back_to_full() {
        let mut rng = Lcg(16);
        let mut tx = DeltaSender::new(32);
        let mut rx = DeltaReceiver::new(32);
        let mut view = random_view(&mut rng, 8);
        let mut fulls = 0;
        for seq in 1..=400u32 {
            view = view
                .into_iter()
                .map(|(id, s)| (id, perturb(s, &mut rng)))
                .collect();
            if rng.next() % 10 == 0 {
                view.insert((rng.next() % 300) as u32, random_state(&mut rng));
            }
            if rng.next() % 10 == 0 {
                let k = *view.keys().next().unwrap();
                view.remove(&k);
            }
            if tx.baseline().is_none() {
                fulls += 1;
            }
            let mut w = BitWriter::new();
            tx.write(seq, &view, &mut w);
            let bytes = w.finish();
            // 20% of snapshots lost; acknowledgements lost too, and a
            // stretch of 40 lost in a row outlives the window.
            let lost = rng.next() % 5 == 0 || (200..240).contains(&seq);
            if lost {
                continue;
            }
            let got = rx.read(seq, &mut BitReader::new(&bytes)).unwrap();
            assert_eq!(got, &view, "snapshot {seq}");
            if rng.next() % 4 != 0 {
                tx.acknowledge(rx.newest().unwrap());
            }
        }
        // The first and the one after the 40-snapshot gap, at least.
        assert!(fulls >= 2, "{fulls}");
    }

    /// One Mech moving as Mechs do, per snapshot at 30 Hz: walking or
    /// running, turning, the torso tracking, the gait cycling.
    struct Walker {
        pos: [f64; 3],
        heading: f64,
        speed: f64,
        turn: f64,
        torso: f64,
        pitch: f64,
        phase: f64,
    }

    impl Walker {
        fn new(rng: &mut Lcg) -> Self {
            Self {
                pos: [
                    rng.range(-1e5, 1e5),
                    rng.range(0.0, 500.0),
                    rng.range(-1e5, 1e5),
                ],
                heading: rng.range(0.0, std::f64::consts::TAU),
                speed: rng.range(500.0, 3000.0),
                turn: 0.0,
                torso: 0.0,
                pitch: 0.0,
                phase: 0.0,
            }
        }

        fn step(&mut self, rng: &mut Lcg, dt: f64) {
            if rng.unit() < 0.05 {
                self.turn = rng.range(-0.8, 0.8) * (rng.next() % 2) as f64;
            }
            if rng.unit() < 0.05 {
                self.speed = rng.range(0.0, 3500.0);
            }
            self.heading += self.turn * dt;
            self.torso = (self.torso + rng.range(-0.02, 0.02)).clamp(-1.5, 1.5);
            self.pitch = (self.pitch + rng.range(-0.005, 0.005)).clamp(-0.3, 0.3);
            self.pos[0] += self.speed * self.heading.sin() * dt;
            self.pos[2] += self.speed * self.heading.cos() * dt;
            self.phase += self.speed / 1000.0 * dt;
        }

        fn state(&self) -> ActorState {
            let v = [
                self.speed * self.heading.sin(),
                0.0,
                self.speed * self.heading.cos(),
            ];
            ActorState {
                class: 7,
                position: self.pos.map(|p| quant::POSITION.quantise(p)),
                velocity: v.map(|c| quant::VELOCITY.quantise(c) as u16),
                heading: quant::HEADING.quantise(self.heading) as u16,
                torso_yaw: quant::TORSO_ANGLE.quantise(self.torso) as u16,
                torso_pitch: quant::TORSO_ANGLE.quantise(self.pitch) as u16,
                phase: quant::ANIMATION_PHASE.quantise(self.phase) as u8,
                flags: 0,
                visible_damage: 0,
            }
        }
    }

    /// The plan's estimate: a visible Mech about 24 bytes in full, 8 to 12
    /// as a delta. Measured here with eight Mechs for a minute at 30 Hz,
    /// against a baseline one snapshot old (a clean link) and six old (the
    /// acknowledged snapshot at 150 ms of round trip). Run with
    /// `--nocapture` for the numbers.
    #[test]
    fn measured_sizes_against_the_plans_estimate() {
        let mut rng = Lcg(17);
        let mut walkers: Vec<Walker> = (0..8).map(|_| Walker::new(&mut rng)).collect();
        let dt = 1.0 / 30.0;
        let mut history: Vec<View> = Vec::new();
        for _ in 0..1800 {
            for w in &mut walkers {
                w.step(&mut rng, dt);
            }
            history.push(
                walkers
                    .iter()
                    .enumerate()
                    .map(|(i, w)| (i as ActorId * 3 + 40, w.state()))
                    .collect(),
            );
        }
        let measure = |lag: usize| -> f64 {
            let mut bits = 0usize;
            let mut n = 0usize;
            for t in lag..history.len() {
                let mut w = BitWriter::new();
                write_view_delta(&history[t - lag], &history[t], &mut w);
                bits += w.bit_len();
                n += 1;
            }
            bits as f64 / 8.0 / n as f64
        };
        let mut w = BitWriter::new();
        write_view_delta(&View::new(), &history[0], &mut w);
        let full_view = w.byte_len() as f64;
        let full_each = full_view / 8.0;
        let lag1 = measure(1);
        let lag6 = measure(6);
        println!(
            "eight Mechs: full view {full_view:.1} bytes ({full_each:.2} a Mech with its record header); \
             delta one snapshot back {lag1:.1} bytes ({:.2} a Mech); six back {lag6:.1} bytes ({:.2} a Mech)",
            lag1 / 8.0,
            lag6 / 8.0
        );
        // Snapshot rate times the view, in bytes a second, at 30 Hz.
        println!(
            "at 30 Hz: {:.0} B/s one back, {:.0} B/s six back (actors only, before headers, events and the own Mech's status)",
            lag1 * 30.0,
            lag6 * 30.0
        );
        assert!(full_each <= 28.0, "{full_each}");
        assert!(lag1 / 8.0 <= 12.0, "{}", lag1 / 8.0);
        assert!(lag6 / 8.0 <= 13.0, "{}", lag6 / 8.0);
    }
}
