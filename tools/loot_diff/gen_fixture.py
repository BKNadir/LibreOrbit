"""Writes crates/lo-game/tests/fixtures/loot.json from OpenOrbit's loot.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import json, os, random, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import event_calendar as CAL  # noqa: E402
CAL.configure(['game.py'])
import loot as L  # noqa: E402


class P:
    def __init__(self, d):
        self.d = d

    def resource(self, loot):
        return self.d.get('other_items', {}).get(loot, 0)


EMPTY = P({'ships': {}, 'drones': [], 'items': {}, 'other_items': {}})
OWN = P({'ships': {'1': {'lootId': 'ship_liberator', 'designs': ['ship_design_liberator']}},
         'drones': [{'lootId': 'drone_flax'}], 'items': {'1': 'ship_liberator'},
         'other_items': {'ship_design_liberator': 1, 'drone_flax': 2, 'resource_booty-key': 5}})

now = time.time()
active = {k: L.active(k, now) for k in L.BOXES}
events = {k: L.box_event(k, now) for k in L.BOXES}
spawns = {m: L.spawns(m, now) for m in ('1-2', '4-3', '5-2', '5-4', 'BL-1', '1-1', '3-8')}
delay = []
for seed in (1, 2, 3):
    random.seed(seed)
    delay.append({'seed': seed, 'kind': 'PIRATE_BOOTY', 'expected': L.respawn_delay('PIRATE_BOOTY')})
owned = []
for loot in ('ship_liberator', 'ship_design_liberator', 'drone_flax', 'resource_booty-key',
             'resource_ore_prometium', 'pet_designs_flax'):
    owned.append({'loot': loot, 'empty': L.owned(EMPTY, loot), 'own': L.owned(OWN, loot),
                  'unique': L.unique(loot)})
picks = []
for kind in ('PIRATE_BOOTY', 'PIRATE_BOOTY_SILVER', 'UNSTABLE_BLACKLIGHT_CACHE',
             'ASTRAL_BOOTY_BOX', 'BATTLEPASS', 'APOTHEOSIS'):
    for seed in (1, 2, 3, 4):
        random.seed(seed)
        empty_pick = L.pick_all(EMPTY, kind)
        random.seed(seed + 1000)
        own_pick = L.pick_all(OWN, kind)
        picks.append({'kind': kind, 'seed': seed, 'own_seed': seed + 1000,
                      'empty': empty_pick, 'own': own_pick})
lines = [{'kind': k, 'empty': L.key_line(EMPTY, k), 'own': L.key_line(OWN, k)}
         for k in ('PIRATE_BOOTY', 'BATTLEPASS', 'ASTRAL_BOOTY_BOX')]

out = {'now': now, 'active': active, 'events': events, 'spawns': spawns, 'delay': delay,
       'owned': owned, 'picks': picks, 'key_lines': lines}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'loot.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
