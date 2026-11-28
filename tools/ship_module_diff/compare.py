"""Compares LibreOrbit's ship modules (crates/lo-game/src/ship_module.rs) with OpenOrbit's ship_module.py.

Both answer the same queries (oracle.py for Python, the ship_module_query example for Rust): the module slots of every
ship, whether each loot is a normal module or an unstable one and its type, the hangar tooltip's ship ids, and the rolls
of every unstable module with the same seed on both sides (lo_core::pyrandom reproduces Python's random: choice,
choices, sample, shuffle and randint). The values of a roll (attributes and ships) are therefore compared exactly.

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
SEEDS = (0, 1, 7, 42, 2026, 2 ** 40 + 7)


def run(cmd, out, cwd=ROOT):
    with open(out, 'w') as fh:
        r = subprocess.run(cmd, cwd=cwd, stdout=fh, stderr=subprocess.PIPE, text=True)
    if r.returncode:
        raise SystemExit('%s failed:\n%s' % (' '.join(cmd), r.stderr))
    return json.load(open(out), parse_float=lambda s: ('float', float(s)),
                     parse_int=lambda s: ('int', int(s)))


def plain(x):
    """The tagged numbers back to plain values."""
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('openorbit')
    ap.add_argument('--keep')
    a = ap.parse_args()
    oo = os.path.abspath(a.openorbit)
    server_data = os.path.join(oo, 'server', 'data')
    modules = json.load(open(os.path.join(server_data, 'ship_modules.json')))['modules']
    client_items = json.load(open(os.path.join(server_data, 'client_items.json')))['items']
    ships = sorted(json.load(open(os.path.join(server_data, 'items.json')))['ships'])

    qs = []
    for loot in sorted(modules):
        qs += [{'op': 'unstable', 'loot': loot}, {'op': 'kind', 'loot': loot}]
    for ship in ships:
        qs.append({'op': 'slots', 'ship': ship})
    for l in ('ship_goliath', 'ship_liberator', 'ship_plus_goliath', 'ship_admin', 'nope'):
        qs.append({'op': 'slots', 'ship': l})
    loots = [l for l in sorted(client_items) if client_items[l].get('uid') is not None][:60]
    for i in range(0, len(loots), 7):
        qs.append({'op': 'ship_ids', 'loots': loots[i:i + 7]})
    qs.append({'op': 'ship_ids', 'loots': ['ship_goliath', 'nope', 'ship_liberator', 'equipment_shipupgrade_dmg-a01']})
    unstable = [l for l in sorted(modules) if 'unstable' in modules[l]]
    for loot in unstable:
        for seed in SEEDS:
            qs.append({'op': 'roll', 'loot': loot, 'seed': seed})

    tmp = a.keep or tempfile.mkdtemp(prefix='ship_module_diff_')
    os.makedirs(tmp, exist_ok=True)
    qf = os.path.join(tmp, 'queries.json')
    json.dump(qs, open(qf, 'w'))
    py = run([sys.executable, '-I', os.path.join(HERE, 'oracle.py'), oo, qf],
             os.path.join(tmp, 'python.json'))
    rs = run(['cargo', 'run', '--quiet', '-p', 'lo-testkit', '--example', 'ship_module_query', '--',
              os.path.join(ROOT, 'data'), qf], os.path.join(tmp, 'rust.json'))
    if len(py) != len(rs):
        raise SystemExit('answer count: Python %d, Rust %d' % (len(py), len(rs)))
    bad = []
    for i, q in enumerate(qs):
        diff(py[i], rs[i], '%s@%d' % (q['op'], i), bad)
    total = sum(leaves(p) for p in py)
    print('%d queries: %d values compared, %d differences' % (len(qs), total, len(bad)))
    for path, x, y in bad[:40]:
        print('  %s: Python %r / Rust %r' % (path, plain(x), plain(y)))
    if bad:
        print('answers kept in %s' % tmp)
        sys.exit(1)


if __name__ == '__main__':
    main()
