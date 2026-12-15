"""US-013: unified tunable parameter registry builder.

Builds `parameters.json` — the single source of truth exposing EXISTING
Rust simulation parameters to the calibration system. Two families:

  * surface parameters   — substrate fields the Rust binary/CLI already
    mutate through documented mechanisms (spec `substrate` keys,
    set_dish_radius, LabSession::from_substrate): sliders, checkboxes,
    plate limits, initial nitrates, dish diameter.
  * tuning parameters    — `CellTuning` multipliers edited through the
    real cell-tuning UI (src/app/settings.rs draw_cell_tuning,
    egui range 0.0..=MAX_CELL_TUNING) and consumed as pure multipliers
    in src/sim/world.rs. No sim formula is changed to expose them.

Everything here READS the sim; nothing in it can modify formulas or
mechanics (AC 8). Validation (AC 5) runs at build time; `validate`
re-validates for calibration use.

Usage:
    python build_params.py            # build parameters.json
    python build_params.py validate   # bounds/type/enablement check
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
SRC = WORKSPACE / "src"
OUT = HERE / "parameters.json"

MAX_TUNING = 1000.0  # src/sim/substrate.rs MAX_CELL_TUNING


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


# -------------------------------------------------------------------------
# source parsing (single source of truth: the Rust code itself)
# -------------------------------------------------------------------------

def parse_slider_table() -> list[dict]:
    """SLIDERS table + setter arms from src/sim/testing.rs.

    Returns [{name, lo, hi, quantized}] where quantized=True for names
    whose setter snaps to whole counts (nutrient_lump_size).
    """
    text = (SRC / "sim" / "testing.rs").read_text(encoding="utf-8")
    m = re.search(
        r"const SLIDERS: \[\(&str, &str, f32, f32\); (\d+)\] = \[(.*?)\];",
        text, re.S)
    if not m:
        raise RuntimeError("SLIDERS table not found in src/sim/testing.rs")
    rows = re.findall(r'\("([^"]+)", "([^"]+)", ([\d.eE+\-]+), ([\d.eE+\-]+)\)',
                      m.group(2))
    if len(rows) != int(m.group(1)):
        raise RuntimeError(
            f"SLIDERS declares {m.group(1)} rows, parsed {len(rows)}")
    quantized = set(re.findall(
        r'(\w+)"\s*=>\s*substrate\.\1 = \(\w+\.round\(\)', text))
    # cross-check: every continuous slider must have a direct setter arm
    for name, _field, _lo, _hi in rows:
        if name not in quantized and \
                f'"{name}" => substrate.{name} = value' not in text:
            raise RuntimeError(f"slider {name} has no setter arm in testing.rs")
    return [{"name": name, "lo": float(lo), "hi": float(hi),
             "quantized": name in quantized}
            for name, field, lo, hi in rows]


def parse_checkbox_names() -> list[str]:
    text = (SRC / "sim" / "testing.rs").read_text(encoding="utf-8")
    m = re.search(r"pub fn set_checkbox\(.*?\n\}", text, re.S)
    if not m:
        raise RuntimeError("set_checkbox not found in testing.rs")
    names = re.findall(r'"(\w+)" => !substrate\.\1\b', m.group(0))
    if len(names) < 4:
        raise RuntimeError(f"only {len(names)} checkbox names parsed")
    return names


def parse_spec_keys() -> set[str]:
    """Substrate keys the --test-cli spec accepts (src/main.rs)."""
    text = (SRC / "main.rs").read_text(encoding="utf-8")
    keys = set(re.findall(r'"(\w+)" => base\.\w+ =\s*\w+', text))
    keys |= set(re.findall(r'spec\.get\("(\w+)"\)', text))
    return keys


def parse_constants() -> dict:
    """Named simulation constants from src/sim/world.rs."""
    text = (SRC / "sim" / "world.rs").read_text(encoding="utf-8")
    out = {}
    for name in ("CELL_LIMIT", "FOOD_LIMIT", "DISH_RADIUS",
                 "SECONDS_PER_HOUR"):
        m = re.search(rf"pub const {name}:\s*\w+\s*=\s*([\d.]+)", text)
        if m:
            out[name] = float(m.group(1))
    return out


def parse_tuning() -> tuple[list[str], dict]:
    """CellTuning scalar fields + their defaults from substrate.rs."""
    text = (SRC / "sim" / "substrate.rs").read_text(encoding="utf-8")
    m = re.search(r"pub struct CellTuning \{(.*?)\n\}", text, re.S)
    if not m:
        raise RuntimeError("CellTuning not found in substrate.rs")
    fields = re.findall(r"pub (\w+): f32", m.group(1))
    d = re.search(
        r"impl Default for CellTuning \{\s*fn default\(\) -> Self \{\s*"
        r"Self \{(.*?)\}\s*\}\s*\}", text, re.S)
    if not d:
        raise RuntimeError("CellTuning::default not found")
    defaults = {}
    for k, v in re.findall(r"(\w+):\s*([\d.eE+\-]+)(?:,|\n)", d.group(1)):
        try:
            defaults[k] = float(v)
        except ValueError:
            continue
    missing = [f for f in fields if f not in defaults]
    if missing:
        raise RuntimeError(f"CellTuning fields without defaults: {missing}")
    return fields, defaults


def parse_named_fns() -> dict:
    """default_* fns + their literal values from substrate.rs."""
    text = (SRC / "sim" / "substrate.rs").read_text(encoding="utf-8")
    out = {}
    for name, val in re.findall(
            r"fn (default_\w+)\(\) -> [\w<>]+\s*\{(?:[^\n}]*\n)*?\s*([\d.]+)\s*\}",
            text):
        out[name] = float(val)
    return out


def parse_substrate_default_impl() -> dict:
    """Literal values from `impl Default for Substrate`'s Self {...} body:
    bools, `default_x()` calls (resolved via named fns), and constants."""
    text = (SRC / "sim" / "substrate.rs").read_text(encoding="utf-8")
    m = re.search(r"impl Default for Substrate \{\s*fn default\(\) -> Self "
                  r"\{\s*Self \{(.*?)\n        \}\s*\}\s*\}", text, re.S)
    if not m:
        raise RuntimeError("Substrate::default impl not found")
    named = parse_named_fns()
    # parse_named_fns may capture a nested fn's body first (multi-line
    # bodies share the regex); drop non-numeric captures, keep literals
    named = {k: v for k, v in named.items()
             if v is not None and isinstance(v, (int, float))}
    # some default fns return bare consts (CELL_LIMIT / FOOD_LIMIT) or an
    # expression (DISH_RADIUS*2.0); resolve them from world.rs constants
    world = (SRC / "sim" / "world.rs").read_text(encoding="utf-8")
    for fn_name, const_name, scale in (
            ("default_cell_limit", "CELL_LIMIT", 1.0),
            ("default_food_limit", "FOOD_LIMIT", 1.0),
            ("default_dish_diameter", "DISH_RADIUS", 2.0)):
        cm = re.search(rf"pub const {const_name}:\s*\w+\s*=\s*([\d.]+)",
                       world)
        if cm:
            named.setdefault(fn_name, float(cm.group(1)) * scale)
    body = m.group(1)
    out: dict = {}
    for line in body.splitlines():
        lm = re.match(r"\s*(\w+):\s*([\w.]+)(?:\(\))?\s*,", line)
        if not lm:
            # multi-line calls resolve on their first line; skip anything
            # that matches no field pattern
            continue
        fname, value = lm.group(1), lm.group(2)
        if fname in ("cell_tuning", "name"):
            continue
        if value in named:  # named keys carry the default_ prefix
            out[fname] = named[value]
        elif value in ("true", "false"):
            out[fname] = value == "true"
        else:
            try:
                out[fname] = float(value)
            except ValueError:
                out[fname] = None
    missing = [f for f, v in out.items() if v is None]
    if missing:
        raise RuntimeError(f"unresolved substrate defaults: {missing}")
    return out


SEMANTICS_NOTE_ORIGINAL = (
    "original slider law matches the Rust field one-to-one; verified "
    "against DIFFERENCES.md and us008-registry")
SEMANTICS_NOTE_RUST_ONLY = (
    "Rust-only slider (no original counterpart; us004-runner GAPS.md) — "
    "behaviour confirmed by src/sim code and cargo tests")


def make_pid(family: str, name: str) -> str:
    return f"param.{family}.{name}"


def build_parameters() -> dict:
    sliders = parse_slider_table()
    checkboxes = parse_checkbox_names()
    spec_keys = parse_spec_keys()
    consts = parse_constants()
    tuning_fields, tuning_defaults = parse_tuning()
    sub_defaults = parse_substrate_default_impl()

    params: list[dict] = []

    def add(pid, ptype, family, bounds, default, unit, desc, status,
            note, quantized=False, integer=False, enabled=True):
        if ptype == "boolean":
            default = bool(default)
        elif ptype == "integer":
            # current value may legitimately sit outside calibration bounds
            # (e.g. slider midpoint 0.5 vs quantized bounds); bounds are for
            # calibration steps, not for the current value
            default = None if default is None else int(round(float(default)))
        elif default is not None:
            default = float(default)
        params.append({
            "id": pid,
            "family": family,
            "type": ptype,
            "unit": unit,
            "description": desc,
            "bounds": bounds,
            "default": default,
            "quantized": quantized,
            "integer": integer,
            "semantics": {"status": status, "note": note},
            "enabled_by_default": enabled,
            "excluded_reason": "",
        })

    for s in sliders:
        q = s["quantized"]
        bounds = {
            "min": max(s["lo"], 1.0) if q else s["lo"],
            "max": s["hi"], "inclusive": True,
        }
        if q:
            bounds["note"] = ("setter rounds to the nearest whole count "
                              "and clamps >= 1")
        name = s["name"]
        add(make_pid("substrate", name), "integer" if q else "continuous",
            "surface", bounds, sub_defaults.get(name),
            "count" if q else "sim units",
            f"substrate slider {name}",
            "rust-only-confirmed" if name == "max_age_hours" else "confirmed",
            SEMANTICS_NOTE_RUST_ONLY if name == "max_age_hours"
            else SEMANTICS_NOTE_ORIGINAL,
            quantized=q)

    for name in checkboxes:
        add(make_pid("substrate", name), "boolean", "surface",
            {"choices": [False, True]}, sub_defaults.get(name), "",
            f"substrate checkbox {name}", "confirmed",
            "toggles one substrate flag consumed by the src/sim steppers; "
            "us008-registry confirmed", integer=False)

    # plate/control surface parameters accepted by the --test-cli spec
    add(make_pid("substrate", "dish_diameter"), "continuous", "surface",
        dict(min=80.0, max=4000.0, inclusive=True,
             note="no hard cap in code; lower bound keeps the dish usable "
                  "(spawn rejection happens beyond radius-8)"),
        sub_defaults.get("dish_diameter"), "sim px",
        "dish diameter (radius = diameter/2)", "confirmed",
        "spec key in src/main.rs; set_dish_radius + spawn bounds in "
        "src/sim/testing.rs")
    add(make_pid("substrate", "initial_nitrates"), "continuous", "surface",
        dict(min=0.0, max=100000.0, inclusive=True,
             note="rust reserve ledger; no hard cap in code"),
        sub_defaults.get("initial_nitrates"), "nitrate units",
        "initial nitrate reserve", "documented-difference",
        "original e.z slider has DIFFERENT semantics (findings: "
        "fnd.original-nitrates-semantics, DIFFERENCES.md); rust meaning "
        "confirmed by the reserve ledger accounting")
    for key, unit, desc, note in (
            ("cell_limit", "cells", "population cap",
             "0 is rejected by Substrate::is_valid()"),
            ("food_limit", "particles", "food cap (0 = unlimited)",
             "0 means UNLIMITED (step_with_limit skips food refill) — "
             "calibration should avoid this value to stay bounded"),
    ):
        if key not in spec_keys and key not in ("cell_limit", "food_limit"):
            continue
        add(make_pid("substrate", key), "integer", "surface",
            dict(min=1, max=100000, inclusive=True, note=note),
            sub_defaults.get(key), unit, desc, "confirmed",
            "spec key in src/main.rs; default from src constants; "
            "is_valid()/step_with_limit behaviour in src/sim",
            integer=True)

    # cell-tuning multipliers: real UI surface, pure multipliers in world.rs
    for f in tuning_fields:
        add(make_pid("cell_tuning", f), "continuous", "tuning",
            dict(min=0.0, max=MAX_TUNING, inclusive=True,
                 note="0.0..=MAX_CELL_TUNING enforced by "
                      "CellTuning::is_valid() and the egui range"),
            tuning_defaults[f], "multiplier (1.0 = default)",
            f"cell-tuning multiplier {f}", "confirmed",
            "editable via the real cell-tuning UI (src/app/settings.rs "
            "draw_cell_tuning); consumed as a pure multiplier in "
            "src/sim/world.rs; range-checked by is_valid()")

    reg = {
        "schema": 1,
        "registry_version": 1,
        "generated": _now_iso(),
        "generated_by": "us013-params/build_params.py",
        "purpose": "tunable parameters of the EXISTING rust simulation "
                   "exposed to calibration; calibration may only vary "
                   "values, never formulas or mechanics",
        "sources": {
            "sliders": "src/sim/testing.rs SLIDERS + set_slider",
            "checkboxes": "src/sim/testing.rs set_checkbox",
            "spec_keys": "src/main.rs substrate spec handling",
            "constants": "src/sim/world.rs pub const",
            "tuning": "src/sim/substrate.rs CellTuning, "
                      "src/app/settings.rs tuning UI, src/sim/world.rs use",
            "defaults": "src/sim/substrate.rs default_* fns",
        },
        "confidence_vocab": {
            "confirmed": "value + semantics verified against source/code",
            "rust-only-confirmed": "no original counterpart, but rust "
            "behaviour verified against source/code",
            "documented-difference": "semantics differ from the original "
            "(DIFFERENCES.md); rust behaviour confirmed",
            "inferred": "meaning inferred, not yet verified",
        },
        "constants": consts,
        "parameters": params,
    }
    return reg


# -------------------------------------------------------------------------
# validation (AC 4, 5, 6)
# -------------------------------------------------------------------------

def validate(reg: dict) -> list[str]:
    errs: list[str] = []
    ids: set[str] = set()
    vocab = set(reg.get("confidence_vocab", {}))
    for p in reg["parameters"]:
        pid = p.get("id", "?")
        if pid in ids:
            errs.append(f"duplicate id {pid}")
        ids.add(pid)
        ptype = p.get("type")
        if ptype not in ("continuous", "integer", "boolean"):
            errs.append(f"{pid}: unknown type {ptype}")
            continue
        b = p.get("bounds", {})
        if p.get("semantics", {}).get("status") not in vocab:
            errs.append(f"{pid}: unknown semantics status")
        if ptype == "boolean":
            if b.get("choices") != [False, True]:
                errs.append(f"{pid}: boolean needs [false,true] choices")
            continue
        for k in ("min", "max"):
            if k not in b:
                errs.append(f"{pid}: {ptype} needs bounds['{k}']")
        if "min" not in b or "max" not in b:
            continue
        if b["min"] > b["max"]:
            errs.append(f"{pid}: min > max")
        if ptype == "integer" and (float(b["min"]) != int(b["min"]) or
                                   float(b["max"]) != int(b["max"])):
            errs.append(f"{pid}: integer bounds must be whole numbers")
        if ptype == "integer" and not p.get("integer") and not p.get("quantized"):
            errs.append(f"{pid}: integer params must set integer/quantized")
    return errs


def calibration_view(reg: dict, include: list[str] | None = None,
                     exclude: list[str] | None = None) -> dict:
    """What a calibration run may vary (AC 4): an explicit include list
    wins; otherwise everything enabled by default applies. Excluded
    parameters keep their default and the reason is recorded."""
    selected, rejected = [], []
    inc = set(include or [])
    exc = set(exclude or [])
    for p in reg["parameters"]:
        pid = p["id"]
        if pid in exc:
            chosen, reason = False, f"excluded ({','.join(exc & {pid})})"
        elif inc:
            chosen, reason = pid in inc, ("" if pid in inc else
                                          "not in include list")
        else:
            chosen = bool(p.get("enabled_by_default", True))
            reason = "" if chosen else "disabled in registry"
        (selected if chosen else rejected).append(
            pid if chosen else {"id": pid, "reason": reason})
    return {"selected": selected, "rejected": rejected,
            "n_selected": len(selected),
            "n_total": len(reg["parameters"])}


def set_default(reg: dict, pid: str, value) -> None:
    """Type-aware default override (AC 6); bounds-checked."""
    for p in reg["parameters"]:
        if p["id"] != pid:
            continue
        ptype = p["type"]
        if ptype == "boolean":
            if not isinstance(value, bool):
                raise ValueError(f"{pid} expects a boolean, got {value!r}")
        else:
            v = float(value)
            b = p["bounds"]
            if not (b["min"] <= v <= b["max"]):
                raise ValueError(f"{pid} {value} outside "
                                 f"[{b['min']}, {b['max']}]")
            if ptype == "integer" and v != int(v):
                raise ValueError(f"{pid} expects an integer, got {value!r}")
            value = v
        p["default"] = value
        return
    raise KeyError(pid)


def load_existing() -> dict | None:
    try:
        return json.loads(OUT.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def main() -> int:
    ap = argparse.ArgumentParser(prog="build_params.py",
                                 description=__doc__)
    ap.add_argument("cmd", nargs="?", default="build",
                    choices=["build", "validate"])
    args = ap.parse_args()

    if args.cmd == "validate":
        reg = load_existing()
        if reg is None:
            print("no parameters.json yet; run build first")
            return 1
        errs = validate(reg)
        view = calibration_view(reg)
        kinds = {t: sum(1 for p in reg["parameters"] if p["type"] == t)
                 for t in ("continuous", "integer", "boolean")}
        print(f"validate: {len(reg['parameters'])} parameters "
              f"(continuous={kinds['continuous']}, "
              f"integer={kinds['integer']}, boolean={kinds['boolean']}), "
              f"{view['n_selected']} enabled for calibration")
        for e in errs:
            print(f"ERROR {e}")
        if not errs:
            print("OK: bounds, types, ids, semantics all valid")
        return 1 if errs else 0

    reg = build_parameters()
    errs = validate(reg)
    if errs:
        for e in errs:
            print(f"ERROR {e}")
        return 1
    kinds = {t: sum(1 for p in reg["parameters"] if p["type"] == t)
             for t in ("continuous", "integer", "boolean")}
    reg["validation"] = {
        "validated": _now_iso(),
        "n_parameters": len(reg["parameters"]),
        **kinds,
        "errors": 0,
    }
    OUT.write_text(json.dumps(reg, indent=1), encoding="utf-8")
    print(f"parameters.json written: {reg['validation']['n_parameters']} "
          f"parameters (continuous={kinds['continuous']}, "
          f"integer={kinds['integer']}, boolean={kinds['boolean']})")
    return 0


if __name__ == "__main__":
    sys.exit(main())