"""Writes crates/lo-game/tests/fixtures/auction_settle.json from OpenOrbit's auction.py: the end of a period
(settle: won, lost, already owned, removed lot, outbid) and the panel's auto bids and end alarms (auto).

Usage: python3 -I gen_settle.py <OpenOrbit checkout> <LibreOrbit root>
"""
import copy, json, os, sys

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import settings as SET  # noqa: E402
SET.configure(path=False)
import auction as A  # noqa: E402

NOW = 1_790_000_000.0
# the single-player server: no other players' bids (community.py's profiles)
A.bids = lambda lot, end, skip=None: []


class Lock:
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


class Prof:
    def __init__(self, d):
        self.d = d
        self.lock = Lock()
        self.user_id = 42
        self.dirty = False
        self.gains = []

    def gain(self, **kw):
        self.gains.append(['credits', kw['credits']])


class M:
    def __init__(self, owned):
        self.is_owned = owned
        self.rewards = []

    def owned_unique(self, loot):
        return self.is_owned

    def drone_room(self, loot):
        return True

    def drone_price(self, loot):
        return ('credits', 0)

    def reward(self, loot, n):
        self.rewards.append([loot, n])
        return [['Reward', {'loot': loot, 'n': n}]]

    def money_msgs(self):
        return [['Money', {}]]


class Mailer:
    def add(self, kind, a, b, sender='', extra=None):
        return {'extra': extra}

    def notify(self, rec):
        return ['Mail', rec['extra']]


def clean_events(d):
    for e in d.get('auction', {}).get('events', []):
        e['time'] = int(NOW)


def run_settle(case):
    prof = Prof({'pilot': {'userName': 'Tester', 'userId': 42}, 'auction': copy.deepcopy(case['auction'])})
    log = []
    a = A.Auction(prof, log.append)
    a.m = M(case['owned'])
    a.mailer = Mailer()
    A.rival_level = lambda: case['level']
    msgs = a.settle(NOW)
    clean_events(prof.d)
    return {'messages': msgs, 'gains': prof.gains, 'log': log, 'after': prof.d['auction']}


def run_auto(case):
    prof = Prof({'pilot': {'userName': 'Tester', 'userId': 42}, 'auction': copy.deepcopy(case['auction'])})
    log = []
    a = A.Auction(prof, log.append)
    a.m = M(case['owned'])
    a.mailer = Mailer()
    A.rival_level = lambda: case['level']
    msgs = a.auto(NOW)
    clean_events(prof.d)
    return {'messages': msgs, 'log': log, 'after': prof.d['auction']}


def bid(bid, end, time):
    return {'bid': bid, 'end_time': end, 'time': time}


HOUR = 'hour|ammunition_laser_mcb-25'
SHIP = 'hour|ship_vengeance'
DAY = 'day|module_hulm-1'
end_hour = A.period_end('hour', NOW)
end_day = A.period_end('day', NOW)

settle = [
    {'name': 'won-hour', 'level': 0, 'owned': False,
     'auction': {'bids': {HOUR: bid(30000, int(NOW) - 10, int(NOW) - 1000)},
                 'history': [], 'confirm_mail': True, 'auto': {}, 'alarms': {}, 'events': []}},
    {'name': 'lost-hour-rival', 'level': 4, 'owned': False,
     'auction': {'bids': {HOUR: bid(10000, int(NOW) - 10, int(NOW) - 1000)},
                 'history': [], 'confirm_mail': True, 'auto': {}, 'alarms': {}, 'events': []}},
    {'name': 'won-day-no-mail', 'level': 0, 'owned': False,
     'auction': {'bids': {DAY: bid(250000, int(NOW) - 10, int(NOW) - 1000)},
                 'history': [], 'confirm_mail': False, 'auto': {}, 'alarms': {}, 'events': []}},
    {'name': 'already-owned', 'level': 0, 'owned': True,
     'auction': {'bids': {SHIP: bid(30000, int(NOW) - 10, int(NOW) - 1000)},
                 'history': [], 'confirm_mail': True, 'auto': {}, 'alarms': {}, 'events': []}},
    {'name': 'lot-removed', 'level': 0, 'owned': False,
     'auction': {'bids': {'hour|not_a_lot': bid(5000, int(NOW) - 10, int(NOW) - 1000)},
                 'history': [], 'confirm_mail': True, 'auto': {}, 'alarms': {}, 'events': []}},
    {'name': 'outbid-running', 'level': 4, 'owned': False,
     'auction': {'bids': {HOUR: bid(10000, int(end_hour), int(NOW) - 2000)},
                 'history': [], 'confirm_mail': True,
                 'auto': {HOUR: {'maximum': 50000, 'reported': 0}},
                 'alarms': {HOUR: {'when_outbid': True, 'min': 0, 'last': 0}},
                 'events': []}},
]

auto = [
    {'name': 'ending-alarm', 'level': 0, 'owned': False,
     'auction': {'bids': {}, 'history': [], 'confirm_mail': True, 'auto': {},
                 'alarms': {HOUR: {'when_outbid': False, 'min': 30, 'last': 0}}, 'events': []}},
    {'name': 'ending-alarm-already-sent', 'level': 0, 'owned': False,
     'auction': {'bids': {}, 'history': [], 'confirm_mail': True, 'auto': {},
                 'alarms': {HOUR: {'when_outbid': False, 'min': 30, 'last': int(end_hour)}}, 'events': []}},
    {'name': 'auto-limit', 'level': 0, 'owned': False,
     'auction': {'bids': {}, 'history': [], 'confirm_mail': True,
                 'auto': {HOUR: {'maximum': 5000, 'reported': 0}}, 'alarms': {}, 'events': []}},
    {'name': 'auto-limit-already-reported', 'level': 0, 'owned': False,
     'auction': {'bids': {}, 'history': [], 'confirm_mail': True,
                 'auto': {HOUR: {'maximum': 5000, 'reported': int(end_hour)}}, 'alarms': {}, 'events': []}},
    {'name': 'auto-owned-no-bid', 'level': 0, 'owned': True,
     'auction': {'bids': {}, 'history': [], 'confirm_mail': True,
                 'auto': {SHIP: {'maximum': 50000, 'reported': 0}}, 'alarms': {}, 'events': []}},
    {'name': 'auto-already-leading', 'level': 0, 'owned': False,
     'auction': {'bids': {HOUR: bid(100000, int(end_hour), int(NOW) - 60)},
                 'history': [], 'confirm_mail': True,
                 'auto': {HOUR: {'maximum': 500000, 'reported': 0}}, 'alarms': {}, 'events': []}},
]

out = {'now': NOW,
       'settle': [dict(c, **run_settle(c)) for c in settle],
       'auto': [dict(c, **run_auto(c)) for c in auto]}
path = os.path.join(root, 'crates', 'lo-game', 'tests', 'fixtures', 'auction_settle.json')
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path, len(settle), 'settle', len(auto), 'auto')
