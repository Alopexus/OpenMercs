//! **The mountains' materials and the blend at their foot, as candidates**
//! (lane mountain-materials; the owner's checklist 25: "very repetitive and
//! artificial", and "smoothly blend from the terrain relief's material to
//! the mountain material at the base"). A look to be shown as stills: every
//! part is behind [`LEVER`], off by default, and none is tuned for a map.
//!
//! It rides ADR 0211's cover (`sheet_surface.rs`, `MERCS_SHEET_COVER`): a
//! mountain is a remade sheet whose image is not the floor's, the word's
//! bit 9 there, and the world's shader is patched as text only when the
//! lever names a part, after the cover's own patch. With the lever unset
//! the text, the group's layout and every draw are the ones they were.
//!
//! - `scales`: the steep rock's albedo drawn again at 5.3 and 23 times its
//!   repeat, turned about the vertical; the two modulate the rock's
//!   brightness, and with distance the middle scale takes the place of the
//!   16 m one, so no one period reads.
//! - `strata`: a slope and height pattern. The mountain's own soil keeps
//!   the gentle ground through a band about 20 to 36 degrees whose edge
//!   wanders; the rock is bedded by height (tilted, wandering beds that
//!   pale and grey the hard ones), a soft bed holds soil on steeper ground
//!   (the benches), and the summits are bare.
//! - `field`: variation across a range. A slow drift of brightness and of
//!   warm against cool, and the sheets' own field (M9's, 25 m a texel):
//!   ridges paler and barer, troughs darker and soil-filled.
//! - `foot`: the ground's real material at the foot. The floor's albedo is
//!   bound in the world's group (binding 9, taken as the floor's material
//!   arrives), and climbs the foot whatever its slope (less on a wall) to a
//!   height that wanders, led by the two layers' heights, under a skirt of
//!   the mountain's own soil; the foot's normal leans to the ground's, and
//!   the foliage's layer is drawn over the ground's share. **The ground's
//!   share is lit as the relief ground is** (the owner's checklist 28: "the
//!   foot should blend smoothly into the ground"): through the floor's own
//!   normal and occlusion maps (bindings 11 to 13), where the device has
//!   room for three textures more ([`LIT_TEXTURES`]); `flat` is the foot
//!   lit as it was first built.

/// **`MERCS_MOUNTAIN_LOOK=<part>[,<part>...]`** of `scales`, `strata`,
/// `field`, `foot` (`all` for the four); `off` for none. **Unset, the four
/// are drawn** ([`chosen`]: the owner's checklist 27, "Row 6 ... That's what
/// we'll go with"), wherever the cover reaches a mountain: it needs
/// `MERCS_SHEET_COVER` (whose own default is the sheets made anew) and M8's
/// variety (the frame's place on the blend's domain, which the patterns are
/// laid in).
///
/// A part may carry its strength, `<part>:<number>` (`all,field:0.5`): 1 is
/// the part as first built, 0 its tone taken away, more than 1 stronger.
/// The owner's checklist 27: "lets try the field at different strengths
/// before locking in". `foot` has none (its height is the cover's).
///
/// `plain` beside `foot` draws the foot's ground as the floor's one tile,
/// as the foot was first built: the control for the ground's variety at the
/// foot (see `mountain_ground` in the block). `flat` beside `foot` lights
/// the foot's ground as a flat, unoccluded surface, as it was first built:
/// the control for the ground's own normal and occlusion at the foot.
///
/// **The grass words**, beside `foot` (sur1scn1's hills, 2026-11-23: "the
/// grassy regions on the mountains don't seem to match the grass colour on
/// the ground relief"; of the seven rows shown him the owner picked the
/// fourth, "row 4 looks best. We'll go with that": **`ground:1` is in the
/// default look**, and `all` alone is the look before it, the control).
/// Measured there: the hills' turf is their own material (an
/// olive grass, hue 61 to 65 degrees) and the ground's green is the
/// foliage's layer over the floor's (hue 79 to 81), which a mountain takes
/// at its foot alone. Each word reaches a mountain whose own gentle
/// material is of the grass family (the material block's `slope.z`,
/// `Material::grass`), whatever the floor is: shown myb1scn1's moss over
/// its gravel both ways, the owner said "myb1's mountains should take the
/// ground too. I think that should be the general rule for our mountains
/// in all scenes moving forward." And shown the mountains of soil (the out
/// maps' ranges, dom1scn1's, med1scn1's, rog1scn1's) both ways: "ground on
/// the soil mountains too." So the word `any`, which reaches every mountain
/// whatever its material, **is in the default look too**; `all,ground:1`
/// without it is the rule before, a grass mountain alone. The words:
/// `turf:<k>` the
/// turf in the hue of the ground's cover, `ground:<k>` the ground itself on
/// the gentle ground, `fade:<metres>` how high the ground climbs,
/// `high:<n>` the foot's height times n.
pub const LEVER: &str = "MERCS_MOUNTAIN_LOOK";

/// **`MERCS_MOUNTAIN_NOISE=baked|live`: the look's slow noises read from
/// the ground's noise bake** (fixes-33, the owner's "Build the bake",
/// 2026-11-26): the steep band's 29 m wander, the beds' 90 m wander, the
/// field's drift and its warmth, which `strata` and `field` evaluate a
/// fragment at a time (about twenty hashes), are read from the bake's
/// fourth layer (`ground_noise::LOOK_LAYER`) where the bake answers (it is
/// asked for, up, and the place inside its domain), and evaluated as before
/// elsewhere. The baked noise is the live one filtered between texels and
/// held in eight bits: the look to the eye, not to the pixel. On the GTX
/// 960 `strata` and `field` cost 1.3 ms by iva2scn1's ice and 2.0 ms by
/// wou1scn1's range; baked, 0.55 and 0.48 ms less, the look the same to the
/// eye (at most 0.03% of a frame's pixels over 8 levels on the ice). **Baked
/// by default** since his yes (2026-11-26, "Default, and keep cutting");
/// `live` (or `off`) evaluates them as before, every pixel as build 32.
pub const NOISE_LEVER: &str = "MERCS_MOUNTAIN_NOISE";

/// Whether [`NOISE_LEVER`]'s word asks for the bake: unset, or any word
/// but `live`, `off`, `0`, `false` or `no`.
#[must_use]
pub fn noise_baked_of(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "live" | "off" | "0" | "false" | "no"
        )
    })
}

/// [`noise_baked_of`] the environment's word.
#[must_use]
pub fn noise_baked() -> bool {
    noise_baked_of(std::env::var(NOISE_LEVER).ok().as_deref())
}

/// **How many textures a fragment of the world samples where the foot's
/// ground is lit as the relief ground is**: the 16 it sampled before (the
/// shadow map, the cover's window, the foot's two albedos, the image, the
/// material's four maps, the steep rock's three, the blend's two and the
/// two noises), which is wgpu's default limit for a stage, and the floor's
/// normal, its occlusion and its variant's surface. The client asks its
/// device for the room where the adapter has it (`hardware::request_device`);
/// a device without it (wgpu's defaults: a VR session's adopted device)
/// lights the foot flat, as before.
pub const LIT_TEXTURES: u32 = 19;

/// The views bound for a foot: the floor's albedo, its variant's albedo,
/// the floor's normal, its ORM and its variant's surface (normal, roughness
/// and occlusion in one), in the order of bindings 9 to 13. The last three
/// are bound only where the foot is lit ([`lit_on`]).
pub type FootViews = [wgpu::TextureView; 5];

/// Whether a device has room for the lit foot's three textures more.
#[must_use]
pub fn lit_on(device: &wgpu::Device) -> bool {
    device.limits().max_sampled_textures_per_shader_stage >= LIT_TEXTURES
}

/// Which parts the lever names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub scales: bool,
    pub strata: bool,
    pub field: bool,
    pub foot: bool,
    /// The strengths of `scales`, `strata` and `field`, 1 as first built.
    pub strength: [f32; 3],
    /// The foot's ground as the floor's plain tile (the word `plain`), the
    /// control; unset, it is drawn in the relief ground's own tone.
    pub plain: bool,
    /// The foot's ground lit flat and unoccluded (the word `flat`), the
    /// control; unset, it is lit through the floor's own maps where the
    /// device has room for them.
    pub flat: bool,
    /// **A grass mountain's turf in the ground's grass** (the word
    /// `turf:<k>`, beside `foot`; the owner of sur1scn1's hills, 2026-11-23:
    /// "the grassy regions on the mountains don't seem to match the grass
    /// colour on the ground relief"): how far the gentle ground's colour is
    /// taken to the hue of the ground's cover, its own brightness and grain
    /// kept. 0 none.
    pub turf: f32,
    /// **The ground itself on a grass mountain's gentle ground** (the word
    /// `ground:<k>`, beside `foot`): the share of what the steep rock
    /// leaves, at any height, that is drawn as the foot is, the floor's own
    /// material under the foliage's layer, bare patches and all. 0 none.
    pub ground: f32,
    /// How high above the floor's plane, metres, `ground` has faded to the
    /// mountain's own turf (the word `fade:<metres>`; from a quarter of that
    /// height); 0, it does not fade. `turf` does not fade: with both, the
    /// ground climbs so far and the turf above it is in the ground's hue.
    pub fade: f32,
    /// What the foot's height is multiplied by (the word `high:<n>`), 1 as
    /// built.
    pub high: f32,
    /// The grass words on every mountain, whatever its own material (the
    /// word `any`): a range of soil takes the ground on its gentle ground
    /// as one of turf does.
    pub any: bool,
    /// The slow noises read from the bake ([`NOISE_LEVER`]), not a word of
    /// [`LEVER`]'s: [`look`] sets it from its own lever.
    pub baked: bool,
    /// The cheaper forms asked for ([`LEAN_LEVER`]), not a word of
    /// [`LEVER`]'s: [`look`] sets it from its own lever. None, the text is
    /// the look's as it was.
    pub lean: Lean,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            scales: false,
            strata: false,
            field: false,
            foot: false,
            strength: [1.0; 3],
            plain: false,
            flat: false,
            turf: 0.0,
            ground: 0.0,
            fade: 0.0,
            high: 1.0,
            any: false,
            baked: false,
            lean: Lean::default(),
        }
    }
}

impl Look {
    /// Whether the word named a part.
    #[must_use]
    pub fn any(&self) -> bool {
        self.scales || self.strata || self.field || self.foot
    }
}

/// The greatest strength a part takes (the tint is clamped past it anyway).
const STRENGTH_MOST: f32 = 4.0;

/// What [`LEVER`]'s word asks; `None` for off or a word that names no part.
#[must_use]
pub fn look_of(word: Option<&str>) -> Option<Look> {
    let mut look = Look::default();
    for part in word?.split([',', '+', ' ']) {
        let part = part.trim().to_ascii_lowercase();
        let (name, number) = match part.split_once(':') {
            Some((name, number)) => (
                name,
                number.trim().parse::<f32>().ok().filter(|k| k.is_finite()),
            ),
            None => (part.as_str(), None),
        };
        let strength = number.map(|k| k.clamp(0.0, STRENGTH_MOST));
        let slot = match name.trim() {
            "scales" => {
                look.scales = true;
                Some(0)
            }
            "strata" => {
                look.strata = true;
                Some(1)
            }
            "field" => {
                look.field = true;
                Some(2)
            }
            "foot" => {
                look.foot = true;
                None
            }
            "plain" => {
                look.plain = true;
                None
            }
            "flat" => {
                look.flat = true;
                None
            }
            // The grass words carry their own number, each its own range;
            // a word without one is the word at 1 (`fade` and `high` at
            // nothing).
            "turf" => {
                look.turf = strength.map_or(1.0, |k| k.min(1.0));
                None
            }
            "ground" => {
                look.ground = strength.map_or(1.0, |k| k.min(1.0));
                None
            }
            "fade" => {
                look.fade = number.map_or(0.0, |m| m.clamp(0.0, 1_000.0));
                None
            }
            "high" => {
                look.high = number.map_or(1.0, |n| n.clamp(0.25, 40.0));
                None
            }
            "any" => {
                look.any = true;
                None
            }
            "all" => {
                look.scales = true;
                look.strata = true;
                look.field = true;
                look.foot = true;
                None
            }
            _ => None,
        };
        if let (Some(slot), Some(strength)) = (slot, strength) {
            look.strength[slot] = strength;
        }
    }
    look.any().then_some(look)
}

/// **The look drawn where the lever is unset**: the owner's pick of
/// checklist 27, all four parts, each at the strength he flew it at. (He
/// asked to see the field at other strengths before locking it in; the
/// strengths here are his answer's place.) **And the ground itself on a
/// grass mountain's gentle ground** (`ground:1`; his pick of 2026-11-23 for
/// sur1scn1's hills, row 4 of seven, and his word for myb1scn1's moss),
/// **on every mountain whatever its own material** (`any`; his word for the
/// mountains of soil: "ground on the soil mountains too").
#[must_use]
pub fn chosen() -> Look {
    Look {
        scales: true,
        strata: true,
        field: true,
        foot: true,
        strength: [1.0; 3],
        ground: 1.0,
        any: true,
        ..Look::default()
    }
}

/// What the environment's word asks: [`chosen`] where it is unset or empty,
/// else [`look_of`] it (so `off`, which names no part, is none).
#[must_use]
pub fn look_under(word: Option<&str>) -> Option<Look> {
    match word.map(str::trim) {
        None | Some("") => Some(chosen()),
        Some(word) => look_of(Some(word)),
    }
}

/// [`look_under`] the environment's word.
#[must_use]
pub fn look() -> Option<Look> {
    look_under(std::env::var(LEVER).ok().as_deref()).map(|look| Look {
        baked: noise_baked(),
        lean: lean(),
        ..look
    })
}

/// Whether the lever is set to a word: a look that was asked for and is not
/// drawn is said in the log; the default not drawn is not.
#[must_use]
pub fn asked() -> bool {
    std::env::var(LEVER).is_ok_and(|word| !word.trim().is_empty())
}

/// **`MERCS_MOUNTAIN_LEAN=<candidate>[,<candidate>...]`: cheaper forms of
/// the look, as candidates** (world-remake-3's lane look, 2026-12-06; the
/// owner: "a cheaper look system that achieves a similar appearance at a
/// vastly reduced cost"; on the GTX 960 the look cost 3.1 ms of the world's
/// fans where sig2scn1's canyon walls fill the view). Each candidate is its
/// own function over the look's text ([`leaned`]), one guarded patch;
/// **`off`, or any word that names none, the look's text is the one it was,
/// to the byte**, and no candidate adds a binding. **Unset, on a desert
/// scene, the owner's pick** ([`DESERT_LEAN`], `baked,fewer,under,one,near:1000`:
/// his "Go with C, but with a near value of 1000" after flying build
/// `wr3-1-e3056296`, 2026-12-06) on the dressing's desert biome's scenes
/// ([`desert_scene`]); unset elsewhere, none, as before. The words (any
/// together, by a comma):
///
/// - `baked`: what the look still evaluates a pixel in plan read from the
///   ground's noise bake: the foot's wander (two live noises, eight hashes,
///   on the lowest 17 m of every wall and all the gentle ground) from the
///   bake's look layer, already fetched for `strata` and `field`.
/// - `fewer`: fewer samples where the look is dear (see [`lean_fewer`]).
/// - `under`: the mountain's own varied layers not read where the ground
///   covers them (see [`lean_under`]).
/// - `one`: the scales' rock read in the one projection the normal leans on
///   most, as `MERCS_ROCK_FORM=one` reads the steep rock (see [`lean_one`]).
/// - `trim`: the look's lines its own words make dead taken out of the
///   text (see [`lean_trim`]).
/// - `near:<metres>` (`near` alone 300): the look's dear parts eased out
///   with the fragment's distance, from three quarters of it to it, and not
///   worked out past it, by a branch round them (see [`lean_near`]).
/// - `fold`: the band's wander, the beds and the field's drift and warmth
///   worked out in one function from one fetch of the bake, and only what
///   the rock needs carried to it (see [`lean_fold`]).
///
/// `all` is the first six, `near` at 300 (not `fold`: the rows timed under
/// `all` before it stay what they were).
pub const LEAN_LEVER: &str = "MERCS_MOUNTAIN_LEAN";

/// The distance `near` eases the look out by where it carries no number,
/// metres.
pub const NEAR_METRES: f32 = 300.0;

/// Which cheaper forms the lever asks for.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lean {
    pub baked: bool,
    pub fewer: bool,
    pub under: bool,
    pub one: bool,
    pub trim: bool,
    /// `near`'s distance, metres; `None` not asked.
    pub near: Option<f32>,
    pub fold: bool,
}

impl Lean {
    /// Whether the word named a candidate.
    #[must_use]
    pub fn any(&self) -> bool {
        self.baked
            || self.fewer
            || self.under
            || self.one
            || self.trim
            || self.near.is_some()
            || self.fold
    }
}

/// What [`LEAN_LEVER`]'s word asks; none for no word, `off` or a word that
/// names no candidate.
#[must_use]
pub fn lean_of(word: Option<&str>) -> Lean {
    let mut lean = Lean::default();
    for part in word.unwrap_or("").split([',', '+', ' ']) {
        let part = part.trim().to_ascii_lowercase();
        let (name, number) = match part.split_once(':') {
            Some((name, number)) => (
                name.trim().to_owned(),
                number.trim().parse::<f32>().ok().filter(|m| m.is_finite()),
            ),
            None => (part.clone(), None),
        };
        match name.as_str() {
            "baked" => lean.baked = true,
            "fewer" => lean.fewer = true,
            "under" => lean.under = true,
            "one" => lean.one = true,
            "trim" => lean.trim = true,
            "fold" => lean.fold = true,
            "near" => lean.near = Some(number.map_or(NEAR_METRES, |m| m.clamp(20.0, 5_000.0))),
            "all" => {
                lean.baked = true;
                lean.fewer = true;
                lean.under = true;
                lean.one = true;
                lean.trim = true;
                lean.near = Some(lean.near.unwrap_or(NEAR_METRES));
            }
            _ => {}
        }
    }
    lean
}

/// **The lean where its lever is unset, on a desert scene**: `baked`,
/// `fewer`, `under`, `one` and `near:1000`, the owner's pick after flying
/// build `wr3-1-e3056296` (2026-12-06: "Go with C, but with a near value of
/// 1000"; C was the same words at `near:300`). Not `fold`: he picked C.
pub const DESERT_LEAN: Lean = Lean {
    baked: true,
    fewer: true,
    under: true,
    one: true,
    trim: false,
    near: Some(1_000.0),
    fold: false,
};

/// **The scenes that take [`DESERT_LEAN`] with the lever unset**: the
/// dressing's desert biome (`mercs_dressing::biome::Biome::Desert`), the
/// nearest definition of the desert scenes.
#[must_use]
pub fn desert_scene(scene: &str) -> bool {
    mercs_dressing::biome::for_scene(&scene.trim().to_ascii_lowercase())
        == Some(mercs_dressing::biome::Biome::Desert)
}

/// **The scenes that take the pick with no desert about them**: `lut4scn1`,
/// on the owner's word on 1:1 stills (2026-12-23), a near mound's pale stones
/// softer for it. Its remade rock cost a GTX 960 5.8 ms a frame, 3.8 so.
pub const LEAN_SCENES: [&str; 1] = ["lut4scn1"];

/// Whether `scene` takes [`DESERT_LEAN`] with the lever unset.
#[must_use]
pub fn lean_scene(scene: &str) -> bool {
    desert_scene(scene) || LEAN_SCENES.contains(&scene.trim().to_ascii_lowercase().as_str())
}

/// **What [`LEAN_LEVER`]'s word asks on `scene`**: unset or blank,
/// [`DESERT_LEAN`] on a desert scene and on [`LEAN_SCENES`], none elsewhere;
/// else [`lean_of`] the word, so `off` (or `none`, or any word that names
/// no candidate) is the look as it was, to the byte.
#[must_use]
pub fn lean_on(word: Option<&str>, scene: &str) -> Lean {
    match word.map(str::trim) {
        None | Some("") if lean_scene(scene) => DESERT_LEAN,
        _ => lean_of(word),
    }
}

/// **The scene of the flight being built**, lower case, as
/// `world_assets::for_flight` hands it ([`set_flight_scene`]); empty before
/// any flight and in the shell's examples, which build this file without
/// `world_assets` (so no scene there is a desert scene and the look is as
/// it was).
static FLIGHT_SCENE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The flight's scene told to the look ([`lean`] reads it).
pub fn set_flight_scene(scene: &str) {
    if let Ok(mut held) = FLIGHT_SCENE.lock() {
        *held = scene.trim().to_ascii_lowercase();
    }
}

/// [`lean_on`] the environment's word on the flight's scene
/// ([`set_flight_scene`]).
#[must_use]
pub fn lean() -> Lean {
    let scene = FLIGHT_SCENE.lock().map(|s| s.clone()).unwrap_or_default();
    lean_on(std::env::var(LEAN_LEVER).ok().as_deref(), &scene)
}

/// **The look's text with the cheaper forms asked for**: each candidate's
/// patch over [`patched`]'s text, in a fixed order; none asked, the text as
/// it was. A candidate whose anchor is not found once leaves the text as it
/// was (the tests find every one).
#[must_use]
pub fn leaned(text: String, lean: Lean) -> String {
    if !lean.any() {
        return text;
    }
    let mut out = text;
    if lean.baked {
        out = lean_baked(&out).unwrap_or(out);
    }
    if lean.fewer {
        out = lean_fewer(&out).unwrap_or(out);
    }
    if lean.under {
        out = lean_under(&out).unwrap_or(out);
    }
    if lean.one {
        out = lean_one(&out).unwrap_or(out);
    }
    if lean.trim {
        out = lean_trim(&out);
    }
    if let Some(metres) = lean.near {
        out = lean_near(&out, metres).unwrap_or(out);
    }
    // Last: it takes the band's function, the beds' head and the rock's beds
    // and field whole, as the candidates before it left them.
    if lean.fold {
        out = lean_fold(&out, lean).unwrap_or(out);
    }
    out
}

/// **`baked`: the look's plan noises from the bake alone.** Every noise
/// the look reads in plan comes from the ground's noise bake, and the live
/// evaluations it keeps in the text as a fallback (for the first frames,
/// before the bake is up, and outside its domain) are taken out of the
/// text: there the noises are their mean, 0.5, and the look is its plain
/// tone. So the band's and the beds' wander, the field's drift and warmth
/// and the foot's ground's breakup, patches and macro variation are one
/// fetch each and no hash; and **the foot's wander** (two noises of 23 m
/// and 71 m evaluated live on every fragment of a mountain's lowest 17 m
/// and its gentle ground, eight hashes) is the look layer's 29 m and 90 m
/// noises, fetched already for `strata` and `field`. The beds' own noises
/// along the height stay live: they are not in plan. The text is smaller
/// (the GTX 960 answers to a shader's size: memory
/// `shader-shape-moves-the-960`). Under `MERCS_MOUNTAIN_NOISE=live` the
/// look's noises are then all their mean.
fn lean_baked(text: &str) -> Option<String> {
    replaced_once(
        text,
        &[
            (
                "    var wander: f32;
    if mountain_noise_baked {
        wander = mountain_noise.y;
    } else {
        wander = blend_noise(at.xz / 9000.0, 21u);
    }
",
                "    let wander = select(0.5, mountain_noise.y, mountain_noise_baked);
",
            ),
            (
                "    var wander: f32;
    if mountain_noise_baked {
        wander = mountain_noise.x;
    } else {
        wander = blend_noise(at.xz / 2900.0, 41u);
    }
",
                "    let wander = select(0.5, mountain_noise.x, mountain_noise_baked);
",
            ),
            (
                "        var drift: f32;
        var warmth: f32;
        if mountain_noise_baked {
            drift = mountain_noise.z;
            warmth = mountain_noise.w;
        } else {
            drift = 0.6 * blend_noise(at.xz / 17300.0, 31u) + 0.4 * blend_noise(at.xz / 61000.0, 32u);
            warmth = blend_noise(at.xz / 38000.0, 33u);
        }
",
                "        let drift = select(0.5, mountain_noise.z, mountain_noise_baked);
        let warmth = select(0.5, mountain_noise.w, mountain_noise_baked);
",
            ),
            (
                "    let wander = 0.65 * blend_noise(at.xz / 2300.0, 11u) + 0.35 * blend_noise(at.xz / 7100.0, 12u);\n",
                "    // **The look's noises from the bake alone** (MERCS_MOUNTAIN_LEAN=baked).
    let wander = select(0.5, 0.65 * mountain_noise.x + 0.35 * mountain_noise.y, mountain_noise_baked);
",
            ),
            (
                "    } else {
        breakup = blend_noise(metres / 13.0, 23u) - 0.5;
        pf = 0.65 * blend_noise(metres / 230.0, 24u) + 0.35 * blend_noise(metres / 90.0, 25u);
    }
",
                "    } else {
        breakup = 0.0;
        pf = 0.5;
    }
",
            ),
            (
                "            let l1 = noise_layer(at, 1);
            v = 0.6 * l1.x + 0.4 * l1.y;
            c = l1.z;
        } else {
            v = 0.6 * blend_noise(metres / 110.0, 29u) + 0.4 * blend_noise(metres / 420.0, 30u);
            c = blend_noise(metres / 260.0, 31u);
        }
",
                "            let l1 = noise_layer(at, 1);
            v = 0.6 * l1.x + 0.4 * l1.y;
            c = l1.z;
        } else {
            v = 0.5;
            c = 0.5;
        }
",
            ),
        ],
    )
}

/// **`fewer`: one scale of the rock in place of two, and the beds' noises
/// from one row.** The split's table (2026-12-06) puts `scales` dearest
/// (taking it out of the four buys 1.42 ms on the GTX 960): its two sets of
/// the steep rock drawn again (5.3 and 23 times the repeat, three samples
/// each) are one here, the 5.3 times set, which keeps its own work (its
/// brightness near, the rock's albedo in its place far off); the 23 times
/// set's slow brightness is left to `field`'s drift. The beds' two noises
/// along the height each from one row of the lattice in place of two (two
/// hashes in place of four), their spread drawn in by 1/sqrt 2 to the two
/// rows' mean's, so the beds keep their contrast.
fn lean_fewer(text: &str) -> Option<String> {
    let mut out = replaced_once(
        text,
        &[
            (
                "        let far = mountain_rock_at(at + vec3<f32>(3100.0, 0.0, 1700.0), n, px, py, 23.0);
",
                "        // **One scale** (MERCS_MOUNTAIN_LEAN=fewer): the 23 times set not read.
",
            ),
            (
                " * mix(1.0, mountain_lum(far) / level, min(0.9 * K_SCALES, 1.0));
",
                ";
",
            ),
            (
                "    return 0.55 * blend_noise(vec2<f32>(h / 260.0, 0.5), 22u) + 0.45 * blend_noise(vec2<f32>(h / 900.0, 7.5), 23u);
",
                "    return 0.55 * mountain_line(h / 260.0, 22u) + 0.45 * mountain_line(h / 900.0, 23u);
",
            ),
        ],
    )?;
    out.push_str(
        "
// **The beds' noise from one row** (MERCS_MOUNTAIN_LEAN=fewer): a value
// noise along a line from one row of the lattice, two hashes, its spread
// drawn in to that of two rows' mean.
fn mountain_line(x: f32, salt: u32) -> f32 {
    let f = floor(x);
    let t = x - f;
    let s = t * t * (3.0 - 2.0 * t);
    let i = i32(f);
    let v = mix(blend_hash(i, 0, salt), blend_hash(i + 1, 0, salt), s);
    return 0.5 + (v - 0.5) * 0.70711;
}
",
    );
    Some(out)
}

/// **`under`: the mountain's own varied layers not read under the ground.**
/// Under the default look (`ground:1` and `any`, no `fade`) the ground's
/// share of a mountain's fragment is all the steep rock leaves
/// (`mountain_shelf`), so the mountain's own layers, which M9's variety
/// works out first on every fragment the rock leaves any of (ten samples
/// and more), reach the colour only through what the foot's blend leaves of
/// them: nothing where the rock is none (the albedo and ORM replaced, the
/// normal laid about the slope), at most a quarter of the albedo where the
/// rock is half. There they are read as the material's one tile (three
/// samples, as a face without the variety) and the variety's ridge rock is
/// kept (the sheets' field and the breakup, `mountain_ridge_rock`), so the
/// rock still crowns the ridges. Where the lever's words let the mountain's
/// own material show (no `foot`, `ground` under 1, a `fade`, or a soil
/// mountain without `any`) nothing changes.
fn lean_under(text: &str) -> Option<String> {
    let mut out = replaced_once(
        text,
        &[
            (
                "    let varied = paired && sheet_word == 1u && material.variety.x > 0.5 && covered < 1.0 && (PROBE & 256u) == 0u;
",
                "    // **The mountain's own layers not read under the ground** (MERCS_MOUNTAIN_LEAN=under).
    let varied_here = paired && sheet_word == 1u && material.variety.x > 0.5 && covered < 1.0 && (PROBE & 256u) == 0u;
    let under = varied_here && mountain_under(draws[in.ids.y].gate.w);
    let varied = varied_here && !under;
",
            ),
            (
                "    if !varied && paired && material.blend.x > 0.5 && covered < 1.0 {
",
                "    if !varied && !under && paired && material.blend.x > 0.5 && covered < 1.0 {
",
            ),
            (
                "        weight = max(weight, variety_rock);
    }
",
                "        weight = max(weight, variety_rock);
    }
    if under {
        weight = max(weight, mountain_ridge_rock(p));
    }
",
            ),
        ],
    )?;
    out.push_str(
        "
// **Whether the ground covers what the rock leaves of this mountain** (the
// foot's ground at any height, `mountain_shelf` whole): the mountain's own
// layers are then read as its one tile (MERCS_MOUNTAIN_LEAN=under).
fn mountain_under(word: u32) -> bool {
    return M_FOOT && K_GROUND >= 1.0 && K_FADE <= 0.0 && (word & 512u) != 0u && (M_ANY || material.slope.z > 0.5);
}
// M9's ridge rock (`variety_layers_with`'s `rock`) alone: the sheets' field's
// ridge broken by the 13 m breakup; nothing to read where the ridge cannot
// reach the rock's edge whatever the breakup.
fn mountain_ridge_rock(p: vec3<f32>) -> f32 {
    let uv = frame.blend_origin.xy + p.xz / BLEND_DOMAIN;
    let field = sheet_field(uv);
    let ridge = smoothstep(0.35, 0.9, field.b * 2.0 - 1.0) * field.a;
    if ridge <= 0.2 || material.variety.z <= 0.0 {
        return 0.0;
    }
    var baked: bool;
    if GROUND_NOISE_PACKED {
        baked = noise_marked(uv, 1).w > 0.5;
    } else {
        baked = noise_baked(uv);
    }
    // The breakup from the bake alone: its mean where the bake does not answer.
    var breakup = 0.0;
    if baked {
        breakup = noise_breakup(uv) - 0.5;
    }
    return clamp(0.75 * smoothstep(0.45, 0.95, ridge + 0.5 * breakup) * material.variety.z, 0.0, 1.0);
}
",
    );
    Some(out)
}

/// **`one`: the scales' rock in one projection.** The scales' set (or
/// sets, without `fewer`) of the steep rock drawn again is read in the
/// projection the turned normal leans on most, one sample in place of three,
/// as `MERCS_ROCK_FORM=one` (the default since the owner's word of
/// 2026-12-04, "no seam seen" on sig2's cliffs) reads the rock itself.
fn lean_one(text: &str) -> Option<String> {
    replaced_once(
        text,
        &[(
            "    let raw = pow(abs(m), vec3<f32>(4.0));
    let w = raw / max(dot(raw, vec3<f32>(1.0)), 0.00001);
    return textureSampleGrad(slope_albedo, material_sampler, q.zy, dx.zy, dy.zy).rgb * w.x
         + textureSampleGrad(slope_albedo, material_sampler, q.xz, dx.xz, dy.xz).rgb * w.y
         + textureSampleGrad(slope_albedo, material_sampler, q.xy, dx.xy, dy.xy).rgb * w.z;
",
            "    // **One projection** (MERCS_MOUNTAIN_LEAN=one), as MERCS_ROCK_FORM=one reads the rock.
    let a = abs(m);
    let on_x = a.x >= a.y && a.x >= a.z;
    let on_y = !on_x && a.y >= a.z;
    let uv = select(select(q.xy, q.xz, on_y), q.zy, on_x);
    let gx = select(select(dx.xy, dx.xz, on_y), dx.zy, on_x);
    let gy = select(select(dy.xy, dy.xz, on_y), dy.zy, on_x);
    return textureSampleGrad(slope_albedo, material_sampler, uv, gx, gy).rgb;
",
        )],
    )
}

/// **`trim`: the lines the look's own words make dead, out of the text.**
/// The look's text keeps every word's lines behind constants (`K_TURF`,
/// `K_FADE`, `M_LIT`, `M_ANY`, `K_HIGH`, `M_GROUND`); with the default's
/// words most of them can never run, and on the GTX 960 lines that never
/// run still cost (memory `a-false-constant-still-costs`: 0.2 to 0.8 ms for
/// the look's two trims behind a false constant). Each trim is made only
/// where the text's constant says its lines are dead: no turf (`K_TURF`
/// 0), no fade (`K_FADE` 0), the foot lit (`M_LIT`, its flat light out),
/// `any` (the grass test out), the foot's height
/// as built (`K_HIGH` 1), the ground's tone (`M_GROUND`). The pixels are the
/// look's own.
fn lean_trim(text: &str) -> String {
    let has = |line: &str| text.contains(line);
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    if has("const K_TURF: f32 = 0.0;") {
        pairs.push((
            "    let turf = K_TURF * mountain_shelf(mountain_at(p).y, rock, false) * (1.0 - mountain_foot);
    if mountain_foot <= 0.0 && turf <= 0.0 {
        return lit;
    }
    let moist = foliage_moisture(p);
    var out = lit;
    if mountain_foot > 0.0 {
        let cover = foliage_cover(p, px, py, moist);
        out = mix(lit, foliage_char(foliage_ground(lit, cover.x, d, moist), cover.y), mountain_foot);
    }
    if turf > 0.0 {
        let mean = textureSampleLevel(foot_albedo, material_sampler, vec2<f32>(0.5), 16.0).rgb;
        let grass = foliage_ground(mean, 1.0, FOLIAGE_FAR.y, moist) * max(light, vec3<f32>(0.02));
        out = mix(out, grass * (mountain_lum(out) / max(mountain_lum(grass), 0.02)), turf);
    }
    return out;
",
            "    // (MERCS_MOUNTAIN_LEAN=trim: no turf.)
    if mountain_foot <= 0.0 {
        return lit;
    }
    let moist = foliage_moisture(p);
    let cover = foliage_cover(p, px, py, moist);
    return mix(lit, foliage_char(foliage_ground(lit, cover.x, d, moist), cover.y), mountain_foot);
",
        ));
    }
    if has("const K_FADE: f32 = 0.0;") {
        pairs.push((
            "    if fades && K_FADE > 0.0 {
        share *= 1.0 - smoothstep(0.25 * K_FADE, K_FADE, height);
    }
",
            "",
        ));
    }
    if has("const M_ANY: bool = true;") {
        pairs.push((
            "    if !M_ANY && material.slope.z < 0.5 {
        return 0.0;
    }
    var share = 1.0 - rock;
",
            "    var share = 1.0 - rock;
",
        ));
    }
    if has("const K_HIGH: f32 = 1.0;") {
        pairs.push((
            "    let reach = SHEET_FOOT * select(1.0, K_HIGH, M_ANY || material.slope.z > 0.5);\n",
            "    let reach = SHEET_FOOT;\n",
        ));
    }
    if has("const M_GROUND: bool = true;") {
        pairs.push((
            "    if !M_GROUND || material.variety.x < 0.5 {\n",
            "    if material.variety.x < 0.5 {\n",
        ));
    }
    if has("const M_LIT: bool = true;") {
        pairs.push((
            "    } else {
        out.orm = mix(orm, vec3<f32>(1.0, 0.9, 0.0), max(g, 0.6 * skirt));
        out.normal = normalize(mix(bumped, vec3<f32>(0.0, 1.0, 0.0), 0.8 * foot));
    }
",
            "    }
",
        ));
    }
    // Each trim alone: one whose lines are not there (another candidate took
    // them) is left out, the others made.
    let mut out = text.to_owned();
    for pair in pairs {
        if let Some(next) = replaced_once(&out, &[pair]) {
            out = next;
        }
    }
    out
}

/// **`near:<metres>`: the dear parts eased out with distance.** The scales'
/// samples, the beds' hashes and the field's shape (the sheets' field, four
/// reads) are worked out only on a fragment nearer the eye than `metres`,
/// inside a branch on its distance, and eased from all of them at three
/// quarters of it to none at it. What the look reads from the bake (the
/// band's wander, the field's drift and warmth), the summits' bare rock and
/// the foot are kept at any distance: they cost a fetch or nothing.
fn lean_near(text: &str, metres: f32) -> Option<String> {
    let far = metres * 100.0;
    let ease = format!(
        "
// **The look's dear parts eased out with distance** (MERCS_MOUNTAIN_LEAN=near):
// 1 to three quarters of `MOUNTAIN_NEAR` from the eye (world units), 0 at it.
const MOUNTAIN_NEAR: f32 = {far:?};
fn mountain_near(p: vec3<f32>) -> f32 {{
    return 1.0 - smoothstep(0.75 * MOUNTAIN_NEAR, MOUNTAIN_NEAR, length(p));
}}
"
    );
    let mut out = replaced_once(
        text,
        &[
            (
                "    if M_STRATA {
        mountain_bed = mountain_beds(at);
        push += K_STRATA * ((mountain_bed - 0.5) * -12.0 - 10.0 * smoothstep(4000.0, 12000.0, at.y));
    }
    if M_FIELD {
        mountain_form = mountain_shape(p);
        let shape = mountain_form;
        push += K_FIELD * (10.0 * shape.y - 10.0 * shape.x);
    }
",
                "    let near = mountain_near(p);
    if M_STRATA {
        if near > 0.0 {
            mountain_bed = mountain_beds(at);
            push += near * K_STRATA * (mountain_bed - 0.5) * -12.0;
        }
        push -= K_STRATA * 10.0 * smoothstep(4000.0, 12000.0, at.y);
    }
    if M_FIELD && near > 0.0 {
        mountain_form = mountain_shape(p);
        let shape = mountain_form;
        push += near * K_FIELD * (10.0 * shape.y - 10.0 * shape.x);
    }
",
            ),
            (
                "    let at = mountain_at(p);
    var tint = 1.0;
    if M_SCALES {
        let mean",
                "    let at = mountain_at(p);
    var tint = 1.0;
    let near = mountain_near(p);
    if M_SCALES && near > 0.0 {
        let albedo_far = s.albedo;
        let mean",
            ),
            (
                "    }
    if M_STRATA {
        let beds = mountain_bed;
",
                "        tint = mix(1.0, tint, near);
        s.albedo = mix(albedo_far, s.albedo, near);
    }
    if M_STRATA {
        let beds = mountain_bed;
",
            ),
            (
                "        let beds = mountain_bed;
        tint *= 1.0 + K_STRATA * (0.4 * beds - 0.2);
        s.albedo = mix(s.albedo, vec3<f32>(mountain_lum(s.albedo)), min(0.35 * K_STRATA, 1.0) * smoothstep(0.55, 0.8, beds));
",
                "        let beds = mountain_bed;
        tint *= 1.0 + near * K_STRATA * (0.4 * beds - 0.2);
        s.albedo = mix(s.albedo, vec3<f32>(mountain_lum(s.albedo)), near * min(0.35 * K_STRATA, 1.0) * smoothstep(0.55, 0.8, beds));
",
            ),
            (
                "        let shape = mountain_form;
        tint *= max(",
                "        let shape = mountain_form * near;
        tint *= max(",
            ),
        ],
    )?;
    out.push_str(&ease);
    Some(out)
}

/// **`fold`: the look's slow terms in one function, from one fetch of the
/// bake** (world-remake-3's lane look2). The look works its slow terms out in
/// the steep weight (`mountain_slope_weight`, early in the fragment) and
/// reads them in the rock (`mountain_rock`, after M9's variety and the steep
/// rock's own samples): the bake's look layer (four channels), whether the
/// bake answered, the bed and the field's shape (two), six values and a flag
/// carried across the dearest part of the shader, and the weight's text
/// asked for them at two places (a face that looks down, and the band). Here
/// `mountain_fold` works them out once, at one call: one fetch of the look
/// layer (the bake's mark, a second fetch of another layer, not read: a texel
/// of the look layer that is not all zero says the bake is up, which a bake
/// made empty until it is ready says as the mark does, and the domain's test
/// is the mark's own), the band's push, the beds and the field's shape as
/// the default works them out, and only what the rock needs is carried on:
/// its tint from the beds and the field, its grey and its warmth, three
/// values (and, under `baked`, the foot's wander, one, in place of the look
/// layer's two and the flag). The pattern is the default's: the same noises,
/// the same beds, the same band; the products are taken in another order.
/// With `baked` the live fallback is out of the text (the noises are their
/// mean, 0.5, where the bake does not answer); with `fewer` the beds' line is
/// `fewer`'s; with `near` the beds and the field's shape are worked out only
/// near, as `near` eases them.
fn lean_fold(text: &str, lean: Lean) -> Option<String> {
    let near = lean.near.is_some();
    // The band's function whole: one call of the fold, at either path.
    let mut out = spliced(
        text,
        "fn mountain_slope_weight(n: vec3<f32>, word: u32, p: vec3<f32>) -> f32 {\n",
        "\n}\n",
        FOLD_WEIGHT,
    )?;
    // The beds take their wander from the fold's fetch; their line along the
    // height (the default's or `fewer`'s) is kept.
    out = spliced(
        &out,
        "fn mountain_beds(at: vec3<f32>) -> f32 {\n",
        "    let h = at.y",
        "fn mountain_beds(at: vec3<f32>, wander: f32) -> f32 {\n    let h = at.y",
    )?;
    // The fetch the fold takes in its place, never called now.
    out = spliced(
        &out,
        "// The slow noises at `at` from the bake, where it answers (M_BAKED).\nfn mountain_noise_at(",
        "\n}\n",
        "",
    )?;
    // The rock's beds and field: what the fold left it.
    out = spliced(
        &out,
        "    if M_STRATA {\n        let beds = mountain_bed;\n",
        "    s.albedo = clamp(s.albedo * clamp(tint, 0.5, 1.7)",
        &format!("{FOLD_ROCK}    s.albedo = clamp(s.albedo * clamp(tint, 0.5, 1.7)"),
    )?;
    // Under `baked` the foot's wander is the fold's, one value.
    if lean.baked {
        out = replaced_once(
            &out,
            &[(
                "    let wander = select(0.5, 0.65 * mountain_noise.x + 0.35 * mountain_noise.y, mountain_noise_baked);\n",
                "    // The foot's wander as `mountain_fold` left it (MERCS_MOUNTAIN_LEAN=fold).\n    let wander = mountain_wander;\n",
            )],
        )?;
    }
    let (strata, field) = if near {
        (FOLD_STRATA_NEAR, FOLD_FIELD_NEAR)
    } else {
        (FOLD_STRATA, FOLD_FIELD)
    };
    out.push_str(
        &FOLD
            .replace("{look_layer}", &super::ground_noise::LOOK_LAYER.to_string())
            .replace("{answers}", if lean.baked { "" } else { FOLD_LIVE })
            .replace("{near}", if near { "    let near = mountain_near(p);\n" } else { "" })
            .replace("{strata}", strata)
            .replace("{field}", field)
            .replace(
                "{wander_decl}",
                if lean.baked {
                    "// The foot's wander (MERCS_MOUNTAIN_LEAN=baked): the look layer's 29 m and 90 m noises.\nvar<private> mountain_wander: f32 = 0.5;\n"
                } else {
                    ""
                },
            )
            .replace(
                "{wander_set}",
                if lean.baked {
                    "    mountain_wander = 0.65 * noise.x + 0.35 * noise.y;\n"
                } else {
                    ""
                },
            ),
    );
    Some(out)
}

/// `fold`'s steep weight: the default's, its slow terms from `mountain_fold`
/// at one call.
const FOLD_WEIGHT: &str = "fn mountain_slope_weight(n: vec3<f32>, word: u32, p: vec3<f32>) -> f32 {
    // (MERCS_MOUNTAIN_LEAN=fold: the slow terms from `mountain_fold`, one call
    // for a face that looks down, rock all over, and for the band.)
    let mountain = (word & 512u) != 0u;
    let down = mountain && n.y < LOOKS_DOWN;
    if !down && (!mountain || !(M_STRATA || M_FIELD) || material.slope.w < 0.5) {
        return sheet_slope_weight(n, word);
    }
    var push = 0.0;
    if M_STRATA || M_FIELD {
        push = mountain_fold(p);
    }
    if down {
        return 1.0;
    }
    let lo = 1.0 - cos(radians(clamp(20.0 + push, 3.0, 60.0)));
    let hi = 1.0 - cos(radians(clamp(36.0 + push, 8.0, 75.0)));
    return smoothstep(lo, hi, 1.0 - abs(n.y));
}
";

/// `fold`'s lines in the rock: the beds' and the field's tone as the fold
/// left them, in the default's order (the tint, the beds' grey, the warmth).
const FOLD_ROCK: &str = "    // **The beds' and the field's tone as `mountain_fold` left them** (MERCS_MOUNTAIN_LEAN=fold).
    if M_STRATA || M_FIELD {
        tint *= mountain_tint;
    }
    if M_STRATA {
        s.albedo = mix(s.albedo, vec3<f32>(mountain_lum(s.albedo)), mountain_grey);
    }
    if M_FIELD {
        s.albedo *= max(vec3<f32>(1.0) + K_FIELD * (mix(vec3<f32>(0.94, 1.0, 1.07), vec3<f32>(1.08, 1.0, 0.9), mountain_warm) - vec3<f32>(1.0)), vec3<f32>(0.0));
    }
";

/// `fold`'s function, its placeholders filled by [`lean_fold`].
const FOLD: &str = "
// **The look's slow terms folded** (MERCS_MOUNTAIN_LEAN=fold): the band's
// wander, the beds and the field's drift, warmth and shape worked out here
// once a fragment, from one fetch of the bake's look layer, and only what the
// rock needs carried to it: its tint from the beds and the field, the beds'
// grey and the field's warmth. A texel of the look layer that is not all zero
// says the bake is up (it is made empty until it is ready); the domain's test
// is the mark's. Returns the band's push, degrees.
var<private> mountain_tint: f32 = 1.0;
var<private> mountain_grey: f32 = 0.0;
var<private> mountain_warm: f32 = 0.0;
{wander_decl}fn mountain_fold(p: vec3<f32>) -> f32 {
    let at = mountain_at(p);
    var noise = vec4<f32>(0.5);
    var answers = false;
    if M_BAKED && GROUND_NOISE_BAKED {
        let uv = at.xz / BLEND_DOMAIN;
        let margin = 1.0 / GROUND_NOISE_SIDE;
        let look = noise_layer(uv, {look_layer});
        answers = all(uv >= vec2<f32>(margin)) && all(uv <= vec2<f32>(1.0 - margin)) && any(look != vec4<f32>(0.0));
        noise = select(noise, look, answers);
    }
{answers}    var push = (noise.x - 0.5) * 14.0;
    var tint = 1.0;
{near}    if M_STRATA {
{strata}    }
    if M_FIELD {
{field}    }
    mountain_tint = tint;
{wander_set}    return push;
}
";

/// The fold's live noises where the bake does not answer, as the default
/// evaluates them (not under `baked`).
const FOLD_LIVE: &str = "    if !answers {
        noise = vec4<f32>(
            blend_noise(at.xz / 2900.0, 41u),
            blend_noise(at.xz / 9000.0, 21u),
            0.6 * blend_noise(at.xz / 17300.0, 31u) + 0.4 * blend_noise(at.xz / 61000.0, 32u),
            blend_noise(at.xz / 38000.0, 33u)
        );
    }
";

const FOLD_STRATA: &str = "        let bed = mountain_beds(at, noise.y);
        push += K_STRATA * ((bed - 0.5) * -12.0 - 10.0 * smoothstep(4000.0, 12000.0, at.y));
        tint = 1.0 + K_STRATA * (0.4 * bed - 0.2);
        mountain_grey = min(0.35 * K_STRATA, 1.0) * smoothstep(0.55, 0.8, bed);
";

const FOLD_STRATA_NEAR: &str = "        if near > 0.0 {
            let bed = mountain_beds(at, noise.y);
            push += near * K_STRATA * (bed - 0.5) * -12.0;
            tint = 1.0 + near * K_STRATA * (0.4 * bed - 0.2);
            mountain_grey = near * min(0.35 * K_STRATA, 1.0) * smoothstep(0.55, 0.8, bed);
        }
        push -= K_STRATA * 10.0 * smoothstep(4000.0, 12000.0, at.y);
";

const FOLD_FIELD: &str = "        let shape = mountain_shape(p);
        push += K_FIELD * (10.0 * shape.y - 10.0 * shape.x);
        tint *= max(1.0 + K_FIELD * ((0.78 + 0.44 * noise.z) * (1.0 + 0.18 * shape.x - 0.22 * shape.y) - 1.0), 0.0);
        mountain_warm = smoothstep(0.3, 0.7, noise.w);
";

const FOLD_FIELD_NEAR: &str = "        var shape = vec2<f32>(0.0);
        if near > 0.0 {
            shape = near * mountain_shape(p);
        }
        push += K_FIELD * (10.0 * shape.y - 10.0 * shape.x);
        tint *= max(1.0 + K_FIELD * ((0.78 + 0.44 * noise.z) * (1.0 + 0.18 * shape.x - 0.22 * shape.y) - 1.0), 0.0);
        mountain_warm = smoothstep(0.3, 0.7, noise.w);
";

/// `text` with the span from `start` (found exactly once) to the first
/// `end` after it, both included, put as `with`; `None` where `start` is not
/// found once or no `end` follows it.
fn spliced(text: &str, start: &str, end: &str, with: &str) -> Option<String> {
    if text.matches(start).count() != 1 {
        return None;
    }
    let from = text.find(start)?;
    let to = from + start.len() + text[from + start.len()..].find(end)? + end.len();
    Some(format!("{}{with}{}", &text[..from], &text[to..]))
}

/// `text` with each `(from, to)` replaced, where every `from` is found
/// exactly once; `None` (nothing replaced) otherwise.
fn replaced_once(text: &str, pairs: &[(&str, &str)]) -> Option<String> {
    let mut out = text.to_owned();
    for (from, to) in pairs {
        if out.matches(from).count() != 1 {
            return None;
        }
        out = out.replacen(from, to, 1);
    }
    Some(out)
}

/// The world group's entries more: the floor's albedo (binding 9) and
/// the albedo of its family's variant (binding 10), which the relief ground
/// draws in patches (M8's variety) and the foot must too, or the foot is
/// the floor's tile beside ground of another tone; and, where the foot is
/// `lit`, the floor's normal (11), its ORM (12) and its variant's surface
/// (13), by which the relief ground is lit.
#[must_use]
pub fn entries(lit: bool) -> Vec<wgpu::BindGroupLayoutEntry> {
    (9..if lit { 14 } else { 11 })
        .map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        })
        .collect()
}

/// [`entries`]' resources, in [`FootViews`]' order.
#[must_use]
pub fn bindings(views: &FootViews, lit: bool) -> Vec<wgpu::BindGroupEntry<'_>> {
    views
        .iter()
        .take(if lit { 5 } else { 2 })
        .zip(9..)
        .map(|(view, binding)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        })
        .collect()
}

/// What stands in the cover-patched text for what, and how often each must
/// be found.
const ANCHORS: [(&str, &str, usize); 5] = [
    (
        "        let surface = slope_surface(p, n, px, py);\n",
        "        let surface = mountain_rock(p, n, px, py, in.about.w, draws[in.ids.y].gate.w);\n",
        1,
    ),
    // The steep weight is worked out once a fragment (`covered`) and read
    // again where the rock is laid: the world's text asks for it at both
    // lines, of the same normal and place, and on a mountain each asking is
    // a wander, the beds and the field's shape (ADR 0219).
    (
        "    let covered = sheet_slope_weight(chosen_by, draws[in.ids.y].gate.w);\n",
        "    let covered = mountain_slope_weight(chosen_by, draws[in.ids.y].gate.w, p);\n",
        1,
    ),
    (
        "    var weight = select(0.0, sheet_slope_weight(chosen_by, draws[in.ids.y].gate.w), paired);\n",
        "    var weight = select(0.0, covered, paired);\n",
        1,
    ),
    (
        "        glow *= 1.0 - weight;\n    }\n    let ambient = frame.light.w;\n",
        "        glow *= 1.0 - weight;\n    }\n    if M_FOOT && (draws[in.ids.y].gate.w & 512u) != 0u {\n        let foot = mountain_foot_of(p, n, px, py, albedo.rgb, orm, bumped, base_uv, base_x, base_y, weight);\n        albedo = vec4<f32>(foot.albedo, albedo.a);\n        orm = foot.orm;\n        bumped = foot.normal;\n    }\n    let ambient = frame.light.w;\n",
        1,
    ),
    (
        "vec4<f32>(sheet_cover_lit(lit, held,",
        "vec4<f32>(mountain_cover_lit(lit, held,",
        1,
    ),
];

/// **The cover-patched shader with the candidates' lines**: `None` where an
/// anchor is not found as often as it must be (the text is then left as it
/// was).
/// `lit`: whether the floor's normal, ORM and variant surface are bound
/// (bindings 11 to 13, [`lit_on`] and not the word `flat`).
#[must_use]
pub fn patched(source: &str, look: Look, lit: bool) -> Option<String> {
    let mut out = source.to_owned();
    for (from, to, count) in ANCHORS {
        if out.matches(from).count() != count {
            return None;
        }
        out = out.replace(from, to);
    }
    out.push_str(
        &BLOCK
            .replace("{scales}", &look.scales.to_string())
            .replace("{strata}", &look.strata.to_string())
            .replace("{field}", &look.field.to_string())
            .replace("{foot}", &look.foot.to_string())
            .replace("{ground}", &(!look.plain).to_string())
            .replace("{lit}", &lit.to_string())
            .replace("{lit_maps}", if lit { LIT_MAPS } else { "" })
            .replace("{lit_base}", if lit { LIT_BASE } else { "" })
            .replace("{lit_variant}", if lit { LIT_VARIANT } else { "" })
            .replace("{k_scales}", &format!("{:?}", look.strength[0]))
            .replace("{k_strata}", &format!("{:?}", look.strength[1]))
            .replace("{k_field}", &format!("{:?}", look.strength[2]))
            .replace("{k_turf}", &format!("{:?}", look.turf))
            .replace("{k_ground}", &format!("{:?}", look.ground))
            .replace("{k_fade}", &format!("{:?}", look.fade * 100.0))
            .replace("{k_high}", &format!("{:?}", look.high))
            .replace("{any}", &look.any.to_string())
            .replace("{baked}", &look.baked.to_string())
            .replace("{look_layer}", &super::ground_noise::LOOK_LAYER.to_string()),
    );
    Some(leaned(out, look.lean))
}

/// The lit foot's three maps, declared only where they are bound: a
/// binding the layout does not hold may not be named by the stage.
const LIT_MAPS: &str = "@group(0) @binding(11) var foot_normal: texture_2d<f32>;
@group(0) @binding(12) var foot_orm: texture_2d<f32>;
@group(0) @binding(13) var foot_surface: texture_2d<f32>;
";

/// The floor's own normal and ORM at the foot's mapping (`variety_layers_with`,
/// the layer as it is drawn with the variants off).
const LIT_BASE: &str = "    out.bump = textureSampleGrad(foot_normal, material_sampler, uv, gx, gy).xyz * 2.0 - vec3<f32>(1.0);
    out.orm = textureSampleGrad(foot_orm, material_sampler, uv, gx, gy).rgb;
";

/// The variant's surface where the variant lies, as `variety_tap_b` reads it.
const LIT_VARIANT: &str = "        let s = textureSampleGrad(foot_surface, material_sampler, uv + vec2<f32>(0.37, 0.61), gx, gy);
        let nxy = s.xy * 2.0 - vec2<f32>(1.0);
        b_bump = vec3<f32>(nxy, sqrt(max(1.0 - dot(nxy, nxy), 0.0)));
        b_orm = vec3<f32>(s.w, s.z, 0.0);
";

const BLOCK: &str = "
// **The mountains' look** (lane mountain-materials, `mountain_look.rs`;
// candidates behind MERCS_MOUNTAIN_LOOK). A mountain is a remade sheet whose
// image is not the floor's: the word's bit 9 (512).
@group(0) @binding(9) var foot_albedo: texture_2d<f32>;
@group(0) @binding(10) var foot_variant: texture_2d<f32>;
{lit_maps}const M_SCALES: bool = {scales};
const M_STRATA: bool = {strata};
const M_FIELD: bool = {field};
const M_FOOT: bool = {foot};
// The foot's ground in the relief ground's tone (false under `plain`).
const M_GROUND: bool = {ground};
// The foot's ground lit through the floor's own normal and ORM (false where
// the device has no room for them, and under `flat`).
const M_LIT: bool = {lit};
// The parts' strengths (the lever's `<part>:<number>`), 1 as first built.
const K_SCALES: f32 = {k_scales};
const K_STRATA: f32 = {k_strata};
const K_FIELD: f32 = {k_field};
// **A grass mountain's turf and the ground's grass** (the words `turf`,
// `ground`, `fade`, `high`): how far the turf's colour is taken to the hue
// of the ground's cover; the share of the gentle ground drawn as the ground
// itself; the height (world units, 0 none) by which that share has faded to
// the mountain's own turf; what the foot's height is multiplied by.
const K_TURF: f32 = {k_turf};
const K_GROUND: f32 = {k_ground};
const K_FADE: f32 = {k_fade};
const K_HIGH: f32 = {k_high};
// The grass words on every mountain, whatever its own material (`any`).
const M_ANY: bool = {any};
// **The slow noises from the bake** (MERCS_MOUNTAIN_NOISE=baked): x the
// steep band's 29 m wander, y the beds' 90 m wander, z the field's drift,
// w its warmth, read once a fragment from the ground's noise bake (layer 3)
// where it answers; `mountain_noise_baked` says whether it did.
const M_BAKED: bool = {baked};
var<private> mountain_noise: vec4<f32>;
var<private> mountain_noise_baked: bool;
// The ground's share at this fragment's foot, for the foliage's layer.
var<private> mountain_foot: f32;
// The beds and the field's shape at this fragment, as `mountain_slope_weight`
// worked them out, for `mountain_rock` (ADR 0219: once a fragment, not
// thrice). The weight is asked for before the rock on every mountain's
// fragment that reaches the rock.
var<private> mountain_bed: f32;
var<private> mountain_form: vec2<f32>;
// A normal's y under which a face looks down. No mountain made as one
// height over each point has such a face; a bore's walls lean in by 1.8
// degrees (-0.031) and its headwall out by 1 (-0.017).
const LOOKS_DOWN: f32 = -0.004;

// The fragment's place on the blend's domain (world units from its corner,
// reduced on the CPU in f64) and its height above the floor's plane.
fn mountain_at(p: vec3<f32>) -> vec3<f32> {
    let xz = frame.blend_origin.xy * BLEND_DOMAIN + p.xz;
    return vec3<f32>(xz.x, p.y + frame.sheet_cover[1].x, xz.y);
}

fn mountain_lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

// The steep rock's albedo again at `scale` times its repeat, turned about
// the vertical (3-4-5), by the same three projections.
fn mountain_rock_at(at: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>, scale: f32) -> vec3<f32> {
    let s = frame.slope_origin.w / scale;
    let q = vec3<f32>(BLEND_TURN * at.xz, at.y).xzy * s;
    let dx = vec3<f32>(BLEND_TURN * px.xz, px.y).xzy * s;
    let dy = vec3<f32>(BLEND_TURN * py.xz, py.y).xzy * s;
    let m = vec3<f32>(BLEND_TURN * n.xz, n.y).xzy;
    let raw = pow(abs(m), vec3<f32>(4.0));
    let w = raw / max(dot(raw, vec3<f32>(1.0)), 0.00001);
    return textureSampleGrad(slope_albedo, material_sampler, q.zy, dx.zy, dy.zy).rgb * w.x
         + textureSampleGrad(slope_albedo, material_sampler, q.xz, dx.xz, dy.xz).rgb * w.y
         + textureSampleGrad(slope_albedo, material_sampler, q.xy, dx.xy, dy.xy).rgb * w.z;
}

// The slow noises at `at` from the bake, where it answers (M_BAKED).
fn mountain_noise_at(at: vec3<f32>) {
    if M_BAKED {
        let uv = at.xz / BLEND_DOMAIN;
        if noise_baked(uv) {
            mountain_noise = noise_layer(uv, {look_layer});
            mountain_noise_baked = true;
        }
    }
}

// The beds by height, 0 a soft bed to 1 a hard one: 2.6 m and 9 m thick,
// tilted a few degrees and wandering over 90 m.
fn mountain_beds(at: vec3<f32>) -> f32 {
    var wander: f32;
    if mountain_noise_baked {
        wander = mountain_noise.y;
    } else {
        wander = blend_noise(at.xz / 9000.0, 21u);
    }
    let h = at.y + (wander - 0.5) * 1400.0 + at.x * 0.06 + at.z * 0.035;
    return 0.55 * blend_noise(vec2<f32>(h / 260.0, 0.5), 22u) + 0.45 * blend_noise(vec2<f32>(h / 900.0, 7.5), 23u);
}

// The sheets' own field's curvature at `p` (M9): x a ridge, y a trough.
fn mountain_shape(p: vec3<f32>) -> vec2<f32> {
    if material.variety.x < 0.5 {
        return vec2<f32>(0.0);
    }
    let f = sheet_field(frame.blend_origin.xy + p.xz / BLEND_DOMAIN);
    return vec2<f32>(smoothstep(0.55, 0.8, f.z), 1.0 - smoothstep(0.2, 0.45, f.z));
}

// The steep weight on a mountain: the sheet's own under `scales` and `foot`
// alone; under `strata` or `field` a band about 20 to 36 degrees pushed by
// a 29 m wander, by the beds and the height, by the ridges and troughs.
fn mountain_slope_weight(n: vec3<f32>, word: u32, p: vec3<f32>) -> f32 {
    // A face that looks down is a roof or a wall leaning over (a bore's, its
    // headwall's): rock all over. Read by its slope alone a roof's crown is
    // level ground, and drew as soil.
    if (word & 512u) != 0u && n.y < LOOKS_DOWN {
        // The rock still reads the beds and the shape there.
        if M_STRATA || M_FIELD {
            mountain_noise_at(mountain_at(p));
        }
        if M_STRATA {
            mountain_bed = mountain_beds(mountain_at(p));
        }
        if M_FIELD {
            mountain_form = mountain_shape(p);
        }
        return 1.0;
    }
    let own = sheet_slope_weight(n, word);
    if (word & 512u) == 0u || !(M_STRATA || M_FIELD) || material.slope.w < 0.5 {
        return own;
    }
    let at = mountain_at(p);
    mountain_noise_at(at);
    var wander: f32;
    if mountain_noise_baked {
        wander = mountain_noise.x;
    } else {
        wander = blend_noise(at.xz / 2900.0, 41u);
    }
    var push = (wander - 0.5) * 14.0;
    if M_STRATA {
        mountain_bed = mountain_beds(at);
        push += K_STRATA * ((mountain_bed - 0.5) * -12.0 - 10.0 * smoothstep(4000.0, 12000.0, at.y));
    }
    if M_FIELD {
        mountain_form = mountain_shape(p);
        let shape = mountain_form;
        push += K_FIELD * (10.0 * shape.y - 10.0 * shape.x);
    }
    let lo = 1.0 - cos(radians(clamp(20.0 + push, 3.0, 60.0)));
    let hi = 1.0 - cos(radians(clamp(36.0 + push, 8.0, 75.0)));
    return smoothstep(lo, hi, 1.0 - abs(n.y));
}

// The steep rock of a mountain: `slope_surface`'s, its albedo through the
// candidates.
fn mountain_rock(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>, d: f32, word: u32) -> SlopeSurface {
    var s = slope_surface(p, n, px, py);
    if (word & 512u) == 0u {
        return s;
    }
    let at = mountain_at(p);
    var tint = 1.0;
    if M_SCALES {
        let mean = textureSampleLevel(slope_albedo, material_sampler, vec2<f32>(0.5), 16.0).rgb;
        let level = max(mountain_lum(mean), 0.02);
        let mid = mountain_rock_at(at, n, px, py, 5.3);
        let far = mountain_rock_at(at + vec3<f32>(3100.0, 0.0, 1700.0), n, px, py, 23.0);
        let fade = smoothstep(4000.0, 30000.0, d);
        s.albedo = mix(s.albedo, mid, 0.75 * fade);
        tint *= mix(1.0, mountain_lum(mid) / level, min(0.7 * K_SCALES, 1.0) * (1.0 - fade)) * mix(1.0, mountain_lum(far) / level, min(0.9 * K_SCALES, 1.0));
    }
    if M_STRATA {
        let beds = mountain_bed;
        tint *= 1.0 + K_STRATA * (0.4 * beds - 0.2);
        s.albedo = mix(s.albedo, vec3<f32>(mountain_lum(s.albedo)), min(0.35 * K_STRATA, 1.0) * smoothstep(0.55, 0.8, beds));
    }
    if M_FIELD {
        var drift: f32;
        var warmth: f32;
        if mountain_noise_baked {
            drift = mountain_noise.z;
            warmth = mountain_noise.w;
        } else {
            drift = 0.6 * blend_noise(at.xz / 17300.0, 31u) + 0.4 * blend_noise(at.xz / 61000.0, 32u);
            warmth = blend_noise(at.xz / 38000.0, 33u);
        }
        let shape = mountain_form;
        tint *= max(1.0 + K_FIELD * ((0.78 + 0.44 * drift) * (1.0 + 0.18 * shape.x - 0.22 * shape.y) - 1.0), 0.0);
        let warm = smoothstep(0.3, 0.7, warmth);
        s.albedo *= max(vec3<f32>(1.0) + K_FIELD * (mix(vec3<f32>(0.94, 1.0, 1.07), vec3<f32>(1.08, 1.0, 0.9), warm) - vec3<f32>(1.0)), vec3<f32>(0.0));
    }
    s.albedo = clamp(s.albedo * clamp(tint, 0.5, 1.7), vec3<f32>(0.0), vec3<f32>(1.0));
    return s;
}

// **The ground's albedo at a foot, as the relief ground draws it there**
// (M8's variety, `terrain_variety.wgsl`'s `variety_layers_with`, by the
// floor's own field and the same noises): the floor's tile, its family's
// variant where the patches, troughs and valley floors lie, the high
// ground's and the troughs' tone, and the macro variation. The owner's
// note of 2026-11-22: on myb1scn1 the ground round range G is all a patch
// of the drier variant, and the foot drew the floor's one tile beside it,
// a grey apron on tan ground. Not taken: the cells' turned taps (one
// sample a layer, at the paired layer's mapping), the normals and the
// roughness. The terms are the sheet's material's, which a map's terrain
// variety sets alike on every material of it.
// **And its light** (the owner's checklist 28, the step in tone at the
// outline: the albedo matched to a twentieth and the light did not, the
// relief ground lit through its normal map and its occlusion, the foot as
// a flat, unoccluded surface, 23% brighter on out1scn1): under M_LIT the
// floor's normal in its own frame (`bump`, u along +x, v along +z) and its
// ORM, the variant's surface blended in by the albedo's own share, and the
// macro variation's roughness. Without it `bump` is straight up and the
// ORM the constant the foot always had.
struct MountainGround {
    albedo: vec3<f32>,
    bump: vec3<f32>,
    orm: vec3<f32>,
}

fn mountain_ground(p: vec3<f32>, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> MountainGround {
    var out: MountainGround;
    var a = textureSampleGrad(foot_albedo, material_sampler, uv, gx, gy).rgb;
    out.bump = vec3<f32>(0.0, 0.0, 1.0);
    out.orm = vec3<f32>(1.0, 0.9, 0.0);
    // The occlusion that leads the blend's edge: 1 where the foot is flat,
    // as the foot first led it.
    var a_lead = 1.0;
    var b_lead = 1.0;
{lit_base}    if M_LIT {
        a_lead = out.orm.r;
    }
    if !M_GROUND || material.variety.x < 0.5 {
        out.albedo = a;
        return out;
    }
    let at = frame.blend_origin.xy + p.xz / BLEND_DOMAIN;
    let metres = at * (BLEND_DOMAIN * 0.01);
    let field = variety_field(at);
    let height_k = material.variety.y;
    let shape_k = material.variety.z;
    let patch_k = material.variety.w;
    let macro_k = material.variety_terms.y;
    let edge = material.variety_terms.z;
    let free = field.a;
    let rel = field.g * 2.0 - 1.0;
    let curv = field.b * 2.0 - 1.0;
    let trough = smoothstep(0.35, 0.9, -curv) * free;
    let high = smoothstep(0.2, 1.0, rel) * free;
    let low = smoothstep(0.2, 1.0, -rel) * free;
    var baked: bool;
    if GROUND_NOISE_PACKED {
        baked = noise_marked(at, 1).w > 0.5;
    } else {
        baked = noise_baked(at);
    }
    var pf: f32;
    var breakup: f32;
    if baked {
        let l0 = noise_layer(at, 0);
        breakup = noise_breakup(at) - 0.5;
        pf = 0.65 * l0.w + 0.35 * l0.z;
    } else {
        breakup = blend_noise(metres / 13.0, 23u) - 0.5;
        pf = 0.65 * blend_noise(metres / 230.0, 24u) + 0.35 * blend_noise(metres / 90.0, 25u);
    }
    let patches = smoothstep(0.44, 0.56, pf + 0.15 * breakup) * patch_k;
    let in_trough = smoothstep(0.2, 0.7, trough) * shape_k;
    let in_valley = smoothstep(0.15, 0.7, low) * height_k;
    let wb = clamp(max(patches, max(in_trough, in_valley)), 0.0, 1.0);
    if wb > 0.001 {
        let b = textureSampleGrad(foot_variant, material_sampler, uv + vec2<f32>(0.37, 0.61), gx, gy).rgb;
        var b_bump = vec3<f32>(0.0, 0.0, 1.0);
        var b_orm = vec3<f32>(1.0, 0.9, 0.0);
{lit_variant}        if M_LIT {
            b_lead = b_orm.r;
        }
        let t = blend_edge(wb, blend_height(a, a_lead), blend_height(b, b_lead), edge);
        a = mix(a, b, t);
        out.bump = mix(out.bump, b_bump, t);
        out.orm = mix(out.orm, b_orm, t);
    }
    a *= (1.0 + 0.10 * height_k * high) * (1.0 - 0.12 * shape_k * trough);
    if macro_k > 0.0 {
        var v: f32;
        var c: f32;
        if baked {
            let l1 = noise_layer(at, 1);
            v = 0.6 * l1.x + 0.4 * l1.y;
            c = l1.z;
        } else {
            v = 0.6 * blend_noise(metres / 110.0, 29u) + 0.4 * blend_noise(metres / 420.0, 30u);
            c = blend_noise(metres / 260.0, 31u);
        }
        a *= 1.0 + (v - 0.5) * 0.36 * macro_k;
        let luma = dot(a, vec3<f32>(0.2126, 0.7152, 0.0722));
        a = mix(vec3<f32>(luma), a, 1.0 + (c - 0.5) * 0.5 * macro_k);
        if M_LIT {
            out.orm.g = clamp(out.orm.g + (v - 0.5) * 0.2 * macro_k, 0.0, 1.0);
        }
    }
    out.albedo = clamp(a, vec3<f32>(0.0), vec3<f32>(1.0));
    return out;
}

// **The foot**: the ground's real albedo (the floor's, at the paired
// layer's own mapping `uv`) climbing to a height that wanders between 0.6
// and 2.8 times SHEET_FOOT (a quarter of it on a wall), under a skirt of
// the mountain's own soil 2.4 times as high; each edge led by the layers'
// heights. The normal leans to the ground's so the foot is lit as the
// ground is: under M_LIT the ground's own bumped normal about straight up
// (as the relief ground bumps its own on level ground) and its ORM, taken
// whole where the ground's share is whole, so at the outline the foot is
// lit as the ground beside it; without it four fifths of the way to
// straight up, and the constant ORM. `albedo`, `orm` and `bumped` are the
// fragment's so far.
// **And, under the word `ground`, on a grass mountain's gentle ground at any
// height** (`mountain_shelf`): what the steep rock (`rock`) leaves is the
// ground too, by the same albedo and under the same layer, so a shelf of
// turf is the ground's grass and its bare patches. There the ground's bump
// is laid about the slope's own normal, not straight up: a hillside keeps
// its light.
fn mountain_foot_of(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>, albedo: vec3<f32>, orm: vec3<f32>, bumped: vec3<f32>, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, rock: f32) -> SlopeSurface {
    var out: SlopeSurface;
    out.albedo = albedo;
    out.orm = orm;
    out.normal = bumped;
    mountain_foot = 0.0;
    // No foot on a face that looks down: a bore's wall stands on the floor
    // without the ground climbing it (the ground's layers are mapped in
    // plan, and drew as streaks up a wall).
    if n.y < LOOKS_DOWN {
        return out;
    }
    let at = mountain_at(p);
    let shelf = K_GROUND * mountain_shelf(at.y, rock, true);
    // The foot is higher by `K_HIGH` on a grass mountain alone, as every
    // grass word.
    let reach = SHEET_FOOT * select(1.0, K_HIGH, M_ANY || material.slope.z > 0.5);
    // Over the tallest foot the wander could give (it is under 1, so `top`
    // is under 2.8 times `reach`; 2.81 for the rounding) with none of the
    // ground's share, there is no foot whatever the wander: its two noises
    // are not worked out (ADR 0219; a wall's fragments, most of a mesa's).
    if shelf <= 0.0 && at.y >= 2.4 * 2.81 * reach {
        return out;
    }
    let wander = 0.65 * blend_noise(at.xz / 2300.0, 11u) + 0.35 * blend_noise(at.xz / 7100.0, 12u);
    let wall = smoothstep(0.3, 0.8, 1.0 - abs(n.y));
    let top = reach * (0.6 + 2.2 * wander) * (1.0 - 0.75 * wall);
    let low = at.y < 2.4 * top;
    if !low && shelf <= 0.0 {
        return out;
    }
    var skirt = 0.0;
    if low {
        let soil = textureSampleGrad(material_albedo, material_sampler, uv, gx, gy).rgb;
        skirt = blend_edge(1.0 - smoothstep(0.3 * top, 2.4 * top, at.y), blend_height(albedo, orm.r), blend_height(soil, 1.0), 0.6);
        out.albedo = mix(albedo, soil, 0.8 * skirt);
    }
    let ground = mountain_ground(p, uv, gx, gy);
    var foot = 0.0;
    if low {
        foot = blend_edge(1.0 - smoothstep(0.0, top, at.y), blend_height(out.albedo, orm.r), blend_height(ground.albedo, 1.0), 0.5);
    }
    let g = max(foot, shelf);
    out.albedo = mix(out.albedo, ground.albedo, g);
    if M_LIT {
        out.orm = mix(mix(orm, vec3<f32>(1.0, 0.9, 0.0), 0.6 * skirt), ground.orm, g);
        out.normal = normalize(mix(bumped, normalize(vec3<f32>(ground.bump.x, ground.bump.z, -ground.bump.y)), foot));
        if shelf > foot {
            let across = vec3<f32>(1.0, 0.0, 0.0) - n * n.x;
            let down = vec3<f32>(0.0, 0.0, 1.0) - n * n.z;
            if dot(across, across) > 0.0 && dot(down, down) > 0.0 {
                let sloped = normalize(normalize(across) * ground.bump.x - normalize(down) * ground.bump.y + n * ground.bump.z);
                out.normal = normalize(mix(out.normal, sloped, shelf - foot));
            }
        }
    } else {
        out.orm = mix(orm, vec3<f32>(1.0, 0.9, 0.0), max(g, 0.6 * skirt));
        out.normal = normalize(mix(bumped, vec3<f32>(0.0, 1.0, 0.0), 0.8 * foot));
    }
    mountain_foot = g;
    return out;
}

// **How much of a fragment is a grass mountain's gentle ground**, for the
// words `turf` and `ground`: none where the mountain's own material is not
// a grass (`material.slope.z`: one of soil or rock keeps its own, as the
// out maps' ranges do, unless the look says `any`), what the steep rock
// leaves elsewhere; and, where it
// `fades` (the ground's share: the turf's hue is whole at any height, over
// what the ground leaves), fading to none at `K_FADE` above the floor's
// plane where that is set.
fn mountain_shelf(height: f32, rock: f32, fades: bool) -> f32 {
    if !M_ANY && material.slope.z < 0.5 {
        return 0.0;
    }
    var share = 1.0 - rock;
    if fades && K_FADE > 0.0 {
        share *= 1.0 - smoothstep(0.25 * K_FADE, K_FADE, height);
    }
    return share;
}

// A sheet's lit colour under the ground's layer: on a mountain's foot the
// foliage's layer over the ground's share (the colour there is the
// ground's already); anywhere else `sheet_cover_lit`'s.
fn mountain_cover_lit(lit: vec3<f32>, light: vec3<f32>, albedo: vec3<f32>, p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, d: f32, rock: f32, word: u32) -> vec3<f32> {
    if !M_FOOT || (word & 512u) == 0u {
        return sheet_cover_lit(lit, light, albedo, p, px, py, d, rock, word);
    }
    if frame.sheet_cover[1].y < 0.5 {
        return lit;
    }
    // **The turf in the ground's grass** (the word `turf`): above the
    // ground's share, what the rock leaves of a grass mountain takes the hue
    // of the ground's cover as it is drawn far off (the floor's mean albedo
    // through the layer, green where the ground is lush and tan where it is
    // dry, in this fragment's light), at its own brightness.
    let turf = K_TURF * mountain_shelf(mountain_at(p).y, rock, false) * (1.0 - mountain_foot);
    if mountain_foot <= 0.0 && turf <= 0.0 {
        return lit;
    }
    let moist = foliage_moisture(p);
    var out = lit;
    if mountain_foot > 0.0 {
        let cover = foliage_cover(p, px, py, moist);
        out = mix(lit, foliage_char(foliage_ground(lit, cover.x, d, moist), cover.y), mountain_foot);
    }
    if turf > 0.0 {
        let mean = textureSampleLevel(foot_albedo, material_sampler, vec2<f32>(0.5), 16.0).rgb;
        let grass = foliage_ground(mean, 1.0, FOLIAGE_FAR.y, moist) * max(light, vec3<f32>(0.02));
        out = mix(out, grass * (mountain_lum(out) / max(mountain_lum(grass), 0.02)), turf);
    }
    return out;
}
";

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn covered() -> String {
        let source = super::super::world::shader_source("enhanced")
            .replace("{{MIPS}}", "true")
            .replace("{{LINEAR_LIGHT}}", "true")
            .replace("{{EXPOSURE}}", "1.0")
            .replace("{{SHADING_DEBUG}}", "0u");
        let cover = super::super::sheet_surface::Cover {
            floor: [0.4, 0.5, 0.3],
            floor_y: 0.0,
            foot: 250.0,
            floor_image: None,
        };
        let layer = super::super::terrain::foliage_layer_block();
        super::super::sheet_surface::patched(&source, &[], Some((&cover, &layer)))
            .expect("the cover is taken")
    }

    /// Unset, the owner's pick is drawn; `off` and a word that names no
    /// part are none; a word that names parts is those parts.
    #[test]
    fn unset_the_chosen_look_is_drawn() {
        let all = look_under(None).expect("the default");
        assert!(all.scales && all.strata && all.field && all.foot && !all.plain && !all.flat);
        assert_eq!(look_under(Some("  ")), Some(all));
        assert_eq!(look_under(Some("off")), None);
        assert_eq!(look_under(Some("none")), None);
        let foot = look_under(Some("foot")).expect("a part");
        assert!(foot.foot && !foot.scales);
        // The owner's pick for a grass mountain is in the default; `all`
        // alone is the four parts without it, the control.
        assert_eq!(
            (all.turf, all.ground, all.fade, all.high),
            (0.0, 1.0, 0.0, 1.0)
        );
        assert!(all.any);
        assert_eq!(look_under(Some("all,ground:1,any")), Some(all));
        // the rule before it: a grass mountain alone
        assert!(!look_under(Some("all,ground:1")).expect("the parts").any);
        let before = look_under(Some("all")).expect("the four parts");
        assert_eq!(before.ground, 0.0);
        assert_eq!(
            Look {
                ground: 1.0,
                any: true,
                ..before
            },
            all
        );
    }

    #[test]
    fn the_lever_is_off_unless_it_names_a_part() {
        assert_eq!(look_of(None), None);
        assert_eq!(look_of(Some("")), None);
        assert_eq!(look_of(Some("off")), None);
        let foot = look_of(Some("foot")).expect("a part");
        assert!(foot.foot && !foot.scales && !foot.strata && !foot.field);
        let two = look_of(Some(" Scales, foot ")).expect("two parts");
        assert!(two.foot && two.scales && !two.strata);
        let all = look_of(Some("all")).expect("all");
        assert!(all.foot && all.scales && all.strata && all.field);
        assert_eq!(all.strength, [1.0; 3]);
        assert!(!all.plain);
        let plain = look_of(Some("all,plain")).expect("all");
        assert!(plain.plain && plain.foot && !plain.flat);
        assert_eq!(look_of(Some("plain")), None);
        let flat = look_of(Some("all,flat")).expect("all");
        assert!(flat.flat && flat.foot && !flat.plain);
        assert_eq!(look_of(Some("flat")), None);
    }

    /// A part's strength rides its name; a word without one is 1, a bad
    /// number is 1, and `all` before a part keeps that part's strength.
    #[test]
    fn a_part_carries_its_strength() {
        let look = look_of(Some("all,field:0.5")).expect("all");
        assert!(look.foot && look.scales && look.strata && look.field);
        assert_eq!(look.strength, [1.0, 1.0, 0.5]);
        let look = look_of(Some("scales:0.6, field:2, foot")).expect("three");
        assert!(look.scales && look.field && look.foot && !look.strata);
        assert_eq!(look.strength, [0.6, 1.0, 2.0]);
        let look = look_of(Some("field:much,strata:-3,scales:99")).expect("three");
        assert_eq!(look.strength, [STRENGTH_MOST, 0.0, 1.0]);
        assert_eq!(look_of(Some("foot:2")).expect("foot").strength, [1.0; 3]);
    }

    /// The grass words ride beside the parts, each with its own number and
    /// range; none names a part, and the default look has none of them.
    #[test]
    fn the_grass_words_carry_their_numbers() {
        assert!(look_of(Some("all,ground:1,any")).expect("all").any);
        assert!(chosen().any && !look_of(Some("all")).expect("all").any);
        assert_eq!(look_of(Some("any")), None);
        let look = look_of(Some("all,turf:0.6,fade:80,high:4")).expect("all");
        assert!(look.foot && look.field);
        assert_eq!(
            (look.turf, look.ground, look.fade, look.high),
            (0.6, 0.0, 80.0, 4.0)
        );
        let look = look_of(Some("all,ground,turf")).expect("all");
        assert_eq!(
            (look.turf, look.ground, look.fade, look.high),
            (1.0, 1.0, 0.0, 1.0)
        );
        let look = look_of(Some("all,turf:7,ground:-1,fade:1e9,high:0")).expect("all");
        assert_eq!(
            (look.turf, look.ground, look.fade, look.high),
            (1.0, 0.0, 1_000.0, 0.25)
        );
        assert_eq!(look_of(Some("turf:1,ground:1")), None);
    }

    /// Every combination of the parts finds its anchors and validates under
    /// naga (memory `a-shader-error-draws-nothing`), with the foot's ground
    /// lit by the floor's maps and without; a text without the cover's lines
    /// is left alone. The lit foot names bindings 11 to 13 and the other
    /// does not (a stage may not name a binding its layout does not hold).
    pub(crate) fn every_look_patches_the_covered_shader_and_validates() {
        let source = covered();
        for bits in 1u32..32 {
            let lit = bits & 16 != 0;
            let look = Look {
                scales: bits & 1 != 0,
                strata: bits & 2 != 0,
                field: bits & 4 != 0,
                foot: bits & 8 != 0,
                strength: if bits % 2 == 0 {
                    [1.0; 3]
                } else {
                    [0.5, 2.0, 0.0]
                },
                plain: bits % 3 == 0,
                flat: false,
                // The grass words on some, off on others: each is a branch
                // of the foot's lines.
                turf: if bits % 5 == 0 { 0.7 } else { 0.0 },
                ground: if bits % 4 == 1 { 1.0 } else { 0.0 },
                fade: if bits % 7 == 0 { 60.0 } else { 0.0 },
                high: if bits % 6 == 0 { 4.0 } else { 1.0 },
                any: bits % 9 == 0,
                baked: bits % 2 == 1,
                lean: Lean::default(),
            };
            let out = patched(&source, look, lit).expect("the anchors are found");
            assert!(!out.contains("{scales}") && !out.contains("{foot}"));
            assert!(!out.contains("{k_") && !out.contains("{ground}"));
            assert!(out.contains(&format!("const K_TURF: f32 = {:?};", look.turf)));
            assert!(out.contains(&format!("const K_FADE: f32 = {:?};", look.fade * 100.0)));
            assert!(!out.contains("{lit"));
            assert_eq!(out.contains("@binding(11) var foot_normal"), lit);
            assert_eq!(out.contains("textureSampleGrad(foot_orm"), lit);
            assert_eq!(out.contains("textureSampleGrad(foot_surface"), lit);
            assert_eq!(entries(lit).len(), if lit { 5 } else { 2 });
            assert!(out.contains("fn mountain_ground("));
            assert!(!out.contains("sheet_slope_weight(chosen_by"));
            let module = wgpu::naga::front::wgsl::parse_str(&out)
                .unwrap_or_else(|e| panic!("{look:?} parses: {}", e.emit_to_string(&out)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{look:?} validates: {e:?}"));
        }
        let plain = super::super::world::shader_source("enhanced");
        assert_eq!(patched(&plain, Look::default(), true), None);
    }

    /// **The slow noises from the bake are the lever's word alone**
    /// (`MERCS_MOUNTAIN_NOISE`): unset or any word asks for them (the
    /// default since his yes), `live` or `off` does not; and the shader
    /// under it differs from the live one in the constant alone (the live
    /// one's noises are evaluated as before; its pixels are build 32's on
    /// iva2scn1, 39 frames of 39).
    #[test]
    fn the_baked_noise_is_one_constant() {
        assert!(noise_baked_of(None) && noise_baked_of(Some("")));
        assert!(noise_baked_of(Some("baked")) && noise_baked_of(Some(" ON ")));
        assert!(!noise_baked_of(Some("live")) && !noise_baked_of(Some(" OFF ")));
        assert!(!chosen().baked && !Look::default().baked);
        let live = patched(&covered(), chosen(), true).expect("the anchors are found");
        let baked = patched(
            &covered(),
            Look {
                baked: true,
                ..chosen()
            },
            true,
        )
        .expect("the anchors are found");
        assert!(live.contains("const M_BAKED: bool = false;"));
        assert_eq!(
            baked,
            live.replace(
                "const M_BAKED: bool = false;",
                "const M_BAKED: bool = true;"
            )
        );
        assert!(!baked.contains("{baked}"));
        assert_eq!(super::super::ground_noise::LOOK_LAYER, 3);
        assert!(live.contains("mountain_noise = noise_layer(uv, 3);"));
    }

    /// **The foot lit flat is the text it was** but for the lines that
    /// carry the ground's bump and ORM beside its albedo: no map of the lit
    /// foot is declared or sampled, and the foot's light is the two lines
    /// it always had.
    #[test]
    fn the_flat_foot_keeps_its_light() {
        let out = patched(&covered(), chosen(), false).expect("the anchors are found");
        assert!(out.contains("const M_LIT: bool = false;"));
        assert!(out.contains("out.orm = mix(orm, vec3<f32>(1.0, 0.9, 0.0), max(g, 0.6 * skirt));"));
        assert!(out.contains(
            "out.normal = normalize(mix(bumped, vec3<f32>(0.0, 1.0, 0.0), 0.8 * foot));"
        ));
        assert!(!out.contains("foot_normal") && !out.contains("foot_surface"));
    }

    /// **The look's terms are worked out once a fragment** (ADR 0219): the
    /// steep weight is asked for at one line of the world's text and read at
    /// the other; the rock reads the beds and the field's shape the weight
    /// left it and asks for neither; and the foot leaves before its wander
    /// where no foot can be.
    #[test]
    fn the_look_shares_its_terms() {
        let out = patched(&covered(), chosen(), true).expect("the anchors are found");
        assert_eq!(out.matches("mountain_slope_weight(chosen_by").count(), 1);
        assert!(out.contains("    var weight = select(0.0, covered, paired);\n"));
        let rock = out
            .split("fn mountain_rock(")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("the rock's lines");
        assert!(rock.contains("let beds = mountain_bed;"));
        assert!(rock.contains("let shape = mountain_form;"));
        assert!(!rock.contains("mountain_beds(") && !rock.contains("mountain_shape("));
        let foot = out
            .split("fn mountain_foot_of(")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("the foot's lines");
        let leaves = foot
            .find("at.y >= 2.4 * 2.81 * reach")
            .expect("the early leave");
        let wander = foot.find("let wander = ").expect("the wander");
        assert!(leaves < wander);
    }

    fn validates(text: &str, what: &str) {
        let module = wgpu::naga::front::wgsl::parse_str(text)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(text)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
    }

    /// **`MERCS_MOUNTAIN_LEAN` names the candidates and nothing else**: no
    /// word, `off` and words that name none are none; the default look asks
    /// for none.
    #[test]
    fn the_lean_is_off_unless_it_names_a_candidate() {
        for word in [
            None,
            Some(""),
            Some("off"),
            Some(" none "),
            Some("near-ish"),
        ] {
            assert_eq!(lean_of(word), Lean::default(), "{word:?}");
            assert!(!lean_of(word).any());
        }
        assert_eq!(chosen().lean, Lean::default());
        assert_eq!(Look::default().lean, Lean::default());
        let one = lean_of(Some("baked"));
        assert!(one.baked && !one.fewer && one.near.is_none());
        let two = lean_of(Some(" Fewer, near "));
        assert!(two.fewer && !two.baked);
        assert_eq!(two.near, Some(NEAR_METRES));
        assert_eq!(lean_of(Some("near:450")).near, Some(450.0));
        assert_eq!(lean_of(Some("near:1")).near, Some(20.0));
        assert_eq!(lean_of(Some("near:many")).near, Some(NEAR_METRES));
        let all = lean_of(Some("all"));
        assert!(all.baked && all.fewer && all.under && all.one && all.trim);
        assert_eq!(all.near, Some(NEAR_METRES));
        let one = lean_of(Some("one,trim"));
        assert!(one.one && one.trim && !one.fewer && one.near.is_none());
        assert!(lean_of(Some("under")).under && !lean_of(Some("under")).fewer);
        assert_eq!(lean_of(Some("near:200,all")).near, Some(200.0));
    }

    /// **Unset, the desert scenes take the owner's pick; `off` the look as
    /// it was, to the byte** (his "Go with C, but with a near value of
    /// 1000", 2026-12-06): the lever unset or blank is [`DESERT_LEAN`] on
    /// the dressing's 21 desert scenes and none on every other; `off` and
    /// `none` are none on a desert scene, and the text they leave is the
    /// look's as it was; any other word is its own, as before.
    #[test]
    fn unset_the_desert_scenes_take_the_owners_pick() {
        assert_eq!(
            DESERT_LEAN,
            lean_of(Some("baked,fewer,under,one,near:1000"))
        );
        // (Not `fold`, not `trim`: the words above name neither.)
        let deserts: Vec<&str> = mercs_dressing::biome::SCENES
            .iter()
            .map(|(scene, _)| *scene)
            .filter(|scene| desert_scene(scene))
            .collect();
        assert_eq!(
            deserts,
            [
                "bas3scn1", "bas4scn1", "buz1scn1", "dom1scn1", "fre2scn1", "gra1scn1", "gra2scn1",
                "gra3scn1", "gra4scn1", "gra5scn1", "mcc1scn1", "mcc2scn1", "mcc3scn1", "mcc4scn1",
                "mcc5scn1", "mcc6scn1", "mcc7scn1", "sig1scn1", "sig2scn1", "sig3scn1", "sig4scn1",
            ]
        );
        assert!(desert_scene("SIG2SCN1") && desert_scene(" mcc1scn1 "));
        // And the one approved by itself, which is no desert.
        assert!(!desert_scene("lut4scn1"));
        assert_eq!(lean_on(None, "LUT4SCN1"), DESERT_LEAN);
        assert_eq!(lean_on(Some("off"), "lut4scn1"), Lean::default());
        for scene in &deserts {
            for word in [None, Some(""), Some("  ")] {
                assert_eq!(lean_on(word, scene), DESERT_LEAN, "{scene} {word:?}");
            }
            for word in ["off", "OFF", "none", " none "] {
                assert_eq!(
                    lean_on(Some(word), scene),
                    Lean::default(),
                    "{scene} {word}"
                );
            }
        }
        for scene in [
            "tra1scn1", "tra4scn1", "mou1scn1", "iva1scn1", "lut3scn1", "sol5scn1", "bet1scn1", "",
        ] {
            assert_eq!(lean_on(None, scene), Lean::default(), "{scene}");
            assert_eq!(lean_on(Some("off"), scene), Lean::default(), "{scene}");
        }
        for word in [
            "fold,baked,under,one",
            "baked,fewer,under,one,near:300",
            "near",
        ] {
            for scene in ["sig2scn1", "tra1scn1"] {
                assert_eq!(lean_on(Some(word), scene), lean_of(Some(word)), "{word}");
            }
        }
        // `off` on a desert scene leaves the look's text as it was.
        let source = covered();
        for lit in [true, false] {
            let before = patched(&source, chosen(), lit).expect("the anchors are found");
            let off = patched(
                &source,
                Look {
                    lean: lean_on(Some("off"), "sig2scn1"),
                    ..chosen()
                },
                lit,
            )
            .expect("the anchors are found");
            assert_eq!(off, before);
            let pick = patched(
                &source,
                Look {
                    lean: lean_on(None, "sig2scn1"),
                    ..chosen()
                },
                lit,
            )
            .expect("the anchors are found");
            assert_ne!(pick, before);
            assert!(pick.contains("const MOUNTAIN_NEAR: f32 = 100000.0;"));
            assert!(!pick.contains("fn mountain_fold("));
            validates(&pick, &format!("the desert's default, lit {lit}"));
        }
    }

    /// **Unset, the look's text is the one it was, to the byte**: the lean
    /// asked for none returns the text it was handed, the default look's
    /// text holds none of the candidates' lines, and the group's entries
    /// and bindings take no word of the lean (none adds a binding).
    #[test]
    fn unset_the_lean_leaves_the_text_to_the_byte() {
        let source = covered();
        for lit in [true, false] {
            let text = patched(&source, chosen(), lit).expect("the anchors are found");
            assert_eq!(leaned(text.clone(), Lean::default()), text);
            for marker in [
                "MERCS_MOUNTAIN_LEAN",
                "mountain_near",
                "MOUNTAIN_NEAR",
                "mountain_under",
                "mountain_line",
                "mountain_fold",
                "mountain_tint",
                "mountain_wander",
            ] {
                assert!(!text.contains(marker), "{marker}");
            }
            // The text before the lean was written: the block's own lines.
            assert!(text.contains(
                "    let wander = 0.65 * blend_noise(at.xz / 2300.0, 11u) + 0.35 * blend_noise(at.xz / 7100.0, 12u);\n"
            ));
        }
        // Every candidate leaves the bindings alone: none is declared.
        let all = patched(
            &source,
            Look {
                lean: lean_of(Some("all")),
                ..chosen()
            },
            true,
        )
        .expect("the anchors are found");
        assert_eq!(
            all.matches("@binding(").count(),
            patched(&source, chosen(), true)
                .expect("the anchors are found")
                .matches("@binding(")
                .count()
        );
    }

    /// **Every candidate finds its anchors and validates** (naga, memory
    /// `a-shader-error-draws-nothing`), alone and together, over the default
    /// look lit and flat, over each part alone, and with the noise live.
    pub(crate) fn every_lean_patches_and_validates() {
        let source = covered();
        let words = [
            "baked",
            "fewer",
            "near",
            "near:150",
            "baked,fewer",
            "baked,near",
            "fewer,near",
            "under",
            "under,baked",
            "one",
            "fewer,one",
            "trim",
            "baked,fewer,under,one,trim,near",
            "all",
            "fold",
            "fold,baked",
            "fold,fewer",
            "fold,under",
            "fold,one",
            "fold,trim",
            "fold,near",
            "fold,near:150,baked",
            "fold,baked,under,one",
            "baked,fewer,under,one,near:300,fold",
            "all,fold",
        ];
        let mut looks = vec![
            (chosen(), true),
            (chosen(), false),
            (
                Look {
                    baked: true,
                    ..chosen()
                },
                true,
            ),
        ];
        for part in ["scales", "strata", "field", "foot"] {
            looks.push((look_of(Some(part)).expect("a part"), true));
        }
        for (look, lit) in looks {
            let plain = patched(&source, look, lit).expect("the anchors are found");
            for word in words {
                let lean = lean_of(Some(word));
                // each candidate alone changes the text: its anchors were found
                if lean.baked {
                    assert!(lean_baked(&plain).is_some(), "baked over {look:?}");
                }
                if lean.fewer {
                    assert!(lean_fewer(&plain).is_some(), "fewer over {look:?}");
                }
                if lean.under {
                    assert!(lean_under(&plain).is_some(), "under over {look:?}");
                }
                if lean.one {
                    assert!(lean_one(&plain).is_some(), "one over {look:?}");
                }
                if lean.trim && look.foot {
                    assert_ne!(lean_trim(&plain), plain, "trim over {look:?}");
                }
                if let Some(m) = lean.near {
                    assert!(lean_near(&plain, m).is_some(), "near over {look:?}");
                }
                let out =
                    patched(&source, Look { lean, ..look }, lit).expect("the anchors are found");
                if lean.fold {
                    // the fold was made over what the others left
                    assert!(
                        out.contains("fn mountain_fold("),
                        "fold in {word} over {look:?}"
                    );
                }
                assert_ne!(out, plain, "{word}");
                validates(&out, &format!("{word} over {look:?} lit {lit}"));
            }
        }
        let near = patched(
            &source,
            Look {
                lean: lean_of(Some("near:250")),
                ..chosen()
            },
            true,
        )
        .expect("the anchors are found");
        assert!(near.contains("const MOUNTAIN_NEAR: f32 = 25000.0;"));
        // Under the default look every trim is made: none of the lines its
        // words make dead is left.
        let plain = patched(&source, chosen(), true).expect("the anchors are found");
        let trimmed = lean_trim(&plain);
        for dead in [
            "if turf > 0.0",
            "K_FADE > 0.0",
            "!M_ANY && material",
            "select(1.0, K_HIGH",
            "!M_GROUND ||",
            "max(g, 0.6 * skirt)",
        ] {
            assert!(plain.contains(dead), "{dead}");
            assert!(!trimmed.contains(dead), "{dead}");
        }
    }

    /// **`fold` reads the bake once, at one call, and carries three values
    /// to the rock**: the fold is called once; the bake's look layer is
    /// fetched once and its mark not at all; no reader is left of the four
    /// values the default carries (the noise, its flag, the bed, the shape);
    /// with `baked` the live fallback is out of the text and the foot's wander
    /// is the fold's; with `fewer` the beds' line is `fewer`'s; with `near`
    /// the beds and the shape are worked out only near.
    #[test]
    fn the_fold_reads_the_bake_once() {
        let source = covered();
        for word in [
            "fold",
            "fold,baked",
            "fold,baked,under,one",
            "baked,fewer,under,one,near:300,fold",
        ] {
            let lean = lean_of(Some(word));
            assert!(lean.fold, "{word}");
            let out =
                patched(&source, Look { lean, ..chosen() }, true).expect("the anchors are found");
            assert_eq!(out.matches("mountain_fold(p)").count(), 1, "{word}");
            let fold = out
                .split("fn mountain_fold(")
                .nth(1)
                .and_then(|rest| rest.split("\nfn ").next())
                .expect("the fold's lines");
            assert_eq!(fold.matches("noise_layer(").count(), 1, "{word}");
            assert!(
                !fold.contains("noise_baked(") && !fold.contains("noise_marked("),
                "{word}"
            );
            assert!(!out.contains("fn mountain_noise_at("), "{word}");
            for gone in [
                "mountain_noise.",
                "mountain_noise_baked {",
                "mountain_noise_baked)",
                "= mountain_bed;",
                "mountain_bed =",
                "= mountain_form",
                "mountain_form =",
            ] {
                assert!(!out.contains(gone), "{gone} in {word}");
            }
            assert_eq!(fold.contains("blend_noise("), !lean.baked, "{word}");
            assert_eq!(
                out.contains("let wander = mountain_wander;"),
                lean.baked,
                "{word}"
            );
            assert_eq!(
                out.contains("mountain_line(h / 260.0, 22u)"),
                lean.fewer,
                "{word}"
            );
            assert_eq!(
                fold.contains("if near > 0.0"),
                lean.near.is_some(),
                "{word}"
            );
            let rock = out
                .split("fn mountain_rock(")
                .nth(1)
                .and_then(|rest| rest.split("\nfn ").next())
                .expect("the rock's lines");
            assert!(rock.contains("tint *= mountain_tint;"), "{word}");
            validates(&out, word);
        }
        // Over the flat foot too, and with the noise live (M_BAKED false).
        for lit in [true, false] {
            let out = patched(
                &source,
                Look {
                    lean: lean_of(Some("fold,baked")),
                    baked: !lit,
                    ..chosen()
                },
                lit,
            )
            .expect("the anchors are found");
            validates(&out, "fold,baked");
        }
    }
}
