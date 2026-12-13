//! **What blows have changed of a pilot's own Mech, exactly** (ADR 0117,
//! protocol 11): carried in his [`crate::msg::OwnStatus`] beside its
//! movement state, so the client's prediction of his Mech (the sandbox,
//! `mercs_netclient::predict`) holds the damage the server's does, and its
//! steps neither fire a weapon he has lost nor draw on a bin a critical
//! emptied.
//!
//! Every field is the simulation's own, exact: a section's armour and
//! structure as its `f32`'s bits, so the prediction's comparison with the
//! server's is bit for bit as the movement state's is. Written against the
//! snapshot baseline's, a part at a time: a part unchanged since the
//! baseline is one bit, and a blow re-sends only the parts it changed.

use crate::bits::{BitError, BitReader, BitWriter};

/// The most sections, critical lists and bins one block may hold.
pub const MAX_PARTS: usize = 64;

/// **The damage state of a pilot's Mech**: what the damage dispatcher
/// writes and the Mech's own step reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnDamage {
    /// Each section's front armour, rear armour and internal structure,
    /// each its `f32`'s bits.
    pub sections: Vec<[u32; 3]>,
    /// A bit a section (section `s` is bit `s`): destroyed
    /// (`destroyed_marks`), hobbled, and empty and never struck
    /// (`unstruck_empty`).
    pub destroyed: u8,
    pub hobbled: u8,
    pub unstruck_empty: u8,
    /// A bit a weapon slot: destroyed.
    pub weapons: u64,
    /// For each section, a bit for each of its chassis's critical
    /// assignments it still holds (assignment `i` is bit `i`): a critical
    /// hit only ever takes one away.
    pub criticals: Vec<u64>,
    /// The jump jets still working.
    pub jump_jets: i32,
    /// The rounds in each ammunition bin.
    pub rounds: Vec<i32>,
}

/// One part written against the baseline's: `1` and nothing more when it
/// is the baseline's, else `0` and the part.
fn part<T: PartialEq>(
    w: &mut BitWriter,
    now: &T,
    base: Option<&T>,
    write: impl FnOnce(&mut BitWriter, &T),
) {
    let same = base.is_some_and(|b| b == now);
    w.write_bool(same);
    if !same {
        write(w, now);
    }
}

/// One part read: the baseline's, or as written.
fn read_part<T: Clone>(
    r: &mut BitReader,
    base: Option<&T>,
    read: impl FnOnce(&mut BitReader) -> Result<T, BitError>,
) -> Result<T, BitError> {
    if r.read_bool()? {
        base.cloned().ok_or(BitError::Invalid)
    } else {
        read(r)
    }
}

fn read_len(r: &mut BitReader) -> Result<usize, BitError> {
    Ok(r.read_var_max(MAX_PARTS as u64)? as usize)
}

fn read_i32(r: &mut BitReader) -> Result<i32, BitError> {
    i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
}

impl OwnDamage {
    /// Written against `base`, the snapshot baseline's (none: in full).
    pub fn write(&self, base: Option<&Self>, w: &mut BitWriter) {
        part(w, &self.sections, base.map(|b| &b.sections), |w, v| {
            w.write_var(v.len() as u64);
            for s in v {
                for &x in s {
                    w.write_u32(x);
                }
            }
        });
        let marks = |d: &Self| [d.destroyed, d.hobbled, d.unstruck_empty];
        part(w, &marks(self), base.map(marks).as_ref(), |w, v| {
            for &m in v {
                w.write_u8(m);
            }
        });
        part(w, &self.weapons, base.map(|b| &b.weapons), |w, v| {
            w.write_var(*v);
        });
        part(w, &self.criticals, base.map(|b| &b.criticals), |w, v| {
            w.write_var(v.len() as u64);
            for &c in v {
                w.write_var(c);
            }
        });
        part(w, &self.jump_jets, base.map(|b| &b.jump_jets), |w, v| {
            w.write_var_signed(i64::from(*v));
        });
        part(w, &self.rounds, base.map(|b| &b.rounds), |w, v| {
            w.write_var(v.len() as u64);
            for &x in v {
                w.write_var_signed(i64::from(x));
            }
        });
    }

    /// Read against `base`, the snapshot baseline's.
    pub fn read(base: Option<&Self>, r: &mut BitReader) -> Result<Self, BitError> {
        let sections = read_part(r, base.map(|b| &b.sections), |r| {
            let n = read_len(r)?;
            (0..n)
                .map(|_| Ok([r.read_u32()?, r.read_u32()?, r.read_u32()?]))
                .collect()
        })?;
        let marks = |d: &Self| [d.destroyed, d.hobbled, d.unstruck_empty];
        let [destroyed, hobbled, unstruck_empty] = read_part(r, base.map(marks).as_ref(), |r| {
            Ok([r.read_u8()?, r.read_u8()?, r.read_u8()?])
        })?;
        let weapons = read_part(r, base.map(|b| &b.weapons), |r| r.read_var())?;
        let criticals = read_part(r, base.map(|b| &b.criticals), |r| {
            let n = read_len(r)?;
            (0..n).map(|_| r.read_var()).collect()
        })?;
        let jump_jets = read_part(r, base.map(|b| &b.jump_jets), read_i32)?;
        let rounds = read_part(r, base.map(|b| &b.rounds), |r| {
            let n = read_len(r)?;
            (0..n).map(|_| read_i32(r)).collect()
        })?;
        Ok(Self {
            sections,
            destroyed,
            hobbled,
            unstruck_empty,
            weapons,
            criticals,
            jump_jets,
            rounds,
        })
    }

    /// **What differs from `other`**, by part, for a correction's record.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.sections != other.sections {
            out.push("sections");
        }
        if (self.destroyed, self.hobbled, self.unstruck_empty)
            != (other.destroyed, other.hobbled, other.unstruck_empty)
        {
            out.push("section marks");
        }
        if self.weapons != other.weapons {
            out.push("weapons");
        }
        if self.criticals != other.criticals {
            out.push("criticals");
        }
        if self.jump_jets != other.jump_jets {
            out.push("jump jets");
        }
        if self.rounds != other.rounds {
            out.push("rounds");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OwnDamage {
        OwnDamage {
            sections: (0..8u32)
                .map(|s| [s, 1.5f32.to_bits(), (-0.0f32).to_bits()])
                .collect(),
            destroyed: 0b0001_0000,
            hobbled: 0b0100_0000,
            unstruck_empty: 3,
            weapons: 1 << 5 | 1,
            criticals: vec![0xfff, 0, 0b1011, u64::MAX >> 1],
            jump_jets: 4,
            rounds: vec![120, 0, -1, 15],
        }
    }

    fn round_trip(d: &OwnDamage, base: Option<&OwnDamage>) -> (OwnDamage, usize) {
        let mut w = BitWriter::new();
        d.write(base, &mut w);
        let bits = w.bit_len();
        let bytes = w.finish();
        let mut r = BitReader::new(&bytes);
        (OwnDamage::read(base, &mut r).expect("decodes"), bits)
    }

    #[test]
    fn a_damage_block_round_trips_in_full_and_against_a_baseline() {
        let d = sample();
        let (full, full_bits) = round_trip(&d, None);
        assert_eq!(full, d);
        // Unchanged: a bit a part.
        let (same, same_bits) = round_trip(&d, Some(&d));
        assert_eq!(same, d);
        assert_eq!(same_bits, 6);
        // A blow: the sections and the criticals re-sent, nothing else.
        let mut hit = d.clone();
        hit.sections[4][2] = 0.0f32.to_bits();
        hit.criticals[2] = 0b0011;
        let (back, bits) = round_trip(&hit, Some(&d));
        assert_eq!(back, hit);
        assert!(bits < full_bits, "{bits} against {full_bits} in full");
        assert_eq!(hit.differences(&d), ["sections", "criticals"]);
    }

    #[test]
    fn a_part_said_to_be_the_baselines_without_one_is_refused() {
        let d = sample();
        let mut w = BitWriter::new();
        d.write(Some(&d), &mut w);
        let bytes = w.finish();
        assert!(OwnDamage::read(None, &mut BitReader::new(&bytes)).is_err());
    }

    #[test]
    fn too_many_parts_are_refused() {
        let d = OwnDamage {
            rounds: vec![1; MAX_PARTS + 1],
            ..OwnDamage::default()
        };
        let mut w = BitWriter::new();
        d.write(None, &mut w);
        let bytes = w.finish();
        assert!(OwnDamage::read(None, &mut BitReader::new(&bytes)).is_err());
    }
}
