# US-007 Experiment Catalogue — Coverage Report

357 distinct experiments (121 dual-backend, 236 rust-only, 2 original-only).

## By category

- boundary: 33
- ecology: 27
- interaction: 73
- isolation-checkbox: 12
- isolation-plate: 7
- isolation-slider: 67
- organism: 58
- process: 49
- reference: 5
- reproducibility: 11
- trajectory: 15

## Variable coverage (manipulated-variable -> experiment count)

| variable | experiments |
|---|---|
| <kind selection> | 16 |
| <nothing — defaults> | 2 |
| cell_aging | 18 |
| contamination | 11 |
| density | 16 |
| density_gradient | 13 |
| duration_s | 4 |
| dynamic_friction | 15 |
| entities | 122 |
| feed | 15 |
| gravity | 23 |
| initial_nitrates | 11 |
| kill_at_edge | 8 |
| light_amount | 25 |
| light_range | 7 |
| light_rotation | 7 |
| max_age_hours | 1 |
| measure_every_s | 9 |
| mobile_food | 11 |
| nitrates_enabled | 12 |
| nutrient_chunk_size | 9 |
| nutrient_coating | 9 |
| nutrient_lump_size | 7 |
| nutrient_lumpiness | 13 |
| nutrient_rate | 45 |
| plate.cell_limit | 13 |
| plate.dish_diameter | 8 |
| plate.food_limit | 5 |
| plate.initial_nitrates | 5 |
| plate.max_age_hours | 4 |
| point_mutations_only | 4 |
| radiation | 14 |
| repetitions | 5 |
| salinity | 20 |
| speed | 7 |
| static_friction | 12 |
| viscosity | 20 |

## Known gaps (AC 13)

- **Signalling channels S1-S4 / secretion & sensing loops**: exposed in final readouts (`signals`) but no experiment yet exercises a send/sense pair; sensing kinds have baseline-only coverage.
- **Genome editing**: genomes cannot be seeded or mutated externally in either backend; mutation-phenotype experiments rely on the radiation slider as an indirect mutagen.
- **Original per-cell state**: the original exposes only aggregates live plus a single-cell overlay at final inspect; per-cell time series are rust-only.
- **Speed coverage**: only `low`/`high` progressions have dedicated experiments; `normal`/`slow` are covered indirectly via references.
- **nitrates**: toggle/reserve experiments are rust-only (the original exposes a nitrates slider the framework does not map).
- **Original wall-clock cost**: experiments > 120 s sim time are rust-only because the original backend samples in real time.
