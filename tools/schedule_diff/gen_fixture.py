"""Writes crates/lo-game/tests/fixtures/event_schedule.json from OpenOrbit's event_schedule.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import datetime, json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import event_calendar as CAL  # noqa: E402
CAL.configure(['game.py'])
import event_schedule as ES  # noqa: E402


def tsv(s):
    return datetime.datetime.fromisoformat(s).timestamp()


def floats(x):
    if isinstance(x, dict):
        return {k: floats(v) for k, v in x.items()}
    if isinstance(x, list):
        return [floats(v) for v in x]
    if isinstance(x, bool):
        return x
    if isinstance(x, int):
        return float(x)
    return x


cases = [
    {'start': tsv('2026-11-28T00:00:00'), 'bit': tsv('2026-12-05T00:00:00'),
     'always_open': False, 'statuses': {}},
    {'start': tsv('2026-11-28T00:00:00'), 'bit': tsv('2026-12-05T00:00:00'),
     'always_open': False, 'statuses': {'team_deathmatch': 'on', 'sector_control': 'off'}},
    {'start': tsv('2026-11-28T06:00:00'), 'bit': tsv('2026-11-29T06:00:00'),
     'always_open': True, 'statuses': {}},
]
for c in cases:
    c['expected'] = floats(ES.schedule(c['start'], c['bit'], c['always_open'], c['statuses']))

now = tsv('2026-11-28T12:00:00')
nxt = []
for key in ('vortex_of_greed', 'world_boss', 'kristallon_apotheosis', 'mimesis_mutiny',
            'title_hunt', 'team_deathmatch', 'sector_control'):
    v = ES.next_(key, now, 30)
    nxt.append({'key': key, 'now': now, 'day': 30, 'expected': floats(v)})

out = {'schedule': cases, 'next': nxt}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'event_schedule.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False)
print('wrote', path)
