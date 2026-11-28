"""Writes crates/lo-game/tests/fixtures/particle.json from OpenOrbit's particle.py: the profile side (rolls,
instances, sub-attributes, the hangar tooltip, Restabilize and the Singularity Drive window).

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import copy, json, os, random, subprocess, sys, tempfile

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import particle as P  # noqa: E402
import player_profile as PP  # noqa: E402

CHIP = 'resource_collectable_optigrad-chip'
SHARD = 'resource_collectable_horizon-shard'
NODE = 'resource_collectable_containment-node'
tmp = tempfile.mkdtemp(prefix='lo_particle_')
path = os.path.join(tmp, 'profile.json')
subprocess.run([sys.executable, '-I', os.path.join(oo, 'server', 'panel', 'profile_tool.py'), 'new', path,
                'Tester', '1'], check=True, capture_output=True)
p = PP.Profile(path=path)
DRIVE, LENS, BREAKER = 9001, 9002, 9003
p.d['items'].update({str(DRIVE): 'equipment_weapon_drive_igd-l01', str(LENS): 'equipment_lens_gl-chron',
                     str(BREAKER): 'equipment_cannon_shield_mr-c03'})
p.d['upgrade_level'] = {str(DRIVE): 12, str(LENS): 4, str(BREAKER): 6}
p.d['other_items'] = {CHIP: 1000, SHARD: 100, NODE: 10}
p.d['next_id'] = 9100
P.ensure(p, BREAKER, random.Random(31))     # its attributes would be rolled with the global RNG otherwise
start = copy.deepcopy(p.d)          # after the profile's migration

seed = {'n': 0}


def rng():
    seed['n'] += 1
    return random.Random(seed['n'])


out = {'start': start, 'roll': [], 'rerolls': [], 'created': {}, 'steps': []}

for loot in ('equipment_weapon_cannon_c-helios', 'equipment_weapon_cannon_ul-helios-diminisher',
             'equipment_cannon_shield_mr-c03', 'equipment_weapon_cannon_ep-nidhogg'):
    out['roll'].append({'loot': loot, 'n': seed['n'] + 1, 'result': P.roll(loot, rng())})
    out['rerolls'].append({'loot': loot, 'tier': P.tier(loot), 'rerolls': P.rerolls(loot)})

# create: cannon (star 3), the UL cannon (ship-specific), a breaker
for name, loot, star in (('cannon', 'equipment_weapon_cannon_c-helios', 3),
                         ('ul', 'equipment_weapon_cannon_ul-helios-diminisher', 0),
                         ('breaker', 'equipment_cannon_shield_mr-c03', 0)):
    iid = P.create(p, loot, rng(), star)
    out['created'][name] = iid

out['steps'] = [
    ('ensure', DRIVE, seed['n'] + 1),
    ('ensure', LENS, seed['n'] + 2),
    ('modifiers', out['created']['cannon']),
    ('attrs', out['created']['cannon']),
    ('base_damage', out['created']['cannon'], None),
    ('base_damage', out['created']['ul'], 'ship_diminisher'),
    ('hangar_fields', out['created']['cannon']),
    ('module_msg', out['created']['cannon']),
    ('module_msg', BREAKER),
    ('reroll', BREAKER, seed['n'] + 3),
    ('revert', BREAKER),
    ('recycle', BREAKER),
    ('lock_list',),
    ('lock_reroll', DRIVE, [0], seed['n'] + 4),
    ('attrs', DRIVE),
]
# the sub-attribute draws are made in order; the fixture's seeds follow the same counter
results = []
for step in out['steps']:
    name = step[0]
    if name == 'ensure':
        P.ensure(p, step[1], random.Random(step[2]))
        results.append({'op': name, 'state': copy.deepcopy(P.state(p, step[1]))})
    elif name == 'modifiers':
        results.append({'op': name, 'value': P.modifiers_str(p, step[1])})
    elif name == 'attrs':
        results.append({'op': name, 'value': P.attrs(p, step[1])})
    elif name == 'base_damage':
        results.append({'op': name, 'value': P.base_damage(p, step[1], step[2])})
    elif name == 'hangar_fields':
        results.append({'op': name, 'value': P.hangar_fields(p, step[1], p.d['items'][str(step[1])])})
    elif name == 'module_msg':
        results.append({'op': name, 'value': P.module_msg(p, step[1])})
    elif name == 'reroll':
        got = P.reroll(p, step[1], random.Random(step[2]))
        results.append({'op': name, 'value': got if isinstance(got, str) else list(got)})
    elif name == 'revert':
        results.append({'op': name, 'value': P.revert(p, step[1])})
    elif name == 'recycle':
        results.append({'op': name, 'value': P.recycle(p, step[1])})
    elif name == 'lock_list':
        results.append({'op': name, 'value': list(P.lock_list_cmd(p))})
    elif name == 'lock_reroll':
        results.append({'op': name, 'value': P.lock_reroll(p, step[1], step[2], random.Random(step[3]))})

out['results'] = results
out['after'] = {'items': p.d['items'], 'particle': p.d.get('particle', {}), 'other_items': p.d.get('other_items', {})}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'particle.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1, default=float)
print('wrote', path, len(results), 'steps')
