# Original Game vs Rust Implementation — Variable/Interface Differences

Cross-reference for comparing the two testing interfaces:
- **Original** (instrumented over ADB/WSA): `us004-runner/` (`VARIABLES.md`,
  `GAPS.md`)
- **Rust** (in-process library + CLI): `src/sim/testing.rs`,
  `RUST-INTERFACE.md`

This doc lists every place the two interfaces diverge, so an experiment can be
translated between them without silently changing meaning.

## Slider mapping (17)

| Original slider | Original var | Original law/value range | Rust field | Rust range | Same? |
|-----------------|--------------|--------------------------|------------|-----------|-------|
| radiation | e.c | frac·0.09 → 0..0.09 | radiation | 0..0.09 | yes (law) |
| viscosity | e.g | frac·150 → 0.2..3.0 | viscosity | 0.2..3.0 | yes |
| dynamic_friction | e.m | frac·8 → 0..1 | dynamic_friction | 0..1 | yes |
| static_friction | e.l | frac·8 → 0..1 | static_friction | 0..1 | yes |
| nutrient_rate | e.a | frac·15 → 0..3 | nutrient_rate | 0..3 | yes |
| nutrient_chunk_size | e.b | frac·1.1304+0.0216 | nutrient_chunk_size | 0.0216..1.152 | yes |
| nutrient_lumpiness | e.p | frac·100 → 0..100 | nutrient_lumpiness | 0..1 | **scale ×100** |
| nutrient_lump_size | e.q | frac·0.19+0.01 (float) | nutrient_lump_size | integer count | **type** |
| nutrient_coating | e.o | frac → 0..1 | nutrient_coating | 0..1 | yes |
| salinity | e.n | frac → 0..1 | salinity | 0..1 | yes |
| light_amount | e.d | frac·2 → 0..2 | light_amount | 0..2 | yes |
| light_range | e.f | frac → 0..1 | light_range | 0..1 | yes |
| lightT / lightT rotation | e.e | frac → 0..1 | light_rotation | 0..1 | yes |
| gravity | e.i | frac → 0..1 | gravity | 0..1 | yes |
| density | e.h | frac·6.6−3.3 → −3.3..3.3 | density | −3.3..3.3 | yes |
| density gradient | e.j | −2·frac → −2..0 (DESC) | density_gradient | 0..1 (≥0) | **sign+scale** |
| nitrates (enabled) | e.z | frac → 0..1 | initial_nitrates | ≥0 | **different meaning** |

## Checkbox mapping (5 original + Rust extras)

| Original checkbox | Var | Rust field | Default | Same? |
|-------------------|-----|-----------|---------|-------|
| add_random (contaminate) | e.w | contamination | false | yes |
| aging | e.v | cell_aging | true | yes |
| die_edge | e.x | kill_at_edge | false | yes |
| mobile_food | e.y | mobile_food | false | yes |
| tweak (point mutations only) | e.u | point_mutations_only | true | yes |
| — | — | nitrates_enabled | false | **Rust-side nitrate toggle** |

## Plate / intent extras

| Original (PlayActivity extras) | Value | Rust equivalent | Same? |
|--------------------------------|-------|-----------------|-------|
| maxCells | 1000 (default) | Substrate.cell_limit | default differs (1200) |
| maxFoods | 3500 | Substrate.food_limit | default differs (2400) |
| radius | 1.0 | Substrate.dish_diameter / set_dish_radius | yes (scaled) |
| name / old / challenge | strings | (not modeled) | **not exposed** |

## Per-cell readout fields

Both expose: kind/type, age, mass, radius/diameter, position, velocity,
heading angle, angular velocity, active mode, mirrored flag, signal levels
(S1–S4), colour. Differences:

- **Units** — original converts mass→ng (×10) and diameter→μm (×1000); Rust
  reports raw sim units. (See units note in `RUST-INTERFACE.md`.)
- **Genes** — the Rust `CellReadout.genes` dumps the full serialized genome
  (adhesin params, division, secretion, senses, swim/muscle force, etc.); the
  original info tool shows a subset (age/mass/diameter/nitrogen/toxins/injury/
  lift/mode/type/tag/mutations/swim force/speed) and hides signal channels
  behind an advanced-info setting.
- **Nitrogen reserve / toxins / injury / lift** — original fields not all have
  a dedicated Rust readout field; the Rust side exposes mass/radius/mode and
  the genome instead. Where the original shows a nitrogen/toxin/injury gauge,
  the Rust equivalent must be derived from the world state or substrate.

## Access-model differences (why they differ, not bugs)

- The **original** interface reads the running app through `uiautomator`
  overlays (sample-info text, tool dialogs, info-tool TextViews) over ADB into
  WSA. Values are *observed* through the UI; sliders report realized progress,
  per-cell data is a human-facing overlay with locale decimal commas.
- The **Rust** interface calls the simulation library directly (no UI, no ADB),
  so numbers are exact, units are the sim's own, and writes go straight to
  struct fields (`modify_cell`). This is why the Rust side is deterministic and
  has no rendering overhead — and why its units differ from the original's
  display calibration.

When porting an experiment from one interface to the other, apply the scale/
sign conversions above; the underlying physical intent is identical for every
"yes" row.