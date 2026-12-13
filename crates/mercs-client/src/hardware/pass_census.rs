//! **A frame's render passes counted** (`MERCS_PASS_CENSUS=on`, the android
//! lane's phase B2, 2026-11-28): how many passes, draws, bind groups,
//! pipelines and buffers each part of the hardware renderer sets a frame.
//! On the phone a flight's main thread spends about a quarter of its time
//! recording passes (wgpu-core's `render_pass_end`, Mali's driver copying
//! on every draw), so the counts say where fewer draws or fewer state
//! changes would pay.
//!
//! - Every function that records into a render pass shadows its `pass`
//!   with [`In`] (one line), and every pass begun with [`Pass`]; their own
//!   `draw`, `draw_indexed`, `set_bind_group`, `set_pipeline`,
//!   `set_vertex_buffer`, `set_index_buffer`, `set_viewport` and
//!   `set_scissor_rect` count the call under the wrapper's label and hand it
//!   on; every other method reaches the pass itself through `Deref`. A call
//!   is counted where it is made: a pass handed to a function with its own
//!   wrapper is counted there, under that function's label.
//! - **Same as before**: a bind group (with its offsets), pipeline or
//!   vertex buffer set to what this wrapper set last at that slot. A
//!   wrapper knows only its own calls, so a function's first set is never
//!   "same", whatever the pass held.
//! - The counts are printed every [`FRAMES`] frames as a frame's mean
//!   (`pass census:`), the labels in order of draws. A label's `corners`
//!   are what its draws hand the device, vertices or indices times
//!   instances: a third of them its triangles (the Mali lane, 2026-11-30:
//!   the phone's frame handed its GPU 1.5 million triangles).
//! - **Off (the default)** each wrapper only hands its calls on: no count,
//!   no lock, nothing printed. The census does not change what is drawn.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut, Range};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// `MERCS_PASS_CENSUS=on`.
pub const LEVER: &str = "MERCS_PASS_CENSUS";

/// Frames between two printed censuses.
pub const FRAMES: u64 = 600;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(LEVER).is_ok_and(|v| v.trim() == "on"))
}

/// One label's counts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    passes: u64,
    calls: u64,
    draws: u64,
    indexed: u64,
    instances: u64,
    binds: u64,
    binds_same: u64,
    pipelines: u64,
    pipelines_same: u64,
    vertex: u64,
    vertex_same: u64,
    index: u64,
    viewports: u64,
    scissors: u64,
    /// The corners its draws hand the device: each draw's vertices or
    /// indices times its instances (three a triangle of a list).
    corners: u64,
}

impl Counts {
    fn add(&mut self, other: &Counts) {
        self.passes += other.passes;
        self.calls += other.calls;
        self.draws += other.draws;
        self.indexed += other.indexed;
        self.instances += other.instances;
        self.binds += other.binds;
        self.binds_same += other.binds_same;
        self.pipelines += other.pipelines;
        self.pipelines_same += other.pipelines_same;
        self.vertex += other.vertex;
        self.vertex_same += other.vertex_same;
        self.index += other.index;
        self.viewports += other.viewports;
        self.scissors += other.scissors;
        self.corners += other.corners;
    }
}

fn totals() -> &'static Mutex<BTreeMap<&'static str, Counts>> {
    static TOTALS: Mutex<BTreeMap<&'static str, Counts>> = Mutex::new(BTreeMap::new());
    &TOTALS
}

/// What a wrapper set last, for "same as before".
#[derive(Default)]
struct Seen {
    groups: Vec<Option<(wgpu::BindGroup, Vec<u32>)>>,
    pipeline: Option<wgpu::RenderPipeline>,
    vertex: Vec<Option<(wgpu::Buffer, u64, u64)>>,
}

fn slot<T>(slots: &mut Vec<Option<T>>, at: u32) -> &mut Option<T> {
    let at = at as usize;
    if slots.len() <= at {
        slots.resize_with(at + 1, || None);
    }
    &mut slots[at]
}

/// A wrapper's counts, added to the totals when it goes.
struct Tally {
    label: &'static str,
    counts: Counts,
    /// `None` with the census off: nothing is counted.
    seen: Option<Box<Seen>>,
}

impl Tally {
    fn new(label: &'static str, counts: Counts) -> Self {
        Self {
            label,
            counts,
            seen: on().then(Box::default),
        }
    }

    fn bind(&mut self, index: u32, group: Option<&wgpu::BindGroup>, offsets: &[u32]) {
        let Some(seen) = self.seen.as_mut() else {
            return;
        };
        self.counts.binds += 1;
        let last = slot(&mut seen.groups, index);
        let now = group.map(|g| (g.clone(), offsets.to_vec()));
        if *last == now && now.is_some() {
            self.counts.binds_same += 1;
        }
        *last = now;
    }

    fn pipeline(&mut self, pipeline: &wgpu::RenderPipeline) {
        let Some(seen) = self.seen.as_mut() else {
            return;
        };
        self.counts.pipelines += 1;
        if seen.pipeline.as_ref() == Some(pipeline) {
            self.counts.pipelines_same += 1;
        }
        seen.pipeline = Some(pipeline.clone());
    }

    fn vertex(&mut self, at: u32, slice: &wgpu::BufferSlice<'_>) {
        let Some(seen) = self.seen.as_mut() else {
            return;
        };
        self.counts.vertex += 1;
        let now = (slice.buffer().clone(), slice.offset(), slice.size().get());
        let last = slot(&mut seen.vertex, at);
        if last.as_ref() == Some(&now) {
            self.counts.vertex_same += 1;
        }
        *last = Some(now);
    }

    fn count(&mut self, what: impl FnOnce(&mut Counts)) {
        if self.seen.is_some() {
            what(&mut self.counts);
        }
    }
}

impl Drop for Tally {
    fn drop(&mut self) {
        if self.seen.is_some() {
            totals()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .entry(self.label)
                .or_default()
                .add(&self.counts);
        }
    }
}

/// The counting methods, the same for a pass owned ([`Pass`]) and a pass
/// borrowed ([`In`]); `parts` gives the pass and the tally.
macro_rules! counted {
    () => {
        /// [`wgpu::RenderPass::set_bind_group`], counted.
        pub fn set_bind_group<'g>(
            &mut self,
            index: u32,
            bind_group: impl Into<Option<&'g wgpu::BindGroup>>,
            offsets: &[u32],
        ) {
            let group: Option<&'g wgpu::BindGroup> = bind_group.into();
            let (pass, tally) = self.parts();
            tally.bind(index, group, offsets);
            pass.set_bind_group(index, group, offsets);
        }

        /// [`wgpu::RenderPass::set_pipeline`], counted.
        pub fn set_pipeline(&mut self, pipeline: &wgpu::RenderPipeline) {
            let (pass, tally) = self.parts();
            tally.pipeline(pipeline);
            pass.set_pipeline(pipeline);
        }

        /// [`wgpu::RenderPass::set_vertex_buffer`], counted.
        pub fn set_vertex_buffer(&mut self, slot: u32, slice: wgpu::BufferSlice<'_>) {
            let (pass, tally) = self.parts();
            tally.vertex(slot, &slice);
            pass.set_vertex_buffer(slot, slice);
        }

        /// [`wgpu::RenderPass::set_index_buffer`], counted.
        pub fn set_index_buffer(
            &mut self,
            slice: wgpu::BufferSlice<'_>,
            format: wgpu::IndexFormat,
        ) {
            let (pass, tally) = self.parts();
            tally.count(|c| c.index += 1);
            pass.set_index_buffer(slice, format);
        }

        /// [`wgpu::RenderPass::draw`], counted.
        pub fn draw(&mut self, vertices: Range<u32>, instances: Range<u32>) {
            let (pass, tally) = self.parts();
            let n = u64::from(instances.end.saturating_sub(instances.start));
            let corners = u64::from(vertices.end.saturating_sub(vertices.start)) * n;
            tally.count(|c| {
                c.draws += 1;
                c.instances += n;
                c.corners += corners;
            });
            pass.draw(vertices, instances);
        }

        /// [`wgpu::RenderPass::draw_indexed`], counted.
        pub fn draw_indexed(
            &mut self,
            indices: Range<u32>,
            base_vertex: i32,
            instances: Range<u32>,
        ) {
            let (pass, tally) = self.parts();
            let n = u64::from(instances.end.saturating_sub(instances.start));
            let corners = u64::from(indices.end.saturating_sub(indices.start)) * n;
            tally.count(|c| {
                c.draws += 1;
                c.indexed += 1;
                c.instances += n;
                c.corners += corners;
            });
            pass.draw_indexed(indices, base_vertex, instances);
        }

        /// [`wgpu::RenderPass::set_viewport`], counted.
        pub fn set_viewport(
            &mut self,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            min_depth: f32,
            max_depth: f32,
        ) {
            let (pass, tally) = self.parts();
            tally.count(|c| c.viewports += 1);
            pass.set_viewport(x, y, w, h, min_depth, max_depth);
        }

        /// [`wgpu::RenderPass::set_scissor_rect`], counted.
        pub fn set_scissor_rect(&mut self, x: u32, y: u32, width: u32, height: u32) {
            let (pass, tally) = self.parts();
            tally.count(|c| c.scissors += 1);
            pass.set_scissor_rect(x, y, width, height);
        }
    };
}

/// A render pass begun, counted under `label` (one pass).
pub struct Pass<'a> {
    inner: wgpu::RenderPass<'a>,
    tally: Tally,
}

impl<'a> Pass<'a> {
    /// The pass, counted from here.
    #[must_use]
    pub fn new(inner: wgpu::RenderPass<'a>, label: &'static str) -> Self {
        Self {
            inner,
            tally: Tally::new(
                label,
                Counts {
                    passes: 1,
                    ..Counts::default()
                },
            ),
        }
    }

    fn parts(&mut self) -> (&mut wgpu::RenderPass<'a>, &mut Tally) {
        (&mut self.inner, &mut self.tally)
    }

    counted!();
}

impl<'a> Deref for Pass<'a> {
    type Target = wgpu::RenderPass<'a>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for Pass<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// A pass a function records into, counted under `label` (one call).
pub struct In<'p, 'a> {
    inner: &'p mut wgpu::RenderPass<'a>,
    tally: Tally,
}

impl<'p, 'a> In<'p, 'a> {
    /// The function's calls, counted from here.
    #[must_use]
    pub fn new(inner: &'p mut wgpu::RenderPass<'a>, label: &'static str) -> Self {
        Self {
            inner,
            tally: Tally::new(
                label,
                Counts {
                    calls: 1,
                    ..Counts::default()
                },
            ),
        }
    }

    fn parts(&mut self) -> (&mut wgpu::RenderPass<'a>, &mut Tally) {
        (&mut *self.inner, &mut self.tally)
    }

    counted!();
}

impl<'a> Deref for In<'_, 'a> {
    type Target = wgpu::RenderPass<'a>;
    fn deref(&self) -> &Self::Target {
        self.inner
    }
}

impl DerefMut for In<'_, '_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner
    }
}

/// A frame begun: every [`FRAMES`] frames the census is printed and
/// started again. Nothing with the census off.
pub fn frame() {
    static FRAMES_SEEN: AtomicU64 = AtomicU64::new(0);
    if !on() {
        return;
    }
    let seen = FRAMES_SEEN.fetch_add(1, Ordering::Relaxed) + 1;
    if seen % FRAMES != 0 {
        return;
    }
    let taken = std::mem::take(
        &mut *totals()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    println!("{}", report(&taken, FRAMES));
}

fn report(taken: &BTreeMap<&'static str, Counts>, frames: u64) -> String {
    let per = |v: u64| v as f64 / frames as f64;
    let mut all = Counts::default();
    for counts in taken.values() {
        all.add(counts);
    }
    let mut labels: Vec<_> = taken.iter().collect();
    labels.sort_by(|a, b| b.1.draws.cmp(&a.1.draws).then(a.0.cmp(b.0)));
    let line = |name: &str, c: &Counts| {
        format!(
            "{name}: {:.1} passes, {:.1} calls, {:.1} draws ({:.1} indexed, {:.0} instances), \
             {:.1} bind groups ({:.1} same), {:.1} pipelines ({:.1} same), {:.1} vertex buffers \
             ({:.1} same), {:.1} index buffers, {:.1} viewports, {:.1} scissors, {:.0} corners",
            per(c.passes),
            per(c.calls),
            per(c.draws),
            per(c.indexed),
            per(c.instances),
            per(c.binds),
            per(c.binds_same),
            per(c.pipelines),
            per(c.pipelines_same),
            per(c.vertex),
            per(c.vertex_same),
            per(c.index),
            per(c.viewports),
            per(c.scissors),
            per(c.corners)
        )
    };
    let mut out = format!(
        "pass census ({LEVER}): {frames} frames, a frame's mean: {}",
        line("all", &all)
    );
    for (label, counts) in labels {
        out.push_str("; ");
        out.push_str(&line(label, counts));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_reads_a_frames_mean_in_order_of_draws() {
        let mut taken = BTreeMap::new();
        taken.insert(
            "sky",
            Counts {
                calls: 2,
                draws: 2,
                ..Counts::default()
            },
        );
        taken.insert(
            "foliage",
            Counts {
                calls: 2,
                draws: 530,
                instances: 54000,
                binds: 530,
                binds_same: 10,
                ..Counts::default()
            },
        );
        let text = report(&taken, 2);
        assert!(
            text.starts_with("pass census (MERCS_PASS_CENSUS): 2 frames, a frame's mean: all: ")
        );
        assert!(text.contains("all: 0.0 passes, 2.0 calls, 266.0 draws"));
        let foliage = text.find("; foliage: 0.0 passes, 1.0 calls, 265.0 draws (0.0 indexed, 27000 instances), 265.0 bind groups (5.0 same)");
        let sky = text.find("; sky: ");
        assert!(
            foliage.is_some() && sky.is_some() && foliage < sky,
            "{text}"
        );
    }
}
