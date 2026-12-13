"""Compare x1/x4 on the same eligible grass camera, with retained local counts."""
import json
from pathlib import Path
import sys
from compare_slope_review import compare

root = Path(sys.argv[1])
results = {}
for relief in ('off', '1'):
    left, right = root / f'{relief}-x1', root / f'{relief}-x4'
    a = json.loads((left / 'density-view.json').read_text(encoding='utf-8-sig'))
    b = json.loads((right / 'density-view.json').read_text(encoding='utf-8-sig'))
    assert a['eye'] == b['eye'] and a['target'] == b['target'], 'Camera moved with density'
    assert a['baseline_cell_grass'] == b['baseline_cell_grass'], 'Reference patch changed'
    result = compare(left, right)
    result.update(local_x1=a['local_grass'], local_x4=b['local_grass'],
                  local_ratio=b['local_grass'] / a['local_grass'], eye=a['eye'], target=a['target'])
    results[relief] = result
(root / 'density-comparison.json').write_text(json.dumps(results, indent=2), encoding='utf-8')
for relief, result in results.items():
    print(f"relief {relief}: local {result['local_x1']} -> {result['local_x4']}, ratio {result['local_ratio']:.3f}, {result['changed']} changed RGB pixels; camera exact")
assert all(r['changed'] > 0 for r in results.values()), 'No positive density pixel change'
assert all(r['local_x4'] > r['local_x1'] for r in results.values()), 'The retained local density did not increase'
