"""Writes crates/lo-game/tests/fixtures/quest_tracker.json from OpenOrbit's quest_tracker.py: the measurement of events
against conditions, ammo types, and the advance of a synthetic quest's conditions.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import contextlib, json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import quest_tracker as QT  # noqa: E402


class Lock:
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


class Prof:
    def __init__(self):
        self.d = {'pilot': {'level': 1}}
        self.lock = Lock()
        self.dirty = False


def cond(cid, t, matches, target=None, subc=None):
    c = {'id': cid, 'type': t, 'matches': matches, 'mandatory': True,
         'subConditions': subc or []}
    if target is not None:
        c['targetValue'] = target
    return c


conds = [
    cond(1, 6, ['event_hitac_minion']),
    cond(2, 67, ['resource_collectable_bif'], 10),
    cond(3, 53, [], 5),
    cond(4, 34, ['2']),
    cond(5, 68, []),
    cond(6, 72, ['LASER', 'PROMETIUM'], 80),
    cond(7, 52, ['1']),
    cond(8, 20, ['1']),
    cond(9, 23, ['', '', '', '', '1']),
    cond(10, 1, [], 60000),
    cond(11, 96, []),
    cond(12, 42, []),
    cond(13, 80, ['2', 'alpha', 'beta'], 3),
    cond(14, 34, ['1'], subc=[{'type': QT.ON_MAP, 'matches': [2]}]),
    cond(15, 6, ['x'], subc=[{'type': QT.DURING_EVENT, 'matches': ['HitacAssault2016']}]),
]
events = [
    ('kill', {'npc': 'event_hitac_minion', 'avatar': 'NPC'}, None),
    ('kill', {'npc': 'other', 'avatar': 'NPC'}, None),
    ('kill', {'npc': 'event_hitac_minion', 'avatar': 'Human'}, None),
    ('loot', {'loot': 'resource_collectable_bif', 'amount': 3}, None),
    ('level', {'value': 7}, None),
    ('map', {'map': 2}, None),
    ('map', {'map': 3}, None),
    ('gate', {'type': 'STARTER_GATE'}, None),
    ('gate', {'type': 'ALPHA_GATE'}, None),
    ('ore_update', {'type': 'LASER', 'ore': 'resource_ore_prometium', 'amount': 50}, None),
    ('sell', {'ore': 0, 'amount': 20}, None),
    ('ammo', {'loot': 'ammunition_laser_mcb-25', 'count': 100}, None),
    ('loot', {'loot': 'resource_ore_prometium', 'amount': 2, 'box': True}, None),
    ('minute', {}, None),
    ('login', {}, None),
    ('jump', {}, None),
    ('damage', {'npc': 'x', 'count': 12}, None),
    ('map', {}, 2),
]
measure = []
for c in conds:
    for kind, kw, map_id in events:
        inc = QT.measure(c, kind, kw, map_id)
        measure.append({'c': c, 'kind': kind, 'kw': kw, 'map_id': map_id,
                        'result': list(inc) if isinstance(inc, tuple) else inc})
ammo = [[l, QT.ammo_kind(l)] for l in ('ammunition_laser_mcb-50', 'ammunition_rocket_plt-2021',
                                       'ammunition_mine_acm-01', 'ammunition_specialammo_x')]

# advance: a synthetic quest with two conditions
root_case = {'ordered': False, 'mandatoryCount': 0, 'modifier': [
    {'condition': cond(101, 6, ['event_hitac_minion'], 2), 'questCase': {'id': 0, 'modifier': []}},
    {'condition': cond(102, 67, ['resource_collectable_bif'], 10), 'questCase': {'id': 0, 'modifier': []}},
]}
vals0 = {'101': 0, '102': 0}
script = [
    ('kill', {'npc': 'event_hitac_minion', 'avatar': 'NPC'}, None),
    ('kill', {'npc': 'event_hitac_minion', 'avatar': 'NPC'}, None),
    ('kill', {'npc': 'event_hitac_minion', 'avatar': 'NPC'}, None),
    ('loot', {'loot': 'resource_collectable_bif', 'amount': 4}, None),
    ('loot', {'loot': 'resource_collectable_bif', 'amount': 9}, None),
]
prof = Prof()
vals = dict(vals0)
advance = []
for kind, kw, map_id in script:
    msgs, done = QT.advance(prof, root_case, vals, kind, kw, map_id)
    advance.append({'kind': kind, 'kw': kw, 'map_id': map_id, 'messages': msgs,
                    'vals': dict(vals), 'done': done})
out = {'measure': measure, 'ammo': ammo, 'root': root_case, 'vals0': vals0,
       'profile': prof.d, 'advance': advance}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'quest_tracker.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path, len(measure), 'measures', len(advance), 'advances')
