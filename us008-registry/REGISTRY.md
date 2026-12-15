# Cell Lab — Variable & Mechanics Registry (US-008)

55 variables, 25 mechanics. Machine-readable: `registry.json`, `mechanics.json`. Regenerate: `python build_registry.py`.

## Variables

| id | status | orig read | orig write | rust | experiments (manip/meas) |
|---|---|---|---|---|---|
| `var.slider.radiation` | confirmed | read | write | read/write | 10/207 |
| `var.slider.viscosity` | confirmed | read | write | read/write | 10/207 |
| `var.slider.dynamic_friction` | confirmed | read | write | read/write | 5/207 |
| `var.slider.static_friction` | confirmed | read | write | read/write | 6/207 |
| `var.slider.nutrient_rate` | confirmed | read | write | read/write | 32/207 |
| `var.slider.nutrient_chunk_size` | confirmed | read | write | read/write | 4/207 |
| `var.slider.nutrient_lumpiness` | confirmed | read | write | read/write | 7/207 |
| `var.slider.nutrient_lump_size` | confirmed | read | write | read/write | 3/207 |
| `var.slider.nutrient_coating` | confirmed | read | write | read/write | 3/207 |
| `var.slider.salinity` | confirmed | read | write | read/write | 17/207 |
| `var.slider.light_amount` | confirmed | read | write | read/write | 13/207 |
| `var.slider.light_range` | confirmed | read | write | read/write | 6/207 |
| `var.slider.light_rotation` | confirmed | read | write | read/write | 6/207 |
| `var.slider.gravity` | confirmed | read | write | read/write | 15/207 |
| `var.slider.density` | confirmed | read | write | read/write | 9/207 |
| `var.slider.density_gradient` | confirmed | read | write | read/write | 7/207 |
| `var.slider.nitrates_original` | unknown | none | none | none/none | 0/0 |
| `var.slider.max_age_hours` | confirmed | none | none | read/write | 3/25 |
| `var.checkbox.contamination` | confirmed | read | write | read/write | 8/207 |
| `var.checkbox.kill_at_edge` | confirmed | read | write | read/write | 7/207 |
| `var.checkbox.point_mutations_only` | confirmed | read | write | read/write | 3/207 |
| `var.checkbox.cell_aging` | confirmed | read | write | read/write | 14/207 |
| `var.checkbox.mobile_food` | confirmed | read | write | read/write | 9/207 |
| `var.checkbox.nitrates_enabled` | confirmed | none | none | read/write | 2/7 |
| `var.plate.cell_limit` | confirmed | none | write | read/write | 9/207 |
| `var.plate.food_limit` | confirmed | none | write | read/write | 4/205 |
| `var.plate.dish_radius` | confirmed | none | write | read/write | 5/0 |
| `var.plate.initial_nitrates` | confirmed | none | none | read/write | 5/7 |
| `var.control.feed` | confirmed | none | none | read/write | 7/205 |
| `var.control.speed` | confirmed | read | write | none/none | 2/0 |
| `var.aggregate.cells` | confirmed | read | none | read/none | 0/207 |
| `var.aggregate.food_mass` | confirmed | read | none | read/none | 0/205 |
| `var.aggregate.food_particles` | confirmed | none | none | read/none | 0/205 |
| `var.aggregate.bonds` | confirmed | none | none | read/none | 0/1 |
| `var.aggregate.nitrates` | confirmed | none | none | read/none | 0/7 |
| `var.aggregate.births` | confirmed | none | none | read/none | 0/19 |
| `var.aggregate.deaths` | confirmed | none | none | read/none | 0/25 |
| `var.aggregate.age_hours` | confirmed | read | none | read/none | 0/194 |
| `var.aggregate.sim_seconds` | confirmed | none | none | read/none | 0/0 |
| `var.aggregate.spawn_rejected` | confirmed | none | none | read/none | 0/0 |
| `var.cell.id` | confirmed | none | none | read/none | 0/125 |
| `var.cell.kind` | confirmed | read | none | read/none | 0/125 |
| `var.cell.strain_id` | confirmed | none | none | read/none | 0/125 |
| `var.cell.age` | confirmed | read | none | read/none | 0/125 |
| `var.cell.mass` | confirmed | read | none | read/write | 0/125 |
| `var.cell.radius` | confirmed | read | none | read/none | 0/125 |
| `var.cell.position` | confirmed | none | none | read/write | 0/125 |
| `var.cell.velocity` | confirmed | none | none | read/write | 0/125 |
| `var.cell.angle` | confirmed | none | none | read/none | 0/125 |
| `var.cell.angular_velocity` | confirmed | none | none | read/none | 0/125 |
| `var.cell.signals` | confirmed | none | none | read/write | 0/125 |
| `var.cell.mirrored` | confirmed | none | none | read/none | 0/125 |
| `var.cell.mode` | confirmed | read | none | read/write | 0/125 |
| `var.cell.genome` | confirmed | none | none | read/none | 0/125 |
| `var.control.spawn` | confirmed | none | write | read/write | 69/207 |

## Mechanics

| id | status | variables | experiments |
|---|---|---|---|
| `mec.timebase` | confirmed | 3 | 10 |
| `mec.integration` | confirmed | 4 | 0 |
| `mec.energy-upkeep` | confirmed | 3 | 6 |
| `mec.aging-gates` | confirmed | 3 | 6 |
| `mec.mutation` | confirmed | 2 | 8 |
| `mec.fluid-drag` | confirmed | 4 | 35 |
| `mec.contact-repulsion` | confirmed | 1 | 2 |
| `mec.adhesion-bonds` | confirmed | 3 | 1 |
| `mec.light-field` | confirmed | 3 | 11 |
| `mec.settling-field` | confirmed | 3 | 14 |
| `mec.division` | confirmed | 3 | 4 |
| `mec.nutrient-uptake` | confirmed | 4 | 26 |
| `mec.mass-radius` | confirmed | 2 | 1 |
| `mec.kind-mechanics` | confirmed | 3 | 42 |
| `mec.predation-protection` | confirmed | 2 | 6 |
| `mec.rim-confinement` | confirmed | 3 | 6 |
| `mec.spin-damping` | confirmed | 2 | 14 |
| `mec.contamination` | confirmed | 2 | 8 |
| `mec.food-geometry` | confirmed | 3 | 21 |
| `mec.nitrogen-ledger` | inferred | 4 | 5 |
| `mec.instrumentation-ui-automation` | confirmed | 2 | 0 |
| `mec.instrumentation-screen-sleep` | confirmed | 1 | 0 |
| `mec.instrumentation-headless-errors` | confirmed | 0 | 21 |
| `mec.instrumentation-frozen-sandbox-start` | confirmed | 4 | 0 |
| `mec.instrumentation-sample-overlay` | confirmed | 3 | 3 |

## Visible gaps / unknowns (AC 10)

- `var.slider.nitrates_original`: [unknown] Meaning UNKNOWN — recorded as a gap, not guessed (AC 10).
- `mec.nitrogen-ledger`: [inferred] Cross-backend equivalence is UNVERIFIED — flagged, not assumed (AC 10).
