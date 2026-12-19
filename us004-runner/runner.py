"""US-004: high-speed batch experiment runner for the original Cell Lab (WSA).

Builds on the US-003 bridge (celllab_bridge.py). Every control it performs is
a shipped-product interface (intent extras, input events, uiautomator reads) —
nothing patches or injects code, so simulation behaviour is preserved.

Experiment lifecycle:
  start  : am start PlayActivity (Quick Sandbox contract: maxCells/maxFoods/radius)
  run    : optional entity seeding via substrate toggles
  sample : poll structured UI state (age_h, cells, food_mass) every `sample_s`
  stop   : force-stop (process death); next experiment relaunches fresh

Batch: `run-batch` executes experiments sequentially with fresh process each
time, records config + metadata + samples + health verdict into results/.

Health checks (AC 9): process liveness (`pidof`), unexpected app exit,
stalled state (state unchanged for >= 4 samples with zero cells/food),
integer sanity, incomplete runs flagged `truncated`/`process-died`.

Performance notes (AC 11/12, behaviour-preserving vs invalidating):
  SAFE    - sampling every >= sample_s (default 3 s) keeps host overhead near
            zero; uiautomator runs out-of-process and costs ~2.2 s per read
            without touching the sim thread (measured in US-003).
  SAFE    - launching straight into PlayActivity skips the main menu (shipped
            intent contract), reducing UI steps, not simulation semantics.
  SAFE    - Tier 1 harness speedups (2026-12-19): dump+cat merged into one
            adb launch with a sub-second input-invalidated cache; fixed
            settle sleeps replaced by readiness polling (worst case equals
            the old budget); the microscope tool dialog runs once per
            experiment instead of per spawn (a soundness pixel check
            re-opens the dialog if a selection was lost). Identical injected
            events and identical dumps -> identical measurements.
  INVALID - editing Environment sliders via taps would need exact knob
            geometry; used only when a test explicitly opts in.
  INVALID - any Frida/hook approach to seed RNG or read memory would alter
            the process; not used (and unavailable — no root/debuggable).
  NOTE    - the app's global RNG is time-seeded (com.saterskog.b.d extends
            java.util.Random, static instance): bit-exact trajectory replay
            is impossible without a seed hook; reproducibility here means
            identical configuration + recorded realized state.
"""
import argparse
import json
import re
import time
from pathlib import Path

import celllab_bridge as b

RESULTS = Path(__file__).parent / "results"


def app_pid():
    out = b.adb("shell", "pidof", b.PKG, check=False)
    pid = out.strip().split()[0] if out.strip() else None
    return int(pid) if pid and pid.isdigit() else None


def wake_screen():
    """KEYCODE_WAKEUP (224) — no-op on an awake screen.

    WSA's screen sleeps after a few seconds without touch input (observed
    live: screencap goes black, mCurrentFocus=null, ALL injected taps are
    dropped until a wake). Send this before any critical transition tap.
    """
    b.keyevent("224")


def keep_screen_on():
    """Best-effort: disable screen blanking while powered (harmless if the
    runtime ignores it; wake_screen() is the guaranteed fallback)."""
    b.adb("shell", "settings", "put", "global", "stay_on_while_plugged_in",
          "7", check=False)


def wait_for(predicate, timeout, poll_s=0.5):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        if predicate():
            return True
        time.sleep(poll_s)
    return False


def node_center(xml, text):
    m = re.search(
        rf'text="{re.escape(text)}"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml
    )
    if not m:
        return None
    x1, y1, x2, y2 = map(int, m.groups())
    if x2 <= x1 or y2 <= y1:
        # system overlays (e.g. the permission prompt) can report zero-area
        # bounds that uiautomator cannot resolve; tapping there is always
        # wrong, so treat the node as untappable
        return None
    return (x1 + x2) // 2, (y1 + y2) // 2


def _wait_until(predicate, budget_s, poll_s=0.4):
    """Poll predicate() until it becomes true or the budget expires."""
    end = time.monotonic() + budget_s
    while time.monotonic() < end:
        if predicate():
            return True
        time.sleep(poll_s)
    return False


def _grant_game_permissions():
    """Pre-grant the game's runtime permissions (pm grant works without
    root for these compat-permission cases on API 30+). Cheap and
    idempotent; failures are ignored — the launch retry below copes."""
    for perm in ("android.permission.READ_EXTERNAL_STORAGE",
                 "android.permission.ACCESS_MEDIA_LOCATION"):
        b.adb("shell", "pm", "grant", b.PKG, perm, check=False)


def _dismiss_launch_dialogs(budget_s=6.0):
    """First launches on a fresh device can sit behind a transient system
    dialog (verified live in the second AVD lane):
      * the OS legacy-permission review prompt — the game's process dies
        while it is up, and uiautomator reports its buttons as zero-area;
        its Continue button sits bottom-right, just above the nav bar.
    HANDLING RULE: only the permissioncontroller prompt is dismissed. The
    game's own dialogs (e.g. "Discard current substrate?") are NEVER
    touched: tapping their buttons or pressing Back can destroy a live
    plate (documented harness rule — see open_substrate_screen).
    Steady-state launches find no permissioncontroller node and return
    immediately, so normal runs pay nothing."""
    t_end = time.monotonic() + budget_s
    w, h = 2560, 1440
    try:
        out = b.adb("shell", "wm", "size", check=False) or ""
        m = re.search(r"Physical size: (\d+)x(\d+)", out)
        if m:
            w, h = int(m.group(1)), int(m.group(2))
    except Exception:
        pass
    while time.monotonic() < t_end:
        xml = b.ui_dump() or ""
        if "permissioncontroller" not in xml:
            return
        # zero-area overlay buttons: Continue is bottom-right, just
        # above the navigation bar (position derived from live size;
        # h-80 verified live on the 2560x1440 lane)
        b.tap(w - 40, h - 80)
        time.sleep(1.2)


def launch(cells=None, food=None, radius=None, settle_s=6.0):
    """(Re)launch into a fresh Quick-Sandbox plate."""
    b.ensure_connected()
    b.adb("shell", "am", "force-stop", b.PKG, check=False)
    _grant_game_permissions()
    time.sleep(1.0)
    b.start(cells, food, radius)
    if not wait_for(lambda: app_pid() is not None, 15):
        # a permission-review prompt can block the very first launch;
        # dismiss it and relaunch (grants survive, so the retry is clean)
        _dismiss_launch_dialogs()
        b.adb("shell", "am", "force-stop", b.PKG, check=False)
        b.start(cells, food, radius)
        if not wait_for(lambda: app_pid() is not None, 12):
            raise RuntimeError("PlayActivity did not start")
    # the game may now sit behind its deprecated-SDK warning on first run
    _dismiss_launch_dialogs()
    # Tier 1: adaptive settle — poll for the substrate sample overlay
    # instead of always sleeping the full budget. The overlay appearing is
    # a stronger readiness signal than the old fixed sleep, so proceeding
    # as soon as it shows is safe; if it never appears the poll simply
    # consumes the same budget the fixed sleep used (worst case unchanged).
    _wait_until(lambda: "Number of cells" in b.ui_dump(), settle_s,
                poll_s=0.3)
    wake_screen()
    keep_screen_on()  # device default is 15s blank-off; sampling runs touchless
    return app_pid()


def open_microscope():
    """Switch to the microscope tab, verifying the switch REALLY happened.

    temp_button_id exists in the shared top bar of BOTH screens, so it is
    not a valid microscope marker (US-006 bug: false-positive switched
    state left taps landing on the substrate screen). The real marker is
    the absence of the substrate slider list (seekBar_ nodes)."""
    import variables as V

    # Verification window is generous: WSA input subsystems occasionally
    # stall for tens of seconds (observed live), and a too-short window
    # turns a slow-but-working switch into a false negative.
    for attempt in range(5):
        wake_screen()  # screen may be asleep: taps are dropped while dark
        V.ensure_no_dialog()
        xml = b.ui_dump()
        m = re.search(r'text="MICROSCOPE"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml)
        if m:
            x1, y1, x2, y2 = map(int, m.groups())
            b.tap((x1 + x2) // 2, (y1 + y2) // 2)
            end = time.monotonic() + 16.0
            while time.monotonic() < end:
                nxt = b.ui_dump()
                if ("seekBar_" not in nxt
                        and V._resource_id_center(
                            nxt, "com.saterskog.cell_lab:id/temp_button_id")
                        is not None):
                    return True
                if "alertTitle" in nxt:  # stray dialog swallowed the tap
                    break
                time.sleep(0.8)
        time.sleep(2.5)  # cooldown between attempts (stall recovery)
    return False


def open_substrate_screen():
    """Switch to the substrate screen.

    IMPORTANT: never press Back on a bare microscope view with living cells —
    that triggers the 'Discard current substrate?' modal (lab-policy
    dialog), which blocks the tabs. We only press Back to close a tool/temp
    dialog, and switch via the SUBSTRATE tab (tab taps switch screens without
    triggering the discard dialog — verified live)."""
    import variables as V

    for _ in range(4):
        wake_screen()  # screen may be asleep: taps are dropped while dark
        xml = b.ui_dump()
        if V.discard_dialog_open(xml):
            V.handle_discard_dialog(keep=True)  # Cancel: keep cells, stay
            time.sleep(0.5)
            continue
        if V.dialog_open(xml):
            b.keyevent("4")  # close tool/temp dlg
            time.sleep(0.6)
            continue
        c = node_center(xml, "SUBSTRATE")
        if c:
            b.tap(*c)
            # one tap + short settle; re-tapping mid-transition can wedge
            # the pager (verified live: single tap after 3 spawns switches
            # fine). Tier 1: the fixed 3 s settle became a short wait —
            # _state_has_cells polls for the overlay and tolerates the
            # pager animation, so readiness is detected as soon as it lands.
            time.sleep(0.6)
            if _state_has_cells(timeout=7.0):
                return True
            # switched but overlay not rendered yet? keep polling gently
            after = b.ui_dump()
            if "seekBar_" in after and "Number of cells" not in after:
                if _state_has_cells(timeout=10.0):
                    return True
    return False


def _state_has_cells(timeout=8.0):
    """Poll for the live sample-info overlay (substrate screen marker)."""
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if "Number of cells" in b.ui_dump():
            return True
        time.sleep(0.5)
    return False


def seed_contamination():
    xml = b.ui_dump()
    c = node_center(xml, "Contaminate with random cells")
    if not c:
        return False
    b.tap(*c)
    time.sleep(1.0)
    st = b.read_state()
    return bool(st and st["cells"] > 0)


def run_experiment(name, cfg, results_dir):
    """One experiment: launch -> optional seeding -> sample -> stop."""
    rid = results_dir / name
    rid.mkdir(parents=True, exist_ok=True)
    cfg = {
        "plate": {"cells": cfg.get("cells"), "food": cfg.get("food"),
                  "radius": cfg.get("radius")},
        "seed_contamination": cfg.get("seed_contamination", False),
        "variables": cfg.get("variables", {}),
        "speed": cfg.get("speed"),
        "tool": cfg.get("tool"),
        "inspect": cfg.get("inspect"),
        "duration_s": cfg.get("duration_s", 60),
        "sample_s": cfg.get("sample_s", 3.0),
    }
    (rid / "config.json").write_text(json.dumps(cfg, indent=1), encoding="utf-8")

    meta = {"name": name, "started_wall": time.time(), "status": "running"}
    meta_path = rid / "meta.json"
    meta_path.write_text(json.dumps(meta, indent=1), encoding="utf-8")

    samples = []
    verdict = "ok"
    try:
        pid = launch(cfg["plate"]["cells"], cfg["plate"]["food"], cfg["plate"]["radius"])
        meta["pid"] = pid
        seeded = None
        if cfg["seed_contamination"]:
            if open_substrate_screen():
                seeded = seed_contamination()
            else:
                verdict = "no-substrate-screen"
        meta["seeded"] = seeded
        if cfg["variables"]:
            import variables as V

            meta["applied_variables"] = V.apply_settings(cfg["variables"])
        meta_path.write_text(json.dumps(meta, indent=1), encoding="utf-8")

        # microscope-side controls (speed, tool, cell inspection)
        import variables as V

        meta["microscope"] = []
        if cfg["speed"] or cfg["tool"] or cfg["inspect"]:
            open_microscope()
        # inspect first, while drift is still slow (speed changes next)
        if cfg["inspect"]:
            meta["readout"] = V.inspect_cell(cfg["inspect"]["x"],
                                             cfg["inspect"]["y"],
                                             spawn=cfg["inspect"]["spawn"])
        if cfg["tool"]:
            meta["microscope"].append(V.select_tool(cfg["tool"]))
        if cfg["speed"]:
            meta["microscope"].append(V.set_speed(cfg["speed"]))
        meta_path.write_text(json.dumps(meta, indent=1), encoding="utf-8")

        end = time.monotonic() + cfg["duration_s"]
        stalled = 0
        last = None
        while time.monotonic() < end:
            st = b.read_state()
            samples.append({"t_wall": time.time(), **st} if st else
                           {"t_wall": time.time(), "state": None})
            if st:
                if last == st:
                    stalled += 1
                else:
                    stalled = 0
                last = st
            if app_pid() is None:
                verdict = "process-died"
                break
            if (st and st["cells"] == 0 and st["food_mass"] == 0
                    and stalled >= 4):
                verdict = "stalled-empty"
                break
            time.sleep(max(0.0, cfg["sample_s"] - 0.1))
        if verdict == "ok" and app_pid() is None:
            verdict = "process-died"
        meta["status"] = "completed" if verdict == "ok" else "flagged"
        meta["verdict"] = verdict
    except Exception as exc:  # any harness failure => flagged, never silent
        meta["status"] = "flagged"
        meta["error"] = repr(exc)
    finally:
        b.adb("shell", "am", "force-stop", b.PKG, check=False)
        meta["ended_wall"] = time.time()
        meta["samples"] = len(samples)
        meta_path.write_text(json.dumps(meta, indent=1), encoding="utf-8")
    (rid / "samples.json").write_text(json.dumps(samples, indent=1), encoding="utf-8")
    return meta


def run_batch(experiments, results_dir):
    metas = []
    for i, (name, cfg) in enumerate(experiments):
        print(f"[{i + 1}/{len(experiments)}] {name}: running")
        meta = run_experiment(name, cfg, results_dir)
        metas.append(meta)
        print(f"    -> {meta.get('verdict', meta.get('error', '?'))} "
              f"({meta.get('samples', 0)} samples)")
    results_dir.mkdir(parents=True, exist_ok=True)
    (results_dir / "batch-summary.json").write_text(
        json.dumps(metas, indent=1), encoding="utf-8")
    return metas


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    r = sub.add_parser("run")
    r.add_argument("--name", default="exp")
    r.add_argument("--cells", type=int, default=None)
    r.add_argument("--food", type=int, default=None)
    r.add_argument("--radius", type=float, default=None)
    r.add_argument("--seed", action="store_true", help="tap contamination checkbox")
    r.add_argument("--duration", type=float, default=60)
    r.add_argument("--sample", type=float, default=3.0)
    r.add_argument("--out", default=str(RESULTS))
    r.add_argument("--set", action="append", default=[], metavar="NAME=VALUE",
                   help="set a substrate slider, e.g. --set salinity=0.5 "
                        "(names: variables.list_vars())")
    r.add_argument("--toggle", action="append", default=[], metavar="NAME",
                   help="toggle a substrate checkbox (contaminate/aging/die_edge/"
                        "mobile_food/tweak)")
    r.add_argument("--speed", choices=["low", "normal", "high", "slow"],
                   help="simulation speed via the temperature menu")
    r.add_argument("--tool", choices=["cell", "move", "add", "remove", "info"],
                   help="microscope tool (cell=Cell synthesizer, move=Optical "
                        "tweezers, add=Cell boost, remove=Cell removal, "
                        "info=Cell diagnostics)")
    r.add_argument("--inspect", nargs=2, type=int, metavar="X Y",
                   help="spawn a cell at X Y (synthesizer) and capture its "
                        "diagnostics readout; pass --inspect-nospawn to "
                        "inspect a pre-existing cell by blind probe instead")
    r.add_argument("--inspect-nospawn", action="store_true",
                   help="skip the deterministic spawn step in --inspect")

    lv = sub.add_parser("list-vars")
    lv.add_argument("--json", action="store_true")

    bt = sub.add_parser("batch")
    bt.add_argument("spec", help="JSON file: [[name, cfg], ...]")
    bt.add_argument("--out", default=str(RESULTS))

    sub.add_parser("smoke")

    a = ap.parse_args()
    if a.cmd == "list-vars":
        import variables as V

        catalog = []
        for name, (orig_label, rust_label, env_field, law, rlo, rhi) in V.SLIDERS.items():
            catalog.append({
                "name": name, "kind": "slider", "env_field": env_field,
                "original_label": orig_label, "rust_control": rust_label,
                "value_at_zero": law(0.0), "value_at_max": law(1.0),
                "rust_slider_range": [rlo, rhi],
            })
        for name, (label, env_field, _) in V.CHECKBOXES.items():
            catalog.append({"name": name, "kind": "checkbox",
                            "env_field": env_field, "original_label": label})
        if a.json:
            print(json.dumps(catalog, indent=1))
        else:
            for c in catalog:
                if c["kind"] == "slider":
                    print(f"slider {c['name']:14s} {c['env_field']:4s} "
                          f"orig[{c['value_at_zero']:.4g}..{c['value_at_max']:.4g}] "
                          f"rust[{c['rust_slider_range'][0]}..{c['rust_slider_range'][1]}] "
                          f"{c['rust_control'] or '(no rust control)'}")
                else:
                    print(f"toggle {c['name']:14s} {c['env_field']:4s} {c['original_label']}")
    elif a.cmd == "run":
        variables = {}
        for pair in a.set:
            name, _, raw = pair.partition("=")
            variables[name] = float(raw)
        for name in a.toggle:
            variables[name] = True
        inspect = None
        if a.inspect:
            inspect = {"x": a.inspect[0], "y": a.inspect[1],
                       "spawn": not a.inspect_nospawn}
        cfg = {"cells": a.cells, "food": a.food, "radius": a.radius,
               "seed_contamination": a.seed, "duration_s": a.duration,
               "sample_s": a.sample, "variables": variables,
               "speed": a.speed, "tool": a.tool, "inspect": inspect}
        meta = run_experiment(a.name, cfg, Path(a.out))
        print(json.dumps({k: v for k, v in meta.items()}, indent=1))
    elif a.cmd == "batch":
        spec = json.loads(Path(a.spec).read_text(encoding="utf-8"))
        run_batch([(n, c) for n, c in spec], Path(a.out))
    elif a.cmd == "smoke":
        spec = [
            ["smoke-a", {"seed_contamination": True, "duration_s": 24, "sample_s": 3}],
            ["smoke-b", {"seed_contamination": True, "duration_s": 24, "sample_s": 3}],
        ]
        metas = run_batch(spec, RESULTS)
        bad = [m for m in metas if m.get("status") != "completed"]
        raise SystemExit(1 if bad else 0)


if __name__ == "__main__":
    main()