"""US-008: central variable & mechanics registry builder.

Builds the continuously-updated registry connecting reverse-engineering
findings (PHYSICS_SPEC / US-002-RE-REPORT / us004 VARIABLES.md), the
experiment catalogue (us007), and the measurement results
(us006/us007 results dirs):

  registry.json    every discovered simulation variable: unique id, name,
                   description, dtype, units, accessible values,
                   confirmation status (confirmed/inferred/unknown),
                   discovery provenance, per-backend access, experiment
                   links (manipulated + measured), relationships, and
                   explicit uncertainty notes.
  mechanics.json   the separate mechanics registry: mechanic id, evidence,
                   associated variables (validated ids), experiment links.
  REGISTRY.md      human-readable synthesis incl. the visible-gaps section.

Extension (AC 9): add entries to the SLIDERS/CHECKBOXES/... tables below
and re-run; the builder validates cross-references and reports dangling
links instead of hiding them (AC 10).

Usage: python build_registry.py
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent
WORKSPACE = HERE.parent
FRAMEWORK = WORKSPACE / "us006-framework"
CATALOG_DIR = WORKSPACE / "us007-catalog"

sys.path.insert(0, str(FRAMEWORK))
from schema import Experiment  # noqa: E402

STATUS_VOCAB = ("confirmed", "inferred", "unknown")
ACCESS_VOCAB = ("read", "write", "none")

# ---------------------------------------------------------------- catalogue

def load_catalog() -> dict[str, Experiment]:
    return {p.stem: Experiment.from_file(p)
            for p in sorted((CATALOG_DIR / "experiments").glob("*.json"))}


CAT = load_catalog()


def exp_ids_by_tag(tag: str) -> list[str]:
    return sorted(e.id for e in CAT.values() if tag in (e.tags or []))


def exp_ids_manipulating(key: str) -> list[str]:
    """Catalogue experiments whose `manipulates` declares `key`."""
    return sorted(e.id for e in CAT.values() if key in (e.manipulates or []))


def exp_ids_measuring(*measure_names: str) -> list[str]:
    return sorted(e.id for e in CAT.values()
                  if any(m in (e.measures or []) for m in measure_names))


# ------------------------------------------------------------- variable model

VARIABLES: list[dict] = []


def V(id: str, name: str, description: str, dtype: str, unit,
      values: str, status: str, discovery: dict, access: dict,
      manipulates_key=None, measures=(), relationships=(),
      uncertainty=None, tags=()):
    manipulates = (exp_ids_manipulating(manipulates_key)
                   if manipulates_key else [])
    measures_links = exp_ids_measuring(*measures) if measures else []
    entry = {
        "id": id,
        "name": name,
        "description": description,
        "dtype": dtype,
        "unit": unit,
        "accessible_values": values,
        "status": status,
        "discovery": discovery,
        "access": access,
        "experiments": {
            "manipulated_by": manipulates,
            "measured_by": measures_links,
        },
        "relationships": list(relationships),
        "uncertainty": uncertainty,
        "tags": list(tags),
    }
    assert entry["status"] in STATUS_VOCAB, id
    for backend, a in access.items():
        assert backend in ("original", "rust"), id
        assert a["read"] in ACCESS_VOCAB and a["write"] in ACCESS_VOCAB, id
    VARIABLES.append(entry)


ORIG_SLIDER_DISCOVERY = {
    "how": "static decompilation",
    "where": "com.saterskog.cell_lab.o onProgressChanged L131-225 (slider "
             "laws), PlayActivity L260-278 (Quick-Sandbox defaults); "
             "documented in us004-runner/VARIABLES.md",
}
RUST_ACCESS = {"read": "read", "write": "write",
               "note": "sim::testing set_variable/get_variable/toggle_variable "
                       "(US-005 LabSession + --test-cli spec substrate block)"}
ORIG_UI_ACCESS = {"read": "read", "write": "write",
                  "note": "value readback is computed from realized slider "
                          "progress (deterministic two-stage drag); the "
                          "on-screen value flash lasts 500ms, below the "
                          "2.2s UI-automation channel (US-004 finding)"}

# --- sliders ----------------------------------------------------------------

SLIDERS = [
    # (canonical, orig name, env field, law, canonical range, default, tags)
    ("radiation", "radiation", "e.c", "frac*0.09", "0..0.09", 0.0,
     ["mutation"]),
    ("viscosity", "viscosity", "e.g", "frac*150", "0.2..3.0", 60.0,
     ["locomotion"]),
    ("dynamic_friction", "fricd", "e.m", "frac*8", "0..1", 0.0,
     ["locomotion"]),
    ("static_friction", "frics", "e.l", "frac*8", "0..1", 0.0,
     ["locomotion"]),
    ("nutrient_rate", "food", "e.a", "frac*15", "0..3", 10.5, ["food"]),
    ("nutrient_chunk_size", "food_size", "e.b", "frac*1.1304+0.0216",
     "0.0216..1.152", 0.25, ["food"]),
    ("nutrient_lumpiness", "food_lump", "e.p", "frac*100", "0..1", 0.0,
     ["food"]),
    ("nutrient_lump_size", "food_lump_size", "e.q", "frac*0.19+0.01",
     "1..1000 (int; original ~0.01..0.20 linear approx)", 0.03, ["food"]),
    ("nutrient_coating", "food_layer", "e.o", "frac", "0..1", 0.0, ["food"]),
    ("salinity", "salinity", "e.n", "frac", "0..1", 0.3, ["osmotic"]),
    ("light_amount", "light", "e.d", "frac*2", "0..2",
     "0.0 direct-am-start; in-app New Plate ~1/3 (UNCONFIRMED)", ["light"]),
    ("light_range", "lightRange", "e.f", "frac", "0..1", 0.0, ["light"]),
    ("light_rotation", "lightT", "e.e", "frac", "0..1", 0.0, ["light"]),
    ("gravity", "grav", "e.i", "frac", "0..1", 0.0, ["settling"]),
    ("density", "dens", "e.h", "frac*6.6-3.3", "-3.3..3.3", 0.0, ["settling"]),
    ("density_gradient", "grad", "e.j", "-2*frac (DESCENDING)", "-2..0 (orig) "
     "/ 0..1 (rust-native)", 0.0, ["settling"]),
]
for canon, orig, field, law, rng, default, tags in SLIDERS:
    rel = []
    if canon == "density":
        rel = [{"with": "var.slider.density_gradient",
                "kind": "superposition of settling forces",
                "evidence": "PHYSICS_SPEC env fields e.h/e.j; experiments "
                            "int-dens-330-grad-100 / int-dens-neg330-grad-100"}]
    if canon == "density_gradient":
        rel = [{"with": "var.slider.density",
                "kind": "superposition of settling forces",
                "evidence": "same as density entry"}]
    if canon == "gravity":
        rel = [{"with": "var.slider.density",
                "kind": "opposing drift forces (weight vs buoyancy)",
                "evidence": "experiments grav-100-dens-neg-min, "
                            "int-visc-300-grav-100"}]
    if canon in ("static_friction", "dynamic_friction"):
        other = ("dynamic_friction" if canon == "static_friction"
                 else "static_friction")
        rel = [{"with": f"var.slider.{other}",
                "kind": "stick-slip force pair",
                "evidence": "PHYSICS_SPEC sec 4/17.3 (stop caps gated by "
                            "env.m); experiments fric-asym-*"}]
    if canon == "radiation":
        rel = [{"with": "var.checkbox.point_mutations_only",
                "kind": "mutation-spectrum filter",
                "evidence": "PHYSICS_SPEC sec 7/15.4; experiments "
                            "rad-*-point-mutations-only"}]
    if canon == "viscosity":
        rel = [{"with": "var.slider.dynamic_friction",
                "kind": "distinct drag terms; stop caps gated by env.m only",
                "evidence": "PHYSICS_SPEC sec 4/17.3"}]
    if canon == "nutrient_lump_size":
        rel = [{"with": "var.slider.nutrient_lumpiness",
                "kind": "food-geometry pair (cluster count vs cluster size)",
                "evidence": "int-chunk-max-lump-100 grid experiments"}]
    V(f"var.slider.{canon}", f"slider {canon} (original: {orig}, {field})",
      f"Substrate slider '{orig}' — {law} of slider progress; canonical "
      f"range {rng}, sandbox default {default}.",
      "float", "slider value (canonical units; see description)",
      f"{rng}; law: {law}", "confirmed", ORIG_SLIDER_DISCOVERY,
      {"original": ORIG_UI_ACCESS, "rust": RUST_ACCESS},
      manipulates_key=canon, measures=("cells", "food_mass"),
      relationships=rel, tags=tags + ["slider"])

# original-only nitrates slider (semantics unmapped)
V("var.slider.nitrates_original", "slider nitrates (original e.z)",
  "Original-only slider e.z (frac, default 1.0). The framework does NOT map "
  "it: its exact semantics (reserve? rate?) were not confirmed during "
  "reverse engineering.",
  "float", "unknown", "0..1 (frac law confirmed, meaning unconfirmed)",
  "unknown",
  {"how": "static decompilation",
   "where": "com.saterskog.cell_lab.o env field e.z; us004 GAPS.md"},
  {"original": {"read": "none", "write": "none",
                "note": "row hidden in some modes (o onCreateView "
                        "visibility=8); mapping deliberately not invented"},
   "rust": {"read": "none", "write": "none",
            "note": "no counterpart; rust uses plate initial_nitrates"}},
  manipulates_key=None,
  uncertainty="Meaning UNKNOWN — recorded as a gap, not guessed (AC 10).",
  tags=["nitrogen", "gap"])

# rust-only max age slider
V("var.slider.max_age_hours", "slider max_age_hours (rust-only)",
  "Rust-only lifespan control for aging cells; the original gates aging "
  "with a checkbox and hard-codes lifespan.",
  "float", "hours (sim)", "1..48", "confirmed",
  {"how": "implementation of the testing interface",
   "where": "src/sim/testing.rs SLIDERS table (1..48); GAPS.md"},
  {"original": {"read": "none", "write": "none",
                "note": "no original counterpart (by design, documented)"},
   "rust": RUST_ACCESS},
  manipulates_key="plate.max_age_hours", measures=("deaths",),
  relationships=[{"with": "var.checkbox.cell_aging",
                  "kind": "aging gate enables age-driven death; max age sets "
                          "the expiry",
                  "evidence": "proc-senescence-short/long contrast "
                              "experiments"}],
  tags=["senescence", "rust-only"])

# --- checkboxes --------------------------------------------------------------

CHECKBOXES = [
    ("contamination", "add_random", "e.w", False,
     "seed the dish with random cells at start", ["community"]),
    ("kill_at_edge", "die_edge", "e.x", False,
     "kill cells touching the dish rim band", ["edge"]),
    ("point_mutations_only", "tweak", "e.u", False,
     "restrict mutations to point mutations", ["mutation"]),
    ("cell_aging", "aging", "e.v", True,
     "enable age-driven death (DEFAULT TRUE in original)", ["senescence"]),
    ("mobile_food", "mobile_food", "e.y", False,
     "food particles drift with the medium instead of staying static",
     ["food"]),
]
for canon, orig, field, default, desc, tags in CHECKBOXES:
    V(f"var.checkbox.{canon}", f"checkbox {canon} (original: {orig}, {field})",
      f"{desc.capitalize()} (original default: {default}). Checkbox state is "
      "readable AND verifiable from the UI dump (checked= attribute).",
      "bool", None, "true/false", "confirmed", ORIG_SLIDER_DISCOVERY,
      {"original": ORIG_UI_ACCESS, "rust": RUST_ACCESS},
      manipulates_key=canon, measures=("cells",), tags=tags + ["checkbox"])

V("var.checkbox.nitrates_enabled", "checkbox nitrates_enabled (rust-only)",
  "Rust nitrogen-access toggle. The original instead exposes the (unmapped) "
  "nitrates slider e.z; the two are NOT silently equated.",
  "bool", None, "true/false", "confirmed",
  {"how": "implementation of the testing interface",
   "where": "src/sim/testing.rs set_checkbox; us004 GAPS.md asymmetry note"},
  {"original": {"read": "none", "write": "none",
                "note": "no counterpart — see var.slider.nitrates_original"},
   "rust": RUST_ACCESS},
  manipulates_key="nitrates_enabled", measures=("nitrates",),
  relationships=[{"with": "var.plate.initial_nitrates",
                  "kind": "toggle gates access to the reserve",
                  "evidence": "nitro-disabled-zero-reserve experiment"}],
  tags=["nitrogen", "rust-only"])

# --- plate / controls ---------------------------------------------------------

V("var.plate.cell_limit", "plate maxCells",
  "Maximum cell population (original launch extra --cells; PlayActivity "
  "L276-278).",
  "int", "cells", ">=1 (original default 1000; rust CELL_LIMIT const 1200 "
  "is the hard ceiling)", "confirmed",
  {"how": "static decompilation + live launch extras",
   "where": "PlayActivity L276-278; us004 VARIABLES.md plate params"},
  {"original": {"read": "none", "write": "write",
                "note": "set at am start --cells (launch extras)"},
   "rust": {"read": "read", "write": "write",
            "note": "spec substrate.cell_limit"}},
  manipulates_key="plate.cell_limit", measures=("cells",),
  relationships=[{"with": "var.checkbox.contamination",
                  "kind": "cap bounds random-population establishment",
                  "evidence": "int-contam-cellcap-60, plate-cellcap-* "
                              "boundary experiments"}],
  tags=["cap"])

V("var.plate.food_limit", "plate maxFoods",
  "Maximum standing food mass (original launch extra --food).",
  "int", "food mass units", ">=1 (original default 3500)", "confirmed",
  {"how": "static decompilation + live launch extras",
   "where": "PlayActivity L276-278"},
  {"original": {"read": "none", "write": "write",
                "note": "set at am start --food"},
   "rust": {"read": "read", "write": "write",
            "note": "spec substrate.food_limit"}},
  manipulates_key="plate.food_limit", measures=("food_mass",),
  tags=["cap"])

V("var.plate.dish_radius", "plate radius (dish size)",
  "Dish radius scale (original launch extra --radius, 1.0 = default; rust "
  "DISH_RADIUS default 260 world units / diameter 520).",
  "float", "world units (diameter)", "scale factor >= ~0.15 (80)..4 (2080)",
  "confirmed",
  {"how": "static decompilation + live launch extras",
   "where": "PlayActivity L276-278; rim confinement PHYSICS_SPEC sec 16"},
  {"original": {"read": "none", "write": "write",
                "note": "set at am start --radius (wired in US-007 "
                        "original_backend)"},
   "rust": {"read": "read", "write": "write",
            "note": "spec dish_radius / substrate.dish_diameter"}},
  manipulates_key="plate.dish_diameter",
  relationships=[{"with": "var.checkbox.kill_at_edge",
                  "kind": "rim band scales with dish radius",
                  "evidence": "PHYSICS_SPEC sec 16; bnd-spawn-exact-edge-*"}],
  tags=["confinement"])

V("var.plate.initial_nitrates", "plate initial_nitrates (rust-only)",
  "Starting nitrogen reserve for cells (rust). Default 120 in the testing "
  "interface.",
  "float", "nitrogen units", ">=0", "confirmed",
  {"how": "implementation of the testing interface",
   "where": "src/sim/testing.rs; spec substrate.initial_nitrates"},
  {"original": {"read": "none", "write": "none",
                "note": "counterpart is the unmapped e.z slider"},
   "rust": {"read": "read", "write": "write",
            "note": "sample exposes nitrates aggregate"}},
  manipulates_key="plate.initial_nitrates", measures=("nitrates",),
  tags=["nitrogen", "rust-only"])

V("var.control.feed", "feed bolus (rust-only control surface)",
  "Discrete instantaneous food grant (spec feed); the original has no "
  "discrete feed — its nutrient-rate slider governs spawning.",
  "int", "food mass units", "0..any (framework drops excess past caps)",
  "confirmed",
  {"how": "framework asymmetry documented in US-006",
   "where": "us006-framework/original_backend.py feed_note; rust spec feed"},
  {"original": {"read": "none", "write": "none",
                "note": "no discrete-feed concept in the original sandbox"},
   "rust": {"read": "read", "write": "write", "note": "spec feed -> "
            "World::feed"}},
  manipulates_key="feed", measures=("food_mass",), tags=["food", "rust-only"])

V("var.control.speed", "simulation speed (original UI)",
  "Temperature-menu progression speed: low/normal/high/slow (H=0..3, "
  "PlayActivity L679-706). Rust steps at a fixed dt and ignores speed.",
  "enum", None, "low|normal|high|slow", "confirmed",
  {"how": "static decompilation + live UI automation",
   "where": "PlayActivity L679-706; us004 VARIABLES.md additional surfaces"},
  {"original": {"read": "read", "write": "write",
                "note": "temp_button menu (V.select_tool/set_speed)"},
   "rust": {"read": "none", "write": "none",
            "note": "fixed dt — speed is an original-only concept"}},
  manipulates_key="speed", tags=["speed", "original-only"])

# --- aggregates (measured quantities) -----------------------------------------

AGG_DISCOVERY = {
    "how": "live instrumentation (UI overlay parse / rust sample())",
    "where": "us003 read_state overlay regex; src/sim/testing.rs sample()",
}
AGGREGATES = [
    ("cells", "int", "live cell population", ["cells"]),
    ("food_mass", "float", "standing nutrient mass", ["food_mass"]),
    ("food_particles", "int", "food particle count (rust)", ["food_mass"]),
    ("bonds", "int", "adhesion bond count (rust; original: bond state via "
     "genome editor visuals)", ["bonds"]),
    ("nitrates", "float", "standing nitrogen reserve (rust)", ["nitrates"]),
    ("births", "int", "cumulative division count", ["births"]),
    ("deaths", "int", "cumulative death count", ["deaths"]),
    ("age_hours", "float", "substrate age in sim-hours (SECONDS_PER_HOUR=30)",
     ["age_hours"]),
    ("sim_seconds", "float", "simulation time base (rust sample)", []),
    ("spawn_rejected", "int", "instrumentation counter: rejected spawn "
     "requests (framework, NOT a sim state variable)", []),
]
for name, dtype, desc, measures in AGGREGATES:
    orig_read = "read" if name in ("cells", "food_mass", "age_hours") else \
        ("none" if not name.startswith("spawn") else "none")
    note = ("parsed from the sample-info overlay text node (locale decimal "
            "commas normalized)" if orig_read == "read" else
            "no live channel in the original (overlay shows only age/cells/"
            "food)")
    V(f"var.aggregate.{name}", f"aggregate {name}",
      f"{desc.capitalize()}.", dtype, "sim units (abstract world scale)",
      ">=0 counters/masses", "confirmed", AGG_DISCOVERY,
      {"original": {"read": orig_read, "write": "none", "note": note},
       "rust": {"read": "read", "write": "none",
                "note": "LabSession.sample() field"}},
      measures=measures or (), tags=["aggregate"])

# --- per-cell readout variables ----------------------------------------------

CELL_DISCOVERY = {
    "how": "field-level readout of the sim state (rust) / diagnostics "
           "overlay (original, single cell)",
    "where": "src/sim/testing.rs CellReadout; us004 inspect_cell overlay "
             "strings (Age/Mass/Diameter/Nitrogen/Type/Tag)",
}
CELL_VARS = [
    ("id", "int", "stable entity identifier", "sequential from 1 (rust)",
     "read", "none", "spawned_ids track ids across runs; original has no "
     "external id channel"),
    ("kind", "string", "cell type", "17 kinds (CellKind::ALL)", "read",
     "read", "original overlay shows Type (e.g. Phagocyte); user-cell "
     "synthesizer spawns the phagocyte family"),
    ("strain_id", "int", "genome-name hash", "strain identity", "read",
     "none", "no original channel"),
    ("age", "float", "cell age", "hours (SECONDS_PER_HOUR=30)", "read",
     "read", "overlay 'Age: h' — slow hours display lags (not a reliable "
     "liveness signal; US-004 finding)"),
    ("mass", "float", "cell biomass", "raw sim mass; original displays "
     "*10 as ng", "read", "read", "overlay 'Mass: ng'"),
    ("radius", "float", "cell radius", "world units; original displays "
     "diameter *1000 as um", "read", "read", "overlay 'Diameter'"),
    ("position", "[f32;2]", "cell center", "world units (-dish..+dish)",
     "read", "none", "no per-cell position channel in the original "
     "(screenshot pixel-relocation is the workaround)"),
    ("velocity", "[f32;2]", "cell velocity", "world units / tick", "read",
     "none", "no original channel"),
    ("angle", "float", "orientation", "radians", "read", "none",
     "no original channel"),
    ("angular_velocity", "float", "spin rate", "rad/tick; damping state q "
     "per PHYSICS_SPEC 17.1", "read", "none", "no original channel"),
    ("signals", "[f32;4]", "signal channels S1-S4", "clamped +/-1", "read",
     "none", "original exposes S1-S4 rates only when enabled in mode"),
    ("mirrored", "bool", "handedness (mirror flip)", "true/false", "read",
     "none", "no original channel"),
    ("mode", "int", "active differentiation mode", "0..19 (20 modes)",
     "read", "read", "overlay 'Active mode: M1'"),
    ("genome", "object", "full gene dump (modes, upkeep, tuning)",
     "JSON structure", "read", "none", "original genome editable only via "
     "in-app Genome editor UI (reachable by taps, not scripted)"),
]
for name, dtype, desc, values, rust_acc, orig_acc, note in CELL_VARS:
    V(f"var.cell.{name}", f"cell state {name}",
      f"{desc.capitalize()} of an individual cell.", dtype,
      "see description", values, "confirmed", CELL_DISCOVERY,
      {"original": {"read": orig_acc, "write": "none", "note": note},
       "rust": {"read": "read", "write": ("write" if name in
                ("mass", "position", "velocity", "mode", "signals") else "none"),
                "note": "CellReadout; modify_cell writes mass/position/"
                        "velocity/mode/signals/genome fields"}},
      measures=("cell_readout",), tags=["cell-state"])

V("var.control.spawn", "spawn control surface",
  "Entity creation control: original synthesizer taps (generic user cell) / "
  "rust spawn spec entries (kind/pos/count/stacked/on_reject, sunflower "
  "spread).",
  "control", None, "kind x position x count", "confirmed",
  {"how": "decompiled gesture path + testing interface",
   "where": "q.txt tap->spawn (hit radius ~0.09 world units); "
            "RUST-INTERFACE.md spawn spec"},
  {"original": {"read": "none", "write": "write",
                "note": "Cell synthesizer tool only; kind selectable in-app "
                        "via genome editor, NOT via automation"},
   "rust": {"read": "read", "write": "write",
            "note": "spec spawn entries; rejections countable "
                    "(on_reject=continue)"}},
  manipulates_key="entities", measures=("cells",), tags=["control-surface"])

# ---------------------------------------------------------------- mechanics

MECHANICS: list[dict] = []


def M(id: str, name: str, description: str, status: str, evidence: str,
      variables: list[str], experiments: list[str], notes=None):
    MECHANICS.append({
        "id": id, "name": name, "description": description,
        "status": status, "evidence": evidence,
        "variables": list(variables), "experiments": sorted(set(experiments)),
        "notes": notes,
    })


SPEC = "PHYSICS_SPEC.md"

M("mec.timebase", "fixed timestep world time base",
  "Simulation advances at a fixed 1/60 s step; sim-hours convert at "
  "SECONDS_PER_HOUR=30. The renderer drives one logical step per frame "
  "(live mode) while test/backends step deterministically.",
  "confirmed", f"{SPEC} sec 1.1-1.2",
  ["var.aggregate.sim_seconds", "var.aggregate.age_hours",
   "var.control.speed"],
  exp_ids_by_tag("long-horizon") + exp_ids_by_tag("sampling"),
  "Rust test backends decouple wall time from sim time (headless); the "
  "original samples in real time.")

M("mec.integration", "semi-implicit (symplectic) Euler integration",
  "Cell position/angle integrate velocity/angular-velocity with damping in "
  "the documented order.",
  "confirmed", f"{SPEC} sec 1.3, 2",
  ["var.cell.position", "var.cell.velocity", "var.cell.angle",
   "var.cell.angular_velocity"],
  [], "Per-cell trajectories are rust-only readable (AC gap for original).")

M("mec.energy-upkeep", "per-tick energy upkeep (area-scaled) + osmotic law",
  "Each cell pays metabolic upkeep per tick scaled by area; salinity adds "
  "the exact osmotic cost 1.3857 - 1.2857*salinity.",
  "confirmed", f"{SPEC} sec 3, 15.2, 15.3",
  ["var.slider.salinity", "var.cell.mass", "var.aggregate.food_mass"],
  exp_ids_by_tag("osmotic"), None)

M("mec.aging-gates", "aging gate, NaN guards, lifespan",
  "Aging checkbox gates age-driven death (default TRUE); NaN guards clamp "
  "state; rust-only max-age slider sets expiry.",
  "confirmed", f"{SPEC} sec 3.1, 15.5; testing.rs SLIDERS",
  ["var.checkbox.cell_aging", "var.slider.max_age_hours",
   "var.aggregate.deaths"],
  exp_ids_by_tag("senescence"), None)

M("mec.mutation", "radiation mutation table + point-mutation filter",
  "Radiation induces gene mutations per the decompiled table; the tweak "
  "checkbox restricts induction to point mutations.",
  "confirmed", f"{SPEC} sec 7, 15.4",
  ["var.slider.radiation", "var.checkbox.point_mutations_only"],
  exp_ids_by_tag("mutation"), None)

M("mec.fluid-drag", "viscous drag, friction and food motion",
  "Medium viscosity and static/dynamic friction damp cells; food particles "
  "drift with the medium when mobile_food is on.",
  "confirmed", f"{SPEC} sec 4",
  ["var.slider.viscosity", "var.slider.static_friction",
   "var.slider.dynamic_friction", "var.checkbox.mobile_food"],
  exp_ids_by_tag("locomotion") + exp_ids_by_tag("food"), None)

M("mec.contact-repulsion", "soft elastic cell-cell repulsion",
  "Overlapping cells repel with a soft elastic force (contact pass).",
  "confirmed", f"{SPEC} sec 5",
  ["var.cell.position"],
  exp_ids_by_tag("overlap") + exp_ids_by_tag("burst"), None)

M("mec.adhesion-bonds", "adhesin bond springs (Link)",
  "Division can create bonds; bonded pairs obey midpoint spring/torque "
  "laws with a geometric break rule (dCos5/dSin3 L1242).",
  "confirmed", f"{SPEC} sec 5.1, 11, 17.2, 17.4",
  ["var.aggregate.bonds", "var.cell.position", "var.cell.angular_velocity"],
  exp_ids_by_tag("bonding"), None)

M("mec.light-field", "directional light field with range and rotation",
  "Illumination samples a directional field scaled by amount/range/rotation; "
  "photocytes convert it to energy.",
  "confirmed", f"{SPEC} sec 6",
  ["var.slider.light_amount", "var.slider.light_range",
   "var.slider.light_rotation"],
  exp_ids_by_tag("light"), None)

M("mec.settling-field", "gravity + density/gradient medium forces",
  "Gravity adds a downward bias; medium density changes effective weight; "
  "the gradient (descending in the original) stratifies the medium.",
  "confirmed", f"{SPEC} env fields e.i/e.h/e.j; live settling experiments",
  ["var.slider.gravity", "var.slider.density", "var.slider.density_gradient"],
  exp_ids_by_tag("settling"),
  "Original gradient law is DESCENDING (-2*frac); rust is native 0..1 "
  "(sign-flipped mapping in naming.py).")

M("mec.division", "mitosis impulse, thresholds and daughter placement",
  "Division fires at mass thresholds (per-type), conserves momentum, sets "
  "daughter modes/ages, and can seed bonds; sunlight drives photocyte "
  "division.",
  "confirmed", f"{SPEC} sec 8, 13, 12",
  ["var.cell.mass", "var.cell.mode", "var.aggregate.births"],
  exp_ids_by_tag("division") + exp_ids_by_tag("growth"), None)

M("mec.nutrient-uptake", "feeding, coating and passive uptake",
  "Phagocyte eating is rate-limited; coated food needs lipase/dissolving; "
  "per-type passive uptake runs in the metabolism pass.",
  "confirmed", f"{SPEC} sec 12, 14.6",
  ["var.slider.nutrient_coating", "var.slider.nutrient_chunk_size",
   "var.aggregate.food_mass", "var.cell.mass"],
  exp_ids_by_tag("feeding") + exp_ids_by_tag("food"), None)

M("mec.mass-radius", "mass-to-radius scaling",
  "Cell radius derives from mass by the documented power law; display "
  "scales differ between backends (x10 ng, x1000 um in the original).",
  "confirmed", f"{SPEC} sec 12.1; RUST-INTERFACE.md units note",
  ["var.cell.mass", "var.cell.radius"],
  exp_ids_by_tag("storage"), None)

M("mec.kind-mechanics", "per-type specialized mechanics",
  "Flagellocyte thrust, Stereocyte/Senseocyte chemosensing, Neurocyte "
  "signal propagation with bond diffusion, signal-puff aging, Myocyte "
  "contraction, Secrocyte secretion/lipase, Lipocyte storage, Nitrocyte "
  "conversion.",
  "confirmed", f"{SPEC} sec 14.1-14.7",
  ["var.cell.signals", "var.cell.mode", "var.cell.kind"],
  exp_ids_by_tag("kind"),
  "Kind selection is external-control-gap on the original (synthesizer "
  "spawns the generic user cell); rust spawns any of 17 kinds.")

M("mec.predation-protection", "predation, shielding and infection",
  "Devorocytes damage non-Devorocytes; Keratinocytes shield themselves AND "
  "bonded neighbors; Virocytes infect.",
  "confirmed", f"{SPEC} sec 14.6; sim tests (keratinocyte_protects_*)",
  ["var.cell.kind", "var.aggregate.deaths"],
  exp_ids_by_tag("predation") + exp_ids_by_tag("protection"), None)

M("mec.rim-confinement", "dish-rim confinement + edge lethality",
  "Cells cannot escape the dish rim; the edge-kill checkbox adds rim-band "
  "lethality.",
  "confirmed", f"{SPEC} sec 16",
  ["var.checkbox.kill_at_edge", "var.plate.dish_radius",
   "var.cell.position"],
  exp_ids_by_tag("edge") + exp_ids_by_tag("coordinate"), None)

M("mec.spin-damping", "spin damping state and stop caps",
  "Angular damping state q evolves in step/d(int)/metabolism; stop caps "
  "gate on dynamic friction (env.m), not viscosity.",
  "confirmed", f"{SPEC} sec 17.1-17.5",
  ["var.cell.angular_velocity", "var.slider.dynamic_friction"],
  exp_ids_by_tag("locomotion"),
  "Port deviations kept for stability are documented in PHYSICS_SPEC 17.5.")

M("mec.contamination", "random-cell seeding",
  "The contamination checkbox seeds the dish with random genomes at start.",
  "confirmed", f"{SPEC} env e.w; live US-002 observation",
  ["var.checkbox.contamination", "var.cell.kind"],
  exp_ids_by_tag("community"), None)

M("mec.food-geometry", "spawn geometry: chunk size, lumpiness, lump size",
  "Food spawns as particles whose size/lumpiness/lump granularity follow "
  "the three-slider geometry.",
  "confirmed", f"{SPEC} env e.b/e.p/e.q; VARIABLES.md",
  ["var.slider.nutrient_chunk_size", "var.slider.nutrient_lumpiness",
   "var.slider.nutrient_lump_size"],
  exp_ids_by_tag("food"),
  "Rust lump-size is an integer count; the original law is continuous — "
  "the framework's linear mapping is an APPROXIMATION (recorded, not "
  "invented).")

M("mec.nitrogen-ledger", "nitrogen reserve accounting (rust)",
  "Cells draw on a standing nitrate reserve; nitrates_enabled gates access.",
  "inferred", "src/sim (nitrates sample + nitrocyte conversion); original "
  "counterpart e.z semantics unconfirmed",
  ["var.checkbox.nitrates_enabled", "var.plate.initial_nitrates",
   "var.aggregate.nitrates", "var.slider.nitrates_original"],
  exp_ids_by_tag("nitrogen"),
  "Cross-backend equivalence is UNVERIFIED — flagged, not assumed (AC 10).")

# --- instrumentation mechanics (discovered while building the test systems)

M("mec.instrumentation-ui-automation", "UI automation instrumentation",
  "The original is observed/controlled through human-equivalent input "
  "gestures + uiautomator dumps (no root/process hooks): slider drags, "
  "checkbox reconciliation, tab transitions, microscope tools.",
  "confirmed", "us003-instrumentation/, us004-runner/ (behaviour-"
  "preservation note in VARIABLES.md)",
  ["var.control.speed", "var.control.spawn"],
  [], "Behaviour preservation: shipped UI code path only.")

M("mec.instrumentation-screen-sleep", "screen-sleep input drop (WSA)",
  "The WSA device sleeps after screen_off_timeout (15 s default); while "
  "dark ALL injected input is dropped. Fixed with stay-on + KEYCODE_WAKEUP "
  "before transitions.",
  "confirmed", "US-006 live root-cause debugging (screencap hash + "
  "recovery matrix)",
  ["var.control.speed"], [], 
  "Instrumentation-only discovery; does not alter simulation behaviour.")

M("mec.instrumentation-headless-errors", "headless error-dialog suppression",
  "--test-cli error paths must never pop the Windows modal error dialog "
  "(it blocks headless drivers forever); suppressed for all headless paths.",
  "confirmed", "US-007 verification (src/main.rs fix)",
  [], exp_ids_by_tag("fault") + exp_ids_by_tag("boundary"), None)

M("mec.instrumentation-frozen-sandbox-start", "launched sandbox starts "
  "frozen",
  "A Quick-Sandbox launched via our am-start automation path never advances "
  "its simulation clock: substrate overlay age/food stay 0,0 indefinitely "
  "while entity spawns DO register in the live overlay (verified: cells "
  "0->1 immediately after a synthesizer spawn; age frozen 10s+). Mirrors "
  "the rust app's own frozen-start behaviour (a_new_blank_plate_starts_"
  "frozen_empty); the unfreeze gesture/lifecycle for the original remains "
  "UNKNOWN.",
  "confirmed",
  "US-009 live diagnosis (overlay probes 14173/14175); rust-side analogue "
  "src/app tests",
  ["var.control.spawn", "var.aggregate.age_hours",
   "var.aggregate.food_mass", "var.aggregate.cells"],
  [],
  "Consequence: original trajectory comparisons measure static state on "
  "this launch path until the unfreeze mechanism is found — the US-009 "
  "comparator flags affected pairs automatically.")

M("mec.instrumentation-sample-overlay", "substrate overlay sampling",
  "Live aggregates (age/cells/food) parse from the app's own sample-info "
  "text node every tick window; null reads are stall-counted.",
  "confirmed", "us003 read_state; us006 original_backend sampling loop",
  ["var.aggregate.cells", "var.aggregate.food_mass",
   "var.aggregate.age_hours"],
  exp_ids_by_tag("sampling"), "Age display uses slow sim-hours and lags — "
  "pid liveness checks are the reliable hang signal.")

# ---------------------------------------------------------------- validation

def validate() -> list[str]:
    problems: list[str] = []
    ids = [v["id"] for v in VARIABLES]
    if len(ids) != len(set(ids)):
        problems.append("duplicate variable ids")
    mec_ids = [m["id"] for m in MECHANICS]
    if len(mec_ids) != len(set(mec_ids)):
        problems.append("duplicate mechanic ids")
    var_set = set(ids)
    for m in MECHANICS:
        for vid in m["variables"]:
            if vid not in var_set:
                problems.append(f"{m['id']} references unknown variable {vid}")
    # experiment links must exist (or be flagged)
    known = set(CAT)
    for v in VARIABLES:
        for bucket in ("manipulated_by", "measured_by"):
            for eid in v["experiments"][bucket]:
                if eid not in known:
                    problems.append(f"{v['id']} links missing experiment {eid}")
    for m in MECHANICS:
        for eid in m["experiments"]:
            if eid not in known:
                problems.append(f"{m['id']} links missing experiment {eid}")
    return problems


def main() -> int:
    problems = validate()

    registry = {
        "registry_version": 1,
        "generated_by": "us008-registry/build_registry.py",
        "sources": {
            "reverse_engineering": ["PHYSICS_SPEC.md",
                                    "US-002-RE-REPORT.md",
                                    "us002-evidence/",
                                    "us004-runner/VARIABLES.md",
                                    "us004-runner/GAPS.md"],
            "experiments": "us007-catalog/experiments/ (+ coverage.json)",
            "measurements": ["us006-framework/results*/",
                             "us007-catalog/results-sample/"],
        },
        "status_vocab": list(STATUS_VOCAB),
        "variables": VARIABLES,
    }
    mechanics = {
        "registry_version": 1,
        "generated_by": "us008-registry/build_registry.py",
        "mechanics": MECHANICS,
    }
    (HERE / "registry.json").write_text(json.dumps(registry, indent=1),
                                        encoding="utf-8")
    (HERE / "mechanics.json").write_text(json.dumps(mechanics, indent=1),
                                         encoding="utf-8")

    # REGISTRY.md synthesis
    lines = [
        "# Cell Lab — Variable & Mechanics Registry (US-008)",
        "",
        f"{len(VARIABLES)} variables, {len(MECHANICS)} mechanics. "
        "Machine-readable: `registry.json`, `mechanics.json`. "
        "Regenerate: `python build_registry.py`.",
        "",
        "## Variables",
        "",
        "| id | status | orig read | orig write | rust | experiments (manip/meas) |",
        "|---|---|---|---|---|---|",
    ]
    for v in VARIABLES:
        o, r = v["access"]["original"], v["access"]["rust"]
        n_man = len(v["experiments"]["manipulated_by"])
        n_meas = len(v["experiments"]["measured_by"])
        lines.append(
            f"| `{v['id']}` | {v['status']} | {o['read']} | {o['write']} | "
            f"{r['read']}/{r['write']} | {n_man}/{n_meas} |")
    lines += ["", "## Mechanics", "",
              "| id | status | variables | experiments |",
              "|---|---|---|---|"]
    for m in MECHANICS:
        lines.append(f"| `{m['id']}` | {m['status']} | "
                     f"{len(m['variables'])} | {len(m['experiments'])} |")
    lines += ["", "## Visible gaps / unknowns (AC 10)", ""]
    for v in VARIABLES:
        if v["status"] != "confirmed" or v["uncertainty"]:
            note = v["uncertainty"] or f"status={v['status']}"
            if v["status"] != "confirmed":
                note = f"[{v['status']}] {note}"
            lines.append(f"- `{v['id']}`: {note}")
    for m in MECHANICS:
        if m["status"] != "confirmed":
            lines.append(f"- `{m['id']}`: [{m['status']}] "
                         f"{m['notes'] or ''}".rstrip())
    for p in problems:
        lines.append(f"- VALIDATION: {p}")
    lines.append("")
    (HERE / "REGISTRY.md").write_text("\n".join(lines), encoding="utf-8")

    print(f"registry built: {len(VARIABLES)} variables, "
          f"{len(MECHANICS)} mechanics")
    linked = sum(len(v['experiments']['manipulated_by']) +
                 len(v['experiments']['measured_by']) for v in VARIABLES)
    print(f"  experiment links: {linked}")
    if problems:
        print("VALIDATION PROBLEMS:")
        for p in problems:
            print(f"  - {p}")
        return 1
    print("  validation: clean")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())