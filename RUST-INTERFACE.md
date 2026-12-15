# Rust Implementation Testing Interface (US-005)

A structured testing interface for the **Rust** Cell Lab simulation that
exposes the same conceptual information as the original-game instrumentation
(`us004-runner/`), so experiments can be executed and measured consistently
across the original and the recreation.

Everything lives in [`../src/sim/testing.rs`](../src/sim/testing.rs) as an
additive module — it reads simulation state through public fields/methods and
never alters simulation behaviour (AC 8).

## Two entry points

### 1. Rust library API

```rust
use cell_lab_rust::sim::testing::LabSession;

let mut session = LabSession::new();                 // clean blank baseline
session.set_variable("salinity", 0.6)?;              // original-named slider
session.toggle_variable("cell_aging")?;              // original-named checkbox
let id = session.spawn_cell("phagocyte", [0.0, 0.0], Some(0.0))?;
session.modify_cell(id, Some(2.0), None, None, None, None)?;
session.step_ticks(600);
let snapshot = session.sample();                     // aggregate time series
let readout = session.inspect_cell(id, None);        // per-cell diagnostics
```

### 2. Headless CLI

```
cell-lab-rust --test-cli run [SPEC_JSON]      # run one experiment, print JSON
cell-lab-rust --test-cli run --spec FILE      # run from a spec file
cell-lab-rust --test-cli demo                 # print the demo spec
cell-lab-rust --test-cli vars                 # list substrate variables
```

The CLI builds the same `LabSession` object the library exposes and prints the
structured JSON result (samples + per-cell readouts + spawned ids).

## Spec JSON reference

```jsonc
{
  "substrate": {
    // sliders by ORIGINAL name (same names as us004 VARIABLES.md)
    "salinity": 0.6,
    "nutrient_rate": 1.5,
    "density_gradient": 0.3,          // Rust-native 0..1 (see units note below)
    // checkboxes by ORIGINAL name (bools)
    "cell_aging": true,
    "contamination": false,
    "mobile_food": false,
    // Rust-native plate params
    "dish_diameter": 520.0,
    "cell_limit": 1200,
    "food_limit": 2400,
    "initial_nitrates": 120.0
  },
  "dish_radius": 1.0,
  "spawn": [
    // spread layout: duplicates fan out on a bounded sunflower spiral so
    // large batches stay inside the dish (US-007)
    { "kind": "phagocyte", "pos": [0.0, 0.0], "count": 3, "angle": null,
      // optional per-entry keys (US-007 boundary experiments):
      "stacked": false,        // true = every cell exactly at pos
      "on_reject": "error" }   // "continue" = count rejections, keep running
  ],
  "feed": 10,
  "modify": [ { "id": 1, "mass": 2.0 } ],
  "ticks": 600,
  "sample_every": 60,
  "inspect_after": true
}
```

## Acceptance-criteria mapping

| AC | Capability | Where |
|----|-----------|-------|
| 1 | Identify sim state & update mechanism | `World`, `Cell`, `Substrate`, `step()` — see [`../src/sim/`](../src/sim) |
| 2 | Expose simulation variables | `set_variable` / `get_variable` / `toggle_variable` (original slider+checkbox names) |
| 3 | Programmatic create/modify entities | `spawn_cell`, `remove_cell`, `modify_cell`, `world.feed`, `set_dish_radius` |
| 4 | Reset to controlled initial state | `LabSession::new` / `from_substrate` / `reset`; spec `substrate` block |
| 5 | Time-series at configurable intervals | `sample()` + spec `sample_every` / `ticks` |
| 6 | Entity ids & consistent properties | `Cell.id` stable across samples; `inspect_all` / `inspect_cell` |
| 7 | Control simulation progression | `step_ticks(n)`; run loop advances one tick per sample interval |
| 8 | Avoid changing the simulation | `testing.rs` is additive; no `sim/world.rs` edits in this story |
| 9 | Document original-vs-Rust differences | this section + [`DIFFERENCES.md`](DIFFERENCES.md) |

## Original-vs-Rust differences (AC 9)

The interface deliberately mirrors the original's *concepts*, with these
calibration/semantics differences (full detail in
[`DIFFERENCES.md`](DIFFERENCES.md)):

1. **Units.** The original overlay converts mass→`×10` "ng" and
   diameter→`×1000` "μm". The Rust sim uses abstract world units
   (`DISH_RADIUS = 260`), so `CellReadout.mass`/`.radius` are raw sim values,
   not the original's display scale. Age is converted to hours with the same
   `SECONDS_PER_HOUR = 30` the sim uses internally.
2. **density_gradient sign/scale.** Original `e.j = -2·frac` (descending,
   negative). Rust stores `density_gradient` non-negative `0..1` (validated
   `>= 0`).
3. **nutrient_lumpiness scale.** Original displays `e.p = frac·100` (0..100).
   Rust `nutrient_lumpiness` is a `0..1` fraction.
4. **nutrient_lump_size.** Original is a continuous float law; Rust stores an
   integer particle count. `set_slider` rounds to the nearest integer.
5. **max_age_hours** is Rust-only — the original gates aging with the
   `cell_aging` checkbox and hard-codes lifespan. The runner never sets a
   max age in the original; this interface exposes it only for the Rust side.
6. **No live-process UI hooks.** The original interface tapped menus/overlays;
   the Rust interface calls the library directly, so it is faster and has no
   UI-rendering overhead (AC of US-004's performance concern, inverted).

## Tunable parameter registry (US-013)

The calibration-facing registry of every safely-varied Rust parameter
lives in [`us013-params/parameters.json`](us013-params/parameters.json)
(built by [`us013-params/build_params.py`](us013-params/build_params.py),
which parses this repo's source so values never drift). It covers the 17
sliders, 6 checkboxes, plate/control keys (dish diameter, cell/food
limits, initial nitrates) and the 46 `CellTuning` multipliers editable
through the real tuning UI — no new simulation surface was added.

## Verified live

`cargo test --lib` — 44 tests pass including 3 `sim::testing` tests.
`cell-lab-rust --test-cli run` (demo) produced 11 aggregate samples over a
600-tick run with 3 spawned Phagocytes, correct `sim_seconds`/`age_hours`
relationship, growing food mass, and 3 per-cell readouts with full gene dumps.