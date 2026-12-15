# Simulation Variable Catalog — Original Cell Lab (US-004)

Every important simulation variable exposed by the testing system, its Rust
control equivalent, the original's exact slider law, default, and edge-case
handling. Source of truth: decompiled `com.saterskog.cell_lab.o` (substrate
screen), `PlayActivity` L260–278 (Quick-Sandbox defaults), and the Rust
workspace's `src/app/plate.rs` controls.

Slider contract (original, `o.onProgressChanged` L131–225): progress
`p ∈ [0,1000]`, `frac = p/1000`, `value = law(frac)`. The runner sets sliders
with a two-stage absolute drag (clamp-to-zero, then exact delta) and reports
the realized integer progress; realized values are deterministic.

## Sliders (17)

| name | Rust control | Env field | law(frac) | orig range | sandbox default | on-screen label |
|---|---|---|---|---|---|---|
| radiation | Radiation: | e.c | frac·0.09 | 0..0.09 | 0.0 | Radiation level: |
| viscosity | Viscosity: | e.g | frac·150 | 0.2..3.0* | 60.0 | Substrate viscosity: |
| fricd | Dynamic friction: | e.m | frac·8 | 0..1* | 0.0 | Dynamic friction: |
| frics | Static friction: | e.l | frac·8 | 0..1* | 0.0 | Static friction: |
| food | Nutrient rate: | e.a | frac·15 | 0..3* | 10.5 | Nutrient rate: |
| food_size | Nutrient chunk size: | e.b | frac·1.1304+0.0216 | 0.2..2* | 0.25 | Nutrient chunk size: |
| food_lump | Nutrient lumpiness: | e.p | frac·100 | 0..1 | 0.0 | Nutrient lumpiness |
| food_lump_size | Nutrient lump size: | e.q | frac·0.19+0.01 | 1..15* | 0.03 | Nutrient lump size |
| food_layer | Nutrient coating: | e.o | frac | 0..1 | 0.0 (Java default) | Nutrient coating |
| salinity | Salinity: | e.n (float) | frac | 0..1 | 0.3 | Salinity: |
| light | Light amount: | e.d | frac·2 | 0..2 | 0.0 statically; plate-created plates start higher† | Light amount: |
| lightRange | Light range: | e.f | frac | 0..1 | 0.0 | Light range: |
| lightT | Light rotation: | e.e | frac | 0..1 | 0.0 | (below fold) |
| grav | Gravity: | e.i | frac | 0..1 | 0.0 | (below fold) |
| dens | Medium density: | e.h | frac·6.6−3.3 | −3.3..3.3 | 0.0 | (below fold) |
| grad | Density gradient: | e.j | −2·frac (descending!) | −2..0 | 0.0 | (below fold) |
| nitrates | (no Rust control) | e.z | frac | 0..1 | 1.0 | (below fold, hidden in some modes) |

\* the Rust workspace's slider range column is the port's own display range
(the Rust `Substrate` stores rescaled values); the original law/range columns
are authoritative for the original game. `python runner.py list-vars
--json` prints this catalog machine-readably.
† direct `am start` sandbox leaves e.d at the Java default 0.0; plates created
through the in-app New Plate flow showed the knob ~1/3 — plate-creation path
not yet statically confirmed (marked UNKNOWN, not assumed).

## Checkboxes (5) — readable AND verifiable (checked= in the UI dump)

| name | Rust control | Env field | default | label |
|---|---|---|---|---|
| add_random | Contaminate with random cells | e.w | false | Contaminate with random cells |
| aging | Cell aging | e.v | **true** | Cell aging |
| die_edge | Kill cells at edge | e.x | false | Kill cells at edge |
| mobile_food | Mobile food | e.y | false | Mobile food |
| tweak | Only point mutations | e.u | false | Only point mutations |

## Plate params (intent extras, PlayActivity L276–278)

`maxCells` int (default 1000), `maxFoods` int (default 3500), `radius` double
(dish radius scale, default 1.0). Set at launch via `--cells/--food/--radius`.

## Measured live aggregates (read-only, every tick via the app's own overlay)

substrate age (h), cell count, food mass — parsed from the sample-info text
node; entity-level reads are listed under limitations.

## Edge cases accounted for

1. **Below-fold controls** — gravity/density/gradient/lightT/nitrates need a
   ScrollView swipe; `apply_settings` scrolls automatically when those keys appear.
2. **Descending law** — `grad` decreases with progress; the value↔progress
   inverse is direction-aware bisection (verified: grad −1.0 → progress 348).
3. **Quantization** — progress is integer 0..1000; realized values are
   recomputed from realized progress and reported (e.g. dens −1.0 realizes as
   −1.0032 at progress 348).
4. **Off-track drags** — stage-1 clamp drags beyond the track's left edge with
   coordinates floored at 4 px; stage-2 target is clamped inside the track.
5. **Value readback race** — the app shows the set value for only 500 ms after
   release (`o` L221 + L371–382); the 2.2 s uiautomator channel cannot catch
   it, so verification uses deterministic realized-progress math, with
   checkbox state (which IS exposed) used for toggle verification.
6. **Hidden rows** — some modes hide grad/lightT/salinity/nitrates rows
   (`o` onCreateView visibility=8); `set_slider` fails explicitly with
   "not on screen" rather than tapping blindly.
7. **Number format** — sample-info numbers use locale grouping (comma
   decimal); the parser normalizes `,`→`.`.
8. **State leakage between experiments** — every experiment forces a process
   stop and relaunches, so Environment always starts from the confirmed
   defaults above; no cross-run contamination.
9. **Aging default true** — the aging checkbox starts checked; tests that want
   immortal cells must toggle it off explicitly.

## Not adjustable / not readable (with reasons)

- Per-cell variables (pos/vel/mass/signals): no external channel (no root,
  not debuggable, no Frida) — only aggregates and the built-in CSV logger's
  generation buckets.
- Genome/mode parameters: editable only through the in-app Genome editor UI
  (reachable via the GENOME tab tap sequence), not via this catalog.
- Initial-value readback of sliders: SeekBar progress is not exported via
  accessibility; defaults above are statically confirmed instead.

## Additional surfaces found by the completeness sweep (see GAPS.md)

- **Simulation speed** (temperature menu, `temp_button_id`): low / normal /
  high / slow — `runner.py --speed high` (H=0..3, PlayActivity L679–706).
- **Microscope tools** (`tool_button_id`): cell / move / add / remove / info —
  live-verified labels: Cell synthesizer (spawns), Optical tweezers (move),
  Cell boost (charges an existing cell, does NOT spawn), Cell removal, Cell
  diagnostics — `runner.py --tool add`; entity spawn/delete/reposition (AC 4).
- **Cell inspector** (diagnostics tool + tap): per-cell age, mass, diameter,
  nitrogen reserve, toxins (+ injury, lift, S1–S4 channels and production
  rates when enabled) — `runner.py --inspect X Y` places a fresh cell at the
  point via the synthesizer, relocates it from a screenshot, taps it with the
  diagnostics tool and captures the readout. Verified live end-to-end:
  `Age: 0,10 h / Mass: 2,88 ng / Diameter: 26,8 μm / Nitrogen reserve: 100% /
  Active mode: M1 / Type: Phagocyte / Tag: User cell` (locale decimal commas —
  parser normalizes).
- **Rust-only variable**: `Max age (h)` has no original slider (aging is
  checkbox-gated; lifespan hard-coded) — never set in the original.
- **App preferences**: `log_stats`, `ask_sterilize_sample`,
  `ask_discard_sample`, `music` — not writable without root (documented).

## Behaviour-preservation note (AC 12)

All setter paths are human-equivalent `input` gestures on visible controls —
the shipped UI code path, so measurement stays valid. Nothing writes
SharedPreferences, patches views, or hooks the process.