//! The scene language: what a Mech bay is written in, and nothing about how it
//! is drawn.
//!
//! **This module knows no archive and no renderer.** It turns text into
//! [`Scene`], a tree of boxes, named images, point lights and camera numbers,
//! and that is all it does. [`super::build`] is what resolves an image name
//! against `MW2.PRJ` and what turns a box into faces; keeping the two apart is
//! what lets the language be tested without an archive and read without one.
//!
//! # Why a language at all
//!
//! ADR 0022 asked how authored geometry enters the build and named three
//! answers: a declarative scene the client reads, an importer for a standard
//! format, or geometry generated in code. This is the first, and the reason is
//! in the brief: **a Mech bay is boxes**, and the subdivision that a point
//! light needs in order to pool across a surface should be a field that
//! somebody can change rather than a rebuild. A scene file is also the only one
//! of the three that puts the bay's proportions where they can be diffed.
//!
//! # The language, whole
//!
//! Lines. A `#` runs to the end of the line and blank lines separate nothing —
//! a block ends when the next block begins. Numbers are decimal and may be
//! negative. Lengths are **the archive's own world units**, the ones a chassis
//! is modelled in, so a Timber Wolf is about 885 units across and a bay that
//! holds one is a few thousand.
//!
//! ```text
//! # Scene-wide. Any of these may appear once, anywhere.
//! ambient  <fraction>                 # the floor under every face's light
//! sun      <x> <y> <z>                # the directional term's direction
//! sunlight <fraction>                 # how much of that term reaches a face
//! camera  about <x> <z> eye <h> look <h> back <d> lens <degrees>
//!
//! # A named image, resolved against the archive by its CEL symbol, and how
//! # many world units one tile of it covers.
//! image <name> <CEL symbol> tile <units>
//!
//! # A point light. Its reach is a box of half-size <radius>: see the note on
//! # `mercs_render::raster::PointLight`, which is where the shape comes from.
//! light <name> at <x> <y> <z> radius <r> colour <r> <g> <b>
//!
//! # Where a career's Mechs stand, in the order the career lists them.
//! stand at <x> <y> <z>
//!
//! # A solid. `at` is the centre of its footprint and the height of its base,
//! # so a pillar standing on the floor is `at <x> 0 <z>`.
//! box <name>
//!   at      <x> <y> <z>
//!   size    <width> <height> <depth>
//!   split   <along x> <along y> <along z>     # default 1 1 1
//!   surface <image name>
//!   faces   [inward] [except <side> ...] [only <side> ...]
//!   smooth
//!
//! # A block of the above, instantiated once per value with its parameter
//! # substituted in. Inside a `define`:
//! #   $<param>            the value
//! #   $<param>+<number>   the value plus a constant; `-` likewise
//! #   $#                  which instance this is, counting from zero, and it
//! #                       substitutes anywhere in a word, so `stall.$#.pad`
//! #                       is how one instance is named apart from the next
//! define <name>
//!   ...
//! repeat <name> <param> = <value>, <value>, ...
//! ```
//!
//! The six sides are `top`, `bottom`, `left`, `right`, `front` and `back`,
//! which are `+y`, `−y`, `−x`, `+x`, `+z` and `−z`. The hall runs along X and
//! opens towards `+z`, which is where the camera stands.
//!
//! # `faces inward` is what makes a room
//!
//! A box is wound so its six sides face **out**, which is what a pillar or a
//! crate wants. `inward` reverses every winding, and a single inward box is a
//! room: the back-face test then hides the three sides between the camera and
//! the subject and keeps the three behind it, which is exactly the enclosed
//! hall the brief asks for and costs six faces to say.
//!
//! # `split` is the lighting control, not a detail control
//!
//! A [`PointLight`](mercs_render::raster::PointLight) is evaluated at a face's
//! centre on the flat path, so the brief records that a floor meant to catch a
//! pool of light has to be a grid. The bay draws through
//! [`SmoothFace`](mercs_render::raster::SmoothFace) instead, which samples the
//! light at every **corner**, so a pool falls off across a single quad and
//! `split` is no longer the only way to get one. It still matters for two
//! things: a light's reach is a box with a hard boundary, and a surface split
//! finely enough puts that boundary between two small faces rather than across
//! one large one; and a corner is still a sample, so a pool narrower than the
//! gap between two corners is a pool the geometry cannot see.

use std::collections::HashMap;
use std::fmt;

/// A parsed bay: every solid concrete, every repeat already expanded.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    /// The light every face gets before any term is added, `0..=1`.
    pub ambient: f32,
    /// The directional term's direction, normalised by the renderer.
    pub sun: [f32; 3],
    /// How much of the directional term reaches a face, `0..=1`. See
    /// [`Lighting::directional`](mercs_render::raster::Lighting::directional):
    /// a hall is indoors and its practicals cannot read against a sun at full.
    pub sunlight: f32,
    pub camera: Camera,
    pub images: Vec<ImageDecl>,
    pub lights: Vec<LightDecl>,
    /// Where a career's Mechs stand, in the career's own order.
    pub stands: Vec<[f32; 3]>,
    pub solids: Vec<Solid>,
}

/// Where the view stands, in the hall's own units.
///
/// The eye swings around the hall's centre as the shell drifts it; these are
/// the numbers that swing rather than a matrix, so the scene can say how a bay
/// should be looked at without knowing what a matrix is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The point on the floor the view swings **about**, as `(x, z)`.
    ///
    /// Not the hall's centre: a hall is longer than it is deep and its centre
    /// is a long way in front of the stalls, so a view swung about it either
    /// stands outside the front wall or looks at an empty stretch of floor.
    /// This is the line of stalls, which is what the view is of.
    pub about: [f32; 2],
    /// The eye's height above the floor.
    pub eye: f32,
    /// The height it looks at, above the floor. A Mech's own shoulder rather
    /// than the floor, so the view is a person's and not a survey.
    pub look: f32,
    /// How far back the eye stands from what it looks at.
    pub back: f32,
    /// The vertical field of view, in degrees.
    pub lens: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            about: [0.0, 0.0],
            eye: 1_050.0,
            look: 780.0,
            back: 7_820.0,
            lens: 46.0,
        }
    }
}

/// A named archive image and how densely it tiles.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDecl {
    pub name: String,
    /// The `CEL` symbol, which is the archive's own name for the image. **No
    /// archive bytes live in this repository**: a scene names one and the
    /// client resolves it from the player's own `MW2.PRJ`.
    pub symbol: String,
    /// World units one tile of the image covers. Smaller tiles more often.
    pub tile: f32,
}

/// A point light, in the terms
/// [`PointLight`](mercs_render::raster::PointLight) takes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightDecl {
    pub at: [f32; 3],
    /// Half the side of the **box** the light reaches. Not a radius in the
    /// ordinary sense and not a falloff distance: the recovered law has no
    /// distance falloff at all, and inside the box the light is Lambert only.
    pub radius: f32,
    pub colour: [f32; 3],
}

/// One of a box's six sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// `+y`.
    Top,
    /// `−y`.
    Bottom,
    /// `−x`.
    Left,
    /// `+x`.
    Right,
    /// `+z`, towards the camera.
    Front,
    /// `−z`.
    Back,
}

impl Side {
    pub const ALL: [Side; 6] = [
        Side::Top,
        Side::Bottom,
        Side::Left,
        Side::Right,
        Side::Front,
        Side::Back,
    ];

    fn named(word: &str) -> Option<Self> {
        Some(match word {
            "top" => Side::Top,
            "bottom" => Side::Bottom,
            "left" => Side::Left,
            "right" => Side::Right,
            "front" => Side::Front,
            "back" => Side::Back,
            _ => return None,
        })
    }
}

/// Which of a box's sides are drawn and which way they face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSet {
    /// A bit per [`Side::ALL`] position.
    pub sides: u8,
    /// Every winding reversed, so the box is a room rather than a solid.
    pub inward: bool,
}

impl Default for FaceSet {
    fn default() -> Self {
        Self {
            sides: 0b0011_1111,
            inward: false,
        }
    }
}

impl FaceSet {
    #[must_use]
    pub fn draws(self, side: Side) -> bool {
        let bit = Side::ALL.iter().position(|s| *s == side).unwrap_or(0);
        self.sides & (1 << bit) != 0
    }

    fn set(&mut self, side: Side, drawn: bool) {
        let bit = Side::ALL.iter().position(|s| *s == side).unwrap_or(0);
        if drawn {
            self.sides |= 1 << bit;
        } else {
            self.sides &= !(1 << bit);
        }
    }
}

/// One box.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub name: String,
    /// The centre of its footprint, and the height of its **base**. A pillar
    /// standing on a floor at zero is `at <x> 0 <z>`, which is how a bay is
    /// thought about; a centre in Y would make every such line arithmetic.
    pub at: [f32; 3],
    /// Width along X, height along Y, depth along Z.
    pub size: [f32; 3],
    /// How many faces each side is cut into along each axis. See the module's
    /// note: this is a lighting control.
    pub split: [u32; 3],
    /// The name of an [`ImageDecl`] in the same scene.
    pub surface: String,
    pub faces: FaceSet,
    /// Average the corner normals over the whole solid rather than giving
    /// every corner its own side's normal.
    ///
    /// **Off is the faceted case and off is the default**, because a Mech bay
    /// is boxes and a box whose corners are averaged reads as a cushion. It is
    /// here for the few things in a hall that are not boxes: a column drawn as
    /// an eight-sided prism, a fuel drum, a pipe run.
    pub smooth: bool,
}

impl Solid {
    /// The box's extent, as `(minimum, maximum)` per axis.
    #[must_use]
    pub fn extent(&self) -> ([f32; 3], [f32; 3]) {
        let half = [self.size[0] * 0.5, self.size[1], self.size[2] * 0.5];
        (
            [self.at[0] - half[0], self.at[1], self.at[2] - half[2]],
            [
                self.at[0] + half[0],
                self.at[1] + half[1],
                self.at[2] + half[2],
            ],
        )
    }
}

/// Why a scene would not parse.
///
/// Every arm carries the line it happened on, because a scene is meant to be
/// edited by hand and a parse error with no line number is a scene nobody will
/// edit twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for SceneError {}

/// Parse a scene.
///
/// # Errors
///
/// Returns the first line that would not read, with what was expected there.
pub fn parse(source: &str) -> Result<Scene, SceneError> {
    Parser::new(source).run()
}

/// One source line, kept with its number so an error can name it after the
/// repeats have moved it.
#[derive(Debug, Clone)]
struct Line {
    number: usize,
    words: Vec<String>,
}

struct Parser {
    lines: Vec<Line>,
    scene: Scene,
    defines: HashMap<String, Vec<Line>>,
}

impl Parser {
    fn new(source: &str) -> Self {
        let lines = source
            .lines()
            .enumerate()
            .map(|(index, text)| {
                // **A `#` starts a comment, except the `#` of a `$#`.**
                // Found by writing `box stall.$#.pad` and getting
                // `box stall.$`: the comment strip ate the instance number
                // and left a `$` with nothing to substitute, which the
                // substitution then refused. The two uses of the character
                // are told apart by the `$` in front of one of them, which
                // is the only place a `#` can follow one.
                let cut = text
                    .char_indices()
                    .find(|(at, character)| *character == '#' && !text[..*at].ends_with('$'))
                    .map(|(at, _)| at);
                let body = match cut {
                    Some(at) => &text[..at],
                    None => text,
                };
                Line {
                    number: index + 1,
                    words: body.split_whitespace().map(str::to_owned).collect(),
                }
            })
            .filter(|line| !line.words.is_empty())
            .collect();
        Self {
            lines,
            scene: Scene {
                ambient: 0.25,
                sun: [-0.4, -0.8, -0.45],
                sunlight: 1.0,
                ..Scene::default()
            },
            defines: HashMap::new(),
        }
    }

    fn run(mut self) -> Result<Scene, SceneError> {
        let lines = std::mem::take(&mut self.lines);
        self.block(&lines)?;
        if self.scene.solids.is_empty() {
            return Err(SceneError {
                line: 0,
                message: "a bay with no solids in it would draw nothing".into(),
            });
        }
        Ok(self.scene)
    }

    /// Walk a run of lines, which is either the whole file or one `define`'s
    /// body with its parameter already substituted.
    fn block(&mut self, lines: &[Line]) -> Result<(), SceneError> {
        let mut at = 0usize;
        while at < lines.len() {
            let line = &lines[at];
            at += 1;
            match line.words[0].as_str() {
                "ambient" => self.scene.ambient = number(line, 1)?,
                "sun" => self.scene.sun = triple(line, 1)?,
                "sunlight" => self.scene.sunlight = number(line, 1)?,
                "camera" => self.camera(line)?,
                "image" => self.image(line)?,
                "light" => self.lights_line(line)?,
                "stand" => {
                    expect(line, 1, "at")?;
                    let at_point = triple(line, 2)?;
                    self.scene.stands.push(at_point);
                }
                "box" => {
                    let (solid, used) = self.solid(lines, at - 1)?;
                    at = used;
                    self.scene.solids.push(solid);
                }
                "define" => {
                    let name = word(line, 1)?.to_owned();
                    let (body, used) = gather(lines, at);
                    at = used;
                    self.defines.insert(name, body);
                }
                "repeat" => {
                    let expanded = self.expand(line)?;
                    self.block(&expanded)?;
                }
                other => {
                    return Err(SceneError {
                        line: line.number,
                        message: format!("no such thing as a `{other}` here"),
                    });
                }
            }
        }
        Ok(())
    }

    fn camera(&mut self, line: &Line) -> Result<(), SceneError> {
        let mut at = 1usize;
        while at < line.words.len() {
            let key = line.words[at].as_str();
            // The only camera word that takes two numbers, so it is read
            // before the one-number form rather than inside it.
            if key == "about" {
                self.scene.camera.about = [number(line, at + 1)?, number(line, at + 2)?];
                at += 3;
                continue;
            }
            let value = number(line, at + 1)?;
            match key {
                "eye" => self.scene.camera.eye = value,
                "look" => self.scene.camera.look = value,
                "back" => self.scene.camera.back = value,
                "lens" => self.scene.camera.lens = value,
                other => {
                    return Err(SceneError {
                        line: line.number,
                        message: format!(
                            "a camera has no `{other}`; it has about, eye, look, back, lens"
                        ),
                    });
                }
            }
            at += 2;
        }
        Ok(())
    }

    fn image(&mut self, line: &Line) -> Result<(), SceneError> {
        let name = word(line, 1)?.to_owned();
        let symbol = word(line, 2)?.to_owned();
        expect(line, 3, "tile")?;
        let tile = number(line, 4)?;
        if tile <= 0.0 {
            return Err(SceneError {
                line: line.number,
                message: "a tile covers a positive number of units".into(),
            });
        }
        self.scene.images.push(ImageDecl { name, symbol, tile });
        Ok(())
    }

    fn lights_line(&mut self, line: &Line) -> Result<(), SceneError> {
        // The name is read and dropped: it is there so a scene can say what a
        // light is for, and nothing downstream needs it.
        let _name = word(line, 1)?;
        expect(line, 2, "at")?;
        let at = triple(line, 3)?;
        expect(line, 6, "radius")?;
        let radius = number(line, 7)?;
        expect(line, 8, "colour")?;
        let colour = triple(line, 9)?;
        self.scene.lights.push(LightDecl { at, radius, colour });
        Ok(())
    }

    /// A `box` and the attribute lines under it, which run until the next line
    /// that starts a block.
    fn solid(&mut self, lines: &[Line], head: usize) -> Result<(Solid, usize), SceneError> {
        let opening = &lines[head];
        let mut solid = Solid {
            name: word(opening, 1)?.to_owned(),
            at: [0.0; 3],
            size: [0.0; 3],
            split: [1; 3],
            surface: String::new(),
            faces: FaceSet::default(),
            smooth: false,
        };
        let mut at = head + 1;
        while at < lines.len() && !starts_block(&lines[at].words[0]) {
            let line = &lines[at];
            at += 1;
            match line.words[0].as_str() {
                "at" => solid.at = triple(line, 1)?,
                "size" => solid.size = triple(line, 1)?,
                "split" => {
                    let counts = triple(line, 1)?;
                    for (slot, value) in solid.split.iter_mut().zip(counts) {
                        if !(1.0..=256.0).contains(&value) {
                            return Err(SceneError {
                                line: line.number,
                                message: "a split is between 1 and 256".into(),
                            });
                        }
                        *slot = value as u32;
                    }
                }
                "surface" => solid.surface = word(line, 1)?.to_owned(),
                "smooth" => solid.smooth = true,
                "faces" => faces(line, &mut solid.faces)?,
                other => {
                    return Err(SceneError {
                        line: line.number,
                        message: format!("a box has no `{other}`"),
                    });
                }
            }
        }
        if solid.surface.is_empty() {
            return Err(SceneError {
                line: opening.number,
                message: format!("`{}` wears no surface", solid.name),
            });
        }
        if solid.size.iter().any(|extent| *extent <= 0.0) {
            return Err(SceneError {
                line: opening.number,
                message: format!("`{}` has no size", solid.name),
            });
        }
        Ok((solid, at))
    }

    /// `repeat <define> <param> = a, b, c` — the define's body once per value,
    /// with `$<param>` and `$<param>±<number>` substituted.
    fn expand(&mut self, line: &Line) -> Result<Vec<Line>, SceneError> {
        let name = word(line, 1)?;
        let parameter = word(line, 2)?.to_owned();
        expect(line, 3, "=")?;
        let Some(body) = self.defines.get(name).cloned() else {
            return Err(SceneError {
                line: line.number,
                message: format!("nothing is defined as `{name}`"),
            });
        };
        let values: Vec<f32> = line.words[4..]
            .iter()
            .flat_map(|word| word.split(','))
            .filter(|word| !word.is_empty())
            .map(|word| {
                word.parse::<f32>().map_err(|_| SceneError {
                    line: line.number,
                    message: format!("`{word}` is not a number"),
                })
            })
            .collect::<Result<_, _>>()?;
        if values.is_empty() {
            return Err(SceneError {
                line: line.number,
                message: "a repeat with no values repeats nothing".into(),
            });
        }
        let mut out = Vec::new();
        for (index, value) in values.iter().enumerate() {
            for source in &body {
                let mut words = Vec::with_capacity(source.words.len());
                for raw in &source.words {
                    words.push(substitute(raw, &parameter, *value, index, source.number)?);
                }
                out.push(Line {
                    number: source.number,
                    words,
                });
            }
        }
        Ok(out)
    }
}

/// The keywords that begin a block, which is how a box knows its attributes
/// have run out.
///
/// **Listed once**, because a keyword added to the language and forgotten here
/// would be swallowed as an attribute of whatever box preceded it — which is
/// not an error, just a line that quietly stopped doing anything.
fn starts_block(word: &str) -> bool {
    matches!(
        word,
        "ambient"
            | "sun"
            | "sunlight"
            | "camera"
            | "image"
            | "light"
            | "stand"
            | "box"
            | "define"
            | "repeat"
    )
}

/// A `define`'s body: every line up to the next `define` or `repeat`.
///
/// A body may hold blocks of its own, so it cannot stop at the next block
/// keyword the way a box's attributes do; it stops at the next thing that is
/// unambiguously not part of it.
fn gather(lines: &[Line], from: usize) -> (Vec<Line>, usize) {
    let mut at = from;
    while at < lines.len() && !matches!(lines[at].words[0].as_str(), "define" | "repeat") {
        at += 1;
    }
    (lines[from..at].to_vec(), at)
}

/// The two substitutions a repeat makes, in the order they are made.
///
/// **`$#` first, and anywhere in the word**, because it is how a scene names
/// its instances apart — `stall.$#.pad` becomes `stall.0.pad` — and a name is
/// not a number, so it cannot be handled by the arithmetic below.
///
/// **`$<param>` second, and only as the whole word**, optionally with a
/// constant added: `$x`, `$x+1700`, `$x-900`. That is deliberately not a
/// general expression language. A bay is placed by offsets from a stall's own
/// centre line and an offset is all any line here has ever wanted; anything
/// more would be a calculator that has to be specified, tested and explained,
/// for a file whose whole claim is that it can be read.
///
/// A `$` that survives both is an error rather than a word, because a
/// mistyped parameter that substituted nothing would put geometry silently at
/// the origin.
fn substitute(
    raw: &str,
    parameter: &str,
    value: f32,
    index: usize,
    line: usize,
) -> Result<String, SceneError> {
    let named = raw.replace("$#", &index.to_string());
    if !named.starts_with('$') {
        if named.contains('$') {
            return Err(SceneError {
                line,
                message: format!("`{named}` still holds a `$` after the repeat substituted"),
            });
        }
        return Ok(named);
    }
    let body = &named[1..];
    let (name, offset) = match body.find(['+', '-']) {
        Some(at) => {
            let offset: f32 = body[at..].parse().map_err(|_| SceneError {
                line,
                message: format!("`{raw}` has no number after its sign"),
            })?;
            (&body[..at], offset)
        }
        None => (body, 0.0),
    };
    if name != parameter {
        return Err(SceneError {
            line,
            message: format!("`${name}` is not this repeat's `{parameter}`"),
        });
    }
    Ok(format_number(value + offset))
}

/// A number that parses back to itself, without a trailing `.0` on a whole
/// one — the substituted line is re-parsed, so this only has to round-trip.
fn format_number(value: f32) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

fn word(line: &Line, at: usize) -> Result<&str, SceneError> {
    line.words
        .get(at)
        .map(String::as_str)
        .ok_or_else(|| SceneError {
            line: line.number,
            message: format!("`{}` wants another word", line.words[0]),
        })
}

fn number(line: &Line, at: usize) -> Result<f32, SceneError> {
    let raw = word(line, at)?;
    raw.parse().map_err(|_| SceneError {
        line: line.number,
        message: format!("`{raw}` is not a number"),
    })
}

fn triple(line: &Line, at: usize) -> Result<[f32; 3], SceneError> {
    Ok([
        number(line, at)?,
        number(line, at + 1)?,
        number(line, at + 2)?,
    ])
}

fn expect(line: &Line, at: usize, keyword: &str) -> Result<(), SceneError> {
    let found = word(line, at)?;
    if found == keyword {
        return Ok(());
    }
    Err(SceneError {
        line: line.number,
        message: format!("expected `{keyword}` and found `{found}`"),
    })
}

/// `faces [inward] [except <side>...] [only <side>...]`.
fn faces(line: &Line, into: &mut FaceSet) -> Result<(), SceneError> {
    let mut at = 1usize;
    while at < line.words.len() {
        match line.words[at].as_str() {
            "inward" => {
                into.inward = true;
                at += 1;
            }
            "outward" => {
                into.inward = false;
                at += 1;
            }
            keyword @ ("except" | "only") => {
                let drawn = keyword == "only";
                if drawn {
                    into.sides = 0;
                }
                at += 1;
                let mut named = false;
                while at < line.words.len() {
                    let Some(side) = Side::named(&line.words[at]) else {
                        break;
                    };
                    into.set(side, drawn);
                    named = true;
                    at += 1;
                }
                if !named {
                    return Err(SceneError {
                        line: line.number,
                        message: format!("`{keyword}` names no side"),
                    });
                }
            }
            other => {
                return Err(SceneError {
                    line: line.number,
                    message: format!("`{other}` is not a face word"),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(source: &str) -> Scene {
        parse(source).expect("the scene should parse")
    }

    #[test]
    fn a_box_reads_its_place_its_size_and_its_surface() {
        let parsed = scene(
            "image deck PLATEC3 tile 900\n\
             box hall.pillar\n\
               at 2300 0 -4000\n\
               size 400 5000 400\n\
               surface deck\n",
        );
        assert_eq!(parsed.images[0].symbol, "PLATEC3");
        assert_eq!(parsed.images[0].tile, 900.0);
        let solid = &parsed.solids[0];
        assert_eq!(solid.name, "hall.pillar");
        assert_eq!(solid.at, [2300.0, 0.0, -4000.0]);
        assert_eq!(solid.size, [400.0, 5000.0, 400.0]);
        assert_eq!(solid.split, [1, 1, 1]);
        assert!(!solid.smooth);
    }

    /// `at` is the footprint's centre and the base's height, so a solid
    /// standing on a floor at zero reaches from zero upwards rather than
    /// halfway into it.
    #[test]
    fn a_solid_stands_on_its_at_rather_than_straddling_it() {
        let parsed = scene(
            "image deck PLATEC3 tile 900\n\
             box p\n at 0 0 0\n size 400 5000 600\n surface deck\n",
        );
        let (low, high) = parsed.solids[0].extent();
        assert_eq!(low, [-200.0, 0.0, -300.0]);
        assert_eq!(high, [200.0, 5000.0, 300.0]);
    }

    #[test]
    fn faces_chooses_sides_and_which_way_they_look() {
        let parsed = scene(
            "image deck PLATEC3 tile 900\n\
             box hall\n at 0 0 0\n size 100 100 100\n surface deck\n\
               faces inward except bottom\n\
             box lid\n at 0 0 0\n size 100 100 100\n surface deck\n\
               faces only top front\n",
        );
        let hall = parsed.solids[0].faces;
        assert!(hall.inward);
        assert!(hall.draws(Side::Top));
        assert!(!hall.draws(Side::Bottom));
        let lid = parsed.solids[1].faces;
        assert!(!lid.inward);
        assert!(lid.draws(Side::Top));
        assert!(lid.draws(Side::Front));
        assert!(!lid.draws(Side::Back));
        assert!(!lid.draws(Side::Left));
    }

    /// The whole point of `repeat`: a stall written once and stood in six
    /// places, with the parameter carried into arithmetic.
    #[test]
    fn a_repeat_instantiates_its_define_once_per_value() {
        let parsed = scene(
            "image deck PLATEC3 tile 900\n\
             define stall\n\
               box stall.plate\n\
                 at $x 0 -1500\n\
                 size 3600 40 5200\n\
                 surface deck\n\
               light stall.lamp at $x+250 3800 -1500 radius 3000 colour 1 0.7 0.4\n\
             repeat stall x = -4600, 0, 4600\n",
        );
        assert_eq!(parsed.solids.len(), 3);
        let placed: Vec<f32> = parsed.solids.iter().map(|s| s.at[0]).collect();
        assert_eq!(placed, vec![-4600.0, 0.0, 4600.0]);
        let lit: Vec<f32> = parsed.lights.iter().map(|l| l.at[0]).collect();
        assert_eq!(lit, vec![-4350.0, 250.0, 4850.0]);
    }

    /// `$#` substitutes **inside** a word, which is the whole of how a scene
    /// names one instance apart from the next.
    #[test]
    fn a_repeat_numbers_its_instances_inside_their_names() {
        let parsed = scene(
            "image deck PLATEC3 tile 900\n\
             define bay\n\
               box bay.$#.pad\n at $x 0 0\n size 10 10 10\n surface deck\n\
             repeat bay x = 0, 5\n",
        );
        let named: Vec<&str> = parsed.solids.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(named, vec!["bay.0.pad", "bay.1.pad"]);
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_bad_scene_is_refused_with_its_line() {
        // a_dollar_that_survives_the_repeat_is_refused
        // A `$` that nothing substituted is a typo and is refused, rather than
        // surviving into a name or, worse, into a number.
        {
            let error = parse(
                "image deck PLATEC3 tile 900\n\
             define bay\n\
               box bay.$n.pad\n at $x 0 0\n size 10 10 10\n surface deck\n\
             repeat bay x = 0\n",
            )
            .expect_err("`$n` is nothing");
            assert!(
                error.message.contains('$'),
                "a_dollar_that_survives_the_repeat_is_refused: {error}"
            );
        }
        // a_comment_and_a_blank_line_are_not_content
        {
            let parsed = scene(
                "# a hall\n\
             \n\
             image deck PLATEC3 tile 900   # the plate\n\
             \n\
             box p\n at 0 0 0\n size 1 1 1\n surface deck\n",
            );
            assert_eq!(
                parsed.images.len(),
                1,
                "a_comment_and_a_blank_line_are_not_content"
            );
            assert_eq!(
                parsed.solids.len(),
                1,
                "a_comment_and_a_blank_line_are_not_content"
            );
        }
        // a_scene_reports_the_line_it_would_not_read
        {
            let error = parse(
                "image deck PLATEC3 tile 900\n\
             box p\n\
               at 0 0 0\n\
               size 1 1 1\n\
               surface deck\n\
               wobble 3\n",
            )
            .expect_err("`wobble` is not a thing");
            assert_eq!(error.line, 6, "a_scene_reports_the_line_it_would_not_read");
            assert!(
                error.message.contains("wobble"),
                "a_scene_reports_the_line_it_would_not_read: {}",
                error.message
            );
        }
        // a_solid_with_no_surface_is_refused_rather_than_drawn_flat
        {
            let error = parse("box p\n at 0 0 0\n size 1 1 1\n").expect_err("no surface");
            assert!(
                error.message.contains("wears no surface"),
                "a_solid_with_no_surface_is_refused_rather_than_drawn_flat: {error}"
            );
        }
        // an_empty_scene_is_refused
        {
            let error = parse("ambient 0.3\n").expect_err("nothing to draw");
            assert!(
                error.message.contains("no solids"),
                "an_empty_scene_is_refused: {error}"
            );
        }
        // a_substitution_that_names_the_wrong_parameter_is_refused
        // A `$` naming a parameter the repeat does not carry is a typo, and a
        // typo that silently substituted nothing would put geometry at the
        // origin.
        {
            let error = parse(
                "image deck PLATEC3 tile 900\n\
             define stall\n\
               box p\n at $z 0 0\n size 1 1 1\n surface deck\n\
             repeat stall x = 0\n",
            )
            .expect_err("`$z` is not `x`");
            assert!(
                error.message.contains("$z"),
                "a_substitution_that_names_the_wrong_parameter_is_refused: {error}"
            );
        }
    }

    /// Every keyword that begins a block is in [`starts_block`]; one that is
    /// not would be read as an attribute of the box above it and do nothing.
    #[test]
    fn every_block_keyword_ends_a_boxs_attributes() {
        for keyword in [
            "ambient", "sun", "sunlight", "camera", "image", "light", "stand", "box", "define",
            "repeat",
        ] {
            assert!(starts_block(keyword), "`{keyword}` should end a box");
        }
        for attribute in ["at", "size", "split", "surface", "smooth", "faces"] {
            assert!(
                !starts_block(attribute),
                "`{attribute}` should not end a box"
            );
        }
    }

    #[test]
    fn the_camera_and_the_light_read_their_own_words() {
        let parsed = scene(
            "camera about 100 -2600 eye 1200 look 900 back 8000 lens 52\n\
             light key at 0 4000 -1000 radius 5200 colour 1 0.72 0.38\n\
             image deck PLATEC3 tile 900\n\
             box p\n at 0 0 0\n size 1 1 1\n surface deck\n\
             stand at 100 0 200\n",
        );
        assert_eq!(parsed.camera.about, [100.0, -2_600.0]);
        assert_eq!(parsed.camera.eye, 1_200.0);
        assert_eq!(parsed.camera.lens, 52.0);
        assert_eq!(parsed.lights[0].radius, 5_200.0);
        assert_eq!(parsed.lights[0].colour, [1.0, 0.72, 0.38]);
        assert_eq!(parsed.stands, vec![[100.0, 0.0, 200.0]]);
    }
}
