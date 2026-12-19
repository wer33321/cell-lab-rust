"""US-006: original-game backend (AC 3).

Translates a neutral Experiment into live execution against the original
app via the us004-runner instrumentation stack (ADB -> WSA). Orchestrates
the bridge/variables modules directly (launch -> substrate settings ->
entity spawns -> speed -> sampling -> stop) instead of shelling out to
runner.py, so neutral entities map to synthesizer taps.

If WSA is not reachable the result is an explicit `failed` record with the
connection error (AC 7) — never a silent skip.
"""
from __future__ import annotations

import json
import os
import sys
import time
from pathlib import Path

import naming
from backends import Backend, register_backend
from schema import Experiment


def _flush_partial(out_dir: Path, samples: list) -> None:
    """US-011 AC 9: atomic incremental checkpoint of collected samples so
    an unexpected close of the testing system never loses them. Best
    effort — a failed flush must never break the run."""
    try:
        p = out_dir / "samples.partial.json"
        tmp = p.with_suffix(".json.tmp")
        tmp.write_text(json.dumps(samples, default=str), encoding="utf-8")
        tmp.replace(p)
    except Exception:
        pass

WORKSPACE = Path(__file__).resolve().parent.parent
RUNNER_DIR = WORKSPACE / "us004-runner"
sys.path.insert(0, str(RUNNER_DIR))

# Microscope viewport calibration (verified live in US-004: dish circle
# centre ~ (1280, 739), radius ~250 px on the 2560x1440 WSA display).
VIEW_CENTER = (1280, 739)
VIEW_RADIUS_PX = 250

# Single shared device guard: the original backend force-stops and relaunches
# the game, so two harness instances on the same device would destroy each
# other's runs (observed live: a verification launch mid-batch killed the
# batch's in-flight experiment). A lock file claims the device for the
# duration of one execute() call; a second caller fails explicitly instead
# of racing. Stale locks (dead owner PID) are reclaimed automatically.
DEVICE_LOCK = WORKSPACE / "us006-framework" / ".original_backend.lock"


def _device_busy() -> str | None:
    """None when the device is free; otherwise a human-readable reason why
    it is busy. Reclaims the lock when its owner process is gone, or when
    the owner is this very process (a lock leaked by an earlier exception
    in this runner must not wedge every later experiment)."""
    try:
        data = json.loads(DEVICE_LOCK.read_text(encoding="utf-8"))
    except (FileNotFoundError, ValueError):
        return None
    pid = data.get("pid")
    if not isinstance(pid, int):
        return None
    if pid == os.getpid():
        DEVICE_LOCK.unlink(missing_ok=True)  # self-leak: reclaim
        return None
    alive = _pid_alive(pid)
    if alive is False:  # owner definitively gone: reclaim stale lock
        DEVICE_LOCK.unlink(missing_ok=True)
        return None
    if alive is None:  # inconclusive: never steal a possibly-live device
        return (f"device busy: original-backend lock held by pid {pid} "
                f"(liveness check inconclusive)")
    return (f"device busy: another original-backend run owns it "
            f"(pid {pid}, since {data.get('started', '?')})")


def _pid_alive(pid: int):
    """True when `pid` exists on this host, False when it definitively does
    not, None when the check itself failed (inconclusive — callers must NOT
    reclaim the device on None, to avoid stealing it from a live run).
    tasklist only: os.kill's Windows semantics are unsafe for probing."""
    import subprocess
    try:
        r = subprocess.run(["tasklist", "/FI", f"PID eq {pid}"],
                           capture_output=True, text=True, timeout=10)
        return str(pid) in r.stdout
    except Exception:
        return None


def _claim_device() -> str | None:
    """Claim the device for this process. Returns None on success, or the
    reason the device is busy. Atomic-ish: create-vs-replace race is
    acceptable here because callers are human-launched batches."""
    busy = _device_busy()
    if busy:
        return busy
    try:
        DEVICE_LOCK.write_text(json.dumps(
            {"pid": os.getpid(),
             "started": time.strftime("%Y-%m-%d %H:%M:%S")}),
            encoding="utf-8")
    except OSError as exc:
        return f"cannot write device lock: {exc}"
    return None


def _release_device() -> None:
    try:
        DEVICE_LOCK.unlink(missing_ok=True)
    except OSError:
        pass


def _import_runtime():
    import celllab_bridge as b
    import runner as r
    import variables as V

    return b, r, V


@register_backend
class OriginalBackend(Backend):
    name = "original"

    def execute(self, experiment: Experiment, repetition: int,
                out_dir) -> dict:
        out_dir.mkdir(parents=True, exist_ok=True)
        start = time.time()
        status, error = "ok", None
        samples, readouts = [], []
        native: dict = {"view_center": list(VIEW_CENTER),
                        "view_radius_px": VIEW_RADIUS_PX}
        # Single shared device: refuse to start when another run already
        # owns the game process (prevents two harnesses from force-stopping
        # each other's experiments mid-flight).
        busy = _claim_device()
        if busy:
            return self._meta(
                experiment, repetition, start, time.time(), "failed",
                busy, native=native)
        try:
            b, r, V = _import_runtime()
            b.ensure_connected()
        except Exception as exc:
            _release_device()
            return self._meta(
                experiment, repetition, start, time.time(), "failed",
                f"WSA not reachable: {exc}", native=native)
        try:
            plate = experiment.plate
            # dish_diameter (canonical, default 520) -> quick-sandbox radius
            # factor (1.0 = default dish); rust maps the same value in
            # rust_backend.build_spec
            diameter = plate.get("dish_diameter", 520)
            radius = (float(diameter) / 520.0
                      if float(diameter) != 520.0 else None)
            pid = r.launch(plate.get("cell_limit"), plate.get("food_limit"),
                           radius)
            native["pid"] = pid
            time.sleep(2.0)

            # --- substrate settings (values converted by naming bridge) ---
            if not r.open_substrate_screen():
                _release_device()
                return self._safe_stop_and_meta(
                    experiment, repetition, start,
                    "substrate screen not reached", native=native)
            applied = []
            settings = naming.to_original_params(experiment.parameters)
            # contamination is handled by seed_contamination() (tap + verify
            # cells appear), not the checkbox reconciler — avoids a
            # double-toggle turning it back off.
            checks = {k: v for k, v in naming.to_original_checkboxes(
                experiment.checkboxes).items() if k != "add_random"}
            settings.update(checks)
            if settings:
                applied += V.apply_settings(settings)
            native["applied_variables"] = applied
            if experiment.checkboxes.get("contamination"):
                native["seeded_contamination"] = r.seed_contamination()
        except Exception as exc:
            _release_device()
            return self._safe_stop_and_meta(experiment, repetition, start,
                                            f"setup failed: {exc}",
                                            native=native)

        # --- sampling loop (AC 6) -------------------------------------------
        # The live sample-info overlay only exists on the SUBSTRATE screen,
        # so time-series sampling runs there FIRST (substrate -> microscope
        # is the only reliable transition direction: returning to substrate
        # after microscope work is flaky, verified live). Entities are then
        # spawned in the microscope phase below.
        native["feed_supported"] = experiment.feed is None
        if experiment.feed is not None:
            native["feed_note"] = ("nutrient rate slider governs food "
                                   "spawning in the original; discrete feed "
                                   "is rust-only")
        end_wall = time.monotonic() + experiment.duration_s
        consecutive_null = 0
        while time.monotonic() < end_wall:
            if r.app_pid() is None:  # AC 9: app died mid-run
                status = "failed"
                error = "game process died during sampling"
                break
            st = b.read_state()
            samples.append({"t_wall": time.time(),
                            **({"age_hours": st["age_h"], "cells": st["cells"],
                                "food_mass": st["food_mass"]} if st
                               else {"state": None})})
            # good samples carry aggregate fields; only explicit
            # {"state": None} rows are null reads (missing key != null)
            if "state" in samples[-1]:
                consecutive_null += 1
                if consecutive_null >= 6:  # ~18 s unreadable = hang
                    status = "incomplete"
                    error = "sample overlay unreadable for extended period"
                    break
            else:
                consecutive_null = 0
            _flush_partial(out_dir, samples)
            time.sleep(experiment.measure_every_s)
        null_samples = sum(1 for s in samples if "state" in s)
        if status == "ok":
            if samples and null_samples == len(samples):
                status = "incomplete"
                error = "all samples null (substrate overlay never readable)"
            elif not samples:
                status = "incomplete"
                error = "no samples collected"

        # --- microscope phase: speed + entity spawns + final readout -------
        # (single substrate->microscope transition; no return trip)
        # Tier 1: when the experiment has no microscope work at all (no
        # entities to spawn/inspect and no speed change) the transition is
        # skipped entirely — it existed only to host that work, and
        # skipping it cannot change any measured value. (measure_final
        # alone does no work: the final inspect requires entities.)
        has_scope_work = bool(experiment.entities or experiment.speed)
        if not has_scope_work:
            native["microscope_skipped"] = (
                "no entities/speed work: scope transition skipped (Tier 1)")
        try:
            if has_scope_work:
                if status != "ok":
                    raise RuntimeError(f"sampling failed: {error}")
                # The microscope phase is best-effort. Root cause of earlier
                # failures found live: the device sleeps after 15s without
                # touch (screen_off_timeout=15000) — while dark, ALL
                # injected taps are dropped. launch() now keeps the screen
                # on and every transition wakes it first; the cooldown
                # retry below covers residual stalls.
                for attempt in range(3):
                    r.wake_screen()
                    if not r.open_microscope():
                        if attempt < 2:
                            native.setdefault(
                                "microscope_warnings", []).append(
                                f"microscope not reached (attempt "
                                f"{attempt + 1}); cooling down 12s")
                            time.sleep(12.0)
                            continue
                        native["microscope_warning"] = \
                            "microscope not reached"
                        break
                    native.pop("microscope_warnings", None)
                    time.sleep(1.0)
                    # spawn + inspect at NORMAL speed first: at high speed
                    # the cells drift out of reach between spawns and the
                    # readout
                    spawned = []
                    for entity in experiment.entities:
                        pos = naming.entity_screen_position(
                            VIEW_CENTER, VIEW_RADIUS_PX,
                            entity.get("position", [0.0, 0.0]))
                        for i in range(int(entity.get("count", 1))):
                            spot = (pos[0] + i * 24, pos[1])
                            spawned.append(V.spawn_cell(*spot))
                            time.sleep(0.8)
                    native["spawned"] = spawned
                    ok_spawns = sum(1 for s in spawned if s.get("ok"))
                    if experiment.entities and ok_spawns == 0 \
                            and attempt < 2:
                        # wedged dialogs: reset via tab cycle and retry
                        b.keyevent("4")
                        time.sleep(0.6)
                        continue
                    native["entity_note"] = (
                        "entity spawns happen after the sampling window in "
                        "the original (substrate screen cannot host scope "
                        "entities; see README)")
                    if experiment.measure_final and experiment.entities:
                        first = experiment.entities[0]
                        pos = naming.entity_screen_position(
                            VIEW_CENTER, VIEW_RADIUS_PX,
                            first.get("position", [0.0, 0.0]))
                        rep = V.inspect_cell(pos[0], pos[1], spawn=False)
                        readouts = rep.get("readout", [])
                        native["final_inspect"] = {k: v for k, v in
                                                   rep.items()
                                                   if k != "readout"}
                    # speed last: only affects post-measurement progression
                    if experiment.speed:
                        native["speed"] = V.set_speed(experiment.speed)
                    break
        except Exception as exc:
            native["microscope_error"] = str(exc)[:300]
        native["reproducibility"] = (
            "deterministic for fixed entity positions; contamination and "
            "nutrient spawning are stochastic in the original (AC 8)")
        b.stop()
        _release_device()
        return self._meta(experiment, repetition, start, time.time(), status,
                          error, samples=samples, readouts=readouts,
                          native=native)

    # ------------------------------------------------------------ helpers

    def _safe_stop_and_meta(self, experiment, repetition, start, error,
                            samples=None, native=None):
        try:
            b, _, _ = _import_runtime()
            b.stop()
        except Exception:
            pass
        return self._meta(experiment, repetition, start, time.time(),
                          "failed", error, samples=samples, native=native)