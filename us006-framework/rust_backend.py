"""US-006: Rust-simulation backend (AC 3).

Translates a neutral Experiment into the `cell-lab-rust --test-cli run` spec
(US-005) and normalizes its JSON output into the common result shape.

The Rust sim is deterministic for a fixed substrate + entity list + seed,
so repetitions differ only via the sim's own RNG advancement — noted in
the result metadata (AC 8).
"""
from __future__ import annotations

import json
import subprocess
from pathlib import Path

import naming
from backends import Backend, BackendError, register_backend
from schema import Experiment

WORKSPACE = Path(__file__).resolve().parent.parent
# Release is preferred when both exist: the simulation is deterministic and
# produces byte-identical samples (only the wall-clock timestamps differ),
# while release runs several times faster than debug.
BIN_CANDIDATES = [
    WORKSPACE / "target" / "release" / "cell-lab-rust.exe",
    WORKSPACE / "target" / "debug" / "cell-lab-rust.exe",
]

KIND_ALIASES = {  # tolerate common synonyms in experiment files
    "photosynthetic": "Photocyte", "feeder": "Phagocyte",
    "swimmer": "Flagellocyte", "predator": "Devorocyte",
    "protective": "Keratinocyte",
}


def find_binary() -> Path:
    for path in BIN_CANDIDATES:
        if path.exists():
            return path
    raise BackendError(
        "cell-lab-rust binary not found; run `cargo build` in the workspace")


def build_spec(experiment: Experiment) -> dict:
    """Neutral experiment -> rust --test-cli spec JSON."""
    substrate: dict = {}
    substrate.update(naming.to_rust_checkboxes(experiment.checkboxes))
    substrate.update(naming.to_rust_substrate(experiment.parameters,
                                              experiment.plate))
    # dish_radius extra: original quick-sandbox semantics (1.0 = default)
    plate = experiment.plate
    dish = None
    if "dish_diameter" in substrate:
        dish = substrate["dish_diameter"] / 520.0  # default diameter 520
    spec: dict = {"substrate": substrate}
    if dish is not None:
        spec["dish_radius"] = dish
    spawns = []
    for entity in experiment.entities:
        kind = str(entity["kind"])
        kind = KIND_ALIASES.get(kind.lower(), kind)
        count = int(entity.get("count", 1))
        world_pos = naming.entity_world_position(260.0 * dish if dish
                                                 else 260.0,
                                                 entity.get("position",
                                                            [0.0, 0.0]))
        entry: dict = {"kind": kind, "pos": world_pos, "count": count}
        # optional per-entity spec keys (US-007 boundary experiments)
        if entity.get("on_reject"):
            entry["on_reject"] = str(entity["on_reject"])
        if entity.get("stacked"):
            entry["stacked"] = True
        spawns.append(entry)
    if spawns:
        spec["spawn"] = spawns
    if experiment.feed is not None:
        spec["feed"] = int(experiment.feed)
    spec["ticks"] = max(1, int(round(experiment.duration_s * 60.0)))
    spec["sample_every"] = max(
        1, int(round(experiment.measure_every_s * 60.0)))
    spec["inspect_after"] = experiment.measure_final
    return spec


@register_backend
class RustBackend(Backend):
    name = "rust"

    def execute(self, experiment: Experiment, repetition: int,
                out_dir) -> dict:
        import time as _time

        out_dir.mkdir(parents=True, exist_ok=True)
        spec = build_spec(experiment)
        # absolute: the binary runs with cwd=WORKSPACE, so a framework-
        # relative path would resolve against the wrong root
        spec_path = (out_dir / "spec.json").resolve()
        spec_path.write_text(json.dumps(spec, indent=1), encoding="utf-8")
        start = _time.time()
        status, error = "ok", None
        native: dict = {"spec_path": str(spec_path)}
        samples, final, readouts = [], None, []
        try:
            proc = subprocess.run(
                [str(find_binary()), "--test-cli", "run", "--spec",
                 str(spec_path)],
                capture_output=True, text=True, encoding="utf-8",
                timeout=experiment.duration_s * 30 + 120,
                cwd=str(WORKSPACE),
            )
            if proc.returncode != 0:
                status = "failed"
                error = (proc.stderr or proc.stdout or "nonzero exit")[:2000]
            else:
                try:
                    data = json.loads(proc.stdout)
                except json.JSONDecodeError as exc:
                    status = "failed"
                    error = f"invalid result JSON: {exc}"
                else:
                    raw_samples = data.get("samples", [])
                    samples = [self._normalize_sample(s) for s in raw_samples]
                    if experiment.measure_final and data.get("readouts"):
                        readouts = data["readouts"]
                    if not samples:
                        status = "incomplete"
                        error = "no samples in result"
                    native["spawned_ids"] = data.get("spawned_ids", [])
                    native["spawn_rejected"] = data.get("spawn_rejected", 0)
                    native["stderr"] = (proc.stderr or "")[:500]
        except subprocess.TimeoutExpired:
            status = "incomplete"
            error = "timeout"
        except FileNotFoundError as exc:
            status = "failed"
            error = str(exc)
        end = _time.time()
        final = samples[-1] if (samples and experiment.measure_final) else None
        return self._meta(experiment, repetition, start, end, status, error,
                          samples=samples, final=final, readouts=readouts,
                          native=native)

    @staticmethod
    def _normalize_sample(sample: dict) -> dict:
        """rust sample -> common time-series row (AC 6)."""
        return {
            "t_wall": sample.get("t_wall"),
            "sim_seconds": sample.get("sim_seconds"),
            "age_hours": sample.get("age_hours"),
            "cells": sample.get("cells"),
            "food_mass": sample.get("food_mass"),
            "food_particles": sample.get("food_particles"),
            "bonds": sample.get("bonds"),
            "nitrates": sample.get("nitrates"),
            "births": sample.get("births"),
            "deaths": sample.get("deaths"),
        }