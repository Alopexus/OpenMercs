#!/usr/bin/env python3
"""Build a local modelling-reference pack from the original store Smackers."""
import argparse
from fractions import Fraction
import json
from pathlib import Path
import shutil
import tempfile
import zipfile

from PIL import Image, ImageDraw, ImageFont
from convert import ROOT, atomic_json, check_paths, digest, probe, run, video

FAMILIES = {
    "01-laser": ["SLASER", "ALASER", "ALASER1", "ALASER2"],
    "02-ballistic": ["SPROJ", "APROJ", "APROJ1", "APROJ2"],
    "03-missile": ["SMISSILE", "AMISSLE", "AMISSLE1", "AMISSLE2"],
    "04-ammunition": ["SAMMO", "AAMMO", "AAMMO1", "AAMMO2"],
    "05-equipment": ["SEQUIP", "AEQUIPT", "AEQUIP1", "AEQUIP2", "AEQUIPT1", "AEQUIPT2"],
}


def label_font(size):
    return ImageFont.truetype(str(ROOT / "crates/mercs-client/fonts/IBMPlexMono-Regular.ttf"), size)


def export_clip(source, output, family, stem, ffmpeg, ffprobe):
    stream = video(probe(ffprobe, source))
    count = int(stream["nb_read_frames"])
    indices = sorted({min(count-1, i*count//12) for i in range(12)})
    folder = output / family / stem
    frames_dir, views_dir = folder / "frames-native", folder / "views-4x"
    frames_dir.mkdir(parents=True, exist_ok=True)
    views_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".extract-", dir=output) as temp:
        work = Path(temp)
        run([ffmpeg, "-v", "error", "-xerror", "-nostdin", "-y", "-i", str(source),
             "-map", "0:v:0", "-fps_mode", "passthrough", "-start_number", "0",
             str(work / "frame-%03d.png")])
        frames = sorted(work.glob("frame-*.png"))
        if len(frames) != count:
            raise ValueError(f"Incomplete extraction: {stem}")
        width, height = stream["width"], stream["height"]
        tile_w, tile_h = width*4+16, height*4+40
        sheet = Image.new("RGB", (tile_w*4, tile_h*3+44), (24, 28, 33))
        draw = ImageDraw.Draw(sheet)
        draw.text((12, 12), f"{stem}.SMK | {width} x {height} native | 4x nearest-neighbour | source frames, not named elevations", fill="white", font=label_font(20))
        for i, index in enumerate(indices):
            with Image.open(frames[index]) as original:
                enlarged = original.convert("RGB").resize((width*4, height*4), Image.Resampling.NEAREST)
                enlarged.save(views_dir / f"frame-{index:03d}.png")
            x, y = (i%4)*tile_w+8, (i//4)*tile_h+44
            sheet.paste(enlarged, (x, y))
            draw.text((x, y+height*4+9), f"Frame {index:03d} | {float(index/Fraction(stream['r_frame_rate'])):.3f} s", fill="white", font=label_font(20))
        sheet.save(folder / "contact-sheet.png", optimize=True)
        for frame in frames:
            frame.replace(frames_dir / frame.name)
        expected = {f"frame-{i:03d}.png" for i in range(count)}
        for old in frames_dir.glob("frame-*.png"):
            if old.name not in expected:
                old.unlink()
    return {"source_file": source.name, "source_sha256": digest(source), "family": family,
            "folder": folder.relative_to(output).as_posix(), "width": width, "height": height,
            "frames": count, "fps": stream["r_frame_rate"], "duration": float(stream["duration"]),
            "selected_frames": indices, "frame_numbering": "zero-based source frame",
            "enlargement": "4x nearest-neighbour, no new detail, no grading or background removal"}


def gallery(output, rows):
    payload = json.dumps(rows)
    document = '''<!doctype html><html lang="en"><meta charset="utf-8"><title>Store asset modelling references</title>
<style>body{margin:30px auto;max-width:1200px;background:#171b21;color:#eaeef2;font:16px system-ui}a{color:#94caff}button,select,input{font:inherit}select{padding:8px;width:100%}.controls{display:flex;gap:24px;align-items:center;flex-wrap:wrap;margin:20px 0}#preview{display:block;width:640px;max-width:100%;image-rendering:pixelated;background:black;filter:brightness(var(--gain,1));margin:20px auto}#scrub{width:70%}#sheet{width:100%}.note{color:#b9c4ce;line-height:1.5}</style>
<h1>Store asset modelling references</h1><p class="note">Five prop families, including three weapon displays. Original native PNG frames plus 4x pixel-preserving views. Clip variants are not necessarily different weapon models.</p>
<label>Reference clip <select id="clip"></select></label><div class="controls"><button id="play">Play turntable</button><label>View brightness <input id="brightness" type="range" min="1" max="4" step="0.1" value="1"></label><a id="native">Open native frame</a><a id="sheetlink">Open 12-view sheet</a></div>
<img id="preview" alt="Selected original source frame"><label>Frame <input id="scrub" type="range" min="0" value="0"><span id="frame"></span></label><p class="note" id="meta"></p>
<p class="note">Brightness changes only this preview's display, not the PNGs. Frame labels are source indices; front/back/side orientations have not been inferred. Black background and blue plinth remain in the originals. These are local reference materials, not assets to redistribute.</p><img id="sheet" alt="Twelve source views"><script>
const clips=ROWS;const select=document.querySelector('#clip'),scrub=document.querySelector('#scrub');let row,playing=false,timer=null;
clips.forEach((r,i)=>{const option=document.createElement('option');option.value=i;option.textContent=r.family+' / '+r.source_file;select.append(option);});
function show(){const n=Number(scrub.value),path=row.folder+'/frames-native/frame-'+String(n).padStart(3,'0')+'.png';document.querySelector('#preview').src=path;document.querySelector('#native').href=path;const rate=row.fps.split('/').map(Number);document.querySelector('#frame').textContent=n+' / '+(row.frames-1)+' ('+(n*rate[1]/rate[0]).toFixed(3)+' s)';}
function stop(){clearInterval(timer);playing=false;document.querySelector('#play').textContent='Play turntable';}
function change(){stop();row=clips[Number(select.value)];scrub.max=row.frames-1;scrub.value=0;document.querySelector('#sheet').src=row.folder+'/contact-sheet.png';document.querySelector('#sheetlink').href=row.folder+'/contact-sheet.png';document.querySelector('#meta').textContent=row.width+' x '+row.height+' native; '+row.frames+' frames; '+row.duration.toFixed(3)+' seconds. Use the frame slider for exact inspection.';show();}
select.addEventListener('change',change);scrub.addEventListener('input',()=>{stop();show();});document.querySelector('#brightness').addEventListener('input',e=>document.body.style.setProperty('--gain',e.target.value));
document.querySelector('#play').addEventListener('click',()=>{if(playing){stop();return;}playing=true;document.querySelector('#play').textContent='Pause';const rate=row.fps.split('/').map(Number);timer=setInterval(()=>{scrub.value=(Number(scrub.value)+1)%row.frames;show();},1000*rate[1]/rate[0]);});change();
</script></html>'''.replace("ROWS", payload)
    (output / "index.html").write_text(document, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "asset-cache" / "store-asset-references")
    parser.add_argument("--zip", type=Path, default=ROOT / "out" / "OpenMercs-store-asset-references.zip")
    parser.add_argument("--ffmpeg", default="ffmpeg")
    parser.add_argument("--ffprobe", default="ffprobe")
    args = parser.parse_args()
    source, output = args.source.resolve(), args.output.resolve()
    check_paths(source, output)
    ffmpeg, ffprobe = shutil.which(args.ffmpeg), shutil.which(args.ffprobe)
    if not ffmpeg or not ffprobe:
        parser.error("ffmpeg and ffprobe are required")
    sources = {p.stem.upper(): p for p in source.iterdir() if p.is_file() and p.suffix.lower()==".smk"}
    missing = [name for names in FAMILIES.values() for name in names if name not in sources]
    if missing:
        parser.error("Missing expected clips: " + ", ".join(missing))
    output.mkdir(parents=True, exist_ok=True)
    (output / ".gitignore").write_text("*\n", encoding="utf-8")
    rows = []
    for family, names in FAMILIES.items():
        for name in names:
            row = export_clip(sources[name], output, family, name, ffmpeg, ffprobe)
            rows.append(row)
            print(f"{name}: {row['frames']} native frames and {len(row['selected_frames'])} enlarged views", flush=True)
    aliases = {}
    for row in rows:
        aliases.setdefault(row["source_sha256"], []).append(row["source_file"])
    atomic_json(output / "manifest.json", {"schema": "openmercs-store-references/v1", "clips": rows,
        "identical_sources": [names for names in aliases.values() if len(names)>1]})
    gallery(output, rows)
    overview = Image.new("RGB", (1600, 5*290), (24,28,33))
    draw = ImageDraw.Draw(overview)
    for i, (family, names) in enumerate(FAMILIES.items()):
        draw.text((12, i*290+8), family + " | principal S-prefixed display", fill="white", font=label_font(16))
        for j, frame in enumerate([0, 15, 30, 45]):
            path=output/family/names[0]/"frames-native"/f"frame-{frame:03d}.png"
            with Image.open(path) as image:
                overview.paste(image.resize((320,240),Image.Resampling.NEAREST),(j*400+32,i*290+30))
            draw.text((j*400+32,i*290+270),f"{names[0]} frame {frame}",fill="white",font=label_font(16))
    overview.save(output/"START-HERE.png",optimize=True)
    (output/"README.md").write_text('''# Store asset modelling references

Open index.html for a frame scrubber, turntable playback, adjustable viewing
brightness and contact-sheet links. START-HERE.png compares the five families.

This pack contains 22 clips: laser, projectile/ballistic, missile, ammunition
and equipment display props. The S-prefixed clips are convenient starting
references; all A-prefixed variants are preserved. These are family display
models, not verified individual Medium Laser/AC-5/LRM-20 asset identities.
AEQUIP1 and AEQUIPT1 are byte-identical sources.

Each clip folder contains all 60 native frames (160x120), twelve 4x views and a
12-view contact sheet. frame-000 is the first decoded frame. Native timing is
1000/71 FPS (71 ms/frame), 4.260 seconds per clip. No geometry or texture detail
has been generated, sharpened, denoised or inferred. Four-times enlargement uses
nearest-neighbour pixels. Native source frames are authoritative. Brightness in
the HTML viewer changes presentation only; image files retain the original look.

These are perspective turntables, not orthographic blueprints. Keep any display
plinth separate from the weapon when modelling. Source darkness and resolution
limit unseen detail and physical dimensions; document inferred choices. An
editable .blend with separate prop/plinth objects is a useful initial handoff;
a standard mesh export can accompany it, but OpenMercs runtime importing still
needs integration work.

Source images are extracted from the user's original game installation for
local reference. Do not include this pack or its images in OpenMercs releases.
''',encoding="utf-8")
    archive=args.zip.resolve();archive.parent.mkdir(parents=True,exist_ok=True)
    if archive == output or output in archive.parents:
        parser.error("ZIP must be outside the reference directory")
    with zipfile.ZipFile(archive,"w",zipfile.ZIP_DEFLATED,compresslevel=6) as bundle:
        for path in sorted(output.rglob("*")):
            if path.is_file():
                bundle.write(path,Path("OpenMercs-store-asset-references")/path.relative_to(output))
    print(f"Created {archive}: {archive.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
