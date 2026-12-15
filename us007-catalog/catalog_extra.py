"""US-013 expansion: 150 more gap-first experiment definitions.

Registered into build_catalog.CATALOG via register(add). All ids carry
the `x13-` prefix so they can never collide with the original 207.
Positions are dish-normalized (-1..1) as the schema requires
(world-unit offsets converted against the 260-unit dish radius).

Weighting follows the COVERAGE.md gaps analysis:
  * per-kind behaviour (13 of 17 kinds have <= 1 experiment)
  * signalling send/sense/secretion loops (zero dedicated coverage)
  * nitrates metabolism (previously 2 experiments)
  * fine slider sweeps: friction/lump/density grids
  * boundary/edge cases, speed modes, determinism, communities,
    long-horizon stability, calibration cross-checks
"""
from __future__ import annotations

KINDS = [
    "phagocyte", "flagellocyte", "photocyte", "devorocyte", "lipocyte",
    "keratinocyte", "buoyocyte", "glueocyte", "virocyte", "nitrocyte",
    "myocyte", "neurocyte", "senseocyte", "stereocyte", "secrocyte",
    "stemocyte", "ciliocyte",
]

BASE_MEAS = ["cells", "food_mass", "age_hours"]
READOUT = "cell_readout"


def register(add) -> None:
    n = 0

    def A(*a, **k):
        nonlocal n
        # ids must be kebab-case: numeric tokens like 0.05 in ids become
        # 0p05 (dots are illegal); words keep their dashes
        a = (a[0].replace(".", "p"),) + tuple(a[1:])
        add(*a, **k)
        n += 1

    # ------------------------------------------------------------------ 1
    # per-kind baseline trajectories (17)
    for k in KINDS:
        A(f"x13-org-{k}-baseline", "organism",
          f"{k.title()} baseline trajectory",
          f"Measure the {k} baseline trajectory under plate defaults.",
          "Single cell of the kind roams a default blank plate; trajectory "
          "and final readout define the reference behaviour every later "
          f"{k} experiment isolates deviations from.",
          ["entities"], BASE_MEAS + [READOUT],
          ents=[{"kind": k, "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["kind", "baseline", "trajectory"])

    # ------------------------------------------------------------------ 2
    # per-kind environment response (17): one targeted stress per kind.
    # Values: (params, checks, plate-extra, objective tail)
    KIND_STRESS = {
        "phagocyte": ({"nutrient_rate": 0.2}, None, None, "scarce feeding"),
        "flagellocyte": ({"viscosity": 2.5}, None, None,
                         "high-viscosity drag"),
        "photocyte": ({"light_amount": 0.0}, None, None,
                      "zero illumination"),
        "devorocyte": ({"salinity": 0.9}, None, None,
                       "high osmotic load"),
        "lipocyte": ({"nutrient_coating": 0.8}, None, None,
                     "heavy food coating"),
        "keratinocyte": ({"radiation": 0.06}, None, None,
                         "elevated radiation"),
        "buoyocyte": ({"gravity": 0.9}, None, None, "strong gravity"),
        "glueocyte": ({"viscosity": 0.4}, None, None,
                      "thin low-viscosity medium"),
        "virocyte": ({"radiation": 0.09}, None, None,
                     "maximum radiation"),
        "nitrocyte": ({"salinity": 0.1}, None, None,
                      "low-salinity conditions"),
        "myocyte": ({"dynamic_friction": 0.9}, None, None,
                    "high dynamic friction"),
        "neurocyte": ({"light_rotation": 0.5}, None, None,
                      "rotated light field"),
        "senseocyte": ({"density_gradient": 0.8}, None, None,
                       "steep density gradient"),
        "stereocyte": ({"density_gradient": 0.9}, None, None,
                       "steep density gradient"),
        "secrocyte": ({"nutrient_rate": 2.5}, None, None,
                      "rich substrate spawning"),
        # max_age_hours is a plate key (rust-only), not a slider parameter
        "stemocyte": ({}, None, {"max_age_hours": 2.0},
                      "accelerated aging"),
        "ciliocyte": ({}, {"mobile_food": False}, None, "immobile food"),
    }
    for k in KINDS:
        params, chk, plate_extra, tail = KIND_STRESS[k]
        manip = list(params)
        if chk:
            manip.append("mobile_food")
        if plate_extra:
            manip.append("plate.max_age_hours")
        A(f"x13-ke-{k}-stress", "interaction",
          f"{k.title()} environment response",
          f"Quantify how the {k} responds to one targeted environment change.",
          f"Same single-cell setup as the baseline, with {tail}; comparing "
          "trajectories against the x13 baseline isolates this mechanic's "
          f"contribution to the {k}'s behaviour.",
          manip, BASE_MEAS + [READOUT], params=params, checks=chk,
          plate=plate_extra,
          ents=[{"kind": k, "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["kind", "environment", "isolation"])

    # ------------------------------------------------------------------ 3
    # signalling / secretion loops (16): the biggest known gap
    # light grid excludes 0.0: photocyte stress at light 0 already exists
    # as x13-ke-photocyte-stress (identical-config dedup, AC 14)
    for light in (0.25, 0.5, 1.0, 1.8):
        A(f"x13-sg-photo-light-{light:g}", "process",
          f"Photocyte light-response at {light:g}",
          f"Measure photocyte energy growth as a function of light {light:g}.",
          "One photocyte on a no-feed plate; growth slope across the window "
          "is the photosynthesis rate at this illumination level.",
          ["light_amount"], BASE_MEAS + [READOUT],
          params={"light_amount": light},
          ents=[{"kind": "photocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["signal", "light", "isolation"])
    for light in (0.3, 0.9):
        A(f"x13-sg-photo-dim-{light:g}", "process",
          f"Photocyte response at dim light {light:g}",
          f"Measure photosynthesis output at low illumination {light:g}.",
          "Completes the light-response curve below the existing grid: "
          "growth slope near the detection threshold.",
          ["light_amount"], BASE_MEAS + [READOUT],
          params={"light_amount": light},
          ents=[{"kind": "photocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["signal", "light", "low-irradiance"])
    for count in (1, 2, 4):
        A(f"x13-sg-secro-drop-{count}", "process",
          f"Secrocyte secretion output, {count} cell(s)",
          f"Measure food secreted per secrocyte with {count} secrocyte(s).",
          "Secrocytes on a no-food plate; food_mass growth per cell over "
          "the window isolates secretion output and shows saturation with "
          "count.",
          ["entities"], ["food_mass", "cells", READOUT],
          ents=[{"kind": "secrocyte", "position": [0.0, 0.0],
                 "count": count}],
          dur=150.0, every=6.0, tags=["signal", "secretion"])
    A("x13-sg-secro-prey", "interaction",
      "Phagocyte feeding on secretion",
      "Measure predation pressure on secrocyte-secreted food.",
      "One secrocyte + one phagocyte: if secretion works, the phagocyte's "
      "feeding appears without substrate spawning; control compares against "
      "secrocyte-only.",
      ["entities"], BASE_MEAS,
      ents=[{"kind": "secrocyte", "position": [-0.25, 0.0], "count": 1},
            {"kind": "phagocyte", "position": [0.25, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["signal", "secretion", "predation"])
    A("x13-sg-neuro-relay", "process", "Neurocyte signal relay",
      "Test whether neurocyte signalling produces detectable state transfer.",
      "Two neurocytes near each other under steady light; final "
      "signal-channel readouts show whether activity propagates between "
      "neighbours.",
      ["entities", "light_amount"], BASE_MEAS + [READOUT],
      params={"light_amount": 1.5},
      ents=[{"kind": "neurocyte", "position": [-0.1, 0.0], "count": 1},
            {"kind": "neurocyte", "position": [0.1, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["signal", "sensing"])
    A("x13-sg-sense-food-grad", "process",
      "Senseocyte gradient tracking",
      "Check senseocyte orientation response to a food gradient.",
      "Senseocyte offset from the food zone; net displacement direction "
      "over the window indicates gradient sensing.",
      ["entities", "nutrient_lumpiness", "feed"],
      BASE_MEAS + [READOUT], params={"nutrient_lumpiness": 0.9}, feed=8,
      ents=[{"kind": "senseocyte", "position": [0.5, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["signal", "sensing", "food"])
    A("x13-sg-stereo-grad-up", "process",
      "Stereocyte ascending-gradient response",
      "Measure stereocyte drift under a steep density gradient.",
      "Steep gradient alone with one stereocyte isolates directional "
      "sensing against the x13-ke stereocyte stress variant.",
      ["density_gradient"], BASE_MEAS + [READOUT],
      params={"density_gradient": 1.0},
      ents=[{"kind": "stereocyte", "position": [0.0, 0.35], "count": 1}],
      dur=120.0, every=6.0, tags=["signal", "sensing", "isolation"])
    for count in (2, 4, 6):
        A(f"x13-sg-photo-crowd-{count}", "interaction",
          f"Photocyte self-shading with {count} cells",
          f"Measure per-cell photosynthesis decline with {count} photocytes.",
          "Crowded photocytes shade one another; per-cell mass growth "
          "should fall below the single-cell reference.",
          ["entities", "light_amount"], BASE_MEAS + [READOUT],
          params={"light_amount": 1.6},
          ents=[{"kind": "photocyte", "position": [0.0, 0.0],
                 "count": count, "stacked": True}],
          dur=120.0, every=6.0, tags=["signal", "light", "crowding"])

    # ------------------------------------------------------------------ 4
    # nitrates metabolism (12)
    for n0 in (0.0, 60.0, 240.0):
        A(f"x13-nt-reserve-{n0:g}", "isolation-slider",
          f"Reserve ledger start at {n0:g}",
          f"Track the nitrate reserve ledger from a {n0:g} starting reserve.",
          "Nitrocyte present with nitrates enabled; ledger trajectory "
          "versus time isolates fixation uptake from passive draw-down.",
          ["initial_nitrates", "nitrates_enabled"],
          BASE_MEAS + ["nitrates"],
          checks={"nitrates_enabled": True},
          plate={"initial_nitrates": n0},
          ents=[{"kind": "nitrocyte", "position": [0.0, 0.0], "count": 1}],
          dur=150.0, every=6.0, tags=["nitrates", "isolation"])
    for n0 in (120.0, 480.0):
        A(f"x13-nt-nofix-{n0:g}", "interaction",
          f"Reserve {n0:g} without nitrocyte fixation",
          f"Measure passive nitrate draw-down with reserve {n0:g}, no fixer.",
          "Control pair for the fixation experiments: reserve should only "
          "change through cell metabolism, not fixation.",
          ["initial_nitrates"], ["nitrates", "cells"],
          checks={"nitrates_enabled": True},
          plate={"initial_nitrates": n0},
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=150.0, every=6.0, tags=["nitrates", "control"])
    A("x13-nt-stereo-gradient", "process",
      "Stereocyte nitrate-gradient response",
      "Observe stereocyte movement under enabled nitrates and rich reserve.",
      "Stereocyte + high reserve; displacement toward reserve-rich regions "
      "would confirm sensing wiring beyond density alone.",
      ["nitrates_enabled", "initial_nitrates"], BASE_MEAS + [READOUT],
      checks={"nitrates_enabled": True},
      plate={"initial_nitrates": 480.0},
      ents=[{"kind": "stereocyte", "position": [0.0, 0.35], "count": 1}],
      dur=150.0, every=6.0, tags=["nitrates", "sensing"])
    A("x13-nt-viro-energy", "process",
      "Virocyte reserve-energy coupling",
      "Measure virocyte function against reserve availability.",
      "Virocyte with a generous reserve: the energy readout shows whether "
      "reserves sustain virocyte function over the window.",
      ["nitrates_enabled", "initial_nitrates"], BASE_MEAS + [READOUT],
      checks={"nitrates_enabled": True},
      plate={"initial_nitrates": 600.0},
      ents=[{"kind": "virocyte", "position": [0.0, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["nitrates", "energy"])
    A("x13-nt-off-reserve", "isolation-checkbox",
      "Nitrates ledger disabled with reserve set",
      "Verify the ledger stays inert when nitrates are disabled.",
      "Same reserve value as x13-nt-reserve-240 but the checkbox off: "
      "reserve must not be consumed, isolating the checkbox gate.",
      ["nitrates_enabled"], ["cells", "age_hours"],
      checks={"nitrates_enabled": False},
      plate={"initial_nitrates": 240.0},
      dur=120.0, every=6.0, tags=["nitrates", "control"])
    for on in (True, False):
        A(f"x13-nt-mixed-{'on' if on else 'off'}", "ecology",
          f"Mixed community with nitrates {'on' if on else 'off'}",
          "Measure mixed-kind community metabolism with the nitrate ledger "
          f"{'enabled' if on else 'disabled'}.",
          "Nitrocyte + photocyte + phagocyte community; the on/off pair "
          "isolates how the reserve ledger couples community metabolism.",
          ["nitrates_enabled"], ["nitrates", "cells", "food_mass"],
          checks={"nitrates_enabled": on},
          plate={"initial_nitrates": 240.0, "cell_limit": 200},
          ents=[{"kind": "nitrocyte", "position": [-0.2, 0.0], "count": 1},
                {"kind": "photocyte", "position": [0.2, 0.0], "count": 1},
                {"kind": "phagocyte", "position": [0.0, 0.2], "count": 1}],
          dur=180.0, every=6.0, tags=["nitrates", "community"])
    A("x13-nt-age-off-fix", "interaction",
      "Fixation under aging disabled",
      "Isolate the aging gate's effect on nitrate-consuming kinds.",
      "Nitrocyte with nitrates on but cell_aging off: if the ledger turns "
      "over anyway, turnover is metabolism-driven, not lifespan-driven.",
      ["cell_aging", "nitrates_enabled", "initial_nitrates"],
      ["nitrates", "age_hours"],
      checks={"nitrates_enabled": True, "cell_aging": False},
      plate={"initial_nitrates": 240.0},
      ents=[{"kind": "nitrocyte", "position": [0.0, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["nitrates", "aging", "isolation"])
    A("x13-nt-fix-pair", "isolation-slider",
      "Fixation at low reserve with feed",
      "Bound fixation uptake under active substrate spawning.",
      "Reserve 60 with nitrates on and moderate feed: pairing with the "
      "no-feed zero-reserve run completes the uptake-versus-reserve curve "
      "while the feed term separates substrate spawning from fixation.",
      ["initial_nitrates", "nitrates_enabled", "feed"],
      ["nitrates", "cells"],
      checks={"nitrates_enabled": True},
      plate={"initial_nitrates": 60.0}, feed=8,
      ents=[{"kind": "nitrocyte", "position": [0.0, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["nitrates", "fixation"])

    # ------------------------------------------------------------------ 5
    # fine slider sweeps (30)
    FRICTION_PAIRS = [(0.05, 0.05), (0.35, 0.05), (0.05, 0.75),
                      (0.35, 0.35), (0.35, 0.75), (0.75, 0.05)]
    for df, sf in FRICTION_PAIRS:
        A(f"x13-fs-dyn{df:g}-stat{sf:g}", "interaction",
          f"Friction pair dyn={df:g} stat={sf:g}",
          f"Isolate sliding behaviour for dynamic {df:g} / static {sf:g}.",
          "Flagellocyte glide under the friction pair; the set separates "
          "static-versus-dynamic contributions to stopping distance, "
          "previously swept only one variable at a time.",
          ["dynamic_friction", "static_friction"], BASE_MEAS + [READOUT],
          params={"dynamic_friction": df, "static_friction": sf},
          ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["friction", "grid"])
    for lump in (0.0, 0.85):
        for chunk in (0.1, 0.9):
            A(f"x13-fg-lump{lump:g}-chunk{chunk:g}", "process",
              f"Lump geometry lump={lump:g} chunk={chunk:g}",
              f"Measure food-availability geometry for lumpiness {lump:g} "
              f"with chunk size {chunk:g}.",
              "Phagocyte uptake under the geometry pair; grid points "
              "separate spatial clustering from particle size effects.",
              ["nutrient_lumpiness", "nutrient_chunk_size"],
              ["food_mass", "cells", READOUT],
              params={"nutrient_lumpiness": lump,
                      "nutrient_chunk_size": chunk},
              feed=10,
              ents=[{"kind": "phagocyte", "position": [0.0, 0.0],
                     "count": 1}],
              dur=120.0, every=6.0, tags=["food-geometry", "grid"])
    for ls in (1, 6, 24, 120):
        A(f"x13-fg-lumpsize-{ls}", "process",
          f"Lump count {ls} at default lumpiness",
          f"Measure uptake at lump size/count {ls}.",
          "Quantization boundary test: integer lumps behave monotonically "
          "and the 120 point exercises the large-count path.",
          ["nutrient_lump_size"], ["food_mass", "cells", READOUT],
          params={"nutrient_lump_size": ls}, feed=10,
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["food-geometry", "boundary"])
    for coat in (0.15, 0.45, 0.9):
        A(f"x13-fg-coating-{coat:g}", "process",
          f"Food coating at {coat:g}",
          f"Measure coating-mediated availability at coating {coat:g}.",
          "Lipocyte uptake window; coating slows release, so the uptake "
          "slope identifies the dissolution trade-off.",
          ["nutrient_coating"], ["food_mass", "cells", READOUT],
          params={"nutrient_coating": coat}, feed=8,
          ents=[{"kind": "lipocyte", "position": [0.0, 0.0], "count": 1}],
          dur=150.0, every=6.0, tags=["food-geometry", "coating"])
    for dens in (-2.0, 0.0, 2.0):
        for grav in (0.1, 1.0):
            A(f"x13-fp-dens{dens:g}-grav{grav:g}", "interaction",
              f"Density {dens:g} x gravity {grav:g}",
              f"Isolate settling for density {dens:g} under gravity {grav:g}.",
              "Buoyocyte displacement under the plane grid separates density "
              "sign from gravity magnitude — both were swept individually "
              "before.",
              ["density", "gravity"], BASE_MEAS + [READOUT],
              params={"density": dens, "gravity": grav},
              ents=[{"kind": "buoyocyte", "position": [0.0, 0.0],
                     "count": 1}],
              dur=120.0, every=6.0, tags=["settling", "grid"])
    for dg in (0.25, 0.5, 0.75):
        A(f"x13-fp-dgrad-{dg:g}", "isolation-slider",
          f"Density gradient {dg:g} at neutral density",
          f"Measure passive drift under gradient {dg:g} alone.",
          "Neutral-density control isolates the gradient term from density "
          "itself (previous sweeps varied density with default gradient).",
          ["density_gradient"], BASE_MEAS + [READOUT],
          params={"density": 0.0, "density_gradient": dg},
          ents=[{"kind": "buoyocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["settling", "isolation"])
    for visc in (0.35, 0.8, 1.6, 2.6):
        A(f"x13-fv-visc-{visc:g}", "isolation-slider",
          f"Viscosity band {visc:g}",
          f"Measure glide resistance in the viscosity band {visc:g}.",
          "Band sweep between the existing low/high probes with a neutral "
          "flagellocyte reference; drag should scale smoothly across the "
          "band.",
          ["viscosity"], BASE_MEAS + [READOUT],
          params={"viscosity": visc},
          ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
          dur=120.0, every=6.0, tags=["medium", "grid"])

    # ------------------------------------------------------------------ 6
    # boundary / edge cases (17)
    for kind in ("phagocyte", "lipocyte", "keratinocyte", "myocyte",
                 "flagellocyte"):
        A(f"x13-eb-stack-{kind}", "boundary",
          f"Exact-position stack of {kind}s",
          f"Test overlapping-spawn rejection for stacked {kind}s.",
          "Multiple same-point spawns with on_reject=continue: rejection "
          "counts per kind verify geometry invariants under degenerate "
          "input.",
          ["entities"], ["cells", "spawn_rejected"],
          ents=[{"kind": kind, "position": [0.0, 0.0], "count": 6,
                 "stacked": True, "on_reject": "continue"}],
          dur=90.0, every=6.0, tags=["boundary", "spawn", "degenerate"])
    A("x13-eb-edge-nearest", "boundary", "Spawn at the dish edge",
      "Probe the spawn boundary just inside and just past the rim.",
      "One spawn at 251/260 normalized (inside, accepted) and one at "
      "255/260 (beyond rim-8, rejected); rejection counters plus survival "
      "confirm the rim guard.",
      ["entities", "plate.dish_diameter"], ["cells", "spawn_rejected"],
      plate={"dish_diameter": 520},
      ents=[{"kind": "phagocyte", "position": [251.0 / 260.0, 0.0],
             "count": 1},
            {"kind": "phagocyte", "position": [255.0 / 260.0, 0.0],
             "count": 1, "on_reject": "continue"}],
      dur=90.0, every=6.0, tags=["boundary", "spawn"])
    A("x13-eb-starve-age", "boundary",
      "Zero feed with aging on",
      "Track total starvation death timing under default aging.",
      "No food anywhere; aging on: a single phagocyte's death timing bounds "
      "the starvation path against the lifespan path.",
      ["feed", "cell_aging"], ["cells", "deaths", "age_hours"],
      checks={"cell_aging": True}, feed=0, dur=240.0, every=12.0,
      tags=["boundary", "starvation", "long-horizon"])
    A("x13-eb-cap-contam", "boundary",
      "Cell cap plus contamination burst",
      "Stress the population cap with contamination seeding near full.",
      "Contamination with a 20-cell limit pre-filled to 19: spawns must be "
      "rejected cleanly without overflow or crash.",
      ["contamination", "plate.cell_limit"], ["cells", "spawn_rejected"],
      checks={"contamination": True}, plate={"cell_limit": 20},
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 19}],
      dur=120.0, every=6.0, tags=["boundary", "capacity"])
    for every in (0.25, 0.5, 12.0, 20.0):
        A(f"x13-eb-sample-{every:g}", "boundary",
          f"Sampling cadence {every:g}s",
          f"Verify measurement reliability at cadence {every:g}s.",
          "Same underlying run at four cadences: sample integrity must not "
          "degrade near the channel limits (fine and coarse).",
          ["measure_every_s"], BASE_MEAS,
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=90.0, every=every, tags=["boundary", "sampling"])
    A("x13-eb-lifespan-min", "boundary",
      "Aging on with minimum max age",
      "Force lifespan deaths as early as the gate allows.",
      "max_age_hours=1 with aging on isolates the lifespan path from "
      "starvation; the population should collapse on a predictable "
      "schedule.",
      ["max_age_hours", "cell_aging"], ["cells", "deaths", "age_hours"],
      checks={"cell_aging": True}, plate={"max_age_hours": 1.0},
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 3}],
      dur=120.0, every=6.0, tags=["boundary", "aging"])
    A("x13-eb-rimkill-fast", "boundary",
      "Rim lethality versus fast swimmer",
      "Check the containment guard against a fast outward swimmer.",
      "kill_at_edge on at low viscosity with a flagellocyte near the rim: "
      "either the rim projects it back or it dies — it must never escape.",
      ["kill_at_edge", "viscosity"], ["cells", "deaths"],
      checks={"kill_at_edge": True}, params={"viscosity": 0.2},
      ents=[{"kind": "flagellocyte", "position": [0.8, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["boundary", "rim"])
    A("x13-eb-dish-tiny", "boundary", "Minimum viable dish",
      "Run one cell in the smallest usable dish.",
      "dish_diameter=160 stresses confinement geometry; the cell must "
      "remain inside and alive without spawn rejection.",
      ["plate.dish_diameter"], BASE_MEAS + [READOUT],
      plate={"dish_diameter": 160},
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
      dur=90.0, every=6.0, tags=["boundary", "geometry"])
    A("x13-eb-dish-huge", "boundary", "Oversized dish travel",
      "Measure traversal costs in a very wide dish.",
      "dish_diameter=2000 with one swimmer: distance covered per window "
      "documents spatial-scale effects on locomotion.",
      ["plate.dish_diameter"], BASE_MEAS + [READOUT],
      plate={"dish_diameter": 2000},
      ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["boundary", "geometry"])
    A("x13-eb-zero-food-limit", "boundary",
      "Unlimited food cap", "Verify food_limit=0 semantics under secretion.",
      "food_limit=0 means unlimited; secrocyte secretion must not be "
      "capped and food mass must stay finite (rust-only: the original has "
      "no food_limit control).",
      ["plate.food_limit"], ["food_mass", "cells"],
      plate={"food_limit": 0},
      ents=[{"kind": "secrocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, backends=["rust"],
      tags=["boundary", "capacity"])

    # ------------------------------------------------------------------ 7
    # speed modes (5): normal/low were never dedicated
    for dur in (60.0, 120.0):
        A(f"x13-sm-normal-{dur:g}", "reproducibility",
          f"Normal-speed reference at {dur:g}s",
          f"Reference trajectory at normal simulation speed ({dur:g}s).",
          "Speed-mode calibration pair: identical definitions at other "
          "speeds must produce matching trajectories, bounding tick-rate "
          "differences.",
          ["speed"], BASE_MEAS, speed="normal",
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=dur, every=6.0, tags=["speed", "reference"])
    for dur in (60.0, 120.0):
        A(f"x13-sm-low-{dur:g}", "reproducibility",
          f"Low-speed calibration at {dur:g}s",
          f"Reference trajectory at low simulation speed ({dur:g}s).",
          "Low-speed counterpart of the normal reference; together they "
          "document tick-rate scaling.",
          ["speed"], BASE_MEAS, speed="low",
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=dur, every=6.0, tags=["speed", "reference"])
    A("x13-sm-normal-feed", "reproducibility",
      "Normal speed with feed burst",
      "Confirm speed does not distort event ordering under spawning load.",
      "Feed burst plus normal speed; ordering of food and cell trajectories "
      "should match the same definition without the speed override.",
      ["speed", "feed"], BASE_MEAS, speed="normal", feed=15,
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 2}],
      dur=90.0, every=6.0, tags=["speed", "feed"])

    # ------------------------------------------------------------------ 8
    # determinism / reproducibility (5)
    for kind, count in (("phagocyte", 3), ("photocyte", 2)):
        A(f"x13-rd-repeat-{kind}", "reproducibility",
          f"Determinism re-run: {kind} x{count}",
          f"Run the {kind} baseline twice in one batch.",
          "repetitions=2: identical results between reps prove the run is "
          "seed-stable for this configuration.",
          ["entities", "repetitions"], BASE_MEAS, reps=2,
          ents=[{"kind": kind, "position": [0.0, 0.0], "count": count}],
          dur=90.0, every=6.0, tags=["determinism"])
    A("x13-rd-reps3-predation", "reproducibility",
      "Triple repetition of the predation pair",
      "Repetition stability under stochastic predation.",
      "repetitions=3 on devorocyte+phagocyte: outcome variance across reps "
      "bounds the stochastic component versus deterministic drift.",
      ["entities", "repetitions"], BASE_MEAS, reps=3,
      ents=[{"kind": "devorocyte", "position": [-0.2, 0.0], "count": 1},
            {"kind": "phagocyte", "position": [0.2, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["determinism", "predation"])
    A("x13-rd-coarse-continuity", "reproducibility",
      "State continuity across coarse sampling",
      "Verify aggregates are continuous (no jumps) across sample gaps.",
      "Long window with coarse sampling: series smoothness proves the sim "
      "clock is not skipped between measures.",
      ["measure_every_s"], BASE_MEAS,
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
      dur=180.0, every=30.0, tags=["determinism", "sampling"])
    A("x13-rd-dup-identical", "reproducibility",
      "Byte-identical duplicate definition",
      "Confirm two repetition slots of one definition agree exactly.",
      "Single-phagocyte reference with repetitions=2: the strongest "
      "determinism probe available on both backends.",
      ["entities", "repetitions"], BASE_MEAS, reps=2,
      ents=[{"kind": "phagocyte", "position": [0.05, 0.05], "count": 1}],
      dur=60.0, every=6.0, tags=["determinism"])

    # ------------------------------------------------------------------ 9
    # communities / ecology (12)
    COMMUNITIES = [
        (["photocyte", "phagocyte"], "light-plus-forager symbiosis"),
        (["secrocyte", "phagocyte", "photocyte"], "secretion-fed triad"),
        (["keratinocyte", "phagocyte", "devorocyte"], "shielded prey pair"),
        (["glueocyte", "photocyte", "glueocyte"], "bonded pair"),
        (["nitrocyte", "photocyte", "phagocyte"],
         "chemical-plus-light guild"),
        (["myocyte", "flagellocyte", "phagocyte"], "motile trio"),
    ]
    for i, (kinds, label) in enumerate(COMMUNITIES):
        spread = 0.2
        ents = [{"kind": k,
                 "position": [spread * (j - (len(kinds) - 1) / 2), 0.0],
                 "count": 1} for j, k in enumerate(kinds)]
        A(f"x13-cm-community-{i}", "ecology",
          f"Community: {label}",
          f"Measure the {label} community trajectory.",
          "Equal-count mixed community; trajectory and readouts "
          "characterise cross-kind coupling absent from single-kind "
          "coverage.",
          ["entities"], BASE_MEAS + [READOUT], ents=ents,
          plate={"cell_limit": 300}, dur=180.0, every=6.0,
          tags=["community"])
    for scarce in (0.3, 1.2):
        A(f"x13-cm-predfood-{scarce:g}", "ecology",
          f"Predation under food rate {scarce:g}",
          f"Measure predator-prey persistence at nutrient rate {scarce:g}.",
          "Devorocyte + keratinocyte + phagocyte at two resource levels; "
          "survival ordering documents ecosystem stability.",
          ["nutrient_rate", "entities"], BASE_MEAS,
          params={"nutrient_rate": scarce},
          ents=[{"kind": "devorocyte", "position": [-0.2, 0.0], "count": 1},
                {"kind": "keratinocyte", "position": [0.2, 0.0], "count": 1},
                {"kind": "phagocyte", "position": [0.0, 0.2], "count": 1}],
          plate={"cell_limit": 300}, dur=240.0, every=12.0,
          tags=["community", "predation", "long-horizon"])
    for contam_n in (2, 8):
        A(f"x13-cm-clean-{contam_n}", "ecology",
          f"Contaminated dish with {contam_n} residents",
          f"Measure invasion pressure against {contam_n} resident(s).",
          "Contamination with few residents at two resident counts; the "
          "pair brackets resident survival probability.",
          ["contamination", "entities"], BASE_MEAS + ["deaths"],
          checks={"contamination": True}, params={"nutrient_rate": 0.8},
          plate={"cell_limit": 300},
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0],
                 "count": contam_n}],
          dur=180.0, every=6.0, tags=["community", "invasion"])
    A("x13-cm-bondcolony", "ecology", "Adhesive colony under drag",
      "Measure colony cohesion versus fragmentation in viscous medium.",
      "Glueocyte + photocyte pair at high viscosity: cluster integrity "
      "over the window separates bond strength from drag.",
      ["entities", "viscosity"], BASE_MEAS, params={"viscosity": 2.8},
      ents=[{"kind": "glueocyte", "position": [0.0, 0.0], "count": 1},
            {"kind": "photocyte", "position": [0.05, 0.0], "count": 1}],
      dur=180.0, every=6.0, tags=["community", "bonds"])
    A("x13-cm-stem-grow", "ecology", "Stemocyte population growth",
      "Track stemocyte-driven population expansion.",
      "Stemocyte pair with rich food: division cadence measures the "
      "renewal mechanic end-to-end.",
      ["entities", "nutrient_rate", "plate.cell_limit"],
      ["cells", "births", "deaths"], params={"nutrient_rate": 2.0},
      ents=[{"kind": "stemocyte", "position": [0.0, 0.0], "count": 2}],
      plate={"cell_limit": 200}, dur=240.0, every=12.0,
      tags=["community", "renewal", "long-horizon"])

    # ------------------------------------------------------------------ 10
    # process trajectories (12)
    for rate in (1.5, 2.5, 3.0):
        A(f"x13-pr-growth-{rate:g}", "trajectory",
          f"Growth curve at rate {rate:g}",
          f"Record the {rate:g} rate growth trajectory.",
          "Feeding-rate curve fill: a smooth S-curve is expected; "
          "deviations flag uptake or division-impulse problems.",
          ["nutrient_rate"], BASE_MEAS + ["births"],
          params={"nutrient_rate": rate},
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 2}],
          plate={"cell_limit": 120}, dur=240.0, every=12.0,
          tags=["process", "growth", "trajectory"])
    A("x13-pr-divide-cascade", "process", "Division cascade timing",
      "Measure inter-division intervals in a growing colony.",
      "Fast feed under a 100-cell cap: birth events per interval show "
      "division cadence and impulse correctness under crowding.",
      ["nutrient_rate", "entities", "plate.cell_limit"],
      ["cells", "births"], params={"nutrient_rate": 2.5},
      ents=[{"kind": "photocyte", "position": [0.0, 0.0], "count": 2}],
      plate={"cell_limit": 100}, dur=240.0, every=12.0,
      tags=["process", "division"])
    A("x13-pr-death-spiral", "process",
      "Death spiral under starvation plus radiation",
      "Compound stress: starvation with mutation load.",
      "Radiation 0.09 + zero feed + aging: death ordering distinguishes "
      "mutation deaths from starvation deaths over time.",
      ["radiation", "feed", "cell_aging"],
      ["cells", "deaths", "age_hours"],
      params={"radiation": 0.09}, checks={"cell_aging": True}, feed=0,
      dur=240.0, every=12.0, tags=["process", "stress", "long-horizon"])
    A("x13-pr-cilia-sweep", "process", "Ciliocyte food sweeping",
      "Measure cilia-driven food relocation.",
      "Off-centre ciliocyte with immobile food: displacement of the food "
      "centroid tracks the sweeping mechanic.",
      ["mobile_food", "entities", "feed"], ["food_mass", "cells"],
      checks={"mobile_food": False}, feed=12,
      ents=[{"kind": "ciliocyte", "position": [0.25, 0.0], "count": 1}],
      dur=150.0, every=6.0, tags=["process", "food-geometry"])
    A("x13-pr-flag-burst", "process", "Flagellocyte burst locomotion",
      "Characterise burst swimming in thin medium.",
      "Low viscosity plus fast feed: distance covered per window bounds "
      "the thrust response at the mechanics floor.",
      ["viscosity", "nutrient_rate"], BASE_MEAS + [READOUT],
      params={"viscosity": 0.25, "nutrient_rate": 1.5},
      ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 3}],
      dur=120.0, every=6.0, tags=["process", "locomotion"])
    A("x13-pr-mutation-ladder", "process",
      "Radiation mutation ladder",
      "Track mutation accumulation at mid radiation with point-mutation "
      "filtering.",
      "Radiation 0.045 with point_mutations_only on and feed: the readout "
      "genotype spread separates rate from kind of genetic change.",
      ["radiation", "point_mutations_only", "feed"],
      BASE_MEAS + [READOUT], params={"radiation": 0.045},
      checks={"point_mutations_only": True}, feed=10,
      plate={"cell_limit": 150},
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 4}],
      dur=240.0, every=12.0, tags=["process", "mutation", "ladder"])
    for myo_f in (0.3, 0.7):
        A(f"x13-pr-myocyte-{'low' if myo_f < 0.5 else 'high'}", "process",
          f"Myocyte contraction drive {myo_f:g}",
          f"Measure myocyte force output at friction drive {myo_f:g}.",
          "Myocyte pair under a dynamic-friction setting: contraction "
          "displacement responds to the drive level.",
          ["dynamic_friction", "entities"], BASE_MEAS + [READOUT],
          params={"dynamic_friction": myo_f},
          ents=[{"kind": "myocyte", "position": [0.0, 0.0], "count": 2}],
          dur=120.0, every=6.0, tags=["process", "locomotion"])
    A("x13-pr-devor-feast", "process", "Devorocyte feast response",
      "Measure rapid intake when food is abundant.",
      "Devorocyte in a rich feed window: intake slope documents the feast "
      "end of the feast/famine asymmetry.",
      ["nutrient_rate", "entities"], BASE_MEAS + [READOUT],
      params={"nutrient_rate": 3.0},
      ents=[{"kind": "devorocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["process", "feeding"])
    A("x13-pr-lipo-fast", "process",
      "Lipocyte storage under rich coating",
      "Measure lipid storage rate with coating enabled.",
      "Coated rich food plus lipocytes: storage accumulator growth tests "
      "the storage law against the uncoated reference.",
      ["nutrient_coating", "nutrient_rate"], BASE_MEAS + [READOUT],
      params={"nutrient_coating": 0.6, "nutrient_rate": 2.0},
      ents=[{"kind": "lipocyte", "position": [0.0, 0.0], "count": 2}],
      dur=150.0, every=6.0, tags=["process", "storage"])

    # ------------------------------------------------------------------ 11
    # long-horizon stability (3)
    for dur, tag in ((300.0, "5min"), (360.0, "6min")):
        A(f"x13-lg-stable-{tag}", "trajectory",
          f"Long-horizon stability ({tag})",
          f"Check numerical stability over a {tag} continuous run.",
          "Single phagocyte plus feed at coarse sampling: aggregates must "
          "stay finite and monotone-smooth for the whole window.",
          ["duration_s"], BASE_MEAS,
          ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 1}],
          dur=dur, every=30.0, tags=["long-horizon", "stability"])
    A("x13-lg-pop-sustain", "trajectory",
      "Sustained population under cap",
      "Long run near the population cap with steady feed.",
      "Cap-adjacent population for 5 minutes: division and death must "
      "balance without oscillation blow-up.",
      ["plate.cell_limit", "nutrient_rate"],
      ["cells", "births", "deaths"],
      params={"nutrient_rate": 1.6}, plate={"cell_limit": 80},
      dur=300.0, every=30.0, tags=["long-horizon", "capacity"])

    # ------------------------------------------------------------------ 12
    # calibration cross-checks (4): tie variable couplings to observables
    A("x13-cc-visc-friction", "interaction",
      "Viscosity plus friction coupling probe",
      "Verify drag and friction contributions compose independently.",
      "Flagellocyte at (visc 2.0, dyn 0.75): stopping distance should "
      "roughly add the single-variable effects; super-additivity implies "
      "coupling.",
      ["viscosity", "dynamic_friction"], BASE_MEAS + [READOUT],
      params={"viscosity": 2.0, "dynamic_friction": 0.75},
      ents=[{"kind": "flagellocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["calibration", "coupling"])
    A("x13-cc-light-range", "isolation-slider",
      "Light range without rotation",
      "Isolate the light-range term from rotation.",
      "light_amount 1.4 with light_range 0.2 only: field extent (not "
      "direction) is the manipulated variable.",
      ["light_range", "light_amount"], BASE_MEAS + [READOUT],
      params={"light_amount": 1.4, "light_range": 0.2},
      ents=[{"kind": "photocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["calibration", "light", "isolation"])
    A("x13-cc-geometry-triple", "interaction",
      "Triple food-geometry coupling",
      "Probe lump plus chunk plus coating interplay at mid values.",
      "Mid-geometry triple at moderate coating: the availability curve "
      "exposes multiplicative versus additive geometry effects.",
      ["nutrient_lumpiness", "nutrient_chunk_size", "nutrient_coating",
       "feed"], ["food_mass", "cells"],
      params={"nutrient_lumpiness": 0.5, "nutrient_chunk_size": 0.5,
              "nutrient_coating": 0.5}, feed=10,
      ents=[{"kind": "phagocyte", "position": [0.0, 0.0], "count": 2}],
      dur=150.0, every=6.0, tags=["calibration", "food-geometry",
                                  "coupling"])
    A("x13-cc-salinity-density", "interaction",
      "Salinity plus density cross term",
      "Check osmotic and settling forces do not alias.",
      "Salinity 0.8 + density 2.2 + gravity 0.8: displacement "
      "decomposition separates osmotic cost from medium settling.",
      ["salinity", "density", "gravity"], BASE_MEAS + [READOUT],
      params={"salinity": 0.8, "density": 2.2, "gravity": 0.8},
      ents=[{"kind": "nitrocyte", "position": [0.0, 0.0], "count": 1}],
      dur=120.0, every=6.0, tags=["calibration", "coupling"])

    assert n == 150, f"generator produced {n} experiments, expected 150"