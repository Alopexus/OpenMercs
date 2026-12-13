"""Build the local review index without copying original content into a package."""
from pathlib import Path
import html
import json
from PIL import Image

root = Path(__file__).resolve().parents[1] / 'out/shell-roster'
thumbs = root / 'thumbnails'
thumbs.mkdir(exist_ok=True)
sections = []
for width, height in [(1920,1080),(960,600),(2560,1080)]:
    rows = json.loads((root / f'review-{width}x{height}.json').read_text())
    cards = []
    for row in rows:
        name = row['capture']
        im = Image.open(root / name)
        im.thumbnail((800,500))
        im.save(thumbs / name)
        cards.append(f'<a href="{html.escape(name)}"><img loading="lazy" src="thumbnails/{html.escape(name)}"><span>{html.escape(name)}<br>{row["actors"]} Mechs; median {row["median_render_ms"]:.2f} ms; p95 {row["p95_render_ms"]:.2f} ms</span></a>')
    sections.append(f'<h2>{width} × {height}</h2><div class="grid">'+''.join(cards)+'</div>')
(root / 'index.html').write_text('''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Populated bay review</title><style>body{background:#131411;color:#e8e1d3;font:16px system-ui;margin:32px}h1{color:#eeb43b}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:20px}a{color:inherit;text-decoration:none;background:#25251f}img{width:100%;display:block}span{display:block;padding:12px}p{max-width:900px}</style>
<h1>Company Mech bay</h1><p>Native local captures: eight assigned crew, crew paging, one unassigned stand, shared inspection, empty and market cases. Click a frame for its original resolution. This is automated evidence; owner flight and art approval are pending.</p>
<p><a href="../../docs/REVIEW_POPULATED_BAY.md">Review checklist</a> · <a href="chassis-clearance.json">63 chassis measurements</a> · <a href="soak.json">Navigation soak</a></p>'''+''.join(sections)+'</html>', encoding='utf-8')
print(root / 'index.html')
