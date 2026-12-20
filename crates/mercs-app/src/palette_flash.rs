//! The screen flash an explosion makes, and the palette clock it rides on.
//!
//! The original renders to an eight-bit display and animates the display
//! palette. A mission authors twenty `PAL` resources in a `PALG` chunk; one of
//! them is the **base** the world is composed through, chosen by a day clock,
//! and an explosion **flashes** by fading the display palette from the base to
//! a slot a fixed offset above it over half the effect's lifetime, then back
//! over the other half. The nuke jumps to an absolute slot and fades back over
//! its whole lifetime. Every frame the blended palette is uploaded to the
//! display, so the whole picture recolours with it.
//!
//! Everything here is read from `mercsw.dll` and specified in
//! `docs/formats/palette.md`, *The cross-fade*, and
//! `docs/behavior/effect-records.md`. The state is presentation state and
//! stays out of the simulation crate; it is driven by the simulation's tick
//! and the pool's spawns.
//!
//! **One divergence, in the renderer rather than here.** This project's
//! framebuffer holds colours, so the flash is applied to the finished frame by
//! reading each pixel back to its nearest base-palette entry; see
//! `mercs_render::palette`.

use std::collections::HashMap;

use mercs_assets::mission_runtime::Closure;
use mercs_formats::palette::{PALETTE_LEN, Palette, PaletteFade, parse_pal, widen_channel};
use mercs_formats::{bwd, prj_directory};
use mercs_render::palette::DisplayPalette;
use mercs_sim::effects::{EffectPool, record_at};

/// Slots a `PALG` chunk authors.
pub const SLOT_COUNT: usize = 20;
/// The slot the palette subsystem starts on at `0x1006B802`, before any
/// mission has chosen a base: the constant palette every `PALG` names there.
pub const NEUTRAL_SLOT: usize = 16;
/// The absolute slot the nuke flashes to, from the pool update at
/// `0x10012905`.
pub const NUKE_SLOT: usize = 18;
/// The slot light amplification fades the display to, `0x1001F775`: the
/// fourth of the four slots the archive varies by one of seven values.
pub const LIGHT_AMPLIFICATION_SLOT: usize = 12;
/// The archive group holding `PAL` resources.
pub const PALETTE_GROUP: &str = "PAL";

/// How a fade is asked for: the third argument of `0x1006B46F`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeMode {
    /// Fade to the slot and hold it. The day clock's stage changes, and the
    /// return leg of a flash.
    Hold,
    /// **Halve the duration, fade to the slot, then fade back over the same
    /// count.** What the spawner asks for with the effect's lifetime.
    Flash,
    /// **Jump to the slot in one step, then fade back over the whole
    /// duration.** What the nuke asks for.
    Instant,
}

/// The twenty palettes a mission's `PALG` names, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSlots {
    /// The authored identifiers, in slot order.
    pub ids: [i16; SLOT_COUNT],
    palettes: HashMap<i16, Palette>,
}

impl PaletteSlots {
    /// The palette one slot names, or `None` for a slot whose resource is
    /// absent or would not decode.
    #[must_use]
    pub fn palette(&self, slot: usize) -> Option<&Palette> {
        let id = *self.ids.get(slot)?;
        self.palettes.get(&id)
    }

    /// How many of the twenty slots resolved.
    #[must_use]
    pub fn resolved(&self) -> usize {
        (0..SLOT_COUNT)
            .filter(|s| self.palette(*s).is_some())
            .count()
    }
}

/// The last `PALG` in a closure, in closure order — the loader's array is
/// overwritten by every chunk it meets, so the last one wins — with every
/// palette it names decoded from the archive. `None` for a closure that
/// authors no `PALG`.
#[must_use]
pub fn slots_for(archive: &[u8], closure: &Closure) -> Option<PaletteSlots> {
    let mut ids = None;
    for (_, content) in closure {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        if let Ok(records) = bwd::palette_group_records(content, &file)
            && let Some(last) = records.last()
        {
            ids = Some(last.slots);
        }
    }
    let ids = ids?;
    let mut palettes = HashMap::new();
    if let Ok(group) = prj_directory::parse_group(archive, PALETTE_GROUP) {
        let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
            group.resources.iter().map(|e| (e.id, e)).collect();
        for id in ids {
            if palettes.contains_key(&id) {
                continue;
            }
            let Ok(unsigned) = u16::try_from(id) else {
                continue;
            };
            let Some(entry) = by_id.get(&unsigned) else {
                continue;
            };
            if let Ok(content) = prj_directory::resource_content(archive, entry)
                && let Ok(palette) = parse_pal(content)
            {
                palettes.insert(id, palette);
            }
        }
    }
    Some(PaletteSlots { ids, palettes })
}

/// How many of a table's 256 entries must be one colour for the table to
/// count as constant: the neutral and the nuke tables have 241, the rest
/// being the reserved grey ramp, and no base comes near.
const CONSTANT_ENTRIES: usize = 200;

/// The one colour a table is, widened, when it is one at
/// [`CONSTANT_ENTRIES`] entries or more.
fn constant_of(table: &[u8; PALETTE_LEN]) -> Option<[u8; 3]> {
    let first = [table[0], table[1], table[2]];
    let count = table
        .chunks_exact(3)
        .filter(|entry| *entry == first)
        .count();
    (count >= CONSTANT_ENTRIES).then(|| first.map(widen_channel))
}

/// A leg as one constant colour over one picture: the constant's weight at
/// the leg's start and at its end, and the full palette under it (`None`
/// when both ends are the constant alone).
#[derive(Debug, Clone, Copy, PartialEq)]
struct ConstantLeg {
    constant: [u8; 3],
    from: f32,
    to: f32,
    picture: Option<[u8; PALETTE_LEN]>,
}

/// The leg from `from` to `to` as a [`ConstantLeg`], when it is one. Each
/// end is the constant (a table of one colour), a full palette, or — for a
/// hold taking a leg over — the running leg where it stands; the two ends
/// must agree on the constant and on the picture.
fn constant_leg(
    from: &[u8; PALETTE_LEN],
    to: &[u8; PALETTE_LEN],
    running: Option<(ConstantLeg, f32)>,
) -> Option<ConstantLeg> {
    let (from_constant, from_weight, from_picture) = match (constant_of(from), running) {
        (Some(constant), _) => (Some(constant), 1.0, None),
        (None, Some((leg, weight))) => (Some(leg.constant), weight, leg.picture),
        (None, None) => (None, 0.0, Some(*from)),
    };
    let (to_constant, to_weight, to_picture) = match constant_of(to) {
        Some(constant) => (Some(constant), 1.0, None),
        None => (None, 0.0, Some(*to)),
    };
    let constant = match (from_constant, to_constant) {
        (Some(a), Some(b)) if a == b => a,
        (Some(a), None) | (None, Some(a)) => a,
        _ => return None,
    };
    let picture = match (from_picture, to_picture) {
        (Some(a), Some(b)) if a != b => return None,
        (a, b) => a.or(b),
    };
    Some(ConstantLeg {
        constant,
        from: from_weight,
        to: to_weight,
        picture,
    })
}

/// The palette stage table at `0x10090120`: `(slot, fade duration in ticks)`
/// per day-clock stage.
const STAGES: [(usize, i32); 4] = [(4, 2715), (0, 2715), (4, 3620), (8, 2715)];
/// Seconds in the day clock's day: the `.data` default of `[0x10090150]`.
/// A planet's record overwrites it in the original (`PLNT +0x14`, written at
/// `0x10070F70`; 1,000,000 on most planets). This project keeps the default
/// for every mission (`docs/formats/palette.md`, the corrections of
/// 2026-12-20).
const DAY_SECONDS: i32 = 86_400;
/// Ticks per day-clock second, `0x1001F60F`.
const TICKS_PER_SECOND: i32 = 181;
/// Ticks between stage checks, `0x1001F5FD`.
const STAGE_CHECK_INTERVAL: i32 = 0x712;
/// The first stage selection's fade, `0x1001F6F8`, which replaces the table's
/// duration once, on the third frame.
const FIRST_STAGE_FADE_TICKS: i32 = 0x16a;
/// Light amplification's fade in either direction, `0x1001F770` and
/// `0x1001F6C2`: one second.
const LIGHT_AMPLIFICATION_FADE_TICKS: i32 = 0xb5;
/// Steps a fade takes when no tick has passed, `0x1006B58D`.
const STEPS_WITHOUT_A_TICK: i32 = 0x14;

/// A live camera effect: the spawn the scene's light is moved to (the
/// original's name for it; nothing moves the camera), and whose slot's flash
/// is the one running.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CameraEffect {
    slot: usize,
    generation: u32,
    origin: [f32; 2],
}

/// The palette subsystem's live state, driven as the original drives it.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteState {
    slots: PaletteSlots,
    /// `0x100A1108`, the slot on display when nothing is fading.
    current: usize,
    /// `0x100A110C`, the mission's base slot.
    base: usize,
    /// `0x100B1944` (8-bit `0x1008E88C`), **the slot an effect's flash
    /// offset is added to** (`0x1006B64F`, 8-bit `0x10060020`). A global of
    /// its own, not [`Self::base`]: the start state at `0x1006B802` (8-bit
    /// `0x100601C0`) sets the current and the base slot to 16 and leaves
    /// this one at the zero it loads with, and only the base setter
    /// `0x1006B7BB` (8-bit `0x10060180`) writes it, beside the base. So a
    /// flash spawned before the day clock's first stage reaches slot 1 or 2
    /// and not 17, `ZAPPED`, the red one. Read 2026-10-05 (N05).
    flash_base: usize,
    /// `0x100A1110` and `0x100A1114`: where a running fade is going, and
    /// where it came from.
    target: usize,
    from: usize,
    fade: Option<PaletteFade>,
    /// `0x100B194C`, frames left in the running fade.
    remaining: i32,
    /// `0x100B1948`, the step count of the return leg, or zero for none.
    return_steps: i32,
    /// `0x100B1940`, set when a fade with no return leg has finished, so the
    /// frame tail reloads the base palette.
    finished: bool,
    /// Whether the running fade is on a flash's account — either leg of a
    /// `Flash` or an `Instant` — rather than a hold. This project's, not the
    /// original's: the original draws every frame through whatever palette
    /// is on display, and this renderer reads the picture back only for a
    /// flash. See [`Self::flashing`].
    flash: bool,
    /// The last table uploaded to the display, six-bit bytes.
    display: [u8; PALETTE_LEN],
    /// The running leg's two tables and its step count, kept for
    /// [`Self::analytic_transition`]: the fade record holds only the blend
    /// and the deltas.
    leg_from: [u8; PALETTE_LEN],
    leg_to: [u8; PALETTE_LEN],
    leg_steps: i32,
    /// The running leg as one constant over one picture, when it is one:
    /// worked out as the leg starts, from where the last one stood when a
    /// hold takes a leg over. See [`Self::analytic_transition`].
    leg_constant: Option<ConstantLeg>,
    // The day clock, `0x1001F584`.
    stage: Option<usize>,
    warmup: i32,
    next_stage_check: i32,
    clock_offset_seconds: i32,
    thresholds: [i32; 4],
    /// Whether the day clock may apply a stage, `[0x100A6BB8]`: set at the
    /// clock's start (`0x1001F4F4`), cleared while light amplification holds
    /// the display.
    clock_applies: bool,
    /// Light amplification, `[0x10250F88]`: set when it engages and cleared
    /// by the stage fade that ends it (`0x1001F6C9`).
    light_amplification: bool,
    /// The base the world was drawn in when light amplification engaged, held
    /// until the fade back lands. This project's: its picture is composed in
    /// true colour, so a held palette has to be applied to it by read-back,
    /// from the palette it was composed in.
    light_view: Option<usize>,
    // The camera-effect gate, `0x100A65F4` and `0x1008EB6C`.
    camera_effect: Option<CameraEffect>,
    seen: Vec<u32>,
}

impl PaletteState {
    /// Start as `SimMain` starts the subsystem at `0x1006B802`: on the neutral
    /// slot, with the day clock at noon and its thresholds at 5, 7, 17 and 19
    /// hours (`0x1001F4F0`). Noon is the original's start only where a planet
    /// names no start phase; it starts each planet at its own, which this
    /// project does not follow (`docs/formats/palette.md`).
    #[must_use]
    pub fn new(slots: PaletteSlots) -> Self {
        let display = slots
            .palette(NEUTRAL_SLOT)
            .map_or([0; PALETTE_LEN], Palette::bytes_6bit);
        let hour = DAY_SECONDS / 24;
        Self {
            slots,
            current: NEUTRAL_SLOT,
            base: NEUTRAL_SLOT,
            flash_base: 0,
            target: NEUTRAL_SLOT,
            from: NEUTRAL_SLOT,
            fade: None,
            remaining: 0,
            return_steps: 0,
            finished: false,
            flash: false,
            display,
            leg_from: display,
            leg_to: display,
            leg_steps: 0,
            leg_constant: None,
            stage: None,
            warmup: 0,
            next_stage_check: 0,
            clock_offset_seconds: DAY_SECONDS / 2,
            thresholds: [hour * 5, hour * 7, hour * 17, hour * 19],
            clock_applies: true,
            light_amplification: false,
            light_view: None,
            camera_effect: None,
            seen: Vec::new(),
        }
    }

    #[must_use]
    pub fn base(&self) -> usize {
        self.base
    }

    #[must_use]
    pub fn current(&self) -> usize {
        self.current
    }

    /// The slot an effect's flash offset is added to, `0x100B1944`: zero
    /// until the day clock's first stage, then the base.
    #[must_use]
    pub fn flash_base(&self) -> usize {
        self.flash_base
    }

    /// Whether a frame has stepped the subsystem: the day clock's warm-up
    /// has begun. Before it the display has not been shown at all.
    #[must_use]
    pub fn started(&self) -> bool {
        self.warmup > 0
    }

    /// Whether a fade is running.
    #[must_use]
    pub fn fading(&self) -> bool {
        self.remaining > 0
    }

    /// **Light amplification**, `INFRARED` on `l` (`0x100272F7` →
    /// `0x1001F733(0, [0x10250F88] == 0)`).
    ///
    /// ```text
    /// if on == [0x10250F88]:                 return
    /// if on:
    ///     if element [0x1025F080]'s state >= 1: return   /* sensor damage */
    ///     [0x10250F88] = 1;  [0x100A6BB8] = 0             /* the clock holds */
    ///     0x1006B7BB(12, 0xB5)                            /* fade, base 12 */
    ///     0x10007134(0x95, 100, 0x40, 5, 0x50)
    ///     0x10010AB9(0x1C, 1)                    /* Light amplification engaged */
    /// else:
    ///     [0x100A6BB8] = 1;  [0x10090140] = -1;  [0x10250F84] = 0
    /// ```
    ///
    /// Switching off only frees the clock and forces it to re-apply its stage
    /// on the next frame; the stage fade sees the flag still set, takes 181
    /// ticks instead of the table's and clears it (`0x1001F6B9`). The day
    /// clock also switches it off when that element's state reaches 1
    /// (`0x1001F591`). **Not built**: both element-state gates, since this
    /// project does not model the HUD elements' damage states. Returns
    /// whether it engaged, for the caller's cue and message.
    pub fn set_light_amplification(&mut self, on: bool, ticks_per_frame: i32) -> bool {
        if self.light_amplification == on {
            return false;
        }
        if on {
            self.light_amplification = true;
            self.clock_applies = false;
            if self.light_view.is_none() {
                self.light_view = Some(self.base);
            }
            self.set_base(
                LIGHT_AMPLIFICATION_SLOT,
                LIGHT_AMPLIFICATION_FADE_TICKS,
                ticks_per_frame,
            );
            true
        } else {
            self.clock_applies = true;
            self.stage = None;
            self.next_stage_check = 0;
            false
        }
    }

    /// Whether light amplification is engaged, `[0x10250F88]`.
    #[must_use]
    pub fn light_amplification(&self) -> bool {
        self.light_amplification
    }

    /// Whether the display is under light amplification or fading back from
    /// it, so the composed picture has to be read back through
    /// [`Self::display`] from [`Self::composition_palette`].
    #[must_use]
    pub fn light_view(&self) -> bool {
        self.light_view.is_some()
    }

    /// The palette the world is drawn in: the base, or while
    /// [`Self::light_view`] holds, the base light amplification engaged from.
    #[must_use]
    pub fn composition_palette(&self) -> Option<DisplayPalette> {
        self.slots
            .palette(self.light_view.unwrap_or(self.base))
            .map(Palette::widened_table)
    }

    /// Whether the running fade is a **flash** — a spawn's departure from the
    /// base and its return — rather than a hold such as the opening fade or a
    /// day-clock stage change.
    ///
    /// The renderer keys its screen read-back on this and not on
    /// [`Self::on_base`]. A flash departs from the palette the picture was
    /// composed through and returns to it, so reading each pixel back to its
    /// nearest base entry and showing it through the display palette is a
    /// faithful recolouring. A hold runs *towards* the base from another
    /// palette over a picture this project composed in true colour and never
    /// through any palette, and quantising that picture to 256 entries shown
    /// through a neutral table is a contrast-and-saturation artefact the
    /// original never shows — the project owner saw the opening two seconds
    /// as washed-out and over-contrasted. The hold is still modelled, because
    /// the original runs it; nothing is drawn through it.
    #[must_use]
    pub fn flashing(&self) -> bool {
        self.fading() && self.flash
    }

    /// **Whether the composed picture is read back through
    /// [`Self::display`]**: during a flash or [`Self::light_view`], and not
    /// while the palette it would be read back from is one colour — the
    /// neutral, before the day clock's first stage. A true-colour picture
    /// was never composed through that table, and reading it back through it
    /// keeps only the reserved grey ramp: the grey frame a flash spawned in
    /// the opening frames showed (N05).
    #[must_use]
    pub fn read_back_due(&self) -> bool {
        let composed = self
            .slots
            .palette(self.light_view.unwrap_or(self.base))
            .map(Palette::bytes_6bit);
        (self.flashing() || self.light_view())
            && composed.is_some_and(|t| constant_of(&t).is_none())
    }

    #[must_use]
    pub fn slots(&self) -> &PaletteSlots {
        &self.slots
    }

    /// The palette on display, widened as the display shows it.
    #[must_use]
    pub fn display(&self) -> DisplayPalette {
        Palette::from_6bit_bytes(&self.display).widened_table()
    }

    /// The base palette, widened, or `None` where the base slot resolved to
    /// nothing.
    #[must_use]
    pub fn base_palette(&self) -> Option<DisplayPalette> {
        self.slots.palette(self.base).map(Palette::widened_table)
    }

    /// The display as arithmetic on a colour, when it is one: every entry
    /// on display is one constant — the neutral black, the nuke's white — at
    /// one weight over the picture's palette, so a pixel can take the same
    /// blend. See [`mercs_render::palette::Transition`].
    ///
    /// - **While a leg runs**, it is one when the leg runs between the
    ///   constant and a full palette — the opening fade-in, a flash to the
    ///   neutral or the nuke's white and its return — or when a hold takes
    ///   such a leg over where it stands, as the day clock's first stage
    ///   takes over a flash spawned in the opening frames. The full palette
    ///   must be the base's, or the base must still be the neutral.
    /// - **Before the day clock's first stage** — the frame tail has run, so
    ///   the subsystem has started, and nothing fades yet — the display is
    ///   the neutral, the constant at full weight: the original's first
    ///   frames are black (N05). A state no frame has stepped shows nothing.
    ///
    /// `None` for a stage change, whose two tables are both full palettes,
    /// for an effect's flash between equal tables, and once the base is on
    /// display.
    #[must_use]
    pub fn analytic_transition(&self) -> Option<mercs_render::palette::Transition> {
        let (constant, weight) = if self.fading() {
            let (leg, weight) = self.leg_weight()?;
            if let Some(picture) = &leg.picture {
                let base = self.slots.palette(self.base)?.bytes_6bit();
                if *picture != base && constant_of(&base).is_none() {
                    return None;
                }
            }
            (leg.constant, weight)
        } else if self.warmup > 0 {
            (constant_of(&self.display)?, 1.0)
        } else {
            return None;
        };
        Some(mercs_render::palette::Transition {
            constant,
            weight: (weight.clamp(0.0, 1.0) * 255.0).round() as u8,
        })
    }

    /// The running leg's constant and its weight this frame.
    fn leg_weight(&self) -> Option<(ConstantLeg, f32)> {
        let leg = self.leg_constant?;
        if !self.fading() || self.leg_steps <= 0 {
            return None;
        }
        let progress =
            ((self.leg_steps - self.remaining) as f32 / self.leg_steps as f32).clamp(0.0, 1.0);
        Some((leg, leg.from + (leg.to - leg.from) * progress))
    }

    /// Whether the display shows the base palette unchanged.
    #[must_use]
    pub fn on_base(&self) -> bool {
        !self.fading()
            && self
                .slots
                .palette(self.base)
                .is_some_and(|palette| palette.bytes_6bit() == self.display)
    }

    /// `0x1006B46F`: fade the display to `slot` over `duration_ticks`, at
    /// `ticks_per_frame` per frame. Returns whether a fade was started.
    ///
    /// A fade already running refuses a `Flash` or an `Instant`, and a `Hold`
    /// takes over from the blended table where it stands. Otherwise the fade
    /// starts from the current slot's palette. The step count is the duration
    /// over the tick delta, truncated, at least one, and twenty when no tick
    /// has passed.
    pub fn fade_to(
        &mut self,
        slot: usize,
        duration_ticks: i32,
        mode: FadeMode,
        ticks_per_frame: i32,
    ) -> bool {
        // A hold taking a running leg over starts from where it stands, and
        // so does its arithmetic.
        let (from, running) = if self.remaining > 0 {
            if mode != FadeMode::Hold {
                return false;
            }
            (self.display, self.leg_weight())
        } else {
            match self.slots.palette(self.current) {
                Some(palette) => (palette.bytes_6bit(), None),
                None => return false,
            }
        };
        let Some(to) = self.slots.palette(slot).map(Palette::bytes_6bit) else {
            return false;
        };
        self.target = slot;
        self.from = self.current;
        let steps = if ticks_per_frame != 0 {
            let duration = if mode == FadeMode::Flash {
                duration_ticks >> 1
            } else {
                duration_ticks
            };
            if ticks_per_frame > 0 {
                (duration / ticks_per_frame).max(1)
            } else {
                1
            }
        } else {
            STEPS_WITHOUT_A_TICK
        };
        self.remaining = if mode == FadeMode::Instant { 1 } else { steps };
        self.return_steps = if mode == FadeMode::Hold { 0 } else { steps };
        self.flash = mode != FadeMode::Hold;
        self.leg_constant = constant_leg(&from, &to, running);
        self.fade = Some(PaletteFade::between(&from, &to, self.remaining));
        self.leg_from = from;
        self.leg_to = to;
        self.leg_steps = self.remaining;
        true
    }

    /// `0x1006B7BB`: fade to a slot and make it the base, and the slot an
    /// effect's flash offset is added to ([`Self::flash_base`]).
    pub fn set_base(&mut self, slot: usize, duration_ticks: i32, ticks_per_frame: i32) {
        self.fade_to(slot, duration_ticks, FadeMode::Hold, ticks_per_frame);
        self.flash_base = slot;
        self.base = slot;
    }

    /// One frame, in the order the original's loop runs it: the day clock,
    /// then the fade's step at `0x1006B3F0`, then the base reload at
    /// `0x1006B34B`.
    pub fn frame(&mut self, tick: i32, ticks_per_frame: i32) {
        self.day_clock(tick, ticks_per_frame);
        if self.remaining > 0 {
            if let Some(fade) = &mut self.fade {
                fade.step();
                self.display.copy_from_slice(fade.current());
            }
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
                if self.return_steps > 0 {
                    let steps = self.return_steps;
                    let from = self.from;
                    // The return leg: a `Hold` from where the fade stands,
                    // over the same count, to where the flash came from.
                    self.fade_to(
                        from,
                        steps * ticks_per_frame.max(1),
                        FadeMode::Hold,
                        ticks_per_frame.max(1),
                    );
                    self.remaining = steps;
                    // Still the flash's, on its way back.
                    self.flash = true;
                    let to = self
                        .slots
                        .palette(from)
                        .map_or(self.display, Palette::bytes_6bit);
                    if let Some(fade) = &mut self.fade {
                        *fade = PaletteFade::between(&self.display, &to, steps);
                    }
                    self.leg_from = self.display;
                    self.leg_to = to;
                    self.leg_steps = steps;
                } else {
                    self.finished = true;
                }
            }
        }
        if self.light_view.is_some()
            && self.remaining <= 0
            && !self.light_amplification
            && self.base != LIGHT_AMPLIFICATION_SLOT
        {
            self.light_view = None;
        }
        if self.finished && self.remaining <= 0 {
            self.finished = false;
            if let Some(palette) = self.slots.palette(self.base) {
                self.display = palette.bytes_6bit();
            }
            self.current = self.base;
        }
    }

    /// `0x1001F584`: every 1,810 ticks, after two warm-up frames, pick the
    /// stage the clock's hour falls in and fade to its slot if it changed.
    /// The first selection fades over 362 ticks rather than the table's.
    fn day_clock(&mut self, tick: i32, ticks_per_frame: i32) {
        if self.warmup < 2 {
            self.warmup += 1;
            self.next_stage_check = 0;
            return;
        }
        if tick < self.next_stage_check {
            return;
        }
        self.next_stage_check = tick + STAGE_CHECK_INTERVAL;
        let second = tick / TICKS_PER_SECOND;
        let phase = (second + self.clock_offset_seconds).rem_euclid(DAY_SECONDS);
        let mut stage = 3;
        for (index, threshold) in self.thresholds.iter().enumerate() {
            if phase >= *threshold {
                stage = index;
            }
        }
        // `0x1001F6A1` applies nothing while light amplification holds the
        // clock, and does not remember the stage it skipped.
        if !self.clock_applies || self.stage == Some(stage) {
            return;
        }
        let (slot, mut duration) = STAGES[stage];
        if self.light_amplification {
            self.light_amplification = false;
            duration = LIGHT_AMPLIFICATION_FADE_TICKS;
        }
        if self.warmup == 2 {
            self.warmup = 3;
            duration = FIRST_STAGE_FADE_TICKS;
        }
        self.set_base(slot, duration, ticks_per_frame);
        self.stage = Some(stage);
    }

    /// Flash for every effect spawned since the last call, as the spawner
    /// and the pool update would have.
    ///
    /// A record with the camera-effect gate and a slot offset flashes
    /// [`Self::flash_base`] plus its offset over its lifetime, halved and
    /// returned — unless a camera effect is already running and the new
    /// spawn is farther from the camera than that one, in which case it is
    /// skipped
    /// (`0x10012580`–`0x100125F0`). The nuke jumps to [`NUKE_SLOT`] from the
    /// pool update on its first tick, outside that gate.
    pub fn observe(&mut self, pool: &EffectPool, camera_xz: [f32; 2], ticks_per_frame: i32) {
        // A camera effect ends when its slot no longer holds its spawn and
        // the fade it started has finished, which is the update's clear at
        // `0x10012ACD`.
        if let Some(effect) = self.camera_effect {
            let still_live = pool
                .live_slots()
                .any(|(slot, live)| slot == effect.slot && live.generation == effect.generation);
            if !still_live && self.remaining == 0 {
                self.camera_effect = None;
            }
        }
        for (slot, effect) in pool.live_slots() {
            if self.seen.len() <= slot {
                self.seen.resize(slot + 1, 0);
            }
            if self.seen[slot] == effect.generation {
                continue;
            }
            self.seen[slot] = effect.generation;
            let Some(record) = record_at(effect.index as i32) else {
                continue;
            };
            if effect.index == mercs_sim::effects::SPLASH_INDICES[0] {
                self.fade_to(
                    NUKE_SLOT,
                    record.lifetime_ticks,
                    FadeMode::Instant,
                    ticks_per_frame,
                );
            }
            if !record.flashes() {
                continue;
            }
            let origin = [effect.position.x, effect.position.z];
            if let Some(running) = self.camera_effect {
                let nearer = distance_squared(origin, camera_xz)
                    < distance_squared(running.origin, camera_xz);
                if !nearer {
                    continue;
                }
            }
            self.camera_effect = Some(CameraEffect {
                slot,
                generation: effect.generation,
                origin,
            });
            // `0x1006B64F` adds the offset to `[0x100B1944]`, which is zero
            // until the day clock's first stage, not to the base.
            let target = self.flash_base as i64 + i64::from(record.palette_slot_offset);
            if let Ok(target) = usize::try_from(target)
                && target < SLOT_COUNT
            {
                self.fade_to(
                    target,
                    record.lifetime_ticks,
                    FadeMode::Flash,
                    ticks_per_frame,
                );
            }
        }
    }
}

/// The opening fade's lever: `on` (the default in both presets) or `off`.
pub const OPENING_FADE_ENV: &str = "MERCS_OPENING_FADE";
/// The opening fade's pace: `even` (the default in both presets) or
/// `recovered`. See [`OpeningPace`].
pub const OPENING_FADE_PACE_ENV: &str = "MERCS_OPENING_FADE_PACE";
/// **A test hook, not a setting**: milliseconds the window holds before the
/// frame the day clock's first stage lands on, so that frame carries a
/// stall's ticks (64 at most, the accumulator's cap). The self-test adds them
/// to that frame's time instead. See [`OpeningFade::stall_due`].
pub const OPENING_STALL_ENV: &str = "MERCS_OPENING_STALL_MS";

/// **The even opening's length**: the first stage's fade, 362 ticks (16-bit
/// `0x1001F6F8`, 8-bit `0x100160B1`), at the simulation's 5,494 µs a tick,
/// 1.989 s. It is what the recovered fade takes at any steady pacing: its
/// step count is the duration over the stage frame's ticks, at least one
/// and twenty with none (16-bit `0x1006B525`–`0x1006B58D`, 8-bit
/// `0x1005FF3F`–`0x1005FF71`), and it steps once a frame, so a frame rate
/// whose frames all carry the stage frame's ticks runs it in 362 ticks; at
/// the original's measured 2.5 ticks a frame, 144 steps (C5).
pub const EVEN_OPENING_MICROSECONDS: u64 =
    FIRST_STAGE_FADE_TICKS as u64 * crate::SIMULATION_STEP_MICROSECONDS;
/// The most of one frame's time the even opening counts: 0.05 s, twenty
/// frames a second, the dash glance's own cap (N15). A stall holds the fade
/// where it stands rather than carrying it on.
pub const EVEN_STEP_CAP_MICROSECONDS: u64 = 50_000;

/// **How the opening's black falls** (C5; the owner, Q53: "it probably
/// should be pretty smooth, so we might go against the recovered rule on
/// that detail"; Q13: "Lets just ensure that it works properly as
/// intended").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningPace {
    /// **Evenly, over [`EVEN_OPENING_MICROSECONDS`] of the frames' own
    /// time** from the frame the day clock's first stage lands on: whatever
    /// that frame's ticks and whatever the frame rate. A frame counts its
    /// time up to [`EVEN_STEP_CAP_MICROSECONDS`], and one of more than twice
    /// the last frame's counts as the last frame's, so a stall neither
    /// shortens nor skips it. This project's, the default in both presets.
    Even,
    /// **The recovered step count**: the 362 ticks over the ticks of the
    /// frame the stage lands on, a step a frame, twenty with none. Falls
    /// fast and then slowly where the stage frame carries none, and a stall
    /// at that frame shortens it to a few frames. N15's opening, unchanged.
    Recovered,
}

impl OpeningPace {
    /// The lever's word: `even` or nothing is [`Self::Even`], `recovered`
    /// is [`Self::Recovered`]; anything else is said and is even.
    #[must_use]
    pub fn from_word(word: Option<&str>) -> (Self, Option<String>) {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            None | Some("" | "even") => (Self::Even, None),
            Some("recovered") => (Self::Recovered, None),
            Some(other) => (
                Self::Even,
                Some(format!(
                    "palette: {OPENING_FADE_PACE_ENV}={other} is not even or recovered; the opening fade is even"
                )),
            ),
        }
    }

    /// The lever's word for this pace.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Even => "even",
            Self::Recovered => "recovered",
        }
    }
}

/// **What a frame's tail does with the palette**: read the composed picture
/// back through the display ([`PaletteState::read_back_due`]), then blend
/// `transition` over it. Either, both or neither; both only while the even
/// opening's black lies over a read-back fade of the preset's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameFade {
    pub read_back: bool,
    pub transition: Option<mercs_render::palette::Transition>,
}

/// **The opening fade-in from black, shown in both presets** (N15; the
/// owner, 2026-10-05: "Titanium edition doesn't have the fade in from
/// black, but the original game does, so yes, let's add it to classic as
/// well"). This project's, not the original's: a wrapper over
/// [`PaletteState`], which it reads and never steps or changes.
///
/// Both builds open a mission on the neutral slot (`0x1006B802`, 8-bit
/// `0x100601C0`) and fade from it to the day clock's first stage over 362
/// ticks (`0x1001F6F8`, 8-bit `0x100160B1`), and an eight-bit display shows
/// that palette directly: a fade from black. Titanium's true-colour frame
/// shows none of it, and nor did Classic here, whose read-back path shows
/// no hold. So **the opening** is the span from the first stepped frame to
/// the first frame [`PaletteState::analytic_transition`] has nothing to
/// show; it is latched, so nothing after it is taken for it. Inside it a
/// frame shows exactly what the Enhanced analytic fade shows (N05: black
/// before the first stage, then the weight falling, a flash spawned in the
/// opening carried as black); outside it each preset's own path is
/// untouched, the nuke's flash, the damage dips and the stage changes
/// among them.
///
/// `MERCS_OPENING_FADE=off` shows the opening as the Titanium reference
/// does, at full colour from the first frame, under either preset.
///
/// **Its pace** (C5, [`OpeningPace`]): by default the black falls evenly
/// over [`EVEN_OPENING_MICROSECONDS`] of the frames' own time, counted by
/// [`Self::step`], in place of the recovered fade's step count, which this
/// still reads to know when the palette's own opening is over. While the
/// recovered opening runs, the even black stands in for it; once it is
/// over and the even black still falls, any fade of the preset's own (a
/// flash, a dip, the nuke) shows under it. `MERCS_OPENING_FADE_PACE=
/// recovered` shows N15's opening frame for frame.
#[derive(Debug, Clone)]
pub struct OpeningFade {
    shown: bool,
    pace: OpeningPace,
    /// The recovered opening's latch: set on the first stepped frame the
    /// analytic fade has nothing to show.
    ended: std::cell::Cell<bool>,
    /// The even clock: frame time counted since the day clock's first
    /// stage, µs, at most [`EVEN_OPENING_MICROSECONDS`].
    elapsed: u64,
    /// The last stepped frame's own time, µs, before any counting rule.
    previous: Option<u64>,
    /// This frame's time as the window measured it, for the next step.
    fed: Option<u64>,
    /// Frames stepped so far.
    stepped: u32,
    /// [`OPENING_STALL_ENV`]'s stall, and whether it has been taken.
    stall: Option<std::time::Duration>,
    stalled: bool,
}

impl OpeningFade {
    /// The opening shown (`true`) or left at full colour, at `pace`.
    #[must_use]
    pub fn new(shown: bool, pace: OpeningPace) -> Self {
        Self {
            shown,
            pace,
            ended: std::cell::Cell::new(false),
            elapsed: 0,
            previous: None,
            fed: None,
            stepped: 0,
            stall: None,
            stalled: false,
        }
    }

    /// The lever's word: `on`, `1` or nothing shows the opening, `off` or
    /// `0` does not; anything else is said and shows it. At the even pace.
    #[must_use]
    pub fn from_word(word: Option<&str>) -> (Self, Option<String>) {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            None | Some("" | "on" | "1") => (Self::new(true, OpeningPace::Even), None),
            Some("off" | "0") => (Self::new(false, OpeningPace::Even), None),
            Some(other) => (
                Self::new(true, OpeningPace::Even),
                Some(format!(
                    "palette: {OPENING_FADE_ENV}={other} is not on or off; the opening fade is shown"
                )),
            ),
        }
    }

    /// The three levers' words: [`OPENING_FADE_ENV`], [`OPENING_FADE_PACE_ENV`]
    /// and the test hook [`OPENING_STALL_ENV`], with what each could not read.
    #[must_use]
    pub fn from_words(
        fade: Option<&str>,
        pace: Option<&str>,
        stall: Option<&str>,
    ) -> (Self, Vec<String>) {
        let (mut opening, warning) = Self::from_word(fade);
        let (pace, pace_warning) = OpeningPace::from_word(pace);
        opening.pace = pace;
        let mut warnings: Vec<String> = warning.into_iter().chain(pace_warning).collect();
        match stall.map(str::trim).filter(|w| !w.is_empty()) {
            None => {}
            Some(word) => match word.parse::<u64>() {
                Ok(0) => {}
                Ok(ms) => opening.stall = Some(std::time::Duration::from_millis(ms)),
                Err(_) => warnings.push(format!(
                    "palette: {OPENING_STALL_ENV}={word} is not a count of milliseconds; no stall"
                )),
            },
        }
        (opening, warnings)
    }

    /// [`Self::from_words`] over the environment.
    #[must_use]
    pub fn from_env() -> (Self, Vec<String>) {
        let var = |name: &str| std::env::var(name).ok();
        Self::from_words(
            var(OPENING_FADE_ENV).as_deref(),
            var(OPENING_FADE_PACE_ENV).as_deref(),
            var(OPENING_STALL_ENV).as_deref(),
        )
    }

    /// Whether the opening is shown.
    #[must_use]
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// How the opening's black falls.
    #[must_use]
    pub fn pace(&self) -> OpeningPace {
        self.pace
    }

    /// The test hook's stall, if one is asked for.
    #[must_use]
    pub fn stall(&self) -> Option<std::time::Duration> {
        self.stall
    }

    /// The even clock: frame time counted since the first stage, µs.
    #[must_use]
    pub fn elapsed_microseconds(&self) -> u64 {
        self.elapsed
    }

    /// Whether the even pace decides the opening's black: shown, and even.
    fn even(&self) -> bool {
        self.shown && self.pace == OpeningPace::Even
    }

    /// Whether the opening is over, as far as this has seen: the recovered
    /// opening's latch, and at the even pace the even clock run out too.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended.get() && !(self.even() && self.elapsed < EVEN_OPENING_MICROSECONDS)
    }

    /// **This frame's time as the window measured it**, µs, for the next
    /// [`Self::step`]: the interval the frame is shown for, the VR
    /// runtime's under VR. A step nothing was fed for counts its frame's
    /// ticks at 5,494 µs each.
    pub fn feed_microseconds(&mut self, micros: u64) {
        self.fed = Some(micros);
    }

    /// **One stepped frame**, after the palette's own [`PaletteState::frame`]
    /// and with that frame's ticks: the even clock advanced by the frame's
    /// time, counted as [`OpeningPace::Even`] says, from the frame the day
    /// clock's first stage lands on (the base is no longer the neutral) —
    /// that frame's own time included, as the recovered fade takes its first
    /// step on it; and the recovered opening's end seen. Call it on every
    /// frame the palette is stepped.
    pub fn step(&mut self, palette: &PaletteState, due: u32) {
        let raw = self
            .fed
            .take()
            .unwrap_or(u64::from(due) * crate::SIMULATION_STEP_MICROSECONDS);
        let counted = match self.previous {
            Some(previous) if previous > 0 && raw > 2 * previous => previous,
            _ => raw,
        }
        .min(EVEN_STEP_CAP_MICROSECONDS);
        self.previous = Some(raw);
        self.stepped = self.stepped.saturating_add(1);
        if palette.started() && palette.base() != NEUTRAL_SLOT {
            self.elapsed = (self.elapsed + counted).min(EVEN_OPENING_MICROSECONDS);
        }
        let _ = self.running(palette);
    }

    /// **The even clock run to its end**, as the self-test steps the
    /// palette's own fade out before it judges a frame's light.
    pub fn step_out(&mut self) {
        self.elapsed = EVEN_OPENING_MICROSECONDS;
    }

    /// **The test hook's stall, due now**: once, before the frame the day
    /// clock's first stage lands on — two frames stepped and the base still
    /// the neutral — when [`OPENING_STALL_ENV`] asks for one.
    pub fn stall_due(&mut self, palette: Option<&PaletteState>) -> Option<std::time::Duration> {
        let stall = self.stall?;
        if self.stalled || self.stepped != 2 || palette?.base() != NEUTRAL_SLOT {
            return None;
        }
        self.stalled = true;
        Some(stall)
    }

    /// **The even opening's black this frame**: the neutral's constant at a
    /// weight falling evenly from full, at the first stage, to nothing
    /// [`EVEN_OPENING_MICROSECONDS`] later, and full before the stage.
    /// `None` at the recovered pace, with the opening not shown, before the
    /// first stepped frame, once the clock has run out, and where the
    /// neutral slot is not one colour (no opening to show).
    #[must_use]
    pub fn even_transition(
        &self,
        palette: &PaletteState,
    ) -> Option<mercs_render::palette::Transition> {
        if !self.even() || !palette.started() || self.elapsed >= EVEN_OPENING_MICROSECONDS {
            return None;
        }
        let constant = palette
            .slots()
            .palette(NEUTRAL_SLOT)
            .and_then(|neutral| constant_of(&neutral.bytes_6bit()))?;
        let left = EVEN_OPENING_MICROSECONDS - self.elapsed;
        let weight = (left * 255 + EVEN_OPENING_MICROSECONDS / 2) / EVEN_OPENING_MICROSECONDS;
        Some(mercs_render::palette::Transition {
            constant,
            weight: u8::try_from(weight).unwrap_or(u8::MAX),
        })
    }

    /// What the palette trace adds for the opening: the even clock, at the
    /// even pace; nothing at the recovered pace, so its lines read as N15's.
    #[must_use]
    pub fn trace_note(&self) -> String {
        if self.even() {
            format!(
                " opening even {} of {} us",
                self.elapsed, EVEN_OPENING_MICROSECONDS
            )
        } else {
            String::new()
        }
    }

    /// **The opening's transition this frame**, while the opening runs:
    /// `None` before the first stepped frame and from the first frame the
    /// analytic fade has nothing to show, which ends it for good. Call it
    /// every frame the palette is stepped, so it sees the end.
    pub fn running(&self, palette: &PaletteState) -> Option<mercs_render::palette::Transition> {
        if self.ended.get() || !palette.started() {
            return None;
        }
        let transition = palette.analytic_transition();
        if transition.is_none() {
            self.ended.set(true);
        }
        transition
    }

    /// **What the frame does with the palette.** At the recovered pace, or
    /// with the opening not shown, as N15 has it: the recovered opening's
    /// transition while it runs and is shown; nothing while it runs and is
    /// not; after it, the analytic fade where `analytic_fades` (Enhanced)
    /// asks for it and nothing otherwise (Classic); and the read-back only
    /// where no transition is shown and [`PaletteState::read_back_due`].
    ///
    /// **At the even pace**, while the recovered opening runs its black is
    /// replaced by [`Self::even_transition`], and nothing of the palette's
    /// own leg is shown or read back, as it was not before; after it, the
    /// preset's own decision as above, with the even black, while it still
    /// falls, blended over it. A frame the palette has not stepped is the
    /// recovered pace's.
    #[must_use]
    pub fn frame_fade(&self, palette: &PaletteState, analytic_fades: bool) -> FrameFade {
        let recovered = self.running(palette);
        if !self.even() || !palette.started() {
            let transition = match recovered {
                Some(transition) => self.shown.then_some(transition),
                None if analytic_fades => palette.analytic_transition(),
                None => None,
            };
            return FrameFade {
                read_back: transition.is_none() && palette.read_back_due(),
                transition,
            };
        }
        let (own, read_back) = if recovered.is_some() {
            (None, false)
        } else {
            let own = analytic_fades
                .then(|| palette.analytic_transition())
                .flatten();
            (own, own.is_none() && palette.read_back_due())
        };
        let transition = match (own, self.even_transition(palette)) {
            (Some(under), Some(over)) => Some(blend_over(under, over)),
            (own, even) => even.or(own),
        };
        FrameFade {
            read_back,
            transition,
        }
    }

    /// **What the frame shows of the palette as arithmetic**:
    /// [`Self::frame_fade`]'s transition. `None` leaves the frame to the
    /// read-back path, as before.
    #[must_use]
    pub fn frame_transition(
        &self,
        palette: &PaletteState,
        analytic_fades: bool,
    ) -> Option<mercs_render::palette::Transition> {
        self.frame_fade(palette, analytic_fades).transition
    }
}

/// `over` blended on top of `under`, as one transition: the picture's share
/// is what both leave, `(1 - a)(1 - b)`, and the constant is the two
/// constants in the shares they keep. Two analytic passes in one frame would
/// share the device's one fade texel, so the even opening's black over an
/// Enhanced flash is folded into one.
fn blend_over(
    under: mercs_render::palette::Transition,
    over: mercs_render::palette::Transition,
) -> mercs_render::palette::Transition {
    let a = f32::from(under.weight) / 255.0;
    let b = f32::from(over.weight) / 255.0;
    let weight = 1.0 - (1.0 - a) * (1.0 - b);
    if weight <= 0.0 {
        return over;
    }
    let constant = std::array::from_fn(|c| {
        let mixed = f32::from(under.constant[c]) * a * (1.0 - b) + f32::from(over.constant[c]) * b;
        (mixed / weight).round().clamp(0.0, 255.0) as u8
    });
    mercs_render::palette::Transition {
        constant,
        weight: (weight * 255.0).round().clamp(0.0, 255.0) as u8,
    }
}

fn distance_squared(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dz = a[1] - b[1];
    dx * dx + dz * dz
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::movement::Vector3;

    fn flat(value: u8) -> Palette {
        Palette::from_6bit_bytes(&[value; PALETTE_LEN])
    }

    /// A six-bit gradient palette: entry `i` is `[i / 4, i / 8, 63 - i / 4]`
    /// offset by `shift`, wrapped, so no two bases are alike and none is one
    /// colour.
    fn graded(shift: u8) -> Palette {
        let mut bytes = [0u8; PALETTE_LEN];
        for (i, entry) in bytes.chunks_exact_mut(3).enumerate() {
            let i = i as u8;
            entry[0] = (i / 4 + shift) % 64;
            entry[1] = (i / 8 + shift) % 64;
            entry[2] = (63 - i / 4 + shift) % 64;
        }
        Palette::from_6bit_bytes(&bytes)
    }

    /// The archive's shape: full palettes at the bases and their flash
    /// slots (the flash slots equal to their base, as shipped), black at
    /// the neutral slot, white at the nuke's.
    fn shaped() -> PaletteSlots {
        let mut ids = [-1i16; SLOT_COUNT];
        let mut palettes = HashMap::new();
        for (slot, palette) in [
            (0usize, graded(0)),
            (1, graded(0)),
            (2, graded(0)),
            (4, graded(11)),
            (8, graded(23)),
            (16, flat(0)),
            (18, flat(63)),
        ] {
            let id = 200 + slot as i16;
            ids[slot] = id;
            palettes.insert(id, palette);
        }
        PaletteSlots { ids, palettes }
    }

    fn transition(state: &PaletteState) -> Option<([u8; 3], u8)> {
        state.analytic_transition().map(|t| (t.constant, t.weight))
    }

    /// The opening fade is a transition from black whose weight falls from
    /// full to nothing over the fade, and is gone when the fade is.
    #[test]
    fn the_opening_fade_is_analytic_from_black() {
        let mut state = PaletteState::new(shaped());
        assert_eq!(transition(&state), None, "no frame has run");
        state.frame(3, 3);
        state.frame(6, 3);
        assert!(!state.fading());
        assert_eq!(
            transition(&state),
            Some(([0, 0, 0], 255)),
            "the warm-up frames show the neutral: black"
        );
        state.frame(9, 3);
        assert!(state.fading());
        // The clock starts the fade and the same frame steps it once.
        let (constant, weight) = transition(&state).expect("the opening fade");
        assert_eq!(constant, [0, 0, 0]);
        assert!(weight >= 250, "one step in: {weight}");
        // 120 steps; sixty of them are half way.
        for tick in (12..=189).step_by(3) {
            state.frame(tick, 3);
        }
        let (constant, weight) = transition(&state).expect("still fading");
        assert_eq!(constant, [0, 0, 0]);
        assert!((120..=136).contains(&weight), "half way: {weight}");
        for tick in (192..=372).step_by(3) {
            state.frame(tick, 3);
        }
        assert!(!state.fading());
        assert_eq!(transition(&state), None);
    }

    /// The nuke's jump is the white constant at full weight, and its return
    /// the same constant fading out; a stage change and an effect's flash
    /// between equal tables are not analytic.
    #[test]
    fn the_nukes_flash_is_analytic_from_white_and_a_stage_change_is_not() {
        let mut state = PaletteState::new(shaped());
        for tick in (3..=372).step_by(3) {
            state.frame(tick, 3);
        }
        assert!(state.on_base());
        assert!(state.fade_to(18, 3_620, FadeMode::Instant, 3));
        state.frame(375, 3);
        assert!(state.flashing());
        assert_eq!(state.current(), 18);
        // Six-bit 63 widens to 252, as the display shows it.
        assert_eq!(transition(&state), Some(([252, 252, 252], 255)), "the jump");
        for _ in 0..300 {
            state.frame(378, 3);
        }
        let (constant, weight) = transition(&state).expect("returning");
        assert_eq!(constant, [252, 252, 252]);
        assert!(weight < 255 && weight > 0, "on its way back: {weight}");
        for _ in 0..2_000 {
            state.frame(378, 3);
        }
        assert!(!state.fading());
        assert_eq!(transition(&state), None);

        // An effect's flash to a slot equal to the base: neither table is
        // one colour.
        assert!(state.fade_to(1, 362, FadeMode::Flash, 3));
        assert!(state.flashing());
        assert_eq!(transition(&state), None);
        for _ in 0..200 {
            state.frame(378, 3);
        }
        assert!(!state.fading());
        // A stage change between two full palettes.
        state.set_base(4, 2_715, 3);
        assert!(state.fading() && !state.flashing());
        assert_eq!(transition(&state), None);
    }

    /// Slots 0, 1, 2, 16 and 18 as flat palettes at 10, 40, 50, 20 and 63.
    fn slots() -> PaletteSlots {
        let mut ids = [-1i16; SLOT_COUNT];
        let mut palettes = HashMap::new();
        // The three bases the day clock steps between, the two flash slots
        // above the noon base, the neutral opening slot and the nuke's.
        for (slot, value) in [
            (0usize, 10u8),
            (1, 40),
            (2, 50),
            (4, 30),
            (8, 5),
            (12, 60),
            (16, 20),
            (18, 63),
        ] {
            let id = 100 + slot as i16;
            ids[slot] = id;
            palettes.insert(id, flat(value));
        }
        PaletteSlots { ids, palettes }
    }

    fn level(state: &PaletteState) -> u8 {
        state.display()[0][0] >> 2
    }

    /// A mission opens on the neutral slot and, after two warm-up frames,
    /// fades to the noon stage's slot over 362 ticks.
    #[test]
    fn the_day_clock_opens_a_mission_on_slot_zero_after_a_short_fade() {
        let mut state = PaletteState::new(slots());
        assert_eq!(state.current(), NEUTRAL_SLOT);
        assert_eq!(level(&state), 20);
        state.frame(3, 3);
        state.frame(6, 3);
        assert!(!state.fading(), "warm-up frames start nothing");
        state.frame(9, 3);
        assert!(state.fading());
        assert_eq!(state.base(), 0);
        // 362 ticks at 3 a frame is 120 steps from 20 to 10.
        for tick in (12..=372).step_by(3) {
            state.frame(tick, 3);
        }
        assert!(!state.fading());
        assert_eq!(level(&state), 10);
        assert!(state.on_base());
        assert_eq!(state.current(), 0);
    }

    fn opened() -> PaletteState {
        let mut state = PaletteState::new(slots());
        for tick in (3..=372).step_by(3) {
            state.frame(tick, 3);
        }
        assert!(state.on_base());
        state
    }

    /// **Light amplification fades to slot 12 over a second, holds the day
    /// clock, and hands back to the clock's stage over another second**
    /// (`0x1001F733`, `0x1001F6A1`). The picture is read back from the base
    /// it engaged from for the whole of it.
    #[test]
    fn light_amplification_holds_slot_twelve_and_hands_back_to_the_clock() {
        let mut state = opened();
        assert!(state.set_light_amplification(true, 3));
        assert!(!state.set_light_amplification(true, 3), "already on");
        assert_eq!(state.base(), LIGHT_AMPLIFICATION_SLOT);
        assert!(state.light_view());
        assert_eq!(
            state.composition_palette(),
            state.slots().palette(0).map(Palette::widened_table)
        );
        let mut tick = 372;
        // 181 ticks at three a frame.
        for _ in 0..61 {
            tick += 3;
            state.frame(tick, 3);
        }
        assert_eq!(level(&state), 60, "on slot 12");
        // A day later the clock would have moved on; it holds.
        for _ in 0..2_000 {
            tick += 3;
            state.frame(tick, 3);
        }
        assert_eq!(state.base(), LIGHT_AMPLIFICATION_SLOT, "the clock holds");

        assert!(!state.set_light_amplification(false, 3), "off says nothing");
        assert!(state.light_amplification(), "the flag waits for the clock");
        tick += 3;
        state.frame(tick, 3);
        assert!(!state.light_amplification());
        assert_ne!(state.base(), LIGHT_AMPLIFICATION_SLOT);
        assert!(state.light_view(), "still fading back");
        for _ in 0..61 {
            tick += 3;
            state.frame(tick, 3);
        }
        assert!(!state.light_view(), "back on the clock's stage");
    }

    /// Run the clock to a mission tick and through the fade any stage change
    /// started, at three ticks a frame; whether a fade started, and the
    /// ticks it took.
    fn advance_to(state: &mut PaletteState, tick: i32) -> (bool, i32) {
        state.frame(tick, 3);
        let started = state.fading();
        let mut taken = 0;
        let mut now = tick;
        while state.fading() {
            now += 3;
            taken += 3;
            state.frame(now, 3);
            assert!(taken < 10_000, "a stage fade runs on");
        }
        (started, taken)
    }

    /// **The day clock's later stages.** Noon opens on slot 0; at 17:00 the
    /// clock fades to slot 4 over 3,620 ticks, at 19:00 to slot 8 over
    /// 2,715, at 05:00 the next morning back to slot 4 over 2,715, and at
    /// 07:00 to slot 0 over 2,715 — the table at `0x10090120` with the
    /// thresholds at `0x1001F4F0`, checked every 1,810 ticks. A check that
    /// finds the same stage starts nothing.
    #[test]
    fn the_day_clock_fades_through_its_later_stages_at_their_hours() {
        let mut state = opened();
        let hour_ticks = 3_600 * TICKS_PER_SECOND;
        assert_eq!(state.base(), 0);

        // 16:59 from noon: still stage 1, nothing starts.
        let (started, _) = advance_to(&mut state, 5 * hour_ticks - 200 * TICKS_PER_SECOND);
        assert!(!started, "no change before seventeen hundred");
        assert_eq!(state.base(), 0);

        let expected = [
            (5, 4, 3_620),  // 17:00, stage 2: slot 4, the long dusk fade
            (7, 8, 2_715),  // 19:00, stage 3: slot 8
            (17, 4, 2_715), // 05:00, stage 0: slot 4
            (19, 0, 2_715), // 07:00, stage 1: slot 0
        ];
        for (hours_after_noon, slot, duration) in expected {
            let tick = hours_after_noon * hour_ticks + STAGE_CHECK_INTERVAL;
            let (started, taken) = advance_to(&mut state, tick);
            assert!(
                started,
                "a stage change at {hours_after_noon} hours after noon"
            );
            assert_eq!(state.base(), slot, "the stage's slot");
            assert_eq!(state.current(), slot);
            // The fade's steps are the duration over the frame's ticks; the
            // clock's own step rounding puts the end within a frame or two.
            assert!(
                (taken - duration).abs() <= 6,
                "the stage's fade: {taken} ticks against {duration}"
            );
            let (again, _) = advance_to(&mut state, tick + 2 * STAGE_CHECK_INTERVAL);
            assert!(!again, "the same stage on the next check starts nothing");
        }
    }

    /// A flash halves its duration, fades up to the offset slot, then fades
    /// back over the same count, and the base is reloaded exactly.
    #[test]
    fn a_flash_goes_up_over_half_the_duration_and_back_over_the_other_half() {
        let mut state = opened();
        assert!(state.fade_to(1, 60, FadeMode::Flash, 3));
        // 60 halved is 30 ticks, 10 steps up from 10 to 40 by 3 a step.
        let mut seen = Vec::new();
        for i in 0..10 {
            state.frame(400 + i * 3, 3);
            seen.push(level(&state));
        }
        assert_eq!(seen, [13, 16, 19, 22, 25, 28, 31, 34, 37, 40]);
        assert!(state.fading(), "the return leg is running");
        for i in 10..20 {
            state.frame(400 + i * 3, 3);
        }
        assert_eq!(level(&state), 10);
        assert!(!state.fading());
        assert!(state.on_base());
        assert_eq!(state.current(), 0);
    }

    /// The opening fade is a hold and not a flash, so nothing is read back
    /// through it; a flash is one through both of its legs, and so is the
    /// nuke's; a hold that takes a flash over ends the read-back.
    #[test]
    fn only_a_flash_is_read_back_and_a_hold_is_not() {
        let mut state = PaletteState::new(slots());
        for tick in (3..=372).step_by(3) {
            state.frame(tick, 3);
            assert!(!state.flashing(), "the opening fade at tick {tick}");
        }
        assert!(state.on_base());
        assert!(state.fade_to(1, 60, FadeMode::Flash, 3));
        for i in 0..20 {
            state.frame(400 + i * 3, 3);
            assert_eq!(state.flashing(), i < 19, "leg frame {i}");
        }
        assert!(!state.flashing());
        assert!(state.fade_to(NUKE_SLOT, 30, FadeMode::Instant, 3));
        state.frame(500, 3);
        assert!(state.flashing(), "the nuke's return leg");
        assert!(state.fade_to(2, 30, FadeMode::Hold, 3));
        assert!(state.fading());
        assert!(!state.flashing(), "a hold took the flash over");
    }

    /// A second flash while one runs is refused; a hold takes over from where
    /// the blend stands, and when it lands the frame tail reloads the base —
    /// a hold to a slot that is not the base is a transient in the original.
    #[test]
    fn a_running_flash_refuses_another_and_a_hold_takes_over() {
        let mut state = opened();
        assert!(state.fade_to(1, 60, FadeMode::Flash, 3));
        state.frame(400, 3);
        assert_eq!(level(&state), 13);
        assert!(!state.fade_to(2, 60, FadeMode::Flash, 3));
        assert!(!state.fade_to(2, 60, FadeMode::Instant, 3));
        assert!(state.fade_to(2, 30, FadeMode::Hold, 3));
        assert_eq!(state.current(), 0, "not yet arrived");
        // Ten steps from the blend at 13 to 50: the first lands on 16, not on
        // a step from the base.
        state.frame(403, 3);
        assert_eq!(level(&state), 16);
        for i in 2..10 {
            state.frame(400 + i * 3, 3);
        }
        assert_eq!(level(&state), 46);
        assert!(state.fading());
        // The landing frame: the blend reaches 50 and the tail reloads the
        // base in the same frame, as `0x1006B34B` does after `0x1006B3F0`.
        state.frame(430, 3);
        assert!(!state.fading());
        assert_eq!(level(&state), 10);
        assert_eq!(state.current(), 0);
        assert!(state.on_base());
    }

    /// The nuke jumps in one step and returns over the whole duration.
    #[test]
    fn the_nuke_jumps_and_fades_back_over_its_whole_lifetime() {
        let mut state = opened();
        assert!(state.fade_to(NUKE_SLOT, 30, FadeMode::Instant, 3));
        state.frame(400, 3);
        assert_eq!(level(&state), 63, "one step, on the slot");
        assert!(state.fading(), "returning over ten steps");
        for i in 1..=10 {
            state.frame(400 + i * 3, 3);
        }
        assert_eq!(level(&state), 10);
        assert!(state.on_base());
    }

    /// The spawns that flash: a missile impact flashes base plus one, a laser
    /// impact does not, and the nuke flashes the absolute slot.
    #[test]
    fn a_spawn_flashes_when_its_record_says_so() {
        let mut state = opened();
        let mut pool = EffectPool::bind([0, 3, 22]);
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        pool.spawn(0, at, None);
        state.observe(&pool, [0.0, 0.0], 3);
        assert!(!state.fading(), "a laser impact has no camera effect");
        pool.spawn(3, at, None);
        state.observe(&pool, [0.0, 0.0], 3);
        assert!(state.fading());
        assert_eq!(state.target, 1, "base plus the record's offset");
        // Halved lifetime 253 → 126 ticks at 3 a frame is 42 steps.
        assert_eq!(state.remaining, 42);
        assert_eq!(state.return_steps, 42);
        // The same spawn seen again does not flash again.
        state.observe(&pool, [0.0, 0.0], 3);
        assert_eq!(state.remaining, 42);

        let mut fresh = opened();
        let mut nuke = EffectPool::bind([22]);
        nuke.spawn(22, at, None);
        fresh.observe(&nuke, [0.0, 0.0], 3);
        assert_eq!(fresh.target, NUKE_SLOT);
        assert_eq!(fresh.remaining, 1);
        assert_eq!(fresh.return_steps, 1810 / 3);
    }

    /// While a camera effect runs, only a nearer spawn takes over.
    #[test]
    fn a_farther_spawn_does_not_take_over_a_running_camera_effect() {
        let mut state = opened();
        let mut pool = EffectPool::bind([3, 3]);
        let near = Vector3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        };
        let far = Vector3 {
            x: 5_000.0,
            y: 0.0,
            z: 0.0,
        };
        pool.spawn(3, near, None);
        state.observe(&pool, [0.0, 0.0], 3);
        let running = state.camera_effect;
        assert!(running.is_some());
        pool.spawn(3, far, None);
        state.observe(&pool, [0.0, 0.0], 3);
        assert_eq!(state.camera_effect, running, "the farther spawn is skipped");
    }

    /// [`shaped`] with slot 17 the archive's `ZAPPED`: red (63, 0, 0) but
    /// the grey ramp, as every `PALG` names it.
    fn with_zapped() -> PaletteSlots {
        let mut slots = shaped();
        let mut bytes = [0u8; PALETTE_LEN];
        for (i, entry) in bytes.chunks_exact_mut(3).enumerate() {
            let grey = (i as u8).saturating_sub(192);
            entry.copy_from_slice(&if i < 240 { [63, 0, 0] } else { [grey; 3] });
        }
        slots.ids[17] = 100;
        slots.palettes.insert(100, Palette::from_6bit_bytes(&bytes));
        slots
    }

    /// **A flash spawned in the opening frames is black-led** (N05, the
    /// owner's "from black, not from red"). The spawner adds its offset to
    /// `[0x100B1944]`, zero until the day clock's first stage, so a missile
    /// impact before it flashes slot 1, not 17; the stage's hold takes the
    /// flash over where it stands; and the whole opening is black over the
    /// picture at a weight that only falls, with nothing read back.
    #[test]
    fn a_flash_in_the_opening_frames_fades_in_from_black() {
        let mut state = PaletteState::new(with_zapped());
        let mut pool = EffectPool::bind([3]);
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        assert_eq!(state.base(), NEUTRAL_SLOT);
        assert_eq!(state.flash_base(), 0);
        pool.spawn(3, at, None);
        state.observe(&pool, [0.0, 0.0], 12);
        assert!(state.flashing());
        assert_eq!(state.target, 1, "the flash base's slot plus one, not 17");
        let mut last = 255u8;
        let mut tick = 12;
        let mut frames = 0;
        loop {
            state.frame(tick, 3);
            tick += 3;
            frames += 1;
            if !state.fading() {
                break;
            }
            assert!(!state.read_back_due(), "frame {frames}: nothing read back");
            let (constant, weight) = transition(&state).expect("analytic throughout");
            assert_eq!(constant, [0, 0, 0], "frame {frames}: black, not red");
            assert!(weight <= last, "frame {frames}: {weight} after {last}");
            last = weight;
            assert!(frames < 400);
        }
        assert_eq!(state.base(), 0, "the stage took the flash over");
        assert_eq!(state.flash_base(), 0);
        assert!(state.on_base());
        assert_eq!(transition(&state), None);
    }

    /// **The defect's control**: the same opening with the flash base taken
    /// as the base, as this client had it until N05 — the flash reaches 17
    /// and the stage's hold fades in from red. The model above is what
    /// stops that, not the fixture.
    #[test]
    fn a_flash_from_the_neutral_base_would_reach_the_red_slot() {
        let mut state = PaletteState::new(with_zapped());
        assert!(state.fade_to(NEUTRAL_SLOT + 1, 253, FadeMode::Flash, 12));
        state.frame(12, 3);
        state.frame(15, 3);
        state.frame(18, 3);
        assert_eq!(state.base(), 0, "the stage has taken it over");
        let (constant, _) = transition(&state).expect("analytic");
        assert!(
            constant[0] > 0 && constant[1] == 0 && constant[2] == 0,
            "a red constant: {constant:?}"
        );
    }

    /// **Damage feedback still tints, after the opening**: the dip on a
    /// blow (`0x10032872`, the 16-bit build's slot 16) darkens towards black
    /// and returns; a flash to slot 17 — the 8-bit build's dip — is red; and
    /// a flash after the stage is read back from the base when it is not
    /// one constant over it.
    #[test]
    fn a_damage_tint_still_tints_after_the_opening() {
        let mut state = PaletteState::new(with_zapped());
        for tick in (3..=372).step_by(3) {
            state.frame(tick, 3);
        }
        assert!(state.on_base());
        assert_eq!(state.flash_base(), 0);
        // The dip: 72 ticks for a first blow, out to black and back.
        assert!(state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3));
        let mut peak = 0u8;
        let mut tick = 375;
        while state.fading() {
            state.frame(tick, 3);
            tick += 3;
            if let Some((constant, weight)) = transition(&state) {
                assert_eq!(constant, [0, 0, 0]);
                peak = peak.max(weight);
            }
        }
        assert!(peak >= 240, "the dip reaches black: {peak}");
        assert!(state.on_base());
        // The red one.
        assert!(state.fade_to(17, 72, FadeMode::Flash, 3));
        state.frame(tick, 3);
        let (constant, weight) = transition(&state).expect("analytic red");
        assert_eq!(constant, [252, 0, 0]);
        assert!(weight > 0);
        while state.fading() {
            tick += 3;
            state.frame(tick, 3);
        }
        // An effect's flash between equal tables is read back, as before.
        assert!(state.fade_to(1, 60, FadeMode::Flash, 3));
        assert!(state.read_back_due());
        assert_eq!(transition(&state), None);
    }

    fn shown(fade: &OpeningFade, state: &PaletteState, analytic: bool) -> Option<([u8; 3], u8)> {
        fade.frame_transition(state, analytic)
            .map(|t| (t.constant, t.weight))
    }

    /// **Classic opens black-led** (N15): with the opening shown and the
    /// analytic fades off, the first stepped frame is black at full weight,
    /// the constant stays black and its weight only falls until the fade
    /// lands; then the opening is over, and **a dip after it is Classic's
    /// own again**, read back and never shown as arithmetic. A flash spawned
    /// before the first stage is carried as black, as N05 shows it.
    #[test]
    fn classic_opens_black_led_and_keeps_its_own_fades_after() {
        for early_flash in [false, true] {
            let mut state = PaletteState::new(with_zapped());
            let fade = OpeningFade::new(true, OpeningPace::Recovered);
            assert_eq!(shown(&fade, &state, false), None, "no frame has run");
            if early_flash {
                assert!(state.fade_to(state.flash_base() + 1, 253, FadeMode::Flash, 12));
            }
            let mut last = 255u8;
            let mut frames = 0;
            let mut tick = 3;
            loop {
                state.frame(tick, 3);
                tick += 3;
                let Some((constant, weight)) = shown(&fade, &state, false) else {
                    break;
                };
                assert_eq!(constant, [0, 0, 0], "frame {frames}: from black");
                if frames == 0 {
                    // An early flash has taken one step of ten by then.
                    assert!(weight >= 220, "the first frame is black: {weight}");
                }
                assert!(weight <= last, "frame {frames}: {weight} after {last}");
                last = weight;
                frames += 1;
                assert!(frames < 1_000, "the opening never ended");
            }
            assert!(frames > 100, "a fade of {frames} frames");
            assert!(state.on_base() && fade.ended());
            // The dip after the opening: Classic's read-back, not arithmetic.
            assert!(state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3));
            state.frame(tick, 3);
            assert_eq!(shown(&fade, &state, false), None);
            assert!(shown(&fade, &state, true).is_some(), "Enhanced's own");
        }
    }

    /// **`MERCS_OPENING_FADE=off`** shows full colour from the first frame
    /// under either preset, at either pace, and leaves what follows the
    /// opening alone.
    #[test]
    fn the_opening_off_is_full_colour_from_the_first_frame() {
        for (analytic, pace) in [
            (false, OpeningPace::Recovered),
            (true, OpeningPace::Recovered),
            (false, OpeningPace::Even),
            (true, OpeningPace::Even),
        ] {
            let mut state = PaletteState::new(with_zapped());
            let mut fade = OpeningFade::new(false, pace);
            let mut tick = 3;
            while !(state.base() != NEUTRAL_SLOT && state.on_base()) {
                state.frame(tick, 3);
                fade.step(&state, 3);
                tick += 3;
                assert_eq!(shown(&fade, &state, analytic), None, "tick {tick}");
                assert!(!state.read_back_due());
            }
            assert_eq!(shown(&fade, &state, analytic), None);
            assert!(fade.ended());
            assert!(state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3));
            state.frame(tick, 3);
            assert_eq!(shown(&fade, &state, analytic).is_some(), analytic);
        }
    }

    /// **Enhanced is unchanged**: with the opening shown, every frame of the
    /// opening, a nuke and a dip shows exactly the analytic fade.
    #[test]
    fn enhanced_shows_what_the_analytic_fade_shows() {
        let mut state = PaletteState::new(with_zapped());
        let fade = OpeningFade::new(true, OpeningPace::Recovered);
        assert_eq!(shown(&fade, &state, true), transition(&state));
        let mut tick = 3;
        for n in 0..600 {
            if n == 200 {
                assert!(state.fade_to(NUKE_SLOT, 600, FadeMode::Instant, 3));
            }
            if n == 450 {
                assert!(state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3));
            }
            state.frame(tick, 3);
            tick += 3;
            assert_eq!(shown(&fade, &state, true), transition(&state), "frame {n}");
        }
    }

    #[test]
    fn the_opening_lever_reads_on_and_off() {
        for (word, on, warned) in [
            (None, true, false),
            (Some("on"), true, false),
            (Some(" 1 "), true, false),
            (Some("OFF"), false, false),
            (Some("0"), false, false),
            (Some("dark"), true, true),
        ] {
            let (fade, warning) = OpeningFade::from_word(word);
            assert_eq!((fade.shown(), warning.is_some()), (on, warned), "{word:?}");
            assert_eq!(fade.pace(), OpeningPace::Even, "even by default");
        }
    }

    #[test]
    fn the_pace_and_stall_levers_read_their_words() {
        for (word, pace, warned) in [
            (None, OpeningPace::Even, false),
            (Some("even"), OpeningPace::Even, false),
            (Some(" Recovered "), OpeningPace::Recovered, false),
            (Some("smooth"), OpeningPace::Even, true),
        ] {
            let (fade, warnings) = OpeningFade::from_words(None, word, None);
            assert_eq!((fade.pace(), warnings.len()), (pace, usize::from(warned)));
        }
        let (fade, warnings) = OpeningFade::from_words(Some("off"), Some("recovered"), Some("400"));
        assert!(!fade.shown() && warnings.is_empty());
        assert_eq!(fade.pace(), OpeningPace::Recovered);
        assert_eq!(fade.stall(), Some(std::time::Duration::from_millis(400)));
        for word in ["0", ""] {
            assert_eq!(
                OpeningFade::from_words(None, None, Some(word)).0.stall(),
                None
            );
        }
        let (fade, warnings) = OpeningFade::from_words(None, None, Some("long"));
        assert_eq!((fade.stall(), warnings.len()), (None, 1));
    }

    /// The frame time a window at 60 frames a second measures.
    const SIXTY: u64 = 16_667;

    /// One opening flown frame by frame, the window's order: the palette's
    /// frame with that frame's ticks, then the opening's step with the time
    /// the window measured.
    struct Flown {
        /// What each stepped frame showed, from the first.
        shown: Vec<FrameFade>,
        /// The frame the day clock's first stage landed on.
        stage: usize,
        /// The first frame that showed nothing: the opening's end.
        end: usize,
        /// The frame time counted from the stage to the end, µs.
        counted: u64,
    }

    fn fly(pace: OpeningPace, analytic: bool, schedule: impl Fn(usize) -> (u32, u64)) -> Flown {
        let mut state = PaletteState::new(with_zapped());
        let mut fade = OpeningFade::new(true, pace);
        let mut tick = 0;
        let mut shown = Vec::new();
        let mut stage = None;
        let mut counted = 0;
        for n in 0..5_000 {
            let (due, micros) = schedule(n);
            tick += due as i32;
            state.frame(tick, due as i32);
            fade.feed_microseconds(micros);
            fade.step(&state, due);
            if stage.is_none() && state.base() != NEUTRAL_SLOT {
                stage = Some(n);
            }
            if stage.is_some() {
                counted += micros;
            }
            let frame = fade.frame_fade(&state, analytic);
            if frame.transition.is_some() {
                shown.push(frame);
                continue;
            }
            // Over: and nothing shows again until the palette's own opening
            // is over too, however long its leg runs on underneath.
            let end = n;
            for after in n + 1..n + 2_000 {
                if state.on_base() && fade.ended() {
                    break;
                }
                tick += 3;
                state.frame(tick, 3);
                fade.feed_microseconds(SIXTY);
                fade.step(&state, 3);
                assert_eq!(
                    fade.frame_fade(&state, analytic),
                    FrameFade::default(),
                    "frame {after}: nothing after the opening"
                );
            }
            assert!(state.on_base() && fade.ended(), "the opening is over");
            return Flown {
                shown,
                stage: stage.expect("the stage landed"),
                end,
                counted: counted - micros,
            };
        }
        panic!("the opening never ended");
    }

    /// The window's frames at 60 a second, three ticks each, with the
    /// frame the stage lands on (the third) carrying `stage` ticks over
    /// `micros`.
    fn sixty_with_stage(stage: u32, micros: u64) -> impl Fn(usize) -> (u32, u64) {
        move |n| if n == 2 { (stage, micros) } else { (3, SIXTY) }
    }

    /// **The even opening is black-led and even** (C5, the owner's Q53):
    /// black on every frame before the first stage, then a weight that
    /// falls by the same step every frame, two or three 255ths at 60 frames
    /// a second, until the base shows; nothing read back. The same whatever
    /// the frame the stage lands on carries: three ticks, none (the
    /// desktop's, N15), one, or a 400 ms stall's 64 (the VR stand-in's
    /// first eye frame, N05).
    #[test]
    fn the_even_opening_is_black_led_and_even() {
        let steady = fly(OpeningPace::Even, true, sixty_with_stage(3, SIXTY));
        for (label, stage, micros) in [
            ("no tick", 0, SIXTY),
            ("one tick", 1, SIXTY),
            ("a stall", 64, 400_000),
        ] {
            for analytic in [true, false] {
                let flown = fly(OpeningPace::Even, analytic, sixty_with_stage(stage, micros));
                assert_eq!(
                    flown.end - flown.stage,
                    steady.end - steady.stage,
                    "{label}: the same length in frames"
                );
                assert_eq!(flown.shown, steady.shown, "{label}: frame for frame");
            }
        }
        // Black-led: every frame before the stage is the neutral at full.
        for frame in &steady.shown[..steady.stage] {
            let t = frame.transition.expect("shown");
            assert_eq!((t.constant, t.weight), ([0, 0, 0], 255));
        }
        // Even: the weight falls by two or three 255ths a frame, never
        // rises, and nothing is read back.
        let weights: Vec<u8> = steady
            .shown
            .iter()
            .map(|f| {
                assert!(!f.read_back, "nothing read back");
                let t = f.transition.expect("shown");
                assert_eq!(t.constant, [0, 0, 0], "from black");
                t.weight
            })
            .collect();
        for pair in weights[steady.stage - 1..].windows(2) {
            let fall = pair[0] - pair[1];
            assert!((2..=3).contains(&fall), "an even fall: {pair:?}");
        }
        // Its length is the recovered fade's at its usual pacing: 362 ticks.
        let length = steady.counted;
        assert!(
            length + SIXTY > EVEN_OPENING_MICROSECONDS && length <= EVEN_OPENING_MICROSECONDS,
            "about two seconds: {length} µs"
        );
        assert_eq!(EVEN_OPENING_MICROSECONDS, 1_988_828);
    }

    /// **The frame rate does not change the even opening's length**: at
    /// 144 frames a second, one or two ticks a frame, it runs the same time
    /// as at 60 within a frame, and at 90, the headset's, too.
    #[test]
    fn the_even_opening_lasts_the_same_time_at_any_frame_rate() {
        for (rate, micros) in [(144, 6_944u64), (90, 11_111), (60, SIXTY), (30, 33_333)] {
            let flown = fly(OpeningPace::Even, true, |n| {
                (((n % 3) / 2 + 1) as u32, micros)
            });
            assert!(
                flown.counted <= EVEN_OPENING_MICROSECONDS
                    && flown.counted + micros > EVEN_OPENING_MICROSECONDS,
                "{rate} a second: {} µs",
                flown.counted
            );
        }
    }

    /// **The control: the recovered pace is what a stall shortens.** Its
    /// length follows the stage frame's ticks: 120 frames at three, 20 with
    /// none, 5 when a stall's 64 land on it, 362 at one. The even pace's
    /// test above holds all four to one length.
    #[test]
    fn the_recovered_pace_follows_the_stage_frames_ticks() {
        // The frames the fade steps on, the stage frame's own included.
        let length = |stage, micros| {
            let flown = fly(
                OpeningPace::Recovered,
                true,
                sixty_with_stage(stage, micros),
            );
            flown.end - flown.stage + 1
        };
        assert_eq!(length(3, SIXTY), 120);
        assert_eq!(length(0, SIXTY), 20);
        assert_eq!(length(64, 400_000), 5);
        assert_eq!(length(1, SIXTY), 362);
    }

    /// N15's opening and the frame's read-back, written out as it decided
    /// them before C5, for the recovered pace to be held to.
    fn n15_reference(
        ended: &mut bool,
        state: &PaletteState,
        analytic: bool,
        shown: bool,
    ) -> FrameFade {
        let running = if *ended || !state.started() {
            None
        } else {
            let transition = state.analytic_transition();
            *ended |= transition.is_none();
            transition
        };
        let transition = match running {
            Some(transition) => shown.then_some(transition),
            None if analytic => state.analytic_transition(),
            None => None,
        };
        FrameFade {
            read_back: transition.is_none() && state.read_back_due(),
            transition,
        }
    }

    /// **The recovered pace is N15's opening frame for frame**, and so is
    /// either pace with the opening off: over an early flash, a stage frame
    /// with none and one with a stall's ticks, a nuke, a dip and light
    /// amplification, under both presets' paths.
    #[test]
    fn the_recovered_pace_is_n15s_frame_for_frame() {
        for (shown, pace) in [
            (true, OpeningPace::Recovered),
            (false, OpeningPace::Recovered),
            (false, OpeningPace::Even),
        ] {
            for analytic in [true, false] {
                for stage_ticks in [3u32, 0, 64] {
                    let mut state = PaletteState::new(with_zapped());
                    let mut fade = OpeningFade::new(shown, pace);
                    let mut ended = false;
                    assert!(state.fade_to(1, 253, FadeMode::Flash, 12), "an early flash");
                    let mut tick = 0;
                    for n in 0..900usize {
                        let due = if n == 2 { stage_ticks } else { 3 };
                        if n == 300 {
                            state.fade_to(NUKE_SLOT, 600, FadeMode::Instant, 3);
                        }
                        if n == 600 {
                            state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3);
                        }
                        if n == 700 || n == 800 {
                            state.set_light_amplification(n == 700, 3);
                        }
                        tick += due as i32;
                        state.frame(tick, due as i32);
                        fade.feed_microseconds(SIXTY);
                        fade.step(&state, due);
                        let label = format!("{shown} {pace:?} {analytic} {stage_ticks} frame {n}");
                        let reference = n15_reference(&mut ended, &state, analytic, shown);
                        assert_eq!(fade.frame_fade(&state, analytic), reference, "{label}");
                        // A second eye reads the same.
                        assert_eq!(fade.frame_fade(&state, analytic), reference, "{label}");
                    }
                }
            }
        }
    }

    /// **A damage tint still tints under the even opening.** Where the
    /// recovered opening is over before the even black is (a stage frame
    /// with no tick, twenty steps), a dip a blow asks for starts and shows:
    /// Enhanced blends the even black over the dip's, one transition darker
    /// than either; Classic reads the dip back and lays the even black over
    /// it. Once the even black is gone a dip is each preset's own, as
    /// before.
    #[test]
    fn a_damage_tint_still_tints_under_the_even_opening() {
        let mut state = PaletteState::new(with_zapped());
        let mut fade = OpeningFade::new(true, OpeningPace::Even);
        let mut tick = 0;
        let mut frame = |state: &mut PaletteState, fade: &mut OpeningFade, n: usize| {
            let due = if n == 2 { 0 } else { 3 };
            tick += due as i32;
            state.frame(tick, due as i32);
            fade.feed_microseconds(SIXTY);
            fade.step(state, due);
        };
        let mut n = 0;
        while n < 3 || state.fading() {
            frame(&mut state, &mut fade, n);
            n += 1;
        }
        let even = fade
            .even_transition(&state)
            .expect("the even black still falls");
        assert!(even.weight > 100, "most of it: {}", even.weight);
        assert_eq!(fade.frame_fade(&state, true).transition, Some(even));
        assert!(
            state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3),
            "the dip"
        );
        frame(&mut state, &mut fade, n);
        n += 1;
        let even = fade.even_transition(&state).expect("still falling");
        let dip = state.analytic_transition().expect("the dip is analytic");
        let enhanced = fade.frame_fade(&state, true);
        let blended = enhanced.transition.expect("shown");
        assert!(!enhanced.read_back);
        assert_eq!(blended.constant, [0, 0, 0]);
        assert!(
            blended.weight > even.weight && blended.weight >= dip.weight,
            "darker than either: {} over {} and {}",
            blended.weight,
            even.weight,
            dip.weight
        );
        let classic = fade.frame_fade(&state, false);
        assert!(classic.read_back, "Classic's dip is read back");
        assert_eq!(classic.transition, Some(even), "under the even black");
        // Past the even black, a dip is the preset's own.
        while fade.even_transition(&state).is_some() || state.fading() {
            frame(&mut state, &mut fade, n);
            n += 1;
        }
        assert!(fade.ended());
        assert!(state.fade_to(NEUTRAL_SLOT, 72, FadeMode::Flash, 3));
        frame(&mut state, &mut fade, n);
        assert_eq!(
            fade.frame_fade(&state, true),
            FrameFade {
                read_back: false,
                transition: state.analytic_transition()
            }
        );
        assert!(state.analytic_transition().is_some_and(|t| t.weight > 0));
        assert_eq!(
            fade.frame_fade(&state, false),
            FrameFade {
                read_back: true,
                transition: None
            }
        );
    }

    /// One transition over another folds into one: black over nothing is
    /// itself, black over black adds, black over white keeps white's share.
    #[test]
    fn a_transition_over_another_is_one_blend() {
        use mercs_render::palette::Transition;
        let black = |weight| Transition {
            constant: [0, 0, 0],
            weight,
        };
        let white = Transition {
            constant: [252, 252, 252],
            weight: 255,
        };
        assert_eq!(blend_over(black(0), black(128)), black(128));
        assert_eq!(blend_over(black(128), black(0)), black(128));
        // 1 - (127/255)², of 255: 191.75.
        assert_eq!(blend_over(black(128), black(128)).weight, 192);
        let folded = blend_over(white, black(51));
        assert_eq!(folded.weight, 255);
        assert_eq!(folded.constant, [202, 202, 202], "four fifths of white");
        // The fold is the two passes in sequence, to a rounding.
        for colour in [0u8, 77, 200, 255] {
            let pixel = [colour, colour / 2, 255 - colour];
            let under = Transition {
                constant: [252, 0, 0],
                weight: 90,
            };
            let over = black(170);
            let two = over.blend(under.blend(pixel));
            let one = blend_over(under, over).blend(pixel);
            for c in 0..3 {
                assert!(two[c].abs_diff(one[c]) <= 1, "{pixel:?}: {two:?} {one:?}");
            }
        }
    }

    /// **The stall hook comes once, before the stage frame**: after two
    /// stepped frames with the base still the neutral, and never again.
    #[test]
    fn the_stall_hook_comes_once_before_the_stage_frame() {
        let mut state = PaletteState::new(with_zapped());
        let (mut fade, _) = OpeningFade::from_words(None, None, Some("400"));
        let mut due_at = Vec::new();
        for n in 0..10 {
            if let Some(stall) = fade.stall_due(Some(&state)) {
                assert_eq!(stall, std::time::Duration::from_millis(400));
                due_at.push(n);
            }
            state.frame(3 * (n + 1), 3);
            fade.step(&state, 3);
        }
        assert_eq!(due_at, [2], "before the third stepped frame, the stage's");
        let (mut none, _) = OpeningFade::from_words(None, None, None);
        assert_eq!(none.stall_due(Some(&state)), None);
    }

    /// **The self-test's step-out ends the even black too**, as it ends the
    /// palette's own fade before a frame's light is judged.
    #[test]
    fn stepping_out_ends_the_even_black() {
        let mut state = PaletteState::new(with_zapped());
        let mut fade = OpeningFade::new(true, OpeningPace::Even);
        for n in 0..10 {
            state.frame(3 * (n + 1), 3);
            fade.step(&state, 3);
        }
        assert!(fade.even_transition(&state).is_some());
        while state.fading() {
            state.frame(30, 1);
        }
        fade.step_out();
        assert_eq!(fade.frame_fade(&state, true), FrameFade::default());
        assert!(fade.ended());
    }
}
