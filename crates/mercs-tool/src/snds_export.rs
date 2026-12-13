//! `snds-export <file.prj> <new-output-directory> <id>[,<id>...]`: archive
//! sounds written out as WAV files, **as the game plays them**, for listening
//! and measuring beside a replacement (ADR 0208, the remade sound library).
//!
//! An `SFLX` stream is decoded whole (strict mode, every block) to the
//! unsigned 8-bit mono samples the client's voices read, and written at the
//! rate a voice plays it at: `mercs_sim::audio::classic_playback_rate`, which
//! is 11,025 Hz for every sound the archive ships. A `RIFF` resource is a WAV
//! already and is written as it is stored. Nothing is resampled, filtered or
//! levelled.

use std::fs;
use std::path::Path;

use mercs_formats::{prj_directory, snds};

use crate::{DynError, read_file, usage_error};

pub(crate) fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), DynError> {
    let (Some(prj), Some(output), Some(ids)) = (args.next(), args.next(), args.next()) else {
        return usage_error("snds-export <file.prj> <new-output-directory> <id>[,<id>...]");
    };
    if args.next().is_some() {
        return usage_error("too many arguments");
    }
    let ids: Vec<u16> = ids
        .to_string_lossy()
        .split(',')
        .map(|id| id.trim().parse::<u16>())
        .collect::<Result<_, _>>()
        .map_err(|error| format!("an id does not read: {error}"))?;
    let output = Path::new(&output);
    if output.exists() && fs::read_dir(output)?.next().is_some() {
        return usage_error("the output directory must be new or empty");
    }
    fs::create_dir_all(output)?;
    let bytes = read_file(Path::new(&prj))?;
    let group = prj_directory::parse_group(&bytes, "SNDS")?;
    let rate = mercs_sim::audio::classic_playback_rate(None);
    for id in ids {
        let Some(entry) = group.resources.iter().find(|r| r.id == id) else {
            println!("{id}: not in the archive's SNDS group");
            continue;
        };
        let content = prj_directory::resource_content(&bytes, entry)?;
        let path = output.join(format!("{id}.wav"));
        match snds::parse(content)? {
            snds::SndsResource::Sflx(stream) => {
                let mut samples = vec![0x80u8; stream.output_len(snds::SflxDecodeMode::Strict)?];
                let report = stream.decode_into(&mut samples, snds::SflxDecodeMode::Strict)?;
                samples.truncate(report.samples_written);
                fs::write(&path, wav_u8_mono(&samples, rate))?;
                #[allow(clippy::cast_precision_loss)]
                let seconds = samples.len() as f64 / f64::from(rate);
                println!(
                    "{id}: SFLX, {} samples, {seconds:.3} s at {rate} Hz -> {}",
                    samples.len(),
                    path.display()
                );
            }
            snds::SndsResource::Riff(_) => {
                fs::write(&path, content)?;
                println!("{id}: RIFF, stored as it is -> {}", path.display());
            }
        }
    }
    Ok(())
}

/// A canonical 44-byte-header WAV of unsigned 8-bit mono samples.
fn wav_u8_mono(samples: &[u8], rate: i32) -> Vec<u8> {
    let rate = u32::try_from(rate).unwrap_or(11_025);
    let data = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(44 + samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes()); // one byte a sample
    out.extend_from_slice(&1u16.to_le_bytes()); // block align
    out.extend_from_slice(&8u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend_from_slice(samples);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_header_reads_as_an_eight_bit_mono_wave() {
        let wav = super::wav_u8_mono(&[0x80, 0xFF, 0x00], 11_025);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 3);
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 11_025);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 8);
        assert_eq!(&wav[44..], &[0x80, 0xFF, 0x00]);
    }
}
