# US-013 — Unified Tunable Parameter Registry

`parameters.json` is the single source of truth exposing **existing**
Rust simulation parameters to the calibration system. It was built only
after inspecting the simulation (`src/sim/testing.rs`, `substrate.rs`,
`world.rs`, `src/main.rs` spec handling, the tuning UI in
`src/app/settings.rs`) and the US-008 variable registry — no parameter
was invented; every entry maps to a real, documented mutation surface.

## What is registered (73 parameters)

| Family | Count | Type mix | Mutation mechanism |
|---|---|---|---|
| `param.substrate.*` (surface) | 27 | 17 sliders (1 integer-quantized: `nutrient_lump_size`), 6 booleans, 4 plate/control | `--test-cli` spec keys + `set_dish_radius` + `LabSession::from_substrate` |
| `param.cell_tuning.*` (tuning) | 46 | all continuous multipliers | real cell-tuning UI (`draw_cell_tuning`), pure multipliers in `world.rs` |

Each entry carries: canonical id, type (`continuous` / `integer` /
`boolean`), explicit inclusive bounds with notes on special values
(`food_limit=0` means unlimited; the lump-size setter quantizes), the
current default value resolved from the source of truth
(`Substrate::default` / `CellTuning::default` via source parsing), units,
description, enablement flags (`enabled_by_default`, `excluded_reason`),
and a semantics block with a confidence status from
`confidence_vocab` (`confirmed` / `rust-only-confirmed` /
`documented-difference` / `inferred`) — e.g. `initial_nitrates` is marked
`documented-difference` (original `e.z` has different semantics, see
`knowledge/findings.json`), `max_age_hours` is `rust-only-confirmed`.

## Invariants (AC 7, 8)

- **Single source of truth**: the builder PARSES the Rust source
  (`SLIDERS` table, `set_checkbox`, spec keys, `default_*` fns,
  `CellTuning` fields/defaults) and fails loudly if parsing drifts from
  the code — it never hand-copies values.
- Calibration may only VARY VALUES of registered parameters. The
  registry contains no formulas, and no simulation code was changed to
  expose tuning parameters (they are already editable through the real
  UI). AC 8 holds by construction.
- Discrete handling is explicit (AC 6): booleans use `choices:
  [false,true]`; the quantized slider declares quantization semantics;
  integers require whole bounds; `set_default()` type-checks by kind.

## Usage

```powershell
python build_params.py            # (re)build parameters.json from src
python build_params.py validate   # bounds/type/id/semantics check for
                                  # calibration use
```

Calibration include/exclude selection (AC 4):

```python
import sys; sys.path.insert(0, "us013-params")
from build_params import load_existing, calibration_view
reg = load_existing()
view = calibration_view(reg, include=["param.substrate.salinity"],
                        exclude=["param.substrate.food_limit"])
# view = {selected: [...], rejected: [{id, reason}, ...], ...}
```

Bounds are validated at build time and by `validate` before any
optimisation run (AC 5).