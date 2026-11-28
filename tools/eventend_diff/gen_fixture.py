"""Writes crates/lo-game/tests/fixtures/event_end.json from OpenOrbit's event_end.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import contextlib, json, os, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import event_calendar as CAL  # noqa: E402
import event_end as EE  # noqa: E402
import ranks as RT  # noqa: E402

CAL.configure(['game.py'])
now = time.time()
while any(CAL.is_active(e, now) for e in ('halloween', 'empyrian', 'plutus', 'mimesis_mutiny', 'labyrinth')):
    now += 10 * 86400


class P:
    def __init__(self, d):
        self.d = d
        self.lock = contextlib.nullcontext()
        self.dirty = False

    def resource(self, loot):
        return self.d.get('other_items', {}).get(loot, 0)

    def add_resource(self, loot, n):
        d = self.d.setdefault('other_items', {})
        d[loot] = max(0, d.get(loot, 0) + n)
        if not d[loot]:
            del d[loot]
        self.dirty = True
        return d.get(loot, 0)

    def ammo(self, loot):
        return self.d.get('ammunition', {}).get(loot, 0)

    def gain(self, honor=0, reason=None):
        p = self.d.setdefault('pilot', {})
        p['honourPoints'] = p.get('honourPoints', 0) + honor
        self.dirty = True
        return {'honor': p['honourPoints']}


class Shop:
    def resource_msgs(self, loot, total, n):
        return [('LegacyModule', {'message': 'RES|%s|%d|%d' % (loot, total, n)})]


def msgs(rows):
    return json.loads(json.dumps(rows))


out = {'now': now}
# A: the currencies left over (Halloween and Empyrian seen while open, then ended)
CAL.configure(['game.py', '--event=halloween,empyrian'])
p = P({'pilot': {'factionId': 1}, 'other_items': {
    'resource_collectable_candy-corn': 3, 'resource_collectable_golden-candy-corn': 2,
    'resource_collectable_luminium': 5, 'resource_battle-pass-key': 2}})
log = []
e = EE.EventEnd(p, Shop(), log=log.append)
first = e.tick(now)
CAL.configure(['game.py', '--event=none'])
assert not CAL.is_active('halloween', now) and not CAL.is_active('empyrian', now)
second = e.tick(now)
out['A'] = {'first': msgs(first), 'second': msgs(second), 'logs': log,
            'honor': p.d['pilot']['honourPoints'],
            'items': p.d.get('other_items', {}), 'state': p.d.get('event_end', {})}

# B: a CPU removed when its event ends
p = P({'pilot': {}, 'event_end': {'plutus': now},
       'ammunition': {'ammunition_specialammo_bountiful-alien-cpu-normal': 2}})
log = []
e = EE.EventEnd(p, Shop(), log=log.append)
rows = e.tick(now)
out['B'] = {'msgs': msgs(rows), 'logs': log, 'ammunition': p.d.get('ammunition', {}),
            'state': p.d.get('event_end', {})}

# C: Byte Remnant deleted 24 h after Mimesis ended
p = P({'pilot': {}, 'event_cleanup': {'mimesis_mutiny': now - 25 * 3600},
       'other_items': {'resource_collectable_byte-remnant': 4}})
log = []
e = EE.EventEnd(p, Shop(), log=log.append)
rows = e.tick(now)
out['C'] = {'msgs': msgs(rows), 'logs': log, 'items': p.d.get('other_items', {}),
            'cleanup': p.d.get('event_cleanup', {})}

# D: the Frozen Labyrinth title at the end
p = P({'pilot': {}, 'event_end': {'labyrinth': now}, 'labyrinth': {'hunts': 3}})
log = []
e = EE.EventEnd(p, Shop(), log=log.append)
rows = e.tick(now)
out['D'] = {'msgs': msgs(rows), 'logs': log, 'titles': p.d.get('achievements', {}).get('titles', []),
            'state': p.d.get('event_end', {})}

path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'event_end.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
