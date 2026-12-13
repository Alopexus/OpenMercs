//! **The world's class 0 and class 1 faces in their palette colour** (wave 5,
//! E6; the owner on stage 9's sol1 read: "for classic yes. For enhanced,
//! Perhaps we can apply a more modern lighting technique to achieve a
//! similar effect that looks substantially better").
//!
//! A class 0 or class 1 face binds no image; both builds draw it in a
//! palette entry its word names ([`mercs_render::palette_shade`]). Until E6
//! this client drew every one in `mercs_app::world`'s invented class colour,
//! lit: sol1's six laser beams grey where both builds draw them red.
//!
//! - **Both presets** take the colour from the mission's palette, the base
//!   its day clock holds from noon (`mercs_app::restored_images::SCENERY_PALETTE_SLOT`):
//!   a class 0 face its entry, a class 1 face its ramp's entry in the full
//!   light. A correction, so the stand-in is gone from both.
//! - **Classic draws them as both builds do** (a correction, both builds'
//!   rule): a class 0 face at its entry whatever the light, a class 1 face on
//!   its ramp at the entry its light chooses, each at full intensity, so the
//!   stage draws them ([`mercs_render::raster::Face::palette_word`], which
//!   keeps them off the GPU world), as it draws a face a face task rewrites,
//!   which Classic draws the same way ([`tasks_held`]).
//! - **Enhanced lights them** as it lights every face, from that colour,
//!   except sol1's and sol4's lasers and beacons, which glow
//!   (`crate::arena_glow`).
//!
//! `MERCS_PALETTE_FACES=standin` draws them in the stand-in, lit, as before
//! E6 (the control). Drawing only: nothing in the simulation reads a face's
//! colour, so no rule and no recording sees it.

use mercs_app::world::MissionWorld;
use mercs_render::palette_shade;

/// `MERCS_PALETTE_FACES`: `standin` draws the world's class 0 and 1 faces
/// in `mercs_app::world`'s invented class colour, lit, as before E6.
pub const LEVER: &str = "MERCS_PALETTE_FACES";

/// Whether the lever asks for the stand-in.
#[must_use]
pub fn lever_standin(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "standin" | "stand-in" | "off" | "0" | "before"
        )
    })
}

crate::flight_switch::flight_switch! {
    /// **Whether a face a face task rewrites is drawn as Classic draws a
    /// class 0 word**, at its entry whatever the light: set when the
    /// mission's world is coloured ([`apply`]), Classic's look. A flight's
    /// switch (`flight_switch`).
    static TASKS_HELD: bool = false;
}

/// Whether a face a face task rewrites is drawn at its entry, unlit.
#[must_use]
pub fn tasks_held() -> bool {
    TASKS_HELD.get()
}

/// **What the mission's world was coloured with**: the palette its class 0
/// and class 1 faces are drawn from (the stage's
/// [`mercs_render::submit::Stage::palette`]), and the counts the load log
/// gives.
#[derive(Debug, Clone, Default)]
pub struct PaletteWorld {
    pub palette: Option<[[u8; 3]; 256]>,
    /// Classic's rule (each such face drawn by the stage at its entry).
    pub classic: bool,
    /// `MERCS_PALETTE_FACES=standin`.
    pub standin: bool,
    /// Faces coloured, by class 0 and class 1.
    pub coloured: [usize; 2],
    /// Faces left as they were because an image bound them.
    pub imaged: usize,
    /// Of them, the faces the stage draws at their entry.
    pub held: usize,
    /// sol1's and sol4's beams and beacons (`crate::arena_glow`), and
    /// whether they glow.
    pub arena: crate::arena_glow::Arena,
    pub glow: bool,
}

/// **Colour the mission's world** (`build_mission`): its palette from
/// `closure` (the day clock's base slot), its beams and beacons found by
/// their models where the flight glows, then [`apply`]. `classic` is the
/// flight's look (`dressing::classic_look`).
pub fn colour(
    world: &mut MissionWorld,
    archive: &[u8],
    closure: &mercs_assets::mission_runtime::Closure,
    classic: bool,
) -> PaletteWorld {
    let palette = mercs_app::palette_flash::slots_for(archive, closure).and_then(|slots| {
        slots
            .palette(mercs_app::restored_images::SCENERY_PALETTE_SLOT)
            .map(mercs_formats::palette::Palette::widened_table)
    });
    let standin = lever_standin(std::env::var(LEVER).ok().as_deref());
    let glow = crate::arena_glow::wanted(classic, standin) && palette.is_some();
    let mut arena = if glow && !world.palette_faces.is_empty() {
        // The beacons' strength and sides (E7).
        let var = |name: &str| std::env::var(name).ok();
        crate::arena_glow::Arena::find(world, &crate::arena_glow::placed_models(archive, closure))
            .with_beacons(
                crate::arena_glow::BeaconLook::from_lever(
                    var(crate::arena_glow::BEACON_LEVER).as_deref(),
                ),
                crate::arena_glow::both_sides(var(crate::arena_glow::SIDES_LEVER).as_deref()),
            )
            .with_pull(crate::arena_glow::beacon_pull(
                var(crate::arena_glow::PULL_LEVER).as_deref(),
            ))
    } else {
        crate::arena_glow::Arena::default()
    };
    // sol1's beacons out of step (E8) and sol4's (E8b), where the arena
    // glows.
    arena.retime_beacons(
        world,
        crate::arena_glow::blink_intervals(
            std::env::var(crate::arena_glow::BLINK_LEVER)
                .ok()
                .as_deref(),
        )
        .as_deref(),
        crate::arena_glow::apart_resources(
            std::env::var(crate::arena_glow::APART_LEVER)
                .ok()
                .as_deref(),
        ),
    );
    let glowing = |index: usize| arena.glowing(index);
    let mut coloured = apply(world, palette, classic, &glowing);
    coloured.glow = glow && !arena.is_empty();
    coloured.arena = arena;
    coloured
}

impl PaletteWorld {
    /// The arena's point lights this tick (`Client::point_lights`), none
    /// where nothing glows.
    #[must_use]
    pub fn lights(
        &self,
        world: &MissionWorld,
        runtime: &mercs_sim::mission_runtime::MissionRuntime,
        falloff: bool,
    ) -> Vec<mercs_render::raster::PointLight> {
        match (self.glow, self.palette.as_ref()) {
            (true, Some(palette)) => self.arena.lights(world, runtime, palette, falloff),
            _ => Vec::new(),
        }
    }

    /// The arena's halos this tick seen from `eye`, none where nothing
    /// glows.
    #[must_use]
    pub fn halos(
        &self,
        world: &MissionWorld,
        runtime: &mercs_sim::mission_runtime::MissionRuntime,
        eye: mercs_render::math::Vec3,
    ) -> Vec<mercs_render::halo::Halo> {
        match (self.glow, self.palette.as_ref()) {
            (true, Some(palette)) => self.arena.halos(world, runtime, palette, eye),
            _ => Vec::new(),
        }
    }

    /// **The beacons among `faces` seen from behind, turned to `eye`**
    /// (E7, Enhanced: all four shown, `crate::arena_glow::Arena::face_beacons`);
    /// nothing where nothing glows.
    pub fn face_beacons(
        &self,
        world: &MissionWorld,
        faces: &mut [mercs_render::raster::Face],
        eye: mercs_render::math::Vec3,
    ) {
        if self.glow {
            self.arena.face_beacons(world, faces, eye);
        }
    }
}

/// The load log's lines: the faces coloured, and the arena's glow where
/// there is an arena.
#[must_use]
pub fn report(coloured: &PaletteWorld, world: &MissionWorld) -> Vec<String> {
    let mut lines = vec![describe(coloured)];
    lines.extend(coloured.arena.describe(world, coloured.glow));
    // sol1's billboard (E7).
    if world
        .restored
        .glowing()
        .contains(&mercs_app::restored_images::BILLBOARD_ID)
    {
        let classic = crate::hardware::image_look::classic_images();
        lines.push(format!(
            "arena billboard: {} ({}=lit lights it under Enhanced)",
            if classic {
                "held at full colour (Classic's images, K6)"
            } else if crate::arena_glow::billboard_glows(classic) {
                "drawn at its own colours whatever the light (Enhanced, E7)"
            } else {
                "lit by the arena's light"
            },
            crate::arena_glow::BILLBOARD_LEVER
        ));
    }
    lines
}

/// **Colour `world`'s class 0 and class 1 faces from `palette`** (the
/// mission's day-clock base; `None` leaves them as they are), drawing them
/// as Classic's look does when `classic` and lighting them otherwise;
/// `glowing` names the faces Enhanced draws at their entry for the glow
/// (`crate::arena_glow`), whatever `classic` says.
pub fn apply(
    world: &mut MissionWorld,
    palette: Option<[[u8; 3]; 256]>,
    classic: bool,
    glowing: &dyn Fn(usize) -> bool,
) -> PaletteWorld {
    let standin = lever_standin(std::env::var(LEVER).ok().as_deref());
    let mut out = PaletteWorld {
        palette: palette.filter(|_| !standin),
        classic,
        standin,
        ..PaletteWorld::default()
    };
    TASKS_HELD.set(classic && !standin);
    let Some(table) = out.palette else {
        return out;
    };
    for found in &world.palette_faces.world {
        let Some(face) = world.faces.get_mut(found.index) else {
            continue;
        };
        if face.image.is_some() {
            out.imaged += 1;
            continue;
        }
        let Some(entry) = palette_shade::entry_in_full_light(found.word) else {
            continue;
        };
        face.albedo = table[usize::from(entry)];
        out.coloured[usize::from(found.word >> 12)] += 1;
        if classic || glowing(found.index) {
            face.palette_word = Some(found.word);
            out.held += 1;
        }
    }
    out
}

/// One line for the load log.
#[must_use]
pub fn describe(coloured: &PaletteWorld) -> String {
    if coloured.standin {
        return format!(
            "palette faces: {LEVER}=standin, the world's class 0 and 1 faces in the invented class colour, lit"
        );
    }
    if coloured.palette.is_none() {
        return "palette faces: no mission palette, the world's class 0 and 1 faces in the invented class colour".to_owned();
    }
    format!(
        "palette faces: {} class 0 and {} class 1 world faces in the mission's palette ({} bound an image), {} drawn by the stage at their entry ({}){}; {LEVER}=standin draws the stand-in",
        coloured.coloured[0],
        coloured.coloured[1],
        coloured.imaged,
        coloured.held,
        if coloured.classic {
            "Classic: class 0 whatever the light, class 1 on its ramp by the light, as both builds"
        } else {
            "Enhanced: lit, but the glowing beams and beacons"
        },
        if tasks_held() {
            "; a face task's faces too"
        } else {
            ""
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;
    use mercs_render::raster::Face;

    fn world() -> MissionWorld {
        let mut world = MissionWorld::default();
        let face = |albedo| {
            Face::triangle(
                [
                    Vec3::new(0.0, 0.0, 0.0),
                    Vec3::new(1.0, 0.0, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                ],
                albedo,
            )
        };
        world.faces = vec![face([122, 126, 118]), face([138, 116, 88]), face([1, 2, 3])];
        world.faces[2].image = Some(0);
        world
            .palette_faces
            .add_world(0, &[(0, 0x00B0), (1, 0x1C80), (2, 0x0010)]);
        world
    }

    fn palette() -> [[u8; 3]; 256] {
        let mut table = [[0u8; 3]; 256];
        for (index, entry) in table.iter_mut().enumerate() {
            *entry = [index as u8, 0, 255 - index as u8];
        }
        table
    }

    /// Both presets take the palette's colour; Classic hands the stage the
    /// word; a face an image binds is left alone.
    #[test]
    fn the_class_0_and_1_faces_take_the_palette_s_colour() {
        let mut enhanced = world();
        let coloured = apply(&mut enhanced, Some(palette()), false, &|_| false);
        assert_eq!(enhanced.faces[0].albedo, [11, 0, 244]);
        assert_eq!(enhanced.faces[1].albedo, [0xC7, 0, 255 - 0xC7]);
        assert_eq!(enhanced.faces[2].albedo, [1, 2, 3]);
        assert!(enhanced.faces.iter().all(|f| f.palette_word.is_none()));
        assert_eq!(
            (coloured.coloured, coloured.imaged, coloured.held),
            ([1, 1], 1, 0)
        );
        assert!(!tasks_held());

        let mut classic = world();
        let coloured = apply(&mut classic, Some(palette()), true, &|_| false);
        assert_eq!(classic.faces[0].palette_word, Some(0x00B0));
        assert_eq!(classic.faces[1].palette_word, Some(0x1C80));
        assert_eq!(classic.faces[2].palette_word, None);
        assert_eq!(coloured.held, 2);
        assert!(tasks_held());

        // Enhanced's glowing faces are drawn at their entry too.
        let mut glowing = world();
        apply(&mut glowing, Some(palette()), false, &|index| index == 0);
        assert_eq!(glowing.faces[0].palette_word, Some(0x00B0));
        assert_eq!(glowing.faces[1].palette_word, None);
    }

    /// No palette, nothing changes.
    #[test]
    fn with_no_palette_the_faces_keep_the_stand_in() {
        let mut world = world();
        apply(&mut world, None, true, &|_| true);
        assert_eq!(world.faces[0].albedo, [122, 126, 118]);
        assert!(world.faces.iter().all(|f| f.palette_word.is_none()));
    }

    #[test]
    fn the_lever_s_words() {
        assert!(lever_standin(Some("standin")) && lever_standin(Some(" Stand-In ")));
        assert!(!lever_standin(None) && !lever_standin(Some("palette")));
    }
}
