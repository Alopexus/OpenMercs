# ADR 0029: world-space GPU rendering for authored shell environments

Accepted by the owner's request to implement the remaining runtime environment
work, 2026-09-14. Extends ADRs 0015 and 0022; recovered mission rendering and
simulation laws remain unchanged.

The client may render authored shell geometry through persistent world-space GPU
buffers, texture-backed materials, precomputed room illumination and bounded
dynamic lights/shadows. It shares the existing GPU device and UI compositor.
Editable Blender masters remain authoritative and are never destructively
optimized. Derived scene packages retain independent action timing, cameras,
stands and local-install screen identifiers.

`serde` and `serde_json` are added only to `mercs-client` for explicit, bounded,
versioned scene manifest decoding. This widens neither the deterministic kernels'
dependencies nor the recovered mission asset grammar. Package readers validate
schema versions, counts, indices, finite values and relative asset paths.

Original footage, textures, Mech models, frame extractions and audio remain local
installation data. The authored environment package contains none of them.
The classic renderer remains a fallback/comparison path; activating the enhanced
shell path does not migrate mission rendering or alter campaign transactions.
