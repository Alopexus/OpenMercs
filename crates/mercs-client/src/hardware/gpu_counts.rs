//! **The device's own counts of a frame's work** (L12c): with
//! `MERCS_GROUND_TALLY_GPU=1` (and `MERCS_GROUND_TALLY` naming the file the
//! counts are written to, `crate::ground_tally`), the device is asked for
//! pipeline statistics queries and every stretch of the frame's passes that
//! draws one kind of thing is wrapped in one: the vertex shader's
//! invocations, the primitives the clipper took and passed on, and the
//! fragment shader's invocations (the pixels shaded, overdraw included).
//! The world's pass is split by its commands' kinds (the resident world,
//! the remade Mechs, the cockpit interior, the dressing, the relief ground,
//! the remade sky, the stage's own draws), each shadow cascade's pass by its
//! casters' kinds, each cascade under its own labels (L12g:
//! `shadow_relief_c0` for the first cascade's relief).
//!
//! **A count, not a time.** The queries are read back after each submission
//! with the device waited for ([`super::gpu_wait::map_read`]), which changes
//! the pacing: never time a run with them on. Off (the default) nothing is
//! asked of the device and nothing is wrapped. An adapter without the
//! feature gets none, and says so once (Vulkan on the owner's 3090 has it;
//! DX12 there does not). **The profile's GPU timers must be off beside
//! them** (`MERCS_SELFTEST_PROFILE_GPU=off`): a timestamp written inside a
//! pass while a statistics query is open invalidated the encoder and lost
//! the device in L12c's first run. A self-test replay composes every frame
//! only under `MERCS_SELFTEST_PROFILE`, so a counted replay sets both.
//!
//! **The cockpit by its parts** (K7): the interior's stretches apart, its
//! depth drawn ahead of the world (`view_interior_depth`), its opaque faces
//! (`view_interior_opaque`), its glass (`view_interior_glass`), its glow
//! cards and sparks (`view_interior_glow`), its shadow tiles
//! (`interior_shadows`) and the displays drawn into its screen atlas
//! (`interior_screens`); and a remade Mech drawn with parts left out (the
//! player's own from the cockpit, `view_mechs_cut`) apart from the rest.
//! Each stretch also counts **the samples that passed their depth test**
//! (an occlusion query, where the pass carries the set: the world's and
//! the shadow tiles') and **how many stretches** each label took, so a
//! fragment count can be read against the pixels it covered.
//!
//! **The device's memory by label**, once, after the 600th submission read
//! ([`memory`]): only where the backend's allocator reports
//! (`WGPU_BACKEND=dx12`); under Vulkan the line says it has none.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::Command;

/// `MERCS_GROUND_TALLY_GPU=1` asks for the counts.
pub const LEVER: &str = "MERCS_GROUND_TALLY_GPU";

/// Queries one submission can hold: `wgpu`'s largest set.
const QUERIES: u32 = 4096;
/// The statistics asked for, in the order a query writes them.
const STATS: wgpu::PipelineStatisticsTypes =
    wgpu::PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
        .union(wgpu::PipelineStatisticsTypes::CLIPPER_INVOCATIONS)
        .union(wgpu::PipelineStatisticsTypes::CLIPPER_PRIMITIVES_OUT)
        .union(wgpu::PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS);
const WORDS: u64 = 4;

/// Whether the lever asks for the counts, and the tally's file lever
/// (`MERCS_GROUND_TALLY`, read here by name: the shell's examples build this
/// module without the tally) names a file to write them to.
#[must_use]
pub fn requested() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var(LEVER).is_ok_and(|v| matches!(v.trim(), "1" | "on"))
            && std::env::var("MERCS_GROUND_TALLY").is_ok_and(|v| !v.trim().is_empty())
    })
}

/// The feature the device is asked for, where the lever asks and the
/// adapter has it.
#[must_use]
pub fn wanted(adapter: &wgpu::Adapter) -> wgpu::Features {
    if requested() {
        adapter.features() & wgpu::Features::PIPELINE_STATISTICS_QUERY
    } else {
        wgpu::Features::empty()
    }
}

/// **The feature for a device made elsewhere** (K7): a VR session's, which
/// takes optional features where the GPU offers them, so the counts reach
/// the stand-in's eyes as the window's.
#[must_use]
pub fn optional() -> wgpu::Features {
    if requested() {
        wgpu::Features::PIPELINE_STATISTICS_QUERY
    } else {
        wgpu::Features::empty()
    }
}

/// What a label's sums hold: the four statistics, the samples that passed
/// (an occlusion query's), and the stretches counted.
pub const FIELDS: usize = 6;

struct Queries {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// Each query written this submission, by the label it counts for.
    labels: Vec<&'static str>,
    open: bool,
    /// **The occlusion queries** (K7): their set, buffers and labels, one a
    /// stretch of a pass that carries the set ([`occlusion_set`]).
    occlusion: wgpu::QuerySet,
    occlusion_resolve: wgpu::Buffer,
    occlusion_readback: wgpu::Buffer,
    occlusion_labels: Vec<&'static str>,
    occlusion_open: bool,
    /// Whether the pass being encoded carries the occlusion set.
    pass_occludes: bool,
    /// The frame's sums by label.
    totals: BTreeMap<&'static str, [u64; FIELDS]>,
    /// Stretches left uncounted because the set was full.
    overflow: u64,
}

/// The submission after which the device's memory report is written once,
/// the mission well under way; with or without the queries.
const REPORT_AT: u64 = 600;

thread_local! {
    static QUERIES_HELD: RefCell<Option<Queries>> = const { RefCell::new(None) };
    static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static MEMORY: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn with_queries<T>(device: &wgpu::Device, f: impl FnOnce(&mut Queries) -> T) -> Option<T> {
    if !requested() || REFUSED.with(std::cell::Cell::get) {
        return None;
    }
    QUERIES_HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.is_none() {
            if !device
                .features()
                .contains(wgpu::Features::PIPELINE_STATISTICS_QUERY)
            {
                println!(
                    "gpu counts: the device has no pipeline statistics queries; the tally carries none ({LEVER})"
                );
                REFUSED.with(|r| r.set(true));
                return None;
            }
            let bytes = u64::from(QUERIES) * WORDS * 8;
            let occlusion_bytes = u64::from(QUERIES) * 8;
            *held = Some(Queries {
                occlusion: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("gpu counts occlusion"),
                    ty: wgpu::QueryType::Occlusion,
                    count: QUERIES,
                }),
                occlusion_resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu counts occlusion resolve"),
                    size: occlusion_bytes,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                occlusion_readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu counts occlusion readback"),
                    size: occlusion_bytes,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                occlusion_labels: Vec::new(),
                occlusion_open: false,
                pass_occludes: false,
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("gpu counts"),
                    ty: wgpu::QueryType::PipelineStatistics(STATS),
                    count: QUERIES,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu counts resolve"),
                    size: bytes,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu counts readback"),
                    size: bytes,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                labels: Vec::new(),
                open: false,
                totals: BTreeMap::new(),
                overflow: 0,
            });
            println!(
                "gpu counts: vertex and fragment shader invocations and clipper primitives per kind of draw, read back after every submission (never time a run with {LEVER})"
            );
        }
        held.as_mut().map(f)
    })
}

/// The label a command of the world's pass counts under; `None` for one
/// that draws nothing (a viewport, a uniform, a scissor).
fn view_label(command: &Command) -> Option<&'static str> {
    Some(match command {
        Command::World(_) => "view_world",
        Command::Resident(r) if r.cut => "view_mechs_cut",
        Command::Resident(_) => "view_mechs",
        Command::Interior(r) if r.glow => "view_interior_glow",
        Command::Interior(r) if r.glass => "view_interior_glass",
        Command::Interior(_) => "view_interior_opaque",
        Command::Instanced(_) => "view_dressing",
        Command::Terrain(_) => "view_relief",
        Command::Sky(_) => "view_sky",
        Command::Plumes(_) => "view_plumes",
        Command::Water(_) => "view_water",
        Command::Draw { .. } => "view_stage",
        _ => return None,
    })
}

/// The labels a shadow cascade's caster commands count under, a row a
/// cascade (L12g: each cascade's work apart): the world, the remade Mechs,
/// the relief, the dressing, the stage's faces.
const SHADOW_LABELS: [[&str; 5]; mercs_render::shadow::MAX_CASCADES] = [
    [
        "shadow_world_c0",
        "shadow_mechs_c0",
        "shadow_relief_c0",
        "shadow_dressing_c0",
        "shadow_faces_c0",
    ],
    [
        "shadow_world_c1",
        "shadow_mechs_c1",
        "shadow_relief_c1",
        "shadow_dressing_c1",
        "shadow_faces_c1",
    ],
    [
        "shadow_world_c2",
        "shadow_mechs_c2",
        "shadow_relief_c2",
        "shadow_dressing_c2",
        "shadow_faces_c2",
    ],
    [
        "shadow_world_c3",
        "shadow_mechs_c3",
        "shadow_relief_c3",
        "shadow_dressing_c3",
        "shadow_faces_c3",
    ],
];

/// The label a shadow cascade's caster command counts under, in cascade
/// `layer`'s row of [`SHADOW_LABELS`].
fn shadow_label(command: &Command, layer: u32) -> Option<&'static str> {
    let row = SHADOW_LABELS.get(layer as usize)?;
    Some(match command {
        Command::World(_) => row[0],
        Command::Resident(_) => row[1],
        Command::Terrain(_) => row[2],
        Command::Instanced(_) => row[3],
        Command::Shadow(super::shadow_map::Mark::Faces { .. }) => row[4],
        _ => return None,
    })
}

fn switch(queries: &mut Queries, pass: &mut wgpu::RenderPass<'_>, label: &'static str) {
    if queries.open && queries.labels.last() == Some(&label) {
        return;
    }
    close(queries, pass);
    let index = queries.labels.len() as u32;
    if index >= QUERIES {
        queries.overflow += 1;
        return;
    }
    pass.begin_pipeline_statistics_query(&queries.set, index);
    queries.labels.push(label);
    queries.open = true;
    let at = queries.occlusion_labels.len() as u32;
    if queries.pass_occludes && at < QUERIES {
        pass.begin_occlusion_query(at);
        queries.occlusion_labels.push(label);
        queries.occlusion_open = true;
    }
}

/// The open stretch's queries closed.
fn close(queries: &mut Queries, pass: &mut wgpu::RenderPass<'_>) {
    if queries.open {
        pass.end_pipeline_statistics_query();
        queries.open = false;
    }
    if queries.occlusion_open {
        pass.end_occlusion_query();
        queries.occlusion_open = false;
    }
}

/// **The occlusion set for a pass about to begin** (K7), where the counts
/// are on: a pass given it counts each stretch's passing samples, and must
/// close with [`end`].
#[must_use]
pub(super) fn occlusion_set(device: &wgpu::Device) -> Option<wgpu::QuerySet> {
    with_queries(device, |q| {
        q.pass_occludes = true;
        q.occlusion.clone()
    })
}

/// **A named stretch begins** (K7): what the world's commands do not name,
/// the interior's depth ahead of the world, its shadow tiles, its screens.
pub(super) fn stretch(device: &wgpu::Device, pass: &mut wgpu::RenderPass<'_>, label: &'static str) {
    with_queries(device, |q| switch(q, pass, label));
}

/// **A command of the world's pass about to be encoded**: a new stretch
/// begins where its kind changes.
pub(super) fn command(
    device: &wgpu::Device,
    pass: &mut wgpu::RenderPass<'_>,
    command: &Command,
    visible: bool,
) {
    let Some(label) = view_label(command).filter(|_| visible) else {
        return;
    };
    with_queries(device, |q| switch(q, pass, label));
}

/// **A shadow cascade's caster command about to be encoded**, into the
/// map's `layer`.
pub(super) fn caster(
    device: &wgpu::Device,
    pass: &mut wgpu::RenderPass<'_>,
    command: &Command,
    layer: u32,
) {
    let Some(label) = shadow_label(command, layer) else {
        return;
    };
    with_queries(device, |q| switch(q, pass, label));
}

/// **A pass ends**: its open stretch closes.
pub(super) fn end(device: &wgpu::Device, pass: &mut wgpu::RenderPass<'_>) {
    with_queries(device, |q| {
        close(q, pass);
        q.pass_occludes = false;
    });
}

/// **Before the submission's encoder finishes**: its queries resolved and
/// copied for reading.
pub(super) fn resolve(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
    with_queries(device, |q| {
        let count = q.labels.len() as u32;
        if count == 0 {
            return;
        }
        encoder.resolve_query_set(&q.set, 0..count, &q.resolve, 0);
        let bytes = u64::from(count) * WORDS * 8;
        encoder.copy_buffer_to_buffer(&q.resolve, 0, &q.readback, 0, bytes);
        let occluded = q.occlusion_labels.len() as u32;
        if occluded > 0 {
            encoder.resolve_query_set(&q.occlusion, 0..occluded, &q.occlusion_resolve, 0);
            encoder.copy_buffer_to_buffer(
                &q.occlusion_resolve,
                0,
                &q.occlusion_readback,
                0,
                u64::from(occluded) * 8,
            );
        }
    });
}

/// **After the submission**: its counts read back, waited for, and added
/// to the frame's.
pub(super) fn read(device: &wgpu::Device) {
    if requested() {
        let reads = READS.with(|r| {
            r.set(r.get() + 1);
            r.get()
        });
        if reads == REPORT_AT {
            memory(device);
        }
    }
    with_queries(device, |q| {
        let labels = std::mem::take(&mut q.labels);
        if labels.is_empty() {
            return;
        }
        let bytes = labels.len() as u64 * WORDS * 8;
        let slice = q.readback.slice(..bytes);
        if let Err(reason) = super::gpu_wait::map_read(device, slice, "reading the gpu counts") {
            println!("gpu counts: {reason}");
            return;
        }
        {
            let data = slice.get_mapped_range();
            for (i, label) in labels.iter().enumerate() {
                let at = i * WORDS as usize * 8;
                let word = |k: usize| {
                    let s = at + k * 8;
                    u64::from_le_bytes(data[s..s + 8].try_into().unwrap_or([0; 8]))
                };
                let sum = q.totals.entry(label).or_insert([0; FIELDS]);
                for (k, total) in sum.iter_mut().take(WORDS as usize).enumerate() {
                    *total += word(k);
                }
                sum[5] += 1;
            }
        }
        q.readback.unmap();
        let occluded = std::mem::take(&mut q.occlusion_labels);
        if occluded.is_empty() {
            return;
        }
        let slice = q.occlusion_readback.slice(..occluded.len() as u64 * 8);
        if let Err(reason) =
            super::gpu_wait::map_read(device, slice, "reading the gpu counts' samples")
        {
            println!("gpu counts: {reason}");
            return;
        }
        {
            let data = slice.get_mapped_range();
            for (i, label) in occluded.iter().enumerate() {
                let s = i * 8;
                let samples = u64::from_le_bytes(data[s..s + 8].try_into().unwrap_or([0; 8]));
                q.totals.entry(label).or_insert([0; FIELDS])[4] += samples;
            }
        }
        q.occlusion_readback.unmap();
    });
}

/// **The device's memory by what holds it**, once: the allocator's report
/// grouped by each allocation's label (a buffer's or texture's own), with
/// the allocated and reserved totals. Only a backend whose allocator reports
/// gives one (`WGPU_BACKEND=dx12` on Windows; Vulkan's says nothing), and
/// the line says which. The line waits for the tally to take it
/// ([`take_memory`]).
fn memory(device: &wgpu::Device) {
    let Some(report) = device.generate_allocator_report() else {
        MEMORY.with(|m| {
            *m.borrow_mut() = Some(
                "{\"memory\":null,\"why\":\"this backend's allocator gives no report (WGPU_BACKEND=dx12 does)\"}"
                    .to_owned(),
            );
        });
        return;
    };
    let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for a in &report.allocations {
        let e = by.entry(a.name.clone()).or_insert((0, 0));
        e.0 += 1;
        e.1 += a.size;
    }
    let mut kinds: Vec<(String, (u64, u64))> = by.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1.1));
    let list: Vec<String> = kinds
        .iter()
        .map(|(name, (count, bytes))| {
            let name: String = name
                .chars()
                .map(|c| {
                    if c == '"' || c == '\\' || c.is_control() {
                        '_'
                    } else {
                        c
                    }
                })
                .collect();
            format!("{{\"name\":\"{name}\",\"count\":{count},\"bytes\":{bytes}}}")
        })
        .collect();
    let line = format!(
        "{{\"memory\":[{}],\"allocated\":{},\"reserved\":{},\"blocks\":{}}}",
        list.join(","),
        report.total_allocated_bytes,
        report.total_reserved_bytes,
        report.blocks.len()
    );
    MEMORY.with(|m| *m.borrow_mut() = Some(line));
}

/// **A figure of this frame's** for the tally's line (lane city-gpu: the
/// world's point lights and lamps), the largest of a frame's under one
/// name; held only while the tally's file lever is set.
pub fn note(name: &'static str, value: f64) {
    static TALLIED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*TALLIED
        .get_or_init(|| std::env::var("MERCS_GROUND_TALLY").is_ok_and(|v| !v.trim().is_empty()))
    {
        return;
    }
    NOTES.with(|notes| {
        let mut notes = notes.borrow_mut();
        let held = notes.entry(name).or_insert(value);
        *held = held.max(value);
    });
}

/// [`note`]'s figures since the last take.
#[must_use]
pub fn take_notes() -> BTreeMap<&'static str, f64> {
    NOTES.with(|notes| std::mem::take(&mut *notes.borrow_mut()))
}

thread_local! {
    static NOTES: RefCell<BTreeMap<&'static str, f64>> = const { RefCell::new(BTreeMap::new()) };
}

/// **The memory report's line**, once it is taken (`crate::ground_tally`
/// writes it).
#[must_use]
pub fn take_memory() -> Option<String> {
    MEMORY.with(|m| m.borrow_mut().take())
}

/// **The frame's counts so far**, by label (vertices, clipper invocations,
/// clipper primitives out, fragments, samples passed, stretches), and
/// since the last take; the set's overflow under `"overflow"` where any
/// stretch went uncounted.
#[must_use]
pub fn take() -> Vec<(&'static str, [u64; FIELDS])> {
    QUERIES_HELD.with(|held| {
        let mut held = held.borrow_mut();
        let Some(q) = held.as_mut() else {
            return Vec::new();
        };
        let mut out: Vec<(&'static str, [u64; FIELDS])> =
            std::mem::take(&mut q.totals).into_iter().collect();
        if q.overflow > 0 {
            out.push(("overflow", [q.overflow, 0, 0, 0, 0, 0]));
            q.overflow = 0;
        }
        out
    })
}
