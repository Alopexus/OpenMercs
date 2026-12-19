//! The shell's rendered Mech bay: the scenery the campaign screens stand over,
//! and the seat two different halls take.
//!
//! # Two halls, and which one is drawn
//!
//! `MERCS_HANGAR` chooses:
//!
//! | value | what stands behind the screens |
//! | --- | --- |
//! | unset, or `authored` | **[`bay`]**, this project's own Mech bay |
//! | `archive` | the hall this module assembles out of `S_BMHGRA` and `S_BMHGRC` |
//!
//! The authored bay is the default since ADR 0022, which the owner took after
//! flying the archive hall and asking for something "more akin to the one in
//! MechWarrior 5". The archive hall is kept runnable rather than deleted, as
//! every departure in this project keeps its original behaviour runnable, so
//! the two can be held against each other rather than one replacing the other
//! in memory.
//!
//! **A career's Mechs are the archive's either way.** Whichever hall is
//! standing, the things in it are `POLY` models decoded out of `MW2.PRJ` and
//! seated through the same `bind_face` and `feet_offset` join an actor standing
//! on a support surface uses. The authored half of this is the building, never
//! what is parked in it.
//!
//! # What is drawn under which law
//!
//! The archive's models — the career's Mechs, and the archive hall's own bays —
//! are submitted through `Stage::faces`, which is the recovered law: one
//! normal, one Lambert term and one dynamic term per face. The authored bay is
//! submitted through `Stage::faces_smooth`, which samples its point lights at
//! every corner. That division is the point: **what this project recovered is
//! drawn the way it was recovered, and what this project invented is drawn
//! however suits it.**
//!
//! # The archive hall, which is what the rest of this file builds
//!
//! **Every polygon in it is the archive's own.** The design board asked for "the
//! game's own rendered hangar" and this was the promise kept literally: no
//! geometry authored, no modelling tool involved, and a bay drawn here the same
//! resource a mission places. What this module does is *arrange* them, which the
//! archive leaves to a scene and the shell has no scene for.
//!
//! # Which parts, and why not the ones the compound uses
//!
//! `rec1scn1` — the mission whose compound holds the game's Mech bays — places
//! `S_BMHGRC`, and that is the **simplest** of the family: 34 drawn triangles, a
//! low open shed. Measured over the whole `MHGR` family against four scenes'
//! image registries:
//!
//! | symbol | drawn triangles | faces that bind to an image |
//! | --- | ---: | --- |
//! | `S_BMHGRC` | 34 | 16 of 16 |
//! | `S_BMHGRB` | 120 | 65 of 65 |
//! | **`S_BMHGRA`** | **152** | **76 of 76** |
//! | `S_AMHGRJ` | 148 | **0 of 88** |
//!
//! `S_AMHGRJ` is the deepest and the most detailed and **no scene in the game
//! places it**, which reads as a find until its faces are asked to bind: none of
//! them do, against any registry. Nor do the unused bay doors `S_BMHGRD` and
//! `S_BMHGRE`, nor the gantry crane `S_BCRANC`. They are unused because they were
//! never textured, and a reader that reached for them would draw flat grey and
//! call it detail. That check is why this module names `S_BMHGRA`.
//!
//! So a stall is a **gantry in front of a shed**: `S_BMHGRA`, a two-tower service
//! cradle a Mech stands between, with `S_BMHGRC` behind it to close the back and
//! give the hall depth the gantry alone has not — the gantry is 979 units deep
//! and open at both ends.
//!
//! # What this is not
//!
//! It is scenery. Nothing here steps, nothing here is a mission, and no runtime
//! is created: section 3.3's rule that the shell and the mission are two states
//! is untouched. The shell draws this between its clear and its frame boundary
//! and composites its screens over the top.

/// **The authored bay, declared here and nowhere else** (ADR 0022). A private
/// child of `hangar`, so `crate::bay` does not exist and a mission file that
/// tries any path into it is refused by the compiler (`E0603`, module `bay`
/// is private) rather than by a scan of the source.
mod bay;
pub mod preview_light;
pub mod remade_soft;

use mercs_assets::chassis_model::{self, ChassisFace};
use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::mesh::{self, MeshVertex};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::SCENE_BASIS;
use mercs_formats::{poly, prj_directory};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{DrawStats, Face, Framebuffer, Lighting, PointLight, Reach, SmoothFace};
use mercs_render::texture::{SkyAnimation, Texture};

/// The lever that chooses which hall stands. See the module header.
pub const HALL_LEVER: &str = "MERCS_HANGAR";

/// Which hall a run draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hall {
    /// [`bay`], this project's own. The default.
    Authored,
    /// The hall assembled from `S_BMHGRA` and `S_BMHGRC`, which is what
    /// `aedba8c` built and the owner flew.
    Archive,
}

impl Hall {
    /// What [`HALL_LEVER`] asks for. **Anything but `archive` is the authored
    /// bay**, including a misspelling: a lever that silently fell back to the
    /// old hall on a typo would be a lever nobody could trust, and the
    /// self-test prints which hall it built.
    #[must_use]
    pub fn chosen() -> Self {
        match std::env::var(HALL_LEVER).as_deref() {
            Ok("archive") => Self::Archive,
            _ => Self::Authored,
        }
    }
}

/// The scene whose image registry the hangar borrows.
///
/// **A surface word only means something against a registry**, and a registry is
/// built by a *load* rather than by a resource: the `BMPJ` and `BMID` records of
/// every resource in a closure, in order. The shell loads no mission, so it
/// borrows one — and it borrows the compound's, because the compound is where
/// the game's own Mech bays stand. Every face of every part named below binds
/// against it; that is asserted rather than assumed, in
/// `corpus_hangar_scene`.
const REGISTRY_SCENE: &str = "rec1scn1";

/// The service gantry a Mech stands in. 152 triangles, fully textured.
const GANTRY: &str = "S_BMHGRA";

/// The shed that closes the back of a stall. 34 triangles, fully textured, and
/// the model the compound itself places.
const SHED: &str = "S_BMHGRC";

/// Distance between stall centres, along the hall.
///
/// The gantry is 3,439 units wide and a Timber Wolf is 885, so this is the
/// gantry plus a walkway rather than a figure chosen to look right.
const STALL_PITCH: f32 = 4_600.0;

/// How far behind a gantry its shed stands.
const SHED_SETBACK: f32 = 1_900.0;

/// What an unbound face draws as. It should never be reached — every part here
/// binds — and it is a visible grey rather than a guess at a colour so that a
/// registry that stopped resolving is obvious rather than subtle.
const FALLBACK: [u8; 3] = [190, 190, 200];

/// One assembled hangar: faces in world space, the images they name, and where
/// the camera should stand.
pub struct Hangar {
    /// Which hall this is.
    pub hall: Hall,
    /// **The archive's own faces**, already bound to an image: a career's Mechs
    /// under either hall, and the archive hall's own bays under
    /// [`Hall::Archive`]. Drawn under the recovered flat law.
    pub faces: Vec<Face>,
    /// **The authored bay's faces**, each carrying a normal at every corner.
    /// Empty under [`Hall::Archive`]. Drawn under
    /// `Stage::faces_smooth`.
    pub authored: Vec<SmoothFace>,
    /// The images both sets of faces index, in the order they index them.
    ///
    /// One slice, because a device is given one slice: the authored bay's
    /// images are appended after the archive registry's and its faces index
    /// into the whole.
    pub images: Vec<Texture>,
    /// The practicals the authored bay hangs. Empty under [`Hall::Archive`],
    /// which has none — the archive hall is lit by its ambient alone, which is
    /// what it was flown as.
    pub lights: Vec<PointLight>,
    /// The floor's height, which every stall stands on.
    pub floor: f32,
    /// Where each stall's Mech stands, in stall order, **and at what height** —
    /// the authored bay stands its Mechs on a pad a little above its deck, so
    /// this carries a Y rather than assuming [`Hangar::floor`].
    pub stands: Vec<Vec3>,
    /// The whole scene's extent, for framing a camera.
    pub bounds: (Vec3, Vec3),
    /// Where the view stands and what it looks at.
    pub view: bay::scene::Camera,
    /// The ambient and the directional term this hall is lit under.
    pub ambient: f32,
    pub sun: Vec3,
    /// How much of the directional term reaches a face. One for the archive
    /// hall, which is what it was flown as; the authored bay's scene says.
    pub sunlight: f32,
    /// How many stalls were laid out, and how many of them took a Mech.
    pub stalls: usize,
    pub mechs: usize,
    /// Faces that resolved no image. Reported rather than hidden; see
    /// [`FALLBACK`].
    pub unbound: usize,
    /// Image names the authored scene asked for and the archive does not hold.
    pub missing: Vec<String>,
}

impl Hangar {
    /// A hall with nothing in it, for a machine that could not build one.
    ///
    /// Not an error and not a panic: the shell goes on working over a black
    /// field, which is what it did before there was a hall at all.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            hall: Hall::Authored,
            faces: Vec::new(),
            authored: Vec::new(),
            images: Vec::new(),
            lights: Vec::new(),
            floor: 0.0,
            stands: Vec::new(),
            bounds: (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0)),
            view: bay::scene::Camera::default(),
            ambient: 0.5,
            sun: Vec3::new(-0.35, -0.78, -0.5),
            sunlight: 1.0,
            stalls: 0,
            mechs: 0,
            unbound: 0,
            missing: Vec::new(),
        }
    }

    /// Where the camera stands for `turn`, and what it looks at.
    ///
    /// **Framed on a couple of stalls rather than on the whole hall**, which is
    /// the difference between a backdrop and a catalogue photograph. A row of
    /// six stalls is twenty-eight thousand units long; a camera far enough back
    /// to hold all of it puts the bays in a thin band across the middle of the
    /// frame with empty dark above and below, and the Mechs too small to read.
    /// The distance here is a little over two stall pitches, so two bays fill
    /// the frame and the rest of the row runs off the edge — which is what says
    /// "hall" rather than "diorama".
    ///
    /// `turn` swings the eye around the hall's centre in radians, so a caller
    /// can let the view drift without this module holding any state.
    fn station(&self, turn: f32) -> (Vec3, Vec3) {
        let view = self.view;
        let target = Vec3::new(view.about[0], self.floor + view.look, view.about[1]);
        let eye = Vec3::new(
            view.about[0] + view.back * turn.sin(),
            self.floor + view.eye,
            view.about[1] + view.back * turn.cos(),
        );
        (eye, target)
    }

    /// The view down the hall.
    #[must_use]
    pub fn camera(&self, aspect: f32, turn: f32) -> Mat4 {
        let (eye, target) = self.station(turn);
        let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
        let reach = (self.bounds.1.x - self.bounds.0.x)
            .max(self.bounds.1.z - self.bounds.0.z)
            .max(1.0);
        let projection = Mat4::perspective(self.view.lens.to_radians(), aspect, 64.0, reach * 6.0);
        projection.multiply(view)
    }

    /// The eye the back-face test uses, for the same `turn`.
    #[must_use]
    pub fn eye(&self, turn: f32) -> Vec3 {
        self.station(turn).0
    }

    /// The lighting a hall is drawn under, **borrowing its own practicals**.
    ///
    /// **Brighter than a mission's**, and deliberately: a mission lights an
    /// outdoor world under its own sky, and a hall lit to that ambient reads as
    /// a silhouette. This is a presentation choice on presentation geometry and
    /// changes nothing a pilot sees in a mission.
    ///
    /// The archive hall carries no point lights and takes the ambient alone,
    /// which is what it was flown as. The authored bay carries the ones its
    /// scene hangs, and they reach the Mechs standing in it as well as the bay
    /// itself — a Mech is archive geometry so its faces take the recovered
    /// per-face sampling, which on a model of that many small faces is very
    /// nearly the per-corner one the bay gets.
    #[must_use]
    pub fn lighting(&self) -> Lighting<'_> {
        Lighting {
            direction: self.sun,
            ambient: self.ambient,
            directional: self.sunlight,
            dynamic: &self.lights,
            ..Lighting::default()
        }
    }

    /// The reach this pass draws under: no fog, and the eye for the back-face
    /// test. A hall has no horizon to fade into.
    #[must_use]
    pub fn reach(&self, turn: f32) -> Reach {
        Reach {
            eye: Some(self.eye(turn)),
            ..Reach::default()
        }
    }
}

/// The drawn mesh of one `POLY` symbol, or `None` when the archive lacks it.
fn model(bytes: &[u8], symbol: &str) -> Option<mesh::Mesh> {
    let group = prj_directory::parse_group(bytes, "POLY").ok()?;
    let named = group.symbols.iter().find(|entry| entry.name == symbol)?;
    let resource = group
        .resources
        .iter()
        .find(|entry| entry.id == named.resource_id)?;
    let content = prj_directory::resource_content(bytes, resource).ok()?;
    Some(mesh::build(&poly::parse(content).ok()?, SCENE_BASIS))
}

/// Collects one mesh's drawn faces, displaced by `offset`.
fn place(
    built: &mesh::Mesh,
    offset: Vec3,
    bindings: &ImageBindings,
    remap: &[Option<usize>],
    into: &mut Vec<Face>,
    bounds: &mut (Vec3, Vec3),
    unbound: &mut usize,
) {
    // **One alternative and every part**, which is the rule the model draw
    // follows; see `mercs_assets::mesh::Mesh::chain_entry_for`. A hall is looked
    // at from a few thousand units, so the nearest alternative is the one.
    for block in built.drawn_blocks(0.0) {
        for face in &block.faces {
            let mut corners = [MeshVertex::at(0.0, 0.0, 0.0); mesh::MAX_FACE_INDICES];
            for (slot, index) in face.live_indices().iter().enumerate() {
                let Some(vertex) = block.vertices.get(*index as usize) else {
                    continue;
                };
                let moved = MeshVertex {
                    x: vertex.x + offset.x,
                    y: vertex.y + offset.y,
                    z: vertex.z + offset.z,
                    ..*vertex
                };
                corners[slot] = moved;
                grow(bounds, moved);
            }
            if bindings.resolve(face.surface_word).is_err() {
                *unbound += 1;
            }
            into.push(mercs_app::world::bind_face(
                &ChassisFace {
                    corners,
                    corner_count: face.corners,
                    surface_word: face.surface_word,
                    class: face.class,
                    normal_corners: face.normal_corners,
                },
                bindings,
                remap,
                FALLBACK,
            ));
        }
    }
}

fn grow(bounds: &mut (Vec3, Vec3), vertex: MeshVertex) {
    bounds.0.x = bounds.0.x.min(vertex.x);
    bounds.0.y = bounds.0.y.min(vertex.y);
    bounds.0.z = bounds.0.z.min(vertex.z);
    bounds.1.x = bounds.1.x.max(vertex.x);
    bounds.1.y = bounds.1.y.max(vertex.y);
    bounds.1.z = bounds.1.z.max(vertex.z);
}

/// Build whichever hall this run draws, and stand `chassis` in it.
///
/// See [`Hall`] for what chooses. `None` is a machine that could not assemble
/// one, which the shell answers with [`Hangar::empty`] and a black field rather
/// than a panic.
#[must_use]
pub fn build(bytes: &[u8], chassis: &[String]) -> Option<Hangar> {
    match Hall::chosen() {
        Hall::Authored => build_authored(bytes, chassis),
        Hall::Archive => build_archive(bytes, chassis),
    }
}

/// The authored bay of [`bay`], with the career's Mechs standing in it.
///
/// # What is authored and what is not
///
/// The building is authored and everything in it is the archive's. The images
/// the building wears are the archive's too — resolved by name from the
/// player's own `MW2.PRJ`, never copied here — so this function holds **two**
/// image sets at once: the mission registry the Mechs' surface words resolve
/// through, and the bay's own by-name set. They are concatenated into one
/// slice because a device is given one slice, and the bay's face indices are
/// shifted past the registry's.
///
/// A bay that will not build is not fatal and not silent: the scene's error is
/// printed and the hall falls back to the archive's, so a client with a broken
/// scene file still shows a hangar and says why it is the wrong one.
#[must_use]
pub fn build_authored(bytes: &[u8], chassis: &[String]) -> Option<Hangar> {
    let bay = match bay::build(bytes, chassis.len()) {
        Ok(bay) => bay,
        Err(error) => {
            eprintln!("hangar: the authored bay would not build ({error}); using the archive's");
            return build_archive(bytes, chassis);
        }
    };

    // The registry the **Mechs** bind through, which is a mission's and has
    // nothing to do with the bay.
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, REGISTRY_SCENE);
    let registry = face_images::registry_from_closure(&closure);
    let bindings = face_images::bind(bytes, &registry);
    let mut images = Vec::new();
    let mut remap = vec![None; bindings.images().len()];
    for (slot, bound) in bindings.images().iter().enumerate() {
        if let Some(texture) = Texture::from_decoded(&bound.decoded) {
            remap[slot] = Some(images.len());
            images.push(texture);
        }
    }

    // **The bay's images after the registry's**, and its faces shifted to
    // match. An index into a slice is only meaningful against that slice, and
    // this is the one place where two independently built sets meet one.
    let shift = images.len();
    images.extend(bay.images);
    let mut authored = bay.faces;
    for face in &mut authored {
        face.face.image = face.face.image.map(|index| index + shift);
    }

    let mut bounds = bay.bounds;
    let mut faces = Vec::new();
    let mut unbound = bay.unbound;
    let mechs = seat(
        bytes,
        chassis,
        &bay.stands,
        &bindings,
        &remap,
        &mut faces,
        &mut bounds,
        &mut unbound,
    );

    Some(Hangar {
        hall: Hall::Authored,
        faces,
        authored,
        images,
        lights: bay.lights,
        floor: bay.floor,
        stalls: bay.stands.len(),
        stands: bay.stands,
        bounds,
        view: bay.camera,
        ambient: bay.ambient,
        sun: bay.sun,
        sunlight: bay.sunlight,
        mechs,
        unbound,
        missing: bay.missing,
    })
}

/// Lay out a hall of stalls out of the archive's own bays and stand `chassis`
/// in them.
///
/// One stall per Mech, and never fewer than [`MINIMUM_STALLS`] so that a career
/// with one Mech still stands in a hall rather than beside a single gantry in the
/// dark. A chassis that does not resolve leaves its stall empty, which is visible,
/// rather than substituting another Mech.
///
/// **This is what `aedba8c` built and the owner flew**, kept runnable behind
/// `MERCS_HANGAR=archive` rather than deleted. See the module header.
#[must_use]
pub fn build_archive(bytes: &[u8], chassis: &[String]) -> Option<Hangar> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, REGISTRY_SCENE);
    if closure.is_empty() {
        return None;
    }
    let registry = face_images::registry_from_closure(&closure);
    let bindings = face_images::bind(bytes, &registry);
    let mut images = Vec::new();
    let mut remap = vec![None; bindings.images().len()];
    for (slot, bound) in bindings.images().iter().enumerate() {
        if let Some(texture) = Texture::from_decoded(&bound.decoded) {
            remap[slot] = Some(images.len());
            images.push(texture);
        }
    }

    let gantry = model(bytes, GANTRY)?;
    let shed = model(bytes, SHED)?;

    let stalls = chassis.len().max(MINIMUM_STALLS);
    let mut faces = Vec::new();
    let mut bounds = (
        Vec3::new(f32::MAX, f32::MAX, f32::MAX),
        Vec3::new(f32::MIN, f32::MIN, f32::MIN),
    );
    let mut unbound = 0usize;
    let mut stands = Vec::new();

    // The hall runs along X, centred on the origin.
    let first = -(stalls as f32 - 1.0) * STALL_PITCH * 0.5;
    for stall in 0..stalls {
        let x = first + stall as f32 * STALL_PITCH;
        place(
            &gantry,
            Vec3::new(x, 0.0, 0.0),
            &bindings,
            &remap,
            &mut faces,
            &mut bounds,
            &mut unbound,
        );
        place(
            &shed,
            Vec3::new(x, 0.0, -SHED_SETBACK),
            &bindings,
            &remap,
            &mut faces,
            &mut bounds,
            &mut unbound,
        );
        stands.push(Vec3::new(x, 0.0, 0.0));
    }
    // The floor is whatever the bays stand on, which is their own lowest point.
    let floor = bounds.0.y;
    // **A floor, borrowed rather than invented.** The bays are modelled without
    // one, and a hall whose Mechs stand on nothing reads as models on a black
    // table. This is the shed's own texture on a quad under the row, so the
    // surface is still the archive's art; only its extent is this module's.
    if let Some(surface) = floor_surface(&shed) {
        // **Wider than the frame, on purpose.** A floor whose edge is visible
        // reads as a platform in the dark; this one runs out past whatever the
        // camera can see at any `turn`, so the hall simply continues. It costs
        // one face.
        let reach = (stalls as f32 + 6.0) * STALL_PITCH;
        let centre = first + (stalls as f32 - 1.0) * STALL_PITCH * 0.5;
        floor_quad(
            floor,
            (centre - reach, centre + reach),
            (-SHED_SETBACK - reach, reach),
            surface,
            &bindings,
            &remap,
            &mut faces,
        );
    }

    // **The archive hall stands its Mechs on its own floor**, which is the
    // lowest point its bays reach; the authored bay stands them on the pad its
    // scene puts under each stall. Both say so in the stand's own `y`.
    let stands: Vec<Vec3> = stands
        .into_iter()
        .map(|stand| Vec3::new(stand.x, floor, stand.z))
        .collect();
    let mechs = seat(
        bytes,
        chassis,
        &stands,
        &bindings,
        &remap,
        &mut faces,
        &mut bounds,
        &mut unbound,
    );

    Some(Hangar {
        hall: Hall::Archive,
        faces,
        authored: Vec::new(),
        images,
        lights: Vec::new(),
        floor,
        stands,
        bounds,
        // The framing this hall was flown with: two stall pitches back, an eye
        // at a person's height, about the centre of the row.
        view: bay::scene::Camera {
            about: [
                (bounds.0.x + bounds.1.x) * 0.5,
                (bounds.0.z + bounds.1.z) * 0.5,
            ],
            eye: 1_050.0,
            look: 780.0,
            back: STALL_PITCH * 1.7,
            lens: 46.0,
        },
        ambient: 0.5,
        sun: Vec3::new(-0.35, -0.78, -0.5),
        sunlight: 1.0,
        stalls,
        mechs,
        unbound,
        missing: Vec::new(),
    })
}

/// Stand each chassis on its stall, and say how many stood.
///
/// **The feet on the stand.** A chassis is assembled about its own origin and
/// `feet_offset` is how far below that its soles are, so this is the join an
/// actor standing on a support surface uses rather than a nudge chosen by eye.
/// The stand's own `y` is what the soles rest on, which lets the authored bay
/// put a Mech on a pad a little above its deck.
#[allow(clippy::too_many_arguments)]
fn seat(
    bytes: &[u8],
    chassis: &[String],
    stands: &[Vec3],
    bindings: &ImageBindings,
    remap: &[Option<usize>],
    faces: &mut Vec<Face>,
    bounds: &mut (Vec3, Vec3),
    unbound: &mut usize,
) -> usize {
    let mut mechs = 0usize;
    for (stall, name) in chassis.iter().enumerate() {
        let model = chassis_model::geometry(bytes, name, 1);
        if model.faces.is_empty() {
            continue;
        }
        let Some(stand) = stands.get(stall).copied() else {
            break;
        };
        let lift = stand.y + model.feet_offset();
        for face in &model.faces {
            let mut moved = *face;
            for slot in 0..moved.corner_count.min(mesh::MAX_FACE_INDICES) {
                let mut vertex = chassis_model::to_world_axes(moved.corners[slot]);
                vertex.x += stand.x;
                vertex.y += lift;
                vertex.z += stand.z;
                moved.corners[slot] = vertex;
                grow(bounds, vertex);
            }
            if bindings.resolve(moved.surface_word).is_err() {
                *unbound += 1;
            }
            faces.push(mercs_app::world::bind_face(
                &moved, bindings, remap, FALLBACK,
            ));
        }
        mechs += 1;
    }
    mechs
}

/// A surface word from the shed's own faces, for the floor to wear.
///
/// The widest-spanning face's word, because a floor tiles and a word taken from
/// a trim strip tiles to a stripe. Nothing is invented: it is one of the model's
/// own words, resolved through the same registry.
fn floor_surface(shed: &mesh::Mesh) -> Option<u16> {
    let mut best: Option<(f32, u16)> = None;
    for block in shed.drawn_blocks(0.0) {
        for face in &block.faces {
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for index in face.live_indices() {
                if let Some(vertex) = block.vertices.get(*index as usize) {
                    lo = lo.min(vertex.x);
                    hi = hi.max(vertex.x);
                }
            }
            let extent = hi - lo;
            if best.is_none_or(|(widest, _)| extent > widest) {
                best = Some((extent, face.surface_word));
            }
        }
    }
    best.map(|(_, word)| word)
}

/// One quad under the row, tiled in texels so the surface repeats rather than
/// stretching across the whole hall.
#[allow(clippy::too_many_arguments)]
fn floor_quad(
    floor: f32,
    along: (f32, f32),
    across: (f32, f32),
    surface_word: u16,
    bindings: &ImageBindings,
    remap: &[Option<usize>],
    into: &mut Vec<Face>,
) {
    /// World units one tile of the surface covers. A bay is 3,439 wide, so this
    /// puts roughly three tiles under each stall.
    const TILE: f32 = 1_200.0;
    let texel = |value: f32| -> i16 {
        let tiles = value / TILE * 256.0;
        tiles.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    };
    let corner = |x: f32, z: f32| MeshVertex {
        x,
        y: floor,
        z,
        texel_u: texel(x),
        texel_v: texel(z),
    };
    let mut corners = [MeshVertex::at(0.0, 0.0, 0.0); mesh::MAX_FACE_INDICES];
    // Wound so the floor faces up for the emitter's back-face test.
    corners[0] = corner(along.0, across.1);
    corners[1] = corner(along.1, across.1);
    corners[2] = corner(along.1, across.0);
    corners[3] = corner(along.0, across.0);
    into.push(mercs_app::world::bind_face(
        &ChassisFace {
            corners,
            corner_count: 4,
            surface_word,
            class: mercs_formats::poly::SurfaceWord::new(surface_word).class(),
            normal_corners: [0, 1, 2],
        },
        bindings,
        remap,
        FALLBACK,
    ));
}

/// A hall never narrower than this, so one Mech does not stand alone in the dark.
pub const MINIMUM_STALLS: usize = 4;

/// Draw a hangar through a device, between a frame's clear and its boundary.
///
/// **Two passes in one, and the order matters only for what it says.** The
/// authored bay goes first through the smooth path and the archive's models
/// second through the flat one; both write depth and test against it, so the
/// picture does not depend on the order. What the order says is which is the
/// scenery and which is the subject.
pub fn draw(
    hangar: &Hangar,
    device: &mut dyn mercs_render::device::Device,
    size: (u32, u32),
    turn: f32,
) -> DrawStats {
    let mut stats = DrawStats::default();
    let aspect = size.0 as f32 / size.1.max(1) as f32;
    let mvp = hangar.camera(aspect, turn);
    let mut stage = mercs_render::submit::Stage::new(device, size);
    submit(hangar, &mut stage, &mut stats, mvp, turn);
    stats
}

/// The same hangar on the CPU, for a machine with no device and for the
/// self-tests' pictures.
///
/// **One implementation of what a hall is, over two devices**, rather than a
/// second copy of the pass order that could drift from the first.
pub fn compose(hangar: &Hangar, target: &mut Framebuffer, turn: f32) -> DrawStats {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let aspect = size.0 as f32 / size.1.max(1) as f32;
    let mvp = hangar.camera(aspect, turn);
    let mut device = mercs_render::software::SoftwareDevice::new(target, &hangar.images);
    {
        let mut stage = mercs_render::submit::Stage::new(&mut device, size);
        submit(hangar, &mut stage, &mut stats, mvp, turn);
    }
    mercs_render::device::Device::frame_boundary(&mut device);
    stats
}

/// **A Mech preview's pass under its light rig** ([`preview_light`]): what
/// [`compose`] draws of a preview's scene (its faces alone; a preview has
/// no authored bay), lit by the key, fill and rim turned with the camera in
/// place of the hall's ambient and sun.
fn compose_preview(scene: &Hangar, target: &mut Framebuffer, turn: f32, rig: &preview_light::Rig) {
    let size = (target.width, target.height);
    let mvp = scene.camera(size.0 as f32 / size.1.max(1) as f32, turn);
    let lights = rig.lights(scene.bounds, turn);
    let mut device = mercs_render::software::SoftwareDevice::new(target, &scene.images);
    {
        let mut stage = mercs_render::submit::Stage::new(&mut device, size);
        stage.faces(
            &mut DrawStats::default(),
            mvp,
            &scene.faces,
            rig.lighting(&lights),
            &scene.images,
            canopy_reflection(),
            scene.reach(turn),
        );
    }
    mercs_render::device::Device::frame_boundary(&mut device);
}

/// A chassis-only instrument view. Geometry and textures use the same binding
/// and software-device path as the hall; the toolkit receives its finished image.
pub struct MechPreview {
    scene: Hangar,
    sections: Vec<Option<u8>>,
    /// The remade Mech the shell's world draws in place of the archive's
    /// (ADR 0043), when `MERCS_MECHS=remade` and the chassis has a package.
    /// The software preview always draws the archive's.
    remade: Option<RemadePreview>,
    /// The side mirroring this preview's sections were taken through.
    sides: [u8; 8],
}

/// A remade Mech in the preview: the dressed package, and each drawn part's
/// anatomical section, sides mirrored as the archive's are (ADR 0024).
pub struct RemadePreview {
    pub mech: crate::remake::Remade,
    pub sections: Vec<Option<u8>>,
}

/// One rendered pose and its visible section IDs, from the same depth-tested pass.
/// 255 means background or an untagged decoration.
pub struct MechPreviewFrame {
    pub image: Framebuffer,
    pub sections: Vec<u8>,
    pub size: (u32, u32),
}

impl MechPreviewFrame {
    pub fn section_at(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        let section = self.sections[(y * self.size.0 + x) as usize];
        (section < 8).then_some(usize::from(section))
    }
}

/// **A remade Mech for the preview** (ADR 0043), dressed, with each drawn
/// part's section taken through `sides`, the archive preview's own mirroring;
/// `None`, having said why once, when remade Mechs are off or the chassis has
/// no usable package.
fn remade_preview(
    chassis: &str,
    model: &chassis_model::ChassisModel,
    dress: crate::remake::Dress,
    sides: &[u8; 8],
) -> Option<RemadePreview> {
    if !crate::remake::enabled() {
        return None;
    }
    // Every failure has said why once already; see `crate::remake::package`.
    let mech = crate::remake::dressed(chassis, model, dress).ok()?;
    let sections = mech
        .package
        .parts
        .iter()
        .map(|part| part.section.map(|s| sides[usize::from(s)]))
        .collect();
    Some(RemadePreview { mech, sections })
}

/// ADR 0024: the lab names sides from the Mech's point of view. The archive's
/// OBJL side tags are mirrored in the front-facing preview. Keep the recovered
/// tags unchanged in assets/simulation; MERCS_LAB_SIDES=authored restores them
/// in this presentation too.
fn preview_section(section: u8, authored: bool) -> u8 {
    if authored {
        section
    } else {
        [0, 3, 2, 1, 5, 4, 7, 6][usize::from(section)]
    }
}

/// **What the shell hands a Mech's windscreen.**
///
/// `SkyAnimation::default()` is [`SkyAnimation::STILL`], which is *keyed*, and
/// a keyed windscreen is a hole: one cloud sheet serves both the sky's stacked
/// shells and every Mech's canopy, the shells key against each other, and a
/// quarter of the sheet is fully clear. The owner flew the keyed reading in
/// the game on 2026-09-12 and rejected it; the shell kept it until he reported
/// seeing through a Mech's cockpit on 2026-09-20.
///
/// The scroll and the heading are zero rather than fed: a Mech on a stand is
/// not moving through a sky, so what a reflection would swing with is not
/// there. It is the keying that this is for. See
/// [`mercs_render::texture::SkyAnimation::reflecting`].
fn canopy_reflection() -> SkyAnimation {
    SkyAnimation::reflecting([0., 0.], 0.)
}

/// **The preview's turntable view** about `about` (x, z) for a Mech
/// `height` tall, seen from `back` away: `MechPreview::build`'s, for
/// [`remade_soft`], which may not name the authored bay itself (ADR 0022).
fn turntable_view(about: [f32; 2], height: f32, back: f32) -> bay::scene::Camera {
    bay::scene::Camera {
        about,
        eye: height * 0.58,
        look: height * 0.5,
        back,
        lens: 38.0,
    }
}

/// **`MERCS_MECH_PREVIEW=flown`: the software preview as the owner flew it
/// to 2026-12-11** (ADR 0274, lane wr13-ia3): the archive's Mech under
/// every preset, its windscreen the cloud sheet held still, the remade
/// package read on the frame that first shows the chassis. Unset, the
/// preview draws the glass as [`preview_glass`] and, under Enhanced, the
/// remade Mech where its chassis has one ([`remade_soft`]).
#[must_use]
pub fn preview_flown() -> bool {
    std::env::var("MERCS_MECH_PREVIEW").is_ok_and(|v| v.eq_ignore_ascii_case("flown"))
}

/// **The software preview's windscreen: dark glass with a soft sky in it.**
///
/// What the owner called "scuffed" (checklist 10, E8): the canopy faces name
/// the mission's 64 by 64 cloud sheet, drawn here unkeyed and held still, so
/// at the preview's size it is a patch of coarse cloud and near-black texels
/// (a clear texel keeps its stored colour, which is dark; memory
/// `a-keyed-texture-is-a-layer`). The Hangar's room never shows it: it draws
/// the canopy as its own dark glass (`shell_model::canopy_material`).
///
/// So the sheet is flattened onto a pale sky, blurred until no texel stands
/// out from its neighbours, and laid at a third of its strength over the
/// room's glass tint darkened: a smooth dark pane with a faint, even
/// reflection, at the sheet's own size so the faces' coordinates map as
/// before.
fn preview_glass(sheet: &Texture) -> Texture {
    const SKY: [u8; 3] = [150, 172, 204];
    const TINT: [f32; 3] = [34.0, 41.0, 54.0];
    const REFLECTION: f32 = 0.30;
    const RADIUS: i32 = 6;
    let flat = sheet.flattened_over(SKY);
    let (w, h) = (i32::from(flat.width.max(1)), i32::from(flat.height.max(1)));
    let at = |x: i32, y: i32| flat.texels[(y.rem_euclid(h) * w + x.rem_euclid(w)) as usize];
    let mut texels = Vec::with_capacity(flat.texels.len());
    let span = ((2 * RADIUS + 1) * (2 * RADIUS + 1)) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            for dy in -RADIUS..=RADIUS {
                for dx in -RADIUS..=RADIUS {
                    let t = at(x + dx, y + dy);
                    for c in 0..3 {
                        sum[c] += f32::from(t[c]);
                    }
                }
            }
            let texel: [u8; 3] = std::array::from_fn(|c| {
                (TINT[c] * (1.0 - REFLECTION) + sum[c] / span * REFLECTION)
                    .round()
                    .clamp(0.0, 255.0) as u8
            });
            texels.push([texel[0], texel[1], texel[2], 255]);
        }
    }
    Texture { texels, ..flat }
}

impl MechPreview {
    /// Read-only shell GPU adapter seam. Reuses the approved assembled geometry,
    /// textures and anatomical mapping; no alternate chassis or scale is authored.
    #[allow(dead_code)]
    pub fn shell_geometry(&self) -> (&[Face], &[Option<u8>], &[Texture]) {
        (&self.scene.faces, &self.sections, &self.scene.images)
    }

    /// The remade Mech the shell's world draws instead, if there is one.
    pub fn remade(&self) -> Option<&RemadePreview> {
        self.remade.as_ref()
    }

    /// **An owned Mech's livery** (ADR 0043): its scheme, number and
    /// coating (`None`: its chassis's default), and the company's insignia.
    /// Before [`Self::apply_insignia`], which puts the crest on in its place.
    /// Nothing for the archive's model.
    pub fn wear(
        &mut self,
        bytes: &[u8],
        chassis: &str,
        scheme: String,
        number: u8,
        visor: Option<String>,
    ) {
        if self.remade.is_some() {
            let visor = visor.unwrap_or_else(|| crate::remake::default_visor_for(chassis));
            let model = chassis_model::geometry(bytes, chassis, 1);
            let dress = crate::remake::Dress::owned(bytes, scheme, number, visor, None);
            self.remade = remade_preview(chassis, &model, dress, &self.sides);
        }
    }

    pub fn build(bytes: &[u8], chassis: &str) -> Option<Self> {
        Self::build_with_sides(
            bytes,
            chassis,
            std::env::var("MERCS_LAB_SIDES").is_ok_and(|v| v == "authored"),
            true,
            !preview_flown(),
        )
    }

    /// **The archive's Mech alone**, for the software preview: the remade
    /// package is not read here, on the frame, but by
    /// [`remade_soft::request_dressed`] off it.
    pub fn build_archive(bytes: &[u8], chassis: &str) -> Option<Self> {
        Self::build_with_sides(
            bytes,
            chassis,
            std::env::var("MERCS_LAB_SIDES").is_ok_and(|v| v == "authored"),
            false,
            !preview_flown(),
        )
    }

    fn build_with_sides(
        bytes: &[u8],
        chassis: &str,
        authored: bool,
        with_remade: bool,
        glass: bool,
    ) -> Option<Self> {
        let mut scene = build_authored(bytes, &[chassis.to_owned()])?;
        if scene.faces.is_empty() {
            return None;
        }
        scene.authored.clear();
        scene.lights.clear();
        scene.bounds = (
            Vec3::new(f32::MAX, f32::MAX, f32::MAX),
            Vec3::new(f32::MIN, f32::MIN, f32::MIN),
        );
        for face in &scene.faces {
            for p in face.positions.iter().take(face.corners) {
                grow(
                    &mut scene.bounds,
                    MeshVertex {
                        x: p.x,
                        y: p.y,
                        z: p.z,
                        texel_u: 0,
                        texel_v: 0,
                    },
                );
            }
        }
        let height = (scene.bounds.1.y - scene.bounds.0.y).max(1.0);
        scene.floor = scene.bounds.0.y;
        scene.view = bay::scene::Camera {
            about: [
                (scene.bounds.0.x + scene.bounds.1.x) * 0.5,
                (scene.bounds.0.z + scene.bounds.1.z) * 0.5,
            ],
            eye: height * 0.58,
            look: height * 0.5,
            back: height * 2.4,
            lens: 38.0,
        };
        scene.ambient = 0.65;
        scene.sunlight = 0.65;
        // The windscreen as glass, not the still cloud sheet ([`preview_glass`]).
        // The room's draw reads the channel, not this image, so it is unmoved.
        if glass {
            let sky = mercs_render::texture::ANIMATED_SKY_CHANNEL;
            let sheet = scene
                .faces
                .iter()
                .find(|face| face.channel == sky)
                .and_then(|face| face.image);
            if let Some(glass) = sheet.and_then(|i| scene.images.get(i)).map(preview_glass) {
                let index = scene.images.len();
                scene.images.push(glass);
                for face in scene.faces.iter_mut().filter(|face| face.channel == sky) {
                    face.image = Some(index);
                }
            }
        }
        let model = chassis_model::geometry(bytes, chassis, 1);
        let mut sections = vec![None; scene.faces.len()];
        for (part, section) in model.part_nodes.iter().zip(&model.part_sections) {
            for index in part.faces.clone() {
                if let Some(slot) = sections.get_mut(index) {
                    *slot = *section;
                }
            }
        }
        // The side mirroring, kept so a remade Mech's parts take the same.
        let mut map = std::array::from_fn::<_, 8, _>(|s| s as u8);
        if !authored {
            map = std::array::from_fn::<_, 8, _>(|s| preview_section(s as u8, false));
            // In this preview the chassis faces -Z, so its left is -X. Most
            // OBJL side pairs run the other way; Linebacker's arms do not.
            // Resolve paired tags from their assembled bounds, never POLY names.
            let mut bounds = [(f32::MAX, f32::MIN); 8];
            for (face, section) in scene.faces.iter().zip(&sections) {
                if let Some(section) = section {
                    let bound = &mut bounds[usize::from(*section)];
                    for p in face.positions.iter().take(face.corners) {
                        bound.0 = bound.0.min(p.x);
                        bound.1 = bound.1.max(p.x);
                    }
                }
            }
            for (left, right) in [(1, 3), (4, 5), (6, 7)] {
                if bounds[left].0 <= bounds[left].1
                    && bounds[right].0 <= bounds[right].1
                    && bounds[left].0 + bounds[left].1 < bounds[right].0 + bounds[right].1
                {
                    map[left] = left as u8;
                    map[right] = right as u8;
                }
            }
            for section in sections.iter_mut().flatten() {
                *section = map[usize::from(*section)];
            }
        }
        // Dressed for the market until an owner's livery is put on it.
        let remade = if with_remade {
            remade_preview(chassis, &model, crate::remake::Dress::market(chassis), &map)
        } else {
            None
        };
        Some(Self {
            scene,
            sections,
            remade,
            sides: map,
        })
    }

    pub fn apply_insignia(
        &mut self,
        bytes: &[u8],
        chassis: &str,
        texture: Texture,
        bind: impl FnOnce(&chassis_model::ChassisModel, &mut [Face], usize) -> usize,
    ) -> usize {
        let model = chassis_model::geometry(bytes, chassis, 1);
        // A remade Mech wears the crest in its insignia's slots, its scheme and
        // number kept.
        if let Some(remade) = &self.remade {
            let crest = image::RgbaImage::from_raw(
                u32::from(texture.width),
                u32::from(texture.height),
                texture.texels.iter().flatten().copied().collect(),
            );
            if let Some(crest) = crest {
                let dress = crate::remake::Dress {
                    insignia: Some(std::sync::Arc::new(crest)),
                    ..remade.mech.dress.clone()
                };
                if let Some(dressed) = remade_preview(chassis, &model, dress, &self.sides) {
                    self.remade = Some(dressed);
                }
            }
        }
        let image = self.scene.images.len();
        self.scene.images.push(texture);
        bind(&model, &mut self.scene.faces, image)
    }

    /// `wear` is each section's [`mercs_shell::shell::section_wear`], 0 as
    /// authored to 255 destroyed, drawn as [`crate::battle_wear`].
    pub fn render(
        &self,
        size: (u32, u32),
        turn: f32,
        selected: usize,
        wear: [u8; 8],
    ) -> MechPreviewFrame {
        render_scene(
            &self.scene,
            &self.sections,
            size,
            turn,
            selected,
            wear,
            false,
            None,
        )
    }

    /// [`Self::render`] for the picture alone, nothing selected, under
    /// `rig` where one is given (a page's preview lane; `None` is the
    /// hall's ambient and sun, as [`Self::render`] draws): the section pass
    /// is left out where nothing reads it (no wear), as
    /// [`remade_soft::RemadeSoft::render_lit`] leaves it out.
    #[must_use]
    pub fn render_picture(
        &self,
        size: (u32, u32),
        turn: f32,
        wear: [u8; 8],
        rig: Option<&preview_light::Rig>,
    ) -> MechPreviewFrame {
        render_scene(
            &self.scene,
            &self.sections,
            size,
            turn,
            usize::MAX,
            wear,
            true,
            rig,
        )
    }
}

/// **One preview frame of `scene`**, the archive's Mech or a remade one
/// ([`remade_soft::RemadeSoft`]), and its sections from the same pass.
/// With `skip_idle_mask` the section pass is left out where nothing reads it
/// (no wear, nothing selected), and every pixel is "no section": the remade
/// Mech's forty thousand faces would draw twice a frame for nothing.
/// Under `rig` the picture is lit by its key, fill and rim
/// ([`compose_preview`]); with none, by the hall's ambient and sun.
#[allow(clippy::too_many_arguments)]
fn render_scene(
    scene: &Hangar,
    sections: &[Option<u8>],
    size: (u32, u32),
    turn: f32,
    selected: usize,
    wear: [u8; 8],
    skip_idle_mask: bool,
    rig: Option<&preview_light::Rig>,
) -> MechPreviewFrame {
    {
        let mut frame = Framebuffer::new(size.0, size.1);
        frame.colour.fill([0; 4]);
        match rig {
            Some(rig) => compose_preview(scene, &mut frame, turn, rig),
            None => {
                compose(scene, &mut frame, turn);
            }
        }
        if skip_idle_mask && selected >= 8 && wear == [0; 8] {
            let sections = vec![255; frame.colour.len()];
            return MechPreviewFrame {
                image: frame,
                sections,
                size,
            };
        }
        // Draw every face, including untagged occluders. A separate selected-only
        // mask cannot also tell a click which of the other sections is visible.
        // Red carries the section; green carries the face's scorch, sampled
        // at its centre in the model metres the GPU path uses (`ShellModel::
        // upload`), so both draw one pattern.
        let (lo, hi) = scene.bounds;
        let centre = [(lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5];
        let faces: Vec<Face> = scene
            .faces
            .iter()
            .zip(sections)
            .map(|(face, section)| {
                let mut face = *face;
                let corners = &face.positions[..face.corners];
                let n = corners.len().max(1) as f32;
                let mean = |f: fn(&Vec3) -> f32| corners.iter().map(f).sum::<f32>() / n;
                let scorch = crate::battle_wear::scorch_at([
                    (mean(|p| p.x) - centre[0]) / 100.,
                    -(mean(|p| p.z) - centre[2]) / 100.,
                    (mean(|p| p.y) - centre[1]) / 100.,
                ]);
                face.image = None;
                face.albedo = [
                    section.map_or(0, |s| 16 + s * 32),
                    (scorch * 255.).round() as u8,
                    0,
                ];
                face
            })
            .collect();
        let mut mask = Framebuffer::new(size.0, size.1);
        mask.colour.fill([0; 4]);
        let mvp = scene.camera(size.0 as f32 / size.1 as f32, turn);
        let mut device = mercs_render::software::SoftwareDevice::new(&mut mask, &scene.images);
        {
            let mut stage = mercs_render::submit::Stage::new(&mut device, size);
            stage.faces(
                &mut DrawStats::default(),
                mvp,
                &faces,
                Lighting {
                    ambient: 1.0,
                    directional: 0.0,
                    ..Lighting::default()
                },
                &scene.images,
                canopy_reflection(),
                scene.reach(turn),
            );
        }
        mercs_render::device::Device::frame_boundary(&mut device);
        let mut sections = vec![255; frame.colour.len()];
        let amber = mercs_shell::theme::palette::AMBER_BRIGHT.array();
        for (index, colour) in frame.colour.iter_mut().enumerate() {
            if mask.colour[index][3] == 0 || mask.colour[index][0] == 0 {
                continue;
            }
            let section = mask.colour[index][0] / 32;
            sections[index] = section;
            let level = wear[usize::from(section)];
            if level > 0 {
                let scorch = f32::from(mask.colour[index][1]) / 255.;
                let rgb = [0, 1, 2].map(|c| f32::from(colour[c]));
                let worn = crate::battle_wear::worn(rgb, f32::from(level) / 255., scorch);
                for c in 0..3 {
                    colour[c] = worn[c].round().clamp(0., 255.) as u8;
                }
            }
            if usize::from(section) == selected {
                for channel in 0..3 {
                    colour[channel] = (f32::from(colour[channel]) * 0.45
                        + f32::from(amber[channel]) * 0.55)
                        as u8;
                }
            }
        }
        MechPreviewFrame {
            image: frame,
            sections,
            size,
        }
    }
}

/// The hall's passes, in order, through whatever stage it is given.
fn submit(
    hangar: &Hangar,
    stage: &mut mercs_render::submit::Stage<'_>,
    stats: &mut DrawStats,
    mvp: mercs_render::math::Mat4,
    turn: f32,
) {
    let lighting = hangar.lighting();
    if !hangar.authored.is_empty() {
        stage.faces_smooth(
            stats,
            mvp,
            &hangar.authored,
            Lighting {
                dynamic: lighting.dynamic,
                ..lighting
            },
            &hangar.images,
            canopy_reflection(),
            hangar.reach(turn),
        );
    }
    if !hangar.faces.is_empty() {
        stage.faces(
            stats,
            mvp,
            &hangar.faces,
            hangar.lighting(),
            &hangar.images,
            canopy_reflection(),
            hangar.reach(turn),
        );
    }
}

#[cfg(test)]
mod mech_preview_tests {
    use super::*;

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn shipped_preview_side_pairs_are_counted_in_front_view() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let chassis: std::collections::BTreeSet<_> = assembly::spawnable_mechs(&bytes)
            .into_iter()
            .map(|m| m.chassis)
            .collect();
        let mut pairs = 0;
        let mut reversed = Vec::new();
        for name in &chassis {
            let Some(preview) = MechPreview::build_with_sides(&bytes, name, false, true, true)
            else {
                continue;
            };
            let front = preview.render((168, 220), std::f32::consts::PI, 8, [0; 8]);
            let centre = |section: u8| {
                let xs: Vec<usize> = front
                    .sections
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| **s == section)
                    .map(|(i, _)| i % 168)
                    .collect();
                (xs.len() >= 20).then(|| xs.iter().sum::<usize>() as f32 / xs.len() as f32)
            };
            for (left, right) in [(1, 3), (4, 5), (6, 7)] {
                if let (Some(l), Some(r)) = (centre(left), centre(right)) {
                    pairs += 1;
                    if l <= r {
                        reversed.push(format!(
                            "{name} sections {left}/{right}: left x {l:.1}, right x {r:.1}"
                        ));
                    }
                }
            }
        }
        println!(
            "preview side census: {} chassis, {pairs} visible pairs, {} reversed: {reversed:?}",
            chassis.len(),
            reversed.len()
        );
        assert!(pairs >= 80, "a paired-side claim must exercise the corpus");
        assert!(reversed.is_empty(), "{reversed:?}");
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_preview_rotates_and_highlights_real_tagged_geometry() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let preview = MechPreview::build_with_sides(&bytes, "commando", false, true, true)
            .expect("Commando geometry");
        let baseline = preview.render((336, 440), 3.34, 8, [0; 8]);
        let front = preview.render((336, 440), std::f32::consts::PI, 8, [0; 8]);
        for (section, viewer_right) in [(4, true), (5, false), (6, true), (7, false)] {
            let pixels: Vec<usize> = front
                .sections
                .iter()
                .enumerate()
                .filter(|(_, s)| **s == section)
                .map(|(i, _)| i)
                .collect();
            assert!(
                pixels.len() > 100,
                "section {section} must be visibly exercised"
            );
            let x = pixels.iter().map(|i| i % 336).sum::<usize>() as f32 / pixels.len() as f32;
            println!(
                "section {section}: {} visible pixels, screen x {x}",
                pixels.len()
            );
            assert_eq!(
                x > 168.0,
                viewer_right,
                "the Mech's left must be on the viewer's right"
            );
            let pixel = pixels[pixels.len() / 2];
            assert_eq!(
                front.section_at((pixel % 336) as u32, (pixel / 336) as u32),
                Some(usize::from(section))
            );
        }
        assert_eq!(front.section_at(0, 0), None);
        assert_eq!(front.section_at(336, 440), None);
        // Wear darkens the left arm in proportion and nothing else, and it
        // darkens rather than reddens.
        let at = |level: u8| {
            let mut wear = [0; 8];
            wear[4] = level;
            preview.render((336, 440), std::f32::consts::PI, 8, wear)
        };
        let (light, heavy, destroyed) = (at(40), at(160), at(255));
        let arm: Vec<usize> = (0..front.sections.len())
            .filter(|&i| front.sections[i] == 4)
            .collect();
        assert!(arm.len() > 100, "the left arm is visible");
        let brightness = |frame: &MechPreviewFrame| {
            arm.iter()
                .map(|&i| {
                    frame.image.colour[i][..3]
                        .iter()
                        .map(|&c| f32::from(c))
                        .sum::<f32>()
                })
                .sum::<f32>()
                / arm.len() as f32
        };
        let levels = [&front, &light, &heavy, &destroyed].map(brightness);
        if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
            // Every section at one wear, left to right: 0, 40, 100, 160, 210, 255.
            let sheet: Vec<MechPreviewFrame> = [0u8, 40, 100, 160, 210, 255]
                .map(|w| preview.render((336, 440), std::f32::consts::PI + 0.35, 8, [w; 8]))
                .into();
            let mut rgba = vec![[0u8; 4]; 336 * 6 * 440];
            for (n, frame) in sheet.iter().enumerate() {
                for y in 0..440 {
                    for x in 0..336 {
                        let mut p = frame.image.colour[y * 336 + x];
                        if p[3] == 0 {
                            p = [40, 44, 48, 255];
                        }
                        rgba[y * 336 * 6 + n * 336 + x] = p;
                    }
                }
            }
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                std::path::Path::new(&directory).join("battle-wear-commando.png"),
                mercs_render::png::encode_rgba(336 * 6, 440, &rgba),
            )
            .unwrap();
        }
        println!("left arm brightness by wear 0, 40, 160, 255: {levels:?}");
        assert!(
            levels.windows(2).all(|w| w[1] < w[0]),
            "proportional: {levels:?}"
        );
        assert!(
            levels[3] < levels[0] * 0.25,
            "destroyed reads charred: {levels:?}"
        );
        // Soot is a touch warm (`battle_wear::CHARRED`, red kept at 0.17 to
        // green's 0.15), so a pixel's red-to-green ratio may rise by that and
        // by rounding, and no more; the old tint took red up and green to
        // nothing. Measured against each pixel's own paint, which on a
        // Commando is partly red already.
        let warmth = crate::battle_wear::CHARRED[0] / crate::battle_wear::CHARRED[1];
        for &i in &arm {
            let [r, g, _, _] = destroyed.image.colour[i].map(f32::from);
            let [r0, g0, _, _] = front.image.colour[i].map(f32::from);
            assert!(r <= r0, "damage never raises red");
            assert!(
                r <= (g + 1.0) * (r0 / g0.max(1.0)) * warmth + 1.0,
                "damage darkens, it does not redden: {:?} from {:?}",
                destroyed.image.colour[i],
                front.image.colour[i]
            );
        }
        for (i, section) in front.sections.iter().enumerate() {
            if *section != 4 {
                assert_eq!(heavy.image.colour[i], front.image.colour[i]);
                assert_eq!(destroyed.image.colour[i], front.image.colour[i]);
            }
        }
        let authored = MechPreview::build_with_sides(&bytes, "commando", true, true, true)
            .unwrap()
            .render((336, 440), std::f32::consts::PI, 8, [0; 8]);
        assert_eq!(
            authored.image.colour, front.image.colour,
            "the lever changes IDs, never geometry"
        );
        for (a, b) in authored.sections.iter().zip(&front.sections) {
            if *a < 8 {
                assert_eq!(preview_section(*a, false), *b);
            }
        }
        let selected = preview.render((336, 440), 3.34, 0, [0; 8]);
        let rotated = preview.render((336, 440), 0.8, 8, [0; 8]);
        let highlighted = baseline
            .image
            .colour
            .iter()
            .zip(&selected.image.colour)
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "Commando preview: {} tagged faces / {}; {highlighted} highlighted pixels",
            preview.sections.iter().flatten().count(),
            preview.sections.len()
        );
        assert!(
            highlighted > 100,
            "a section tint must visibly reach the model"
        );
        assert_ne!(baseline.image.colour, rotated.image.colour);
        assert!(
            baseline.image.colour.iter().any(|p| p[3] == 0),
            "the viewport has a transparent background"
        );
    }

    /// **The software preview's glass** (lane wr13-ia3): a sheet two thirds
    /// clear in coarse blocks, its clear texels near black as the cloud
    /// sheet's are, comes out an opaque, even, dark pane of the same size.
    #[test]
    fn the_preview_glass_is_an_even_dark_opaque_pane() {
        let texels = (0..64 * 64)
            .map(|i| {
                let (x, y) = (i % 64, i / 64);
                if (x / 4 + y / 4) % 3 == 0 {
                    [230, 235, 240, 255]
                } else {
                    [12, 10, 8, 0]
                }
            })
            .collect();
        let sheet = Texture {
            width: 64,
            height: 64,
            mode_word: 0x57,
            texels,
        };
        let spread = |t: &Texture| {
            let lum: Vec<u32> = t
                .texels
                .iter()
                .map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
                .collect();
            lum.iter().max().unwrap() - lum.iter().min().unwrap()
        };
        let glass = preview_glass(&sheet);
        assert_eq!((glass.width, glass.height, glass.mode_word), (64, 64, 0));
        assert!(glass.texels.iter().all(|p| p[3] == 255), "opaque");
        assert!(
            spread(&sheet) > 600 && spread(&glass) < 30,
            "even: {}",
            spread(&glass)
        );
        let mean = glass.texels.iter().map(|p| u32::from(p[2])).sum::<u32>() / 4096;
        assert!((40..128).contains(&mean), "darker than mid grey: {mean}");
        assert!(glass.texels.iter().all(|p| p[2] >= p[0]), "cool");
    }

    /// **The review of the software preview** (lane wr13-ia3): every
    /// chassis front on, before and after the glass, with its canopy cropped
    /// 1:1; every chassis with a package, archive beside remade at four
    /// turns; and the frame's costs, on this machine's CPU. Writes into
    /// `MERCS_REVIEW_OUT`; prints `review:` lines.
    #[test]
    #[ignore = "review instrument; needs MERCS_PRJ, MERCS_REMAKE and MERCS_REVIEW_OUT"]
    fn review_the_software_preview() {
        use std::time::Instant;
        // An instrument, not an archive test: the archive suites run every
        // ignored test with MERCS_PRJ set and no review folder (their whole run
        // of 2026-12-12 failed here on the missing variable), so without one
        // there is nothing to write and nothing to review.
        let Ok(out) = std::env::var("MERCS_REVIEW_OUT") else {
            println!("review: MERCS_REVIEW_OUT is not set: no review written");
            return;
        };
        let out = std::path::PathBuf::from(out);
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let save = |name: &str, frame: &Framebuffer| {
            let path = out.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let rgba: Vec<u8> = frame.colour.iter().flatten().copied().collect();
            image::RgbaImage::from_raw(frame.width, frame.height, rgba)
                .unwrap()
                .save(&path)
                .unwrap();
        };
        let size = (480, 484);
        let front = std::f32::consts::PI;
        let chassis: std::collections::BTreeSet<_> = assembly::spawnable_mechs(&bytes)
            .into_iter()
            .map(|m| m.chassis)
            .collect();
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut worst_archive = (0.0f64, String::new());
        for name in &chassis {
            let started = Instant::now();
            let Some(after) = MechPreview::build_with_sides(&bytes, name, false, false, true)
            else {
                continue;
            };
            let built = ms(started);
            if built > worst_archive.0 {
                worst_archive = (built, name.clone());
            }
            let before = MechPreview::build_with_sides(&bytes, name, false, false, false).unwrap();
            let started = Instant::now();
            let frame = after.render(size, front, usize::MAX, [0; 8]);
            let drawn = ms(started);
            save(&format!("glass/{name}-after.png"), &frame.image);
            save(
                &format!("glass/{name}-before.png"),
                &before.render(size, front, usize::MAX, [0; 8]).image,
            );
            // The canopy's box on the frame, from its faces' corners.
            let sky = mercs_render::texture::ANIMATED_SKY_CHANNEL;
            let mvp = after.scene.camera(size.0 as f32 / size.1 as f32, front);
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            let mut canopy = 0;
            for face in after.scene.faces.iter().filter(|f| f.channel == sky) {
                canopy += 1;
                for p in &face.positions[..face.corners] {
                    let c = mvp.transform_point(*p);
                    let x = (c[0] / c[3] * 0.5 + 0.5) * size.0 as f32;
                    let y = (0.5 - c[1] / c[3] * 0.5) * size.1 as f32;
                    lo = [lo[0].min(x), lo[1].min(y)];
                    hi = [hi[0].max(x), hi[1].max(y)];
                }
            }
            println!(
                "review: glass {name}: {canopy} canopy faces, box {:.0},{:.0} to {:.0},{:.0}; archive built {built:.1} ms, drawn {drawn:.1} ms",
                lo[0], lo[1], hi[0], hi[1]
            );
        }
        println!(
            "review: worst archive build {:.1} ms ({})",
            worst_archive.0, worst_archive.1
        );
        let root = crate::remake::root();
        let mut packaged: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().join("remake.json").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        packaged.sort();
        let mut held = 0usize;
        for name in &packaged {
            let Some(archive) = MechPreview::build_with_sides(&bytes, name, false, false, true)
            else {
                println!("review: remade {name}: no archive chassis of that name");
                continue;
            };
            let started = Instant::now();
            let model = chassis_model::geometry(&bytes, name, 1);
            let geometry = ms(started);
            let started = Instant::now();
            let package = crate::remake::package(name, &model);
            let loaded = ms(started);
            let maps = package.as_ref().map_or(0, |p| {
                [
                    &p.albedo,
                    &p.normal,
                    &p.orm,
                    &p.paint_mask,
                    &p.camo,
                    &p.number,
                    &p.insignia,
                ]
                .iter()
                .map(|m| m.as_raw().len())
                .sum::<usize>()
                    + p.albedo_dark.as_ref().map_or(0, |m| m.as_raw().len())
            });
            let albedo = package.as_ref().map_or((0, 0), |p| p.albedo.dimensions());
            let started = Instant::now();
            let light = (
                archive.scene.ambient,
                archive.scene.sun,
                archive.scene.sunlight,
            );
            let Some(soft) = remade_soft::build_dressed(
                name,
                &model,
                archive.sides,
                light,
                crate::remake::Dress::market(name),
            ) else {
                println!("review: remade {name}: did not build ({:?})", package.err());
                continue;
            };
            let finished = ms(started);
            held += soft.held;
            let mut draws = Vec::new();
            for k in 0..4 {
                let turn = front + k as f32 * std::f32::consts::FRAC_PI_2;
                let started = Instant::now();
                let frame = soft.render_lit(size, turn, usize::MAX, [0; 8], None);
                draws.push(ms(started));
                save(&format!("remade/{name}-t{k}-remade.png"), &frame.image);
                save(
                    &format!("remade/{name}-t{k}-archive.png"),
                    &archive.render(size, turn, usize::MAX, [0; 8]).image,
                );
                // Cut by the frame's edge: any drawn pixel in the outer column or row.
                let w = size.0 as usize;
                let edge = frame.image.colour.iter().enumerate().any(|(i, p)| {
                    p[3] != 0
                        && (i % w == 0
                            || i % w == w - 1
                            || i / w == 0
                            || i / w == size.1 as usize - 1)
                });
                if edge {
                    println!("review: remade {name}: turn {k} touches the frame's edge");
                }
            }
            println!(
                "review: remade {name}: geometry {geometry:.1} ms (on the frame), package {loaded:.0} ms cold, faces and albedo {finished:.0} ms (both off the frame); {} triangles, albedo {}x{} to {}, maps {:.1} MB in the package cache, {:.1} MB held by the preview; draws {:.1}/{:.1}/{:.1}/{:.1} ms",
                soft.triangles,
                albedo.0,
                albedo.1,
                remade_soft::ALBEDO_SIDE,
                maps as f64 / 1_048_576.0,
                soft.held as f64 / 1_048_576.0,
                draws[0],
                draws[1],
                draws[2],
                draws[3]
            );
        }
        println!(
            "review: {} packages, {:.1} MB held by the preview for all (it keeps {})",
            packaged.len(),
            held as f64 / 1_048_576.0,
            remade_soft::KEPT
        );
    }
}
