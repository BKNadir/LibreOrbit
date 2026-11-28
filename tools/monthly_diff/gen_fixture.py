"""Writes crates/lo-game/tests/fixtures/monthly_rankings.json from OpenOrbit's monthly_rankings.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import contextlib, json, os, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import monthly_rankings as MR  # noqa: E402


class P:
    def __init__(self, d):
        self.d = d
        self.lock = contextlib.nullcontext()
        self.dirty = False
        self.gains = []

    def gain(self, **kw):
        self.gains.append(kw)
        for k, v in kw.items():
            if k == 'reason':
                continue
            field = {'honor': 'honourPoints'}.get(k, k)
            p = self.d.setdefault('pilot', {})
            p[field] = p.get(field, 0) + v
        self.dirty = True
        return {}


class Shop:
    def reward(self, loot, n):
        return [('LegacyModule', {'message': 'REWARD|%s|%d' % (loot, n)})]


now = time.time()
cur = MR.month(now)
p = P({'pilot': {'userName': 'Tester'}})
for v in (100, 300, 200, 50):
    MR.record(p, 'astral', v, now)
MR.record(p, 'ebl', 7, now)
rec = json.loads(json.dumps(p.d['monthly']))
rows_a = MR.rows(p, 'astral')
rows_e = MR.rows(p, 'ebl')
tbl_a = MR.table(p, 'astral')
title_cases = []
for mode, key, default in (('astral', cur, 't_astral'), ('ebl', cur, 't_ebl')):
    title_cases.append({'mode': mode, 'key': key, 'default': default,
                        'expected': MR.title_for(mode, key, default)})

old = '2025-01'
p2 = P({'pilot': {'userName': 'Tester'}, 'monthly': {
    'astral': {'month': {'key': old, 'best': 900, 'runs': [300, 300, 300]}},
    'ebl': {'month': {'key': old, 'best': 12}}}})
logs = []
mr = MR.MonthlyRankings(p2, Shop(), log=logs.append)
msgs = mr.login_msgs()
out = {
    'now': now, 'cur': cur, 'record': rec,
    'rows_astral': rows_a, 'rows_ebl': rows_e,
    'table_astral': {'top': tbl_a[0], 'me': tbl_a[1]},
    'titles': title_cases,
    'settle': {'msgs': json.loads(json.dumps(msgs)), 'logs': logs,
               'gains': [{k: v for k, v in g.items() if k != 'reason'} for g in p2.gains], 'monthly': p2.d.get('monthly', {}),
               'pilot': p2.d.get('pilot', {})},
}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'monthly_rankings.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path)
