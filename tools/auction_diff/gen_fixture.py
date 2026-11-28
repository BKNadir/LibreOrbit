"""Writes crates/lo-game/tests/fixtures/auction_rivals.json from OpenOrbit's auction.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import json, os, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import auction as A  # noqa: E402

now = 1_790_000_000.0
cases = []
for key in (('hour', 'ammunition_laser_mcb-25'), ('day', 'module_hulm-1'), ('week', 'module_defm-1')):
    lot = A.LOTS.get(key)
    if not lot:
        continue
    end = A.period_end(lot['type'], now)
    for level in (1, 2, 3, 4):
        plan = A.plan(lot, end, level)
        entry = {'lot': lot, 'end': end, 'level': level,
                 'plan': None if plan is None else {k: plan[k] for k in ('budget', 'steps', 'name', 'id')},
                 'rivals': []}
        for t in (end - 3000, end - 600, end - 10):
            for bid in (None, {'bid': 30000, 'time': end - 2000}, {'bid': 10 ** 7, 'time': end - 1000}):
                v, name, rid = A.rival(lot, end, t, bid, level)
                entry['rivals'].append({'now': t, 'bid': bid, 'value': v, 'name': name, 'id': rid})
        cases.append(entry)
out = {'cases': cases}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'auction_rivals.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path, len(cases))
