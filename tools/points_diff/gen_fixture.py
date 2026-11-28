"""Writes crates/lo-game/tests/fixtures/event_points.json from OpenOrbit's event_points.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import contextlib, copy, json, os, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import event_calendar as CAL  # noqa: E402
CAL.configure(['game.py', '--event=blacklight_surge,pirate_raid,hatching_out'])
import event_points as EP  # noqa: E402


class P:
    def __init__(self, d):
        self.d = d
        self.lock = contextlib.nullcontext()
        self.dirty = False


give = lambda loot, n: [('LegacyModule', {'message': 'GIVE|%s|%d' % (loot, n)})]
now = time.time()
p = P({'pilot': {'factionId': 1}, 'event_points': {}})


def msgs_of(rows):
    return json.loads(json.dumps(rows))


out = {'events': EP.events(), 'steps': [], 'tick': {}}
for label, fn in [
    ('add2000', lambda: EP.add(p, 'blacklight_surge', 2000, give, now)),
    ('add2000b', lambda: EP.add(p, 'blacklight_surge', 2000, give, now)),
    ('score5', lambda: EP.score(p, 'blacklight_surge', 5, now) or []),
    ('kill_own', lambda: EP.on_kill(p, 1, 174, give, now)),
    ('kill_enemy', lambda: EP.on_kill(p, 5, 174, give, now)),
    ('gate_alpha', lambda: EP.gate(p, 'alpha', give, now)),
]:
    rows = fn()
    out['steps'].append({'label': label, 'msgs': msgs_of(rows or []),
                         'state': copy.deepcopy(p.d['event_points'])})

# the ended events: no event forced, a saved state with points and one participation
CAL.configure(['game.py', '--event=none'])


class Shop:
    def prize(self, loot, n):
        return [('LegacyModule', {'message': 'PRIZE|%s|%d' % (loot, n)})]

    def money_msgs(self):
        return [('LegacyModule', {'message': 'MONEY'})]


def ended_profile():
    inactive = [e for e in EP.events() if not CAL.is_active(e)]
    return inactive


CAL.configure(['game.py'])
active_now = [e for e in EP.events() if CAL.is_active(e)]
CAL.configure(['game.py', '--event=none'])
inactive = [e for e in EP.events() if not CAL.is_active(e)]
p2 = P({'pilot': {'factionId': 1}, 'event_points': {}})
for ev in inactive:
    c = EP.cfg(ev)
    p2.d['event_points'][ev] = {'period': None, 'points': 5, 'progress': 100,
                                'threshold': 0, 'joined': True}
logs = []
ep = EP.EventPoints(p2, Shop(), log=lambda s: logs.append(s))
rows = ep.tick(now + 10)
out['tick'] = {'inactive': inactive, 'msgs': msgs_of(rows), 'logs': logs,
               'state': p2.d['event_points']}
out['active_now'] = active_now
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'event_points.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
