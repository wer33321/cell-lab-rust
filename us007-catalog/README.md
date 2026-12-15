# US-007 — Scientific Experiment Catalogue

357 distinct experiment definitions investigating the Cell Lab simulation
(207 base + 150 `x13-*` gap-first experiments from
[`catalog_extra.py`](catalog_extra.py), added for US-013)
variables and behaviours, built on the US-006 neutral experiment format.

## Contents

| path | what |
|---|---|
| `experiments/*.json` | 207 schema-valid, neutral definitions (drop-in for the US-006 executor) |
| `build_catalog.py` | regenerates everything deterministically (the design source) |
| `coverage.json` | machine-readable coverage: variable → experiments, per-experiment metadata (AC 12) |
| `COVERAGE.md` | human coverage report incl. gap analysis (AC 13) |
| `results-sample/` | verification-run output for a representative subset |

## Usage

The catalogue plugs into the US-006 executor with no runner changes —
definitions are discovered from any directory passed via `--dirs`:

```
cd us006-framework
python runner.py --dirs ..\us007-catalog\experiments list
python runner.py --dirs ..\us007-catalog\experiments validate
python runner.py --dirs ..\us007-catalog\experiments run salt-090-high-osmotic-load --backend rust
python runner.py --dirs ..\us007-catalog\experiments run --all --backend rust --out ..\us007-catalog\results-all
```

Add new experiments by dropping a JSON file into `experiments/` (AC 10), or by
extending `build_catalog.py` and regenerating (keeps `coverage.json` in sync).

## Design principles

- **Every experiment states a scientific objective** (`objective` field) and a
  method description; nothing is a bare parameter tweak. Isolation
  experiments exist to feed a *contrast pair* (e.g. aging off ↔ on) against a
  declared reference baseline (`ref-*`).
- **Two-variable interaction experiments** are designed as extreme/contrast
  corners readable against the single-variable isolations (the 2×2 salinity ×
  nutrient-rate grid is the canonical example).
- **Distinctness is enforced, not assumed** (AC 14): unique ids plus a
  scientific fingerprint (parameters + checkboxes + entities + feed + plate +
  duration + sampling + speed + repetitions). The builder reports any
  fingerprint collisions; the shipped catalogue has none.
- Each definition records what it **manipulates** (`manipulates`) and what it
  **measures** (`measures`): aggregate time-series fields
  (`cells`, `food_mass`, `food_particles`, `age_hours`, `births`, `deaths`,
  `bonds`, `nitrates`) or the per-cell `cell_readout` at final state.

## Backend policy

`auto_backends()` derives the backend list per experiment:

- **Both backends** (106): experiments inside the original's variable
  vocabulary (sliders/checkboxes with verified mappings), generic user-cell
  entities, sim durations ≤ 120 s, sampling ≥ 0.5 s.
- **Rust-only** (101): needs a specific cell kind (the original synthesizer
  spawns only generic user cells), discrete `feed`, rust-only plate params
  (`max_age_hours`, `initial_nitrates`), fine sampling, durations > 120 s
  (the original samples in real time), or `nutrient_lump_size` > 100 (outside
  the original's representable law range).
- **Original-only** (2): simulation-speed progression checks (the rust sim
  steps at a fixed dt; speed is an original-only concept).

## Verification status

- All 207 definitions pass `Experiment.validate()` and the framework-level
  `runner.py validate` (209 OK incl. the two US-006 examples).
- A representative subset (16 experiments across reference/isolation/
  organism/ecology/process/boundary/trajectory families) was executed live
  against the rust backend (`results-sample/`), all PASS.
- The original-only speed experiment was executed live on the original
  backend (PASS), proving the catalogue plug-in path for both backends.
- Bugs found and fixed while verifying the catalogue (all in the testing
  interface, none in simulation behaviour):
  - `--test-cli` error paths used to pop a modal Windows error dialog and
    block forever under headless drivers — now suppressed for all
    headless paths (`src/main.rs`).
  - Large single-point spawn batches (> ~21) fell outside the dish with the
    old linear spread and were hard-rejected; spawns now fan out on a
    bounded sunflower spiral, with optional `stacked` (exact-position) and
    `on_reject: "continue"` (count rejections instead of failing) per-entry
    keys — documented in `RUST-INTERFACE.md`.