//! **The world's material maps block compressed** ([ADR 0047] decision 10,
//! the owner's answer to its question 7, 2026-10-11): each map goes on the
//! device as BC7, a quarter of its bytes. Windows charges a client's GPU
//! memory to the machine's commit, so that is a quarter of the commit too
//! (`docs/perf/load-settle.md`). On by default since the owner judged the
//! look, the same day; `MERCS_TEXTURE_COMPRESSION=off` uploads the maps as
//! they were.
//!
//! - **Only where it can.** A device without `TEXTURE_COMPRESSION_BC`, a map
//!   whose sides are not multiples of four (the 1x1 stand-ins among them),
//!   and a format with no BC7 twin all keep today's upload.
//! - **Shipped with the game** (P6, the owner's Q27 of 2026-10-14: "could we
//!   precalculate that and include it with what we package up"). A map's
//!   blocks are looked for first in the **shipped cache**, a read-only
//!   folder `texture-cache-bc7` beside the client's executable (or
//!   [`SHIPPED_LEVER`]'s), which `mercs-client --probe bc7-bake` fills; then
//!   in the **player's cache** beside the texture cache; and only then
//!   encoded, and kept in the player's. Nothing is ever written to the
//!   shipped folder.
//! - **Packed on disk, the very blocks at load** (P7, the owner's Q20 of
//!   2026-10-15: "Can we reduce the amount of space that the textures
//!   require on disk"). The bake writes each map as `<key>.bc7z`: the plain
//!   file's header under its own magic and the blocks as one raw deflate
//!   stream (`miniz_oxide`, already in the lock through `png`), which a
//!   flight unpacks to exactly the header's length or does not read. The
//!   218 shipped maps take 0.53 of their plain bytes; nothing on the device
//!   or in a frame changes. The player's cache stays plain.
//! - **What is not shipped** (P7, Q20's option (b)): the maps traced from
//!   the original's pixels, which the bake lists in the shipped folder's
//!   `traced.json` for the player's first-run build
//!   (`resident_world::textures::traced`); a flight that meets one before
//!   that build ran encodes it and says so.
//! - **Keyed by what makes the blocks, never by the machine**: a SHA-256 of
//!   the key's version, the encoder's, the levels' rule's, the shape, whether
//!   the map is colour and keyed, and what the map is made from. The reduced
//!   levels are a function of those ([`image_look::mip_chain`]), so a map
//!   found in a cache **skips building its levels** (P5's finding 10), and a
//!   machine whose C runtime rounds `powf` differently in the last bit still
//!   finds the shipped blocks.
//! - **By its recipe** (key layout 3, P8, the owner's Q18 of stage 3: "Yes,
//!   later. agreed."): a map a recipe made ([`Made`]) is keyed by the
//!   recipe's digest, the key of the original it remakes, the size and which
//!   of the recipe's maps it is, and not by its texels. The generator's bytes
//!   are a function of exactly those (ADR 0047 decisions 1 and 2: the digest
//!   holds the generator's version, and the generator takes only the original
//!   whose pixel key the recipe names), so the key stands for the very blocks
//!   the texels would have keyed. So a flight can look its blocks up **before
//!   making the texture** ([`find_made`]), and one that finds them all makes
//!   nothing and writes no uncompressed texture. Any other map (a map with
//!   no recipe, a test's) is keyed by the bytes of its first level, or of
//!   every level where they were handed in. A file of an earlier layout
//!   never reads: the layout is in the magic and in the key's hash.
//! - **The same blocks on every machine.** `block_compression`'s CPU
//!   encoder, its "very fast" BC7 (about 0.7 s a 2048 map with its levels on
//!   16 threads; 40.5 dB on a normal map against 34 for "ultra fast"), the
//!   alpha variant where a map's alpha says something, encodes each 4x4 block
//!   alone with IEEE `+ - * /`, `sqrt`, `min`, `max` and `abs`: no
//!   transcendental, no runtime CPU dispatch, no shared state. The strips a
//!   level is split into across threads give the bytes the whole would
//!   (tests at 1, 4 and every thread, and a pinned digest).
//! - **The levels are the uncompressed path's**: the same chain, each level
//!   encoded on its own, a level smaller than a block padded by its edge.
//!
//! [ADR 0047]: ../../../../docs/decisions/0047-remade-textures.md
//! [`image_look::mip_chain`]: super::image_look::mip_chain

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use block_compression::{BC7Settings, CompressionVariant, encode::compress_rgba8};

/// The lever: `off` (or `0`, `false`, `none`) leaves the world's material
/// maps as they are; anything else, or unset, compresses them.
pub const LEVER: &str = "MERCS_TEXTURE_COMPRESSION";

/// **On unless the lever says off**, and off in the unit tests unless one
/// sets it: they hold the two world renderers to each other byte for
/// byte, and must not write into the player's cache. This module's own
/// tests set it.
const DEFAULT: bool = !cfg!(test);

/// `MERCS_TEXTURE_COMPRESSION_CACHE=<directory>`: the player's blocks kept
/// there in place of beside the texture cache. An instrument (P5): a fresh
/// directory gives a map's first load without touching the player's cache.
pub const CACHE_LEVER: &str = "MERCS_TEXTURE_COMPRESSION_CACHE";

/// `MERCS_TEXTURE_COMPRESSION_SHIPPED=<directory>`: the shipped, read-only
/// blocks there in place of [`SHIPPED_FOLDER`] beside the executable;
/// `off` (or `0`, `false`, `none`) reads no shipped cache (P6).
pub const SHIPPED_LEVER: &str = "MERCS_TEXTURE_COMPRESSION_SHIPPED";

/// The shipped cache's folder beside the client's executable, where a
/// packaged build carries it.
pub const SHIPPED_FOLDER: &str = "texture-cache-bc7";

/// **The ASTC twin's folder** (the Android lane's phase D, the owner's word
/// of 2026-11-29): the same maps as [`SHIPPED_FOLDER`]'s, baked as ASTC 4x4
/// by Arm's `astcenc` on a desktop (`--probe astc-bake`), for a device that
/// uses ASTC. Beside the executable, which on Android resolves inside the
/// selected app-private bundle (`bundled::launch_exe`), or [`SHIPPED_LEVER`]'s.
pub const ASTC_SHIPPED_FOLDER: &str = "texture-cache-astc";

/// **The block formats a map can go on the device as**: BC7 (the desktop's,
/// encoded here or shipped), or ASTC 4x4 (a phone's, shipped only: the client
/// holds no ASTC encoder, the owner's decision 3 of 2026-11-27). Both are 16
/// bytes a 4x4 block, every level's blocks standing alone, so a chain's
/// length, its levels' places and [`Held::lower`] are the same for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blocks {
    Bc7,
    Astc,
}

impl Blocks {
    /// The name the log and the bake's lines use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Blocks::Bc7 => "BC7",
            Blocks::Astc => "ASTC",
        }
    }

    /// The shipped folder's name beside the executable.
    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            Blocks::Bc7 => SHIPPED_FOLDER,
            Blocks::Astc => ASTC_SHIPPED_FOLDER,
        }
    }

    /// A packed shipped file's name after its key.
    #[must_use]
    pub const fn packed_suffix(self) -> &'static str {
        match self {
            Blocks::Bc7 => PACKED_SUFFIX,
            Blocks::Astc => ASTC_PACKED_SUFFIX,
        }
    }

    /// A packed file's magic.
    const fn packed_magic(self) -> &'static [u8; 8] {
        match self {
            Blocks::Bc7 => PACKED_MAGIC,
            Blocks::Astc => ASTC_MAGIC,
        }
    }

    /// The bytes its keys' hash begins with.
    const fn key_domain(self) -> &'static [u8] {
        match self {
            Blocks::Bc7 => KEY_DOMAIN,
            Blocks::Astc => ASTC_KEY_DOMAIN,
        }
    }

    /// Its encoder's version, in its keys.
    const fn encoder_version(self) -> u32 {
        match self {
            Blocks::Bc7 => ENCODER_VERSION,
            Blocks::Astc => ASTC_ENCODER_VERSION,
        }
    }

    /// The device's format for an uncompressed colour or data format.
    #[must_use]
    pub fn twin(self, format: wgpu::TextureFormat) -> Option<wgpu::TextureFormat> {
        match self {
            Blocks::Bc7 => bc_format(format),
            Blocks::Astc => astc_format(format),
        }
    }

    /// The device feature that samples it.
    const fn feature(self) -> wgpu::Features {
        match self {
            Blocks::Bc7 => wgpu::Features::TEXTURE_COMPRESSION_BC,
            Blocks::Astc => wgpu::Features::TEXTURE_COMPRESSION_ASTC,
        }
    }
}

/// Request one supported texture family. Android ships ASTC, desktop ships BC7.
/// HDR is optional even on a device that can display ASTC colour maps.
pub(super) fn texture_features(features: wgpu::Features, android: bool) -> wgpu::Features {
    use wgpu::Features as F;
    let bc = features & F::TEXTURE_COMPRESSION_BC;
    if (android || bc.is_empty()) && features.contains(F::TEXTURE_COMPRESSION_ASTC) {
        features & (F::TEXTURE_COMPRESSION_ASTC | F::TEXTURE_COMPRESSION_ASTC_HDR)
    } else {
        bc
    }
}

/// The format enabled at device creation, in the same order as the package.
#[must_use]
pub fn device_blocks(features: wgpu::Features) -> Option<Blocks> {
    let features = texture_features(features, cfg!(target_os = "android"));
    [Blocks::Bc7, Blocks::Astc]
        .into_iter()
        .find(|b| features.contains(b.feature()))
}

/// What the device made last takes: 0 none made yet, else
/// [`device_blocks`]'s answer (1 BC7, 2 ASTC, 3 none).
static DEVICE_BLOCKS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// **The client's device is made**: its block format is noted, which picks
/// the shipped folder from here on (`hardware::request_device`).
pub fn note_device(features: wgpu::Features) {
    let word = match device_blocks(features) {
        Some(Blocks::Bc7) => 1,
        Some(Blocks::Astc) => 2,
        None => 3,
    };
    DEVICE_BLOCKS.store(word, Ordering::Relaxed);
    DEVICE_ASTC_HDR.store(
        features.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC_HDR),
        Ordering::Relaxed,
    );
}

/// Whether the device made last takes ASTC's HDR profile.
static DEVICE_ASTC_HDR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// **Whether a loose map of `kind` goes on the device as ASTC** (phase D3,
/// the shell rooms): the lever on, the device using ASTC, and
/// for an HDR map its HDR profile too. Never on a desktop that takes BC.
#[must_use]
pub fn loose_astc(kind: Loose) -> bool {
    chosen()
        && DEVICE_BLOCKS.load(Ordering::Relaxed) == 2
        && (kind != Loose::Hdr || DEVICE_ASTC_HDR.load(Ordering::Relaxed))
}

/// **A loose map's kind** (D3): what its file holds and how its levels are
/// made and read: an sRGB colour map, a linear data map (both 8 bits a
/// channel), or a half-float HDR map (the rooms' `.rgba16f`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loose {
    Colour,
    Data,
    Hdr,
}

impl Loose {
    fn word(self) -> u8 {
        match self {
            Loose::Colour => 1,
            Loose::Data => 2,
            Loose::Hdr => 3,
        }
    }

    /// The device's ASTC 4x4 format for it.
    #[must_use]
    pub fn format(self) -> wgpu::TextureFormat {
        let channel = match self {
            Loose::Colour => wgpu::AstcChannel::UnormSrgb,
            Loose::Data => wgpu::AstcChannel::Unorm,
            Loose::Hdr => wgpu::AstcChannel::Hdr,
        };
        wgpu::TextureFormat::Astc {
            block: wgpu::AstcBlock::B4x4,
            channel,
        }
    }

    /// `astcenc`'s profile and preset (the owner's word: `-thorough` for
    /// colour, `-medium` for data; HDR light and emission are colour).
    #[cfg(test)]
    fn settings(self) -> (&'static str, &'static str) {
        match self {
            Loose::Colour => ASTC_SETTINGS[0],
            Loose::Data => ASTC_SETTINGS[1],
            Loose::Hdr => ("-cH", "-thorough"),
        }
    }
}

/// A loose map's ASTC file's magic: its own, as its key is its source's bytes.
const LOOSE_MAGIC: &[u8; 8] = b"MLASTC\0\x01";

/// **A loose map's ASTC file**: beside its source, its name with `.astcz`
/// added (`office-base.png.astcz`).
#[must_use]
pub fn loose_file(source: &Path) -> PathBuf {
    let mut name = source.as_os_str().to_owned();
    name.push(".astcz");
    PathBuf::from(name)
}

/// A loose file's header: the magic, the shape, the version of the
/// encoder's settings, the kind, the SHA-256 of the source file's bytes, the
/// blocks' length.
fn loose_header(
    width: u32,
    height: u32,
    levels: u32,
    kind: Loose,
    source: &[u8],
    len: usize,
) -> Vec<u8> {
    let mut bytes = LOOSE_MAGIC.to_vec();
    for word in [width, height, levels, ASTC_ENCODER_VERSION] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.push(kind.word());
    bytes.extend_from_slice(&mercs_texgen::key::sha256(&[source]));
    bytes.extend_from_slice(&(len as u64).to_le_bytes());
    bytes
}

/// **A loose map's blocks from its ASTC file** (D3): read where the file's
/// header names this source's bytes, this kind and this shape, and its
/// stream unpacks to exactly the chain's length; `None` otherwise, and the
/// caller decodes the source as before.
#[must_use]
pub fn read_loose(
    source_path: &Path,
    source: &[u8],
    kind: Loose,
    shape: (u32, u32, u32),
) -> Option<Vec<u8>> {
    read_loose_at(&loose_file(source_path), source, kind, shape)
}

/// [`read_loose`] from the ASTC file at `file`, wherever it is (the bake's
/// read-back, in a folder apart from its sources).
#[must_use]
pub fn read_loose_at(
    file: &Path,
    source: &[u8],
    kind: Loose,
    shape: (u32, u32, u32),
) -> Option<Vec<u8>> {
    let (width, height, levels) = shape;
    let len = blocks_len(width, height, levels);
    let header = loose_header(width, height, levels, kind, source, len);
    let bytes = std::fs::read(file).ok()?;
    let stream = bytes.strip_prefix(header.as_slice())?;
    let blocks = miniz_oxide::inflate::decompress_to_vec_with_limit(stream, len).ok()?;
    (blocks.len() == len).then_some(blocks)
}

/// **The shape a loose file says it holds** (width, height, levels), from
/// its header alone: what the loader needs before it checks the file
/// against its source (D3).
#[must_use]
pub fn loose_shape(source_path: &Path) -> Option<(u32, u32, u32)> {
    let mut start = [0u8; 20];
    let mut file = std::fs::File::open(loose_file(source_path)).ok()?;
    std::io::Read::read_exact(&mut file, &mut start).ok()?;
    let word =
        |at: usize| u32::from_le_bytes([start[at], start[at + 1], start[at + 2], start[at + 3]]);
    (start[..8] == LOOSE_MAGIC[..]).then(|| (word(8), word(12), word(16)))
}

/// **A loose map baked as ASTC 4x4** (D3): `chain`, the levels its loader
/// makes (8-bit RGBA for colour and data, half-float RGBA for HDR), each
/// level encoded by `astcenc` on its own, packed into `out` under
/// [`loose_header`]. Returns the file's bytes.
///
/// # Errors
/// The encoder failed, or the file could not be written.
#[cfg(test)]
pub fn bake_loose(
    out: &Path,
    source: &[u8],
    kind: Loose,
    shape: (u32, u32, u32),
    chain: &[u8],
    threads: usize,
    encoder: &Astcenc,
) -> Result<u64, String> {
    let (width, height, levels) = shape;
    let len = blocks_len(width, height, levels);
    let header = loose_header(width, height, levels, kind, source, len);
    let work = out.with_extension("astc-work");
    let blocks = loose_chain(&work, shape, chain, kind, threads, encoder);
    let _ = std::fs::remove_dir_all(&work);
    let blocks = blocks?;
    if blocks.len() != len {
        return Err(format!("{} bytes of blocks, not {len}", blocks.len()));
    }
    let stream = miniz_oxide::deflate::compress_to_vec(&blocks, PACK_LEVEL);
    write(out, &header, &stream).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((header.len() + stream.len()) as u64)
}

/// A loose chain's levels as ASTC 4x4 blocks: an 8-bit level as a Targa,
/// a half-float level as a KTX, each through `astcenc` with its kind's
/// settings.
#[cfg(test)]
fn loose_chain(
    work: &Path,
    shape: (u32, u32, u32),
    chain: &[u8],
    kind: Loose,
    threads: usize,
    encoder: &Astcenc,
) -> Result<Vec<u8>, String> {
    let (width, height, levels) = shape;
    std::fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let (profile, preset) = kind.settings();
    let texel = if kind == Loose::Hdr { 8 } else { 4 };
    let mut blocks = Vec::with_capacity(blocks_len(width, height, levels));
    let mut at = 0;
    for level in 0..levels {
        let (w, h) = (level_side(width, level), level_side(height, level));
        let size = w as usize * h as usize * texel;
        let texels = chain
            .get(at..at + size)
            .ok_or_else(|| format!("the chain ends before level {level}"))?;
        at += size;
        let (input, image) = if kind == Loose::Hdr {
            (
                work.join(format!("level-{level}.ktx")),
                ktx_half(w, h, texels),
            )
        } else {
            (work.join(format!("level-{level}.tga")), targa(w, h, texels))
        };
        let output = work.join(format!("level-{level}.astc"));
        std::fs::write(&input, image).map_err(|e| format!("{}: {e}", input.display()))?;
        let ran = std::process::Command::new(&encoder.exe)
            .arg(profile)
            .arg(&input)
            .arg(&output)
            .args(["4x4", preset, "-j", &threads.max(1).to_string(), "-silent"])
            .output()
            .map_err(|e| format!("{}: {e}", encoder.exe.display()))?;
        if !ran.status.success() {
            return Err(format!(
                "astcenc {profile} {preset} on level {level} ({w}x{h}): {} {}",
                ran.status,
                String::from_utf8_lossy(&ran.stderr).trim()
            ));
        }
        let file = std::fs::read(&output).map_err(|e| format!("{}: {e}", output.display()))?;
        blocks.extend_from_slice(astcenc_blocks(&file, w, h)?);
    }
    Ok(blocks)
}

/// **Half-float RGBA texels as a KTX 1 file** (`GL_HALF_FLOAT`, `GL_RGBA`,
/// `GL_RGBA16F`, one level), rows as given, the first the top.
#[cfg(test)]
fn ktx_half(width: u32, height: u32, texels: &[u8]) -> Vec<u8> {
    let mut bytes = vec![
        0xAB, b'K', b'T', b'X', b' ', b'1', b'1', 0xBB, b'\r', b'\n', 0x1A, b'\n',
    ];
    for word in [
        0x0403_0201u32,
        0x140B,
        2,
        0x1908,
        0x881A,
        0x1908,
        width,
        height,
        0,
        0,
        1,
        1,
        0,
        texels.len() as u32,
    ] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(texels);
    bytes
}

/// **The format whose shipped folder is looked for**: ASTC where the
/// client's device selected ASTC, or before any device on Android
/// (the Graphics page's `Auto` is read before the first flight); BC7
/// otherwise, as it always was (a device that takes neither included: it
/// draws the remade maps uncompressed where the BC7 folder is found).
#[must_use]
pub fn shipped_blocks() -> Blocks {
    match DEVICE_BLOCKS.load(Ordering::Relaxed) {
        2 => Blocks::Astc,
        0 if cfg!(target_os = "android") => Blocks::Astc,
        _ => Blocks::Bc7,
    }
}

/// `MERCS_TEXTURE_COMPRESSION_TRACE=1`: a line for every map compressed,
/// its shape, its key and where its blocks came from (P5).
pub const TRACE_LEVER: &str = "MERCS_TEXTURE_COMPRESSION_TRACE";

/// The cache file's magic, which names its layout and its key's: the second
/// keyed by the first level (P6), the third by the recipe where a recipe
/// made the map (P8); a file of an earlier layout never reads.
const MAGIC: &[u8; 8] = b"MBC7\0\0\0\x03";

/// **A packed file's magic** (P7): the same header as [`MAGIC`]'s, and the
/// blocks after it as one raw deflate stream, which unpacks to exactly the
/// header's length or is not read. Only the shipped folder holds packed
/// files (`<key>.bc7z`, [`PACKED_SUFFIX`]); the player's cache keeps its
/// blocks plain, as they are read on every flight. A plain reader never
/// opens one, and a packed file of another layout never reads.
const PACKED_MAGIC: &[u8; 8] = b"MBC7Z\0\0\x01";

/// A packed file's name after its key.
pub const PACKED_SUFFIX: &str = ".bc7z";

/// **An ASTC file's magic** (phase D): [`PACKED_MAGIC`]'s header with its
/// own magic, then the blocks of every level as one raw deflate stream.
/// ASTC files are only ever shipped, so only packed.
const ASTC_MAGIC: &[u8; 8] = b"MASTC\0\0\x01";

/// An ASTC file's name after its key.
pub const ASTC_PACKED_SUFFIX: &str = ".astcz";

/// The bytes an ASTC key's hash begins with: [`made_key`]'s recipe under its
/// own domain, so no ASTC key is a BC7 one.
const ASTC_KEY_DOMAIN: &[u8; 24] = b"OpenMercs ASTC blocks v1";

/// Raised when the ASTC bake's encoder or its settings change the blocks:
/// Arm's `astcenc` 5.7.1, 4x4, `-cs -thorough` for a colour map and `-cl
/// -medium` for a data map ([`ASTC_SETTINGS`]). The bake writes the
/// encoder's version and SHA-256 in each scene's manifest.
const ASTC_ENCODER_VERSION: u32 = 1;

/// The `astcenc` arguments for a colour map and a data map (the owner's word,
/// phase D's plan: `-thorough` for colour, `-medium` for data).
pub const ASTC_SETTINGS: [(&str, &str); 2] = [("-cs", "-thorough"), ("-cl", "-medium")];

/// `astcenc`'s own file's magic, and its header's length.
const ASTCENC_MAGIC: [u8; 4] = [0x13, 0xAB, 0xA1, 0x5C];
const ASTCENC_HEADER: usize = 16;

/// The deflate level the bake packs at: miniz's highest. Unpacking costs
/// the same whatever it was packed at.
const PACK_LEVEL: u8 = 10;

/// The list of traced maps the release leaves out
/// (`resident_world::textures::traced`), read here to say in a flight's log
/// which of its encodes were those.
const TRACED_LIST: &str = "traced.json";

/// A traced map whose blocks the player's archive keys differently: the
/// bake's key's file holds the key his maps were kept under (P7).
const REKEYED_SUFFIX: &str = ".rekeyed";
/// Raised when the encoder, its settings or `block_compression`'s version
/// change the blocks: every key misses. The pinned digest in the tests
/// fails first.
const ENCODER_VERSION: u32 = 1;
/// Raised when [`super::image_look::mip_chain`] changes a level: a key made
/// from the first level alone stands for the levels that rule makes. Its
/// pinned digest in the tests fails first.
const CHAIN_VERSION: u32 = 1;
/// The bytes every key's hash begins with: its layout's number, so no key of
/// one layout is another's.
const KEY_DOMAIN: &[u8; 24] = b"OpenMercs BC7 blocks v3\0";
/// The bytes a recipe's maps' identity ([`recipe_maps`]) begins with.
const RECIPE_DOMAIN: &[u8; 26] = b"OpenMercs recipe's maps 1\0";
/// The texels hashed a piece, each piece on a thread and its digest hashed
/// into the key: the same key whatever the thread count.
const HASH_PIECE: usize = 1 << 20;

/// Whether the maps are compressed: [`LEVER`], or [`DEFAULT`] unset.
#[must_use]
pub fn chosen() -> bool {
    std::env::var(LEVER).map_or(DEFAULT, |v| !off_word(&v))
}

fn off_word(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "off" | "0" | "false" | "none"
    )
}

/// The BC7 twin of an uncompressed colour or data format.
#[must_use]
pub fn bc_format(format: wgpu::TextureFormat) -> Option<wgpu::TextureFormat> {
    match format {
        wgpu::TextureFormat::Rgba8Unorm => Some(wgpu::TextureFormat::Bc7RgbaUnorm),
        wgpu::TextureFormat::Rgba8UnormSrgb => Some(wgpu::TextureFormat::Bc7RgbaUnormSrgb),
        _ => None,
    }
}

/// The ASTC 4x4 twin of an uncompressed colour or data format.
#[must_use]
pub fn astc_format(format: wgpu::TextureFormat) -> Option<wgpu::TextureFormat> {
    let channel = match format {
        wgpu::TextureFormat::Rgba8Unorm => wgpu::AstcChannel::Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb => wgpu::AstcChannel::UnormSrgb,
        _ => return None,
    };
    Some(wgpu::TextureFormat::Astc {
        block: wgpu::AstcBlock::B4x4,
        channel,
    })
}

/// The settings for a map: the alpha variant where its alpha varies.
fn settings(alpha: bool) -> BC7Settings {
    if alpha {
        BC7Settings::alpha_very_fast()
    } else {
        BC7Settings::opaque_very_fast()
    }
}

/// A level's side: the device's, `side >> level`, at least one.
fn level_side(side: u32, level: u32) -> u32 {
    (side >> level).max(1)
}

/// The levels [`super::image_look::mip_chain`] makes from `width` x
/// `height`: down to one texel.
fn full_levels(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// The bytes of an uncompressed chain of `levels` from `width` x `height`.
fn chain_len(width: u32, height: u32, levels: u32) -> usize {
    (0..levels)
        .map(|l| level_side(width, l) as usize * level_side(height, l) as usize * 4)
        .sum()
}

/// The bytes of a chain's blocks.
fn blocks_len(width: u32, height: u32, levels: u32) -> usize {
    (0..levels)
        .map(|l| {
            let (w, h) = (level_side(width, l), level_side(height, l));
            w.div_ceil(4) as usize * h.div_ceil(4) as usize * 16
        })
        .sum()
}

/// **The bytes a square map of `side` takes on the device with all its
/// levels** (ADR 0191, the Graphics page's estimate): its blocks' where
/// `compressed`, its texels' otherwise.
#[must_use]
pub fn chain_bytes(side: u32, compressed: bool) -> u64 {
    let levels = full_levels(side, side);
    if compressed {
        blocks_len(side, side, levels) as u64
    } else {
        chain_len(side, side, levels) as u64
    }
}

/// The machine's threads.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// **A map's texels as handed in**: its first level, whose levels are made
/// here when its blocks are not found; or every level already made.
#[derive(Debug, Clone, Copy)]
pub enum Texels<'a> {
    /// The first level alone, `width * height * 4` bytes.
    Level(&'a [u8]),
    /// Every level, one after another, as the device takes them.
    Chain { levels: u32, bytes: &'a [u8] },
}

/// **Which of a recipe's maps** a map is (P8): the three the generator makes,
/// or the surface a second shallow material draws, which is the normal's
/// `x` and `y` and the ORM's roughness and occlusion in one map
/// (`resident_world::material_blend::surface_of`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Albedo,
    Normal,
    Orm,
    Surface,
}

impl Slot {
    /// The byte the key hashes.
    fn word(self) -> u8 {
        match self {
            Slot::Albedo => 1,
            Slot::Normal => 2,
            Slot::Orm => 3,
            Slot::Surface => 4,
        }
    }
}

/// **What made a map** (P8): one of the maps of a recipe at a size, its
/// identity [`recipe_maps`]'s digest. A map that carries it is keyed by it
/// and not by its texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Made {
    pub recipe: [u8; 32],
    pub slot: Slot,
}

/// **A recipe's maps at a size, named** (P8): the SHA-256 of the recipe's
/// digest (its generator's version and every field it parsed,
/// `mercs_texgen::recipe::Recipe::digest`), the pixel key of the original it
/// remakes and the side. The generator makes the same bytes from these on
/// every machine (ADR 0047 decision 2), and takes no original but the one
/// whose pixel key the recipe names, so nothing else decides the maps.
#[must_use]
pub fn recipe_maps(digest: &[u8; 32], original: &[u8; 32], size: u32) -> [u8; 32] {
    mercs_texgen::key::sha256(&[RECIPE_DOMAIN, digest, original, &size.to_le_bytes()])
}

/// **One map to compress**: its shape, whether it is a colour map (its
/// levels averaged in linear light) and keyed (weighted by its alpha), its
/// texels, and what made it where a recipe did (its key then, P8).
#[derive(Debug, Clone, Copy)]
pub struct MapIn<'a> {
    pub width: u32,
    pub height: u32,
    pub colour: bool,
    pub keyed: bool,
    pub texels: Texels<'a>,
    pub made: Option<Made>,
}

impl MapIn<'_> {
    /// Its levels on the device.
    fn levels(&self) -> u32 {
        match self.texels {
            Texels::Level(_) => full_levels(self.width, self.height),
            Texels::Chain { levels, .. } => levels,
        }
    }

    /// Its first level's texels.
    fn level_zero(&self) -> &[u8] {
        let len = self.width as usize * self.height as usize * 4;
        match self.texels {
            Texels::Level(bytes) | Texels::Chain { bytes, .. } => &bytes[..len.min(bytes.len())],
        }
    }

    /// Whether it can go on the device as BC7: whole, with sides that are
    /// multiples of four.
    fn compressible(&self) -> bool {
        let whole = match self.texels {
            Texels::Level(bytes) => bytes.len() == chain_len(self.width, self.height, 1),
            Texels::Chain { levels, bytes } => {
                levels > 0 && bytes.len() == chain_len(self.width, self.height, levels)
            }
        };
        whole && self.width > 0 && self.height > 0 && self.width % 4 == 0 && self.height % 4 == 0
    }

    /// Whether its alpha says something, which picks the encoder's variant.
    fn alpha(&self) -> bool {
        self.level_zero().chunks_exact(4).any(|p| p[3] != 255)
    }
}

/// **One level's texels as BC7 blocks**: padded by its edge to whole
/// blocks, encoded in strips of block rows across `threads`. The strips give
/// the bytes the whole would: each block is encoded alone.
fn encode_level(texels: &[u8], width: u32, height: u32, alpha: bool, threads: usize) -> Vec<u8> {
    let (padded_width, padded_height) = (width.div_ceil(4) * 4, height.div_ceil(4) * 4);
    let padded: std::borrow::Cow<'_, [u8]> = if (padded_width, padded_height) == (width, height) {
        texels.into()
    } else {
        let mut grown = Vec::with_capacity(padded_width as usize * padded_height as usize * 4);
        for y in 0..padded_height {
            let row = y.min(height - 1) as usize * width as usize * 4;
            for x in 0..padded_width {
                let at = row + x.min(width - 1) as usize * 4;
                grown.extend_from_slice(&texels[at..at + 4]);
            }
        }
        grown.into()
    };
    let variant = CompressionVariant::BC7(settings(alpha));
    let mut blocks = vec![0u8; variant.blocks_byte_size(padded_width, padded_height)];
    let block_rows = (padded_height / 4) as usize;
    let per_strip = block_rows.div_ceil(threads.max(1)).max(1);
    let row_in = padded_width as usize * 4 * 4;
    let row_out = variant.blocks_byte_size(padded_width, 4);
    let padded = &padded[..];
    std::thread::scope(|scope| {
        for (strip, out) in blocks.chunks_mut(per_strip * row_out).enumerate() {
            let rows = out.len() / row_out;
            let from = strip * per_strip * row_in;
            let source = &padded[from..from + rows * row_in];
            scope.spawn(move || {
                compress_rgba8(
                    variant,
                    source,
                    out,
                    padded_width,
                    rows as u32 * 4,
                    padded_width * 4,
                );
            });
        }
    });
    blocks
}

/// **A chain's levels as BC7 blocks**, level after level, as the device
/// takes a compressed texture's data.
fn encode_chain(
    width: u32,
    height: u32,
    levels: u32,
    chain: &[u8],
    alpha: bool,
    threads: usize,
) -> Vec<u8> {
    let mut blocks = Vec::with_capacity(blocks_len(width, height, levels));
    let mut at = 0;
    for level in 0..levels {
        let (w, h) = (level_side(width, level), level_side(height, level));
        let len = w as usize * h as usize * 4;
        blocks.extend(encode_level(&chain[at..at + len], w, h, alpha, threads));
        at += len;
    }
    blocks
}

/// **A recipe's map's key** (layout 3, P8): the SHA-256 of the versions, the
/// shape, the map's kind and what made it, its first 16 bytes. No texel is
/// read, so a flight can ask for it before the texture is made.
fn made_key(width: u32, height: u32, colour: bool, keyed: bool, made: &Made) -> [u8; 16] {
    made_key_for(Blocks::Bc7, width, height, colour, keyed, made)
}

/// [`made_key`] for a format: the same recipe under its domain and its
/// encoder's version.
fn made_key_for(
    blocks: Blocks,
    width: u32,
    height: u32,
    colour: bool,
    keyed: bool,
    made: &Made,
) -> [u8; 16] {
    let mut words = Vec::with_capacity(20);
    for word in [
        blocks.encoder_version(),
        CHAIN_VERSION,
        width,
        height,
        full_levels(width, height),
    ] {
        words.extend_from_slice(&word.to_le_bytes());
    }
    // The third kind: by its recipe (the first two are by texels).
    let flags = [u8::from(colour), u8::from(keyed), 2, made.slot.word()];
    let digest = mercs_texgen::key::sha256(&[blocks.key_domain(), &words, &flags, &made.recipe]);
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..16]);
    key
}

/// **A map's key**: by what made it where a recipe did ([`made_key`]);
/// otherwise the SHA-256 of the versions, the shape, the map's kind and its
/// texels (the first level's, or every level's where they were handed in),
/// its first 16 bytes. The texels are hashed a megabyte a piece on
/// `threads` and the pieces' digests hashed in order, so the key does not
/// depend on the thread count.
fn key(map: &MapIn<'_>, threads: usize) -> [u8; 16] {
    if let Some(made) = &map.made {
        return made_key(map.width, map.height, map.colour, map.keyed, made);
    }
    let (kind, hashed) = match map.texels {
        Texels::Level(bytes) => (0u8, bytes),
        Texels::Chain { bytes, .. } => (1u8, bytes),
    };
    let pieces: Vec<&[u8]> = hashed.chunks(HASH_PIECE).collect();
    let mut digests = vec![[0u8; 32]; pieces.len()];
    let per = pieces.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|scope| {
        for (out, from) in digests.chunks_mut(per).zip(pieces.chunks(per)) {
            scope.spawn(move || {
                for (digest, piece) in out.iter_mut().zip(from) {
                    *digest = mercs_texgen::key::sha256(&[piece]);
                }
            });
        }
    });
    let mut words = Vec::with_capacity(20);
    for word in [
        ENCODER_VERSION,
        CHAIN_VERSION,
        map.width,
        map.height,
        map.levels(),
    ] {
        words.extend_from_slice(&word.to_le_bytes());
    }
    let flags = [u8::from(map.colour), u8::from(map.keyed), kind];
    let digest = mercs_texgen::key::sha256(&[KEY_DOMAIN, &words, &flags, &digests.concat()]);
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..16]);
    key
}

fn hex(key: &[u8; 16]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

/// A key's file in a cache folder.
fn file_in(root: &Path, key: &[u8; 16]) -> PathBuf {
    root.join(format!("{}.bc7", hex(key)))
}

/// A key's packed file in a shipped folder.
fn packed_in(root: &Path, key: &[u8; 16]) -> PathBuf {
    packed_in_for(Blocks::Bc7, root, key)
}

/// A key's packed file of a format in a shipped folder.
fn packed_in_for(blocks: Blocks, root: &Path, key: &[u8; 16]) -> PathBuf {
    root.join(format!("{}{}", hex(key), blocks.packed_suffix()))
}

fn unhex(text: &str) -> Option<[u8; 16]> {
    let text = text.trim();
    if text.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(key)
}

/// **The player's blocks' directory**, beside the texture cache's
/// (`texture-cache-bc7`), or [`CACHE_LEVER`]'s, or `None` where there is
/// no cache.
fn root() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os(CACHE_LEVER).filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(chosen));
    }
    let cache = mercs_texgen::cache::default_root()?;
    let name = cache.file_name()?.to_string_lossy().into_owned();
    Some(cache.with_file_name(format!("{name}-bc7")))
}

/// **The player's blocks' directory** ([`root`]'s), for the old caches'
/// prune (P9, `resident_world::textures::prune`).
#[must_use]
pub fn player_root() -> Option<PathBuf> {
    root()
}

/// **The layout a block file's first bytes name**: `Some(n)` for a plain
/// file of layout `n` (the current is [`LAYOUT`]), `None` for anything else
/// (a packed file, another magic, too short). For the prune: a file of an
/// earlier layout never reads (P9).
#[must_use]
pub fn layout_of(first: &[u8]) -> Option<u8> {
    (first.len() >= MAGIC.len() && first[..7] == MAGIC[..7]).then(|| first[7])
}

/// The plain block file's layout this build reads and writes.
pub const LAYOUT: u8 = MAGIC[7];

/// A block file's suffix in the player's cache.
pub const PLAIN_SUFFIX: &str = ".bc7";

/// A re-keyed note's suffix in the player's cache (P7).
pub const REKEYED_NOTE_SUFFIX: &str = REKEYED_SUFFIX;

/// **The shipped cache's directory**: [`SHIPPED_LEVER`]'s (none where it
/// says off), else the folder of the format the device takes
/// ([`shipped_blocks`]: [`SHIPPED_FOLDER`], or [`ASTC_SHIPPED_FOLDER`] on a
/// device using ASTC) beside the executable where it is
/// there; on Android that is the app's bundled folder
/// (`bundled::launch_exe`). Never written.
#[must_use]
pub fn shipped_root() -> Option<PathBuf> {
    shipped_root_for(shipped_blocks())
}

/// [`shipped_root`] for a format's folder.
fn shipped_root_for(format: Blocks) -> Option<PathBuf> {
    shipped_root_in(
        std::env::var(SHIPPED_LEVER).ok().as_deref(),
        crate::bundled::launch_exe().as_deref(),
        format.folder(),
    )
}

#[cfg(test)]
fn shipped_root_from(lever: Option<&str>, exe: Option<&Path>) -> Option<PathBuf> {
    shipped_root_in(lever, exe, SHIPPED_FOLDER)
}

fn shipped_root_in(lever: Option<&str>, exe: Option<&Path>, folder: &str) -> Option<PathBuf> {
    match lever.map(str::trim).filter(|v| !v.is_empty()) {
        Some(word) if off_word(word) => None,
        Some(dir) => Some(PathBuf::from(dir)),
        None => exe
            .and_then(Path::parent)
            .map(|dir| dir.join(folder))
            .filter(|dir| dir.is_dir()),
    }
}

/// The header a file's blocks are checked against.
fn header(key: &[u8; 16], width: u32, height: u32, levels: u32, len: usize) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    for word in [width, height, levels] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(key);
    bytes.extend_from_slice(&(len as u64).to_le_bytes());
    bytes
}

/// The blocks a file holds, when its header is the one asked for.
fn read(path: &Path, expected: &[u8], len: usize) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() == expected.len() + len && bytes.starts_with(expected))
        .then(|| bytes[expected.len()..].to_vec())
}

/// Written to a temporary name and renamed, so a run cut short leaves no
/// file that reads.
fn write(path: &Path, header: &[u8], blocks: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("partial");
    let mut bytes = header.to_vec();
    bytes.extend_from_slice(blocks);
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

/// A plain header's packed twin: the packed magic in place of the plain.
fn packed_header(plain: &[u8]) -> Vec<u8> {
    packed_header_for(Blocks::Bc7, plain)
}

/// A plain header's packed twin in a format: its magic in place of the plain.
fn packed_header_for(blocks: Blocks, plain: &[u8]) -> Vec<u8> {
    let mut bytes = blocks.packed_magic().to_vec();
    bytes.extend_from_slice(&plain[MAGIC.len()..]);
    bytes
}

/// **The blocks a packed file holds**, when its header is the one asked for
/// and its stream unpacks to exactly `len` bytes; and the bytes it unpacked.
fn read_packed(path: &Path, expected: &[u8], len: usize) -> Option<Vec<u8>> {
    read_packed_for(Blocks::Bc7, path, expected, len)
}

/// [`read_packed`] for a format's file.
fn read_packed_for(blocks: Blocks, path: &Path, expected: &[u8], len: usize) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let header = packed_header_for(blocks, expected);
    let stream = bytes.strip_prefix(header.as_slice())?;
    let blocks = miniz_oxide::inflate::decompress_to_vec_with_limit(stream, len).ok()?;
    (blocks.len() == len).then_some(blocks)
}

/// **Packed and written** as [`write`] writes: the blocks as one raw
/// deflate stream after the packed header. Returns the file's bytes.
fn write_packed(path: &Path, header: &[u8], blocks: &[u8]) -> std::io::Result<u64> {
    write_packed_for(Blocks::Bc7, path, header, blocks)
}

/// [`write_packed`] in a format's file.
fn write_packed_for(
    format: Blocks,
    path: &Path,
    header: &[u8],
    blocks: &[u8],
) -> std::io::Result<u64> {
    let stream = miniz_oxide::deflate::compress_to_vec(blocks, PACK_LEVEL);
    let header = packed_header_for(format, header);
    write(path, &header, &stream)?;
    Ok((header.len() + stream.len()) as u64)
}

/// Where a map's blocks came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The shipped, read-only cache.
    Shipped,
    /// The player's own cache.
    Player,
    /// Encoded now.
    Encoded,
}

/// A map's blocks, their levels and key, where they came from, and the
/// encoding's time where they were encoded.
struct Found {
    blocks: Vec<u8>,
    levels: u32,
    key: [u8; 16],
    source: Source,
    encoded_in: Option<Duration>,
    /// Whether the encoded blocks could not be kept, and why.
    unkept: Option<std::io::Error>,
    /// Whether they were unpacked from a packed shipped file.
    unpacked: bool,
}

/// **The blocks under `key`** whose file's header is `expected`: from
/// `shipped` (plain, else packed), else from `player`; where they came from,
/// and whether they were unpacked.
fn cached(
    key: &[u8; 16],
    expected: &[u8],
    len: usize,
    shipped: Option<&Path>,
    player: Option<&Path>,
) -> Option<(Vec<u8>, Source, bool)> {
    if let Some(root) = shipped {
        if let Some(blocks) = read(&file_in(root, key), expected, len) {
            return Some((blocks, Source::Shipped, false));
        }
        if let Some(blocks) = read_packed(&packed_in(root, key), expected, len) {
            return Some((blocks, Source::Shipped, true));
        }
    }
    player
        .and_then(|root| read(&file_in(root, key), expected, len))
        .map(|blocks| (blocks, Source::Player, false))
}

/// **A recipe's map's blocks, found before its texture is made** (P8): what
/// [`find_made`] read, its shape and key, where it came from. The flight
/// puts it on the device by [`upload_held`] in place of the map's texels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    blocks: Vec<u8>,
    width: u32,
    height: u32,
    levels: u32,
    key: [u8; 16],
    source: Source,
    unpacked: bool,
    /// Whether it is a larger map's blocks from a lower level on
    /// ([`Held::lower`]).
    lowered: bool,
    /// The blocks' format.
    format: Blocks,
}

impl Held {
    /// Its levels on the device.
    #[must_use]
    pub fn levels(&self) -> u32 {
        self.levels
    }

    /// **The same map at half its side** (ADR 0191): its blocks from the
    /// second level on, which are a whole chain for a map half as wide and
    /// high, since each level's blocks stand alone. `None` for a map with
    /// one level, or one whose half is no multiple of four.
    #[must_use]
    fn lower(mut self) -> Option<Self> {
        let (width, height) = (level_side(self.width, 1), level_side(self.height, 1));
        if self.levels < 2 || width % 4 != 0 || height % 4 != 0 {
            return None;
        }
        let first = blocks_len(self.width, self.height, 1);
        self.blocks.drain(..first);
        self.width = width;
        self.height = height;
        self.levels -= 1;
        self.lowered = true;
        Some(self)
    }

    /// Its key, as the cache's file names it.
    #[must_use]
    pub fn key(&self) -> String {
        hex(&self.key)
    }
}

/// **A recipe's map's blocks, by what made it alone** (P8): from the shipped
/// cache, else the player's, under [`made_key`]; `None` where neither holds
/// them (the flight then makes the texture, as before), where the lever is
/// off, or where the map could not go on the device as BC7 (sides not
/// multiples of four). Reads no texel and makes nothing.
#[must_use]
pub fn find_made(width: u32, height: u32, colour: bool, keyed: bool, made: Made) -> Option<Held> {
    if !chosen() || width == 0 || height == 0 || width % 4 != 0 || height % 4 != 0 {
        return None;
    }
    let format = shipped_blocks();
    find_made_for(
        format,
        width,
        height,
        colour,
        keyed,
        made,
        shipped_root().as_deref(),
        player_root_for(format).as_deref(),
    )
}

/// **The player's cache for a format**: BC7's ([`root`]); none for ASTC,
/// which the client never encodes, so has nothing of its own to keep.
fn player_root_for(format: Blocks) -> Option<PathBuf> {
    match format {
        Blocks::Bc7 => root(),
        Blocks::Astc => None,
    }
}

#[cfg(test)]
fn find_made_in(
    width: u32,
    height: u32,
    colour: bool,
    keyed: bool,
    made: Made,
    shipped: Option<&Path>,
    player: Option<&Path>,
) -> Option<Held> {
    find_made_for(
        Blocks::Bc7,
        width,
        height,
        colour,
        keyed,
        made,
        shipped,
        player,
    )
}

/// **A format's blocks for a recipe's map** under its key: BC7's from the
/// shipped folder (plain, else packed) or the player's; ASTC's from the
/// shipped folder's packed file alone.
#[allow(clippy::too_many_arguments)]
fn find_made_for(
    format: Blocks,
    width: u32,
    height: u32,
    colour: bool,
    keyed: bool,
    made: Made,
    shipped: Option<&Path>,
    player: Option<&Path>,
) -> Option<Held> {
    let key = made_key_for(format, width, height, colour, keyed, &made);
    let levels = full_levels(width, height);
    let len = blocks_len(width, height, levels);
    let expected = header(&key, width, height, levels, len);
    let (blocks, source, unpacked) = match format {
        Blocks::Bc7 => cached(&key, &expected, len, shipped, player)?,
        Blocks::Astc => (
            read_packed_for(
                format,
                &packed_in_for(format, shipped?, &key),
                &expected,
                len,
            )?,
            Source::Shipped,
            true,
        ),
    };
    Some(Held {
        blocks,
        width,
        height,
        levels,
        key,
        source,
        unpacked,
        lowered: false,
        format,
    })
}

/// **A recipe's map's blocks from a larger map of it** (ADR 0191): the
/// blocks [`find_made`] finds for `larger`, a map `down` sizes above
/// `width` and `height` (twice their side for one, four times for two),
/// from the level that is a map of this size on. The shipped cache holds
/// the maps at one size, so the sizes below it are read from them and
/// nothing is baked. `None` where the larger map's blocks are not held
/// either.
#[must_use]
pub fn find_made_lower(
    width: u32,
    height: u32,
    colour: bool,
    keyed: bool,
    larger: Made,
    down: u32,
) -> Option<Held> {
    let mut held = find_made(width << down, height << down, colour, keyed, larger)?;
    for _ in 0..down {
        held = held.lower()?;
    }
    Some(held)
}

/// Whether [`find_made_lower`] would find the larger map's blocks, from
/// its file's header alone.
#[must_use]
pub fn holds_made_lower(
    width: u32,
    height: u32,
    colour: bool,
    keyed: bool,
    larger: Made,
    down: u32,
) -> bool {
    width % 8 == 0
        && height % 8 == 0
        && holds_made(width << down, height << down, colour, keyed, larger)
}

/// **Whether a cache holds a recipe's map's blocks** (P8), from its file's
/// header alone (a packed file's stream is checked only when it is read):
/// what a mission's first line counts before anything is read.
#[must_use]
pub fn holds_made(width: u32, height: u32, colour: bool, keyed: bool, made: Made) -> bool {
    if !chosen() || width == 0 || height == 0 || width % 4 != 0 || height % 4 != 0 {
        return false;
    }
    let format = shipped_blocks();
    let key = made_key_for(format, width, height, colour, keyed, &made);
    let levels = full_levels(width, height);
    let len = blocks_len(width, height, levels);
    let expected = header(&key, width, height, levels, len);
    if format == Blocks::Astc {
        let path = shipped_root().map(|root| packed_in_for(format, &root, &key));
        return path.is_some_and(|path| {
            std::fs::File::open(&path).is_ok_and(|mut file| {
                let header = packed_header_for(format, &expected);
                let mut start = vec![0u8; header.len()];
                std::io::Read::read_exact(&mut file, &mut start).is_ok() && start == header
            })
        });
    }
    let starts = |path: PathBuf, header: &[u8], whole: Option<u64>| {
        std::fs::metadata(&path).is_ok_and(|m| whole.is_none_or(|w| m.len() == w))
            && std::fs::File::open(&path).is_ok_and(|mut file| {
                let mut start = vec![0u8; header.len()];
                std::io::Read::read_exact(&mut file, &mut start).is_ok() && start == header
            })
    };
    let whole = Some((expected.len() + len) as u64);
    shipped_root().is_some_and(|root| {
        starts(file_in(&root, &key), &expected, whole)
            || starts(packed_in(&root, &key), &packed_header(&expected), None)
    }) || root().is_some_and(|root| starts(file_in(&root, &key), &expected, whole))
}

/// **`map`'s blocks**: read from `shipped` (plain, else packed), else from
/// `player`, else encoded on `threads` (its levels made first where only its
/// first was handed in) and kept in `player`. `shipped` is only read.
fn find_or_encode(
    map: &MapIn<'_>,
    shipped: Option<&Path>,
    player: Option<&Path>,
    threads: usize,
) -> Found {
    let levels = map.levels();
    let key = key(map, threads);
    let len = blocks_len(map.width, map.height, levels);
    let expected = header(&key, map.width, map.height, levels, len);
    if let Some((blocks, source, unpacked)) = cached(&key, &expected, len, shipped, player) {
        return Found {
            blocks,
            levels,
            key,
            source,
            encoded_in: None,
            unkept: None,
            unpacked,
        };
    }
    let started = Instant::now();
    let made;
    let chain: &[u8] = match map.texels {
        Texels::Level(bytes) => {
            made =
                super::image_look::mip_chain(map.width, map.height, bytes, map.colour, map.keyed);
            debug_assert_eq!(made.0, levels);
            &made.1
        }
        Texels::Chain { bytes, .. } => bytes,
    };
    let blocks = encode_chain(map.width, map.height, levels, chain, map.alpha(), threads);
    let encoded_in = Some(started.elapsed());
    let unkept = player.and_then(|root| write(&file_in(root, &key), &expected, &blocks).err());
    Found {
        blocks,
        levels,
        key,
        source: Source::Encoded,
        encoded_in,
        unkept,
        unpacked: false,
    }
}

/// The mission's counts so far: maps compressed, of them read from the
/// shipped cache and from the player's, the uncompressed and compressed
/// bytes, and the encoding time.
static COMPRESSED: AtomicU64 = AtomicU64::new(0);
static FROM_SHIPPED: AtomicU64 = AtomicU64::new(0);
static FROM_PLAYER: AtomicU64 = AtomicU64::new(0);
static SOURCE_BYTES: AtomicU64 = AtomicU64::new(0);
static BLOCK_BYTES: AtomicU64 = AtomicU64::new(0);
static ENCODE_MICROS: AtomicU64 = AtomicU64::new(0);
/// Of the shipped: unpacked from a packed file, and the bytes unpacked.
static UNPACKED: AtomicU64 = AtomicU64::new(0);
static UNPACKED_BYTES: AtomicU64 = AtomicU64::new(0);
/// Of the encoded: traced maps the player's first-run build had not made.
static TRACED_ENCODED: AtomicU64 = AtomicU64::new(0);
/// Of the read: found by their recipe before the texture was made (P8).
static BY_RECIPE: AtomicU64 = AtomicU64::new(0);
/// Of those: read from a lower level of a larger map of theirs (ADR
/// 0191).
static LOWERED: AtomicU64 = AtomicU64::new(0);
/// Of the encoded: kept in the player's cache, and the bytes written (P8).
static KEPT: AtomicU64 = AtomicU64::new(0);
static KEPT_BYTES: AtomicU64 = AtomicU64::new(0);

/// **What was compressed since the last report**, for the flight's one
/// line: how many maps came from the shipped cache (and of them how many
/// were unpacked, and the bytes), the player's and the encoder (and of
/// those how many were traced maps not yet built); `None` when nothing was.
#[must_use]
pub fn report() -> Option<String> {
    let compressed = COMPRESSED.swap(0, Ordering::Relaxed);
    let shipped = FROM_SHIPPED.swap(0, Ordering::Relaxed);
    let player = FROM_PLAYER.swap(0, Ordering::Relaxed);
    let source = SOURCE_BYTES.swap(0, Ordering::Relaxed);
    let blocks = BLOCK_BYTES.swap(0, Ordering::Relaxed);
    let micros = ENCODE_MICROS.swap(0, Ordering::Relaxed);
    let unpacked = UNPACKED.swap(0, Ordering::Relaxed);
    let unpacked_bytes = UNPACKED_BYTES.swap(0, Ordering::Relaxed);
    let traced = TRACED_ENCODED.swap(0, Ordering::Relaxed);
    let by_recipe = BY_RECIPE.swap(0, Ordering::Relaxed);
    let lowered = LOWERED.swap(0, Ordering::Relaxed);
    let kept = KEPT.swap(0, Ordering::Relaxed);
    let kept_bytes = KEPT_BYTES.swap(0, Ordering::Relaxed);
    (compressed > 0).then(|| {
        format!(
            "{compressed} maps as {} ({LEVER}=off for none), {} MiB in place of {}; {shipped} from the shipped cache ({}{}), {player} from the player's cache, {} encoded in {:.1} s{}; {by_recipe} found by their recipe before any texture was made{}; {kept} kept in the player's cache ({kept_bytes} bytes)",
            shipped_blocks().name(),
            blocks >> 20,
            source >> 20,
            shipped_root().map_or_else(|| "none".to_owned(), |r| r.display().to_string()),
            if unpacked > 0 {
                format!("; {unpacked} unpacked, {unpacked_bytes} bytes")
            } else {
                String::new()
            },
            compressed - shipped - player,
            micros as f64 / 1e6,
            if traced > 0 {
                format!(
                    ", {traced} of them traced maps not yet built from the player's game files (the shell builds them at its start, or mercs-client --prepare-textures)"
                )
            } else {
                String::new()
            },
            if lowered > 0 {
                format!(
                    ", {lowered} of them from a lower level of a larger map of theirs"
                )
            } else {
                String::new()
            }
        )
    })
}

/// **The traced maps' keys the shipped folder lists** (P7), read once a
/// folder: what a flight's encodes are told apart by.
fn traced_keys(shipped: Option<&Path>) -> std::sync::Arc<std::collections::HashSet<String>> {
    type Held = Option<(PathBuf, std::sync::Arc<std::collections::HashSet<String>>)>;
    static HELD: std::sync::Mutex<Held> = std::sync::Mutex::new(None);
    let Some(shipped) = shipped else {
        return std::sync::Arc::default();
    };
    let Ok(mut held) = HELD.lock() else {
        return std::sync::Arc::default();
    };
    if let Some((root, keys)) = held.as_ref()
        && root == shipped
    {
        return keys.clone();
    }
    let keys: std::collections::HashSet<String> = std::fs::read(shipped.join(TRACED_LIST))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|list| {
            list["maps"].as_array().map(|maps| {
                maps.iter()
                    .filter_map(|m| m["key"].as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default();
    let keys = std::sync::Arc::new(keys);
    *held = Some((shipped.to_path_buf(), keys.clone()));
    keys
}

/// **A map on the device as BC7**, and its bytes there; `None` where the
/// lever is off or the map cannot be (see the module), and the caller
/// uploads it uncompressed. Its levels are made only where its blocks are
/// in neither cache.
#[must_use]
pub fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    map: &MapIn<'_>,
    format: wgpu::TextureFormat,
) -> Option<(wgpu::Texture, u64)> {
    if !chosen() || !map.compressible() {
        return None;
    }
    match device_blocks(device.features())? {
        Blocks::Bc7 => {}
        Blocks::Astc => return upload_shipped_astc(device, queue, map, format),
    }
    let compressed = bc_format(format)?;
    let player = root();
    let shipped = shipped_root();
    let found = find_or_encode(map, shipped.as_deref(), player.as_deref(), threads());
    // **A traced map missing at a flight is encoded, and the log says so**
    // (P7): the shipped folder leaves it to the player's first-run build.
    if found.source == Source::Encoded && traced_keys(shipped.as_deref()).contains(&hex(&found.key))
    {
        TRACED_ENCODED.fetch_add(1, Ordering::Relaxed);
        println!(
            "textures: BC7 key {}: a traced map the release leaves to the player, not yet built from his game files; encoded now and kept in his cache",
            hex(&found.key)
        );
    }
    if let Some(took) = found.encoded_in {
        ENCODE_MICROS.fetch_add(took.as_micros() as u64, Ordering::Relaxed);
    }
    if let Some(error) = &found.unkept {
        println!("textures: a BC7 map could not be kept ({error})");
    } else if found.source == Source::Encoded && player.is_some() {
        KEPT.fetch_add(1, Ordering::Relaxed);
        let header_bytes = header(&found.key, 0, 0, 0, 0).len();
        KEPT_BYTES.fetch_add(
            (header_bytes + found.blocks.len()) as u64,
            Ordering::Relaxed,
        );
    }
    let said = match (found.source, found.encoded_in) {
        (Source::Encoded, took) => {
            format!("encoded in {:.2} s", took.unwrap_or_default().as_secs_f64())
        }
        (source, _) => from_words(source, found.unpacked).to_owned(),
    };
    let texture = on_device(
        device,
        queue,
        Placed {
            width: map.width,
            height: map.height,
            levels: found.levels,
            format: compressed,
            alpha: map.alpha(),
            key: &found.key,
            source: found.source,
            unpacked: found.unpacked,
            blocks: &found.blocks,
        },
        &said,
    );
    Some((texture, found.blocks.len() as u64))
}

/// **A map on an ASTC device** (phase D): a recipe's map whose texture was
/// made (some map of its material was not held) is still read from the
/// shipped ASTC folder by its recipe where it is there; any other, or one the
/// folder misses, goes up uncompressed (`None`), since the client encodes no
/// ASTC.
fn upload_shipped_astc(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    map: &MapIn<'_>,
    format: wgpu::TextureFormat,
) -> Option<(wgpu::Texture, u64)> {
    let compressed = astc_format(format)?;
    let held = find_made_for(
        Blocks::Astc,
        map.width,
        map.height,
        map.colour,
        map.keyed,
        map.made?,
        shipped_root_for(Blocks::Astc).as_deref(),
        None,
    )?;
    let texture = on_device(
        device,
        queue,
        Placed {
            width: held.width,
            height: held.height,
            levels: held.levels,
            format: compressed,
            alpha: false,
            key: &held.key,
            source: held.source,
            unpacked: held.unpacked,
            blocks: &held.blocks,
        },
        "unpacked from the shipped cache by its recipe, its texture made",
    );
    Some((texture, held.blocks.len() as u64))
}

/// Where cached blocks came from, as the trace says it.
fn from_words(source: Source, unpacked: bool) -> &'static str {
    match (source, unpacked) {
        (Source::Shipped, true) => "unpacked from the shipped cache",
        (Source::Shipped, false) => "read from the shipped cache",
        (Source::Player, _) => "read from the player's cache",
        (Source::Encoded, _) => "encoded",
    }
}

/// One map's blocks as they go on the device, and what the counts need.
struct Placed<'a> {
    width: u32,
    height: u32,
    levels: u32,
    format: wgpu::TextureFormat,
    alpha: bool,
    key: &'a [u8; 16],
    source: Source,
    unpacked: bool,
    blocks: &'a [u8],
}

/// **Blocks on the device**, counted for the flight's line and traced.
fn on_device(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    placed: Placed<'_>,
    said: &str,
) -> wgpu::Texture {
    match placed.source {
        Source::Shipped => FROM_SHIPPED.fetch_add(1, Ordering::Relaxed),
        Source::Player => FROM_PLAYER.fetch_add(1, Ordering::Relaxed),
        Source::Encoded => 0,
    };
    if placed.unpacked {
        UNPACKED.fetch_add(1, Ordering::Relaxed);
        UNPACKED_BYTES.fetch_add(placed.blocks.len() as u64, Ordering::Relaxed);
    }
    if std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1") {
        println!(
            "textures: {} {}x{}, {} levels, {:?}{}, key {}: {said}",
            if matches!(placed.format, wgpu::TextureFormat::Astc { .. }) {
                "ASTC"
            } else {
                "BC7"
            },
            placed.width,
            placed.height,
            placed.levels,
            placed.format,
            if placed.alpha { ", alpha" } else { "" },
            hex(placed.key),
        );
    }
    COMPRESSED.fetch_add(1, Ordering::Relaxed);
    SOURCE_BYTES.fetch_add(
        chain_len(placed.width, placed.height, placed.levels) as u64,
        Ordering::Relaxed,
    );
    BLOCK_BYTES.fetch_add(placed.blocks.len() as u64, Ordering::Relaxed);
    super::image_look::upload(
        device,
        queue,
        placed.width,
        placed.height,
        placed.levels,
        placed.format,
        placed.blocks,
    )
}

/// **A recipe's map on the device from the blocks [`find_made`] found**
/// (P8), and its bytes there; `None` where the lever is off, the format has
/// no BC7 twin or the device takes no BC (the caller then has no texels to
/// fall back on, so it asks only where [`device_takes`] said yes).
#[must_use]
pub fn upload_held(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    held: &Held,
    format: wgpu::TextureFormat,
) -> Option<(wgpu::Texture, u64)> {
    if !chosen() || !device.features().contains(held.format.feature()) {
        return None;
    }
    let compressed = held.format.twin(format)?;
    BY_RECIPE.fetch_add(1, Ordering::Relaxed);
    if held.lowered {
        LOWERED.fetch_add(1, Ordering::Relaxed);
    }
    let said = format!(
        "{} by its recipe{}",
        from_words(held.source, held.unpacked),
        if held.lowered {
            ", from a lower level of a larger map of it"
        } else {
            ""
        }
    );
    let texture = on_device(
        device,
        queue,
        Placed {
            width: held.width,
            height: held.height,
            levels: held.levels,
            format: compressed,
            // The blocks say it; the encoder chose its variant from it.
            alpha: false,
            key: &held.key,
            source: held.source,
            unpacked: held.unpacked,
            blocks: &held.blocks,
        },
        &said,
    );
    Some((texture, held.blocks.len() as u64))
}

/// **Whether `device` takes BC7, or ASTC with no BC** (and the lever asks
/// for it): where it does, a flight may put a recipe's map on it from its
/// blocks alone, found in the folder of the format it takes.
#[must_use]
pub fn device_takes(device: &wgpu::Device) -> bool {
    chosen() && device_blocks(device.features()).is_some()
}

/// **One map baked into a shipped cache** (`--probe bc7-bake`): its key,
/// its file's bytes, the bytes its blocks take plain, and whether it was
/// encoded now (`false`: the folder held it already).
#[derive(Debug, Clone)]
pub struct Baked {
    pub key: String,
    pub file_bytes: u64,
    pub plain_bytes: u64,
    pub encoded: bool,
}

/// The bytes of a map's plain file: its header and its blocks.
fn plain_bytes(map: &MapIn<'_>) -> u64 {
    let levels = map.levels();
    (header(&[0; 16], map.width, map.height, levels, 0).len()
        + blocks_len(map.width, map.height, levels)) as u64
}

/// **Bake `map` into `dir`** with the client's own key and encoder, on
/// `threads`: what a flight would read from the shipped cache, **packed**
/// (`<key>.bc7z`, P7: a lossless deflate of the blocks, unpacked at load to
/// the very bytes). A plain or packed file the folder holds already is
/// kept. `None` for a map the client would not compress (sides not
/// multiples of four).
///
/// # Errors
/// The file could not be written.
pub fn bake(dir: &Path, map: &MapIn<'_>, threads: usize) -> Option<Result<Baked, String>> {
    if !map.compressible() {
        return None;
    }
    let found = find_or_encode(map, Some(dir), None, threads);
    let file_bytes = if found.source == Source::Encoded {
        let levels = found.levels;
        let expected = header(
            &found.key,
            map.width,
            map.height,
            levels,
            found.blocks.len(),
        );
        let path = packed_in(dir, &found.key);
        match write_packed(&path, &expected, &found.blocks) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Some(Err(format!("{} not written: {error}", path.display())));
            }
        }
    } else {
        [file_in(dir, &found.key), packed_in(dir, &found.key)]
            .iter()
            .find_map(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len())
    };
    Some(Ok(Baked {
        key: hex(&found.key),
        file_bytes,
        plain_bytes: plain_bytes(map),
        encoded: found.source == Source::Encoded,
    }))
}

/// **Arm's ASTC encoder, as the bake runs it** (phase D, the owner's word of
/// 2026-11-29: a pinned release binary outside the repository, under
/// `D:\Programs\astcenc`; nothing in either `Cargo.lock`, and the client
/// links none). Its path, its version line and its SHA-256, which each
/// scene's manifest records.
#[derive(Debug, Clone)]
pub struct Astcenc {
    pub exe: PathBuf,
    pub version: String,
    pub sha256: String,
}

impl Astcenc {
    /// **The encoder at `exe`**: hashed, and asked its version.
    ///
    /// # Errors
    /// It cannot be read or run.
    pub fn at(exe: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
        let sha256 = mercs_texgen::key::sha256(&[&bytes])
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let out = std::process::Command::new(exe)
            .arg("-version")
            .output()
            .map_err(|e| format!("{} -version: {e}", exe.display()))?;
        let version = String::from_utf8_lossy(&out.stdout)
            .lines()
            .find(|l| l.contains("astcenc"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        if version.is_empty() {
            return Err(format!("{} -version names no astcenc", exe.display()));
        }
        Ok(Self {
            exe: exe.to_path_buf(),
            version,
            sha256,
        })
    }
}

/// **How a bake encodes**: the client's own BC7 encoder, or `astcenc`.
#[derive(Debug, Clone, Copy)]
pub enum Baker<'a> {
    Bc7,
    Astc(&'a Astcenc),
}

impl Baker<'_> {
    /// Its blocks' format.
    #[must_use]
    pub const fn blocks(&self) -> Blocks {
        match self {
            Baker::Bc7 => Blocks::Bc7,
            Baker::Astc(_) => Blocks::Astc,
        }
    }
}

/// **Bake `map` into `dir`** as `baker` encodes: [`bake`] for BC7,
/// [`bake_astc`] for ASTC.
#[must_use]
pub fn bake_with(
    baker: Baker<'_>,
    dir: &Path,
    map: &MapIn<'_>,
    threads: usize,
) -> Option<Result<Baked, String>> {
    match baker {
        Baker::Bc7 => bake(dir, map, threads),
        Baker::Astc(encoder) => bake_astc(dir, map, threads, encoder),
    }
}

/// **A traced map's key in `baker`'s format**, and its plain bytes
/// ([`key_of`]); an ASTC key is a recipe's alone, so `None` for a map no
/// recipe made.
#[must_use]
pub fn key_of_with(baker: Baker<'_>, map: &MapIn<'_>, threads: usize) -> Option<(String, u64)> {
    match baker {
        Baker::Bc7 => key_of(map, threads),
        Baker::Astc(_) => {
            let made = map.made?;
            map.compressible().then(|| {
                let key = made_key_for(
                    Blocks::Astc,
                    map.width,
                    map.height,
                    map.colour,
                    map.keyed,
                    &made,
                );
                (hex(&key), plain_bytes(map))
            })
        }
    }
}

/// **Bake `map` into `dir` as ASTC 4x4** (phase D): its levels made as the
/// device's are ([`super::image_look::mip_chain`], the BC7 bake's), each
/// encoded by `astcenc` on its own (`-cs -thorough` a colour map, `-cl
/// -medium` a data map, [`ASTC_SETTINGS`]), joined level after level under
/// the header and packed as `<key>.astcz`. Keyed by the map's recipe under
/// ASTC's domain, so a flight finds it by recipe as it finds BC7's. A file
/// the folder holds already is kept. `None` for a map the client would not
/// compress, or one no recipe made (an ASTC key is a recipe's).
///
/// # Errors
/// The encoder failed, or the file could not be written.
pub fn bake_astc(
    dir: &Path,
    map: &MapIn<'_>,
    threads: usize,
    encoder: &Astcenc,
) -> Option<Result<Baked, String>> {
    if !map.compressible() {
        return None;
    }
    let made = map.made?;
    let format = Blocks::Astc;
    let levels = map.levels();
    let key = made_key_for(format, map.width, map.height, map.colour, map.keyed, &made);
    let len = blocks_len(map.width, map.height, levels);
    let expected = header(&key, map.width, map.height, levels, len);
    let path = packed_in_for(format, dir, &key);
    let baked = |file_bytes, encoded| Baked {
        key: hex(&key),
        file_bytes,
        plain_bytes: plain_bytes(map),
        encoded,
    };
    if read_packed_for(format, &path, &expected, len).is_some() {
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        return Some(Ok(baked(bytes, false)));
    }
    let made_chain;
    let chain: &[u8] = match map.texels {
        Texels::Level(bytes) => {
            made_chain =
                super::image_look::mip_chain(map.width, map.height, bytes, map.colour, map.keyed);
            &made_chain.1
        }
        Texels::Chain { bytes, .. } => bytes,
    };
    let work = dir.join(format!(".astcenc-{}", std::process::id()));
    let blocks = astc_chain(
        &work, map.width, map.height, levels, chain, map.colour, threads, encoder,
    );
    let blocks = blocks.and_then(|blocks| {
        if let Some(check) = std::env::var_os(ASTC_CHECK_LEVER).filter(|v| !v.is_empty()) {
            check_astc(
                Path::new(&check),
                &work,
                &hex(&key),
                map,
                chain,
                &blocks,
                threads,
                encoder,
            )?;
        }
        Ok(blocks)
    });
    let _ = std::fs::remove_dir_all(&work);
    let blocks = match blocks {
        Ok(blocks) if blocks.len() == len => blocks,
        Ok(blocks) => {
            return Some(Err(format!(
                "astcenc gave {} bytes of blocks for {}x{} with {levels} levels, not {len}",
                blocks.len(),
                map.width,
                map.height
            )));
        }
        Err(error) => return Some(Err(error)),
    };
    Some(
        write_packed_for(format, &path, &expected, &blocks)
            .map(|bytes| baked(bytes, true))
            .map_err(|error| format!("{} not written: {error}", path.display())),
    )
}

/// `MERCS_ASTC_BAKE_CHECK=<folder>`: an instrument of the ASTC bake. Each
/// map's first level is written there three ways, `<key>-source.png`,
/// `<key>-bc7.png` (the client's BC7 encoder and its decoder) and
/// `<key>-astc.png` (`astcenc`'s own decode), and a line gives the PSNR of
/// each against the source, over RGB. The blocks baked are unchanged.
pub const ASTC_CHECK_LEVER: &str = "MERCS_ASTC_BAKE_CHECK";

/// The PSNR of `decoded` against `source` over RGB, in dB.
fn psnr_rgb(source: &[u8], decoded: &[u8]) -> f64 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for (a, b) in source.chunks_exact(4).zip(decoded.chunks_exact(4)) {
        for c in 0..3 {
            sum += (f64::from(a[c]) - f64::from(b[c])).powi(2);
        }
        count += 3;
    }
    10.0 * (255.0f64 * 255.0 / (sum / count.max(1) as f64).max(1e-9)).log10()
}

/// [`ASTC_CHECK_LEVER`]'s work for one map.
#[allow(clippy::too_many_arguments)]
fn check_astc(
    check: &Path,
    work: &Path,
    key: &str,
    map: &MapIn<'_>,
    chain: &[u8],
    blocks: &[u8],
    threads: usize,
    encoder: &Astcenc,
) -> Result<(), String> {
    let (w, h) = (map.width, map.height);
    let source = &chain[..w as usize * h as usize * 4];
    let bc7 = encode_level(source, w, h, map.alpha(), threads);
    let mut bc7_texels = vec![0u8; source.len()];
    block_compression::decode::decompress_blocks_as_rgba8(
        CompressionVariant::BC7(settings(map.alpha())),
        w,
        h,
        &bc7,
        &mut bc7_texels,
    );
    let mut file = ASTCENC_MAGIC.to_vec();
    file.extend_from_slice(&[4, 4, 1]);
    for side in [w, h, 1] {
        file.extend_from_slice(&side.to_le_bytes()[..3]);
    }
    file.extend_from_slice(&blocks[..blocks_len(w, h, 1)]);
    let (packed, decoded) = (work.join("check.astc"), work.join("check.png"));
    std::fs::write(&packed, &file).map_err(|e| format!("{}: {e}", packed.display()))?;
    let ran = std::process::Command::new(&encoder.exe)
        .arg(if map.colour { "-ds" } else { "-dl" })
        .arg(&packed)
        .arg(&decoded)
        .arg("-silent")
        .output()
        .map_err(|e| format!("{}: {e}", encoder.exe.display()))?;
    if !ran.status.success() {
        return Err(format!("astcenc's decode: {}", ran.status));
    }
    let astc = image::open(&decoded)
        .map_err(|e| format!("{}: {e}", decoded.display()))?
        .to_rgba8()
        .into_raw();
    std::fs::create_dir_all(check).map_err(|e| format!("{}: {e}", check.display()))?;
    for (name, texels) in [("source", source), ("bc7", &bc7_texels), ("astc", &astc)] {
        let path = check.join(format!("{key}-{name}.png"));
        image::save_buffer(&path, texels, w, h, image::ColorType::Rgba8)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!(
        "astc check: key {key}, {w}x{h}, {}: BC7 {:.2} dB, ASTC {:.2} dB against the source (RGB)",
        if map.colour { "colour" } else { "data" },
        psnr_rgb(source, &bc7_texels),
        psnr_rgb(source, &astc)
    );
    Ok(())
}

/// **A chain's levels as ASTC 4x4 blocks** by `astcenc`, level after level,
/// each level written to `work` as a top-down 32-bit Targa and encoded on
/// its own.
#[allow(clippy::too_many_arguments)]
fn astc_chain(
    work: &Path,
    width: u32,
    height: u32,
    levels: u32,
    chain: &[u8],
    colour: bool,
    threads: usize,
    encoder: &Astcenc,
) -> Result<Vec<u8>, String> {
    std::fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let (profile, preset) = ASTC_SETTINGS[usize::from(!colour)];
    let mut blocks = Vec::with_capacity(blocks_len(width, height, levels));
    let mut at = 0;
    for level in 0..levels {
        let (w, h) = (level_side(width, level), level_side(height, level));
        let size = w as usize * h as usize * 4;
        let texels = chain
            .get(at..at + size)
            .ok_or_else(|| format!("the chain ends before level {level}"))?;
        at += size;
        let input = work.join(format!("level-{level}.tga"));
        let output = work.join(format!("level-{level}.astc"));
        std::fs::write(&input, targa(w, h, texels))
            .map_err(|e| format!("{}: {e}", input.display()))?;
        let ran = std::process::Command::new(&encoder.exe)
            .arg(profile)
            .arg(&input)
            .arg(&output)
            .args(["4x4", preset, "-j", &threads.max(1).to_string(), "-silent"])
            .output()
            .map_err(|e| format!("{}: {e}", encoder.exe.display()))?;
        if !ran.status.success() {
            return Err(format!(
                "astcenc {profile} {preset} on level {level} ({w}x{h}): {} {}",
                ran.status,
                String::from_utf8_lossy(&ran.stderr).trim()
            ));
        }
        let file = std::fs::read(&output).map_err(|e| format!("{}: {e}", output.display()))?;
        blocks.extend_from_slice(astcenc_blocks(&file, w, h)?);
    }
    Ok(blocks)
}

/// **An `.astc` file's blocks**, when its header says 4x4x1 blocks over a
/// `width` x `height` image and its blocks are whole.
fn astcenc_blocks(file: &[u8], width: u32, height: u32) -> Result<&[u8], String> {
    let side = |at: usize| {
        u32::from(file[at]) | (u32::from(file[at + 1]) << 8) | (u32::from(file[at + 2]) << 16)
    };
    if file.len() < ASTCENC_HEADER || file[..4] != ASTCENC_MAGIC {
        return Err("astcenc's output is not an .astc file".to_owned());
    }
    if file[4..7] != [4, 4, 1] {
        return Err(format!("astcenc's blocks are {:?}, not 4x4x1", &file[4..7]));
    }
    if (side(7), side(10), side(13)) != (width, height, 1) {
        return Err(format!(
            "astcenc's image is {}x{}x{}, not {width}x{height}",
            side(7),
            side(10),
            side(13)
        ));
    }
    let blocks = &file[ASTCENC_HEADER..];
    let len = width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16;
    if blocks.len() != len {
        return Err(format!(
            "astcenc gave {} bytes of blocks for {width}x{height}, not {len}",
            blocks.len()
        ));
    }
    Ok(blocks)
}

/// **RGBA texels as an uncompressed 32-bit Targa**, its first row the top
/// (the descriptor's bit 5) and its alpha 8 bits, the texels as BGRA.
fn targa(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(18 + rgba.len());
    bytes.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    for side in [width, height] {
        bytes.extend_from_slice(&(side as u16).to_le_bytes());
    }
    bytes.extend_from_slice(&[32, 0x28]);
    for texel in rgba.chunks_exact(4) {
        bytes.extend_from_slice(&[texel[2], texel[1], texel[0], texel[3]]);
    }
    bytes
}

/// **A traced map's key, and the bytes its plain file takes**, without
/// encoding it (P7): the bake lists the traced maps for the player's
/// first-run build and leaves their blocks out. `None` for a map the client
/// would not compress.
#[must_use]
pub fn key_of(map: &MapIn<'_>, threads: usize) -> Option<(String, u64)> {
    map.compressible()
        .then(|| (hex(&key(map, threads)), plain_bytes(map)))
}

/// **Whether the player's cache holds the blocks for `key`** (a map of
/// `width` x `height` with every level): a plain file whose header and
/// length are right, or a note that his archive keyed the map otherwise
/// and the file under that key. Reads only the files' headers.
#[must_use]
pub fn player_holds(key: &str, width: u32, height: u32) -> bool {
    let Some(player) = root() else {
        return false;
    };
    let holds = |key: &[u8; 16]| {
        let levels = full_levels(width, height);
        let len = blocks_len(width, height, levels);
        let expected = header(key, width, height, levels, len);
        let path = file_in(&player, key);
        std::fs::metadata(&path).is_ok_and(|m| m.len() == (expected.len() + len) as u64)
            && std::fs::File::open(&path).is_ok_and(|mut file| {
                let mut start = vec![0u8; expected.len()];
                std::io::Read::read_exact(&mut file, &mut start).is_ok() && start == expected
            })
    };
    let Some(wanted) = unhex(key) else {
        return false;
    };
    if holds(&wanted) {
        return true;
    }
    std::fs::read_to_string(player.join(format!("{key}{REKEYED_SUFFIX}")))
        .ok()
        .and_then(|own| unhex(&own))
        .is_some_and(|own| holds(&own))
}

/// **A map's blocks made ready in the player's cache** (P7's first-run
/// build): found in the shipped folder or the player's, or encoded and kept
/// in the player's, exactly as a flight would. Its key, or why it could not
/// be kept; `None` for a map the client would not compress.
#[must_use]
pub fn prepare(map: &MapIn<'_>, threads: usize) -> Option<Result<String, String>> {
    if !map.compressible() {
        return None;
    }
    let Some(player) = root() else {
        return Some(Err("no player's cache directory".to_owned()));
    };
    let found = find_or_encode(map, shipped_root().as_deref(), Some(&player), threads);
    Some(match found.unkept {
        Some(error) => Err(format!(
            "{} not written: {error}",
            file_in(&player, &found.key).display()
        )),
        None => Ok(hex(&found.key)),
    })
}

/// **A traced map the player's archive keys otherwise** than the bake's
/// (his image differs): noted beside his cache, so the first-run build
/// counts it as built.
pub fn note_rekeyed(bake_key: &str, own_key: &str) {
    if let Some(player) = root() {
        let _ = std::fs::write(player.join(format!("{bake_key}{REKEYED_SUFFIX}")), own_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_compression::decode::decompress_blocks_as_rgba8;

    fn gradient(width: u32, height: u32) -> Vec<u8> {
        (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| {
                    [
                        (x * 255 / width.max(1)) as u8,
                        (y * 255 / height.max(1)) as u8,
                        96,
                        255,
                    ]
                })
            })
            .collect()
    }

    /// A map with something in every channel: an integer hash's noise
    /// over a gradient, its alpha keyed in a disc where `keyed`.
    fn busy(side: u32, keyed: bool) -> Vec<u8> {
        let mut texels = gradient(side, side);
        for (i, texel) in texels.chunks_exact_mut(4).enumerate() {
            let mut h = (i as u32).wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
            h ^= h >> 15;
            h = h.wrapping_mul(0x2c1b_3c6d);
            h ^= h >> 12;
            texel[2] = (h & 0xff) as u8;
            texel[0] = texel[0].wrapping_add((h >> 8) as u8 & 31);
            if keyed {
                let (x, y) = ((i as u32 % side) as i64, (i as u32 / side) as i64);
                let c = i64::from(side / 2);
                texel[3] = if (x - c).pow(2) + (y - c).pow(2) < c * c {
                    255
                } else {
                    0
                };
            }
        }
        texels
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-bc7-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir).map_or(0, Iterator::count)
    }

    #[test]
    fn the_formats_have_their_twins_and_nothing_else_does() {
        assert_eq!(
            bc_format(wgpu::TextureFormat::Rgba8Unorm),
            Some(wgpu::TextureFormat::Bc7RgbaUnorm)
        );
        assert_eq!(
            bc_format(wgpu::TextureFormat::Rgba8UnormSrgb),
            Some(wgpu::TextureFormat::Bc7RgbaUnormSrgb)
        );
        assert_eq!(bc_format(wgpu::TextureFormat::R8Unorm), None);
    }

    #[test]
    fn strips_encode_as_the_whole_level_does() {
        let (w, h) = (64, 48);
        let texels = gradient(w, h);
        let variant = CompressionVariant::BC7(settings(false));
        let mut whole = vec![0u8; variant.blocks_byte_size(w, h)];
        compress_rgba8(variant, &texels, &mut whole, w, h, w * 4);
        for threads in [1, 4, threads()] {
            assert_eq!(
                encode_level(&texels, w, h, false, threads),
                whole,
                "{threads}"
            );
        }
    }

    /// **P6, step 1: the blocks are the machine's to share.** Committed
    /// recipes' maps (a ground's three, a facade's albedo, which carries its
    /// windows, and a keyed one), their levels made as a flight makes them,
    /// encoded on 1, 4 and every thread, twice: the same bytes and the same
    /// key every time. And a control: a map one texel apart differs.
    #[test]
    fn the_blocks_are_the_same_on_any_thread_count_and_any_run() {
        let recipes = mercs_texgen::recipes::committed().expect("the committed recipes");
        let mut maps: Vec<(String, Vec<u8>, bool, bool)> = Vec::new();
        for name in ["SIG1GROU", "RUBBLE", "WINDOW1"] {
            let Some(recipe) = recipes.iter().find(|r| r.name() == name) else {
                continue;
            };
            let Ok(made) = mercs_texgen::generate_on(recipe, 128, None, 2) else {
                continue;
            };
            maps.push((format!("{name} albedo"), made.albedo, true, false));
            maps.push((format!("{name} normal"), made.normal, false, false));
            maps.push((format!("{name} orm"), made.orm, false, false));
        }
        assert!(
            maps.len() >= 6,
            "the committed recipes made {} maps",
            maps.len()
        );
        maps.push(("keyed".to_owned(), busy(128, true), true, true));
        for (name, level, colour, keyed) in &maps {
            let map = MapIn {
                width: 128,
                height: 128,
                colour: *colour,
                keyed: *keyed,
                texels: Texels::Level(level),
                made: None,
            };
            let (levels, chain) =
                super::super::image_look::mip_chain(128, 128, level, *colour, *keyed);
            let first = encode_chain(128, 128, levels, &chain, map.alpha(), 1);
            let first_key = key(&map, 1);
            for run in 0..2 {
                for threads in [1, 4, threads()] {
                    assert_eq!(
                        encode_chain(128, 128, levels, &chain, map.alpha(), threads),
                        first,
                        "{name}: run {run}, {threads} threads"
                    );
                    assert_eq!(key(&map, threads), first_key, "{name}: key on {threads}");
                }
            }
            let mut moved = level.clone();
            moved[0] ^= 0x40;
            let other = MapIn {
                texels: Texels::Level(&moved),
                ..map
            };
            assert_ne!(key(&other, 1), first_key, "{name}: the control must differ");
        }
    }

    /// **The encoder pinned**: a fixed map's blocks, at every level, hashed.
    /// A change to `block_compression`, its settings or this module's
    /// strips that moves a byte fails here and must raise
    /// [`ENCODER_VERSION`], so no shipped block is read for a different one.
    /// The same digest on another machine is the cross-machine check.
    #[test]
    fn the_encoder_is_pinned() {
        let mut digests = Vec::new();
        for keyed in [false, true] {
            let level = busy(64, keyed);
            let (levels, chain) = super::super::image_look::mip_chain(64, 64, &level, true, keyed);
            // Hand the chain in, so the pin is the encoder's alone.
            let blocks = encode_chain(64, 64, levels, &chain, keyed, 3);
            digests.push(hex_of(&mercs_texgen::key::sha256(&[&blocks])));
        }
        assert_eq!(
            digests,
            [
                "fc5ddadd061d8f54b6c05d854bbd5ad4352a612b3a67ff7c134fd41bbc1642da".to_owned(),
                "e351f42460c29cefed166e67075ec56b57b989111735ac0f803c9999267b7cc7".to_owned()
            ]
        );
    }

    /// **The levels' rule pinned**: [`super::super::image_look::mip_chain`]
    /// over a fixed map as a colour map, a keyed colour map and a data map.
    /// A change that moves a byte fails here and must raise
    /// [`CHAIN_VERSION`]: a key made from the first level stands for these
    /// levels. It reads `powf`, so another machine's C runtime could move a
    /// last bit; the shipped blocks are keyed by the first level for that
    /// reason.
    #[test]
    fn the_levels_rule_is_pinned() {
        let mut digests = Vec::new();
        for (colour, keyed) in [(true, false), (true, true), (false, false)] {
            let level = busy(32, keyed);
            let (_, chain) = super::super::image_look::mip_chain(32, 32, &level, colour, keyed);
            digests.push(hex_of(&mercs_texgen::key::sha256(&[&chain])));
        }
        assert_eq!(
            digests,
            [
                "b38ca9e11e1d3c534b0dde4461fc2de504615ca8b2fc0de58b51375b2d49e983".to_owned(),
                "552896305cb157d520b72496e592ca2ebec7cc07cee9042a2124508fa5511bce".to_owned(),
                "bc937b8f11f88ec0667963f074e5fcb7520681a47556ca91119f41c9e779ce15".to_owned()
            ]
        );
    }

    fn hex_of(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The key says what the blocks are made from: the kind of map and how
    /// its texels were handed in, besides the texels.
    #[test]
    fn the_key_names_the_maps_kind_and_its_texels() {
        let level = busy(32, false);
        let (levels, chain) = super::super::image_look::mip_chain(32, 32, &level, true, false);
        let colour = MapIn {
            width: 32,
            height: 32,
            colour: true,
            keyed: false,
            texels: Texels::Level(&level),
            made: None,
        };
        let keys = [
            key(&colour, 2),
            key(
                &MapIn {
                    colour: false,
                    ..colour
                },
                2,
            ),
            key(
                &MapIn {
                    keyed: true,
                    ..colour
                },
                2,
            ),
            key(
                &MapIn {
                    texels: Texels::Chain {
                        levels,
                        bytes: &chain,
                    },
                    ..colour
                },
                2,
            ),
        ];
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(colour.levels(), levels);
    }

    #[test]
    fn a_chain_to_one_texel_takes_a_block_a_small_level() {
        let (w, h, levels) = (16, 8, 5);
        let mut chain = Vec::new();
        for l in 0..levels {
            chain.extend(gradient(level_side(w, l), level_side(h, l)));
        }
        assert_eq!(chain.len(), chain_len(w, h, levels));
        assert_eq!(full_levels(w, h), levels);
        let blocks = encode_chain(w, h, levels, &chain, false, 2);
        // 16x8, 8x4, 4x2, 2x1, 1x1: 8, 2, 1, 1 and 1 blocks of 16 bytes.
        assert_eq!(blocks.len(), (8 + 2 + 1 + 1 + 1) * 16);
        assert_eq!(blocks.len(), blocks_len(w, h, levels));
    }

    #[test]
    fn a_level_comes_back_close_to_its_texels() {
        let (w, h) = (64, 64);
        let texels = gradient(w, h);
        let blocks = encode_level(&texels, w, h, false, 2);
        let mut back = vec![0u8; texels.len()];
        decompress_blocks_as_rgba8(
            CompressionVariant::BC7(settings(false)),
            w,
            h,
            &blocks,
            &mut back,
        );
        let worst = texels
            .iter()
            .zip(&back)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst <= 4, "a gradient within four levels, worst {worst}");
    }

    #[test]
    fn a_kept_file_reads_back_only_under_its_own_header() {
        let dir = scratch("header");
        let path = dir.join("k.bc7");
        let blocks = vec![7u8; 32];
        let ours = header(&[1; 16], 8, 4, 1, blocks.len());
        write(&path, &ours, &blocks).unwrap();
        assert_eq!(read(&path, &ours, blocks.len()), Some(blocks.clone()));
        assert_eq!(
            read(
                &path,
                &header(&[2; 16], 8, 4, 1, blocks.len()),
                blocks.len()
            ),
            None
        );
        // A first-layout file (P5's) at the same name never reads.
        let mut old = header(&[1; 16], 8, 4, 1, blocks.len());
        old[7] = 1;
        write(&path, &old, &blocks).unwrap();
        assert_eq!(read(&path, &ours, blocks.len()), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// **The shipped cache is read first and never written**; the player's
    /// is read next; only a map in neither is encoded, its levels made, and
    /// kept in the player's. A hit returns the very blocks the encoder made.
    #[test]
    fn the_shipped_cache_comes_first_and_is_never_written() {
        let (shipped, player) = (scratch("shipped"), scratch("player"));
        let level = busy(64, false);
        let map = MapIn {
            width: 64,
            height: 64,
            colour: true,
            keyed: false,
            texels: Texels::Level(&level),
            made: None,
        };
        // Nothing anywhere: encoded, kept in the player's, the shipped
        // folder untouched (it does not even exist).
        let encoded = find_or_encode(&map, Some(&shipped), Some(&player), 2);
        assert_eq!(encoded.source, Source::Encoded);
        assert!(encoded.unkept.is_none());
        assert_eq!(files(&player), 1);
        assert!(!shipped.exists(), "the shipped folder was written");
        // The player's has it now.
        let again = find_or_encode(&map, Some(&shipped), Some(&player), 2);
        assert_eq!(again.source, Source::Player);
        assert_eq!(again.blocks, encoded.blocks);
        // Baked into the shipped folder: read from there first, and the
        // player's is not touched.
        let baked = bake(&shipped, &map, 3).unwrap().unwrap();
        assert!(baked.encoded);
        assert_eq!(baked.key, hex(&encoded.key));
        assert!(!bake(&shipped, &map, 1).unwrap().unwrap().encoded);
        let _ = std::fs::remove_dir_all(&player);
        let shipped_hit = find_or_encode(&map, Some(&shipped), Some(&player), 2);
        assert_eq!(shipped_hit.source, Source::Shipped);
        assert_eq!(shipped_hit.blocks, encoded.blocks);
        assert_eq!(shipped_hit.levels, full_levels(64, 64));
        assert!(!player.exists(), "a shipped hit wrote the player's cache");
        // A map with no sides of four is not baked.
        let odd = busy(6, false);
        assert!(
            bake(
                &shipped,
                &MapIn {
                    width: 6,
                    height: 6,
                    texels: Texels::Level(&odd),
                    ..map
                },
                1
            )
            .is_none()
        );
        let _ = std::fs::remove_dir_all(shipped);
    }

    /// **P7: the shipped blocks packed, unpacked to the very bytes.** A
    /// bake writes `<key>.bc7z` alone; a flight's read of it gives the
    /// encoder's blocks byte for byte, and fewer bytes on disk than plain
    /// for a map that packs. A packed file under another key's header, one
    /// whose stream is cut short or grows past the header's length, and one
    /// of another packed layout never read; a plain file in the shipped
    /// folder still reads (P6's bakes).
    #[test]
    fn a_packed_file_unpacks_to_the_encoders_blocks_or_not_at_all() {
        let shipped = scratch("packed");
        let level = gradient(64, 64);
        let map = MapIn {
            width: 64,
            height: 64,
            colour: true,
            keyed: false,
            texels: Texels::Level(&level),
            made: None,
        };
        let plain = find_or_encode(&map, None, None, 2);
        let baked = bake(&shipped, &map, 2).unwrap().unwrap();
        assert!(baked.encoded);
        assert_eq!(baked.key, hex(&plain.key));
        let packed = packed_in(&shipped, &plain.key);
        assert!(packed.is_file() && !file_in(&shipped, &plain.key).exists());
        assert_eq!(std::fs::metadata(&packed).unwrap().len(), baked.file_bytes);
        assert!(baked.file_bytes < baked.plain_bytes, "{baked:?}");
        assert_eq!(baked.plain_bytes, plain_bytes(&map));
        assert_eq!(
            key_of(&map, 3),
            Some((baked.key.clone(), baked.plain_bytes))
        );
        let hit = find_or_encode(&map, Some(&shipped), None, 2);
        assert_eq!(hit.source, Source::Shipped);
        assert!(hit.unpacked);
        assert_eq!(hit.blocks, plain.blocks);
        let len = plain.blocks.len();
        let expected = header(&plain.key, 64, 64, plain.levels, len);
        // Another key's header, a short stream, a stream past its length,
        // another packed layout: none reads.
        assert!(read_packed(&packed, &header(&[9; 16], 64, 64, plain.levels, len), len).is_none());
        let whole = std::fs::read(&packed).unwrap();
        std::fs::write(&packed, &whole[..whole.len() - 8]).unwrap();
        assert!(read_packed(&packed, &expected, len).is_none());
        let longer = header(&plain.key, 64, 64, plain.levels, len - 16);
        write_packed(&packed, &longer, &plain.blocks).unwrap();
        assert!(read_packed(&packed, &longer, len - 16).is_none());
        let mut other = whole.clone();
        other[7] = 2;
        std::fs::write(&packed, &other).unwrap();
        assert!(read_packed(&packed, &expected, len).is_none());
        assert_eq!(
            find_or_encode(&map, Some(&shipped), None, 2).source,
            Source::Encoded
        );
        // A plain file in the shipped folder reads, unpacked or not.
        write(&file_in(&shipped, &plain.key), &expected, &plain.blocks).unwrap();
        let plain_hit = find_or_encode(&map, Some(&shipped), None, 2);
        assert_eq!(plain_hit.source, Source::Shipped);
        assert!(!plain_hit.unpacked);
        assert!(!bake(&shipped, &map, 2).unwrap().unwrap().encoded);
        let _ = std::fs::remove_dir_all(shipped);
    }

    /// **P7's first-run build**: `prepare` keeps a map in the player's
    /// cache, `player_holds` then says so from its header alone (and not
    /// for a file cut short or another key's), and a map the player's
    /// archive keys otherwise counts as held under the bake's key once
    /// noted.
    #[test]
    fn the_player_holds_what_was_prepared_and_nothing_else() {
        let mut env = crate::test_switches::Environment::hold();
        let player = scratch("prepare");
        env.set(CACHE_LEVER, &player);
        env.set(SHIPPED_LEVER, "off");
        let level = busy(64, false);
        let map = MapIn {
            width: 64,
            height: 64,
            colour: false,
            keyed: false,
            texels: Texels::Level(&level),
            made: None,
        };
        let (key, _) = key_of(&map, 2).unwrap();
        assert!(!player_holds(&key, 64, 64));
        assert_eq!(prepare(&map, 2), Some(Ok(key.clone())));
        assert!(player_holds(&key, 64, 64));
        assert!(!player_holds(&key, 32, 32), "another shape's header");
        // Already held: found, not encoded again (the file is not rewritten).
        let path = player.join(format!("{key}.bc7"));
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(prepare(&map, 2), Some(Ok(key.clone())));
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            written
        );
        // A file cut short is not held.
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, &whole[..whole.len() - 1]).unwrap();
        assert!(!player_holds(&key, 64, 64));
        std::fs::write(&path, &whole).unwrap();
        // Another key noted for the bake's.
        let bake_key = "0123456789abcdef0123456789abcdef";
        assert!(!player_holds(bake_key, 64, 64));
        note_rekeyed(bake_key, &key);
        assert!(player_holds(bake_key, 64, 64));
        assert!(!player_holds("not a key", 64, 64));
        let _ = std::fs::remove_dir_all(player);
    }

    /// **P8: a recipe's map is found by its recipe alone, and its blocks are
    /// the very blocks its texels give.** A committed recipe's maps made at
    /// 64, baked under their recipe's key: found with no texel read, byte
    /// for byte the blocks the same texels give when keyed by their bytes;
    /// the bake's, the listing's and the lookup's keys agree. Another slot,
    /// kind, size, keying or recipe (a changed seed) misses; so does a file
    /// of the second layout under the very name, and a cut one.
    #[test]
    fn a_recipes_map_is_found_by_its_recipe_alone_and_is_its_texels_blocks() {
        let (shipped, player) = (scratch("made-shipped"), scratch("made-player"));
        let recipe = mercs_texgen::recipes::committed()
            .expect("the committed recipes")
            .into_iter()
            .find(|r| r.name() == "SIG1GROU")
            .expect("SIG1GROU");
        let size = 64;
        let maps = mercs_texgen::generate_on(&recipe, size, None, 2).expect("made");
        let identity = recipe_maps(&recipe.digest(), &recipe.texture_key().0, size);
        let slots = [
            (Slot::Albedo, &maps.albedo, true),
            (Slot::Normal, &maps.normal, false),
            (Slot::Orm, &maps.orm, false),
        ];
        for (slot, texels, colour) in slots {
            let made = Made {
                recipe: identity,
                slot,
            };
            let by_texels = MapIn {
                width: size,
                height: size,
                colour,
                keyed: false,
                texels: Texels::Level(texels),
                made: None,
            };
            let by_recipe = MapIn {
                made: Some(made),
                ..by_texels
            };
            let encoded = find_or_encode(&by_texels, None, None, 2);
            assert_eq!(encoded.source, Source::Encoded);
            assert!(find_made_in(size, size, colour, false, made, Some(&shipped), None).is_none());
            let baked = bake(&shipped, &by_recipe, 3).unwrap().unwrap();
            assert!(baked.encoded);
            assert_eq!(baked.key, hex(&made_key(size, size, colour, false, &made)));
            assert_eq!(
                key_of(&by_recipe, 1).map(|(k, _)| k),
                Some(baked.key.clone())
            );
            assert_ne!(baked.key, hex(&encoded.key), "the layouts' keys differ");
            let held = find_made_in(size, size, colour, false, made, Some(&shipped), None)
                .expect("found by its recipe");
            assert_eq!(held.blocks, encoded.blocks, "{slot:?}: the very blocks");
            assert_eq!(held.levels, full_levels(size, size));
            assert_eq!(held.source, Source::Shipped);
            assert!(held.unpacked);
            assert_eq!(held.key(), baked.key);
            // **The same map at half its side** (ADR 0191): the blocks
            // from the second level on, a whole chain of one level fewer.
            let first = blocks_len(size, size, 1);
            let lower = held.clone().lower().expect("a level below");
            assert!(lower.lowered && !held.lowered);
            assert_eq!((lower.width, lower.height), (size / 2, size / 2));
            assert_eq!(lower.levels, full_levels(size / 2, size / 2));
            assert_eq!(lower.blocks, held.blocks[first..], "{slot:?}");
            assert_eq!(
                lower.blocks.len(),
                blocks_len(size / 2, size / 2, lower.levels)
            );
            // And at a quarter: the third level on, the size the row's
            // smallest choice reads from the shipped maps.
            if size / 4 >= 8 && (size / 4) % 4 == 0 {
                let two = blocks_len(size, size, 2);
                let lowest = lower.clone().lower().expect("two levels below");
                assert_eq!((lowest.width, lowest.height), (size / 4, size / 4));
                assert_eq!(lowest.blocks, held.blocks[two..], "{slot:?}");
            }
            // What else names other blocks misses.
            let mut seeded = recipe.clone();
            seeded.seed ^= 1;
            let misses = [
                (
                    size,
                    colour,
                    false,
                    Made {
                        slot: Slot::Surface,
                        ..made
                    },
                ),
                (size, !colour, false, made),
                (size, colour, true, made),
                (32, colour, false, made),
                (
                    size,
                    colour,
                    false,
                    Made {
                        recipe: recipe_maps(&seeded.digest(), &seeded.texture_key().0, size),
                        ..made
                    },
                ),
                (
                    size,
                    colour,
                    false,
                    Made {
                        recipe: recipe_maps(&recipe.digest(), &recipe.texture_key().0, 128),
                        ..made
                    },
                ),
            ];
            for (side, colour, keyed, other) in misses {
                assert!(
                    find_made_in(side, side, colour, keyed, other, Some(&shipped), None).is_none(),
                    "{slot:?}: {side} {colour} {keyed} {other:?}"
                );
            }
            // The player's: a flight that encodes it keeps it under its
            // recipe's key, and the next finds it there.
            let kept = find_or_encode(&by_recipe, None, Some(&player), 2);
            assert_eq!(kept.source, Source::Encoded);
            assert!(kept.unkept.is_none());
            let again =
                find_made_in(size, size, colour, false, made, None, Some(&player)).expect("kept");
            assert_eq!(
                (again.source, &again.blocks),
                (Source::Player, &encoded.blocks)
            );
            // A second-layout file under the very name never reads; nor a
            // file cut short.
            let key = made_key(size, size, colour, false, &made);
            let levels = full_levels(size, size);
            let len = blocks_len(size, size, levels);
            let mut old = header(&key, size, size, levels, len);
            old[7] = 2;
            write(&file_in(&player, &key), &old, &encoded.blocks).unwrap();
            assert!(find_made_in(size, size, colour, false, made, None, Some(&player)).is_none());
            let ours = header(&key, size, size, levels, len);
            write(&file_in(&player, &key), &ours, &encoded.blocks[..len - 16]).unwrap();
            assert!(find_made_in(size, size, colour, false, made, None, Some(&player)).is_none());
        }
        let _ = std::fs::remove_dir_all(shipped);
        let _ = std::fs::remove_dir_all(player);
    }

    /// **The recipe's identity names the maps it makes**: the digest, the
    /// original's key and the side each move it; the same three give it
    /// back.
    #[test]
    fn a_recipes_maps_are_named_by_its_digest_its_original_and_its_side() {
        let a = recipe_maps(&[1; 32], &[2; 32], 2048);
        assert_eq!(a, recipe_maps(&[1; 32], &[2; 32], 2048));
        assert_ne!(a, recipe_maps(&[3; 32], &[2; 32], 2048));
        assert_ne!(a, recipe_maps(&[1; 32], &[3; 32], 2048));
        assert_ne!(a, recipe_maps(&[1; 32], &[2; 32], 1024));
    }

    #[test]
    fn the_shipped_folder_is_the_levers_or_beside_the_executable() {
        let exe_dir = scratch("exe");
        let exe = exe_dir.join("mercs-client.exe");
        assert_eq!(shipped_root_from(Some("off"), Some(&exe)), None);
        assert_eq!(shipped_root_from(Some(" NONE "), Some(&exe)), None);
        assert_eq!(
            shipped_root_from(Some("D:/shipped"), Some(&exe)),
            Some(PathBuf::from("D:/shipped"))
        );
        // Beside the executable only where the folder is there.
        assert_eq!(shipped_root_from(None, Some(&exe)), None);
        assert_eq!(shipped_root_from(Some(""), Some(&exe)), None);
        std::fs::create_dir_all(exe_dir.join(SHIPPED_FOLDER)).unwrap();
        assert_eq!(
            shipped_root_from(None, Some(&exe)),
            Some(exe_dir.join(SHIPPED_FOLDER))
        );
        let _ = std::fs::remove_dir_all(exe_dir);
    }

    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_device_takes_a_chain_to_one_texel_and_the_second_comes_from_the_cache() {
        let mut env = crate::test_switches::Environment::hold();
        let dir = std::env::temp_dir().join(format!("mercs-bc7-gpu-{}", std::process::id()));
        env.set(mercs_texgen::cache::ROOT_ENV, dir.join("texture-cache"));
        env.set(LEVER, "bc7");
        env.set(SHIPPED_LEVER, "off");
        env.remove(CACHE_LEVER);
        let device = super::super::Hardware::headless(64, 64).expect("device");
        let gpu = &device.gpu;
        if !gpu
            .device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            eprintln!("no BC on this adapter; nothing to test");
            return;
        }
        let (w, h, levels) = (64, 48, 7);
        let mut chain = Vec::new();
        for l in 0..levels {
            chain.extend(gradient(level_side(w, l), level_side(h, l)));
        }
        let level = gradient(w, h);
        let _ = report();
        for texels in [
            Texels::Chain {
                levels,
                bytes: &chain,
            },
            Texels::Chain {
                levels,
                bytes: &chain,
            },
            Texels::Level(&level),
        ] {
            gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = upload(
                &gpu.device,
                &gpu.queue,
                &MapIn {
                    width: w,
                    height: h,
                    colour: true,
                    keyed: false,
                    texels,
                    made: None,
                },
                wgpu::TextureFormat::Rgba8UnormSrgb,
            );
            let error = super::super::block_on(gpu.device.pop_error_scope());
            assert!(error.is_none(), "the device refused the blocks: {error:?}");
            let (texture, held) = made.expect("compressed");
            assert_eq!(texture.format(), wgpu::TextureFormat::Bc7RgbaUnormSrgb);
            assert_eq!(texture.mip_level_count(), levels);
            assert!(
                held * 3 < chain.len() as u64,
                "a quarter or so of {}: {held}",
                chain.len()
            );
        }
        let said = report().expect("a report");
        assert!(
            said.starts_with("3 maps as BC7")
                && said.contains(
                    "0 from the shipped cache (none), 1 from the player's cache, 2 encoded"
                ),
            "{said}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_lever_is_on_unless_it_says_off() {
        let mut env = crate::test_switches::Environment::hold();
        env.remove(LEVER);
        assert_eq!(chosen(), DEFAULT);
        for on in ["bc7", "BC7", "on"] {
            env.set(LEVER, on);
            assert!(chosen(), "{on}");
        }
        for off in ["off", "OFF", "0", "false", "none"] {
            env.set(LEVER, off);
            assert!(!chosen(), "{off}");
        }
    }

    #[test]
    fn a_device_prefers_the_platform_cache_and_only_supported_features() {
        let (bc, astc) = (
            wgpu::Features::TEXTURE_COMPRESSION_BC,
            wgpu::Features::TEXTURE_COMPRESSION_ASTC,
        );
        let hdr = wgpu::Features::TEXTURE_COMPRESSION_ASTC_HDR;
        assert_eq!(texture_features(bc | astc | hdr, true), astc | hdr);
        assert_eq!(texture_features(bc | astc | hdr, false), bc);
        assert_eq!(texture_features(bc | astc, true), astc);
        assert_eq!(texture_features(bc, true), bc);
        assert_eq!(texture_features(astc, false), astc);
        assert!(texture_features(hdr, true).is_empty());
        let expected = if cfg!(target_os = "android") {
            Blocks::Astc
        } else {
            Blocks::Bc7
        };
        assert_eq!(device_blocks(bc | astc), Some(expected));
        assert_eq!(device_blocks(bc), Some(Blocks::Bc7));
        assert_eq!(device_blocks(astc), Some(Blocks::Astc));
        assert_eq!(device_blocks(wgpu::Features::empty()), None);
        assert_eq!(
            Blocks::Astc.twin(wgpu::TextureFormat::Rgba8UnormSrgb),
            Some(wgpu::TextureFormat::Astc {
                block: wgpu::AstcBlock::B4x4,
                channel: wgpu::AstcChannel::UnormSrgb,
            })
        );
        assert_eq!(
            Blocks::Astc.twin(wgpu::TextureFormat::Rgba8Unorm),
            Some(wgpu::TextureFormat::Astc {
                block: wgpu::AstcBlock::B4x4,
                channel: wgpu::AstcChannel::Unorm,
            })
        );
        assert_eq!(Blocks::Astc.twin(wgpu::TextureFormat::Rgba16Float), None);
        // Both 16 bytes a 4x4 block: the chain's length is the same.
        for format in [
            wgpu::TextureFormat::Bc7RgbaUnorm,
            Blocks::Astc
                .twin(wgpu::TextureFormat::Rgba8Unorm)
                .expect("a twin"),
        ] {
            assert_eq!(format.block_dimensions(), (4, 4));
            assert_eq!(format.block_copy_size(None), Some(16));
        }
    }

    /// **The shipped folder is the format's**: BC7's name for BC7, ASTC's
    /// for ASTC, the lever's for either.
    #[test]
    fn each_format_looks_for_its_own_folder_beside_the_executable() {
        let dir = scratch("astc-folder");
        std::fs::create_dir_all(dir.join(ASTC_SHIPPED_FOLDER)).expect("made");
        let exe = dir.join("mercs-client");
        assert_eq!(shipped_root_in(None, Some(&exe), SHIPPED_FOLDER), None);
        assert_eq!(
            shipped_root_in(None, Some(&exe), Blocks::Astc.folder()),
            Some(dir.join(ASTC_SHIPPED_FOLDER))
        );
        assert_eq!(
            shipped_root_in(Some("D:/either"), Some(&exe), Blocks::Astc.folder()),
            Some(PathBuf::from("D:/either"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **An ASTC key is the recipe's under its own domain** (phase D): the
    /// BC7 key is what it was, and no ASTC key is a BC7 one.
    #[test]
    fn an_astc_key_is_the_recipes_and_never_a_bc7_one() {
        let made = Made {
            recipe: [7; 32],
            slot: Slot::Normal,
        };
        let bc7 = made_key(64, 64, false, false, &made);
        assert_eq!(made_key_for(Blocks::Bc7, 64, 64, false, false, &made), bc7);
        let astc = made_key_for(Blocks::Astc, 64, 64, false, false, &made);
        assert_ne!(astc, bc7);
        assert_eq!(
            astc,
            made_key_for(Blocks::Astc, 64, 64, false, false, &made)
        );
        for other in [
            made_key_for(Blocks::Astc, 32, 32, false, false, &made),
            made_key_for(Blocks::Astc, 64, 64, true, false, &made),
            made_key_for(
                Blocks::Astc,
                64,
                64,
                false,
                false,
                &Made {
                    slot: Slot::Orm,
                    ..made
                },
            ),
        ] {
            assert_ne!(other, astc);
        }
    }

    /// **An ASTC file reads by its recipe, whole and in its own form, from
    /// the shipped folder alone**, and a lower level stands for a smaller
    /// map, as BC7's do.
    #[test]
    fn an_astc_file_reads_by_its_recipe_whole_or_not_at_all() {
        let dir = scratch("astc-read");
        let made = Made {
            recipe: [3; 32],
            slot: Slot::Albedo,
        };
        let (side, colour) = (16, true);
        let levels = full_levels(side, side);
        let len = blocks_len(side, side, levels);
        let blocks: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
        let key = made_key_for(Blocks::Astc, side, side, colour, false, &made);
        let expected = header(&key, side, side, levels, len);
        let path = packed_in_for(Blocks::Astc, &dir, &key);
        write_packed_for(Blocks::Astc, &path, &expected, &blocks).expect("written");
        assert!(path.to_string_lossy().ends_with(".astcz"));
        assert!(
            std::fs::read(&path)
                .expect("read")
                .starts_with(b"MASTC\0\0\x01")
        );
        let found = find_made_for(
            Blocks::Astc,
            side,
            side,
            colour,
            false,
            made,
            Some(&dir),
            None,
        )
        .expect("found");
        assert_eq!(found.blocks, blocks);
        assert_eq!(
            (found.format, found.source),
            (Blocks::Astc, Source::Shipped)
        );
        // BC7 never reads it, under its key or ASTC's.
        assert!(find_made_in(side, side, colour, false, made, Some(&dir), None).is_none());
        assert!(read_packed(&path, &expected, len).is_none());
        // The lower level: an 8x8 map's chain.
        let lower = found.clone().lower().expect("a lower level");
        assert_eq!((lower.width, lower.levels), (8, levels - 1));
        assert_eq!(lower.blocks, blocks[blocks_len(side, side, 1)..]);
        // Cut short, it does not read.
        let bytes = std::fs::read(&path).expect("read");
        std::fs::write(&path, &bytes[..bytes.len() - 3]).expect("cut");
        assert!(
            find_made_for(
                Blocks::Astc,
                side,
                side,
                colour,
                false,
                made,
                Some(&dir),
                None
            )
            .is_none()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The bake's Targa is top-down BGRA with 8 alpha bits**, and an
    /// `.astc` file's blocks are taken only under a 4x4 header of the size.
    #[test]
    fn the_targa_and_the_astc_header_are_read_as_astcenc_writes_them() {
        let tga = targa(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            &tga[..18],
            &[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 0x28]
        );
        assert_eq!(&tga[18..], &[3, 2, 1, 4, 7, 6, 5, 8]);
        let mut file = ASTCENC_MAGIC.to_vec();
        file.extend_from_slice(&[4, 4, 1, 6, 0, 0, 5, 0, 0, 1, 0, 0]);
        file.extend(vec![9u8; 2 * 2 * 16]);
        assert_eq!(astcenc_blocks(&file, 6, 5).expect("read").len(), 64);
        assert!(astcenc_blocks(&file, 5, 5).is_err());
        file[4] = 6;
        assert!(astcenc_blocks(&file, 6, 5).is_err());
        file[4] = 4;
        file.pop();
        assert!(astcenc_blocks(&file, 6, 5).is_err());
    }

    /// **The real encoder** (`MERCS_ASTCENC=<astcenc-avx2.exe>`; ignored, the
    /// encoder is not in the repository): a recipe's maps baked, found by
    /// their recipe, and each level, decoded by `astcenc` itself, close to
    /// its texels and the right way up.
    #[test]
    #[ignore = "needs MERCS_ASTCENC naming Arm's astcenc"]
    fn astcenc_bakes_a_recipes_maps_that_decode_close_to_their_texels() {
        // Skipped, not failed, without the encoder: the archive suites run
        // every ignored test.
        let Some(exe) = std::env::var_os("MERCS_ASTCENC").map(PathBuf::from) else {
            eprintln!("MERCS_ASTCENC unset; skipped");
            return;
        };
        let encoder = Astcenc::at(&exe).expect("astcenc runs");
        assert!(encoder.version.contains("astcenc"), "{}", encoder.version);
        let dir = scratch("astcenc");
        let recipe = mercs_texgen::recipes::committed()
            .expect("the committed recipes")
            .into_iter()
            .find(|r| r.name() == "SIG1GROU")
            .expect("SIG1GROU");
        let size = 64;
        let maps = mercs_texgen::generate_on(&recipe, size, None, 2).expect("made");
        let identity = recipe_maps(&recipe.digest(), &recipe.texture_key().0, size);
        for (slot, texels, colour) in [
            (Slot::Albedo, &maps.albedo, true),
            (Slot::Normal, &maps.normal, false),
        ] {
            let made = Made {
                recipe: identity,
                slot,
            };
            let input = MapIn {
                width: size,
                height: size,
                colour,
                keyed: false,
                texels: Texels::Level(texels),
                made: Some(made),
            };
            let baked = bake_astc(&dir, &input, 4, &encoder)
                .expect("compressible")
                .expect("baked");
            assert!(baked.encoded);
            let again = bake_astc(&dir, &input, 4, &encoder).unwrap().unwrap();
            assert!(!again.encoded, "kept, not encoded again");
            assert_eq!(
                key_of_with(Baker::Astc(&encoder), &input, 1).map(|(k, _)| k),
                Some(baked.key.clone())
            );
            let held = find_made_for(
                Blocks::Astc,
                size,
                size,
                colour,
                false,
                made,
                Some(&dir),
                None,
            )
            .expect("found by its recipe");
            // Level 0 decoded by astcenc and set against the texels.
            let first = blocks_len(size, size, 1);
            let mut file = ASTCENC_MAGIC.to_vec();
            file.extend_from_slice(&[4, 4, 1, size as u8, 0, 0, size as u8, 0, 0, 1, 0, 0]);
            file.extend_from_slice(&held.blocks[..first]);
            let (packed, decoded) = (dir.join("level0.astc"), dir.join("level0.png"));
            std::fs::write(&packed, &file).expect("written");
            let profile = if colour { "-ds" } else { "-dl" };
            let ran = std::process::Command::new(&exe)
                .args([profile])
                .arg(&packed)
                .arg(&decoded)
                .output()
                .expect("astcenc decodes");
            assert!(ran.status.success(), "{ran:?}");
            let image = image::open(&decoded).expect("a png").to_rgba8();
            assert_eq!(image.dimensions(), (size, size));
            let error: f64 = image
                .as_raw()
                .iter()
                .zip(texels.iter())
                .map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2))
                .sum::<f64>()
                / texels.len() as f64;
            let psnr = 10.0 * (255.0f64 * 255.0 / error.max(1e-9)).log10();
            println!("{slot:?}: PSNR {psnr:.1} dB against its texels");
            assert!(psnr > 30.0, "{slot:?}: {psnr:.1} dB");
            // The right way up: flipped, the error is much larger.
            let rows: Vec<&[u8]> = texels.chunks_exact(size as usize * 4).collect();
            let flipped: Vec<u8> = rows.iter().rev().flat_map(|r| r.iter().copied()).collect();
            let flipped_error: f64 = image
                .as_raw()
                .iter()
                .zip(flipped.iter())
                .map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2))
                .sum::<f64>()
                / texels.len() as f64;
            assert!(flipped_error > error * 2.0, "{slot:?}: not upside down");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **An HDR room map through `astcenc`** (D3; ignored, `MERCS_ASTCENC`):
    /// half-float texels as a KTX, `-cH`, read back by its source's bytes, and
    /// the first level decoded by `astcenc` itself close to its texels, the
    /// right way up, its values past 1 kept.
    #[test]
    #[ignore = "needs MERCS_ASTCENC naming Arm's astcenc"]
    fn astcenc_bakes_an_hdr_map_the_right_way_up() {
        use super::super::shell_world::textures::{Pixels, encode_half};
        let Some(exe) = std::env::var_os("MERCS_ASTCENC").map(PathBuf::from) else {
            eprintln!("MERCS_ASTCENC unset; skipped");
            return;
        };
        let encoder = Astcenc::at(&exe).expect("astcenc runs");
        let dir = scratch("astc-hdr");
        std::fs::create_dir_all(&dir).expect("made");
        let side = 64u32;
        // Bright at the top, dark at the foot; red across, blue down.
        let mut source = side.to_le_bytes().to_vec();
        source.extend_from_slice(&side.to_le_bytes());
        let value = |x: u32, y: u32, c: u32| match c {
            0 => 4.0 * x as f32 / side as f32,
            1 => 3.0 * (side - y) as f32 / side as f32,
            2 => 0.5 * y as f32 / side as f32,
            _ => 1.0,
        };
        for y in 0..side {
            for x in 0..side {
                for c in 0..4 {
                    source.extend_from_slice(&encode_half(value(x, y, c)).to_le_bytes());
                }
            }
        }
        let pixels = Pixels::hdr(&source).expect("an HDR map");
        let shape = (pixels.width, pixels.height, pixels.levels);
        let file = dir.join("map.rgba16f.astcz");
        bake_loose(
            &file,
            &source,
            Loose::Hdr,
            shape,
            &pixels.bytes,
            4,
            &encoder,
        )
        .expect("baked");
        let blocks = read_loose_at(&file, &source, Loose::Hdr, shape).expect("read back");
        assert_eq!(blocks.len(), blocks_len(side, side, shape.2));
        assert!(read_loose_at(&file, &source[..source.len() - 2], Loose::Hdr, shape).is_none());
        assert!(read_loose_at(&file, &source, Loose::Colour, shape).is_none());
        // Level 0 decoded by astcenc to a KTX of floats or halves.
        let mut astc = ASTCENC_MAGIC.to_vec();
        astc.extend_from_slice(&[4, 4, 1, side as u8, 0, 0, side as u8, 0, 0, 1, 0, 0]);
        astc.extend_from_slice(&blocks[..blocks_len(side, side, 1)]);
        let (packed, decoded) = (dir.join("level0.astc"), dir.join("level0.ktx"));
        std::fs::write(&packed, &astc).expect("written");
        let ran = std::process::Command::new(&exe)
            .arg("-dH")
            .arg(&packed)
            .arg(&decoded)
            .output()
            .expect("astcenc decodes");
        assert!(ran.status.success(), "{ran:?}");
        let ktx = std::fs::read(&decoded).expect("the KTX");
        let word = |at: usize| u32::from_le_bytes([ktx[at], ktx[at + 1], ktx[at + 2], ktx[at + 3]]);
        let (gl_type, kv) = (word(16), word(60) as usize);
        let data = &ktx[64 + kv + 4..];
        let channels = if word(24) == 0x1908 { 4 } else { 3 };
        let read = |i: usize| -> f32 {
            if gl_type == 0x1406 {
                f32::from_le_bytes([
                    data[i * 4],
                    data[i * 4 + 1],
                    data[i * 4 + 2],
                    data[i * 4 + 3],
                ])
            } else {
                let h = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                let e = i32::from((h >> 10) & 31);
                let m = f32::from(h & 1023);
                if e == 0 {
                    m * 2f32.powi(-24)
                } else {
                    (1.0 + m / 1024.0) * 2f32.powi(e - 15)
                }
            }
        };
        let (mut error, mut flipped, mut most) = (0.0f64, 0.0f64, 0.0f32);
        for y in 0..side {
            for x in 0..side {
                for c in 0..3 {
                    let got = read(((y * side + x) as usize) * channels + c as usize);
                    most = most.max(got);
                    error += f64::from((got - value(x, y, c)).abs());
                    flipped += f64::from((got - value(x, side - 1 - y, c)).abs());
                }
            }
        }
        let n = f64::from(side * side * 3);
        println!(
            "HDR: mean error {:.4}, flipped {:.4}, the most {most:.3} (gl type {gl_type:#x})",
            error / n,
            flipped / n
        );
        assert!(error / n < 0.05, "close: {}", error / n);
        assert!(flipped > error * 4.0, "the right way up");
        assert!(most > 3.5, "values past 1 kept: {most}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
