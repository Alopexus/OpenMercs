#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! What a sound resource is, measured: its length, its peak and its
//! loudness, decoded as the mixer decodes it. An instrument for a flight
//! report that a sound is quiet, which cannot tell a quiet sample from a
//! quiet law without this.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_SOUND_IDS=226,267,205 \
//!   cargo test -p mercs-audio --test integration sound_stats:: -- --ignored --nocapture
//! ```

use mercs_formats::prj_directory;
use mercs_formats::snds::{self, SflxDecodeMode, SndsResource};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// Unsigned eight-bit mono samples of one resource, and the rate they play
/// at where the container says; an `SFLX` stream plays at the voice's
/// default rate.
fn samples(bytes: &[u8], id: u16) -> Option<(Vec<u8>, u32)> {
    let group = prj_directory::parse_group(bytes, "SNDS").expect("SNDS group");
    let entry = group.resources.iter().find(|r| r.id == id)?;
    let content = prj_directory::resource_content(bytes, entry).expect("content");
    match snds::parse(content).expect("parses") {
        SndsResource::Sflx(stream) => {
            let mut out = vec![0u8; stream.output_len(SflxDecodeMode::Lenient).expect("length")];
            let report = stream
                .decode_into(&mut out, SflxDecodeMode::Lenient)
                .expect("decodes");
            let _ = report;
            Some((out, mercs_audio::DEFAULT_PLAYBACK_RATE as u32))
        }
        SndsResource::Riff(sample) => {
            let data = &content[sample.data_offset..sample.data_offset + sample.data_len];
            let mono: Vec<u8> = if sample.bits_per_sample == 16 {
                data.chunks_exact(2)
                    .map(|pair| (i16::from_le_bytes([pair[0], pair[1]]) / 256 + 128) as u8)
                    .collect()
            } else {
                data.to_vec()
            };
            Some((mono, sample.sample_rate))
        }
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_named_sounds_measured() {
    let bytes = archive();
    let ids = std::env::var("MERCS_SOUND_IDS").unwrap_or_else(|_| "226".into());
    for id in ids.split(',').filter_map(|s| s.trim().parse::<u16>().ok()) {
        let Some((samples, rate)) = samples(&bytes, id) else {
            println!("sound {id}: no such resource");
            continue;
        };
        let peak = samples
            .iter()
            .map(|s| (i32::from(*s) - 128).abs())
            .max()
            .unwrap_or(0);
        let rms = (samples
            .iter()
            .map(|s| {
                let d = f64::from(i32::from(*s) - 128);
                d * d
            })
            .sum::<f64>()
            / samples.len().max(1) as f64)
            .sqrt();
        println!(
            "sound {id}: {} samples at {rate} Hz, {:.2} s, peak {peak} of 127, rms {rms:.1}",
            samples.len(),
            samples.len() as f64 / f64::from(rate.max(1))
        );
    }
}
