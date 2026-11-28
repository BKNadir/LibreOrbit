"""Answers P.E.T. login queries for tools/pet_diff, from OpenOrbit's pet.py.

Usage: python3 -I oracle.py <OpenOrbit checkout> <queries.json>
"""
import json
import os
import sys
import threading

OO = os.path.abspath(sys.argv[1])
sys.path.insert(0, os.path.join(OO, 'server'))
os.chdir(os.path.join(OO, 'server'))          # game_data.py reads data/ next to the modules
import pet as PETM                             # noqa: E402


class Profile:
    """What `Pet.login_msgs` reads: the document, a dirty flag, a lock and the single-player Premium rule."""
    premium = True
    active = False

    def __init__(self, d):
        self.d = d
        self.dirty = False
        self.lock = threading.Lock()


queries = json.load(open(sys.argv[2]))
out = []
for q in queries:
    doc = q.get('pet')
    p = Profile({} if doc is None else {'pet': doc})
    PETM.time.time = lambda now=q['now']: now          # pet.py imported `time`; cool() and heat_state read it
    pet = PETM.Pet(p)
    PETM.time.time = lambda now=q['now']: now          # Pet() may read the clock too
    out.append([[name, fields] for name, fields in pet.login_msgs()])
print(json.dumps(out, ensure_ascii=False))
