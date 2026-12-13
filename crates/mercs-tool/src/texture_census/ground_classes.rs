//! `ground-classes`: the ground classes table checked against the archive,
//! and one review sheet per class.
//!
//! Task G1 of [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! summarised in `docs/design/ground-classes.md`. The table
//! (`crates/mercs-terrain/data/ground-classes.csv`) gives a relief class
//! ([`mercs_terrain::GroundClass`]) to every image the ground relief needs
//! one for:
//!
//! - **the floor**: each mission scene's floor quad, registry identifier
//!   `0x14A` (`face_images::GROUND_REGISTRY_ID`), every frame of it, on the 64
//!   maps whose `PLNT` draws the quad;
//! - **the sheets**: every image a face of an authored terrain sheet (a
//!   placement of node kind 5) shows, per mission scene and per random
//!   contract planet;
//! - **the MercNet maps** (item 6 of the next ten): each `Missions\<id>.MWM`
//!   beside the archive, its members laid beneath the archive's as a net game
//!   lays them, its floor and sheets filed under its scene `<id>scn1`
//!   ([`maps`]). They stay out of the mission scenes' totals, which reconcile
//!   with T1's census of `MW2.PRJ` alone.
//!
//! A row is keyed by the scene and the image's pixel key (T1's
//! [`TextureKey`]). The walk counts what it counts the way `texture-census`
//! does, so the totals reconcile with T1's per image: a placement is a sheet
//! when the census files it under [`Use::Terrain`] (node kind 5, not the
//! backdrop, not a pool's model, not hidden at load or beneath a destroyed
//! form's stub).
//!
//! **A random contract is filed under its planet** (`random:<env>plt1`), task
//! G1b. The shell picks one of the 55 environment prefixes of its catalog
//! (`mercs_campaign::random_contract::Catalog`, read from `MW2SHELL.DLL` beside
//! the archive) and includes `<prefix>plt1`; that planet's closure is the only
//! part of a contract's world that authors images, so it decides the floor and
//! what every one of the 49 areas' sheets shows ([`contract_closure`]). A
//! planet's rows are its floor and the union of its images over all 49 areas;
//! `random-areas.csv` in the output keeps the per-area detail.
//!
//! It checks:
//!
//! - every floor and sheet image the walk finds has exactly one row, and every
//!   row is found;
//! - each row's name is the names of the images the scene binds under its
//!   key, and its `family` is T2's (`crates/mercs-texgen/data/families.csv`);
//! - a row whose basis is `family` has the class T2's family and kind settle
//!   ([`family_class`]), and a row decided by looking says why in its note;
//! - one key has one class wherever it is drawn.
//!
//! It writes, into a directory that must not exist yet, `ground-classes.json`
//! (the counts per class and role, the scenes' and planets' floors, the
//! reconciliation), `observed.csv` (what the walk found), `random-areas.csv`
//! (each planet's images per area) and `sheets/<class>_<page>.png`,
//! `sheets/floors_<page>.png` (every scene's floor) and
//! `sheets/unclassified_<page>.png` for anything the table lacks. It writes
//! everything first and fails afterwards, so the sheets show what is missing.
//!
//! `MERCS_GROUND_CLASSES_TABLE`, when set, names a table file to check in
//! place of the committed one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::mwm::MercNetMap;
use mercs_assets::{effects, mesh, scene};
use mercs_formats::{bwd, prj_directory};
use mercs_terrain::GroundClass;
use mercs_texgen::TextureKey;
use mercs_texgen::families::{self, Family, FamilyRow};
use serde_json::{Value, json};

use super::model::{ImageRecord, Use, csv_row};
use super::{sheet, walk};

/// The committed table.
pub const TABLE: &str = include_str!("../../../mercs-terrain/data/ground-classes.csv");

/// The table's columns, in order.
pub const COLUMNS: [&str; 8] = [
    "scene", "role", "key", "name", "class", "family", "basis", "note",
];

/// The one planet W1's world census binds the random areas through
/// (`mercs_remake::world_census::RANDOM_PLANET`, the planet the install's
/// loose `randwld1.bwd` names). The walk covers every planet; this one only
/// reconciles with W1's figures.
pub const W1_PLANET: &str = "bet1plt1";

/// The resource the random-contract generator writes per contract and every
/// scenario template includes; it holds the planet, the enemy groups and the
/// areas (`mercs_campaign::random_contract::generate`).
pub const CONTRACT_WORLD: &str = "randwld1";

/// The figures the walk must reproduce: the mission scenes, how many draw a
/// floor (`docs/formats/environment-parameters.md`), the random areas
/// (`mercs_campaign::random_contract::AREAS`), and the shell's environment
/// prefixes (`docs/behavior/campaign-random-contracts.md`), each a planet
/// whose `PLNT` draws the floor.
pub const MISSION_SCENES: usize = 108;
pub const FLOORS_DRAWN: usize = 64;
pub const FLOORS_SUPPRESSED: usize = 4;
pub const RANDOM_AREAS: usize = 49;
pub const PLANETS: usize = 55;

/// The MercNet maps the install ships beside the archive
/// (`docs/behavior/netmech.md`): `BAS1` to `BAS4`, `FAL1`, `FRE1` to
/// `FRE3`, `FRE5`, `FRE7`, `FRE8`, `FREA` and `FREB`.
pub const MERCNET_MAPS: usize = 13;

/// The images W1's census lists as drawn by terrain sheets
/// (`terrain-images.csv`, run `census-2026-10-03d`), by `CEL` identifier,
/// over the mission scenes and the random areas bound through [`W1_PLANET`].
pub const W1_TERRAIN_IMAGES: usize = 54;

/// The part an image plays in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// The floor quad's image.
    Floor,
    /// An image on a terrain sheet's faces.
    Sheet,
}

impl Role {
    pub const ALL: [Role; 2] = [Role::Floor, Role::Sheet];

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Role::Floor => "floor",
            Role::Sheet => "sheet",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|role| role.slug() == slug)
    }
}

/// Why a row has its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Basis {
    /// T2's family and kind settle it ([`family_class`]).
    Family,
    /// Decided by looking at the image; the note says why.
    Looked,
}

impl Basis {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Basis::Family => "family",
            Basis::Looked => "looked",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Basis> {
        [Basis::Family, Basis::Looked]
            .into_iter()
            .find(|basis| basis.slug() == slug)
    }
}

/// The class T2's family and kind settle on their own, or `None` where the
/// image has to be looked at.
///
/// - natural ground takes its kind's class, `dirt` included: the owner made
///   it a class of its own (his answer 5 to wave 1, 2026-10-03), where G1
///   had looked at each dirt image and filed it under grass or rock;
/// - paved ground, building surfaces, metal panels, signage, vehicles and
///   cockpits are built: flat;
/// - water is water;
/// - sky and keyed sprites have no ground reading.
#[must_use]
pub fn family_class(family: Family, kind: &str) -> Option<GroundClass> {
    match family {
        Family::Ground => match kind {
            "grass" => Some(GroundClass::Grass),
            "dirt" => Some(GroundClass::Dirt),
            "rock" => Some(GroundClass::Rock),
            "sand" => Some(GroundClass::Sand),
            "snow-ice" => Some(GroundClass::Snow),
            "lava" => Some(GroundClass::Lava),
            _ => None,
        },
        Family::Paved
        | Family::Facade
        | Family::MetalPanel
        | Family::Signage
        | Family::VehicleProp
        | Family::Cockpit => Some(GroundClass::Flat),
        Family::Water => Some(GroundClass::Water),
        Family::Sky | Family::SpriteEffect => None,
    }
}

/// T2's family and kind as the table writes them: `ground/grass`, or the
/// family alone where it takes no kind.
#[must_use]
pub fn family_text(row: &FamilyRow) -> String {
    if row.kind.is_empty() {
        row.family.slug().to_owned()
    } else {
        format!("{}/{}", row.family.slug(), row.kind)
    }
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassRow {
    /// A mission scene, or a random contract's planet, `random:<env>plt1`.
    pub scene: String,
    pub role: Role,
    pub key: TextureKey,
    /// The names of the images the scene binds under the key, `|` between.
    pub name: String,
    pub class: GroundClass,
    /// T2's family and kind ([`family_text`]).
    pub family: String,
    pub basis: Basis,
    pub note: String,
    /// The line it was read from, from one.
    pub line: usize,
}

/// Parse a table. Fields are plain: no quotes, and so no commas inside one.
///
/// # Errors
///
/// The header is not [`COLUMNS`], a line has the wrong number of fields or a
/// quote, a role, class, basis or key does not parse, or a scene, role and
/// key repeat.
pub fn parse(text: &str) -> Result<Vec<ClassRow>, String> {
    let mut lines = text.lines().enumerate();
    let header = lines.next().map(|(_, line)| line.trim_end_matches('\r'));
    if header != Some(COLUMNS.join(",").as_str()) {
        return Err(format!("line 1: the header is not {:?}", COLUMNS.join(",")));
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, line) in lines {
        let number = index + 1;
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let fail = |message: String| format!("line {number}: {message}");
        if line.contains('"') {
            return Err(fail("a quote; the table's fields are plain".to_owned()));
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != COLUMNS.len() {
            return Err(fail(format!(
                "{} fields, not {}",
                fields.len(),
                COLUMNS.len()
            )));
        }
        let role = Role::from_slug(fields[1])
            .ok_or_else(|| fail(format!("role {:?} is not floor or sheet", fields[1])))?;
        let key = TextureKey::from_hex(fields[2])
            .ok_or_else(|| fail(format!("key {:?} is not 64 hex digits", fields[2])))?;
        let class = GroundClass::from_name(fields[4])
            .filter(|class| class.name() == fields[4])
            .ok_or_else(|| fail(format!("class {:?} is not a ground class", fields[4])))?;
        let basis = Basis::from_slug(fields[6])
            .ok_or_else(|| fail(format!("basis {:?} is not family or looked", fields[6])))?;
        if fields[0].is_empty() || fields[3].is_empty() || fields[5].is_empty() {
            return Err(fail("an empty scene, name or family".to_owned()));
        }
        if !seen.insert((fields[0].to_owned(), role, key)) {
            return Err(fail(format!(
                "{} {} {} repeats",
                fields[0],
                role.slug(),
                key.short()
            )));
        }
        rows.push(ClassRow {
            scene: fields[0].to_owned(),
            role,
            key,
            name: fields[3].to_owned(),
            class,
            family: fields[5].to_owned(),
            basis,
            note: fields[7].to_owned(),
            line: number,
        });
    }
    Ok(rows)
}

/// The committed table, parsed.
///
/// # Errors
///
/// As [`parse`].
pub fn table() -> Result<Vec<ClassRow>, String> {
    parse(TABLE)
}

/// One image the walk found in one scene, under one role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The images under the key the scene binds there.
    pub ids: BTreeSet<u16>,
    /// Faces showing it: one for the floor, each frame counted.
    pub faces: u64,
}

/// What a scene's `PLNT` does with the floor quad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Floor {
    Drawn,
    Suppressed,
    NoPlnt,
}

impl Floor {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Floor::Drawn => "drawn",
            Floor::Suppressed => "suppressed",
            Floor::NoPlnt => "no-plnt",
        }
    }
}

/// Everything the walk found.
#[derive(Debug, Clone, Default)]
pub struct Walk {
    /// Per scene, role and key.
    pub found: BTreeMap<(String, Role, TextureKey), Found>,
    /// Each mission scene's map and floor state, in walk order.
    pub scenes: Vec<(String, String, Floor)>,
    /// Each random contract planet's resource and floor state, in the shell
    /// catalog's order, with its sheet faces over the 49 areas: those whose
    /// image the planet binds, and those it leaves unbound.
    pub planets: Vec<PlanetWalk>,
    /// The random areas walked, by resource name.
    pub areas: Vec<String>,
    /// Over the mission scenes only, per image: scenes whose floor shows it,
    /// and sheet faces showing it, for the join with T1's census.
    pub mission_floor_scenes: BTreeMap<u16, u64>,
    pub mission_sheet_faces: BTreeMap<u16, u64>,
    /// Over every planet's areas: sheet faces per image.
    pub random_sheet_faces: BTreeMap<u16, u64>,
    /// The images the areas' sheets show through [`W1_PLANET`], W1's binding.
    pub w1_random_images: BTreeSet<u16>,
    /// Per planet, area and key: what that area's sheets show on that planet.
    pub by_area: BTreeMap<(String, String, TextureKey), Found>,
    /// The scenario templates the contract closure was checked against.
    pub templates: Vec<String>,
    /// Each MercNet map, as walked, in the `Missions` directory's order.
    pub maps: Vec<MapWalk>,
}

/// One MercNet map, as walked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapWalk {
    /// The map's id, its archive's stem (`BAS1`).
    pub id: String,
    /// The scene its rows sit under, `<id>scn1`.
    pub scene: String,
    /// The planet resource its closure includes, folded.
    pub planet: String,
    pub floor: Floor,
    /// Sheet faces over its scene, each counted once per image it can show.
    pub sheet_faces: u64,
}

/// One random contract planet, as walked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanetWalk {
    /// The resource the shell includes, `<env>plt1`.
    pub planet: String,
    pub floor: Floor,
    /// Sheet faces over the 49 areas whose image this planet binds, counted
    /// once per face, and those it binds to nothing.
    pub sheet_faces_bound: u64,
    pub sheet_faces_unbound: u64,
}

/// The label a random contract's planet is filed under.
#[must_use]
pub fn random_label(planet: &str) -> String {
    format!("random:{planet}")
}

/// The planets a random contract can pick: the shell catalog's environment
/// prefixes plus `plt1`, in catalog order, each once.
///
/// # Errors
///
/// `MW2SHELL.DLL` is not beside the archive, or is not the supported image.
pub fn planets(archive: &Path) -> Result<Vec<String>, String> {
    let shell = archive.with_file_name("MW2SHELL.DLL");
    let bytes = fs::read(&shell).map_err(|error| {
        format!(
            "{}: {error}; the random contracts' planets are read from the shell beside MW2.PRJ",
            shell.display()
        )
    })?;
    let catalog = mercs_campaign::random_contract::Catalog::from_shell(&bytes)?;
    let mut planets: Vec<String> = Vec::new();
    for environment in &catalog.environments {
        let planet = format!("{}plt1", environment.to_ascii_lowercase());
        if !planets.contains(&planet) {
            planets.push(planet);
        }
    }
    Ok(planets)
}

/// The scenario templates a campaign contract copies to its scene,
/// `mis<family>scn<size>`: ten families, one or two enemy groups
/// (`mercs_campaign::random_contract::generate`).
#[must_use]
pub fn campaign_templates() -> Vec<String> {
    (0..10)
        .flat_map(|family| (1..=2).map(move |size| format!("mis{family}scn{size}")))
        .collect()
}

/// A random contract's world as the loader opens it, for the registry:
/// `template`'s closure with `planet`'s closure where the template includes
/// [`CONTRACT_WORLD`].
///
/// The generated world includes the planet first, then the enemy groups and
/// the areas; none of those author an image (the walk checks the areas, and
/// the groups name only chassis models), so the planet stands in for the
/// whole generated resource. The template's own includes, the shot and
/// explosion libraries among them, keep their places before and after it,
/// since the registry is resolved over the closure in load order.
#[must_use]
pub fn contract_closure(
    resources: &BTreeMap<String, Vec<u8>>,
    template: &str,
    planet: &str,
) -> Vec<(String, Vec<u8>)> {
    let fetch = |wanted: &str| {
        if wanted == CONTRACT_WORLD {
            resources.get(planet).cloned()
        } else {
            resources.get(wanted).cloned()
        }
    };
    mercs_formats::bwd_graph::build(template, fetch)
        .visits
        .iter()
        .filter_map(|visit| {
            fetch(&visit.folded_name).map(|bytes| {
                let name = if visit.folded_name == CONTRACT_WORLD {
                    planet.to_owned()
                } else {
                    visit.authored_name.clone()
                };
                (name, bytes)
            })
        })
        .collect()
}

/// The resources of a closure that author image registry records, in order:
/// what decides the registry.
fn registry_authors(closure: &[(String, Vec<u8>)]) -> Vec<String> {
    closure
        .iter()
        .filter(|(_, bytes)| {
            bwd::parse(bytes).is_ok_and(|file| {
                mercs_formats::image_registry::authoring_records(bytes, &file)
                    .is_ok_and(|records| !records.is_empty())
            })
        })
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect()
}

/// The MercNet maps beside `archive` (`Missions\*.MWM`,
/// [`mercs_assets::mwm::maps_beside_archive`]), each read, in file order.
/// None when the directory is missing, which [`figures`] then reports.
///
/// # Errors
///
/// A map's archive is unreadable.
pub fn maps(archive: &Path) -> Result<Vec<MercNetMap>, String> {
    mercs_assets::mwm::maps_beside_archive(archive)
        .iter()
        .map(|path| MercNetMap::read(path).map_err(|error| format!("{}: {error}", path.display())))
        .collect()
}

/// One scene's floor images and sheet faces per image, from its closure as
/// the loader opens it.
struct SceneWalk {
    /// The planet resource the closure includes, folded; empty for none.
    planet: String,
    floor: Floor,
    floor_ids: BTreeSet<u16>,
    sheet_faces: BTreeMap<u16, u64>,
}

fn walk_scene(
    archive: &[u8],
    sheets: &mut SheetWalker,
    closure: &[(String, Vec<u8>)],
) -> SceneWalk {
    let world = mercs_app::world::assemble(archive, closure);
    let planet = closure
        .iter()
        .find_map(|(name, bytes)| bwd::parse_planet(bytes).map(|planet| (name, planet)));
    let floor = match &planet {
        Some((_, planet)) if planet.draws_ground_quad() => Floor::Drawn,
        Some(_) => Floor::Suppressed,
        None => Floor::NoPlnt,
    };
    let floor_ids = if floor == Floor::Drawn {
        slots(&world.bindings, face_images::GROUND_REGISTRY_ID)
            .into_iter()
            .filter_map(|slot| world.bindings.images().get(slot))
            .map(|image| image.image_id)
            .collect()
    } else {
        BTreeSet::new()
    };
    let backdrop = backdrop_names(&world);
    let faces = sheets.faces(closure, &pool_geometry(closure), &world.bindings, &backdrop);
    SceneWalk {
        planet: planet
            .as_ref()
            .map(|(name, _)| name.to_ascii_lowercase())
            .unwrap_or_default(),
        floor,
        floor_ids,
        sheet_faces: faces.by_image,
    }
}

/// Walk every mission scene's floor and sheets, each of `maps`' (the
/// MercNet maps, each laid beneath the archive as a net game lays it), and
/// each of `planets`' floor and sheets over every random area.
///
/// # Errors
///
/// A planet or an area is missing from the archive, an area authors images
/// of its own, a map's scene has no closure, or the campaign's scenario
/// templates do not all place the generated world at the same point among
/// the resources that author images: each would make the planet's binding
/// depend on more than the planet.
pub fn walk_archive(
    archive: &[u8],
    images: &BTreeMap<u16, ImageRecord>,
    planets: &[String],
    maps: &[MercNetMap],
) -> Result<Walk, String> {
    let resources = assembly::bwd_resources(archive);
    let mut sheets = SheetWalker::new(archive);
    let mut walk = Walk::default();

    for scene_name in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene_name);
        if closure.is_empty() {
            continue;
        }
        let scene = walk_scene(archive, &mut sheets, &closure);
        walk.scenes
            .push((scene_name.clone(), scene.planet, scene.floor));
        for id in scene.floor_ids {
            *walk.mission_floor_scenes.entry(id).or_default() += 1;
            record(&mut walk.found, images, &scene_name, Role::Floor, id, 1);
        }
        for (id, count) in scene.sheet_faces {
            *walk.mission_sheet_faces.entry(id).or_default() += count;
            record(&mut walk.found, images, &scene_name, Role::Sheet, id, count);
        }
    }

    // **The MercNet maps** (item 6 of the next ten): each map's members
    // beneath the archive's, the archive winning a name both hold, as a net
    // game assembles it (`mercs_session::net_game::assemble_match`). The
    // shell's star files a game adds name only Mechs. Their rows sit under
    // the map's scene, `<id>scn1`; their images stay out of the mission
    // scenes' totals, which reconcile with T1's census of `MW2.PRJ` alone.
    for map in maps {
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let scene_name = map.scene();
        let closure = assembly::closure_of(&layered, &scene_name);
        if closure.is_empty() {
            return Err(format!(
                "map {}: its scene {scene_name} has no closure",
                map.id
            ));
        }
        let scene = walk_scene(archive, &mut sheets, &closure);
        for &id in &scene.floor_ids {
            record(&mut walk.found, images, &scene_name, Role::Floor, id, 1);
        }
        let mut sheet_faces = 0;
        for (&id, &count) in &scene.sheet_faces {
            sheet_faces += count;
            record(&mut walk.found, images, &scene_name, Role::Sheet, id, count);
        }
        walk.maps.push(MapWalk {
            id: map.id.clone(),
            scene: scene_name,
            planet: scene.planet,
            floor: scene.floor,
            sheet_faces,
        });
    }

    // The areas: each placed as its own closure, which must author no image.
    let mut areas = Vec::new();
    for area in mercs_campaign::random_contract::AREAS {
        if !resources.contains_key(area) {
            return Err(format!("random area {area} is not in the archive"));
        }
        let placed = assembly::closure_of(&resources, area);
        let authors = registry_authors(&placed);
        if !authors.is_empty() {
            return Err(format!("random area {area} authors images in {authors:?}"));
        }
        // Whether a resource is the backdrop is decided by its own blocks.
        let backdrop = backdrop_names(&mercs_app::world::assemble(archive, &placed));
        walk.areas.push(area.to_owned());
        areas.push((area, placed, backdrop));
    }

    // The templates: every one must open the generated world at the same
    // point among the resources that author images.
    walk.templates = campaign_templates();
    let mut authors_by_template = BTreeMap::new();
    for template in &walk.templates {
        if !resources.contains_key(template.as_str()) {
            return Err(format!(
                "scenario template {template} is not in the archive"
            ));
        }
        let closure = contract_closure(&resources, template, W1_PLANET);
        authors_by_template.insert(template.clone(), registry_authors(&closure));
    }
    let first = &walk.templates[0];
    for (template, authors) in &authors_by_template {
        if authors != &authors_by_template[first] {
            return Err(format!(
                "templates {first} and {template} author images differently: {:?} against {authors:?}",
                authors_by_template[first]
            ));
        }
    }

    for planet in planets {
        if !resources.contains_key(planet.as_str()) {
            return Err(format!("planet {planet} is not in the archive"));
        }
        let label = random_label(planet);
        let closure = contract_closure(&resources, first, planet);
        let bindings = face_images::bind(archive, &face_images::registry_from_closure(&closure));
        let pools = pool_geometry(&closure);
        let floor = match closure
            .iter()
            .find_map(|(_, bytes)| bwd::parse_planet(bytes))
        {
            Some(plnt) if plnt.draws_ground_quad() => Floor::Drawn,
            Some(_) => Floor::Suppressed,
            None => Floor::NoPlnt,
        };
        if floor == Floor::Drawn {
            let ids: BTreeSet<u16> = slots(&bindings, face_images::GROUND_REGISTRY_ID)
                .into_iter()
                .filter_map(|slot| bindings.images().get(slot))
                .map(|image| image.image_id)
                .collect();
            for id in ids {
                record(&mut walk.found, images, &label, Role::Floor, id, 1);
            }
        }
        let mut walked = PlanetWalk {
            planet: planet.clone(),
            floor,
            sheet_faces_bound: 0,
            sheet_faces_unbound: 0,
        };
        for (area, placed, backdrop) in &areas {
            let faces = sheets.faces(placed, &pools, &bindings, backdrop);
            walked.sheet_faces_bound += faces.bound;
            walked.sheet_faces_unbound += faces.unbound;
            for (id, count) in faces.by_image {
                *walk.random_sheet_faces.entry(id).or_default() += count;
                if planet == W1_PLANET {
                    walk.w1_random_images.insert(id);
                }
                record(&mut walk.found, images, &label, Role::Sheet, id, count);
                if let Some(key) = images.get(&id).and_then(|record| record.key) {
                    let entry = walk
                        .by_area
                        .entry((planet.clone(), (*area).to_owned(), key))
                        .or_default();
                    entry.ids.insert(id);
                    entry.faces += count;
                }
            }
        }
        walk.planets.push(walked);
    }
    Ok(walk)
}

/// The geometry of the effect and projectile pools a closure loads: a
/// placement of one is a pool's model, not a sheet.
fn pool_geometry(closure: &[(String, Vec<u8>)]) -> BTreeSet<u16> {
    effects::effect_library(closure)
        .slots
        .iter()
        .chain(effects::projectile_library(closure).slots.iter())
        .filter_map(|slot| slot.geometry_id)
        .collect()
}

fn backdrop_names(world: &mercs_app::world::MissionWorld) -> BTreeSet<String> {
    world
        .resources
        .iter()
        .filter(|resource| resource.backdrop)
        .map(|resource| resource.name.to_ascii_lowercase())
        .collect()
}

fn record(
    found: &mut BTreeMap<(String, Role, TextureKey), Found>,
    images: &BTreeMap<u16, ImageRecord>,
    scene: &str,
    role: Role,
    id: u16,
    faces: u64,
) {
    let Some(key) = images.get(&id).and_then(|record| record.key) else {
        return;
    };
    let entry = found.entry((scene.to_owned(), role, key)).or_default();
    entry.ids.insert(id);
    entry.faces += faces;
}

/// The binding slots a registry identifier shows: every frame of a frame
/// set, or its one image.
fn slots(bindings: &ImageBindings, registry_id: u16) -> Vec<usize> {
    match bindings.frame_count(registry_id) {
        0 => bindings
            .resolve_registry_id(registry_id)
            .map(|slot| vec![slot])
            .unwrap_or_default(),
        count => (0..count)
            .filter_map(|frame| bindings.resolve_frame(registry_id, frame).ok())
            .collect(),
    }
}

/// The terrain sheets' faces, with the `POLY` meshes cached across scenes.
struct SheetWalker<'a> {
    archive: &'a [u8],
    poly_by_id: HashMap<u16, prj_directory::PrjResourceEntry>,
    meshes: HashMap<u16, Option<mesh::Mesh>>,
}

impl<'a> SheetWalker<'a> {
    fn new(archive: &'a [u8]) -> Self {
        let poly_by_id = prj_directory::parse_group(archive, "POLY")
            .map(|group| {
                group
                    .resources
                    .into_iter()
                    .map(|entry| (entry.id, entry))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            archive,
            poly_by_id,
            meshes: HashMap::new(),
        }
    }

    /// Faces per image over the sheets `placed` places, bound by `bindings`.
    /// `pool_geometry` is the pools' models ([`pool_geometry`]).
    ///
    /// The tests are `texture-census`'s, in its order: a backdrop resource,
    /// then a pool's model, then a destroyed form, then node kind 5. A face
    /// counts once for each distinct image it can show.
    fn faces(
        &mut self,
        placed: &[(String, Vec<u8>)],
        pool_geometry: &BTreeSet<u16>,
        bindings: &ImageBindings,
        backdrop: &BTreeSet<String>,
    ) -> SheetFaces {
        let mut faces = SheetFaces::default();
        for (resource, (_, bytes)) in scene::resolve_closure(placed).iter().zip(placed) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            if resolved.blocks.is_empty() || backdrop.contains(&resource.name.to_ascii_lowercase())
            {
                continue;
            }
            let stubs: BTreeSet<i16> = bwd::parse(bytes)
                .ok()
                .and_then(|file| bwd::static_object_records(bytes, &file).ok())
                .map(|records| {
                    records
                        .iter()
                        .map(|record| record.secondary_placement_key)
                        .filter(|key| *key >= 0)
                        .collect()
                })
                .unwrap_or_default();
            let (archive, poly_by_id, meshes) = (self.archive, &self.poly_by_id, &mut self.meshes);
            let assembled = scene::assemble(resolved, scene::SCENE_BASIS, |id| {
                let key = u16::try_from(id).ok()?;
                meshes
                    .entry(key)
                    .or_insert_with(|| {
                        let entry = poly_by_id.get(&key)?;
                        let content = prj_directory::resource_content(archive, entry).ok()?;
                        let parsed = mercs_formats::poly::parse(content).ok()?;
                        Some(mesh::build(&parsed, scene::SCENE_BASIS))
                    })
                    .clone()
            });
            for instance in &assembled.instances {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                if u16::try_from(instance.geometry_id).is_ok_and(|id| pool_geometry.contains(&id))
                    || walk::destroyed(&resolved.placements, instance.placement, &stubs)
                    || Use::of_node_kind(placement.node_kind) != Use::Terrain
                {
                    continue;
                }
                for face in &instance.faces {
                    let Ok(registry_id) = face_images::textured_registry_id(face.surface_word)
                    else {
                        continue;
                    };
                    let shown: BTreeSet<u16> = slots(bindings, registry_id)
                        .into_iter()
                        .filter_map(|slot| bindings.images().get(slot))
                        .map(|image| image.image_id)
                        .collect();
                    if shown.is_empty() {
                        faces.unbound += 1;
                    } else {
                        faces.bound += 1;
                    }
                    for id in shown {
                        *faces.by_image.entry(id).or_default() += 1;
                    }
                }
            }
        }
        faces
    }
}

/// What the sheets of one closure show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SheetFaces {
    /// Faces per image, a face counted once for each image it can show.
    by_image: BTreeMap<u16, u64>,
    /// Textured faces that show at least one image, and those whose
    /// registry identifier the bindings leave empty, each counted once.
    bound: u64,
    unbound: u64,
}

/// What the table gets wrong against the walk and T2's table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Check {
    /// Found, with no row: scene, role and key.
    pub missing: Vec<(String, Role, TextureKey)>,
    /// Rows the walk did not find, by line.
    pub extra: Vec<usize>,
    /// Rows whose facts or rules fail, by line, with what fails.
    pub mismatched: Vec<(usize, String)>,
    /// Keys given more than one class.
    pub split_keys: Vec<TextureKey>,
}

impl Check {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty()
            && self.extra.is_empty()
            && self.mismatched.is_empty()
            && self.split_keys.is_empty()
    }
}

/// The names the table writes for the images found under one key.
#[must_use]
pub fn names_of(found: &Found, images: &BTreeMap<u16, ImageRecord>) -> String {
    found
        .ids
        .iter()
        .filter_map(|id| images.get(id))
        .map(|record| record.name().to_owned())
        .collect::<Vec<_>>()
        .join("|")
}

/// Check `rows` against what the walk found and T2's `families`.
#[must_use]
pub fn check(
    found: &BTreeMap<(String, Role, TextureKey), Found>,
    images: &BTreeMap<u16, ImageRecord>,
    rows: &[ClassRow],
    families: &[FamilyRow],
) -> Check {
    let family_of: BTreeMap<TextureKey, &FamilyRow> =
        families.iter().map(|row| (row.key, row)).collect();
    let mut result = Check::default();
    let by_id: BTreeMap<(&str, Role, TextureKey), &ClassRow> = rows
        .iter()
        .map(|row| ((row.scene.as_str(), row.role, row.key), row))
        .collect();
    for (scene, role, key) in found.keys() {
        if !by_id.contains_key(&(scene.as_str(), *role, *key)) {
            result.missing.push((scene.clone(), *role, *key));
        }
    }
    let mut classes: BTreeMap<TextureKey, BTreeSet<GroundClass>> = BTreeMap::new();
    for row in rows {
        classes.entry(row.key).or_default().insert(row.class);
        let Some(entry) = found.get(&(row.scene.clone(), row.role, row.key)) else {
            result.extra.push(row.line);
            continue;
        };
        let mut differs = Vec::new();
        let names = names_of(entry, images);
        if row.name != names {
            differs.push(format!("name {} against {names}", row.name));
        }
        match family_of.get(&row.key) {
            None => differs.push("no row in T2's families table".to_owned()),
            Some(family) => {
                let text = family_text(family);
                if row.family != text {
                    differs.push(format!("family {} against T2's {text}", row.family));
                }
                let settled = family_class(family.family, &family.kind);
                match row.basis {
                    Basis::Family if settled != Some(row.class) => differs.push(format!(
                        "basis family, but {text} settles {}",
                        settled.map_or("nothing", GroundClass::name)
                    )),
                    Basis::Looked if row.note.trim().is_empty() => {
                        differs.push("basis looked with no note".to_owned());
                    }
                    _ => {}
                }
            }
        }
        if !differs.is_empty() {
            result.mismatched.push((row.line, differs.join("; ")));
        }
    }
    result.split_keys = classes
        .into_iter()
        .filter(|(_, set)| set.len() > 1)
        .map(|(key, _)| key)
        .collect();
    result
}

/// How the walk's per-image totals compare with T1's census.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CensusJoin {
    /// Images whose floor scenes differ from the census's ground faces:
    /// the image, the walk's count and the census's.
    pub floor_differs: Vec<(u16, u64, u64)>,
    /// Images whose sheet faces differ from the census's terrain faces.
    pub sheet_differs: Vec<(u16, u64, u64)>,
}

impl CensusJoin {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.floor_differs.is_empty() && self.sheet_differs.is_empty()
    }
}

/// Join the walk's mission-scene totals with T1's census, image by image.
#[must_use]
pub fn join_census(walk: &Walk, images: &BTreeMap<u16, ImageRecord>) -> CensusJoin {
    let mut join = CensusJoin::default();
    for (use_, ours, differs) in [
        (
            Use::Ground,
            &walk.mission_floor_scenes,
            &mut join.floor_differs,
        ),
        (
            Use::Terrain,
            &walk.mission_sheet_faces,
            &mut join.sheet_differs,
        ),
    ] {
        let ids: BTreeSet<u16> = ours
            .keys()
            .copied()
            .chain(
                images
                    .values()
                    .filter(|record| record.usage.by_use.contains_key(&use_))
                    .map(|record| record.id),
            )
            .collect();
        for id in ids {
            let walked = ours.get(&id).copied().unwrap_or(0);
            let census = images
                .get(&id)
                .and_then(|record| record.usage.by_use.get(&use_))
                .copied()
                .unwrap_or(0);
            if walked != census {
                differs.push((id, walked, census));
            }
        }
    }
    join
}

/// Run the check of the table against `archive` and draw the sheets into the
/// new directory `output`.
///
/// # Errors
///
/// The archive or a table is unreadable, `output` already holds something, a
/// file cannot be written, or, after everything is written, the table does
/// not cover the walk exactly or the walk does not reconcile with the census.
pub fn run(archive: &Path, output: &Path) -> Result<Value, crate::DynError> {
    super::require_empty(output, "ground-classes")?;
    let (table_name, rows) = match std::env::var_os("MERCS_GROUND_CLASSES_TABLE") {
        Some(path) => {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", Path::new(&path).display()))?;
            (Path::new(&path).display().to_string(), parse(&text)?)
        }
        None => (
            "crates/mercs-terrain/data/ground-classes.csv".to_owned(),
            table()?,
        ),
    };
    let family_rows = families::table()?;
    let planets = planets(archive)?;
    let maps = maps(archive)?;
    let (census, archive_sha256) = super::walk_archive(archive, "ground-classes")?;
    let bytes = fs::read(archive).map_err(|error| format!("{}: {error}", archive.display()))?;
    let walk = walk_archive(&bytes, &census.images, &planets, &maps)?;
    let result = check(&walk.found, &census.images, &rows, &family_rows);
    let join = join_census(&walk, &census.images);

    fs::create_dir_all(output.join("sheets"))?;
    fs::write(output.join(".gitignore"), "*\n")?;
    write_observed(output, &walk, &census.images, &family_rows)?;
    write_random_areas(output, &walk, &census.images, &family_rows)?;
    let sheets = write_sheets(output, &census, &walk, &rows)?;
    let summary = summary(
        &walk,
        &census.images,
        &rows,
        &result,
        &join,
        &archive_sha256,
        &table_name,
        &sheets,
    );
    fs::write(
        output.join("ground-classes.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    let figures = figures(&walk);
    if !result.is_clean() || !join.is_clean() || !figures.is_empty() {
        return Err(format!(
            "the ground classes do not reconcile: {} found with no row, {} rows not found, {} rows differ, {} keys split, {} images differ from the census, figures {figures:?} (see {})",
            result.missing.len(),
            result.extra.len(),
            result.mismatched.len(),
            result.split_keys.len(),
            join.floor_differs.len() + join.sheet_differs.len(),
            output.join("ground-classes.json").display()
        )
        .into());
    }
    Ok(summary)
}

/// The walk's figures that differ from the documented ones.
#[must_use]
pub fn figures(walk: &Walk) -> Vec<String> {
    let mut differs = Vec::new();
    let count = |floor: Floor| walk.scenes.iter().filter(|(_, _, f)| *f == floor).count();
    let planet_floors = walk
        .planets
        .iter()
        .filter(|planet| planet.floor == Floor::Drawn)
        .count();
    for (what, got, want) in [
        ("mission scenes", walk.scenes.len(), MISSION_SCENES),
        ("floors drawn", count(Floor::Drawn), FLOORS_DRAWN),
        (
            "floors suppressed",
            count(Floor::Suppressed),
            FLOORS_SUPPRESSED,
        ),
        ("random areas", walk.areas.len(), RANDOM_AREAS),
        ("MercNet maps", walk.maps.len(), MERCNET_MAPS),
        ("planets", walk.planets.len(), PLANETS),
        ("planet floors drawn", planet_floors, PLANETS),
        (
            "sheet images (W1)",
            w1_sheet_image_ids(walk).len(),
            W1_TERRAIN_IMAGES,
        ),
    ] {
        if got != want {
            differs.push(format!("{what} {got} against {want}"));
        }
    }
    // The areas' sheets are the same faces whatever the planet: each planet
    // binds an image to some and leaves the rest empty.
    let totals: BTreeSet<u64> = walk
        .planets
        .iter()
        .map(|planet| planet.sheet_faces_bound + planet.sheet_faces_unbound)
        .collect();
    if totals.len() > 1 {
        differs.push(format!(
            "the areas' sheet faces differ by planet: {totals:?}"
        ));
    }
    differs
}

/// Every image some sheet shows, in a mission scene or a random area on
/// any planet.
#[must_use]
pub fn sheet_image_ids(walk: &Walk) -> BTreeSet<u16> {
    walk.mission_sheet_faces
        .keys()
        .chain(walk.random_sheet_faces.keys())
        .copied()
        .collect()
}

/// The sheet images W1's census counts: the mission scenes' and the random
/// areas' bound through [`W1_PLANET`].
#[must_use]
pub fn w1_sheet_image_ids(walk: &Walk) -> BTreeSet<u16> {
    walk.mission_sheet_faces
        .keys()
        .chain(walk.w1_random_images.iter())
        .copied()
        .collect()
}

fn write_observed(
    output: &Path,
    walk: &Walk,
    images: &BTreeMap<u16, ImageRecord>,
    family_rows: &[FamilyRow],
) -> std::io::Result<()> {
    let family_of: BTreeMap<TextureKey, &FamilyRow> =
        family_rows.iter().map(|row| (row.key, row)).collect();
    let mut text = csv_row(&["scene", "role", "key", "ids", "name", "faces", "family"]);
    for ((scene, role, key), found) in &walk.found {
        text.push_str(&csv_row(&[
            scene.clone(),
            role.slug().to_owned(),
            key.hex(),
            found
                .ids
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join("|"),
            names_of(found, images),
            found.faces.to_string(),
            family_of
                .get(key)
                .map(|row| family_text(row))
                .unwrap_or_default(),
        ]));
    }
    fs::write(output.join("observed.csv"), text)
}

/// Each planet's images per random area, for the sheets' own remake (W3).
fn write_random_areas(
    output: &Path,
    walk: &Walk,
    images: &BTreeMap<u16, ImageRecord>,
    family_rows: &[FamilyRow],
) -> std::io::Result<()> {
    let family_of: BTreeMap<TextureKey, &FamilyRow> =
        family_rows.iter().map(|row| (row.key, row)).collect();
    let mut text = csv_row(&["planet", "area", "key", "ids", "name", "faces", "family"]);
    for ((planet, area, key), found) in &walk.by_area {
        text.push_str(&csv_row(&[
            planet.clone(),
            area.clone(),
            key.hex(),
            found
                .ids
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join("|"),
            names_of(found, images),
            found.faces.to_string(),
            family_of
                .get(key)
                .map(|row| family_text(row))
                .unwrap_or_default(),
        ]));
    }
    fs::write(output.join("random-areas.csv"), text)
}

/// One key on a sheet: its first image's pixels.
fn key_tile<'a>(
    census: &'a walk::Census,
    walk: &Walk,
    key: TextureKey,
    lines: Vec<String>,
) -> Option<sheet::Tile<'a>> {
    let id = walk
        .found
        .iter()
        .filter(|((_, _, k), _)| *k == key)
        .find_map(|(_, found)| found.ids.first().copied())?;
    let record = census.images.get(&id)?;
    let rgba = census.pixels.get(&id).map_or(&[][..], Vec::as_slice);
    let alpha_drawn = record.mode_word.is_some_and(|mode| mode != 0);
    // The measured broad colour beside the label, which also wraps it.
    Some(sheet::Tile {
        lines,
        width: record.width,
        height: record.height,
        rgba,
        alpha_drawn,
        colour_panel: false,
        swatch: Some(super::families::broad_colour(rgba, alpha_drawn)),
    })
}

fn draw_pages(
    output: &Path,
    stem: &str,
    title: &str,
    tiles: &[sheet::Tile],
) -> std::io::Result<Vec<String>> {
    let pages = tiles.len().div_ceil(sheet::PAGE_SIZE);
    let mut files = Vec::new();
    for (page, chunk) in tiles.chunks(sheet::PAGE_SIZE).enumerate() {
        let file = format!("sheets/{stem}_{:02}.png", page + 1);
        let drawn = sheet::render(&format!("G1 {title} - page {} of {pages}", page + 1), chunk);
        fs::write(
            output.join(&file),
            mercs_render::png::encode_rgba(drawn.width, drawn.height, &drawn.pixels),
        )?;
        files.push(file);
    }
    Ok(files)
}

/// The scenes a key's rows name under one role, shortened for a label.
fn scene_list(rows: &[&ClassRow], role: Role) -> (usize, String) {
    let scenes: BTreeSet<&str> = rows
        .iter()
        .filter(|row| row.role == role)
        .map(|row| row.scene.as_str())
        .collect();
    let mut shown: Vec<&str> = scenes.iter().take(4).copied().collect();
    if scenes.len() > 4 {
        shown.push("...");
    }
    (scenes.len(), shown.join(" "))
}

fn write_sheets(
    output: &Path,
    census: &walk::Census,
    walk: &Walk,
    rows: &[ClassRow],
) -> std::io::Result<BTreeMap<String, Vec<String>>> {
    let mut sheets = BTreeMap::new();
    let mut by_key: BTreeMap<TextureKey, Vec<&ClassRow>> = BTreeMap::new();
    for row in rows {
        by_key.entry(row.key).or_default().push(row);
    }
    for class in GroundClass::ALL {
        let mut members: Vec<(&TextureKey, &Vec<&ClassRow>)> = by_key
            .iter()
            .filter(|(_, rows)| rows[0].class == class)
            .collect();
        members.sort_by_key(|(_, rows)| (rows[0].family.clone(), rows[0].name.clone()));
        let tiles: Vec<sheet::Tile> = members
            .iter()
            .filter_map(|(key, rows)| {
                let first = rows[0];
                let (floors, floor_names) = scene_list(rows, Role::Floor);
                let (sheets, _) = scene_list(rows, Role::Sheet);
                let mut lines = vec![
                    first.name.replace('|', " "),
                    key.short(),
                    format!("{} {}", first.family, first.basis.slug()),
                    format!("floor {floors} sheet {sheets}"),
                ];
                if floors > 0 {
                    lines.push(floor_names);
                }
                if first.basis == Basis::Looked {
                    lines.push(first.note.clone());
                }
                key_tile(census, walk, **key, lines)
            })
            .collect();
        let files = draw_pages(
            output,
            class.name(),
            &format!("class {} ({} images)", class.name(), tiles.len()),
            &tiles,
        )?;
        sheets.insert(class.name().to_owned(), files);
    }

    // Every scene's floor, in scene order.
    let floor_rows: BTreeMap<&str, &ClassRow> = rows
        .iter()
        .filter(|row| row.role == Role::Floor)
        .map(|row| (row.scene.as_str(), row))
        .collect();
    let floors: Vec<sheet::Tile> = walk
        .found
        .iter()
        .filter(|((_, role, _), _)| *role == Role::Floor)
        .filter_map(|((scene, _, key), found)| {
            let class = floor_rows
                .get(scene.as_str())
                .filter(|row| row.key == *key)
                .map_or("UNCLASSIFIED", |row| row.class.name());
            key_tile(
                census,
                walk,
                *key,
                vec![
                    scene.clone(),
                    names_of(found, &census.images),
                    class.to_owned(),
                ],
            )
        })
        .collect();
    let files = draw_pages(
        output,
        "floors",
        &format!("every scene's floor ({} scenes)", floors.len()),
        &floors,
    )?;
    sheets.insert("floors".to_owned(), files);

    let classified: BTreeSet<(&str, Role, TextureKey)> = rows
        .iter()
        .map(|row| (row.scene.as_str(), row.role, row.key))
        .collect();
    let mut missing_keys: BTreeMap<TextureKey, Vec<String>> = BTreeMap::new();
    for (scene, role, key) in walk.found.keys() {
        if !classified.contains(&(scene.as_str(), *role, *key)) {
            missing_keys
                .entry(*key)
                .or_default()
                .push(format!("{} {}", role.slug(), scene));
        }
    }
    if !missing_keys.is_empty() {
        let tiles: Vec<sheet::Tile> = missing_keys
            .iter()
            .filter_map(|(key, places)| {
                let mut lines = vec![key.short(), format!("{} places", places.len())];
                lines.extend(places.iter().take(3).cloned());
                key_tile(census, walk, *key, lines)
            })
            .collect();
        let files = draw_pages(
            output,
            "unclassified",
            &format!("unclassified ({} keys)", tiles.len()),
            &tiles,
        )?;
        sheets.insert("unclassified".to_owned(), files);
    }
    Ok(sheets)
}

#[allow(clippy::too_many_arguments)]
fn summary(
    walk: &Walk,
    images: &BTreeMap<u16, ImageRecord>,
    rows: &[ClassRow],
    result: &Check,
    join: &CensusJoin,
    archive_sha256: &str,
    table_name: &str,
    sheets: &BTreeMap<String, Vec<String>>,
) -> Value {
    let mut per_class = serde_json::Map::new();
    for class in GroundClass::ALL {
        let members: Vec<&ClassRow> = rows.iter().filter(|row| row.class == class).collect();
        let keys: BTreeSet<TextureKey> = members.iter().map(|row| row.key).collect();
        let role_rows = |role: Role| members.iter().filter(|row| row.role == role).count();
        let role_keys = |role: Role| {
            members
                .iter()
                .filter(|row| row.role == role)
                .map(|row| row.key)
                .collect::<BTreeSet<_>>()
                .len()
        };
        let faces: u64 = members
            .iter()
            .filter(|row| row.role == Role::Sheet)
            .filter_map(|row| walk.found.get(&(row.scene.clone(), row.role, row.key)))
            .map(|found| found.faces)
            .sum();
        per_class.insert(
            class.name().to_owned(),
            json!({
                "keys": keys.len(),
                "floor_scenes": role_rows(Role::Floor),
                "floor_keys": role_keys(Role::Floor),
                "sheet_rows": role_rows(Role::Sheet),
                "sheet_keys": role_keys(Role::Sheet),
                "sheet_faces": faces,
                "looked": members.iter().filter(|row| row.basis == Basis::Looked).count(),
            }),
        );
    }
    let floor_of: BTreeMap<&str, &ClassRow> = rows
        .iter()
        .filter(|row| row.role == Role::Floor)
        .map(|row| (row.scene.as_str(), row))
        .collect();
    let scenes: Vec<Value> = walk
        .scenes
        .iter()
        .map(|(scene, map, floor)| {
            let row = floor_of.get(scene.as_str());
            json!({
                "scene": scene,
                "map": map,
                "floor": floor.slug(),
                "floor_image": row.map(|row| row.name.clone()),
                "floor_class": row.map(|row| row.class.name()),
            })
        })
        .collect();
    let planets: Vec<Value> = walk
        .planets
        .iter()
        .map(|planet| {
            let label = random_label(&planet.planet);
            let row = floor_of.get(label.as_str());
            let sheet_rows: Vec<&ClassRow> = rows
                .iter()
                .filter(|row| row.scene == label && row.role == Role::Sheet)
                .collect();
            let mut sheet_classes: BTreeMap<&str, usize> = BTreeMap::new();
            for row in &sheet_rows {
                *sheet_classes.entry(row.class.name()).or_default() += 1;
            }
            json!({
                "planet": planet.planet,
                "floor": planet.floor.slug(),
                "floor_image": row.map(|row| row.name.clone()),
                "floor_class": row.map(|row| row.class.name()),
                "sheet_keys": walk.found.keys()
                    .filter(|(scene, role, _)| *scene == label && *role == Role::Sheet)
                    .count(),
                "sheet_rows_by_class": sheet_classes,
                "sheet_faces_bound": planet.sheet_faces_bound,
                "sheet_faces_unbound": planet.sheet_faces_unbound,
            })
        })
        .collect();
    let maps: Vec<Value> = walk
        .maps
        .iter()
        .map(|map| {
            let row = floor_of.get(map.scene.as_str());
            json!({
                "map": map.id,
                "scene": map.scene,
                "planet": map.planet,
                "floor": map.floor.slug(),
                "floor_image": row.map(|row| row.name.clone()),
                "floor_class": row.map(|row| row.class.name()),
                "sheet_keys": walk.found.keys()
                    .filter(|(scene, role, _)| *scene == map.scene && *role == Role::Sheet)
                    .count(),
                "sheet_faces": map.sheet_faces,
            })
        })
        .collect();
    let map_scenes: BTreeSet<&str> = walk.maps.iter().map(|map| map.scene.as_str()).collect();
    // Where a row's scene belongs: a mission scene, a MercNet map or a
    // random contract's planet.
    #[derive(PartialEq)]
    enum Group {
        Mission,
        Map,
        Random,
    }
    let group_of = |scene: &str| {
        if scene.starts_with("random:") {
            Group::Random
        } else if map_scenes.contains(scene) {
            Group::Map
        } else {
            Group::Mission
        }
    };
    let found_keys = |role: Role, group: Option<Group>| {
        walk.found
            .keys()
            .filter(|(scene, r, _)| {
                *r == role && group.as_ref().is_none_or(|group| group_of(scene) == *group)
            })
            .map(|(_, _, key)| *key)
            .collect::<BTreeSet<_>>()
            .len()
    };
    let missing: Vec<String> = result
        .missing
        .iter()
        .map(|(scene, role, key)| format!("{scene} {} {}", role.slug(), key.hex()))
        .collect();
    json!({
        "schema": "mercs-ground-classes/v1",
        "archive_sha256": archive_sha256,
        "table": table_name,
        "w1_planet": W1_PLANET,
        "contract_template": walk.templates.first(),
        "templates_checked": walk.templates,
        "totals": {
            "rows": rows.len(),
            "found": walk.found.len(),
            "floor_rows": rows.iter().filter(|row| row.role == Role::Floor).count(),
            "sheet_rows": rows.iter().filter(|row| row.role == Role::Sheet).count(),
            "distinct_keys": rows.iter().map(|row| row.key).collect::<BTreeSet<_>>().len(),
            "floor_keys": found_keys(Role::Floor, None),
            "floor_keys_mission": found_keys(Role::Floor, Some(Group::Mission)),
            "floor_keys_maps": found_keys(Role::Floor, Some(Group::Map)),
            "floor_keys_random": found_keys(Role::Floor, Some(Group::Random)),
            "sheet_keys": found_keys(Role::Sheet, None),
            "sheet_keys_mission": found_keys(Role::Sheet, Some(Group::Mission)),
            "sheet_keys_maps": found_keys(Role::Sheet, Some(Group::Map)),
            "sheet_keys_random": found_keys(Role::Sheet, Some(Group::Random)),
            "floor_images": walk.mission_floor_scenes.len(),
            "sheet_images_mission": walk.mission_sheet_faces.len(),
            "sheet_images_random": walk.random_sheet_faces.len(),
            "sheet_images": sheet_image_ids(walk).len(),
            "sheet_images_w1": w1_sheet_image_ids(walk).len(),
            "planet_floor_images": walk.found.iter()
                .filter(|((scene, role, _), _)| *role == Role::Floor && scene.starts_with("random:"))
                .flat_map(|(_, found)| found.ids.iter().copied())
                .collect::<BTreeSet<_>>()
                .len(),
            "sheet_faces_mission": walk.mission_sheet_faces.values().sum::<u64>(),
            "sheet_faces_random": walk.random_sheet_faces.values().sum::<u64>(),
            "scenes_with_sheets": walk.found.keys()
                .filter(|(_, role, _)| *role == Role::Sheet)
                .map(|(scene, _, _)| scene.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
        },
        "per_class": per_class,
        "reconciliation": {
            "documented_figures_differ": figures(walk),
            "census_floor_differs": join.floor_differs,
            "census_sheet_differs": join.sheet_differs,
            "census_floor_images": images.values()
                .filter(|record| record.usage.by_use.contains_key(&Use::Ground)).count(),
            "census_sheet_images": images.values()
                .filter(|record| record.usage.by_use.contains_key(&Use::Terrain)).count(),
            "missing": missing,
            "extra_lines": result.extra,
            "mismatched": result.mismatched,
            "split_keys": result.split_keys.iter().map(TextureKey::hex).collect::<Vec<_>>(),
            "all_match": result.is_clean() && join.is_clean() && figures(walk).is_empty(),
        },
        "scenes": scenes,
        "maps": maps,
        "planets": planets,
        "random_areas": walk.areas,
        "sheets": sheets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
    const KEY_B: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";

    fn table_text(rows: &[&str]) -> String {
        let mut text = COLUMNS.join(",");
        for row in rows {
            text.push('\n');
            text.push_str(row);
        }
        text.push('\n');
        text
    }

    fn family(key: &str, family: Family, kind: &str) -> FamilyRow {
        FamilyRow {
            key: TextureKey::from_hex(key).unwrap(),
            ids: vec![1],
            names: vec!["X".to_owned()],
            width: 128,
            height: 128,
            alpha: "opaque".to_owned(),
            family,
            kind: kind.to_owned(),
            material: String::new(),
            broad_colour: [0, 0, 0],
            layout_meaningful: false,
            confidence: families::Confidence::High,
            reached: true,
            note: String::new(),
        }
    }

    fn image(id: u16, name: &str, key: &str) -> ImageRecord {
        ImageRecord {
            id,
            names: vec![name.to_owned()],
            class: 'B',
            width: 128,
            height: 128,
            passes_dimension_gate: true,
            mode_word: Some(0),
            alpha: super::super::model::AlphaMode::Opaque,
            clear_fraction: 0.0,
            reserved_index_texels: 0,
            key: TextureKey::from_hex(key),
            scan_error: None,
            frame_sets: 1,
            bound_scenes: 1,
            usage: super::super::model::Usage::default(),
        }
    }

    #[test]
    fn a_table_parses_and_refuses_what_it_cannot_read() {
        let rows = parse(&table_text(&[&format!(
            "sig2scn1,floor,{KEY_A},SIG1GROU,grass,ground/dirt,looked,soil"
        )]))
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].class, GroundClass::Grass);
        assert_eq!(rows[0].role, Role::Floor);
        assert_eq!(rows[0].line, 2);

        for bad in [
            format!("sig2scn1,floor,{KEY_A},N,mud,ground/dirt,looked,x"),
            format!("sig2scn1,wall,{KEY_A},N,rock,ground/rock,family,"),
            format!("sig2scn1,floor,{KEY_A},N,rock,ground/rock,guessed,"),
            "sig2scn1,floor,beef,N,rock,ground/rock,family,".to_owned(),
            format!("sig2scn1,floor,{KEY_A},N,rock,ground/rock,family"),
            format!("sig2scn1,floor,{KEY_A},\"N\",rock,ground/rock,family,"),
            format!("sig2scn1,floor,{KEY_A},N,Rock,ground/rock,family,"),
        ] {
            assert!(parse(&table_text(&[&bad])).is_err(), "{bad}");
        }
        let repeated = format!("sig2scn1,floor,{KEY_A},N,rock,ground/rock,family,");
        assert!(parse(&table_text(&[&repeated, &repeated])).is_err());
        assert!(parse("scene,role\n").is_err());
    }

    #[test]
    fn the_committed_table_parses() {
        let rows = table().unwrap();
        assert!(!rows.is_empty());
    }

    #[test]
    fn the_planets_need_the_shell_beside_the_archive() {
        let missing = std::env::temp_dir()
            .join("mercs-g1b-no-shell")
            .join("MW2.PRJ");
        let error = planets(&missing).unwrap_err();
        assert!(error.contains("MW2SHELL.DLL"), "{error}");
    }

    #[test]
    fn the_campaign_templates_are_ten_families_of_one_or_two_groups() {
        let templates = campaign_templates();
        assert_eq!(templates.len(), 20);
        assert_eq!(templates[0], "mis0scn1");
        assert_eq!(templates[19], "mis9scn2");
        assert!(templates.iter().all(|t| !t.ends_with("scn3")));
    }

    #[test]
    fn a_planet_label_names_the_planet_resource() {
        assert_eq!(random_label("sig1plt1"), "random:sig1plt1");
        let rows = table().unwrap();
        // Every random row is a planet's, never an area's.
        assert!(
            rows.iter()
                .filter(|row| row.scene.starts_with("random:"))
                .all(|row| row.scene.ends_with("plt1"))
        );
    }

    #[test]
    fn families_settle_every_ground_kind() {
        assert_eq!(
            family_class(Family::Ground, "grass"),
            Some(GroundClass::Grass)
        );
        assert_eq!(
            family_class(Family::Ground, "snow-ice"),
            Some(GroundClass::Snow)
        );
        assert_eq!(
            family_class(Family::Ground, "dirt"),
            Some(GroundClass::Dirt)
        );
        assert_eq!(family_class(Family::Paved, "road"), Some(GroundClass::Flat));
        assert_eq!(
            family_class(Family::MetalPanel, ""),
            Some(GroundClass::Flat)
        );
        assert_eq!(family_class(Family::Sky, ""), None);
        for kind in Family::Ground.kinds() {
            assert!(family_class(Family::Ground, kind).is_some(), "{kind}");
        }
    }

    #[test]
    fn the_check_finds_missing_extra_mismatched_and_split_rows() {
        let a = TextureKey::from_hex(KEY_A).unwrap();
        let b = TextureKey::from_hex(KEY_B).unwrap();
        let images: BTreeMap<u16, ImageRecord> = [
            (1, image(1, "GRASSY", KEY_A)),
            (2, image(2, "DUSTY", KEY_B)),
        ]
        .into();
        let families = vec![
            family(KEY_A, Family::Ground, "grass"),
            family(KEY_B, Family::Ground, "dirt"),
        ];
        let mut found = BTreeMap::new();
        for (scene, role, key, id) in [
            ("one", Role::Floor, a, 1),
            ("one", Role::Sheet, b, 2),
            ("two", Role::Sheet, b, 2),
        ] {
            found.insert(
                (scene.to_owned(), role, key),
                Found {
                    ids: [id].into(),
                    faces: 3,
                },
            );
        }

        let clean = parse(&table_text(&[
            &format!("one,floor,{KEY_A},GRASSY,grass,ground/grass,family,"),
            &format!("one,sheet,{KEY_B},DUSTY,grass,ground/dirt,looked,soft soil"),
            &format!("two,sheet,{KEY_B},DUSTY,grass,ground/dirt,looked,soft soil"),
        ]))
        .unwrap();
        assert!(check(&found, &images, &clean, &families).is_clean());

        let faulty = parse(&table_text(&[
            // The family settles grass, not rock.
            &format!("one,floor,{KEY_A},GRASSY,rock,ground/grass,family,"),
            // Looked with no note, a wrong name, and a class the other row splits.
            &format!("one,sheet,{KEY_B},DUST,rock,ground/dirt,looked,"),
            // Nothing found here.
            &format!("three,sheet,{KEY_B},DUSTY,grass,ground/dirt,looked,soft soil"),
        ]))
        .unwrap();
        let result = check(&found, &images, &faulty, &families);
        assert_eq!(result.missing, vec![("two".to_owned(), Role::Sheet, b)]);
        assert_eq!(result.extra, vec![4]);
        assert_eq!(result.mismatched.len(), 2);
        assert!(result.mismatched[0].1.contains("settles grass"));
        assert!(result.mismatched[1].1.contains("name DUST"));
        assert!(result.mismatched[1].1.contains("no note"));
        assert_eq!(result.split_keys, vec![b]);
    }

    #[test]
    fn the_census_join_reports_both_directions() {
        let mut images: BTreeMap<u16, ImageRecord> =
            [(1, image(1, "A", KEY_A)), (2, image(2, "B", KEY_B))].into();
        images
            .get_mut(&1)
            .unwrap()
            .usage
            .by_use
            .insert(Use::Ground, 2);
        images
            .get_mut(&2)
            .unwrap()
            .usage
            .by_use
            .insert(Use::Terrain, 5);
        let mut walk = Walk::default();
        walk.mission_floor_scenes.insert(1, 2);
        walk.mission_sheet_faces.insert(2, 5);
        assert!(join_census(&walk, &images).is_clean());

        walk.mission_sheet_faces.insert(2, 4);
        walk.mission_floor_scenes.remove(&1);
        let join = join_census(&walk, &images);
        assert_eq!(join.floor_differs, vec![(1, 0, 2)]);
        assert_eq!(join.sheet_differs, vec![(2, 4, 5)]);
    }

    /// The committed table covers every floor and sheet image the archive
    /// draws, on every mission scene and every random contract planet,
    /// exactly, and the walk reconciles with T1's census.
    #[test]
    #[ignore = "needs an original MW2.PRJ and MW2SHELL.DLL beside it; set MERCS_PRJ"]
    fn the_committed_table_covers_every_floor_and_sheet() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let rows = table().expect("the committed table parses");
        let family_rows = families::table().expect("T2's table parses");
        let planets = planets(Path::new(&path)).unwrap();
        assert_eq!(planets.len(), PLANETS);
        let (census, _) = super::super::walk_archive(Path::new(&path), "test")
            .unwrap_or_else(|error| panic!("MERCS_PRJ {path:?}: {error}"));
        let bytes = fs::read(&path).unwrap();
        let maps = maps(Path::new(&path)).unwrap();
        assert_eq!(
            maps.len(),
            MERCNET_MAPS,
            "the Missions directory beside MERCS_PRJ"
        );
        let walk = walk_archive(&bytes, &census.images, &planets, &maps).unwrap();
        assert_eq!(figures(&walk), Vec::<String>::new());
        let join = join_census(&walk, &census.images);
        assert!(join.is_clean(), "{join:?}");
        let result = check(&walk.found, &census.images, &rows, &family_rows);
        assert!(result.is_clean(), "{result:?}");
        assert_eq!(rows.len(), walk.found.len());
    }
}
