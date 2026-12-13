# ADR 0278. Terrain contours on the Enhanced HUD radar

2026-12-12. Requested for the circular HUD radar. On by default wherever
Enhanced places the console on the HUD, including VR. Set
`MERCS_HUD_CONTOURS=off` before launch to restore the bare disc.
The Classic radar and MFD renderer keep their current behaviour.

The circular radar uses the same height grid, contour interval and major
lines as the MFD. This includes the effects of `MERCS_RADAR_RELIEF` and
`MERCS_CONTOUR_METRES`. The HUD draws lines on a tilted plane, so it can
clip them to the inner rim before perspective projection. The lines sit
above the dark backing and below all the marks. They follow the torso and
use the same distance scale as contacts.

Each scene keeps one patch of segments in world coordinates. The patch
covers 2.5 times the radar reach across 80 cells. Its centre moves in
steps of a quarter of the reach, exactly eight cells, so adjacent patches
sample the same points where they overlap. Moving within a patch and
turning only change the projection and clipping. A range change or a new
patch centre triggers a fresh trace. The MFD keeps its own texture cache.
