# US-009 — Cross-Backend Comparison Report

7 experiment pair(s): complete=6, unpaired=1

## flagellocyte-roam — unpaired

> only backend(s) present: ['rust'] — a comparison requires both implementations


## nutri-rate-025 — complete

- note: structural: the original backend spawns entities in the microscope phase AFTER the sampling window; the rust backend has them from tick 0 — the cells trajectory comparison is structurally biased for entity experiments
- note: frozen-sandbox caveat: every shared ORIGINAL channel read constant zero across the window while rust progressed — the launched Quick-Sandbox sim clock did not advance on this launch path (spawns DO register in the overlay; age/food never move). Trajectory gaps reflect frozen-vs-stepping simulation, not necessarily model divergence (registry: mec.instrumentation-frozen-sandbox-start).
### Initial-condition variables

| variable | intended | original | rust | status | rel err |
|---|---|---|---|---|---|
| `nutrient_rate` | 0.25 | 0.255 | 0.25 | compared | 0.020000000000000018 |

### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 19 | 0.3158 | 0.562 | 1 | 1 |
| `food_mass` | compared | 19 | 66.21 | 77.53 | 132.4 | 1 |
| `age_hours` | compared | 19 | 1.5 | 1.755 | 3 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| trend | flat | shrinking |
- original: {"survived_to_end": false, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 1, "spawns_rejected": null, "final_inspect_hit": true}
- rust: {"survived_to_end": false, "trend": "shrinking", "under_cap": null, "food_present_ever": true, "spawns_accepted": 1, "spawns_rejected": 0, "final_inspect_hit": null}

## ref-contaminated-default — complete

### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 19 | 290.7 | 477.7 | 1100 | 1.1 |
| `food_mass` | compared | 19 | 264.9 | 310.1 | 531 | 1 |
| `age_hours` | compared | 19 | 1.5 | 1.755 | 3 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| trend | flat | growing |
- original: {"survived_to_end": true, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 0, "spawns_rejected": null, "final_inspect_hit": null}
- rust: {"survived_to_end": true, "trend": "growing", "under_cap": null, "food_present_ever": true, "spawns_accepted": 0, "spawns_rejected": 0, "final_inspect_hit": null}

## ref-phagocyte-baseline — complete

- note: structural: the original backend spawns entities in the microscope phase AFTER the sampling window; the rust backend has them from tick 0 — the cells trajectory comparison is structurally biased for entity experiments
- note: frozen-sandbox caveat: every shared ORIGINAL channel read constant zero across the window while rust progressed — the launched Quick-Sandbox sim clock did not advance on this launch path (spawns DO register in the overlay; age/food never move). Trajectory gaps reflect frozen-vs-stepping simulation, not necessarily model divergence (registry: mec.instrumentation-frozen-sandbox-start).
### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 18 | 0.4444 | 0.6667 | 1 | 1 |
| `food_mass` | compared | 18 | 265 | 309.6 | 529.6 | 1 |
| `age_hours` | compared | 18 | 1.5 | 1.753 | 3 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| trend | flat | shrinking |
- original: {"survived_to_end": false, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 1, "spawns_rejected": null, "final_inspect_hit": true}
- rust: {"survived_to_end": false, "trend": "shrinking", "under_cap": null, "food_present_ever": true, "spawns_accepted": 1, "spawns_rejected": 0, "final_inspect_hit": null}

## salinity-stress — complete

- note: structural: the original backend spawns entities in the microscope phase AFTER the sampling window; the rust backend has them from tick 0 — the cells trajectory comparison is structurally biased for entity experiments
- note: structural: discrete feed is rust-only; the original governs food via the nutrient-rate slider
- note: frozen-sandbox caveat: every shared ORIGINAL channel read constant zero across the window while rust progressed — the launched Quick-Sandbox sim clock did not advance on this launch path (spawns DO register in the overlay; age/food never move). Trajectory gaps reflect frozen-vs-stepping simulation, not necessarily model divergence (registry: mec.instrumentation-frozen-sandbox-start).
### Initial-condition variables

| variable | intended | original | rust | status | rel err |
|---|---|---|---|---|---|
| `nutrient_rate` | 2.0 | 2.0100000000000002 | 2.0 | compared | 0.0050000000000001155 |
| `salinity` | 0.9 | 0.9 | 0.9 | compared | 0.0 |

### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 10 | 3.2 | 3.256 | 5 | 1 |
| `food_mass` | compared | 10 | 268.4 | 316.3 | 530.8 | 1 |
| `age_hours` | compared | 10 | 0.75 | 0.8883 | 1.5 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| survived_to_end | False | True |
| trend | flat | growing |
- original: {"survived_to_end": false, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 3, "spawns_rejected": null, "final_inspect_hit": true}
- rust: {"survived_to_end": true, "trend": "growing", "under_cap": null, "food_present_ever": true, "spawns_accepted": 3, "spawns_rejected": null, "final_inspect_hit": null}

## salt-050-mid-salinity — complete

- note: structural: the original backend spawns entities in the microscope phase AFTER the sampling window; the rust backend has them from tick 0 — the cells trajectory comparison is structurally biased for entity experiments
- note: frozen-sandbox caveat: every shared ORIGINAL channel read constant zero across the window while rust progressed — the launched Quick-Sandbox sim clock did not advance on this launch path (spawns DO register in the overlay; age/food never move). Trajectory gaps reflect frozen-vs-stepping simulation, not necessarily model divergence (registry: mec.instrumentation-frozen-sandbox-start).
### Initial-condition variables

| variable | intended | original | rust | status | rel err |
|---|---|---|---|---|---|
| `salinity` | 0.5 | 0.5 | 0.5 | compared | 0.0 |

### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 19 | 0.7895 | 0.8885 | 1 | 1 |
| `food_mass` | compared | 19 | 265.3 | 310.4 | 531.5 | 1 |
| `age_hours` | compared | 19 | 1.5 | 1.755 | 3 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| trend | flat | shrinking |
- original: {"survived_to_end": false, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 1, "spawns_rejected": null, "final_inspect_hit": true}
- rust: {"survived_to_end": false, "trend": "shrinking", "under_cap": null, "food_present_ever": true, "spawns_accepted": 1, "spawns_rejected": 0, "final_inspect_hit": null}

## salt-090-high-osmotic-load — complete

- note: structural: the original backend spawns entities in the microscope phase AFTER the sampling window; the rust backend has them from tick 0 — the cells trajectory comparison is structurally biased for entity experiments
- note: frozen-sandbox caveat: every shared ORIGINAL channel read constant zero across the window while rust progressed — the launched Quick-Sandbox sim clock did not advance on this launch path (spawns DO register in the overlay; age/food never move). Trajectory gaps reflect frozen-vs-stepping simulation, not necessarily model divergence (registry: mec.instrumentation-frozen-sandbox-start).
### Initial-condition variables

| variable | intended | original | rust | status | rel err |
|---|---|---|---|---|---|
| `salinity` | 0.9 | 0.9 | 0.9 | compared | 0.0 |

### Trajectories

| variable | status | n | MAE | RMSE | max err | rel err |
|---|---|---|---|---|---|---|
| `cells` | compared | 19 | 2.105 | 2.656 | 6 | 1 |
| `food_mass` | compared | 19 | 263 | 307 | 520.6 | 1 |
| `age_hours` | compared | 19 | 1.5 | 1.755 | 3 | 1 |
| __original_absent_note_ | rust-only sample channels (no original overlay equivalent): food_particles, bonds, nitrates, births, deaths, sim_seconds | | | | | |

### Event timing

- status: unavailable
- no cell-count events on original — timing cannot be compared (events may exist at finer resolution than sampling, or structurally unavailable)

### Discrete outcomes

| outcome | original | rust |
|---|---|---|
| food_present_ever | False | True |
| survived_to_end | False | True |
| trend | flat | growing |
- original: {"survived_to_end": false, "trend": "flat", "under_cap": null, "food_present_ever": false, "spawns_accepted": 1, "spawns_rejected": null, "final_inspect_hit": true}
- rust: {"survived_to_end": true, "trend": "growing", "under_cap": null, "food_present_ever": true, "spawns_accepted": 1, "spawns_rejected": 0, "final_inspect_hit": null}

## Aggregate discrepancy ranking (AC 9/10)

| rank | quantity | experiments | mean rel err | max rel err |
|---|---|---|---|---|
| 1 | `traj:cells` | 6 | 1.02 | 1.1 |
| 2 | `traj:food_mass` | 6 | 1 | 1 |
| 3 | `traj:age_hours` | 6 | 1 | 1 |
| 4 | `init:nutrient_rate` | 2 | 0.0125 | 0.02 |
| 5 | `init:salinity` | 3 | 0 | 0 |

### Mechanics contribution (via US-008 registry)

| rank | mechanic | attribution score |
|---|---|---|
| 1 | `mec.instrumentation-sample-overlay` | 3.02 |
| 2 | `mec.instrumentation-frozen-sandbox-start` | 3.02 |
| 3 | `mec.energy-upkeep` | 1 |
| 4 | `mec.nutrient-uptake` | 1 |
| 5 | `mec.timebase` | 1 |

attribution_score sums each mechanic's variables' mean relative errors; it ranks CONTRIBUTION to observed discrepancy, not causation

## Measured vs unverified (AC 11)

- Every row above is either `compared` (numeric evidence), `unavailable` (data missing on one side), `unverified` (no recording), or flagged with a structural caveat.
- Rust-only channels (births/deaths/nitrates/bonds/food_particles) have no original overlay equivalent and are never silently compared.
- Original per-cell state outside the final diagnostics overlay is unreachable; entity-kind/mass comparisons carry the display-unit caveat.
