# ADR 0024: Anatomical sides in the MechLab preview

- Status: **Accepted and flown**, 2026-09-13, at `44ea59b`. The owner confirmed
  the corrected result works well and authorised continuing the remaining work.
- Scope: the client's lab preview and its section cards.

## Evidence

The recovered OBJL bindings remain the authority for simulation damage and
detachment. Their mismatch with named model parts is already recorded in
`docs/formats/bwd-model-states.md` and the section-tag corpus tests. Renaming
assets or changing the damage-location enum would change recovered behaviour.

The front-facing Commando preview at 336 by 440 put section 4 (left arm) at
mean screen X 105.9 and section 5 at 228.6. The left leg was likewise on the
viewer's left. That is the defect the owner identified. A blanket swap fixes
the Commando but fails Linebacker's arms. The preview census walks all 52
mission-spawned Mech chassis and measures 94 visible side pairs, including that
exception. After the correction none are reversed.

## Decision

The lab's side names refer to the Mech's own left and right. Its front faces
negative Z in the preview's coordinate frame, so its left is negative X.
For each authored tag pair, the client compares the assembled section bounds
and assigns the left and right display IDs accordingly. Head and centre torso
retain their tags. When a pair has no geometry on both sides, the default is
the ordinary mirrored mapping; no geometry is invented for missing torso tags.

The front-view cards put right torso/arm/leg on the viewer's left and left
torso/arm/leg on the viewer's right. Rotation changes the view, not these names.
Highlighting, condition tint and picking all consume the same display IDs.

`MERCS_LAB_SIDES=authored` restores raw OBJL IDs in the preview for comparison.
This is a presentation departure above the asset reader. The configuration's
location order, critical records, weapons, collision and simulation tags are
unchanged. The original shell's own preview mapping has not been recovered;
this lever restores the recovered tags, not a claim about its original pixels.

## Verification and limits

The archive census checks projected sides, rather than constructing geometry
to agree with a mapping. Separate render/input checks exercise real visible
limb pixels, occlusion, rotation, damage tint, destroyed tint and click-to-select.
The owner subsequently flew and confirmed this correction at `44ea59b`.
