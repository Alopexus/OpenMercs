"""Tables of the missile rules' comparison (wave 5's MC7), from the test's log.

The numbers come from `mercs-app`'s archive-backed
`missile_aim_comparison` tests, which print one line per result:

    MC7 <case> <preset> <rule> key=value ...

Run them, then this over the log:

    MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration \
        missile_aim_comparison:: -- --ignored --nocapture --test-threads=1 > comparison.log
    python tools/world-review/missile_aim_tables.py comparison.log [more.log ...] > tables.md

Every count is per missile: struck (on the target, an arrival that struck
included), dud (an arrival that delivered nothing), hovered (missiles that
flew slower than ten units a tick, and the salvos that had one), crest (on
the relief), other (any other scenery or the floor), expired (ran out of
time), damage per salvo (points off the target's armour).
"""
import re
import sys
from collections import OrderedDict

RULES = ['original', 'strike', 'sphere', '8-bit']
PRESETS = ['classic', 'enhanced']
COUNTS = ['salvos', 'fired', 'struck', 'dud', 'arrived', 'crest', 'other', 'expired',
          'hovered', 'hover_salvos', 'hover_ticks', 'hover_max', 'locked', 'latched']


def parse(paths):
    rows = []
    for path in paths:
        with open(path, encoding='utf-8', errors='replace') as f:
            for line in f:
                m = re.match(r'^MC7 (\S+) (\S+) (\S+) (.*)$', line.strip())
                if not m:
                    continue
                row = {'case': m.group(1), 'preset': m.group(2), 'rule': m.group(3)}
                for pair in m.group(4).split():
                    key, _, value = pair.partition('=')
                    row[key] = value
                rows.append(row)
    return rows


def total(rows):
    out = {k: 0 for k in COUNTS}
    out['damage'] = 0.0
    for r in rows:
        for k in COUNTS:
            if k == 'hover_max':
                out[k] = max(out[k], int(r.get(k, 0)))
            else:
                out[k] += int(r.get(k, 0))
        out['damage'] += float(r.get('damage', 0))
    return out


def pct(part, whole):
    return f'{part} ({100.0 * part / whole:.0f}%)' if whole else str(part)


def seconds(ticks):
    return f'{ticks / 181.0:.1f} s'


def table(title, rows, select, note=None):
    """One table: a row per rule by preset, over the rows `select` keeps."""
    print(f'\n#### {title}\n')
    if note:
        print(note + '\n')
    print('| Rule | Preset | Fired | Struck | Dud | Hovered (salvos) | Crest | Other | Expired | Damage a salvo |')
    print('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |')
    for rule in RULES:
        for preset in PRESETS:
            t = total([r for r in rows if r['rule'] == rule and r['preset'] == preset and select(r)])
            if not t['fired']:
                continue
            hover = f"{t['hovered']} ({t['hover_salvos']} of {t['salvos']})" if t['hovered'] else '0'
            damage = t['damage'] / t['salvos'] if t['salvos'] else 0.0
            print(f"| {rule} | {preset} | {t['fired']} | {pct(t['struck'], t['fired'])} | {t['dud']} | "
                  f"{hover} | {t['crest']} | {t['other']} | {t['expired']} | {damage:.1f} |")


def grid(title, rows, select, columns, column_of, cell):
    """Rules by preset down, `columns` across, `cell(total)` in each."""
    print(f'\n#### {title}\n')
    print('| Rule | Preset | ' + ' | '.join(columns) + ' |')
    print('| --- | --- | ' + ' | '.join('---:' for _ in columns) + ' |')
    for rule in RULES:
        for preset in PRESETS:
            cells = []
            for column in columns:
                t = total([r for r in rows if r['rule'] == rule and r['preset'] == preset
                           and select(r) and column_of(r) == column])
                cells.append(cell(t) if t['fired'] else '-')
            if all(c == '-' for c in cells):
                continue
            print(f'| {rule} | {preset} | ' + ' | '.join(cells) + ' |')


def struck_of(t):
    s = f"{t['struck']}/{t['fired']}"
    if t['dud']:
        s += f" ({t['dud']} dud)"
    if t['hovered']:
        s += f" ({t['hovered']} hover)"
    return s


def main():
    rows = parse(sys.argv[1:])
    if not rows:
        sys.exit('no MC7 lines in ' + ', '.join(sys.argv[1:]))
    cases = OrderedDict()
    for r in rows:
        cases.setdefault(r['case'], []).append(r)

    for case, where in [('open', 'In the open, level ground'), ('slope', 'In the open, sloped ground')]:
        open_rows = cases.get(case, [])
        weapons = list(OrderedDict.fromkeys(r['weapon'] for r in open_rows))
        for weapon in weapons:
            sel = lambda r, w=weapon: r['weapon'] == w  # noqa: E731
            table(f'{where}: {weapon}, every weight, range and facing', open_rows, sel)
            weights = list(OrderedDict.fromkeys(r['weight'] for r in open_rows if r['weapon'] == weapon))
            ranges = list(OrderedDict.fromkeys(r['range'] for r in open_rows if r['weapon'] == weapon))
            grid(f'{where}: {weapon}, struck of fired by target weight', open_rows, sel,
                 weights, lambda r: r['weight'], struck_of)
            grid(f'{where}: {weapon}, struck of fired by range (m)', open_rows, sel,
                 ranges, lambda r: r['range'], struck_of)
            grid(f'{where}: {weapon}, damage a salvo by target weight', open_rows, sel,
                 weights, lambda r: r['weight'],
                 lambda t: f"{t['damage'] / t['salvos']:.1f}" if t['salvos'] else '-')

    facing_rows = cases.get('open-facing', [])
    for weapon in list(OrderedDict.fromkeys(r['weapon'] for r in facing_rows)):
        sel = lambda r, w=weapon: r['weapon'] == w  # noqa: E731
        facings = list(OrderedDict.fromkeys(r['facing'] for r in facing_rows if r['weapon'] == weapon))
        if facings:
            grid(f'In the open: {weapon}, struck of fired by the target\'s facing (0 front, 180 rear)',
                 facing_rows, sel, facings, lambda r: r['facing'], struck_of)

    # The lofted shot per salvo, so that a salvo whose lock was never made
    # (without a beacon, the open spot in front of some crests is out of the
    # lock's cone or band) is left out: it flies unguided under every rule.
    spots = cases.get('lofted-spot', [])
    lofted = [r for r in spots if r['beacon'] == '1' or r.get('locked') == '1']
    unlocked = [r for r in spots if r['beacon'] == '0' and r.get('locked') != '1']
    if unlocked:
        print(f'\n{len(unlocked)} of {sum(1 for r in spots if r["beacon"] == "0")} salvos without a '
              'beacon made no lock in the open and flew unguided; they are left out below.')
    lofted_weights = list(OrderedDict.fromkeys(r.get('weight', '-') for r in lofted))
    for beacon in ['1', '0']:
        tilts = list(OrderedDict.fromkeys(r['tilt'] for r in lofted if r['beacon'] == beacon))
        if not tilts:
            continue
        how = 'with a NARC beacon' if beacon == '1' else 'without a beacon (locked in the open, then behind the crest)'
        for weight in ['every weight'] + lofted_weights:
            sel = (lambda r, b=beacon, w=weight: r['beacon'] == b
                   and (w == 'every weight' or r.get('weight', '-') == w))
            grid(f'The lofted shot over the crests, {how}, {weight}: struck of fired by tilt', lofted, sel,
                 tilts, lambda r: r['tilt'], struck_of)
            grid(f'The lofted shot, {how}, {weight}: hovering salvos (of salvos), the longest hover',
                 lofted, sel, tilts, lambda r: r['tilt'],
                 lambda t: (f"{t['hover_salvos']}/{t['salvos']}, {seconds(t['hover_max'])}"
                            if t['hovered'] else f"0/{t['salvos']}"))
        sel = lambda r, b=beacon: r['beacon'] == b  # noqa: E731
        grid(f'The lofted shot, {how}, every weight: crest hits by tilt', lofted, sel,
             tilts, lambda r: r['tilt'], lambda t: str(t['crest']))
        for tilt in tilts:
            table(f'The lofted shot, {how}, every weight, tilt {tilt}', lofted,
                  lambda r, b=beacon, t=tilt: r['beacon'] == b and r['tilt'] == t)

    step = cases.get('step', [])
    if step:
        print('\n#### The arrival at the original\'s own step (the pool alone, aimed at the body origin)\n')
        steps = list(OrderedDict.fromkeys(r['step'] for r in step))
        print('| Weapon | Weight | Law | ' + ' | '.join(f'step {s}: arrived / struck / floor / expired' for s in steps) + ' |')
        print('| --- | --- | --- | ' + ' | '.join('---:' for _ in steps) + ' |')
        keys = list(OrderedDict.fromkeys((r['weapon'], r['weight'], r['law']) for r in step))
        for weapon, weight, law in keys:
            cells = []
            for s in steps:
                rs = [r for r in step if (r['weapon'], r['weight'], r['law'], r['step']) == (weapon, weight, law, s)]
                f = sum(int(r['fired']) for r in rs)
                cells.append(' / '.join(str(sum(int(r[k]) for r in rs)) for k in ('arrived', 'struck', 'floor', 'expired'))
                             + f' of {f}')
            print(f'| {weapon} | {weight} | {law} | ' + ' | '.join(cells) + ' |')

    for case, title in [('vehicle', 'A vehicle'), ('building', 'A building'),
                        ('ai', "The AI's missiles at the player")]:
        case_rows = cases.get(case, [])
        key = lambda r: (r.get('weapon'), r.get('target'), r.get('range'), r.get('lock'))  # noqa: E731
        for group in OrderedDict.fromkeys(key(r) for r in case_rows):
            weapon, target, rng, lock = group
            label = f'{title}: {weapon} at {target}, {rng} m' + (f', lock {lock}' if lock else '')
            table(label, case_rows, lambda r, g=group: key(r) == g,
                  note=('The AI decides when it fires, so the salvo counts differ between the rules; '
                        'read the shares.' if case == 'ai' else None))
            if case == 'ai':
                for rule in RULES:
                    for preset in PRESETS:
                        t = total([r for r in case_rows if r['rule'] == rule and r['preset'] == preset
                                   and key(r) == group])
                        if t['fired']:
                            print(f"<!-- {rule} {preset}: {t['latched']} of {t['fired']} guided -->")

if __name__ == '__main__':
    main()
