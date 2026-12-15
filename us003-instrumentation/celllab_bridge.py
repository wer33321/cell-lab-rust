"""US-003: instrumentation bridge for the original Cell Lab running in WSA.

Structured state channel: `uiautomator dump` exposes the game's live sample
info (substrate age, cell count, food mass) refreshed every sim tick by
PlayActivity's CellWorld callback (decompiled PlayActivity ~L925-955), with
no screenshots involved. Find the node text by keyword and parse numbers.

Read-only + control interface; it never patches or injects code into the app,
so it cannot silently alter the behaviour being measured beyond the app's own
built-in, user-visible instrumentation (the stats CSV logger and intent
extras), both of which are part of the shipped product (decompiled evidence:
PlayActivity L145-L169, f.txt L200-L216).

Channels (all CONFIRMED against the decompiled apk by US-002):
  1. Launch/control   : adb am start PlayActivity with extras
                        maxCells:int  maxFoods:int  radius:double
  2. Progression      : adb input tap / swipe / keyevent (in-app pause,
                        fast-forward, genome editor)
  3. Structured state : the game's built-in log_stats CSV logger, when enabled
                        in Settings, writes <external>/Android/data/
                        com.saterskog.cell_lab/files/statsN.csv with
                        header: time, food mass, number of cell splits,
                        number of cell deaths, r<g>b<gen> x27
  4. Visual frame     : adb screencap (fallback observation only)

Limitations (documented per acceptance criterion 8):
  - No root (su absent), package not debuggable (ro.debuggable=0, run-as
    refused), Magisk not active in this WSA image => no runtime memory
    injection (Frida), no direct reads of /data/data internal state.
  - Per-cell positions/velocities/signals are NOT externally visible; the
    only per-entity structured data the app exports is the CSV logger above.

Usage:
  python celllab_bridge.py connect
  python celllab_bridge.py start [--cells N] [--food N] [--radius D]
  python celllab_bridge.py stop
  python celllab_bridge.py tap X Y
  python celllab_bridge.py key KEYCODE
  python celllab_bridge.py poll [--interval SEC] [--count N] [OUTDIR]
"""
import argparse
import re
import subprocess
import sys
import time
from pathlib import Path

ADB = r"C:\Users\lenny\.rea-tools\platform-tools\adb.exe"
WSA_SERIAL = "127.0.0.1:58526"
PKG = "com.saterskog.cell_lab"


def adb(*args, check=True, timeout=30):
    cmd = [ADB, "-s", WSA_SERIAL, *args]
    # explicit UTF-8: the Windows locale default (cp1252) mojibakes the
    # uiautomator XML and breaks text comparisons (e.g. the "…" placeholder)
    p = subprocess.run(cmd, capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=timeout)
    if check and p.returncode != 0:
        raise RuntimeError(f"adb {args} failed: {p.stderr.strip() or p.stdout.strip()}")
    return p.stdout


def connect():
    out = adb("connect", WSA_SERIAL, check=False)
    if "connected" not in out and "already connected" not in out:
        raise RuntimeError(f"cannot reach WSA adb: {out}")
    devices = adb("devices")
    if not any(WSA_SERIAL in line and "device" in line for line in devices.splitlines()):
        raise RuntimeError(f"device not listed: {devices}")
    print(f"connected: {WSA_SERIAL}")


def ensure_connected():
    out = adb("connect", WSA_SERIAL, check=False)
    if "connected" not in out and "already connected" not in out:
        connect()


def start(cells=None, food=None, radius=None):
    """Launch a controlled Quick-Sandbox experiment (shipped intent contract)."""
    args = ["shell", "am", "start", "-n", f"{PKG}/.PlayActivity",
            "--ez", "experimentOnChallenge", "false"]
    if cells is not None:
        args += ["--ei", "maxCells", str(cells)]
    if food is not None:
        args += ["--ei", "maxFoods", str(food)]
    if radius is not None:
        args += ["--ed", "radius", str(radius)]
    print(adb(*args).strip() or "started")


def stop():
    print(adb("shell", "am", "force-stop", PKG).strip() or "stopped")


def tap(x, y):
    print(adb("shell", "input", "tap", str(x), str(y)).strip() or f"tap {x},{y}")


def key(keycode):
    print(adb("shell", "input", "keyevent", str(keycode)).strip() or f"key {keycode}")


UI_XML_DEVICE = "/sdcard/us003_ui.xml"


def ui_dump():
    """Structured UI hierarchy dump (node text + bounds), no screenshot."""
    adb("shell", "uiautomator", "dump", UI_XML_DEVICE, check=False)
    return adb("shell", "cat", UI_XML_DEVICE)


def read_state():
    """Parse the game's live sample-info text out of the UI hierarchy.

    Returns dict {age_h, cells, food_mass} or None when the sample-info
    node is not on screen (e.g. microscope/genome tab open)."""
    xml = ui_dump()
    m = re.search(
        r"Substrate age: ([\d.,]+) h\.&#10;Number of cells: (\d+)&#10;Amount of food: ([\d.,]+)",
        xml,
    )
    if not m:
        return None
    num = lambda s: float(s.replace(",", "."))
    return {"age_h": num(m.group(1)), "cells": int(m.group(2)), "food_mass": num(m.group(3))}


def observe(interval=1.0, count=60):
    """Collect a structured time-series of live simulation aggregates."""
    import json

    series = []
    for _ in range(count):
        st = read_state()
        series.append({"t_wall": time.time(), **st} if st else {"t_wall": time.time(), "state": None})
        print(series[-1])
        time.sleep(interval)
    return series


def poll(interval=1.0, count=10, outdir="polls"):
    """Screenshot time-series (visual fallback channel)."""
    out = Path(outdir)
    out.mkdir(parents=True, exist_ok=True)
    for i in range(count):
        ts = time.strftime("%Y%m%d-%H%M%S")
        path = out / f"frame-{i:03d}-{ts}.png"
        with open(path, "wb") as fh:
            r = subprocess.run([ADB, "-s", WSA_SERIAL, "exec-out", "screencap", "-p"],
                               capture_output=True, timeout=30)
            fh.write(r.stdout)
        print(f"{path} ({len(r.stdout)} bytes)")
        time.sleep(interval)


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("connect")
    s = sub.add_parser("start")
    s.add_argument("--cells", type=int)
    s.add_argument("--food", type=int)
    s.add_argument("--radius", type=float)
    sub.add_parser("stop")
    t = sub.add_parser("tap")
    t.add_argument("x", type=int)
    t.add_argument("y", type=int)
    k = sub.add_parser("key")
    k.add_argument("keycode")
    p = sub.add_parser("poll")
    p.add_argument("--interval", type=float, default=1.0)
    p.add_argument("--count", type=int, default=10)
    p.add_argument("outdir", nargs="?", default="polls")
    sub.add_parser("state")
    o = sub.add_parser("observe")
    o.add_argument("--interval", type=float, default=1.0)
    o.add_argument("--count", type=int, default=60)
    o.add_argument("--csv", default=None, help="write JSON series to this file")
    a = ap.parse_args()
    if a.cmd != "connect":
        ensure_connected()
    if a.cmd == "connect":
        connect()
    elif a.cmd == "start":
        start(a.cells, a.food, a.radius)
    elif a.cmd == "stop":
        stop()
    elif a.cmd == "tap":
        tap(a.x, a.y)
    elif a.cmd == "key":
        key(a.keycode)
    elif a.cmd == "poll":
        poll(a.interval, a.count, a.outdir)
    elif a.cmd == "state":
        print(read_state())
    elif a.cmd == "observe":
        import json

        series = observe(a.interval, a.count)
        if a.csv:
            Path(a.csv).write_text(json.dumps(series, indent=1), encoding="utf-8")
            print(f"wrote {a.csv}")


if __name__ == "__main__":
    main()