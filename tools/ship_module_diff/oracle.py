"""Answers ship module queries for tools/ship_module_diff, from OpenOrbit's ship_module.py.

Usage: python3 -I oracle.py <OpenOrbit checkout> <queries.json>
"""
import json
import os
import random
import sys

OO = os.path.abspath(sys.argv[1])
sys.path.insert(0, os.path.join(OO, 'server'))
os.chdir(os.path.join(OO, 'server'))          # game_data.py reads data/ next to the modules
import ship_module as SM                       # noqa: E402

queries = json.load(open(sys.argv[2]))
out = []
for q in queries:
    op = q['op']
    if op == 'slots':
        out.append(SM.slots(q['ship']))
    elif op == 'unstable':
        out.append(SM.unstable(q['loot']))
    elif op == 'kind':
        out.append(SM.kind(q['loot']))
    elif op == 'ship_ids':
        out.append(SM.ship_ids(q['loots']))
    elif op == 'roll':
        out.append(SM.roll(q['loot'], random.Random(q['seed'])))
    else:
        raise SystemExit('unknown op %r' % op)
print(json.dumps(out, ensure_ascii=False))
