"""Writes crates/lo-game/tests/fixtures/tips.json from OpenOrbit's tips.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import contextlib, json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import tips as T  # noqa: E402


class P:
    def __init__(self, d):
        self.d = d
        self.lock = contextlib.nullcontext()
        self.dirty = False


def msgs(rows):
    return json.loads(json.dumps(rows))


logs = []
p = P({})
h = T.Hints(p, log=logs.append)
steps = []
steps.append({'label': 'show15', 'msgs': msgs(h.show(15))})
steps.append({'label': 'show3', 'msgs': msgs(h.show(3))})
steps.append({'label': 'show3b', 'msgs': msgs(h.show(3))})
p.d['hints_closed'] = [21]
steps.append({'label': 'show21', 'msgs': msgs(h.show(21))})
steps.append({'label': 'level', 'msgs': [msgs(h.level(lv)) for lv in range(1, 14)],
              'shown': list(p.d.get('tips_shown', []))})

rich = P({'items': {'1': 'equipment_extra_cpu_jp-01', '2': 'equipment_weapon_rocketlauncher_a',
                    '3': 'resource_ore_prometium'},
          'ships': {'1': {'designs': []}, '2': {'designs': ['ship_design_x']}},
          'gates': {'gates': {'a': {'parts': [1]}, 'b': {'done': 0}}}})
used = {str(k): T.used(rich, k) for k in (T.EXTRA_CPU, T.ROCKET_LAUNCHER, T.SHIP_DESIGN, T.GALAXY_GATE, 99)}
used_empty = {str(k): T.used(P({}), k) for k in (T.EXTRA_CPU, T.GALAXY_GATE)}

specs = [('ev1', {'info': {'text': 'curcubitor'}}), ('ev2', {}), ('ev3', {'info': {'text': 'empyrian'}})]
periods = {'ev1': 100.0, 'ev2': 0.0, 'ev3': 200.0}
p2 = P({})
h2 = T.Hints(p2, log=logs.append)
first = h2.event_tips(specs, lambda k: periods.get(k, 0.0))
second = h2.event_tips(specs, lambda k: periods.get(k, 0.0))
periods['ev1'] = 150.0
third = h2.event_tips(specs, lambda k: periods.get(k, 0.0))

out = {'steps': steps, 'logs': logs, 'used': used, 'used_empty': used_empty,
       'events': {'first': msgs(first), 'second': msgs(second), 'third': msgs(third),
                  'state': p2.d.get('event_notification', {})}}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'tips.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
