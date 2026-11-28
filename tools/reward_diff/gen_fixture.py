"""Writes crates/lo-game/tests/fixtures/reward_renewal.json from OpenOrbit's reward_renewal.py.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
The Monthly Deluxe months and the Bonus Calendar cases (recorded year, later years, the event's own list) cover the
deterministic choices, including the event currencies of events.json.
"""
import json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))

import reward_renewal as RR  # noqa: E402

events = json.load(open(os.path.join(oo, 'server', 'data', 'events.json'), encoding='utf8'))['events']
tickets = RR.TICKETS
own_thanksgiving = tickets.get('mini_client_event', {}).get('thanksgiving')

deluxe = [{'month': m, 'rows': RR.deluxe_list(m)}
          for m in ('2026-11', '2026-12', '2027-01', '2027-06', '2029-03', '2032-11')]
mini = []


def add(event, year, own_year=None, currency=None):
    case = {'event': event, 'year': year, 'own': None, 'own_year': own_year,
            'currency': currency if currency is not None else events.get(event, {}).get('currency', [])}
    own = None
    if own_year is not None:
        own = (tickets['mini_client_event'][event], own_year)
        case['own'] = own[0]
    case['rows'] = RR.mini_list(event, year, own=own, currency=case['currency'])
    mini.append(case)


add('halloween', 2026)
add('halloween', 2027)
add('thanksgiving', 2026, own_year=RR.BASE_YEAR)
add('thanksgiving', 2027, own_year=RR.BASE_YEAR)
add('prosperous', 2026, own_year=RR.BASE_YEAR)
add('winter', 2026)
add('plutus', 2027)
add('fiesta', 2028)

out = {'deluxe': deluxe, 'mini': mini}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'reward_renewal.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path, len(deluxe), 'deluxe months,', len(mini), 'bonus calendars')
