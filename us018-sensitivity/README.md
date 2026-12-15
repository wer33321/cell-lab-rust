# US-018 — Parameter sensitivity & identifiability analysis

`sensitivity.py` answers three questions before any optimisation run:
**which parameters move observable behaviour, how strongly, and whether
the available experiments can even tell them apart.**

## Method (AC 1)

Controlled perturbations of the Rust simulation: each analysed parameter
is run at its registry default and at ±delta (a fraction of the registry
range, default 0.1). The observable response is the **signed relative
change** of each shared channel (`cells`, `food_mass`, `age_hours`) vs
the unperturbed baseline run, normalised by the smaller of the two series
means (the US-016 convention — dimensionless and comparable across
channels). Pearson correlation of the signed effect vectors exposes
pairwise indistinguishability.

## Outputs

* **Per parameter (AC 2)**: total sensitivity = mean |effect| across
  experiments/channels, plus the per-experiment/per-channel breakdown.
* **Identifiability (AC 3)**: pairs with |corr| ≥ 0.95 are flagged
  CORRELATED — their effects cannot be separated on the chosen
  experiment set.
* **Two distinct failure modes (AC 4)**, reported separately:
  * `weak-influence` — barely moves anything (|effect| < 0.02);
  * `non-identifiable` — moves things, but the dataset cannot separate
    it from a correlated parameter.

## Storage & inspection (AC 5/6)

Analyses are stored in `analysis/<name>.json`, tied to the dataset
version, experiment list, parameter bounds/defaults, perturbation
settings, run provenance (rust binary hash) and a method description.
Inspect with `report <name>` (ranked table + per-experiment channels +
correlated pairs) or `list`.

## Honesty limit (AC 7)

This measures **observable behaviour of the Rust simulation only**. It
never claims hidden original-game parameters were measured; every stored
analysis and every report carries the disclaimer. No Android game
launch is required: perturbation responses come from the Rust
`--test-cli`.

## Usage

```
python us018-sensitivity/sensitivity.py run [--dataset calibration-ref]
    [--experiments e1,e2] [--include viscosity,salinity] [--delta 0.1]
    [--name NAME]
python us018-sensitivity/sensitivity.py report <name>
python us018-sensitivity/sensitivity.py list
python us018-sensitivity/sensitivity.py selftest
```

Defaults keep runs bounded (first 4 dataset experiments, first 3
calibratable surface parameters); override with `--experiments`/`--include`.

## Tests

`selftest`: 10 known-input checks with injected fake runs
(identical-effect pair → correlated/non-identifiable; flat parameter →
weak-influence; distinction between the two modes; storage binding;
disclaimer presence; report rendering).