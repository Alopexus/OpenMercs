//! **The seam a music decoder sits behind**, so the one behind it can be
//! replaced: the vendored libopus ([`super::track::Track`]) for the remade
//! set and the shell's beds, and `symphonia` ([`super::originals`]) for a
//! player's own copy of the original soundtrack. The player above it asks
//! for frames, a rewind and a length, and never names a codec.

/// A decoded track, handed out a little at a time as stereo frames.
pub trait Decode {
    /// The rate its frames are at.
    fn rate(&self) -> u32;
    /// Append up to `frames` stereo frames to `out`; fewer only at the end.
    fn fill(&mut self, out: &mut Vec<[f32; 2]>, frames: usize) -> Result<usize, String>;
    /// True once every frame it holds has been handed out.
    fn finished(&self) -> bool;
    /// Back to the first frame.
    fn rewind(&mut self) -> Result<(), String>;
    /// Its playing length, where the container says.
    fn seconds(&self) -> f64;
}

impl Decode for super::track::Track {
    fn rate(&self) -> u32 {
        mercs_audio::music::RATE
    }

    fn fill(&mut self, out: &mut Vec<[f32; 2]>, frames: usize) -> Result<usize, String> {
        super::track::Track::fill(self, out, frames)
    }

    fn finished(&self) -> bool {
        super::track::Track::finished(self)
    }

    fn rewind(&mut self) -> Result<(), String> {
        super::track::Track::rewind(self)
    }

    fn seconds(&self) -> f64 {
        super::track::Track::seconds(self)
    }
}
