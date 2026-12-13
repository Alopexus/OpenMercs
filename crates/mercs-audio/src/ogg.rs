//! Ogg pages, and the Opus stream carried in them.
//!
//! This is the container only: it finds packet boundaries, reads the
//! `OpusHead` the stream opens with, and hands the packets on. Decoding them
//! is libopus's job, in the client, because that is the crate ADR 0006 allows
//! a native dependency. Splitting it here keeps the parsing testable with no
//! device, no C and nothing external, which is this crate's whole rule.
//!
//! The format is [RFC 3533] for the pages and [RFC 7845] for what Opus puts
//! in them.
//!
//! [RFC 3533]: https://www.rfc-editor.org/rfc/rfc3533
//! [RFC 7845]: https://www.rfc-editor.org/rfc/rfc7845

/// Every page opens with this, which is also how a reader resynchronises.
const CAPTURE: [u8; 4] = *b"OggS";

/// A page header is 27 bytes before its segment table.
const HEADER_BYTES: usize = 27;

/// Granule positions count samples at 48 kHz whatever the input rate was,
/// which is why an Opus decode is always asked for 48 kHz.
pub const GRANULE_RATE: u32 = 48_000;

/// A page may carry at most 255 segments of at most 255 bytes.
const MAX_PAGE_BODY: usize = 255 * 255;

/// The header of one Ogg page, and where its body sits.
struct Page<'a> {
    continued: bool,
    first: bool,
    last: bool,
    granule: i64,
    serial: u32,
    segments: &'a [u8],
    body: &'a [u8],
    /// The whole page, so a walk can step over it.
    total: usize,
}

/// `OpusHead`, the stream's first packet: RFC 7845 section 5.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub channels: u8,
    /// Samples at 48 kHz the decoder emits before the audio proper, which the
    /// player must discard. Encoders write a few milliseconds of it.
    pub pre_skip: u16,
    /// The rate the material had before encoding. Informational: an Opus
    /// decode is at 48 kHz regardless, and nothing here resamples by it.
    pub input_rate: u32,
    /// A gain in Q7.8 dB the stream asks to be applied on playback.
    pub output_gain_q8: i16,
    pub mapping_family: u8,
}

impl OpusHead {
    /// The output gain as a linear factor.
    #[must_use]
    pub fn gain(&self) -> f32 {
        if self.output_gain_q8 == 0 {
            return 1.0;
        }
        10f32.powf(f32::from(self.output_gain_q8) / (20.0 * 256.0))
    }
}

/// One demuxed Opus stream: its head, its audio packets and how long it runs.
pub struct OpusStream {
    pub head: OpusHead,
    /// The audio packets in order, with the two header packets removed.
    pub packets: Vec<Vec<u8>>,
    /// The last granule position in the stream, which counts 48 kHz samples
    /// including the pre-skip.
    pub final_granule: i64,
}

impl OpusStream {
    /// Samples per channel the stream plays, the pre-skip already removed.
    #[must_use]
    pub fn samples(&self) -> u64 {
        let playable = self.final_granule - i64::from(self.head.pre_skip);
        u64::try_from(playable.max(0)).unwrap_or(0)
    }

    /// The playing length in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.samples() as f64 / f64::from(GRANULE_RATE)
    }
}

/// Read a whole Ogg Opus file.
///
/// Refuses anything it cannot account for rather than playing part of it: a
/// bad checksum, a second logical stream, a head that is not `OpusHead`, or a
/// packet left unterminated at the end of the file.
///
/// # Errors
///
/// Returns the first fault found, as a fixed message.
pub fn read_opus(bytes: &[u8]) -> Result<OpusStream, &'static str> {
    let mut at = 0usize;
    let mut serial = None;
    let mut head = None;
    let mut headers_seen = 0usize;
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut pending: Vec<u8> = Vec::new();
    let mut carrying = false;
    let mut final_granule = 0i64;
    let mut ended = false;

    while at < bytes.len() {
        let page = read_page(&bytes[at..])?;
        at += page.total;

        match serial {
            // Only the first logical stream is played. A chained or
            // multiplexed file is refused rather than half read.
            Some(known) if known != page.serial => return Err("more than one Ogg stream"),
            Some(_) => {}
            None => {
                if !page.first {
                    return Err("the first page does not begin a stream");
                }
                serial = Some(page.serial);
            }
        }
        if ended {
            return Err("a page follows the end of the stream");
        }
        ended = page.last;
        if page.granule >= 0 {
            final_granule = page.granule;
        }
        if page.continued != carrying {
            return Err("a page disagrees with the one before it about a split packet");
        }

        // The segment table gives packet lengths: segments of 255 continue a
        // packet, and any shorter segment ends one. A packet whose last
        // segment is 255 and which reaches the end of the page runs on into
        // the next page.
        let mut body = page.body;
        for &segment in page.segments {
            let length = usize::from(segment);
            let (chunk, rest) = body.split_at(length);
            body = rest;
            pending.extend_from_slice(chunk);
            if segment < 255 {
                let packet = std::mem::take(&mut pending);
                carrying = false;
                match headers_seen {
                    0 => head = Some(read_head(&packet)?),
                    // `OpusTags`, the comment header. Its contents are
                    // metadata this player does not read.
                    1 => {
                        if !packet.starts_with(b"OpusTags") {
                            return Err("the second packet is not OpusTags");
                        }
                    }
                    _ => packets.push(packet),
                }
                headers_seen += 1;
            } else {
                carrying = true;
            }
        }
    }

    if carrying {
        return Err("the file ends inside a packet");
    }
    if !ended {
        return Err("the stream has no end-of-stream page");
    }
    let head = head.ok_or("the file carries no OpusHead")?;
    if packets.is_empty() {
        return Err("the stream carries no audio");
    }
    Ok(OpusStream {
        head,
        packets,
        final_granule,
    })
}

fn read_head(packet: &[u8]) -> Result<OpusHead, &'static str> {
    if !packet.starts_with(b"OpusHead") {
        return Err("the first packet is not OpusHead");
    }
    if packet.len() < 19 {
        return Err("the OpusHead packet is short");
    }
    if packet[8] != 1 {
        return Err("an OpusHead version this player does not know");
    }
    let channels = packet[9];
    if !(channels == 1 || channels == 2) {
        return Err("the stream is neither mono nor stereo");
    }
    let mapping_family = packet[18];
    if mapping_family != 0 {
        // Family 0 is the one that needs no mapping table, and is what any
        // mono or stereo encode produces.
        return Err("a channel mapping family this player does not know");
    }
    Ok(OpusHead {
        channels,
        pre_skip: u16::from_le_bytes([packet[10], packet[11]]),
        input_rate: u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]),
        output_gain_q8: i16::from_le_bytes([packet[16], packet[17]]),
        mapping_family,
    })
}

fn read_page(bytes: &[u8]) -> Result<Page<'_>, &'static str> {
    if bytes.len() < HEADER_BYTES {
        return Err("a page header runs past the end of the file");
    }
    if bytes[..4] != CAPTURE {
        return Err("a page does not begin with the Ogg capture pattern");
    }
    if bytes[4] != 0 {
        return Err("an Ogg page version this player does not know");
    }
    let flags = bytes[5];
    let count = usize::from(bytes[26]);
    let table_end = HEADER_BYTES + count;
    if bytes.len() < table_end {
        return Err("a segment table runs past the end of the file");
    }
    let segments = &bytes[HEADER_BYTES..table_end];
    let body_length: usize = segments.iter().map(|&s| usize::from(s)).sum();
    debug_assert!(body_length <= MAX_PAGE_BODY);
    let total = table_end + body_length;
    if bytes.len() < total {
        return Err("a page body runs past the end of the file");
    }
    let stated = u32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    if checksum(&bytes[..total]) != stated {
        return Err("a page fails its checksum");
    }
    Ok(Page {
        continued: flags & 0x01 != 0,
        first: flags & 0x02 != 0,
        last: flags & 0x04 != 0,
        granule: i64::from_le_bytes([
            bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
        ]),
        serial: u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
        segments,
        body: &bytes[table_end..total],
        total,
    })
}

/// Ogg's CRC-32: polynomial `0x04c11db7`, no reflection, no final inversion,
/// over the whole page with the checksum field read as zero.
fn checksum(page: &[u8]) -> u32 {
    let mut crc = 0u32;
    for (index, &byte) in page.iter().enumerate() {
        // Bytes 22..26 are the field itself.
        let byte = if (22..26).contains(&index) { 0 } else { byte };
        crc = (crc << 8) ^ CRC_TABLE[usize::from(((crc >> 24) as u8) ^ byte)];
    }
    crc
}

const CRC_TABLE: [u32; 256] = crc_table();

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut index = 0usize;
    while index < 256 {
        let mut value = (index as u32) << 24;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 0x8000_0000 != 0 {
                (value << 1) ^ 0x04c1_1db7
            } else {
                value << 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

impl PartialEq for OpusStream {
    fn eq(&self, other: &Self) -> bool {
        self.head == other.head
            && self.packets == other.packets
            && self.final_granule == other.final_granule
    }
}

impl std::fmt::Debug for OpusStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpusStream")
            .field("head", &self.head)
            .field("packets", &self.packets.len())
            .field("final_granule", &self.final_granule)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a page the way an encoder would, so the tests exercise the same
    /// checksum the reader demands.
    fn page(flags: u8, granule: i64, serial: u32, sequence: u32, packets: &[&[u8]]) -> Vec<u8> {
        let mut segments = Vec::new();
        let mut body = Vec::new();
        for packet in packets {
            let mut left = packet.len();
            loop {
                let take = left.min(255);
                segments.push(u8::try_from(take).expect("at most 255"));
                left -= take;
                if take < 255 {
                    break;
                }
            }
            body.extend_from_slice(packet);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&CAPTURE);
        out.push(0);
        out.push(flags);
        out.extend_from_slice(&granule.to_le_bytes());
        out.extend_from_slice(&serial.to_le_bytes());
        out.extend_from_slice(&sequence.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.push(u8::try_from(segments.len()).expect("at most 255 segments"));
        out.extend_from_slice(&segments);
        out.extend_from_slice(&body);
        let crc = checksum(&out);
        out[22..26].copy_from_slice(&crc.to_le_bytes());
        out
    }

    fn head_packet(channels: u8, pre_skip: u16) -> Vec<u8> {
        let mut packet = b"OpusHead".to_vec();
        packet.push(1);
        packet.push(channels);
        packet.extend_from_slice(&pre_skip.to_le_bytes());
        packet.extend_from_slice(&48_000u32.to_le_bytes());
        packet.extend_from_slice(&0i16.to_le_bytes());
        packet.push(0);
        packet
    }

    /// A page built from an explicit segment table, for the cases the
    /// packet-shaped helper above cannot express — a packet that runs off
    /// the end of its page has a table ending in 255 and no terminator.
    fn raw_page(flags: u8, granule: i64, serial: u32, segments: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&CAPTURE);
        out.push(0);
        out.push(flags);
        out.extend_from_slice(&granule.to_le_bytes());
        out.extend_from_slice(&serial.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.push(u8::try_from(segments.len()).expect("at most 255 segments"));
        out.extend_from_slice(segments);
        out.extend_from_slice(body);
        let crc = checksum(&out);
        out[22..26].copy_from_slice(&crc.to_le_bytes());
        out
    }

    fn a_stream_with_serial(serial: u32) -> Vec<u8> {
        let mut file = page(0x02, 0, serial, 0, &[&head_packet(2, 312)]);
        file.extend(page(
            0x00,
            0,
            serial,
            1,
            &[b"OpusTags\x00\x00\x00\x00\x00\x00\x00\x00"],
        ));
        file.extend(page(
            0x04,
            48_312,
            serial,
            2,
            &[&[0xfc, 1, 2, 3], &[0xfc, 4, 5, 6]],
        ));
        file
    }

    fn a_stream() -> Vec<u8> {
        a_stream_with_serial(7)
    }

    #[test]
    fn a_stream_reads_back_its_head_its_packets_and_its_length() {
        let stream = read_opus(&a_stream()).expect("a well formed stream");
        assert_eq!(stream.head.channels, 2);
        assert_eq!(stream.head.pre_skip, 312);
        assert_eq!(stream.head.input_rate, 48_000);
        assert_eq!(stream.packets.len(), 2);
        assert_eq!(stream.packets[0], vec![0xfc, 1, 2, 3]);
        // 48,312 granule less the 312 pre-skip is one second exactly.
        assert_eq!(stream.samples(), 48_000);
        assert!((stream.seconds() - 1.0).abs() < 1e-9);
    }

    /// The case the segment table exists for: one packet split across two
    /// pages, which a reader that treats pages as packets gets wrong.
    #[test]
    fn a_packet_split_across_two_pages_is_rejoined() {
        let long: Vec<u8> = std::iter::repeat_n(0xfc, 300).collect();
        let mut file = page(0x02, 0, 7, 0, &[&head_packet(1, 0)]);
        file.extend(page(0x00, 0, 7, 1, &[b"OpusTags"]));
        // A page whose table is a single 255 says its packet runs on into
        // the next page, which then sets the continued flag and finishes it.
        file.extend(raw_page(0x00, -1, 7, &[255], &long[..255]));
        file.extend(raw_page(0x05, 48_000, 7, &[45], &long[255..]));

        let stream = read_opus(&file).expect("a split packet rejoins");
        assert_eq!(stream.packets.len(), 1);
        assert_eq!(stream.packets[0].len(), 300);
    }

    #[test]
    fn a_corrupt_page_is_refused_rather_than_played() {
        let mut file = a_stream();
        let last = file.len() - 1;
        file[last] ^= 0xff;
        assert_eq!(read_opus(&file), Err("a page fails its checksum"));
    }

    #[test]
    fn the_refusals_name_what_is_wrong() {
        assert_eq!(read_opus(&[]), Err("the stream has no end-of-stream page"));
        assert_eq!(
            read_opus(b"not an ogg file at all, not even close"),
            Err("a page does not begin with the Ogg capture pattern")
        );
        let mut vorbis = page(0x02, 0, 7, 0, &[b"\x01vorbis"]);
        vorbis.extend(page(0x04, 0, 7, 1, &[b"OpusTags"]));
        assert_eq!(read_opus(&vorbis), Err("the first packet is not OpusHead"));
    }

    /// A chained file — two complete logical streams end to end — plays as
    /// one track in some players. This one refuses it, because a bed that
    /// silently played half of what it was given would be hard to notice.
    #[test]
    fn a_second_stream_in_the_file_is_refused() {
        let mut file = a_stream_with_serial(7);
        file.extend(a_stream_with_serial(8));
        assert_eq!(read_opus(&file), Err("more than one Ogg stream"));

        // The same file with the serial repeated is malformed a second way,
        // and the reader says so rather than reading on.
        let mut repeated = a_stream_with_serial(7);
        repeated.extend(a_stream_with_serial(7));
        assert_eq!(
            read_opus(&repeated),
            Err("a page follows the end of the stream")
        );
    }

    #[test]
    fn the_output_gain_is_read_as_a_factor() {
        let head = OpusHead {
            channels: 2,
            pre_skip: 0,
            input_rate: 48_000,
            output_gain_q8: 0,
            mapping_family: 0,
        };
        assert!((head.gain() - 1.0).abs() < 1e-9);
        // -6.02 dB, which is Q7.8 -1541, is a half in amplitude.
        let quieter = OpusHead {
            output_gain_q8: -1541,
            ..head
        };
        assert!((quieter.gain() - 0.5).abs() < 1e-3);
    }
}
