#!/usr/bin/env python3
"""Solo scenario over the real network: connect, fly to an alien, kill it, check the reward, jump, come back.

The server logs its aliens' positions when LO_DEBUG_NPCS is set; the script picks the nearest one, flies
there (the ship's speed from ShipInitializationCommand), attacks and checks the packets and the profile.

Usage: tools/scenario/run.py [--root .] [--port 8091]
"""
import argparse
import json
import math
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def packets(path):
    out = []
    for line in Path(path).read_text(errors="replace").splitlines():
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    return out


def probe(binary, spec, port, out, steps):
    subprocess.run(
        [binary, f"127.0.0.1:{port}", out, "--steps=" + ",".join(steps), "--spec=" + spec],
        check=True,
        timeout=300,
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    ap.add_argument("--port", type=int, default=8081)
    a = ap.parse_args()
    root = Path(a.root).resolve()
    binary = str(root / "target" / "debug" / "libreorbit")
    probe_bin = str(root / "target" / "debug" / "lo-probe")
    spec = str(root / "data" / "protocol_read.json")
    tmp = Path(tempfile.mkdtemp(prefix="lo_scenario_"))
    (tmp / "logs").mkdir()
    (tmp / "save").mkdir()
    env = dict(os.environ, LO_ROOT=str(root), LO_DEBUG_NPCS="1")
    srv = subprocess.Popen(
        [binary, "game", str(tmp / "logs"), f"--profile={tmp / 'save' / 'profile.json'}"],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=open(tmp / "srv.err", "w"),
    )
    steps_done = []
    try:
        time.sleep(3)
        # 1-4. Connection, flight, alien killed, reward. Each session draws a new world, so a hunt with no
        # alien in reach is retried on a fresh one.
        got = []
        for attempt in range(3):
            first = tmp / ("first%d.jsonl" % attempt)
            probe(
                probe_bin,
                spec,
                a.port,
                str(first),
                ["version", "login", "ready", "hunt:120", "loot:40"],
            )
            got = packets(first)
            killed = [
                p for p in got
                if p.get("name") == "ShipDestroyedCommand"
                and p["fields"].get("destroyedUserId") != 1
            ]
            if killed:
                break
        init = next(
            (p["fields"] for p in got if p.get("name") == "ShipInitializationCommand"), None
        )
        if not init:
            sys.exit("no ShipInitializationCommand")
        steps_done.append(("connexion", f"map {init['mapId']} at ({init['x']},{init['y']})"))
        moved = [p for p in got if p.get("dir") == "->" and p.get("name") == "MoveRequest"]
        if not moved:
            sys.exit("no MoveRequest")
        steps_done.append(("déplacement", f"{len(moved)} MoveRequest"))
        hits = [
            p for p in got
            if p.get("name") == "AttackHitCommand"
            and p["fields"].get("attackerId") == init["userId"]
        ]
        kills = [
            p for p in got
            if p.get("name") == "ShipDestroyedCommand"
            and p["fields"].get("destroyedUserId") != init["userId"]
        ]
        if not hits:
            sys.exit("no AttackHitCommand")
        steps_done.append(("combat", f"{len(hits)} tirs, {len(kills)} alien(s) tué(s)"))
        if not kills:
            sys.exit("no alien killed")
        time.sleep(1.5)
        prof = json.loads((tmp / "save" / "profile.json").read_text())
        pilot = prof.get("pilot", {})
        if not (pilot.get("credits") or pilot.get("uridium") or pilot.get("ep")):
            sys.exit(f"no reward in the profile: {pilot.get('credits')}")
        collected = [
            p for p in got
            if p.get("name") == "RemoveCollectableCommand"
            and p["fields"].get("collected") is True
        ]
        if not collected:
            sys.exit("nothing collected")
        steps_done.append(("collecte", f"{len(collected)} objet(s) ramassé(s)"))
        steps_done.append(
            ("butin", f"crédits {pilot.get('credits')} / uridium {pilot.get('uridium')} / ep {pilot.get('ep')}")
        )

        # 5-10. Portal, map change and back to the station.
        third = tmp / "jump.jsonl"
        probe(
            probe_bin,
            spec,
            a.port,
            str(third),
            ["version", "login", "ready", "jump", "wait:3", "exp_back", "wait:3"],
        )
        maps = [
            p["fields"]["mapId"]
            for p in packets(third)
            if p.get("name") == "ShipInitializationCommand"
        ]
        if len(maps) < 3 or len(set(maps)) < 2:
            sys.exit(f"map change failed: {maps}")
        steps_done.append(("portail", f"cartes {maps}"))
        steps_done.append(("retour station", f"carte {maps[-1]}"))

        errs = (tmp / "logs" / "gs.log").read_text(errors="replace").count("could not encode")
        if errs:
            sys.exit(f"{errs} encoding errors")
        for name, detail in steps_done:
            print(f"  {name}: {detail}")
        print("scénario réseau : ok")
    finally:
        srv.send_signal(signal.SIGTERM)
        try:
            srv.wait(timeout=5)
        except subprocess.TimeoutExpired:
            srv.kill()


if __name__ == "__main__":
    main()
