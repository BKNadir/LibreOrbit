"""Writes crates/lo-game/tests/fixtures/fever.json from OpenOrbit's fever.py: the weekly slots, the window and
the ship/map matching over a week (the event's opening itself is gated by the calendar).

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import fever as F  # noqa: E402
import map_links as H  # noqa: E402

base = 1_790_000_000.0
loots = ['ship_goliath', 'ship_basilisk', 'ship_berserker', 'ship_citadel-plus', 'ship_cyborg',
         'ship_diminisher', 'ship_hecate-plus', 'ship_mimesis', 'ship_spearhead-plus', 'ship_tempest']
maps = [1, 2, 5, 13, 26, 29, 300]
cases = []
for i in range(0, 7 * 48):
    now = base + i * 1800.0
    s = F.slot_for(now)
    cases.append({
        'now': now,
        'cfg': F.cfg(now).get('start'),
        'slot': None if not s else {'day': s['day'], 'start': s['start'], 'bit': s['bit']},
        'window': list(F.window(now)),
        'ships': [] if not s else [[loot, F.ship_matches(s, loot)] for loot in loots],
        'maps': [[m, F.map_matches(m, now)] for m in maps],
    })
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'fever.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump({'cases': cases}, fh, ensure_ascii=False, indent=1)
print('wrote', path, len(cases))
