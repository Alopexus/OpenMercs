//! The device-side laws: the rows of the GPU plan's section 1.4 that exist
//! twice, once in the software device's fragment loop and once in the
//! hardware device's shader, with the class each takes under ADR 0007, its
//! citation, and the law scene of the comparison harness that pins it.
//!
//! The plan's section 3 asked that the four Classic-or-Enhanced answers a
//! true-colour device does not settle land in an executable table beside
//! the trait rather than in `conformance.rs`, whose entries are quantities a
//! reference capture speaks to; these are static readings. A law cannot be
//! added here without a class and a scene, and the harness's test asserts
//! every scene named here is one it runs.

/// Under ADR 0007: what the reading recovered and both devices keep, what
/// this project chose where the original's device did not decide, and what
/// this project corrected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawClass {
    /// Recovered from the original's device or engine, kept as read.
    Recovered,
    /// A host choice: the original's device left it open, or decided it by
    /// a display mode a true-colour device is in neither of.
    HostChoice,
    /// A host correction: the original's or this project's own defect,
    /// corrected and labelled.
    HostCorrection,
}

/// One law that is written twice.
#[derive(Debug, Clone, Copy)]
pub struct DeviceLaw {
    pub name: &'static str,
    pub class: LawClass,
    /// Where it was read, or why it was chosen.
    pub citation: &'static str,
    /// Where it lives in the software device.
    pub software: &'static str,
    /// Where it lives in the hardware device's shader.
    pub hardware: &'static str,
    /// The `--compare` law scene that exercises it alone.
    pub scene: &'static str,
}

/// The nine rows of the plan's table, plus the depth range both devices
/// share, in the order the plan lists them, and the analytic fade the
/// section 13 session added after them.
pub const LAWS: [DeviceLaw; 11] = [
    DeviceLaw {
        name: "the rectangle clip on divided coordinates",
        class: LawClass::Recovered,
        citation: "state id 15, `docs/formats/render-vertex.md` *Clipping*; the stage keeps a clip-space side clip before it (milestone 1, deferred to the owner)",
        software: "`SoftwareDevice::clip_rect`, Sutherland–Hodgman over viewport pixels",
        hardware: "the viewport and the scissor",
        scene: "clip",
    },
    DeviceLaw {
        name: "fan expansion and the edge rule",
        class: LawClass::HostCorrection,
        citation: "the fan from vertex 0 is the plugins' (`device::fan`); the software span walk's edge tolerance lets a shared edge belong to both triangles, so a translucent fan blends its diagonal twice where hardware draws it once (plan, section 3.3)",
        software: "`rasterise_span`, `EDGE_TOLERANCE`",
        hardware: "the rasteriser's top-left rule",
        scene: "fan",
    },
    DeviceLaw {
        name: "perspective-correct interpolation and the divide",
        class: LawClass::Recovered,
        citation: "the reciprocal W travels with the vertex and the texel pair is divided per fragment, `docs/formats/render-vertex.md`",
        software: "`rasterise_span`, the `r0`/`u0`/`v0` planes",
        hardware: "`w = 1` in the vertex shader, `uv_over_w / reciprocal_w` in `shade`",
        scene: "perspective",
    },
    DeviceLaw {
        name: "wrap addressing, nearest filter, floor texel centre",
        class: LawClass::HostChoice,
        citation: "the original asks its device for linear filtering and reduction; what a device does across a key was not read, so both draw nearest and unreduced (plan, section 5)",
        software: "`rasterise_span`'s `wrap` closure",
        hardware: "`textureLoad` at `floor(uv * extent)` wrapped by `%`",
        scene: "wrap",
    },
    DeviceLaw {
        name: "modulation by the intensity, `(c * i) >> 8`",
        class: LawClass::HostChoice,
        citation: "the record's truncating shift with 256 as full rather than 255 and its 254 ceiling, because the intensity is this project's Lambert stand-in (plan, section 3.1)",
        software: "`rasterise_span`, `intensity_fx`",
        hardware: "`(texel.rgb * intensity) >> MODULATION_SHIFT`, injected from `DeviceVertex::FULL`",
        scene: "modulation",
    },
    DeviceLaw {
        name: "the fog blend by `255 - byte` towards the fog colour, before the alpha blend",
        class: LawClass::Recovered,
        citation: "the fog byte is the vertex's alpha of the fog, `docs/formats/render-vertex.md` *Fog*; `raster::Fog::blend`",
        software: "`fog_blend` in 8.8",
        hardware: "`mix(colour.rgb, fog_colour, fog)` in `shade`",
        scene: "fog",
    },
    DeviceLaw {
        name: "source-over, and the keyed texel that writes no depth",
        class: LawClass::Recovered,
        citation: "mode 0x08 keys on alpha zero and blends the rest, `docs/formats/render-vertex.md` *Mode selector*; the sixteen-level alpha is decoded above the seam",
        software: "`rasterise_span`, `keyed && texel[3] == 0` continues before the depth write",
        hardware: "`discard` in `shade`, `ALPHA_BLENDING`",
        scene: "keyed",
    },
    DeviceLaw {
        name: "less-or-equal compare, the offset in device steps, slope-scaled",
        class: LawClass::Recovered,
        citation: "`grDepthBufferFunction(3)` is `GR_CMP_LEQUAL`, `raster::DEPTH_TEST_IS_LESS_OR_EQUAL`; one step is `1 / 65,535`, `raster::DEVICE_DEPTH_STEP`",
        software: "`rasterise_span`'s `depth_offset`",
        hardware: "`fs_offset`: `depth + steps * (DEVICE_DEPTH_STEP + gradient)`",
        scene: "offset",
    },
    DeviceLaw {
        name: "the Gouraud alpha across a glow, the flat half of a shadow",
        class: LawClass::Recovered,
        citation: "the glow's centre alpha `0x80` and rim zero, the shadow's `0x80` at every corner, `raster::{GLOW_CENTRE_ALPHA, SHADOW_ALPHA}`",
        software: "`rasterise_glow`, `rasterise_blended_fixed`",
        hardware: "the interpolated `colour.a` under `ALPHA_BLENDING`",
        scene: "glow",
    },
    DeviceLaw {
        name: "the viewport's depth range",
        class: LawClass::HostChoice,
        citation: "the cockpit's sliver at the near end, in place of the cleared second buffer; both devices apply it before the compare (plan, section 4.3)",
        software: "`SoftwareDevice::map_depth`",
        hardware: "`vs_main`: `depth_range.x + z * (depth_range.y - depth_range.x)`",
        scene: "cockpit",
    },
    DeviceLaw {
        name: "the fade towards a constant table, `constant * w + colour * (1 - w)`",
        class: LawClass::HostChoice,
        citation: "the recovered per-entry fade (`docs/formats/palette.md`, *The cross-fade*) takes this form whenever one table is one colour — the neutral black the mission opens from, the nuke's white — and it is applied to the pixel rather than the entry under `MERCS_FADES=analytic`, dropping the reserved ramp's exemption a colour cannot see (plan, section 4.11)",
        software: "`palette::Transition::apply`, integer and rounded",
        hardware: "`fs_fade` in `tail.wgsl`: `mix` towards the one texel that carries the constant and its weight",
        scene: "transition",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every law has a name, a citation, both homes and a scene, and no two
    /// share a scene, so a difference the harness finds names one law.
    #[test]
    fn every_law_is_placed_and_pinned_once() {
        let mut scenes = std::collections::BTreeSet::new();
        for law in LAWS {
            assert!(!law.name.is_empty());
            assert!(!law.citation.is_empty());
            assert!(!law.software.is_empty());
            assert!(!law.hardware.is_empty());
            assert!(scenes.insert(law.scene), "{} shares a scene", law.name);
        }
        assert_eq!(
            LAWS.iter()
                .filter(|l| l.class == LawClass::Recovered)
                .count(),
            6
        );
    }
}
