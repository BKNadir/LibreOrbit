"""Answers inventory, upgrades and skill tree queries for tools/inventory_diff, from OpenOrbit's modules.

Usage: python3 -I oracle.py <OpenOrbit checkout> <queries.json>
"""
import json
import os
import sys
import threading

OO = os.path.abspath(sys.argv[1])
sys.path.insert(0, os.path.join(OO, 'server'))
os.chdir(os.path.join(OO, 'server'))
import inventory as INV          # noqa: E402
import event_calendar as CAL     # noqa: E402
import shop as SHP               # noqa: E402
import skill_tree as SKL         # noqa: E402
import upgrades as UPG           # noqa: E402
from player_profile import Profile  # noqa: E402

DATA = os.path.join(OO, 'server', 'data')
REPLIES = json.load(open(os.path.join(DATA, 'defaults', 'responses.json'), encoding='utf8'))


def shop(p):
    return SHP.Shop(p, REPLIES, lambda *a, **k: None)


def profile(doc):
    """The document as the game methods see it, without the file migration (`Profile(d=…)` would migrate)."""
    p = object.__new__(Profile)
    p.d, p.dirty = doc, False
    p.lock = threading.Lock()
    p.menu_status_cache = {}
    p.ach = lambda *a, **k: []
    return p


queries = json.load(open(sys.argv[2]))
out = []
for q in queries:
    p = profile(q['profile'])
    op = q['op']
    if op == 'count':
        ans = INV.count(p, q['loot'])
    elif op == 'client_count':
        ans = INV.client_count(p, q['loot'])
    elif op == 'free_items':
        ans = INV.free_items(p, q['loot'])
    elif op == 'spare_ships':
        ans = INV.spare_ships(p, q['loot'])
    elif op == 'client_ok':
        ans = [INV.client_item_ok(loot) for loot in q['loots']]
    elif op == 'item_level':
        ans = UPG.item_level(p, q['iid'])
    elif op == 'max_level':
        ans = UPG.max_level(q['loot'])
    elif op == 'factor':
        ans = UPG.factor(q['loot'], q['level'], q['kind'])
    elif op == 'badge':
        ans = UPG.badge(q['loot'], q['level'])
    elif op == 'busy':
        ans = UPG.busy(p, q['tid'], q['drone'])
    elif op == 'shield':
        ans = list(SKL.shield_cmd(p))
    elif op == 'spend':
        need = {k: int(v) for k, v in (q.get('need') or {}).items()}
        ans = [INV.spend(p, need, q.get('reason', 'buy_SPECIAL'), q.get('detail', '')), p.d]
    elif op == 'item_id':
        ans = shop(p).item_id(q['loot'])
    elif op == 'inv_item':
        ans = list(shop(p).inv_item(q['iid'], q['loot'], q['amount'], q.get('hangar', 0), q.get('level')))
    elif op == 'drone_item':
        ans = list(shop(p).drone_item(q['drone']))
    elif op == 'drone_msgs':
        ans = [[n, f] for n, f in shop(p).drone_msgs()]
    elif op == 'count_msgs':
        ans = [[n, f] for n, f in shop(p).count_msgs()]
    elif op == 'discount':
        SHP.time.time = lambda now=q['now']: now
        ans = shop(p).discount()
    elif op == 'price':
        ans = shop(p).price(q['loot'], q.get('level', 1))
        ans = list(ans) if ans else None
    elif op == 'buy_price':
        SHP.time.time = lambda now=q['now']: now
        ans = shop(p).buy_price(q['loot'], q.get('level', 1))
        ans = list(ans) if ans else None
    elif op == 'quick_buy_msgs':
        p.menu_status_cache = q.get('menu') or {}
        SHP.time.time = lambda now=q['now']: now
        ans = [[n, f] for n, f in shop(p).quick_buy_msgs()]
    elif op == 'login_msgs':
        p.menu_status_cache = q.get('menu') or {}
        CAL.time.time = lambda now=q['now']: now
        SHP.time.time = lambda now=q['now']: now
        ans = [[n, f] for n, f in shop(p).login_msgs()]
    elif op == 'money_msgs':
        ans = [[n, f] for n, f in shop(p).money_msgs()]
    elif op == 'hangar_item':
        ans = shop(p).hangar_item(q['iid'], q['loot'], q['count'], q.get('hangar', 0), q.get('level'))
    elif op == 'ship_count_msgs':
        ans = [[n, f] for n, f in shop(p).ship_count_msgs(q['loots'])]
    elif op == 'ore_pack':
        ans = list(shop(p).ore_pack(q['types']))
    elif op == 'designs':
        ans = shop(p).designs()
    elif op == 'drone_views':
        ans = shop(p).drone_views()
    elif op == 'inventory_items':
        ans = shop(p).inventory_items()
    elif op == 'pet_view':
        import pet as PETM
        PETM.time.time = lambda now=q['now']: now
        ans = PETM.Pet(p).view()
    elif op == 'ships_cmd':
        import pet as PETM
        PETM.time.time = lambda now=q['now']: now
        ans = list(shop(p).ships_cmd())
    elif op == 'update_msgs':
        p.menu_status_cache = q.get('menu') or {}
        ans = [[n, f] for n, f in INV.update_msgs(shop(p), p, q['loots'], q.get('removed') or [])]
    elif op == 'favourite':
        import pet as PETM
        PETM.time.time = lambda now=q['now']: now
        ans = [[n, f] for n, f in shop(p).favourite(q['f'])]
    elif op == 'contents':
        r = shop(p).contents(q['loot'], q.get('amount', 1))
        ans = None if r is None else [[l, n] for l, n in r]
    elif op == 'owned_unique':
        ans = shop(p).owned_unique(q['loot'])
    elif op == 'drone_slots':
        ans = shop(p).drone_slots(q['loot'])
    elif op == 'gate_ok':
        ans = shop(p).gate_ok(q['loot'])
    elif op == 'shop_list':
        r = shop(p).shop_list(q['category'])
        ans = None if r is None else list(r)
    elif op == 'detail_cmd':
        import time as T
        T.time = lambda: q['now']
        r = shop(p).detail_cmd(q.get('sid'))
        ans = None if r is None else list(r)
    elif op == 'equipment_cmd':
        r = shop(p).equipment_cmd(q.get('sid'))
        ans = None if r is None else list(r)
    elif op in ('stats', 'mods'):
        import time as T
        T.time = lambda: q['now']
        if op == 'stats':
            s = shop(p).stats(q.get('sid'))
            ans = dict(display=s['display'], speed=s['speed'], shield_max=s['shield_max'],
                       absorb=s['absorb'], lasers=s['lasers'], speed_gens=s['speed_gens'],
                       shield_gens=s['shield_gens'], hp_max=s['hp_max'])
        else:
            ans = p.mods()
    else:
        raise SystemExit('unknown op %r' % op)
    out.append(ans)
print(json.dumps(out, ensure_ascii=False))
