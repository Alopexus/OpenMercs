//! One weapon's `SFLX` resource, end to end through the voice stream: the
//! blocks and bytes that cross the device boundary are the container's own.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-audio --test integration archive_stream:: -- --ignored --nocapture
//! ```

use mercs_audio::{
    BLOCK_UNIT_BYTES, BUFFER_BYTES, DEFAULT_PLAYBACK_RATE, Device, Mixer, StreamState, VoiceStream,
};
use mercs_formats::prj_directory;
use mercs_formats::snds::{self, SflxDecodeMode, SndsResource};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// The clan LRM's sound, resource 634 in the weapon catalog.
const CLAN_LRM_SOUND: u16 = 634;

/// Records what crosses the boundary.
#[derive(Default)]
struct Recorder {
    submissions: Vec<usize>,
    started: Vec<usize>,
}

impl Device for Recorder {
    fn set_sample_type(&mut self, _voice: usize, _sample_type: u32) {}
    fn set_playback_rate(&mut self, _voice: usize, _rate: i32) {}
    fn submit(&mut self, _voice: usize, _buffer: usize, samples: &[u8]) {
        self.submissions.push(samples.len());
    }
    fn start(&mut self, voice: usize) {
        self.started.push(voice);
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_weapons_sound_streams_every_block_of_its_container() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "SNDS").expect("SNDS group");
    let entry = group
        .resources
        .iter()
        .find(|r| r.id == CLAN_LRM_SOUND)
        .expect("resource 634");
    let content = prj_directory::resource_content(&bytes, entry).expect("content");
    let SndsResource::Sflx(stream) = snds::parse(content).expect("parses") else {
        panic!("634 is an SFLX stream");
    };
    let header = stream.header();
    let expected_bytes = header.block_count as usize * usize::from(header.block_unit);
    println!(
        "resource 634: {} bytes, {} blocks of {} -> {} samples, {:.2} s at {} Hz",
        content.len(),
        header.block_count,
        header.block_unit,
        expected_bytes,
        expected_bytes as f64 / f64::from(DEFAULT_PLAYBACK_RATE),
        DEFAULT_PLAYBACK_RATE
    );
    assert_eq!(usize::from(header.block_unit), BLOCK_UNIT_BYTES);

    // Through the protocol: prime, then answer completions until the stream
    // has finished, counting what was handed over.
    let mut device = Recorder::default();
    let mut decoder = stream.decoder(SflxDecodeMode::Strict).expect("decoder");
    let mut voice = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
    voice.prime(&mut decoder, &mut device);
    let mut callbacks = 0;
    while voice.state() != StreamState::Finished {
        voice.on_buffer_complete(&mut decoder, &mut device);
        callbacks += 1;
        assert!(callbacks < 10_000, "the stream never finished");
    }
    let total: usize = device.submissions.iter().sum();
    let full = device
        .submissions
        .iter()
        .filter(|len| **len == BUFFER_BYTES)
        .count();
    println!(
        "submissions {:?}: {} full buffers, {} bytes in all, {} completion callbacks",
        device.submissions, full, total, callbacks
    );
    assert_eq!(
        total, expected_bytes,
        "every block's bytes crossed the boundary"
    );
    assert_eq!(
        device.submissions.last(),
        Some(&0),
        "ended by the zero-length submission"
    );
    assert_eq!(full, expected_bytes / BUFFER_BYTES);
    assert_eq!(device.started, vec![0]);

    // And through the mixer, which plays it out to the last sample: the
    // frames it renders before falling silent are the container's samples.
    let mut mixer = Mixer::new();
    let mut decoder = stream.decoder(SflxDecodeMode::Strict).expect("decoder");
    let mut voice = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut mixer);
    voice.prime(&mut decoder, &mut mixer);
    let mut rendered = 0usize;
    let mut out = vec![0.0f32; 256];
    while mixer.is_playing(0) {
        mixer.render(&mut out, 1, DEFAULT_PLAYBACK_RATE as u32);
        rendered += out.len();
        for _ in 0..mixer.take_completions()[0] {
            voice.on_buffer_complete(&mut decoder, &mut mixer);
        }
        assert!(
            rendered < expected_bytes * 2,
            "the mixer never ended the voice"
        );
    }
    assert_eq!(voice.state(), StreamState::Finished);
    // The voice ends on the frame after its last sample, so the render that
    // finds the marker is one chunk past the content.
    assert!(
        rendered >= expected_bytes && rendered <= expected_bytes + out.len(),
        "played {rendered} frames for {expected_bytes} samples"
    );
}

/// The three recovered triggers name resources the group carries as `SFLX`
/// streams: the weapon catalog's 34 distinct sounds, the crash `0xEE` and
/// the ammunition explosion's `0xCD`. A trigger naming a `RIFF` resource,
/// or none, is a finding about the identifier rather than the container.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_recovered_triggers_name_sflx_resources() {
    use std::collections::BTreeMap;
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "SNDS").expect("SNDS group");
    let mut classes: BTreeMap<u16, &'static str> = BTreeMap::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let class = match snds::parse(content) {
            Ok(SndsResource::Sflx(_)) => "SFLX",
            Ok(SndsResource::Riff(_)) => "RIFF",
            Err(_) => "unreadable",
        };
        classes.insert(entry.id, class);
    }
    let riff: Vec<u16> = classes
        .iter()
        .filter(|(_, c)| **c == "RIFF")
        .map(|(id, _)| *id)
        .collect();
    let ids: Vec<u16> = classes.keys().copied().collect();
    println!(
        "{} SNDS resources, ids {}..={}, {} SFLX, {} RIFF: {riff:?}",
        classes.len(),
        ids.first().copied().unwrap_or(0),
        ids.last().copied().unwrap_or(0),
        classes.values().filter(|c| **c == "SFLX").count(),
        riff.len()
    );
    let near = |id: u16| -> Vec<(u16, &str)> {
        classes
            .range(id.saturating_sub(3)..=id.saturating_add(3))
            .map(|(k, v)| (*k, *v))
            .collect()
    };
    let crash = u16::try_from(mercs_sim::audio::CRASH_SOUND).unwrap();
    let explosion = u16::try_from(mercs_sim::audio::AMMUNITION_EXPLOSION_SOUND).unwrap();
    println!(
        "crash {crash}: {:?}; around it {:?}",
        classes.get(&crash),
        near(crash)
    );
    println!(
        "explosion {explosion}: {:?}; around it {:?}",
        classes.get(&explosion),
        near(explosion)
    );
    // The names behind the identifiers the recovered triggers use, so a
    // reading can be checked against what the archive calls the sound.
    let symbols: std::collections::HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    for id in [
        169u16, 205, 231, 238, 241, 242, 243, 244, 250, 251, 263, 268, 283, 293, 294, 338, 339,
        341, 347, 348, 352, 618, 628, 634, 644, 645, 687,
    ] {
        println!(
            "  {id}: {} ({})",
            symbols.get(&id).copied().unwrap_or("?"),
            classes.get(&id).copied().unwrap_or("absent")
        );
    }
    let mut weapon_sounds: Vec<i32> = (0..66u32)
        .filter_map(mercs_sim::weapon_catalog::class)
        .map(|c| c.sound_resource)
        .collect();
    weapon_sounds.sort_unstable();
    weapon_sounds.dedup();
    let unplayable: Vec<(i32, Option<&str>)> = weapon_sounds
        .iter()
        .map(|id| {
            (
                *id,
                u16::try_from(*id)
                    .ok()
                    .and_then(|id| classes.get(&id).copied()),
            )
        })
        .filter(|(_, class)| *class != Some("SFLX"))
        .collect();
    println!(
        "{} distinct weapon sounds, {} not SFLX: {unplayable:?}",
        weapon_sounds.len(),
        unplayable.len()
    );
    assert!(
        unplayable.is_empty(),
        "weapon sounds without an SFLX stream: {unplayable:?}"
    );
}

/// FNV-1a over the bit patterns of a run of samples.
fn digest(samples: &[f32]) -> u64 {
    samples.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, s| {
        s.to_bits().to_le_bytes().iter().fold(h, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    })
}

/// FNV-1a over bytes.
fn digest_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// **The archive's sounds play exactly as they did before the project's own
/// sounds had a 16-bit path** (W8): one `SFLX` one-shot (634, the clan LRM)
/// streamed through a voice, and one `RIFF` file sample (229, `mecfire1`)
/// looped as a sound task's, each decoded to the voice's unsigned 8-bit
/// samples and rendered through the mixer at a gain and pan, at the null
/// device's rate and a device's 48 kHz. The digests were taken from the
/// build before the 16-bit path (`0304e2e9`); any change to how an archive
/// sound is decoded or mixed moves them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_archive_sounds_samples_and_mix_are_unchanged() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "SNDS").expect("SNDS group");
    let content = |id: u16| {
        let entry = group
            .resources
            .iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("resource {id}"));
        prj_directory::resource_content(&bytes, entry).expect("content")
    };
    let mut lines = Vec::new();

    // The one-shot: streamed block by block, as the host plays it.
    let SndsResource::Sflx(stream) = snds::parse(content(CLAN_LRM_SOUND)).expect("parses") else {
        panic!("634 is an SFLX stream");
    };
    let mut decoded = Vec::new();
    let mut decoder = stream.decoder(SflxDecodeMode::Strict).expect("decoder");
    let mut block = [0u8; BLOCK_UNIT_BYTES];
    while mercs_audio::BlockDecoder::decode_block(&mut decoder, &mut block) {
        decoded.extend_from_slice(&block);
    }
    lines.push(("634 samples", digest_bytes(&decoded)));
    for output_rate in [11_025u32, 48_000] {
        let mut mixer = Mixer::new();
        let mut decoder = stream.decoder(SflxDecodeMode::Strict).expect("decoder");
        let mut voice = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut mixer);
        mixer.set_gain(0, 0.8);
        mixer.set_pan(0, 0.3);
        voice.prime(&mut decoder, &mut mixer);
        let mut all = Vec::new();
        let mut out = vec![0.0f32; 512];
        while mixer.is_playing(0) {
            mixer.render(&mut out, 2, output_rate);
            all.extend_from_slice(&out);
            for _ in 0..mixer.take_completions()[0] {
                voice.on_buffer_complete(&mut decoder, &mut mixer);
            }
            assert!(all.len() < 50_000_000, "the voice never ended");
        }
        lines.push((
            if output_rate == 11_025 {
                "634 mixed at 11025"
            } else {
                "634 mixed at 48000"
            },
            digest(&all),
        ));
    }

    // The file sample: whole, looping, on a sound task's voice.
    let SndsResource::Riff(sample) = snds::parse(content(229)).expect("parses") else {
        panic!("229 is a RIFF");
    };
    let pcm = mercs_audio::PcmBlocks::from_riff(content(229), &sample).expect("PCM");
    lines.push(("229 samples", digest_bytes(pcm.samples())));
    let voice = mercs_audio::MAX_VOICES;
    let mut mixer = Mixer::new();
    mixer.set_sample_type(voice, mercs_audio::SAMPLE_TYPE_MONO_8);
    mixer.set_playback_rate(voice, 10_584);
    mixer.submit(voice, 0, pcm.samples());
    mixer.set_looping(voice, true);
    mixer.set_gain(voice, 0.25);
    mixer.set_pan(voice, 0.7);
    mixer.start(voice);
    let mut out = vec![0.0f32; 2 * 48_000 * 3];
    mixer.render(&mut out, 2, 48_000);
    lines.push(("229 looped at 48000", digest(&out)));

    for (what, value) in &lines {
        println!("archive sound digest: {what}: {value:#018x}");
    }
    let expected: [(&str, u64); 5] = [
        ("634 samples", 0x144a_3b9e_e45e_48f4),
        ("634 mixed at 11025", 0xbf00_aef0_e303_6535),
        ("634 mixed at 48000", 0x0bc9_f774_086a_02bf),
        ("229 samples", 0xf0cc_df49_eced_c85b),
        ("229 looped at 48000", 0x2bf6_ff58_3b5b_d310),
    ];
    assert_eq!(lines, expected, "an archive sound's samples or mix moved");
}
