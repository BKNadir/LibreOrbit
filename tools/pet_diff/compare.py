"""Compares LibreOrbit's P.E.T. login messages (crates/lo-game/src/pet.rs) with OpenOrbit's pet.py.

Both answer the same queries (oracle.py for Python, the pet_query example for Rust): a profile with or without a P.E.T.,
at a fixed clock, in every combination of level, HEAT amount, time since the last HEAT update and cooldown, destroyed or
not. The messages compared are `login_msgs`: the repair button and the HEAT gauge, including the cooling computed by
`cool()` during the call.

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
NOW = 1000000.0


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


def queries():
    qs = [{'op': 'login', 'pet': None, 'now': NOW}, {'op': 'login', 'pet': {}, 'now': NOW},
          {'op': 'login', 'pet': {'level': 1, 'destroyed': False}, 'now': NOW}]
    for level in (1, 2, 5, 20):
        for heat in (0.0, 74.5, 75.0, 100.0, 150.0, 300.0, 451.0):
            for lag in (0.0, 10.0, 100000.0):
                for cooldown in (None, 0.0, NOW - 100.0, NOW + 100.0):
                    for destroyed in (False, True):
                        pet = {'level': level, 'heat': heat, 'heat_time': NOW - lag, 'destroyed': destroyed}
                        if cooldown is not None:
                            pet['heat_cooldown'] = cooldown
                        qs.append({'op': 'login', 'pet': pet, 'now': NOW})
    return qs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('openorbit')
    ap.add_argument('--keep')
    a = ap.parse_args()
    oo = os.path.abspath(a.openorbit)
    qs = queries()
    tmp = a.keep or tempfile.mkdtemp(prefix='pet_diff_')
    os.makedirs(tmp, exist_ok=True)
    qf = os.path.join(tmp, 'queries.json')
    json.dump(qs, open(qf, 'w'))
    py = run([sys.executable, '-I', os.path.join(HERE, 'oracle.py'), oo, qf],
             os.path.join(tmp, 'python.json'))
    rs = run(['cargo', 'run', '--quiet', '-p', 'lo-testkit', '--example', 'pet_query', '--',
              os.path.join(ROOT, 'data'), qf], os.path.join(tmp, 'rust.json'))
    if len(py) != len(rs):
        raise SystemExit('answer count: Python %d, Rust %d' % (len(py), len(rs)))
    bad = []
    for i, q in enumerate(qs):
        diff(py[i], rs[i], 'login@%d' % i, bad)
    total = sum(leaves(p) for p in py)
    print('%d queries: %d values compared, %d differences' % (len(qs), total, len(bad)))
    for path, x, y in bad[:40]:
        print('  %s: Python %r / Rust %r' % (path, plain(x), plain(y)))
    if bad:
        print('answers kept in %s' % tmp)
        sys.exit(1)


if __name__ == '__main__':
    main()
