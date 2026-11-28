"""Writes crates/lo-chat/tests/fixtures/chat.json from OpenOrbit's chat.py: two clients, the handshake, the
registrations, the authentication, a room message and a whisper, as normalized frames.

Usage: python3 -I gen_fixture.py <OpenOrbit checkout> <LibreOrbit root>
"""
import json, os, socket, struct, sys, time

oo, root = (os.path.abspath(a) for a in sys.argv[1:3])
sys.path.insert(0, os.path.join(oo, 'server'))
os.chdir(os.path.join(oo, 'server'))
import chat as C  # noqa: E402

logs = []
srv = C.Chat(log=logs.append, port=0)
port = srv.start()

UA = {'userId': 'Alice', 'id': '1', 'globalId': '1', 'role': 'chatter', 'clanTag': '', 'factionId': '1', 'instanceId': '1'}
UB = {'userId': 'Bob', 'id': '2', 'globalId': '2', 'role': 'chatter', 'clanTag': '', 'factionId': '1', 'instanceId': '1'}
ROOMS = [('global', 'global', 'local')]


def read_frame(s):
    head = b''
    while len(head) < 5:
        b = s.recv(5 - len(head))
        if not b:
            return None
        head += b
    n = struct.unpack('>i', head[1:5])[0]
    body = b''
    while len(body) < n:
        b = s.recv(n - len(body))
        if not b:
            return None
        body += b
    if head[0] == C.P_JSON:
        return head[0], json.loads(body.decode('utf8'))
    return head[0], body


def drain(s, wait=0.25):
    out = []
    s.settimeout(wait)
    while True:
        try:
            f = read_frame(s)
        except socket.timeout:
            break
        if f is None:
            break
        if f[0] in (C.P_INTRO, C.P_PING):
            continue
        out.append(f[1])
    return out


class Client:
    def __init__(self):
        self.s = socket.create_connection(('127.0.0.1', port))
        self.ep = None
        self.s.settimeout(0.25)
        read_frame(self.s)                                   # the introduction

    def send(self, o, handshake=False):
        data = C.client_frame(o)
        self.s.sendall((C.HANDSHAKE + data) if handshake else data)

    def init(self):
        self.send({'t': C.T_INIT, 'requestId': 1}, handshake=True)
        for f in drain(self.s):
            if f.get('t') == C.T_INIT:
                self.ep = f['endpointObject']['endpoint']
        return self.ep

    def register(self, path, rid):
        self.send({'t': C.T_REGISTER, 'path': path, 'handlerType': 'Message', 'requestId': rid})


a, b = Client(), Client()
epa, epb = a.init(), b.init()
a.register('/endpoint/%s/serverStatus/' % epa, 2)
b.register('/endpoint/%s/serverStatus/' % epb, 2)
a.register('/whisper/1_Alice/', 4)
time.sleep(0.2)
steps = []
steps.append({'step': 'register', 'a': drain(a.s), 'b': drain(b.s)})
srv.authenticate(epa, UA, ROOMS)
steps.append({'step': 'authA', 'a': drain(a.s), 'b': drain(b.s)})
srv.authenticate(epb, UB, ROOMS)
steps.append({'step': 'authB', 'a': drain(a.s), 'b': drain(b.s)})
a.register('/room/global/local/', 3)
b.register('/room/global/local/', 3)
time.sleep(0.2)
steps.append({'step': 'rooms', 'a': drain(a.s), 'b': drain(b.s)})
a.send({'t': C.T_MESSAGE, 'path': '/room/global/local/', 'data': {'msg': 'hello'}, 'requestId': 10})
time.sleep(0.2)
steps.append({'step': 'message', 'a': drain(a.s), 'b': drain(b.s)})
b.send({'t': C.T_MESSAGE, 'path': '/whisper/1_Alice/', 'data': {'msg': 'psst'}, 'requestId': 11})
time.sleep(0.2)
steps.append({'step': 'whisper', 'a': drain(a.s), 'b': drain(b.s)})


def norm(v, ep):
    if isinstance(v, str):
        return v.replace(ep, 'EP').replace(epa, 'EP').replace(epb, 'EP')
    if isinstance(v, list):
        return [norm(x, ep) for x in v]
    if isinstance(v, dict):
        out = {}
        for k, x in v.items():
            if k == 'sentAt':
                out[k] = '0'
            else:
                out[k] = norm(x, ep)
        return out
    return v


for st in steps:
    st['a'] = [norm(x, epa) for x in st['a']]
    st['b'] = [norm(x, epb) for x in st['b']]
srv.stop()
out = {'steps': steps}
path = os.path.join(root, 'crates', 'lo-chat', 'tests', 'fixtures', 'chat.json')
os.makedirs(os.path.dirname(path), exist_ok=True)
with open(path, 'w', encoding='utf8', newline='\n') as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print('wrote', path, [len(st['a']) + len(st['b']) for st in steps])
