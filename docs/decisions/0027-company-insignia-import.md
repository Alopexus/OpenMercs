# ADR 0027: company insignia on authored decal parts

Status: implemented under the owner's M6 image-import requirement (2026-09-14).

A read-only census of all 63 positive-tonnage chassis found authored DECL/DECAL
parts on every one. Reuse their face ranges and UV orientation instead of placing
new geometry or guessing a hull texture region. Source assets remain unchanged.

The client decodes PNG/JPEG/BMP with image 0.25.10, default features disabled.
This is an explicit client-only dependency for the authorised import capability;
the campaign and formats crates gain no image-decoder dependency. Read at most
16 MiB, enforce 4096x4096 dimensions and 128 MiB decoder allocation limits, fit
into 256x256 RGBA with transparent padding, and carry those pixels in optional
CRST v1. No source path or original file is retained or rewritten.

The company has an optional crest; no crest preserves the old rendering path.
Owned preview cache keys include its fingerprint. Mission rendering builds a
separate company face cache, selected for player-force actors; the ordinary
chassis cache remains the enemy variant. Geometry, animation and simulation
rules do not change. Alpha uses the existing textured-blended device path.

This is owner-authored company identity outside the compatibility rules, not a
new economy/ruleset switch. REMOVE restores original markings. Authoritative
API references: https://docs.rs/image/0.25.10/image/struct.ImageReader.html and
https://docs.rs/image/0.25.10/image/struct.Limits.html.
