"""Compares LibreOrbit's inventory counts, upgrade helpers, skill shield and ship values (crates/lo-game/src/inventory.rs,
upgrades.rs, skill_tree.rs, stats.rs) with OpenOrbit's inventory.py, upgrades.py, skill_tree.py, shop.py (stats/mods)
and player_profile.py.

Both answer the same queries (oracle.py for Python, the inventory_query example for Rust) on the same synthetic profiles:
counts by store (currency, ore, log disks, ammo, technology, item instances, ships, resources), the client's Assembly
counts, free/equipped items, spare ships, the client inventory filter, upgrade levels/factors/badges, busy targets and
the login shield look.

Usage: python3 -I compare.py <OpenOrbit checkout> [--keep <dir>]     Exit status 1 if anything differs.
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def run(cmd, out):
    with open(out, 'w') as fh:
        r = subprocess.run(cmd, cwd=ROOT, stdout=fh, stderr=subprocess.PIPE, text=True)
    if r.returncode:
        raise SystemExit('%s failed:\n%s' % (' '.join(cmd), r.stderr))
    return json.load(open(out), parse_float=lambda s: ('float', float(s)),
                     parse_int=lambda s: ('int', int(s)))


def plain(x):
    if isinstance(x, tuple):
        return x[1]
    if isinstance(x, dict):
        return {k: plain(v) for k, v in x.items()}
    if isinstance(x, list):
        return [plain(v) for v in x]
    return x


def diff(x, y, path, out):
    if type(x) is not type(y):
        out.append((path, x, y))
    elif isinstance(x, dict):
        for k in list(x) + [k for k in y if k not in x]:
            if k not in x or k not in y:
                out.append((path + '/' + k, x.get(k, '<missing>'), y.get(k, '<missing>')))
            else:
                diff(x[k], y[k], path + '/' + k, out)
        if set(x) == set(y) and list(x) != list(y):
            out.append((path, 'key order', list(x)[:8], list(y)[:8]))
    elif isinstance(x, list):
        if len(x) != len(y):
            out.append((path, 'length %d' % len(x), 'length %d' % len(y)))
        for i, (p, q) in enumerate(zip(x, y)):
            diff(p, q, '%s[%d]' % (path, i), out)
    elif x != y:
        out.append((path, x, y))


def leaves(x):
    if isinstance(x, dict):
        return sum(leaves(v) for v in x.values())
    if isinstance(x, list):
        return sum(leaves(v) for v in x) or 1
    return 1


def profiles(ore0):
    docs = [
        {'pilot': {'credits': 100, 'uridium': 5},
         'ores': [{'oreType': {'typeValue': 0}, 'count': 7}],
         'ammunition': {'ammunition_rocketlauncher_ubr-100': 3},
         'technology': {'tech_test': 2},
         'other_items': {'resource_collectable_unstable-shard': 4},
         'items': {}, 'ships': {}, 'active_ship': '1'},
        {'pilot': {'credits': 0, 'uridium': 0},
         'items': {'10': 'equipment_weapon_laser_lf-3', '11': 'equipment_weapon_laser_lf-3',
                   '12': 'equipment_generator_shield_sg3n-b02'},
         'ships': {'1': {'lootId': 'ship_goliath', 'hangarId': 1,
                         'configs': {'1': {'laser': [10], 'generators': [12]}}}},
         'active_ship': '1', 'upgrade_level': {'10': 3, '11': 1},
         'assembly': {'upgrade': {'upgrade_upgrade-class2|11': {'count': 2, 'level': 4,
                                                               'end_time': 1, 'target': 11, 'paid': {}}}},
         'ores': [], 'ammunition': {}, 'other_items': {}, 'technology': {}},
        {'pilot': {'credits': 0, 'uridium': 0},
         'items': {}, 'active_ship': '1',
         'ships': {'1': {'lootId': 'ship_goliath', 'hangarId': 1, 'configs': {}},
                   '2': {'lootId': 'ship_goliath', 'hangarId': 2, 'configs': {}},
                   '3': {'lootId': 'ship_liberator', 'hangarId': 3, 'configs': {}}},
         'ores': [], 'ammunition': {}, 'other_items': {}, 'technology': {}},
        {'pilot': {'credits': 0, 'uridium': 0}, 'items': {}, 'ships': {}, 'active_ship': '1',
         'pve': {'astral': {'run': {'sid': '2', 'inside': True, 'backup': {'active': '1'},
                                    'items': [10, 11], 'inventory': [12]}}},
         'ores': [], 'ammunition': {}, 'other_items': {}, 'technology': {}},
        {'pilot': {'credits': 0, 'uridium': 0}, 'items': {}, 'ships': {}, 'active_ship': '1',
         'skills': {'level': {'8': 99}},
         'ores': [], 'ammunition': {}, 'other_items': {}, 'technology': {}},
        {'pilot': {'credits': 0, 'uridium': 0}, 'items': {}, 'ships': {}, 'active_ship': '1',
         'skills': {'level': {'17': 99}},
         'ores': [], 'ammunition': {}, 'other_items': {}, 'technology': {}},
        {'pilot': {'userId': 7}, 'formation': 0,
         'drones': [{'uid': 9, 'lootId': 'drone_flax', 'level': 2, 'points': 0}],
         'items': {'5': 'drone_designs_havoc', '10': 'equipment_weapon_laser_lf-3'},
         'ships': {'1': {'lootId': 'ship_goliath', 'active_config': '1', 'hangarId': 1,
                         'configs': {'1': {'laser': [10], 'upgrades': []}},
                         'drone_design': {'1': {'9': {'design': 5}}}}},
         'active_ship': '1', 'upgrade_level': {'10': 2},
         'pet': {'level': 5, 'hp_upgrade': 1},
         'ores': [], 'ammunition': {}, 'technology': {},
         'other_items': {'resource_collectable_unstable-shard': 4}},
        {'pilot': {'userId': 5, 'credits': 10000000, 'uridium': 1000000},
         'expansion_stage': 3,
         'equipment': {'laser': [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]},
         'ships': {'1': {'lootId': 'ship_goliath', 'active_config': '1',
                         'hangarId': 1, 'configs': {}}},
         'active_ship': '1', 'items': {}, 'ores': [], 'ammunition': {},
         'other_items': {}, 'technology': {}, 'drones': [], 'formations': []},
    ]
    for doc in docs:
        doc.setdefault('ship', {'cargoSpaceMax': 1500})
        doc.setdefault('item_id', {})
        doc.setdefault('drones', [])
        doc.setdefault('formations', [])
        doc.setdefault('equipment', {})
    return docs


def queries(oo):
    data = os.path.join(oo, 'server', 'data')
    items = json.load(open(os.path.join(data, 'items.json')))
    client = json.load(open(os.path.join(data, 'client_items.json')))['items']
    ore0 = items['ores']['kinds']['0']
    loots = ['currency_credits', 'currency_uridium', 'resource_logfile', ore0,
             'ammunition_rocketlauncher_ubr-100', 'tech_test', 'equipment_weapon_laser_lf-3',
             'ship_goliath', 'resource_collectable_unstable-shard']
    client_loots = ([l for l in client if l.startswith('resource_ore_')][:2]
                    + [l for l, v in client.items()
                       if l.startswith('resource_') and v.get('class_name') == 'ItemType'
                       and 'stack' not in v][:2]
                    + ['ship_goliath', 'equipment_weapon_laser_lf-3'])
    laser = 'equipment_weapon_laser_lf-3'
    qs = []
    for doc in profiles(ore0):
        for loot in loots:
            qs.append({'op': 'count', 'profile': doc, 'loot': loot})
        for loot in ('equipment_weapon_laser_lf-3', 'ship_goliath', 'equipment_generator_shield_sg3n-b02'):
            qs.append({'op': 'client_count', 'profile': doc, 'loot': loot})
            qs.append({'op': 'free_items', 'profile': doc, 'loot': loot})
            qs.append({'op': 'spare_ships', 'profile': doc, 'loot': loot})
        qs.append({'op': 'client_ok', 'profile': doc, 'loots': client_loots})
        for iid in (10, 11, 12, 99):
            qs.append({'op': 'item_level', 'profile': doc, 'iid': iid})
        for tid, drone in ((10, False), (11, False), (11, True)):
            qs.append({'op': 'busy', 'profile': doc, 'tid': tid, 'drone': drone})
        qs.append({'op': 'shield', 'profile': doc})
    for loot, level, kind in ((laser, 0, 'LASER_DAMAGE_UPGRADE'),
                              (laser, 3, 'LASER_DAMAGE_UPGRADE'),
                              (laser, 3, 'GENERATOR_SHIELD_UPGRADE')):
        qs.append({'op': 'max_level', 'profile': {}, 'loot': loot})
        qs.append({'op': 'factor', 'profile': {}, 'loot': loot, 'level': level, 'kind': kind})
        qs.append({'op': 'badge', 'profile': {}, 'loot': loot, 'level': level})
    for loot in ('equipment_generator_shield_sg3n-b02', 'drone_flax', 'no_such_loot'):
        qs.append({'op': 'max_level', 'profile': {}, 'loot': loot})
        qs.append({'op': 'badge', 'profile': {}, 'loot': loot, 'level': 2})
    return qs


def mask(x):
    """The account history's stamps are the current time: compared as a placeholder."""
    if isinstance(x, dict):
        return {k: ('<stamp>' if k == 'insertDate' else mask(v)) for k, v in x.items()}
    if isinstance(x, list):
        return [mask(v) for v in x]
    return x


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('openorbit')
    ap.add_argument('--keep')
    a = ap.parse_args()
    oo = os.path.abspath(a.openorbit)
    qs = queries(oo)
    items = json.load(open(os.path.join(oo, 'server', 'data', 'items.json')))
    ore0 = items['ores']['kinds']['0']
    for doc in profiles(ore0):
        for loot in ('currency_credits', 'resource_collectable_unstable-shard',
                     'equipment_weapon_laser_lf-3'):
            qs.append({'op': 'item_id', 'profile': doc, 'loot': loot})
        qs.append({'op': 'inv_item', 'profile': doc, 'iid': 10,
                   'loot': 'equipment_weapon_laser_lf-3', 'amount': 1, 'hangar': 0})
        qs.append({'op': 'inv_item', 'profile': doc, 'iid': 10,
                   'loot': 'equipment_weapon_laser_lf-3', 'amount': 2, 'hangar': 5, 'level': 7})
        qs.append({'op': 'inv_item', 'profile': doc, 'iid': 99,
                   'loot': 'resource_collectable_unstable-shard', 'amount': 3, 'hangar': 0})
        qs.append({'op': 'drone_msgs', 'profile': doc})
        qs.append({'op': 'count_msgs', 'profile': doc})
        qs.append({'op': 'discount', 'profile': doc, 'now': 1000000.0})
        if '1' in doc.get('ships', {}):
            qs.append({'op': 'drone_item', 'profile': doc,
                       'drone': {'uid': 9, 'lootId': 'drone_flax', 'level': 2}})
    items = json.load(open(os.path.join(oo, 'server', 'data', 'items.json')))
    ore0 = items['ores']['kinds']['0']
    pet = items['pet']
    gear0 = next(iter(pet['gears']))
    protocol0 = next(iter(pet['protocols']))
    price_loots = ['drone_flax', 'drone_iris', gear0, protocol0, 'resource_pet-fuel',
                   'ammunition_rocketlauncher_ubr-100', 'equipment_extra_cpu_jp-01',
                   'ship_goliath', pet['hp_upgrade']['loot'], 'nope']
    for doc in profiles(ore0):
        for loot in price_loots:
            for level in (1, 3):
                qs.append({'op': 'price', 'profile': doc, 'loot': loot, 'level': level})
            qs.append({'op': 'buy_price', 'profile': doc, 'loot': loot,
                       'level': 1, 'now': 1000000.0})
    menu = {
        'buy_drone_flax': {'counterValue': 2, 'activatable': True},
        'buy_ammunition_rocketlauncher_ubr-100': {
            'counterValue': 3, 'activatable': False,
            'toolTipSlotBar': {'commandList': [{'baseKey': 'ttip_other'}]},
            'toolTipItemBar': {'commandList': []},
        },
        'not_buy': {'counterValue': 1},
    }
    hangar_doc = json.loads(json.dumps(profiles(ore0)[1]))
    hangar_doc['items'] = {'10': 'equipment_weapon_laser_lf-3',
                           '20': 'equipment_shipupgrade_dmg-x1',
                           '30': gear0, '40': 'drone_designs_havoc'}
    hangar_doc['upgrade_level'] = {'10': 3}
    hangar_doc['item_level'] = {'30': 2}
    hangar_doc['unstable'] = {'20': {'attribute': [['damage', 0.05]],
                                     'ships': ['ship_goliath'], 'right': 10}}
    hangar_doc['ships'] = {'1': {'lootId': 'ship_goliath', 'active_config': '1',
                                 'hangarId': 1, 'configs': {}}}
    hangar_doc['active_ship'] = '1'
    for iid, loot in ((10, 'equipment_weapon_laser_lf-3'),
                      (20, 'equipment_shipupgrade_dmg-x1'),
                      (30, gear0), (40, 'drone_designs_havoc'),
                      (50, 'resource_collectable_unstable-shard')):
        for level in (None, 4):
            qs.append({'op': 'hangar_item', 'profile': hangar_doc, 'iid': iid,
                       'loot': loot, 'count': 1, 'hangar': 0, 'level': level, 'seed': 42})
    for doc in profiles(ore0):
        qs.append({'op': 'quick_buy_msgs', 'profile': doc, 'menu': menu, 'now': 1000000.0})
        qs.append({'op': 'login_msgs', 'profile': doc, 'menu': menu, 'now': 1000000.0})
        qs.append({'op': 'money_msgs', 'profile': doc})
        qs.append({'op': 'ship_count_msgs', 'profile': doc,
                   'loots': ['ship_goliath', 'ship_liberator', 'nope']})
        qs.append({'op': 'ore_pack', 'profile': doc, 'types': [0, 1, 4, 99], 'seed': 42})
        qs.append({'op': 'drone_views', 'profile': doc})
        qs.append({'op': 'inventory_items', 'profile': doc, 'seed': 42})
        if '1' in doc.get('ships', {}):
            qs.append({'op': 'designs', 'profile': doc})
    pet_doc = {
        'pilot': {'userId': 7},
        'pet': {'name': 'Rex', 'level': 5, 'ep': 1000, 'hp': 30000, 'fuel': 500,
                'slot': {'lasers': 2, 'generators': 2, 'gears': 1,
                         'protocols': 1, 'heat': 0},
                'hp_upgrade': 1, 'heat': 0.0, 'heat_time': 1000000.0},
        'items': {'1': 'equipment_weapon_laser_lf-3', '2': protocol0},
        'ships': {'1': {'lootId': 'ship_goliath', 'active_config': '1', 'hangarId': 1,
                        'configs': {},
                        'pet_config': {'1': {'lasers': [1], 'generators': [],
                                             'gears': [], 'protocols': [2],
                                             'visual': [], 'heat': []}}}},
        'active_ship': '1', 'item_level': {'2': 1},
        'ship': {'cargoSpaceMax': 1500}, 'item_id': {},
        'drones': [], 'formations': [], 'ores': [], 'ammunition': {},
        'other_items': {}, 'technology': {}, 'equipment': {},
    }
    for doc in (pet_doc, profiles(ore0)[0]):
        qs.append({'op': 'pet_view', 'profile': doc, 'now': 1000000.0})
    for doc in (pet_doc, profiles(ore0)[0], profiles(ore0)[1], profiles(ore0)[2]):
        qs.append({'op': 'ships_cmd', 'profile': doc, 'now': 1000000.0, 'seed': 42})
    tech0 = next(iter(items['technology']['items']))
    update_doc = json.loads(json.dumps(profiles(ore0)[6]))
    update_doc['pilot'].update({'credits': 5000, 'uridium': 100})
    update_doc['ammunition'] = {'ammunition_rocketlauncher_ubr-100': 3}
    update_doc['technology'] = {tech0: 2}
    update_doc['other_items'] = {'resource_collectable_unstable-shard': 4}
    update_doc['items'] = {'10': 'equipment_weapon_laser_lf-3'}
    update_doc['position'] = {'mapId': 1}
    update_doc['selected'] = {}
    update_doc['pet'] = {'name': 'Rex', 'level': 5, 'ep': 1000, 'hp': 30000,
                         'fuel': 500, 'slot': {}, 'hp_upgrade': 0, 'heat': 0.0,
                         'heat_time': 1000000.0, 'destroyed': False}
    update_menu = {
        'ammunition_rocketlauncher_ubr-100': {
            'counterValue': 0, 'visible': False,
            'toolTipSlotBar': {'commandList': [
                {'wildCardReplacements': [{'wildcard': '%COUNT%', 'replacement': '0'}]}]},
            'toolTipItemBar': {'commandList': []},
        },
        tech0: {'counterValue': 0, 'visible': False},
    }
    update_loots = ['currency_credits', ore0, 'ship_goliath',
                    'equipment_weapon_laser_lf-3', 'resource_collectable_unstable-shard',
                    'ammunition_rocketlauncher_ubr-100', tech0]
    qs.append({'op': 'update_msgs', 'profile': update_doc, 'menu': update_menu,
               'loots': update_loots, 'removed': [99], 'now': 1000000.0, 'seed': 42})
    fav_doc = json.loads(json.dumps(profiles(ore0)[1]))
    qs.append({'op': 'favourite', 'profile': fav_doc, 'f': {'shipId': 1, 'favourite': True},
               'now': 1000000.0, 'seed': 42})
    qs.append({'op': 'favourite', 'profile': fav_doc, 'f': {'shipId': 99, 'favourite': True},
               'now': 1000000.0, 'seed': 42})
    limit_doc = json.loads(json.dumps(profiles(ore0)[1]))
    limit_doc['ships'] = {str(i): {'lootId': 'ship_goliath', 'hangarId': i,
                                   'configs': {}, 'favorite': True}
                          for i in range(1, 12)}
    limit_doc['active_ship'] = '1'
    qs.append({'op': 'favourite', 'profile': limit_doc, 'f': {'shipId': 1, 'favourite': True},
               'now': 1000000.0, 'seed': 42})
    qs.append({'op': 'favourite', 'profile': limit_doc, 'f': {'shipId': 12, 'favourite': True},
               'now': 1000000.0, 'seed': 42})
    ou_doc = json.loads(json.dumps(pet_doc))
    designs = list(items.get('designs', {}))
    if designs:
        ou_doc['ships']['1']['designs'] = designs[:1]
    forms = [f for f in items['formations'] if f != 'drone_formation_default']
    ou_doc['formations'] = forms[:1]
    ou_doc['unique_packages'] = []
    content_loots = ([k for k in items['payment_packages'] if not k.startswith('_')][:8]
                     + list(items['ships'])[:5] + designs[:3]
                     + list(pet['gears'])[:2] + list(pet['protocols'])[:2]
                     + list(pet['designs'])[:2]
                     + list(items['drones'])[:3] + forms[:3]
                     + list(items['boosters']['kinds'])[:3]
                     + list(items['technology']['items'])[:2]
                     + [pet['loot'], pet['hp_upgrade']['loot'], 'resource_logfile',
                        'resource_pet-fuel', 'equipment_extra_cpu_rd-x', 'nope']
                     + list(items['ores']['kinds'].values())[:2]
                     + list(items['drone_designs'])[:2])
    for loot in content_loots:
        qs.append({'op': 'contents', 'profile': ou_doc, 'loot': loot, 'amount': 2})
        qs.append({'op': 'owned_unique', 'profile': ou_doc, 'loot': loot})
        if loot in items['drones']:
            qs.append({'op': 'drone_slots', 'profile': ou_doc, 'loot': loot})
    with open(os.path.join(oo, 'server', 'data', 'event_appearances.json'),
              encoding='utf8') as fh:
        appearances = json.load(fh)
    gate_loots = (list(appearances['looks'])[:5]
                  + ['equipment_weapon_laser_lf-3', pet['hp_upgrade']['loot'],
                     'resource_pet-fuel', 'nope'])
    for loot in gate_loots:
        qs.append({'op': 'gate_ok', 'profile': {}, 'loot': loot})
    with open(os.path.join(oo, 'server', 'data', 'defaults', 'responses.json'),
              encoding='utf8') as fh:
        responses = json.load(fh)
    categories = sorted({m['category'] for e in responses.get('ShopItemListRequest', [])
                         for m in e['response'] if m.get('_m') == 'ShopItemListCommand'})
    for cat in categories:
        qs.append({'op': 'shop_list', 'profile': pet_doc, 'category': cat, 'now': 1000000.0})
    stats_doc = dict(pet_doc, position={'mapId': 1})
    qs.append({'op': 'stats', 'profile': stats_doc, 'now': 1000000.0, 'seed': 42})
    qs.append({'op': 'mods', 'profile': stats_doc, 'now': 1000000.0, 'seed': 42})
    for doc in profiles(ore0):
        if str(doc.get('active_ship')) not in doc.get('ships', {}):
            continue
        d = json.loads(json.dumps(doc))
        d.setdefault('position', {'mapId': 1})
        for sid, s in d.get('ships', {}).items():
            s.setdefault('active_config', '1')
            s.setdefault('configs', {})
            s.setdefault('hangarId', int(sid) if sid.isdigit() else 0)
        qs.append({'op': 'stats', 'profile': d, 'now': 1000000.0, 'seed': 42})
        qs.append({'op': 'mods', 'profile': d, 'now': 1000000.0, 'seed': 42})
        qs.append({'op': 'equipment_cmd', 'profile': d, 'now': 1000000.0, 'seed': 42})
        qs.append({'op': 'detail_cmd', 'profile': d, 'now': 1000000.0, 'seed': 42})
        for sid in d.get('ships', {}):
            qs.append({'op': 'detail_cmd', 'profile': d, 'sid': sid, 'now': 1000000.0, 'seed': 42})
    needs = [
        {'currency_credits': 10},
        {'currency_credits': 1000},
        {'currency_uridium': 5},
        {ore0: 2},
        {'ammunition_rocketlauncher_ubr-100': 1},
        {'tech_test': 1},
        {'resource_collectable_unstable-shard': 2},
        {'equipment_weapon_laser_lf-3': 1},
        {'ship_goliath': 1},
        {'resource_collectable_unstable-shard': 1, 'equipment_weapon_laser_lf-3': 1},
    ]
    for doc in profiles(ore0):
        for need in needs:
            qs.append({'op': 'spend', 'profile': doc, 'need': need,
                       'reason': 'buy_SPECIAL', 'detail': 'test'})
    tmp = a.keep or tempfile.mkdtemp(prefix='inventory_diff_')
    os.makedirs(tmp, exist_ok=True)
    qf = os.path.join(tmp, 'queries.json')
    json.dump(qs, open(qf, 'w'))
    py = run([sys.executable, '-I', os.path.join(HERE, 'oracle.py'), oo, qf],
             os.path.join(tmp, 'python.json'))
    rs = run(['cargo', 'run', '--quiet', '-p', 'lo-testkit', '--example', 'inventory_query', '--',
              os.path.join(ROOT, 'data'), qf], os.path.join(tmp, 'rust.json'))
    py, rs = mask(py), mask(rs)
    if len(py) != len(rs):
        raise SystemExit('answer count: Python %d, Rust %d' % (len(py), len(rs)))
    bad = []
    for i, q in enumerate(qs):
        diff(py[i], rs[i], '%s@%d' % (q['op'], i), bad)
    total = sum(leaves(p) for p in py)
    print('%d queries: %d values compared, %d differences' % (len(qs), total, len(bad)))
    for entry in bad[:40]:
        print('  %s: %s' % (entry[0], ' / '.join(repr(plain(v)) for v in entry[1:])))
    if bad:
        print('answers kept in %s' % tmp)
        sys.exit(1)


if __name__ == '__main__':
    main()
