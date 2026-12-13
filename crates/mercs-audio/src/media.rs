//! Bounded cinematic PCM, independent of mission voice allocation.
use std::collections::VecDeque;

#[derive(Default)]
pub struct MediaPcm {
    samples: VecDeque<[f32; 2]>,
    rate: u32,
    cursor: f64,
    elapsed: f64,
    pub paused: bool,
}
impl MediaPcm {
    pub fn push(
        &mut self,
        bytes: &[u8],
        rate: u32,
        channels: u32,
        depth: u32,
    ) -> Result<(), &'static str> {
        if !(1..=192000).contains(&rate)
            || !(1..=2).contains(&channels)
            || ![8, 16].contains(&depth)
        {
            return Err("Unsupported movie PCM format");
        }
        let stride = (channels * depth / 8) as usize;
        if bytes.len() % stride != 0 || self.samples.len() + bytes.len() / stride > 192000 * 8 {
            return Err("Movie audio queue exceeded its bound");
        }
        if self.rate != 0 && self.rate != rate {
            return Err("Movie audio rate changed");
        }
        self.rate = rate;
        for frame in bytes.chunks_exact(stride) {
            let read = |channel: usize| {
                if depth == 8 {
                    (f32::from(frame[channel]) - 128.0) / 128.0
                } else {
                    f32::from(i16::from_le_bytes([
                        frame[channel * 2],
                        frame[channel * 2 + 1],
                    ])) / 32768.0
                }
            };
            self.samples
                .push_back([read(0), read(if channels == 2 { 1 } else { 0 })]);
        }
        Ok(())
    }
    pub fn position(&self) -> f64 {
        self.elapsed
    }
    pub fn empty(&self) -> bool {
        self.samples.is_empty()
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn render(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        out.fill(0.0);
        if self.paused || channels == 0 || rate == 0 || self.rate == 0 {
            return;
        }
        for frame in out.chunks_mut(channels) {
            let Some(sample) = self.samples.front().copied() else {
                break;
            };
            for (i, out) in frame.iter_mut().enumerate() {
                *out = if channels == 1 {
                    (sample[0] + sample[1]) * 0.5
                } else {
                    sample[i % 2]
                };
            }
            self.elapsed += 1.0 / f64::from(rate);
            self.cursor += f64::from(self.rate) / f64::from(rate);
            while self.cursor >= 1.0 {
                self.samples.pop_front();
                self.cursor -= 1.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movie_pcm_preserves_stereo_pause_and_stop() {
        let mut pcm = MediaPcm::default();
        pcm.push(&[0, 128, 255, 127, 0, 0, 0, 64], 22050, 2, 16)
            .unwrap();
        pcm.paused = true;
        let mut out = [1.0; 2];
        pcm.render(&mut out, 2, 22050);
        assert_eq!(out, [0.0; 2]);
        assert_eq!(pcm.position(), 0.0);
        pcm.paused = false;
        pcm.render(&mut out, 2, 22050);
        assert_eq!(out, [-1.0, 32767.0 / 32768.0]);
        pcm.clear();
        pcm.render(&mut out, 2, 22050);
        assert_eq!(out, [0.0; 2]);
        assert!(pcm.empty());
    }
    #[test]
    fn invalid_pcm_never_partially_queues() {
        let mut pcm = MediaPcm::default();
        assert!(pcm.push(&[0], 22050, 2, 16).is_err());
        assert!(pcm.empty());
        assert!(pcm.push(&vec![0; 192000 * 8 + 1], 22050, 1, 8).is_err());
        assert!(pcm.empty());
    }
}
