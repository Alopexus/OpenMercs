//! The vendored libopus, as much of it as decoding the shell music needs.
//!
//! ADR 0030 chose the C library over a Rust reimplementation, so this module
//! is the whole of the unsafe surface: five entry points, one owning handle,
//! and a decode that never lets the library write past the buffer it was
//! given. Nothing above this module sees a raw pointer.

use std::ffi::{CStr, c_char, c_int, c_void};

/// libopus decodes at one of five rates; the shell music is 48 kHz, which is
/// the rate its own `OpusHead` declares and the only one this player asks for.
pub const SAMPLE_RATE: i32 = 48_000;

/// The longest packet Opus can carry is 120 ms, and a decode is refused if
/// the buffer cannot hold one. 120 ms at 48 kHz is 5,760 samples per channel.
pub const MAX_FRAME_SAMPLES: usize = 5_760;

// SAFETY CONTRACT for the five declarations below: they are transcribed from
// `include/opus.h` of the vendored release. `opus_decoder_create` returns
// either null or a handle owned by the caller until `opus_decoder_destroy`.
// `opus_decode_float` writes at most `frame_size * channels` floats and
// returns the count of samples per channel, or a negative error code.
unsafe extern "C" {
    fn opus_decoder_create(fs: i32, channels: c_int, error: *mut c_int) -> *mut c_void;
    fn opus_decoder_destroy(st: *mut c_void);
    fn opus_decode_float(
        st: *mut c_void,
        data: *const u8,
        len: i32,
        pcm: *mut f32,
        frame_size: c_int,
        decode_fec: c_int,
    ) -> c_int;
    fn opus_strerror(error: c_int) -> *const c_char;
    fn opus_get_version_string() -> *const c_char;
}

/// What the linked library says it is. The build defines `PACKAGE_VERSION`
/// from the vendored tree, so this is the provenance claim, not a constant in
/// Rust that could drift from the C beside it.
#[must_use]
pub fn version() -> String {
    // SAFETY: the library returns a pointer to a static string literal.
    let raw = unsafe { opus_get_version_string() };
    if raw.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(raw) }
        .to_string_lossy()
        .into_owned()
}

fn message(code: c_int) -> String {
    // SAFETY: `opus_strerror` returns a static string for any input,
    // including codes it does not recognise.
    let raw = unsafe { opus_strerror(code) };
    if raw.is_null() {
        return format!("opus error {code}");
    }
    unsafe { CStr::from_ptr(raw) }
        .to_string_lossy()
        .into_owned()
}

/// One decoder, and the channel count it was created for.
pub struct Decoder {
    handle: *mut c_void,
    channels: usize,
}

// SAFETY: an `OpusDecoder` is a plain state buffer with no interior sharing.
// libopus documents one decoder per stream and no global mutable state in a
// decode; this handle is owned exclusively by the `Decoder` that holds it,
// and `&mut self` is required to decode. Moving one to the audio thread is
// exactly the supported use.
unsafe impl Send for Decoder {}

impl Decoder {
    /// A decoder for `channels` channels at 48 kHz.
    pub fn new(channels: usize) -> Result<Self, String> {
        if !(channels == 1 || channels == 2) {
            return Err(format!("{channels} channels is not mono or stereo"));
        }
        let mut error: c_int = 0;
        // SAFETY: `error` is a live local for the duration of the call, and
        // the rate and channel count are ones libopus accepts.
        let handle = unsafe {
            opus_decoder_create(
                SAMPLE_RATE,
                c_int::try_from(channels).expect("1 or 2 fits"),
                &raw mut error,
            )
        };
        if handle.is_null() || error != 0 {
            return Err(message(error));
        }
        Ok(Self { handle, channels })
    }

    #[must_use]
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Decode one packet, appending interleaved samples to `out`.
    ///
    /// Returns the number of samples per channel decoded. The buffer handed
    /// to C is sized for the longest packet the format allows, so a packet
    /// claiming more than that cannot write past it: libopus refuses with
    /// `OPUS_BUFFER_TOO_SMALL` instead.
    pub fn decode(&mut self, packet: &[u8], out: &mut Vec<f32>) -> Result<usize, String> {
        let mut frame = vec![0f32; MAX_FRAME_SAMPLES * self.channels];
        let len = i32::try_from(packet.len()).map_err(|_| "packet longer than i32".to_string())?;
        // SAFETY: `packet` and `frame` are live for the call; `frame` holds
        // `MAX_FRAME_SAMPLES * channels` floats, which is what `frame_size`
        // claims, and the handle is this decoder's own.
        let decoded = unsafe {
            opus_decode_float(
                self.handle,
                packet.as_ptr(),
                len,
                frame.as_mut_ptr(),
                c_int::try_from(MAX_FRAME_SAMPLES).expect("5760 fits"),
                0,
            )
        };
        if decoded < 0 {
            return Err(message(decoded));
        }
        let samples = usize::try_from(decoded).expect("non-negative");
        out.extend_from_slice(&frame[..samples * self.channels]);
        Ok(samples)
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: the handle came from `opus_decoder_create`, has not been
        // destroyed, and is not reachable after this.
        unsafe { opus_decoder_destroy(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The provenance check: the library that linked is the release under
    /// `third_party/libopus`, reporting the version its own manifest carries.
    #[test]
    fn the_linked_library_is_the_vendored_release() {
        assert_eq!(version(), "libopus 1.5.2");
    }

    #[test]
    fn a_decoder_refuses_a_channel_count_the_format_cannot_carry() {
        assert!(Decoder::new(0).is_err());
        assert!(Decoder::new(3).is_err());
        assert!(Decoder::new(2).is_ok());
    }

    /// Garbage is refused rather than decoded. This is the check that the
    /// error path returns libopus's own message instead of a code.
    #[test]
    fn a_packet_that_is_not_opus_is_refused_with_the_librarys_own_message() {
        let mut decoder = Decoder::new(2).expect("stereo decoder");
        let mut out = Vec::new();
        let refusal = decoder
            .decode(&[0xff, 0xff, 0xff, 0xff], &mut out)
            .expect_err("garbage is not a packet");
        assert!(
            refusal.contains("corrupted") || refusal.contains("invalid"),
            "unexpected refusal: {refusal}"
        );
        assert!(out.is_empty());
    }
}
