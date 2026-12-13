//! **How the relief ground's variants are drawn** (ADR 0146, round five's
//! `ground-variety` lane, for the GTX 960): the path M8's variety block
//! (`terrain_variety.wgsl`) takes through its cells, chosen when the
//! ground's and the world's shaders are made. Here rather than beside the
//! variety's other levers (`resident_world::terrain_variety`) because the
//! shell's probe builds `hardware` without `resident_world`.

/// `MERCS_TERRAIN_VARIETY_PATH=layers|sum|full|emission`: how the variants' cells
/// are drawn (ADR 0146, round five's ground-variety lane, for the GTX 960).
/// `full` is M8's path to the pixel, the control: each cell's taps kept in
/// an array and weighed after. `sum` sums them as they are taken (within a
/// level of `full`; the 960's city ground 8.54 to 6.01 ms); `layers` adds
/// to it that no layer (the paired layer or its variant) the blend between
/// them cannot show is taken, which is exact (to 4.97 ms), and is the
/// default. `emission` (round six's ground-var2 lane, an exact candidate
/// not taken) adds that the relief ground's emission maps are not taken
/// where neither its material nor its steep rock emits: 0.08 ms less of the
/// 960's ground on item 17's noise layout, nothing or a little more on the
/// packed one (`ground_noise::PACKED_LEVER`), so it is not the default.
pub const PATH_LEVER: &str = "MERCS_TERRAIN_VARIETY_PATH";

/// `MERCS_TERRAIN_VARIETY_PROBE=<bits>`: **an instrument** (round six's
/// ground-var2 lane, for the GTX 960's timers): each bit knocks one part of
/// the variety (and the ground's emission sample) out, the look changing
/// with it, so a part's cost is the pass's time against the control; the
/// bits are listed at `terrain_variety.wgsl`'s `VARIETY_PROBE`. 0, the
/// default, draws everything as before.
pub const PROBE_LEVER: &str = "MERCS_TERRAIN_VARIETY_PROBE";

/// The path's bits (`terrain_variety.wgsl`'s `VARIETY_PATH`); 0 is `full`.
pub mod path {
    /// The taps summed as they are taken.
    pub const SUM: u32 = 1;
    /// No layer the blend cannot show (on the summed path).
    pub const LAYERS: u32 = 2;
    /// No emission sample where nothing emits (the relief ground's, on any
    /// path but `full`).
    pub const EMISSION: u32 = 4;
    /// The default path: the first two.
    pub const DEFAULT: u32 = SUM | LAYERS;
}

/// **The path [`PATH_LEVER`]'s word asks for** (see there); anything else
/// is the default.
#[must_use]
pub fn path_of(word: Option<&str>) -> u32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("full" | "off" | "m8") => 0,
        Some("sum") => path::SUM,
        Some("emission" | "glow") => path::SUM | path::LAYERS | path::EMISSION,
        _ => path::DEFAULT,
    }
}

/// **The variety's shader block** with the path [`PATH_LEVER`] asks for,
/// for the ground's and the world's shaders.
#[must_use]
pub fn shader_block() -> String {
    let probe: u32 = std::env::var(PROBE_LEVER)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    if probe != 0 {
        println!(
            "terrain variety: {PROBE_LEVER}={probe}, parts knocked out for timing (the look changes; 0 for none)"
        );
    }
    include_str!("terrain_variety.wgsl")
        .replace(
            "const VARIETY_PATH: u32 = {{VARIETY_PATH}};",
            &path_line(path_of(std::env::var(PATH_LEVER).ok().as_deref())),
        )
        .replace("{{VARIETY_PROBE}}", &format!("{probe}u"))
}

/// The block's line that names path `bits` (for the shaders' tests).
#[must_use]
pub fn path_line(bits: u32) -> String {
    format!("const VARIETY_PATH: u32 = {bits}u;")
}
