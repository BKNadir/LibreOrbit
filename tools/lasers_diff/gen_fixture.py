"""Writes crates/lo-game/tests/fixtures/lasers.json from OpenOrbit's lasers.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import json, os, random, sys, types

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import lasers as L  # noqa: E402

LS = L.LS
TARGETS = []
for loot, d in LS.items():
    for name in (d.get('target_multiplier') or {}):
        TARGETS += [name, 'xx%sxx' % name, '%sit' % name, name.lower(), name.upper()]
TARGETS += ['Sibelon', 'Black Light Alien']

name_cases = []
for loot, d in LS.items():
    for name in (d.get('target_multiplier') or {}):
        for target in TARGETS:
            name_cases.append({'laser': loot, 'target': target,
                               'expected': L.name_match(d['target_multiplier'], types.SimpleNamespace(d={'name': target}))})

hit_cases = []
for i, loot in enumerate(['equipment_weapon_laser_lf-1', 'equipment_weapon_laser_lf-4-unstable',
                          'equipment_weapon_laser_caucasus', 'equipment_weapon_laser_pr-l']):
    for target in (None, 'Black Light Alien', 'Streuner', 'Boss StreuneR'):
        for pvp in (False, True):
            random.seed(1000 + i)
            hit_cases.append({'laser': loot, 'target': target, 'pvp': pvp, 'seed': 1000 + i,
                              'expected': L.hit(loot, None if target is None else types.SimpleNamespace(d={'name': target}), pvp)})

ships = [
    ['equipment_weapon_laser_lf-5-mf'] * 3,
    ['equipment_weapon_laser_lf-5-mf', 'equipment_weapon_laser_lf-1', 'equipment_weapon_laser_lf-5-mf'],
    ['equipment_weapon_laser_am-l'] * 5,
    ['equipment_weapon_laser_lf-5-al'] * 4,
    ['equipment_weapon_laser_os-l'] * 3,
    ['equipment_weapon_laser_pr-l', 'equipment_weapon_laser_sl-01', 'equipment_weapon_laser_caucasus'],
    ['equipment_weapon_laser_lf-4-hp'] * 2 + ['equipment_weapon_laser_lf-4-pd'] * 3,
    [],
]
flat_cases = [{'loots': s, 'pvp': p, 'expected': L.flat_extra(s, p)} for s in ships for p in (False, True)]
set_cases = [{'ship': s, 'pvp': p, 'expected': L.set_bonus(s, p)} for s in ships for p in (False, True)]
crit_cases = [{'ship': s, 'expected': [L.crit_chance(s), L.crit_damage(s)]} for s in ships]
overdrive_cases = [{'ship': s, 'target': t, 'pvp': p,
                    'expected': L.overdrive(s, None if t is None else types.SimpleNamespace(d={'name': t}), p)}
                   for s in ships for t in (None, 'Black Light Alien', 'Streuner') for p in (False, True)]
range_cases = [{'ship': s, 'expected': L.range_factor(s)} for s in ships]
hp_cases = [{'ship': s, 'expected': L.hp_bonus(s)} for s in ships]
slow_cases = [{'ship': s, 'expected': list(L.slow_proc(s)) if L.slow_proc(s) else None} for s in ships]

ammo_cases = []
for ev, tab in L.EVENT_AMMO.items():
    for ammo, row in tab.items():
        tip = (row.get('types') or [None])[0]
        name = (row.get('names') or [None])[0]
        ammo_cases.append({'event': ev, 'ammo': ammo, 'tip': tip, 'name': name, 'active': True,
                           'expected': L.event_ammo(ammo, types.SimpleNamespace(tip=tip, d={'name': name or ''}), lambda e, ev=ev: e == ev)})
        ammo_cases.append({'event': ev, 'ammo': ammo, 'tip': tip, 'name': name, 'active': False,
                           'expected': L.event_ammo(ammo, types.SimpleNamespace(tip=tip, d={'name': name or ''}), lambda e: False)})

fervor_cases = []
ship = ['equipment_weapon_laser_am-l']
f = L.Fervor()
steps = []
for now in (0, 1, 2, 3, 10, 11):
    f.kill(ship, now)
    steps.append({'now': now, 'level': f.level, 'bonus': f.bonus(ship, now)})
fervor_cases.append({'ship': ship, 'steps': steps})

out = {'name_match': name_cases, 'hit': hit_cases, 'flat': flat_cases, 'set': set_cases,
       'crit': crit_cases, 'overdrive': overdrive_cases, 'range': range_cases, 'hp': hp_cases,
       'slow': slow_cases, 'ammo': ammo_cases, 'fervor': fervor_cases}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'lasers.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
