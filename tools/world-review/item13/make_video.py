"""Number the review's frames in time order and encode them (H.264, 30 fps)."""
import glob
import os
import subprocess
import sys

from PIL import Image, ImageDraw

root = sys.argv[1]
out = sys.argv[2]
scene = sys.argv[3] if len(sys.argv) > 3 else 'bet1scn1'
stem = sys.argv[4] if len(sys.argv) > 4 else 'item13-death'
lead = 15  # half a second of the frame before, for context


def frames(preset):
    folder = os.path.join(root, f'{scene}-{preset}', 'remade')
    if not os.path.isdir(folder):
        return []
    timed = sorted(p for p in glob.glob(os.path.join(folder, 'debris-*.png'))
                   if not p.endswith('debris-before.png'))
    return [os.path.join(folder, 'debris-before.png')] * lead + timed


enhanced, classic = frames('enhanced'), frames('classic')
os.makedirs(os.path.join(out, 'solo'), exist_ok=True)
os.makedirs(os.path.join(out, 'pair'), exist_ok=True)
for k, e in enumerate(enhanced):
    Image.open(e).convert('RGB').save(os.path.join(out, 'solo', f'{k:04d}.png'))
for k, (e, c) in enumerate(zip(enhanced, classic)):
    a = Image.open(e).convert('RGB')
    b = Image.open(c).convert('RGB')
    pair = Image.new('RGB', (1920, 600), (16, 16, 16))
    pair.paste(a.resize((960, 540), Image.LANCZOS), (0, 60))
    pair.paste(b.resize((960, 540), Image.LANCZOS), (960, 60))
    d = ImageDraw.Draw(pair)
    d.text((16, 20), 'Enhanced (item 13)', fill=(235, 235, 235))
    d.text((976, 20), 'Classic (both originals\' cards)', fill=(235, 235, 235))
    pair.save(os.path.join(out, 'pair', f'{k:04d}.png'))
for name, folder in ((f'{stem}-enhanced.mp4', 'solo'), (f'{stem}-side-by-side.mp4', 'pair')):
    if not os.listdir(os.path.join(out, folder)):
        continue
    subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-framerate', '30',
                    '-i', os.path.join(out, folder, '%04d.png'),
                    '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '18',
                    os.path.join(out, name)], check=True)
print(len(enhanced), 'frames each')
