"""Item 1's census, the table: every lever the owner's flights set, what
leaving it out does, and what kind of thing it is.

    python -I table.py <levers.tsv> <out.md> <scene>=<hashes.tsv>...

The kinds and notes below are by hand, from the code's own comments.
"""
import sys

# kind: look, row (a Graphics page row), rules (a ruleset column), path,
# loading, headset, diagnostic, selftest
NOTES = {
    "MERCS_COCKPIT_MODE": ("row", "the page's \"next flight starts in\"; Active is the default"),
    "MERCS_DRAPE_LOCAL": ("look", ""),
    "MERCS_DRESSING": ("row", "**a fresh install has the world dressing off**; the launcher turns it on"),
    "MERCS_DRESSING_BUDGET": ("look", "the frame's triangle budget"),
    "MERCS_DRESSING_GRASS_BURNT_FOREST": ("look", ""),
    "MERCS_DRESSING_GRASS_DESERT": ("look", ""),
    "MERCS_DRESSING_GRASS_GRASSLAND": ("look", ""),
    "MERCS_DRESSING_ROOFS": ("path", "the shipped roof props are found without it"),
    "MERCS_DRESSING_SCALE": ("look", "the owner's 1.5"),
    "MERCS_DRESSING_SNAGS": ("look", ""),
    "MERCS_DRESSING_TRANSITIONS": ("look", ""),
    "MERCS_DRESSING_URBAN": ("path", "the shipped street props are found without it"),
    "MERCS_DRESSING_WAIT": ("loading", "the props ready before the first frame, for stills; a game played lets them arrive"),
    "MERCS_EIGHT_BIT": ("rules", "the presentation's column; off under Enhanced"),
    "MERCS_EMISSION": ("look", ""),
    "MERCS_EMISSION_FOG": ("look", ""),
    "MERCS_ENHANCED_HUD": ("rules", "the presentation's column"),
    "MERCS_FOG_CURVE": ("look", ""),
    "MERCS_FOG_FAR": ("look", ""),
    "MERCS_FOG_TUNING": ("look", ""),
    "MERCS_GPU_TIMERS": ("diagnostic", "off unless asked"),
    "MERCS_ICE_SHEEN": ("look", "1 is the code's default; none of the three scenes has ice"),
    "MERCS_LIGHTS": ("look", ""),
    "MERCS_LIGHT_EXPOSURE": ("look", ""),
    "MERCS_LIGHT_GATE": ("look", ""),
    "MERCS_LIGHT_SPACE": ("look", ""),
    "MERCS_LOG": ("path", "where a run's events go; a game played writes none unless asked"),
    "MERCS_MATERIAL_BLEND": ("look", "off, as the exe has it"),
    "MERCS_MATERIAL_BLEND_EDGE": ("look", "read only with the blend on"),
    "MERCS_MATERIAL_BLEND_LANDFORM": ("look", "read only with the blend on"),
    "MERCS_MATERIAL_BLEND_REPEAT": ("look", "read only with the blend on"),
    "MERCS_MATERIAL_BLEND_TURN": ("look", "read only with the blend on"),
    "MERCS_MATERIAL_BLEND_VARIATION": ("look", "read only with the blend on"),
    "MERCS_OPENING_FADE": ("look", ""),
    "MERCS_OPENING_FADE_PACE": ("look", ""),
    "MERCS_PRJ": ("path", "**the exe exits without it**: the first-run setup's job"),
    "MERCS_RECORD_FLIGHTS": ("path", "the page's row is off for a fresh install; the launcher records every flight for reviews"),
    "MERCS_RELIEF": ("rules", "empty: the ruleset's column decides, on at 20 under Enhanced"),
    "MERCS_RELIEF_GROUND": ("look", ""),
    "MERCS_RELIEF_RECIPE": ("look", ""),
    "MERCS_RELIEF_STEEP": ("look", ""),
    "MERCS_RELIEF_TEXTURING": ("look", ""),
    "MERCS_REMAKE": ("path", "the remade Mechs' folder beside the exe is found without it"),
    "MERCS_RENDER_OUT": ("path", "where stills go"),
    "MERCS_RESOLUTION": ("row", "**a fresh install opens 960 by 600 in a window**; the launcher asks for 1920 by 1080"),
    "MERCS_SCENE_LIGHTS": ("look", ""),
    "MERCS_SELFTEST_DAMAGE": ("selftest", "read only by a self-test"),
    "MERCS_SELFTEST_EXPLOSION": ("selftest", "read only by a self-test"),
    "MERCS_SELFTEST_LOCK": ("selftest", "read only by a self-test"),
    "MERCS_SHADING_DEBUG": ("diagnostic", "off"),
    "MERCS_SHEET_NORMALS": ("look", ""),
    "MERCS_SHEET_STEEP": ("look", ""),
    "MERCS_SHEET_VARIETY": ("look", ""),
    "MERCS_SLOPE_MATERIALS": ("row", "the page's ground variety row since ADR 0189; on"),
    "MERCS_SLOPE_REPEAT": ("look", ""),
    "MERCS_SLOPE_SEAM": ("look", ""),
    "MERCS_SLOPE_SEAM_WIDTH": ("look", ""),
    "MERCS_TERRAIN_EDGE": ("look", ""),
    "MERCS_TERRAIN_HEIGHT_MATERIALS": ("look", ""),
    "MERCS_TERRAIN_MACRO": ("look", ""),
    "MERCS_TERRAIN_PATCHES": ("look", ""),
    "MERCS_TERRAIN_SHAPE_MATERIALS": ("look", ""),
    "MERCS_TERRAIN_VARIANTS": ("look", ""),
    "MERCS_TERRAIN_VARIANT_TONE": ("look", ""),
    "MERCS_TERRAIN_VARIETY": ("row", "the page's ground variety row since ADR 0189; on"),
    "MERCS_TERRAIN_VARIETY_DEBUG": ("diagnostic", "off"),
    "MERCS_TEXTURES": ("row", "**the lever alone draws the originals**; the page's row (ADR 0189) draws the remade ones where the shipped maps are beside the exe"),
    "MERCS_TEXTURES_ACTORS": ("look", "off, as the exe has it"),
    "MERCS_TEXTURES_BUDGET": ("look", "3,072 MiB is the code's default"),
    "MERCS_TEXTURES_SIZE": ("row", "the page's size row since ADR 0191; 2048"),
    "MERCS_TEXTURES_WAIT": ("loading", "the textures ready before the world goes up, for stills; a game played starts on the originals and binds them as they arrive"),
    "MERCS_TEXTURE_COMPRESSION_SHIPPED": ("path", "the shipped maps; a package keeps them in texture-cache-bc7 beside the exe"),
    "MERCS_TEXTURE_FILTER": ("row", "linear is the page's default"),
    "MERCS_TEXTURE_MIPS": ("row", "on is the page's default"),
    "MERCS_VIEW_PITCH": ("rules", "the presentation's column"),
    "MERCS_VR": ("headset", "off unless asked; the launcher's -Case H turns it on"),
    "MERCS_WINDOWS": ("row", "the page's window glass row since ADR 0189; on"),
    "MERCS_WINDOW_TINTS": ("look", ""),
    "MERCS_WORLD_ASSETS": ("look", "**original unless asked**: the remade world's sheets and models, which the launcher turns on for sig2 and 19 other maps"),
    "MERCS_WORLD_ASSETS_DIR": ("path", "the remade world's packages, on the share"),
    "MERCS_WORLD_ASSETS_SHEETS": ("look", "read only with the remade world on"),
    "MERCS_WORLD_FAN": ("rules", "the presentation's column"),
    "MERCS_WORLD_RENDERER": ("row", "GPU is the page's default"),
    "MERCS_WORLD_SHEET_LOD": ("look", ""),
}

levers = [line.rstrip("\n").split("\t") for line in open(sys.argv[1], encoding="utf-8")]
scenes = {}
for spec in sys.argv[3:]:
    scene, path = spec.split("=", 1)
    runs = {}
    for line in open(path, encoding="utf-8-sig").read().replace("\r", "").split("\n")[1:]:
        if not line.strip():
            continue
        run, code, still, sha = (line.split("\t") + ["", "", ""])[:4]
        runs.setdefault(run, {})[still] = (code, sha)
    scenes[scene] = runs


def verdict(scene, name):
    runs = scenes[scene]
    if name not in runs:
        return None
    base = runs["base"]
    mine = runs[name]
    if any(code != "0" for code, _ in mine.values()):
        return "failed"
    return "same" if {k: v[1] for k, v in mine.items()} == {k: v[1] for k, v in base.items()} else "differs"


out = []
counts = {}
enhanced = [(n, e) for n, e, _c in levers if e != "(unset)"]
for name, value in enhanced:
    if name.startswith("MERCS_VR_"):
        kind, note = "headset", "read only with a headset on"
    else:
        kind, note = NOTES.get(name, ("?", "NOT CLASSIFIED"))
    seen = [(s, verdict(s, name)) for s in scenes]
    tried = [(s, v) for s, v in seen if v]
    if not tried:
        left = "not flown"
    elif all(v == "same" for _, v in tried):
        left = "the same picture"
    else:
        left = ", ".join(f"{s} {v}" for s, v in tried if v != "same")
        left = "**" + left + "**"
    shown = value if len(value) <= 28 else "(a path)"
    if shown == "":
        shown = "(empty)"
    counts[(kind, left.strip("*").split(" ")[0] if left != "the same picture" and left != "not flown" else left)] = counts.get((kind, left), 0) + 1
    out.append(f"| `{name}` | `{shown}` | {left} | {kind} | {note} |")
open(sys.argv[2], "w", encoding="utf-8", newline="\n").write(
    "| Lever | The launcher's value | Left out | Kind | Note |\n| --- | --- | --- | --- | --- |\n" + "\n".join(out) + "\n")
kinds = {}
for name, value in enhanced:
    k = "headset" if name.startswith("MERCS_VR_") else NOTES.get(name, ("?", ""))[0]
    kinds[k] = kinds.get(k, 0) + 1
print(len(enhanced), "levers under Enhanced;", kinds)
print("not classified:", [n for n, _ in enhanced if not n.startswith("MERCS_VR_") and n not in NOTES])
for s in scenes:
    print(s, "base-again:", verdict(s, "base-again"), "; differ:", [n for n, _ in enhanced if verdict(s, n) not in (None, "same")])
