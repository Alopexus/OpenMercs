"""RGB controls (never RGBA alpha-only getbbox); exact frame sets and positive control."""
import argparse,json
from pathlib import Path
from PIL import Image
import numpy as np
ap=argparse.ArgumentParser();ap.add_argument('root',type=Path);a=ap.parse_args()
report=[]
def compare(left,right):
    names=sorted(p.name for p in left.glob('*.png'))
    assert len(names)==13 and names==sorted(p.name for p in right.glob('*.png'))
    rows=[]
    for name in names:
        x=np.asarray(Image.open(left/name).convert('RGB'),dtype=np.int16)
        y=np.asarray(Image.open(right/name).convert('RGB'),dtype=np.int16)
        assert x.shape==y.shape
        diff=np.abs(x-y)
        rows.append({'frame':name,'pixels':int(np.any(diff,axis=2).sum()),'maximum':int(diff.max())})
    return rows
for renderer in ('cpu','gpu'):
 for preset in ('Classic','Enhanced'):
  for relief in ('off','1'):
   key=f'{renderer}-{preset}-{relief}'
   rows=compare(a.root/(key+'-base')/'remade',a.root/(key+'-w5b')/'remade')
   report.append({'case':key,'frames':rows})
control=compare(a.root/'gpu-Enhanced-1-w5b'/'remade',a.root/'gpu-Enhanced-1-nearest'/'remade')
result={'pairs':report,'nearest_positive_control':control}
(a.root/'rgb-controls.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
assert all(row['pixels']==0 for pair in report for row in pair['frames']), 'feature-off regression'
assert sum(row['pixels'] for row in control)>0,'vacuous RGB instrument'
print('104 paired frames exact; nearest differs in',sum(row['pixels'] for row in control),'pixels')