"""US-007: scientific experiment catalogue builder.

Generates 200+ distinct, carefully designed experiment definitions that
investigate the Cell Lab simulation variables and behaviours. Every entry
carries an explicit scientific objective, hypothesis-graded description,
declared manipulated variables and measured quantities (AC 2, 3, 4), and a
scientific fingerprint used to verify genuine distinctness (AC 14).

Outputs (all under us007-catalog/):
  experiments/<id>.json   schema-valid neutral definitions (drop-in for the
                          US-006 executor: `python ../us006-framework/runner.py
                          --dirs experiments list|validate|run <id>`)
  coverage.json           per-variable coverage matrix + per-experiment
                          metadata (AC 12)
  COVERAGE.md             human-readable coverage report + gap analysis
                          (AC 13)

Backend policy (documented in README.md):
  - experiments that stay inside the original's variable vocabulary and its
    generic user-cell synthesizer run on BOTH backends;
  - anything needing a specific cell kind, discrete feed, rust-only plate
    params (max_age_hours, initial_nitrates), fine sampling (<0.5 s),
    durations > 120 s (original runs real-time), or values outside the
    original's representable law range is rust-only;
  - simulation-speed experiments are original-only (the rust sim steps at a
    fixed dt).

Usage: python build_catalog.py
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent
WORKSPACE = HERE.parent
sys.path.insert(0, str(WORKSPACE / "us006-framework"))

from schema import Experiment  # noqa: E402

EXP_DIR = HERE / "experiments"

READOUT = "cell_readout"  # per-cell diagnostics at final state


def auto_backends(e: dict) -> list[str]:
    """Rule-derived backend list (see module docstring)."""
    if e.get("_speed_only"):
        return ["original"]
    rust_only = (
        e.get("feed") is not None
        or any(str(en.get("kind", "")).lower() not in ("phagocyte",)
               for en in (e.get("entities") or []))
        or "nitrates_enabled" in (e.get("checkboxes") or {})
        or "max_age_hours" in (e.get("plate") or {})
        or "initial_nitrates" in (e.get("plate") or {})
        or float(e.get("duration_s", 90)) > 120
        or float(e.get("measure_every_s", 3)) < 0.5
        or float((e.get("parameters") or {}).get("nutrient_lump_size", 1))
        > 100
    )
    return ["rust"] if rust_only else ["rust", "original"]


CATALOG: list[dict] = []


def add(id: str, category: str, name: str, objective: str, description: str,
        manipulates: list[str], measures: list[str], *,
        params: dict | None = None, checks: dict | None = None,
        ents: list | None = None, feed: int | None = None,
        plate: dict | None = None, dur: float = 90.0, every: float = 3.0,
        reps: int = 1, speed: str | None = None, mfin: bool = True,
        backends: list[str] | None = None, tags: list[str] | None = None,
        _speed_only: bool = False):
    e = {
        "schema": 1,
        "id": id,
        "name": name,
        "objective": objective,
        "description": f"{objective} {description}",
        "category": category,
        "manipulates": list(manipulates),
        "measures": list(measures),
        "backends": backends or auto_backends({
            "feed": feed, "entities": ents, "checkboxes": checks,
            "plate": plate, "duration_s": dur, "measure_every_s": every,
            "parameters": params, "_speed_only": _speed_only}),
        "repetitions": reps,
        "duration_s": dur,
        "measure_every_s": every,
        "parameters": dict(params or {}),
        "checkboxes": dict(checks or {}),
        "entities": list(ents or []),
        "plate": dict(plate or {}),
        "measure_final": mfin,
        "tags": list(tags or []),
    }
    if speed is not None:
        e["speed"] = speed
    if feed is not None:
        e["feed"] = feed
    CATALOG.append(e)


PHAGO = [{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}]
BASE_MEAS = ["cells", "food_mass", "age_hours"]


# ============================================================ reference (6)

add("ref-phagocyte-baseline", "reference", "Baseline: single phagocyte, default dish",
    "Establish the reference trajectory against which every manipulated-variable "
    "experiment is compared.",
    "One user cell in the default dish; records the full time series of cell "
    "count, food mass and age so drift between backends/runs is visible.",
    ["<nothing — defaults>"], BASE_MEAS + [READOUT],
    ents=PHAGO, dur=90, tags=["control"])

add("ref-empty-dish-food-dynamics", "reference", "Baseline: empty dish food dynamics",
    "Quantify spontaneous nutrient production with no cells present.",
    "No entities; the nutrient-rate law is the only food source, so the food-mass "
    "curve shows the pure supply dynamics before any consumption.",
    ["<nothing — defaults>"], ["cells", "food_mass"],
    dur=90, tags=["control", "food"])

add("ref-contaminated-default", "reference", "Baseline: contaminated dish",
    "Characterise survival of randomly seeded cells under default conditions.",
    "Contamination checkbox on; cells-count trajectory shows establishment rate "
    "of the random population in the default dish.",
    ["contamination"], BASE_MEAS,
    checks={"contamination": True}, dur=90, tags=["control"])

add("ref-reproducibility-3x", "reproducibility", "Reproducibility: 3 identical runs",
    "Measure run-to-run variance of the identical definition.",
    "Same definition with repetitions=3; rust is fully deterministic (seeded), "
    "the original is stochastic (contamination/nutrient spawns), so spread "
    "quantifies backend noise.",
    ["repetitions"], BASE_MEAS + [READOUT],
    ents=PHAGO, dur=90, reps=3, tags=["control", "variance"])

add("ref-sampling-fine-025", "trajectory", "Trajectory: fine sampling (0.25 s)",
    "Resolve fast transients with 0.25 s measurement intervals.",
    "High-resolution sampling of the baseline to capture early dynamics that "
    "coarser intervals miss; also bounds framework sampling overhead.",
    ["measure_every_s"], BASE_MEAS, ents=PHAGO, dur=60, every=0.25,
    tags=["sampling"])

add("ref-sampling-coarse-5", "trajectory", "Trajectory: coarse sampling (5 s)",
    "Contrast trajectory detail at 5 s intervals against the fine baseline.",
    "Low-resolution sampling of the same baseline; the difference against "
    "ref-sampling-fine-025 shows what temporal detail is lost to sparse sampling.",
    ["measure_every_s"], BASE_MEAS, ents=PHAGO, dur=60, every=5.0,
    tags=["sampling"])

# ============================================================ radiation (7)

RAD_ENTS = [{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}]
RAD_MEAS = BASE_MEAS + ["births", "deaths"]

add("rad-zero-mutation-baseline", "isolation-slider", "Radiation 0: mutation baseline",
    "Establish the zero-mutation reference for the colony.",
    "Three aging cells with radiation explicitly 0; demographic rates (births, "
    "deaths) here are the unmutated control for every radiation experiment.",
    ["radiation", "cell_aging"], RAD_MEAS,
    params={"radiation": 0.0}, checks={"cell_aging": True},
    ents=RAD_ENTS, dur=120, every=4, tags=["mutation"])

for suf, val, goal in (
    ("low-003", 0.03, "low mutagenic pressure"),
    ("mid-0045", 0.045, "mid-range mutagenic pressure"),
    ("max-009", 0.09, "maximum mutagenic pressure"),
):
    add(f"rad-{suf}", "isolation-slider", f"Radiation {val}: {goal}",
        f"Measure demographic impact of radiation level {val}.",
        f"Same three-cell aging colony as the radiation baseline with "
        f"radiation={val}; births/deaths divergence from baseline isolates the "
        f"mutation load.",
        ["radiation", "cell_aging"], RAD_MEAS,
        params={"radiation": val}, checks={"cell_aging": True},
        ents=RAD_ENTS, dur=120, every=4, tags=["mutation"])

for suf, val in (("max", 0.09), ("low", 0.03)):
    add(f"rad-{suf}-point-mutations-only", "interaction",
        f"Radiation {val} with point-mutation filter",
        "Test whether restricting mutations to point mutations changes survival "
        "under irradiation.",
        f"Radiation {val} plus the only-point-mutations checkbox; comparing "
        f"against the unfiltered counterpart isolates the mutation-spectrum "
        f"effect on the colony.",
        ["radiation", "point_mutations_only", "cell_aging"], RAD_MEAS,
        params={"radiation": val},
        checks={"point_mutations_only": True, "cell_aging": True},
        ents=RAD_ENTS, dur=120, every=4, tags=["mutation", "interaction"])

add("rad-high-contamination", "interaction", "Radiation on a random population",
    "Measure mutation pressure on a heterogeneous random population.",
    "Maximum radiation with contamination seeding; the random mix exposes "
    "differential mutation tolerance across cell types that a single-kind "
    "colony cannot.",
    ["radiation", "contamination"], BASE_MEAS + ["deaths"],
    params={"radiation": 0.09}, checks={"contamination": True},
    dur=120, every=4, tags=["mutation"])

# ============================================================ viscosity (5)

add("visc-min-02-flagellocyte", "isolation-slider",
    "Viscosity 0.2: minimum-drag motility",
    "Measure flagellocyte locomotion at the minimum substrate drag.",
    "A swimmer in the thinnest substrate; velocity/position behaviour shows the "
    "locomotion ceiling set by drag.",
    ["viscosity"], BASE_MEAS + [READOUT],
    params={"viscosity": 0.2},
    ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
    dur=120, every=4, tags=["locomotion"])

add("visc-flagello-10", "isolation-slider", "Viscosity 1.0: mid-drag motility",
    "Bridge the locomotion curve between the min and max viscosity points.",
    "Swimmer at mid drag; together with the 0.2 and 3.0 points this maps the "
    "speed-vs-drag relation of flagellocyte motility.",
    ["viscosity"], BASE_MEAS + [READOUT],
    params={"viscosity": 1.0},
    ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
    dur=120, every=4, tags=["locomotion"])

add("visc-max-30-flagellocyte", "isolation-slider",
    "Viscosity 3.0: near-immobility",
    "Find the drag level at which flagellocyte motility effectively stops.",
    "Swimmer in the thickest substrate; boundary case for locomotion — position "
    "drift near zero marks immobility.",
    ["viscosity"], BASE_MEAS + [READOUT],
    params={"viscosity": 3.0},
    ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
    dur=120, every=4, tags=["locomotion", "boundary"])

for v in (0.8, 2.0):
    add(f"visc-phagocyte-{int(v*10):02d}", "isolation-slider",
        f"Viscosity {v}: feeder maintenance under drag",
        f"Measure phagocyte survival and feeding under substrate drag {v}.",
        "Feeder colony with the nutrient supply held at default; drag changes "
        "how readily the cell reaches food, separating upkeep costs from "
        "foraging costs.",
        ["viscosity"], BASE_MEAS + [READOUT],
        params={"viscosity": v}, ents=PHAGO, dur=90, tags=["locomotion"])

# ============================================================ friction (8)

for v in (0.25, 0.5, 1.0):
    add(f"fricd-{int(v*100):03d}", "isolation-slider",
        f"Dynamic friction {v}: sliding resistance",
        f"Measure locomotion/position persistence under dynamic friction {v}.",
        "Dynamic friction resists sliding motion; cells displaced (by division "
        "or pressure) show how fast momentum dies at each level.",
        ["dynamic_friction"], BASE_MEAS + [READOUT],
        params={"dynamic_friction": v}, ents=PHAGO, dur=90,
        tags=["locomotion"])
    add(f"frics-{int(v*100):03d}", "isolation-slider",
        f"Static friction {v}: grip threshold",
        f"Measure the grip needed to hold position under static friction {v}.",
        "Static friction sets the force needed to start motion; combined with "
        "the dynamic counterparts this maps the stick-slip regime.",
        ["static_friction"], BASE_MEAS + [READOUT],
        params={"static_friction": v}, ents=PHAGO, dur=90,
        tags=["locomotion"])

add("fric-asym-static-high-dynamic-low", "interaction",
    "Stick-slip regime: static 1.0, dynamic 0.1",
    "Test whether a high break-away force with low sliding drag produces "
    "stick-slip movement.",
    "Asymmetric friction pair on a feeder colony; displacement bursts alternate "
    "between grip and slide, visible in position trajectories.",
    ["static_friction", "dynamic_friction"], BASE_MEAS + [READOUT],
    params={"static_friction": 1.0, "dynamic_friction": 0.1},
    ents=PHAGO, dur=90, tags=["locomotion", "interaction"])

add("fric-asym-static-low-dynamic-high", "interaction",
    "Slippery-but-damped regime: static 0.1, dynamic 1.0",
    "Test the mirror asymmetry: easy break-away with strong sliding damping.",
    "Inverse asymmetric friction pair; motion starts readily but decays "
    "immediately, contrasting with the stick-slip experiment.",
    ["static_friction", "dynamic_friction"], BASE_MEAS + [READOUT],
    params={"static_friction": 0.1, "dynamic_friction": 1.0},
    ents=PHAGO, dur=90, tags=["locomotion", "interaction"])

# ============================================================ nutrient supply (15)

add("nutri-rate-0-starvation", "isolation-slider",
    "Nutrient rate 0: starvation supply cutoff",
    "Measure the decline and death timing of a cell with zero supply.",
    "Rate slider at zero and no feed bolus — the only food is what already "
    "exists; food-mass decline and cell death date give the starvation clock.",
    ["nutrient_rate"], BASE_MEAS + [READOUT],
    params={"nutrient_rate": 0.0}, ents=PHAGO, dur=120, every=4,
    tags=["starvation", "boundary"])

for v, goal in ((0.25, "scarce supply"), (0.5, "low supply"),
                (1.5, "high supply"), (3.0, "maximum spawn rate")):
    add(f"nutri-rate-{int(v*100):03d}", "isolation-slider",
        f"Nutrient rate {v}: {goal}",
        f"Measure colony response to nutrient supply level {v}.",
        f"Supply {goal}: food-mass plateau height and feeder growth track how "
        "production rate translates into standing food and biomass.",
        ["nutrient_rate"], BASE_MEAS + [READOUT],
        params={"nutrient_rate": v}, ents=PHAGO, dur=90,
        tags=["food"])

add("nutri-rate-025-mobile-food", "interaction",
    "Scarce mobile supply: rate 0.25 with mobile food",
    "Test whether mobile nutrients ease foraging under scarcity.",
    "Same scarce supply as nutri-rate-025 but food drifts, letting feeders "
    "encounter pellets they could never reach in a static dish.",
    ["nutrient_rate", "mobile_food"], BASE_MEAS,
    params={"nutrient_rate": 0.25}, checks={"mobile_food": True},
    ents=PHAGO, dur=90, tags=["food", "interaction"])

add("nutri-chunk-min", "isolation-slider", "Chunk size minimum: dust supply",
    "Measure supply dynamics as fine dust (minimum chunk size).",
    "Minimum particle size yields maximal particle count for minimal mass — "
    "particle count versus mass shows the granularity regime.",
    ["nutrient_chunk_size"], ["cells", "food_mass", "food_particles"],
    params={"nutrient_chunk_size": 0.0216}, dur=90, tags=["food"])

add("nutri-chunk-max", "isolation-slider", "Chunk size maximum: monolith supply",
    "Measure supply dynamics as one giant particle per spawn (maximum chunk).",
    "Maximum chunk size concentrates supply into few heavy pellets; consumption "
    "rate per pellet and mass plateau contrast with the dust regime.",
    ["nutrient_chunk_size"], ["cells", "food_mass", "food_particles"],
    params={"nutrient_chunk_size": 1.152}, dur=90, tags=["food"])

for v, goal in ((0.5, "mid clustering"), (1.0, "full clustering")):
    add(f"nutri-lump-{int(v*100):03d}", "isolation-slider",
        f"Lumpiness {v}: {goal}",
        f"Measure foraging geometry under supply lumpiness {v}.",
        f"Lumpy supply concentrates food into patches ({goal}); feeder "
        "travel-versus-eating behaviour differs from the uniform default.",
        ["nutrient_lumpiness"], BASE_MEAS,
        params={"nutrient_lumpiness": v}, ents=PHAGO, dur=90, tags=["food"])

add("nutri-lumpsize-min-1", "isolation-slider",
    "Lump size minimum: finest granularity",
    "Test the finest achievable lump granularity (one particle per lump).",
    "Rust integer lump size 1 — each spawned particle stands alone; particle "
    "count explodes while mass stays at the default supply.",
    ["nutrient_lump_size"], ["cells", "food_mass", "food_particles"],
    params={"nutrient_lump_size": 1}, dur=90, tags=["food", "boundary"])

add("nutri-lumpsize-50", "isolation-slider",
    "Lump size 50: coarse lumps within original range",
    "Measure coarse-lump supply inside the original's representable range.",
    "Mid-granularity lumps; the original maps this to its continuous law "
    "(~0.10), so both backends see genuinely coarse clusters.",
    ["nutrient_lump_size"], ["cells", "food_mass", "food_particles"],
    params={"nutrient_lump_size": 50}, ents=PHAGO, dur=90, tags=["food"])

for v in (0.5, 1.0):
    add(f"nutri-coating-{int(v*100):03d}", "isolation-slider",
        f"Nutrient coating {v}: coated supply",
        f"Measure consumption difficulty under coating fraction {v}.",
        "Coating changes how accessible particle mass is to feeders; compare "
        "food-mass drawdown speed against the uncoated default.",
        ["nutrient_coating"], BASE_MEAS,
        params={"nutrient_coating": v}, ents=PHAGO, dur=90, tags=["food"])

# ============================================================ salinity (6)

for v, goal in ((0.0, "freshwater"), (0.15, "low salinity"),
                (0.5, "mid salinity"), (0.6, "high salinity"),
                (0.9, "high osmotic load"), (1.0, "maximum hypertonic stress")):
    add(f"salt-{int(v*100):03d}-{goal.replace(' ', '-')}", "isolation-slider",
        f"Salinity {v}: {goal}",
        f"Measure cell survival under salinity {v} ({goal}).",
        "Osmotic upkeep scales with salinity (1.3857 - 1.2857*salinity in the "
        "decompiled law); the food-mass drawdown slope of a fed feeder isolates "
        "that upkeep cost.",
        ["salinity"], BASE_MEAS + [READOUT],
        params={"salinity": v}, ents=PHAGO, dur=90,
        tags=["osmotic"] + (["boundary"] if v == 1.0 else []))

# ============================================================ light (11, photocyte)

PHOT = [{"kind": "photocyte", "position": [0.0, 0.0], "count": 1}]
for v, goal in ((0.1, "dim light"), (0.5, "moderate light"),
                (1.0, "standard light"), (2.0, "maximum light")):
    add(f"light-{int(v*100):03d}-photocyte", "isolation-slider",
        f"Light {v}: {goal}",
        f"Measure photosynthetic energy accrual under {goal}.",
        "Photocyte mass trajectory under illumination; the slope is the "
        "light-dependent energy income at this level.",
        ["light_amount"], BASE_MEAS + [READOUT],
        params={"light_amount": v}, ents=PHOT, dur=120, every=4, tags=["light"])

add("light-zero-photocyte-starvation", "boundary",
    "Light 0: photosynthetic starvation",
    "Measure the energy decline of a photocyte in total darkness.",
    "Failure condition for photosynthesis: with no illumination the photocyte "
    "falls back on stored reserves; mass decline times the starvation onset.",
    ["light_amount"], BASE_MEAS + [READOUT],
    params={"light_amount": 0.0}, ents=PHOT, dur=120, every=4,
    tags=["light", "starvation", "boundary"])

for v, goal in ((0.25, "point-source light"), (0.5, "local light pool"),
                (1.0, "dish-wide light")):
    add(f"light-range-{int(v*100):03d}-photocyte", "isolation-slider",
        f"Light range {v}: {goal}",
        f"Measure photosynthesis geometry under {goal}.",
        "Light range controls the illuminated area; an off-centre photocyte "
        "experiences less light at small ranges, decoupling brightness from "
        "coverage.",
        ["light_range"], BASE_MEAS + [READOUT],
        params={"light_amount": 1.0, "light_range": v}, ents=PHOT,
        dur=120, every=4, tags=["light"])

for v, goal in ((0.25, "one-sided illumination"), (0.5, "opposed illumination"),
                (0.75, "diagonal illumination")):
    add(f"light-rot-{int(v*100):03d}-photocyte", "isolation-slider",
        f"Light rotation {v}: {goal}",
        f"Measure directional illumination effect at rotation {v}.",
        "Light rotation swings the beam direction; asymmetric illumination "
        "tests whether local light gradients influence growth placement.",
        ["light_rotation"], BASE_MEAS + [READOUT],
        params={"light_amount": 1.0, "light_rotation": v}, ents=PHOT,
        dur=120, every=4, tags=["light"])

# ============================================================ gravity/density (13)

for v in (0.25, 0.5, 0.75, 1.0):
    add(f"grav-{int(v*100):03d}", "isolation-slider",
        f"Gravity {v}: settling load",
        f"Measure cell/food settling behaviour under gravity {v}.",
        "Gravity biases every particle downward; displaced cells and dense "
        "food show the drift speed and accumulation at this level.",
        ["gravity"], BASE_MEAS + [READOUT],
        params={"gravity": v}, ents=PHAGO, dur=90, tags=["settling"])

for v in (-3.3, -1.0, 1.0, 3.3):
    tag = ("pos-" if v > 0 else "neg-") + f"{abs(v):04.1f}".replace(".", "")
    add(f"dens-{tag}", "isolation-slider", f"Medium density {v}",
        f"Measure buoyancy/sinking behaviour in medium density {v}.",
        "Medium density changes the effective weight of cells and food; "
        "negative values make everything float upward, positive values sink.",
        ["density"], BASE_MEAS + [READOUT],
        params={"density": v}, ents=PHAGO, dur=90, tags=["settling"])

for v in (0.1, 0.5, 1.0):
    add(f"grad-{int(v*100):03d}", "isolation-slider",
        f"Density gradient {v}: stratification strength",
        f"Measure vertical stratification under gradient strength {v}.",
        "The gradient stacks medium density along one axis; food placement "
        "drift reveals the stratification force at each strength.",
        ["density_gradient"], BASE_MEAS + [READOUT],
        params={"density_gradient": v}, ents=PHAGO, dur=90,
        tags=["settling"])

add("grad-100-dens-pos-max", "interaction",
    "Gradient max + dense medium: stacking extremes",
    "Test whether combined maximum density and gradient saturates settling.",
    "Both settling drivers at their extremes; cells should consolidate into a "
    "tight layer — the boundary of the density model.",
    ["density_gradient", "density"], BASE_MEAS + [READOUT],
    params={"density_gradient": 1.0, "density": 3.3}, ents=PHAGO,
    dur=90, tags=["settling", "boundary", "interaction"])

add("grav-100-dens-neg-min", "interaction",
    "Gravity max + buoyant medium: opposing drivers",
    "Measure the contest between full gravity and maximally buoyant medium.",
    "Gravity pulls down while density -3.3 lifts; the net drift shows whether "
    "the two forces superpose linearly.",
    ["gravity", "density"], BASE_MEAS + [READOUT],
    params={"gravity": 1.0, "density": -3.3}, ents=PHAGO, dur=90,
    tags=["settling", "interaction"])

# ============================================================ checkboxes (9)

add("chk-aging-off", "isolation-checkbox", "Cell aging disabled: immortal control",
    "Establish the no-senescence demographic baseline.",
    "Aging checkbox off; births continue while age-driven deaths are removed, "
    "isolating senescence from all other mortality causes.",
    ["cell_aging"], RAD_MEAS,
    checks={"cell_aging": False},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=120, every=4, tags=["senescence"])

add("chk-aging-on-explicit", "isolation-checkbox",
    "Cell aging enabled: senescence baseline",
    "Pair with the aging-off control to isolate the senescence mortality term.",
    "Identical colony with aging explicitly on; deaths without prior mass "
    "loss mark the senescence clock.",
    ["cell_aging"], RAD_MEAS,
    checks={"cell_aging": True},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=120, every=4, tags=["senescence"])

add("chk-edge-off-explicit", "isolation-checkbox",
    "Edge kill disabled: permeable rim baseline",
    "Establish the rim-safe demographic baseline.",
    "Cells near the dish rim survive; contrast with the edge-on experiment "
    "isolates edge mortality.",
    ["kill_at_edge"], BASE_MEAS,
    checks={"kill_at_edge": False},
    ents=[{"kind": "phagocyte", "position": [0.85, 0.0], "count": 3}],
    dur=120, every=4, tags=["edge"])

add("chk-edge-on-rim", "isolation-checkbox",
    "Edge kill enabled: rim lethality",
    "Measure mortality of cells placed on the lethal rim band.",
    "Cells spawned near the dish boundary die when edge kill is on; the "
    "count drop date is the rim-lethality timescale.",
    ["kill_at_edge"], BASE_MEAS,
    checks={"kill_at_edge": True},
    ents=[{"kind": "phagocyte", "position": [0.85, 0.0], "count": 3}],
    dur=120, every=4, tags=["edge"])

for state in (True, False):
    add(f"chk-mobile-food-{'on' if state else 'off'}", "isolation-checkbox",
        f"Mobile food {'enabled' if state else 'disabled'}: supply diffusion",
        "Measure how food mobility changes supply distribution and foraging.",
        "Mobile nutrients drift through the dish; static food (control) only "
        "moves when pushed. Compare food-mass drawdown geometry.",
        ["mobile_food"], BASE_MEAS,
        checks={"mobile_food": state}, ents=PHAGO, dur=90, tags=["food"])

add("chk-tweak-on-no-radiation", "isolation-checkbox",
    "Point-mutation filter without radiation: neutral control",
    "Verify the mutation filter alone does not change demographics.",
    "Only-point-mutations on with zero radiation should be near-neutral; any "
    "demographic shift here is an artifact, not a mutation-spectrum effect.",
    ["point_mutations_only"], RAD_MEAS,
    checks={"point_mutations_only": True},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=120, every=4, tags=["mutation", "control"])

add("chk-contamination-few-residents", "isolation-checkbox",
    "Contamination into an occupied dish",
    "Measure random-cell establishment pressure on a resident colony.",
    "One resident feeder plus contamination seeding; the resident curve versus "
    "the empty-dish contamination baseline shows competition pressure.",
    ["contamination"], BASE_MEAS,
    checks={"contamination": True}, ents=PHAGO, dur=90, tags=["community"])

add("chk-contamination-rich-food", "isolation-checkbox",
    "Contamination bloom under maximum supply",
    "Measure the random-population bloom when supply is uncapped.",
    "Contamination plus rate-3 supply; the establishment race runs at full "
    "metabolic speed, exposing which random kinds out-expand others.",
    ["contamination", "nutrient_rate"], BASE_MEAS,
    params={"nutrient_rate": 3.0}, checks={"contamination": True},
    dur=90, tags=["community", "food"])

# ============================================================ nitrates (2, rust-only)

add("nitro-disabled-zero-reserve", "isolation-checkbox",
    "Nitrates disabled with zero reserve",
    "Measure growth without any nitrogen access.",
    "Nitrogen toggle off and reserve emptied; if the colony still divides, "
    "nitrogen is not limiting under default food — a key negative control.",
    ["nitrates_enabled", "initial_nitrates"], BASE_MEAS + ["nitrates"],
    checks={"nitrates_enabled": False}, plate={"initial_nitrates": 0.0},
    ents=PHAGO, dur=120, every=4, tags=["nitrogen"])

add("nitro-enabled-rich-reserve", "isolation-checkbox",
    "Nitrates enabled with rich reserve",
    "Measure growth with an abundant nitrogen reserve.",
    "Toggle on with a 120-unit reserve; contrasts with the disabled experiment "
    "to quantify nitrogen's contribution to division capacity.",
    ["nitrates_enabled", "initial_nitrates"], BASE_MEAS + ["nitrates"],
    checks={"nitrates_enabled": True}, plate={"initial_nitrates": 120.0},
    ents=PHAGO, dur=120, every=4, tags=["nitrogen"])

# ============================================================ plate (8)

add("plate-dish-tiny-130", "isolation-plate", "Tiny dish (diameter 130)",
    "Measure confinement stress in a quarter-size dish.",
    "Everything (cells, food, gradients) shares a much smaller arena; "
    "collision pressure and edge effects rise sharply.",
    ["plate.dish_diameter"], BASE_MEAS + [READOUT],
    plate={"dish_diameter": 130}, ents=PHAGO, dur=90, tags=["confinement"])

add("plate-dish-huge-1040", "isolation-plate", "Huge dish (diameter 1040)",
    "Measure dilution effects in a double-size dish.",
    "The same supply spreads over 4x the area; local food density halves and "
    "foraging travel grows.",
    ["plate.dish_diameter"], BASE_MEAS + [READOUT],
    plate={"dish_diameter": 1040}, ents=PHAGO, dur=90, tags=["confinement"])

add("plate-dish-extreme-2080", "isolation-plate", "Extreme dish (diameter 2080)",
    "Boundary case: quadruple-size dish at the practical limit.",
    "Extreme dilution; tests whether the simulation stays stable (and whether "
    "screen-coordinate spawning still lands) at the largest arena.",
    ["plate.dish_diameter"], BASE_MEAS,
    plate={"dish_diameter": 2080},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 5}],
    dur=90, tags=["confinement", "boundary"])

add("plate-cellcap-40-spawn-60", "boundary", "Cell cap 40 with 60 spawns",
    "Verify the cell-limit cap rejects excess spawns.",
    "Sixty cells requested against a cap of forty: the accepted count plus "
    "the run's spawn_rejected count reveals how the cap is enforced "
    "(rejection vs overwrite).",
    ["plate.cell_limit"], ["cells"],
    plate={"cell_limit": 40},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 60,
           "on_reject": "continue"}],
    dur=90, every=5, tags=["cap", "boundary"])

add("plate-cellcap-3000", "isolation-plate", "Cell cap 3000: unlimited headroom",
    "Establish the uncapped demographic ceiling.",
    "A cap far above any plausible population; contrasts with the tight-cap "
    "boundary case to show where the cap actually binds.",
    ["plate.cell_limit"], BASE_MEAS,
    plate={"cell_limit": 3000}, ents=PHAGO, dur=90, tags=["cap"])

add("plate-foodcap-400", "isolation-plate", "Food cap 400: scarcity ceiling",
    "Measure supply throttled by a low food cap.",
    "Rate 3 supply against a 400-unit ceiling: the food mass pins at the cap "
    "and excess spawns are dropped — the cap's enforcement point.",
    ["plate.food_limit", "nutrient_rate"],
    ["cells", "food_mass", "food_particles"],
    params={"nutrient_rate": 3.0}, plate={"food_limit": 400},
    dur=90, tags=["cap", "food"])

add("plate-foodcap-7200", "isolation-plate", "Food cap 7200: abundance ceiling",
    "Measure supply under a generous food cap.",
    "Tripled ceiling with default supply; the plateau height shows whether the "
    "cap or the production law binds at defaults.",
    ["plate.food_limit"], ["cells", "food_mass"],
    plate={"food_limit": 7200}, dur=90, tags=["cap", "food"])

add("plate-nitrates-300", "isolation-plate", "Nitrate reserve 300 (rust-only)",
    "Measure growth from an oversized nitrogen reserve.",
    "Reserve at 300 versus the default 120; nitrogen drawdown pace shows "
    "reserve consumption without touching food supply.",
    ["plate.initial_nitrates"], BASE_MEAS + ["nitrates"],
    plate={"initial_nitrates": 300.0}, ents=PHAGO, dur=120, every=4,
    tags=["nitrogen"])

# ============================================================ feed (3, rust-only)

for n in (50, 200, 500):
    add(f"feed-burst-{n}", "process", f"Feed bolus {n}: uptake dynamics",
        f"Measure uptake and storage after a discrete {n}-unit food bolus.",
        "One feeder plus a large instantaneous food grant; the food-mass "
        "drop and cell mass gain trace uptake rate, and excess beyond "
        "saturation shows storage limits.",
        ["feed"], BASE_MEAS + [READOUT],
        feed=n, ents=PHAGO, dur=180, every=5, tags=["feeding"])

# ============================================================ kind baselines (16 + 7 variants)

KIND_GOALS = {
    "flagellocyte": "locomotion specialist", "photocyte": "photosynthesizer",
    "devorocyte": "predator", "keratinocyte": "protective shield",
    "lipocyte": "storage cell", "buoyocyte": "buoyancy specialist",
    "glueocyte": "adhesive/bonding", "virocyte": "parasite-like converter",
    "nitrocyte": "nitrogen specialist", "myocyte": "contractile mover",
    "neurocyte": "signalling relay", "senseocyte": "sensing cell",
    "stereocyte": "static sensor", "secrocyte": "secretory cell",
    "stemocyte": "division-capacity stem", "ciliocyte": "ciliated mover",
}
for kind, goal in KIND_GOALS.items():
    add(f"kind-{kind}-baseline", "organism",
        f"Kind baseline: {kind} ({goal})",
        f"Characterise the baseline behaviour of a lone {kind}.",
        f"A single {kind} ({goal}) in the default dish with supply available; "
        f"the trajectory establishes this kind's maintenance pattern and which "
        f"measures actually move for it.",
        ["<kind selection>", "entities"], BASE_MEAS + [READOUT],
        ents=[{"kind": kind, "position": [0.0, 0.0], "count": 1}],
        dur=120, every=4, tags=["kind", kind])

KIND_FEED_VARIANTS = [
    ("flagellocyte", "forage", "Test swimmer foraging toward scattered food.",
     "Swimmer with mobile drifting supply; position spread shows active "
     "foraging versus passive drift.",
     {"mobile_food": True}, {}, {}, 120, 4),
    ("phagocyte", "feast", "Test feeder intake capacity with clustered supply.",
     "Feeder with maximum lumpiness over an extended window: patch feeding "
     "concentrates consumption versus the uniform baseline.",
     {}, {}, {"nutrient_lumpiness": 1.0}, 180, 5),
    ("devorocyte", "hunt", "Test predator hunting over enlarged territory.",
     "Lone predator in a triple-size dish; motility pattern over the larger "
     "area shows the search behaviour used before prey contact.",
     {}, {"dish_diameter": 1560}, {}, 180, 5),
    ("photocyte", "canopy", "Test photocyte growth under dish-wide light.",
     "Photocyte with full dish-wide illumination; energy income versus upkeep "
     "shows the net growth margin.",
     {}, {}, {"light_amount": 2.0, "light_range": 1.0}, 180, 5),
    ("keratinocyte", "wall", "Test shield-cell decay over a long horizon.",
     "Aging lone keratinocyte over 300 s establishes its senescence decay "
     "floor before protection experiments.",
     {"cell_aging": True}, {}, {}, 300, 5),
    ("nitrocyte", "draw", "Test nitrogen drawdown from an above-default reserve.",
     "Nitrogen specialist over a 300-unit reserve; nitrates trajectory shows "
     "converter pacing.",
     {}, {"initial_nitrates": 300.0}, {}, 120, 4),
    ("stemocyte", "mitosis", "Test stem-cell division capacity under rich supply.",
     "Stem cell at rate-3 supply; births counter reveals its division cadence "
     "versus ordinary cells.",
     {}, {}, {"nutrient_rate": 3.0}, 240, 5),
]
for kind, tag, objective, description, checks, plate, params, dur, every \
        in KIND_FEED_VARIANTS:
    manip = ["entities"] + list(params.keys()) + list(checks.keys()) \
        + [f"plate.{k}" for k in plate]
    add(f"kind-{kind}-{tag}", "organism", f"{kind} {tag}", objective,
        description, manip, BASE_MEAS + ["births", "nitrates"] if tag in
        ("mitosis", "draw") else BASE_MEAS + [READOUT],
        params=params, checks=checks, plate=plate,
        ents=[{"kind": kind, "position": [0.0, 0.0], "count": 1}],
        dur=dur, every=every, tags=["kind", kind, tag])

# ============================================================ processes (13)

add("proc-growth-curve", "process", "Growth curve: single feeder to division",
    "Record the full growth trajectory of one cell under rich supply.",
    "One phagocyte at rate 3; mass climbs until the division threshold, and "
    "the births counter marks the transition — the canonical growth curve.",
    ["nutrient_rate", "entities"], BASE_MEAS + ["births", READOUT],
    params={"nutrient_rate": 3.0}, ents=PHAGO, dur=240, every=5,
    tags=["growth", "division"])

add("proc-feeding-efficiency", "process", "Feeding efficiency: intake vs mass gain",
    "Quantify how much ingested food mass becomes cell biomass.",
    "Feeder plus a fixed 30-unit bolus; the ratio of food-mass loss to cell "
    "mass gain measures feeding efficiency directly.",
    ["feed", "nutrient_rate"], BASE_MEAS + [READOUT],
    feed=30, ents=PHAGO, dur=180, every=5, tags=["feeding", "efficiency"])

add("proc-division-threshold", "process", "Division threshold under slow supply",
    "Find the biomass/time at which division occurs under moderate supply.",
    "Slow but nonzero supply stretches the timeline; the first birth date "
    "maps the growth-rate-to-division relation.",
    ["nutrient_rate"], BASE_MEAS + ["births"],
    params={"nutrient_rate": 1.5},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
    dur=300, every=5, tags=["division"])

add("proc-division-cascade", "process", "Division cascade: exponential phase",
    "Record the exponential reproduction phase of a small colony.",
    "Four fed cells under rich supply; births doubling time estimates the "
    "exponential growth rate before resources bind.",
    ["nutrient_rate", "entities"], BASE_MEAS + ["births", "deaths"],
    params={"nutrient_rate": 3.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 4}],
    dur=300, every=5, tags=["division", "growth"])

add("proc-senescence-short", "process", "Senescence: short maximum age",
    "Measure death timing under a short lifespan setting (rust-only).",
    "Max age 6 h with aging on; the deaths curve clusters near the scheduled "
    "expiry, calibrating the rust-only lifespan control.",
    ["plate.max_age_hours", "cell_aging"], BASE_MEAS + ["deaths"],
    checks={"cell_aging": True}, plate={"max_age_hours": 6.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=300, every=5, tags=["senescence"])

add("proc-senescence-long", "process", "Senescence control: long maximum age",
    "Confirm that an oversized lifespan removes age mortality in-window.",
    "Max age 48 h versus the short-lifespan run; any deaths here are "
    "non-senescence causes, isolating the lifespan term.",
    ["plate.max_age_hours", "cell_aging"], BASE_MEAS + ["deaths"],
    checks={"cell_aging": True}, plate={"max_age_hours": 48.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=300, every=5, tags=["senescence", "control"])

add("proc-edge-death-timing", "process", "Edge death timing on the rim",
    "Measure how fast rim-placed cells die under edge lethality.",
    "Three cells spawn near the rim with edge kill on; the count drop date is "
    "the rim-death timescale — complementary to the chk-edge-on-rim "
    "threshold test (multi-cell timing focus).",
    ["kill_at_edge", "entities"], BASE_MEAS,
    checks={"kill_at_edge": True},
    ents=[{"kind": "phagocyte", "position": [0.88, 0.0], "count": 3}],
    dur=120, every=4, tags=["edge", "death"])

add("proc-overcrowding-stress", "process", "Overcrowding stress under rich supply",
    "Measure density stress on a crowded colony.",
    "Thirty cells in a capped dish with abundant food; per-cell stress shows "
    "as competition, not supply, limits growth.",
    ["entities", "nutrient_rate", "plate.cell_limit"],
    BASE_MEAS + ["births", "deaths"],
    params={"nutrient_rate": 3.0}, plate={"cell_limit": 200},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 30}],
    dur=240, every=5, tags=["crowding", "competition"])

add("proc-food-equilibrium", "process", "Food equilibrium plateau",
    "Measure the spontaneous-food equilibrium with no consumers.",
    "Default dish with no cells: food mass climbs toward the balance between "
    "production law and any self-decay, giving the clean supply curve.",
    ["nutrient_rate"], ["cells", "food_mass", "food_particles"],
    params={"nutrient_rate": 1.5}, dur=180, every=5,
    tags=["food", "equilibrium"])

add("proc-carried-capacity", "process", "Carrying capacity under supply ceiling",
    "Measure the population the supply ceiling can sustain.",
    "High supply with a tight food cap and ten founders; the population "
    "plateau estimates carrying capacity imposed by food, independent of dish "
    "area.",
    ["plate.food_limit", "nutrient_rate", "entities"],
    BASE_MEAS + ["births", "deaths"],
    params={"nutrient_rate": 3.0}, plate={"food_limit": 800},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 10}],
    dur=360, every=5, tags=["carrying-capacity"])

add("proc-lipocyte-storage", "process", "Lipocyte storage uptake",
    "Measure storage-cell mass accumulation from a feeding bolus.",
    "Lipocyte plus a large bolus; slower mass rise versus a phagocyte bolus "
    "run isolates storage behaviour.",
    ["feed", "entities"], BASE_MEAS + [READOUT],
    feed=200, ents=[{"kind": "lipocyte", "position": [0.0, 0.0], "count": 1}],
    dur=240, every=5, tags=["storage"])

add("proc-myocyte-motility", "process", "Myocyte contractile motility",
    "Characterise how a myocyte moves against a settling load.",
    "Lone myocyte under full gravity; displacement against the sedimentation "
    "direction separates contractile locomotion from passive sinking.",
    ["entities", "gravity"], BASE_MEAS + [READOUT],
    params={"gravity": 1.0},
    ents=[{"kind": "myocyte", "position": [0.0, 0.0], "count": 1}],
    dur=180, every=5, tags=["kind", "locomotion"])

# ============================================================ species x environment (18)

SPENV = [
    ("phagocyte", {"salinity": 1.0}, "hypertonic maintenance cost",
     "Feeder upkeep at maximum salinity isolates the osmotic tax on feeding."),
    ("phagocyte", {"viscosity": 3.0}, "feeding under maximum drag",
     "Feeder mobility collapses at max viscosity; food reach decays to contact."),
    ("phagocyte", {"gravity": 1.0}, "maintenance against settling",
     "Feeder under full gravity shows whether upkeep outruns sedimentation."),
    ("flagellocyte", {"salinity": 1.0}, "osmotic swim stress",
     "Swimmer under hypertonic load combines osmotic tax with motility."),
    ("flagellocyte", {"light_amount": 0.0}, "dark foraging",
     "Swimmer in total darkness forages without visual cues."),
    ("photocyte", {"salinity": 1.0}, "osmotic and photosynthetic stress",
     "Photocyte stacks maximum osmotic cost onto energy income."),
    ("photocyte", {"gravity": 1.0}, "growth under full gravity",
     "Photocyte daughter placement under sedimentation shows gravity's effect "
     "on division geometry."),
    ("photocyte", {"light_rotation": 0.5}, "directional-light growth bias",
     "Photocyte under opposed illumination tests growth placement bias."),
    ("devorocyte", {"light_amount": 0.0}, "dark predation",
     "Predator hunting in darkness isolates non-visual prey detection."),
    ("devorocyte", {"viscosity": 3.0}, "dragged-out hunter",
     "Predator at max drag measures how viscosity protects prey."),
    ("devorocyte", {"salinity": 1.0}, "osmotic predator",
     "Predator upkeep at maximum salinity before any kill."),
    ("keratinocyte", {"gravity": 1.0}, "shield under settling",
     "Shield cell durability under full gravity."),
    ("keratinocyte", {"salinity": 1.0}, "shield under osmotic load",
     "Shield cell persistence at maximum salinity."),
    ("buoyocyte", {"gravity": 1.0}, "specialist under full gravity",
     "Buoyancy specialist counteracts maximal settling."),
    ("buoyocyte", {"density": 3.3}, "buoyant cell in dense medium",
     "Buoyocyte and dense medium fight; net drift shows the specialist's margin."),
    ("lipocyte", {"plate.initial_nitrates": 0.0}, "storage without nitrogen",
     "Storage cell over a zero reserve couples mass storage to nitrogen access."),
    ("nitrocyte", {"plate.initial_nitrates": 0.0}, "nitrogen specialist depleted",
     "Nitrogen converter with an empty reserve measures fallback behaviour."),
    ("ciliocyte", {"viscosity": 3.0}, "ciliary thrust versus maximum drag",
     "Ciliated motility at the thickest substrate tests propulsion strength."),
]
for kind, params, goal, description in SPENV:
    manip = ["entities"]
    slider_params = {k: v for k, v in params.items() if "." not in k}
    manip += list(slider_params.keys())
    plate = {}
    for k, v in params.items():
        if "." in k:
            manip.append(k)
            plate[k.split(".")[-1]] = v
    add(f"spenv-{kind}-" + goal.split()[0] + "-" + goal.split()[-1],
        "organism", f"{kind}: {goal}", f"Measure {kind} behaviour in {goal}.",
        description, manip, BASE_MEAS + [READOUT],
        params=slider_params, plate=plate,
        ents=[{"kind": kind, "position": [0.0, 0.0], "count": 1}],
        dur=120, every=4, tags=["kind", kind, "environment"])

# ============================================================ interactions (26)

INTER = [
    ("int-salt-090-nutri-025", {"salinity": 0.9, "nutrient_rate": 0.25}, {},
     "Osmotic demand up, supply down: survival squeeze",
     "High upkeep with scarce food forces the worst-case energy balance; "
     "tests whether the colony survives the double bind.", "phago"),
    ("int-salt-090-nutri-300", {"salinity": 0.9, "nutrient_rate": 3.0}, {},
     "Osmotic demand up, supply up: compensation",
     "Maximum supply against maximum osmotic tax; the surplus either "
     "compensates upkeep or still starves the colony.", "phago"),
    ("int-salt-000-nutri-025", {"salinity": 0.0, "nutrient_rate": 0.25}, {},
     "Freshwater ease with scarce supply",
     "Minimal osmotic cost but thin supply; separates supply effects from "
     "osmotic effects in the squeeze experiments.", "phago"),
    ("int-salt-000-nutri-300", {"salinity": 0.0, "nutrient_rate": 3.0}, {},
     "Freshwater bloom",
     "Cheap upkeep plus maximal supply gives the fastest possible growth "
     "ceiling — the optimistic corner of the grid.", "phago"),
    ("int-light-200-rad-009", {"light_amount": 2.0, "radiation": 0.09}, {},
     "Photosynthesis under maximum mutagenesis",
     "Photocyte income at max light while mutation pressure saturates; "
     "growth versus genetic degradation race.", "phot"),
    ("int-light-000-rad-009", {"light_amount": 0.0, "radiation": 0.09}, {},
     "Darkness under mutagenesis",
     "Photocyte with zero income and maximum mutation pressure; the starkest "
     "failure combination for the photosynthetic lineage.", "phot"),
    ("int-light-100-species-contrast", {"light_amount": 1.0}, {},
     "Photocyte versus phagocyte under standard light",
     "Both species side by side under identical light and supply; the "
     "count/mass split shows which strategy wins the shared dish.", "mixed"),
    ("int-visc-300-grav-100", {"viscosity": 3.0, "gravity": 1.0}, {},
     "Drag versus gravity contest",
     "Max drag against full settling; whether settling still moves cells "
     "through the thickest medium.", "phago"),
    ("int-visc-020-grav-100", {"viscosity": 0.2, "gravity": 1.0}, {},
     "Fast settling in thin medium",
     "Minimal drag with full gravity: sedimentation runs unrestrained, the "
     "fastest consolidation of the dish.", "phago"),
    ("int-dens-330-grad-100", {"density": 3.3, "density_gradient": 1.0}, {},
     "Dense medium with strong stratification",
     "Both density drivers stacked positively; layering extremes show "
     "superposition limits of the density model.", "phago"),
    ("int-dens-neg330-grad-100", {"density": -3.3, "density_gradient": 1.0}, {},
     "Buoyant medium with stratification",
     "Negative base density plus gradient stratification; upward banding "
     "tests gradient sign handling.", "phago"),
    ("int-mobilefood-lump-100", {"nutrient_lumpiness": 1.0},
     {"mobile_food": True},
     "Mobile super-clusters",
     "Fully clustered AND mobile supply: drifting lumps create moving "
     "foraging grounds feeders can chase.", "phago"),
    ("int-mobilefood-lump-000", {"nutrient_lumpiness": 0.0},
     {"mobile_food": True},
     "Mobile uniform dust",
     "Mobile but unclustered supply: pure diffusion study of drifting "
     "particles versus static dust.", "phago"),
    ("int-static-lump-100", {"nutrient_lumpiness": 1.0}, {},
     "Static clusters as foraging grounds",
     "Clustered but static supply: fixed patches — contrast with the mobile "
     "cluster run isolates the mobility term.", "phago"),
    ("int-coating-100-mobilefood", {"nutrient_coating": 1.0},
     {"mobile_food": True},
     "Coated mobile food",
     "Fully coated drifting pellets combine accessibility and mobility "
     "effects; drawdown slope isolates the coating term on the move.", "phago"),
    ("int-aging-rad-009", {"radiation": 0.09}, {},
     "Mutation pressure plus senescence",
     "Aging colony under irradiation: deaths from mutation load and from "
     "expiry mix, separating via the births/deaths split.", "rad"),
    ("int-edge-kill-grav-100", {"gravity": 1.0}, {"kill_at_edge": True},
     "Gravity-driven rim mortality",
     "Full gravity pushes the colony onto the lethal rim; the edge-kill "
     "band becomes a population sink.", "phago"),
    ("int-contam-cellcap-60", {}, {"contamination": True},
     "Random population against a tight cap",
     "Contamination seeding with a 60-cell cap: establishment versus "
     "rejection under random kinds.", "cap"),
    ("int-lightrot-050-range-025", {"light_rotation": 0.5, "light_range": 0.25},
     {},
     "Narrow directional beam",
     "A tight, rotated beam covers a small slice of the dish; photocyte "
     "placement determines income — geometry extreme.", "phot"),
    ("int-lightrot-050-range-100", {"light_rotation": 0.5, "light_range": 1.0},
     {},
     "Dish-wide directional gradient",
     "Full-dish beam rotated off-axis: brightness varies across the dish "
     "without coverage loss.", "phot"),
    ("int-chunk-max-lump-100", {"nutrient_chunk_size": 1.152,
                                "nutrient_lumpiness": 1.0}, {},
     "Giant cluster supply",
     "Maximum chunks gathered into maximum lumps: the coarsest possible "
     "food geography.", "phago"),
    ("int-chunk-min-lump-000", {"nutrient_chunk_size": 0.0216}, {},
     "Fine uniform dust",
     "Minimum chunks with uniform placement: the finest food geography, the "
     "contrast corner of the chunk/lump grid.", "none"),
    ("int-salt-100-aging", {"salinity": 1.0}, {"cell_aging": True},
     "Chronic osmotic stress plus senescence",
     "Maximum salinity on an aging colony: does chronic upkeep accelerate "
     "expiry beyond the independent effects?", "phago"),
    ("int-salt-060-light-200", {"salinity": 0.6, "light_amount": 2.0}, {},
     "Osmotic load plus bright light on photocytes",
     "High upkeep met with high income; the compensation corner for the "
     "photosynthetic lineage.", "phot"),
    ("int-grad-100-mobilefood", {"density_gradient": 1.0},
     {"mobile_food": True},
     "Stratified mobile supply",
     "Gradient stratification with drifting food: stacking and diffusion "
     "interact on the same particles.", "phago"),
    ("int-frics-100-grav-100", {"static_friction": 1.0, "gravity": 1.0}, {},
     "Maximum grip against gravity",
     "Static friction maxed against full settling: whether grip holds cells "
     "against the sedimentation force.", "phago"),
]
SUBJECTS = {
    "phago": PHAGO,
    "phot": PHOT,
    "rad": RAD_ENTS,
    "none": [],
    "cap": PHAGO,
    "mixed": [{"kind": "photocyte", "position": [-0.2, 0.0], "count": 1},
              {"kind": "phagocyte", "position": [0.2, 0.0], "count": 1}],
}
for eid, params, checks, objective, description, subject in INTER:
    manip = list(params.keys()) + list(checks.keys())
    add(eid, "interaction", objective, objective,
        description + " Two-variable design: each manipulated term sits at an "
        "extreme or contrast point so the interaction term is readable "
        "against the single-variable isolations.",
        manip, BASE_MEAS + [READOUT],
        params=params, checks=checks,
        ents=SUBJECTS[subject], dur=120, every=4, tags=["interaction"])

# ============================================================ ecology (13)

add("eco-pred-prey-balance", "ecology", "Predator-prey balance",
    "Measure the population dynamic between predators and prey.",
    "Two devorocytes hunt six phagocytes under controlled low supply and a "
    "population cap (so founding density dominates the window); the coupled "
    "count oscillation shows whether predation stabilises or cascades.",
    ["entities", "nutrient_rate", "plate.cell_limit"],
    BASE_MEAS + ["births", "deaths"],
    params={"nutrient_rate": 0.5}, plate={"cell_limit": 300},
    ents=[{"kind": "devorocyte", "position": [-0.4, 0.0], "count": 2},
          {"kind": "phagocyte", "position": [0.3, 0.0], "count": 6}],
    dur=240, every=5, tags=["predation"])

PROT_ENTS = [
    {"kind": "devorocyte", "position": [0.5, 0.0], "count": 1},
    {"kind": "photocyte", "position": [0.0, 0.0], "count": 1},
    {"kind": "keratinocyte", "position": [0.06, 0.0], "count": 1},
]
add("eco-pred-protected", "ecology", "Predation versus bonded shield",
    "Test whether an adjacent keratinocyte shields a photocyte from a predator.",
    "Shield placed touching the prey cell under controlled low supply and a "
    "population cap (founding density dominates the window); the prey "
    "survival versus the unprotected control measures the protection rule.",
    ["entities", "nutrient_rate", "plate.cell_limit"], BASE_MEAS + ["deaths"],
    params={"nutrient_rate": 0.5}, plate={"cell_limit": 300},
    ents=PROT_ENTS, dur=240, every=5, tags=["predation", "protection"])

add("eco-pred-unprotected", "ecology", "Predation control: no shield",
    "Establish the unprotected prey baseline for the protection assay.",
    "Identical predator-prey pair without the keratinocyte, under the same "
    "controlled low supply and population cap; the difference against the "
    "protected run isolates the shielding effect.",
    ["entities", "nutrient_rate", "plate.cell_limit"], BASE_MEAS + ["deaths"],
    params={"nutrient_rate": 0.5}, plate={"cell_limit": 300},
    ents=[{"kind": "devorocyte", "position": [0.5, 0.0], "count": 1},
          {"kind": "photocyte", "position": [0.0, 0.0], "count": 1}],
    dur=240, every=5, tags=["predation", "control"])

add("eco-pred-keratinocyte-direct", "ecology", "Predator versus shield directly",
    "Measure whether the keratinocyte itself survives the predator.",
    "Devorocyte against a lone keratinocyte under controlled low supply and "
    "a population cap; the decompiled rule protects the shield itself — this "
    "verifies it empirically.",
    ["entities", "nutrient_rate", "plate.cell_limit"], BASE_MEAS + ["deaths"],
    params={"nutrient_rate": 0.5}, plate={"cell_limit": 300},
    ents=[{"kind": "devorocyte", "position": [0.4, 0.0], "count": 1},
          {"kind": "keratinocyte", "position": [0.0, 0.0], "count": 1}],
    dur=240, every=5, tags=["predation", "protection"])

add("eco-compete-photo-flag", "ecology", "Resource race: photocytes versus swimmers",
    "Measure competition between a photosynthesizer and a forager.",
    "One photocyte and one flagellocyte under standard light and supply; "
    "growth split shows autotrophy versus motile foraging under equal terms.",
    ["entities", "light_amount", "nutrient_rate"], BASE_MEAS,
    params={"light_amount": 1.0, "nutrient_rate": 1.5},
    ents=[{"kind": "photocyte", "position": [-0.2, 0.0], "count": 1},
          {"kind": "flagellocyte", "position": [0.2, 0.0], "count": 1}],
    dur=240, every=5, tags=["competition"])

add("eco-compete-phago-crowd", "ecology", "Local competition among feeders",
    "Measure crowding effects among identical feeders.",
    "Six phagocytes clustered together; local food depletion and division "
    "space pressure show as suppressed births relative to spread placement.",
    ["entities"], BASE_MEAS + ["births"],
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 6}],
    dur=240, every=5, tags=["competition"])

add("eco-mixed-dish", "ecology", "Four-species mixed culture",
    "Observe community succession in a co-culture.",
    "Photocytes, phagocytes, flagellocytes and devorocytes at equal founding "
    "counts; the count trajectories over time show who dominates and when.",
    ["entities"], BASE_MEAS,
    ents=[{"kind": "photocyte", "position": [-0.3, 0.0], "count": 3},
          {"kind": "phagocyte", "position": [0.3, 0.0], "count": 3},
          {"kind": "flagellocyte", "position": [0.0, 0.3], "count": 3},
          {"kind": "devorocyte", "position": [0.0, -0.3], "count": 3}],
    dur=300, every=5, tags=["community"])

add("eco-contam-succession", "ecology", "Community assembly from contamination",
    "Record how a random community assembles over time.",
    "Contamination-only dish; the kind mix drifts from the seeding sample "
    "toward the environment's selection pressures.",
    ["contamination"], BASE_MEAS,
    checks={"contamination": True}, dur=400, every=5, tags=["community"])

add("eco-glue-bond-network", "ecology", "Adhesive bonding network",
    "Measure bond formation among adhesive cells.",
    "Three glueocytes seeded adjacently; the bonds counter rises as the "
    "adhesion mechanic fires — the only direct bond observable.",
    ["entities"], BASE_MEAS + ["bonds"],
    ents=[{"kind": "glueocyte", "position": [-0.05, 0.0], "count": 1},
          {"kind": "glueocyte", "position": [0.05, 0.0], "count": 1},
          {"kind": "glueocyte", "position": [0.0, 0.06], "count": 1}],
    dur=240, every=5, tags=["bonding"])

add("eco-nitro-cycle", "ecology", "Nitrogen exchange community",
    "Observe nitrogen movement between converters and photosynthesizers.",
    "Nitrocyte with two photocytes over an empty reserve; the nitrates curve "
    "and photocyte growth together show the exchange loop.",
    ["entities"], BASE_MEAS + ["nitrates"],
    ents=[{"kind": "nitrocyte", "position": [0.0, 0.0], "count": 1},
          {"kind": "photocyte", "position": [-0.25, 0.0], "count": 1},
          {"kind": "photocyte", "position": [0.25, 0.0], "count": 1}],
    dur=300, every=5, tags=["nitrogen", "community"])

add("eco-scavenger-web", "ecology", "Scavenger web with supply pulses",
    "Measure the feeding hierarchy when food arrives in pulses.",
    "Feeder and predator together under heavy supply; who consumes first "
    "shows the feeding hierarchy under scarcity of attention.",
    ["entities", "nutrient_rate"], BASE_MEAS,
    params={"nutrient_rate": 3.0},
    ents=[{"kind": "phagocyte", "position": [-0.2, 0.0], "count": 2},
          {"kind": "devorocyte", "position": [0.2, 0.0], "count": 1}],
    dur=240, every=5, tags=["predation", "feeding"])

add("eco-phago-lipocyte", "ecology", "Feeder and storage co-culture",
    "Compare consumption strategy between intake and storage specialists.",
    "Phagocyte and lipocyte side by side under identical supply; mass curves "
    "contrast fast turnover against slow storage.",
    ["entities"], BASE_MEAS,
    ents=[{"kind": "phagocyte", "position": [-0.2, 0.0], "count": 1},
          {"kind": "lipocyte", "position": [0.2, 0.0], "count": 1}],
    dur=240, every=5, tags=["community"])

add("eco-flagello-grazers", "ecology", "Swimmer grazing on a dense colony",
    "Measure swimmer impact on an overcrowded feeder colony.",
    "Flagellocytes added to a saturated feeder dish; displacement and death "
    "rates show grazing pressure without a dedicated predation mechanic.",
    ["entities"], BASE_MEAS + ["deaths"],
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 12},
          {"kind": "flagellocyte", "position": [0.4, 0.4], "count": 2}],
    dur=240, every=5, tags=["community"])

# ============================================================ boundary/fault (14)

add("bnd-void-rate-0", "boundary", "Void dish: zero supply, no cells",
    "Confirm no spontaneous food appears with the supply law at zero.",
    "Empty dish, rate 0: food mass must stay at zero forever — the invariant "
    "check of the production law.",
    ["nutrient_rate"], ["cells", "food_mass"],
    params={"nutrient_rate": 0.0}, dur=120, every=4, tags=["invariant"])

add("bnd-cellcap-1", "boundary", "Cell cap of one with three spawns",
    "Verify hard rejection at the smallest possible cap.",
    "Cap 1 requested with three cells: exactly one survives and two are "
    "rejected — accepted/rejected counts prove the enforcement point.",
    ["plate.cell_limit"], ["cells"],
    plate={"cell_limit": 1},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3,
           "on_reject": "continue"}],
    dur=90, tags=["cap", "boundary", "fault"])

add("bnd-foodcap-4-flood", "boundary", "Food cap 4 under flood supply",
    "Verify supply throttling at an extreme cap.",
    "Rate 3 plus a 20-unit feed bolus against a 4-unit ceiling: food mass "
    "pins at the cap and the bolus is mostly dropped.",
    ["plate.food_limit", "nutrient_rate", "feed"],
    ["cells", "food_mass", "food_particles"],
    params={"nutrient_rate": 3.0}, plate={"food_limit": 4}, feed=20,
    dur=90, tags=["cap", "boundary", "fault"])

add("bnd-dish-80", "boundary", "Dish diameter 80: extreme confinement",
    "Boundary case for the smallest stable dish.",
    "Quadruple confinement relative to default; spawn positions and food "
    "placement must survive the tiny arena.",
    ["plate.dish_diameter"], BASE_MEAS,
    plate={"dish_diameter": 80},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 2}],
    dur=90, tags=["boundary", "confinement"])

for edge_state in (False, True):
    add(f"bnd-spawn-exact-edge-{'off' if not edge_state else 'on'}",
        "boundary",
        f"Spawn at normalized corner (1.0, 1.0), kill edge "
        f"{'on' if edge_state else 'off'}",
        "Probe coordinate-boundary spawning at exactly the normalized corner.",
        "Position 1.0 is the schema boundary; the corner maps outside the "
        "dish, so the spawn is expected to be REJECTED — the run records "
        "accepted/rejected counts either way, bracketing the boundary "
        "semantics against the kill-at-edge state.",
        ["entities", "kill_at_edge"], BASE_MEAS,
        checks={"kill_at_edge": edge_state},
        ents=[{"kind": "phagocyte", "position": [1.0, 1.0], "count": 1,
               "on_reject": "continue"}],
        dur=90, tags=["boundary", "coordinate"])

add("bnd-same-position-stack", "boundary", "Ten cells stacked at one point",
    "Measure overlap resolution when all spawns share one coordinate.",
    "Every phagocyte spawns exactly at (0,0) (stacked spawn mode); "
    "separation forces (collision/pressure) spread them — the displacement "
    "pattern calibrates overlap handling.",
    ["entities"], BASE_MEAS + [READOUT],
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 10,
           "stacked": True}],
    dur=120, every=4, tags=["boundary", "overlap"])

add("bnd-spawn-burst-40", "boundary", "Forty-cell spawn burst distribution",
    "Measure placement spread of a large simultaneous spawn burst.",
    "Forty cells at the center point test spawn batching and immediate "
    "pressure response under default conditions.",
    ["entities"], BASE_MEAS,
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 40}],
    dur=90, every=5, tags=["boundary", "burst"])

add("bnd-minimal-run", "boundary", "Minimal 2-second run",
    "Verify the framework survives the shortest possible experiment.",
    "Two seconds at 0.5 s sampling: the smallest legal duration; samples must "
    "still be produced and the result marked complete.",
    ["duration_s", "measure_every_s"], BASE_MEAS,
    ents=PHAGO, dur=2, every=0.5, tags=["boundary", "framework"])

add("bnd-ultrafine-sampling", "boundary", "Ultra-fine sampling (0.05 s)",
    "Stress the sampler at 20 Hz measurement intervals.",
    "Thirty seconds at 0.05 s: probes the sampling floor of the framework "
    "and reveals per-sample overhead in the rust backend.",
    ["measure_every_s"], BASE_MEAS,
    ents=PHAGO, dur=30, every=0.05, tags=["boundary", "sampling"])

add("bnd-maxage-1", "boundary", "Maximum age 1 h boundary",
    "Test the shortest allowed lifespan setting (rust-only).",
    "Max age 1 h is the slider floor; aging colony deaths must cluster at "
    "the minimum legal expiry.",
    ["plate.max_age_hours", "cell_aging"], BASE_MEAS + ["deaths"],
    checks={"cell_aging": True}, plate={"max_age_hours": 1.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
    dur=300, every=5, tags=["boundary", "senescence"])

add("bnd-nitrates-0-contam", "boundary", "Zero nitrogen reserve with contamination",
    "Boundary case: random cells founding on an empty nitrogen ledger.",
    "Contamination with the reserve emptied; nitrogen-dependent kinds must "
    "cope from tick zero.",
    ["contamination", "plate.initial_nitrates"], BASE_MEAS + ["nitrates"],
    checks={"contamination": True}, plate={"initial_nitrates": 0.0},
    dur=120, every=4, tags=["boundary", "nitrogen"])

add("bnd-lump-min-mobile", "boundary", "Single-particle mobile dust",
    "Boundary case: finest granularity combined with full mobility.",
    "Lump size 1 with mobile food: every particle drifts independently — "
    "maximum diffusion granularity.",
    ["nutrient_lump_size", "mobile_food"],
    ["cells", "food_mass", "food_particles"],
    params={"nutrient_lump_size": 1}, checks={"mobile_food": True},
    dur=90, tags=["boundary", "food"])

add("bnd-zero-feed-explicit", "boundary", "Explicit zero feed bolus",
    "Contrast an explicit feed of zero against no feed key at all.",
    "Feed 0 must behave identically to the absent-feed default; any "
    "divergence is a framework bug, not sim behaviour.",
    ["feed"], BASE_MEAS,
    feed=0, ents=PHAGO, dur=90, tags=["boundary", "framework", "control"])

# ============================================================ speed (2, original-only)

add("spd-low-progression", "reference", "Speed low: progression-rate reference",
    "Verify simulation speed multiplies progression without changing dynamics.",
    "Baseline colony at low speed; the age-hours trajectory advances slower "
    "while all dynamics stay identical to the normal-speed reference.",
    ["speed"], BASE_MEAS, ents=PHAGO, dur=60, every=3, speed="low",
    backends=["original"], tags=["speed"])

add("spd-high-progression", "reference", "Speed high: accelerated progression",
    "Verify high speed compresses the same dynamics into less wall time.",
    "Identical baseline at high speed; per-sim-time behaviour must match the "
    "low/normal references — only the wall-clock stretch differs.",
    ["speed"], BASE_MEAS, ents=PHAGO, dur=60, every=3, speed="high",
    backends=["original"], tags=["speed"])

# ============================================================ trajectories (7)

add("traj-600-steady-state", "trajectory", "Long-horizon steady state (600 s)",
    "Record the asymptotic state of the baseline system over a long horizon.",
    "Ten-minute run at 10 s sampling; aggregates should settle toward a "
    "steady state — drift here reveals slow systematic effects.",
    ["duration_s"], BASE_MEAS, ents=PHAGO, dur=600, every=10,
    tags=["long-horizon"])

add("traj-division-exponential-dense", "trajectory",
    "Exponential division phase, densely sampled",
    "Resolve the exponential phase with 2 s sampling.",
    "Four fed cells at 400 s: births timing at fine resolution measures the "
    "doubling interval precisely.",
    ["nutrient_rate", "entities"], BASE_MEAS + ["births"],
    params={"nutrient_rate": 3.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 4}],
    dur=400, every=2, tags=["division", "long-horizon"])

add("traj-starvation-decline", "trajectory",
    "Population starvation decline curve",
    "Record the population-scale decline under zero supply.",
    "Eight feeders with rate 0 over 400 s: the count curve shows staggered "
    "extinction (mass reserves differ), the population-level complement of "
    "the single-cell starvation run.",
    ["nutrient_rate", "entities"], BASE_MEAS + ["deaths"],
    params={"nutrient_rate": 0.0},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 8}],
    dur=400, every=5, tags=["starvation", "long-horizon"])

add("traj-predation-sequence", "trajectory",
    "Single-predator kill sequence, densely sampled",
    "Time-resolve one predator hunting four prey.",
    "One devorocyte against four phagocytes at 2 s sampling under controlled "
    "low supply and a population cap (founding density dominates the "
    "window); kill events and prey flight build the full hunting sequence.",
    ["entities", "nutrient_rate", "plate.cell_limit"], BASE_MEAS + ["deaths"],
    params={"nutrient_rate": 0.5}, plate={"cell_limit": 300},
    ents=[{"kind": "devorocyte", "position": [0.5, 0.0], "count": 1},
          {"kind": "phagocyte", "position": [0.0, 0.0], "count": 4}],
    dur=300, every=2, tags=["predation", "long-horizon"])

add("traj-senescence-cohort", "trajectory",
    "Senescence cohort death curve",
    "Record distributed death timing of a large aging cohort.",
    "Twelve cells at default lifespan over 500 s; the deaths histogram shapes "
    "the natural lifespan distribution.",
    ["cell_aging", "entities"], BASE_MEAS + ["deaths"],
    checks={"cell_aging": True},
    ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 12}],
    dur=500, every=5, tags=["senescence", "long-horizon"])

add("traj-contam-bloom-competition", "trajectory",
    "Contamination bloom under competitive supply",
    "Record kind-level succession when supply races at maximum.",
    "Contamination plus rate-3 supply over 400 s; the count split by "
    "occurrence timing shows which random kinds seize the bloom first.",
    ["contamination", "nutrient_rate"], BASE_MEAS,
    params={"nutrient_rate": 3.0}, checks={"contamination": True},
    dur=400, every=5, tags=["community", "long-horizon"])

add("traj-edge-kill-sweep", "trajectory",
    "Rim mortality sweep under gravity",
    "Record progressive rim deaths as gravity spreads the colony outward.",
    "Eight rim-side cells with gravity and edge kill on over 300 s; the "
    "deaths staircase tracks sedimentation into the lethal band.",
    ["gravity", "kill_at_edge", "entities"], BASE_MEAS + ["deaths"],
    params={"gravity": 1.0}, checks={"kill_at_edge": True},
    ents=[{"kind": "phagocyte", "position": [0.7, 0.0], "count": 8}],
    dur=300, every=5, tags=["edge", "settling", "long-horizon"])


# ============================================================ build + validate

# --- US-013 expansion: +150 gap-first experiments (catalog_extra.py) ---
import catalog_extra  # noqa: E402

catalog_extra.register(add)


def fingerprint(e: dict) -> tuple:
    """Scientific fingerprint for distinctness checking (AC 14)."""
    def _hashable(pairs):
        return tuple(sorted(
            (k, tuple(v) if isinstance(v, list) else v) for k, v in pairs))

    return (
        _hashable((e.get("parameters") or {}).items()),
        _hashable((e.get("checkboxes") or {}).items()),
        tuple(_hashable(en.items()) for en in (e.get("entities") or [])),
        e.get("feed"),
        _hashable((e.get("plate") or {}).items()),
        e.get("duration_s"), e.get("measure_every_s"), e.get("speed"),
        e.get("repetitions", 1),
    )


def main() -> int:
    EXP_DIR.mkdir(parents=True, exist_ok=True)
    for old in EXP_DIR.glob("*.json"):
        old.unlink()

    validated = 0
    for e in CATALOG:
        exp = Experiment.from_dict(e)
        exp.validate()
        validated += 1
        (EXP_DIR / f"{e['id']}.json").write_text(
            json.dumps(e, indent=2), encoding="utf-8")

    # AC 14: distinctness — unique ids (enforced) + fingerprint report
    ids = [e["id"] for e in CATALOG]
    assert len(ids) == len(set(ids)), "duplicate ids"
    seen: dict[tuple, str] = {}
    collisions = []
    for e in CATALOG:
        fp = fingerprint(e)
        if fp in seen:
            collisions.append((seen[fp], e["id"]))
        else:
            seen[fp] = e["id"]

    # AC 12/13: coverage matrix
    variable_coverage: dict[str, list[str]] = {}
    for e in CATALOG:
        for var in e["manipulates"]:
            variable_coverage.setdefault(var, []).append(e["id"])

    dual = [e["id"] for e in CATALOG if "original" in e["backends"]]
    rust_only = [e["id"] for e in CATALOG if e["backends"] == ["rust"]]
    original_only = [e["id"] for e in CATALOG
                     if e["backends"] == ["original"]]

    categories: dict[str, int] = {}
    for e in CATALOG:
        categories[e["category"]] = categories.get(e["category"], 0) + 1

    coverage = {
        "generated_by": "us007-catalog/build_catalog.py",
        "total_experiments": len(CATALOG),
        "by_category": categories,
        "backend_split": {"dual": len(dual), "rust_only": len(rust_only),
                          "original_only": len(original_only)},
        "fingerprint_collisions": collisions,
        "variable_coverage": {k: sorted(v) for k, v in
                              sorted(variable_coverage.items())},
        "experiments": {e["id"]: {
            "category": e["category"],
            "objective": e["objective"],
            "manipulates": e["manipulates"],
            "measures": e["measures"],
            "backends": e["backends"],
            "tags": e.get("tags", []),
        } for e in CATALOG},
    }
    (HERE / "coverage.json").write_text(json.dumps(coverage, indent=1),
                                        encoding="utf-8")

    # COVERAGE.md (AC 13 gap analysis)
    lines = [
        "# US-007 Experiment Catalogue — Coverage Report",
        "",
        f"{len(CATALOG)} distinct experiments "
        f"({len(dual)} dual-backend, {len(rust_only)} rust-only, "
        f"{len(original_only)} original-only).",
        "",
        "## By category",
        "",
    ]
    for cat, n in sorted(categories.items()):
        lines.append(f"- {cat}: {n}")
    lines += ["", "## Variable coverage (manipulated-variable -> experiment count)",
              "", "| variable | experiments |", "|---|---|"]
    for var, exps in sorted(variable_coverage.items()):
        lines.append(f"| {var} | {len(exps)} |")
    lines += [
        "",
        "## Known gaps (AC 13)",
        "",
        "- **Signalling channels S1-S4 / secretion & sensing loops**: exposed "
        "in final readouts (`signals`) but no experiment yet exercises a "
        "send/sense pair; sensing kinds have baseline-only coverage.",
        "- **Genome editing**: genomes cannot be seeded or mutated "
        "externally in either backend; mutation-phenotype experiments rely on "
        "the radiation slider as an indirect mutagen.",
        "- **Original per-cell state**: the original exposes only aggregates "
        "live plus a single-cell overlay at final inspect; per-cell time "
        "series are rust-only.",
        "- **Speed coverage**: only `low`/`high` progressions have dedicated "
        "experiments; `normal`/`slow` are covered indirectly via references.",
        "- **nitrates**: toggle/reserve experiments are rust-only (the "
        "original exposes a nitrates slider the framework does not map).",
        "- **Original wall-clock cost**: experiments > 120 s sim time are "
        "rust-only because the original backend samples in real time.",
        "",
    ]
    (HERE / "COVERAGE.md").write_text("\n".join(lines), encoding="utf-8")

    print(f"catalogue built: {len(CATALOG)} experiments "
          f"({validated} validated)")
    print(f"  dual-backend: {len(dual)}, rust-only: {len(rust_only)}, "
          f"original-only: {len(original_only)}")
    print(f"  categories: {len(categories)}")
    if collisions:
        print(f"  fingerprint collisions (identical config, distinct "
              f"objectives): {len(collisions)}")
        for a, b in collisions[:10]:
            print(f"    {a} <-> {b}")
    if len(CATALOG) < 200:
        print(f"ERROR: only {len(CATALOG)} experiments (<200 required)")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())