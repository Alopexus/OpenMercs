
// **The ground's tiles drawn from a grid they share** (`terrain.rs`,
// `MESH_LEVER`, ADR 0224): a tile's `SIDE` by `SIDE` vertices, each run once
// and shared by the triangles round it, through one index list every such
// tile draws by. This section follows the ground's text in a module of its
// own, made only with the lever on; the ground's own module is the text it
// was.
//
// **Why.** The ground's own path draws a tile as its index list's corners,
// unindexed, 1,536 of them for 289 vertices, each reading its triangle's
// three corners from storage for the triangle's plane.
//
// **What was a triangle's is the fragment's.** Its plane is the cross of
// the screen derivatives of the fragment's place, turned up as the ground's
// own path turns it. Whether it is raised: a corner off the floor's plane
// hands 1 and one in it 0, and the interpolated value is zero across a
// triangle only where all three corners are in the plane.
//
// **A stitched edge is the vertex's.** Where the tile across an edge is
// coarser, a vertex of that edge stands at the neighbour's nearest vertex
// (`terrain::snapped`), as the ground's own index list names that vertex
// in its place; the triangles that close up cover nothing.
//
// **A tile with a cell cut along its other diagonal** (`terrain::Cut`, a
// cliff's cells) is not drawn here: a shared list cannot turn one tile's
// cell. Such a tile keeps the ground's own path.

// The most levels an edge is stitched by: a tile's cells are two to this.
const GRID_LEVELS: u32 = {{GRID_LEVELS}}u;

struct GridVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) from_anchor: vec3<f32>,
    @location(1) depth: f32,
    // 1 at a corner off the floor's plane, 0 at one in it.
    @location(2) lifted: f32,
    @location(4) smooth_normal: vec3<f32>,
    @location(5) cliff_slope: vec2<f32>,
    @location(6) bed: f32,
    @location(7) @interpolate(flat) lights: u32,
}

// `terrain::snapped`: where vertex `k` of an edge `levels` coarser is drawn.
fn grid_snapped(k: u32, levels: u32) -> u32 {
    let every = 1u << min(levels, GRID_LEVELS);
    let below = k / every * every;
    if (k - below) * 2u <= every {
        return below;
    }
    return below + every;
}

// **Vertex `vertex` of the grid in its tile's heights**: its own place, or
// on a stitched edge the place it is drawn at, as `terrain::cut_cells`
// names it. A grid draw's record holds where the tile's heights start in
// `colour.x` and its four edges' levels in `colour.y`, four bits each.
fn grid_index(draw: Draw, vertex: u32) -> u32 {
    var i = vertex % SIDE;
    var j = vertex / SIDE;
    let edges = u32(draw.colour.y);
    let last = SIDE - 1u;
    if i == 0u && (edges & 15u) > 0u {
        j = grid_snapped(j, edges & 15u);
    } else if i == last && ((edges >> 4u) & 15u) > 0u {
        j = grid_snapped(j, (edges >> 4u) & 15u);
    }
    if j == 0u && ((edges >> 8u) & 15u) > 0u {
        i = grid_snapped(i, (edges >> 8u) & 15u);
    } else if j == last && ((edges >> 12u) & 15u) > 0u {
        i = grid_snapped(i, (edges >> 12u) & 15u);
    }
    return u32(draw.colour.x) + j * SIDE + i;
}

fn grid_vertex(vertex: u32, instance: u32) -> GridVaryings {
    let draw = draws[instance];
    var out: GridVaryings;
    let index = grid_index(draw, vertex);
    let me = corner(draw, index);
    let record = slopes[index];
    let slope = bitcast<vec2<f32>>(record.xy);
    out.clip = frame.clip * vec4<f32>(me - frame.eye.xyz, 1.0);
    out.from_anchor = me;
    out.depth = out.clip.w;
    out.lifted = select(1.0, 0.0, heights[index] == 0.0);
    out.smooth_normal = vec3<f32>(-slope.x, 1.0, -slope.y);
    out.cliff_slope = unpack2x16float(record.z);
    out.bed = bitcast<f32>(record.w);
    out.lights = u32(draw.colour.z) | (u32(draw.colour.w) << 16u);
    return out;
}

@vertex
fn vs_grid(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> GridVaryings {
    return grid_vertex(vertex, instance);
}

// The floor's depth offset at the vertex, as `vs_offset`.
@vertex
fn vs_grid_offset(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> GridVaryings {
    var out = grid_vertex(vertex, instance);
    out.clip.z += max(frame.terms.y, 0.0) * DEVICE_DEPTH_STEP * out.clip.w;
    return out;
}

// **A vertex into a cascade of the shadow map** (N18): its place alone.
@vertex
fn vs_grid_shadow(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> @builtin(position) vec4<f32> {
    let draw = draws[instance];
    let me = corner(draw, grid_index(draw, vertex));
    return frame.clip * vec4<f32>(me - frame.eye.xyz, 1.0);
}

// The varyings the ground's own vertex stage would have handed this
// fragment. Called first in the fragment stage: it takes screen derivatives.
fn grid_varyings(g: GridVaryings) -> Varyings {
    var n = cross(dpdx(g.from_anchor), dpdy(g.from_anchor));
    if n.y < 0.0 {
        n = -n;
    }
    if dot(n, n) > 0.0 {
        n = normalize(n);
    } else {
        n = vec3<f32>(0.0, 1.0, 0.0);
    }
    var out: Varyings;
    out.clip = g.clip;
    out.from_anchor = g.from_anchor;
    out.depth = g.depth;
    out.plane = n;
    out.raised = select(0.0, 1.0, g.lifted > 0.0);
    out.smooth_normal = g.smooth_normal;
    out.cliff_slope = g.cliff_slope;
    out.bed = g.bed;
    out.lights = g.lights;
    return out;
}

@fragment
{{GRID_EARLY}}fn fs_grid(g: GridVaryings) -> Output {
    return ground_fragment(grid_varyings(g));
}
