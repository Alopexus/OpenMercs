//! The approach, one medium pulse volley and retreat. Sound, motion and light
//! use the same clock. The camera moves only a few pixels at closest pass.
use super::{END, smooth};
use egui::{Vec2, vec2};
use mercs_audio::music::{MusicQueue, RATE};
use mercs_render::raster::Framebuffer;

// (recording start, proximity, left/right balance). Kh0rnz's heavy steps
// hit hardest about 130 ms after the leading mechanical noise.
const STEPS: [(f32, f32, f32); 8] = [
    (0.04, 0.14, -0.70),
    (0.92, 0.30, -0.55),
    (1.79, 0.58, -0.39),
    (2.64, 0.91, -0.18),
    (3.49, 1.00, 0.12),
    (4.36, 0.65, 0.33),
    (5.25, 0.33, 0.54),
    (6.15, 0.13, 0.72),
];

const MEDIUM_PULSE: f32 = 1.78;
const CROSSING: f32 = 0.18;
const GREEN: [f32; 3] = [0.045, 1., 0.24];

pub(super) fn shake(t: f32) -> Vec2 {
    for (i, (start, proximity, _)) in STEPS.iter().enumerate() {
        let age = t - (start + 0.095);
        if (0.0..0.32).contains(&age) {
            let kick = proximity * (-age * 14.).exp() * (1. - smooth(0.23, 0.32, age));
            let side = if i % 2 == 0 { 1. } else { -1. };
            return vec2(side * 2.7 * (age * 88.).sin(), 5.8 * (age * 71.).sin()) * kick;
        }
    }
    Vec2::ZERO
}

/// Sweep a uniformly lit streak behind the wordmark. Both ends soften
/// into the same glow so there is no hot spot at the leading edge.
pub(super) fn light(layer: &mut Framebuffer, t: f32, fade: f32) {
    let w = layer.width as f32;
    let h = layer.height as f32;
    let unit = (h / 720.).min(w / 760.);
    let center = vec2(w, h) * 0.5 + (shake(t) + vec2(0., super::LOGO_Y)) * unit;
    // The recording has a short lead-in before the first pulse.
    for pulse in 0..3 {
        let age = t - MEDIUM_PULSE - 0.06 - pulse as f32 * 0.27;
        if !(0.0..CROSSING).contains(&age) {
            continue;
        }
        let length = (470. + pulse as f32 * 25.) * unit;
        let reach = 88. * unit;
        let mid = (age / CROSSING - 0.5) * (w + length + 2. * reach);
        let extent = length * 0.5 + reach;
        let left = (center.x + mid - extent) as usize;
        let right = ((center.x + mid + extent) as usize).min(layer.width as usize);
        for x in left..right {
            let dx = x as f32 + 0.5 - center.x;
            let axis = center.y + (35. + pulse as f32 * 9.) * unit - dx * 0.074;
            let edge = ((dx - mid).abs() - length * 0.5) / unit;
            let bolt = fade * (1. - smooth(-48., 0., edge));
            let spill = fade * (1. - smooth(-36., 88., edge));
            let bottom = ((axis + reach) as usize).min(layer.height as usize);
            for y in (axis - reach) as usize..bottom {
                let d = (y as f32 + 0.5 - axis).abs() / unit;
                let halo = spill * (1. - smooth(0., 88., d));
                let core = bolt * (1. - smooth(0.45, 2.6, d));
                let bloom = bolt * 1.6 / (1. + (d / 5.5).powi(2)) + halo * 0.22;
                let pixel = &mut layer.colour[y * layer.width as usize + x];
                let ink = pixel[0] as f32 / 255.;
                for (v, tint) in pixel[..3].iter_mut().zip(GREEN) {
                    let reflected = *v as f32 * (1. - halo * (1. - tint) * 0.72);
                    let glow = 255. * (core * 0.51 + tint * bloom);
                    *v = (reflected + glow * (1. - ink)) as u8;
                }
            }
        }
    }
}

fn mix(
    out: &mut [[f32; 2]],
    start: f32,
    samples: impl Iterator<Item = f32>,
    gain: f32,
    pan: impl Fn(f32) -> f32,
) {
    let first = (start * RATE as f32).round() as usize;
    for (i, (frame, sample)) in out[first..].iter_mut().zip(samples).enumerate() {
        let age = i as f32 / RATE as f32;
        let balance = pan(age);
        let value = sample
            * gain
            * smooth(0., 0.006, age)
            * (1. - smooth(super::CARD_FADE, END, start + age));
        frame[0] += value * (1. - balance).sqrt();
        frame[1] += value * (1. + balance).sqrt();
    }
}

pub(super) fn effects() -> Vec<[f32; 2]> {
    let mut out = vec![[0.; 2]; (END * RATE as f32).round() as usize];
    let steps: [&[u8]; 3] = [
        include_bytes!("../../../../assets/opening/heavy-1.opus"),
        include_bytes!("../../../../assets/opening/heavy-2.opus"),
        include_bytes!("../../../../assets/opening/heavy-3.opus"),
    ];
    for (n, bytes) in steps.into_iter().enumerate() {
        let mut frames = Vec::new();
        if let Err(e) = crate::music::track::Track::open(bytes)
            .and_then(|mut track| track.fill(&mut frames, RATE as usize * 2))
        {
            eprintln!("opening: heavy step {} unavailable ({e})", n + 1);
            continue;
        }
        for &(start, proximity, balance) in STEPS.iter().skip(n).step_by(3) {
            mix(
                &mut out,
                start,
                frames.iter().map(|pair| pair[0]),
                0.158 * proximity,
                |_| balance,
            );
        }
    }
    let root = crate::bundled::SOUNDS.root().join("remade");
    let sound = match crate::sound_library::decode(&root.join("mw2-mpl.ogg")) {
        Ok(sound) => sound,
        Err(e) => {
            eprintln!("opening: medium pulse unavailable ({e})");
            return out;
        }
    };
    // The remade pulses are 44.1 kHz mono. Interpolate onto the same
    // timeline as the 48 kHz music and footsteps.
    let samples = (0..).map_while(|i| {
        let at = i as f64 * f64::from(sound.rate) / f64::from(RATE);
        let index = at as usize;
        let a = f32::from(*sound.samples.get(index)?);
        let b = f32::from(*sound.samples.get(index + 1)?);
        Some((a + (b - a) * at.fract() as f32) / 32768.)
    });
    mix(&mut out, MEDIUM_PULSE, samples, 0.055, |age| {
        smooth(0., 0.78, age) - 0.5
    });
    out
}

pub(super) fn queue() -> MusicQueue {
    let mut queue = MusicQueue::new();
    queue.push(&effects());
    queue
}
