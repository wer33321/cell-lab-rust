# US-021 — Independent candidate validation

`validate.py` evaluates calibration candidates on experiments that were
**not** used to optimise them, to detect overfitting and establish
general behavioural accuracy.

## Held-out registry (AC 1/2)

`heldout.json` designates experiments that may never be used for
calibration. Enforcement points:

* `calmgr create --experiment <held-out>` → refused at config validation;
* `optimise.py run --experiment <held-out>` → refused with an explicit
  message;
* `validate.py run` → refuses to score against the candidate's own
  calibration experiment.

```
python us021-validate/validate.py designate add --experiment <id> [--note ...]
python us021-validate/validate.py designate list
python us021-validate/validate.py designate remove --experiment <id>
```

## Validation run (AC 3–9)

```
python us021-validate/validate.py run <run-id> <cand-id> \
    [--dataset calibration-ref] [--target original|rust] \
    [--experiments e1,e2] [--timeout 120]
```

For each held-out experiment:

1. the candidate's parameter set is applied **unchanged** (deep copy, no
   rescaling) on top of the experiment's base spec built from the stored
   definition via the shared framework (`schema.Experiment` +
   `rust_backend.build_spec`) — AC 3;
2. the same experiment is run again with baseline (no override) for the
   baseline-versus-candidate comparison — AC 4;
3. references are the **stored dataset measurements** (target backend
   with fallback to the other side, recorded per experiment) — no
   Android game launch, stored data never modified;
4. fitness per run uses the US-016 transparent objective.

**Reporting (AC 5/6):** per-experiment lines show candidate fitness,
baseline fitness, delta, and a per-experiment REGRESSED/improved flag;
an aggregate line shows candidate vs baseline means; regressions are
listed independently of the aggregate — a regression is flagged even
when the aggregate improves.

**Storage + validation gating (AC 7/8):** every run writes a full report
to `us020-candidates/runs/<run-id>/validation/<cand>-<stamp>.json` and
updates the candidate record (`validation_status`, `last_validation`).
The `validated` flag is true **only** when every held-out experiment
completed and was compared; any failure leaves
`validated=false` with a reason. Exit code 1 when incomplete.

**AC 9:** nothing is applied. The tool prints that applying a validated
candidate to the Rust game is the user's explicit decision.

## Acceptance criteria

| AC | Where |
|----|-------|
| 1 separation | calibration experiment excluded from held-outs; designated set enforced in calmgr/optimise |
| 2 designation | `heldout.json` + `designate` subcommands |
| 3 unchanged values | deep-copied params applied verbatim (selftest asserts no rescale) |
| 4 baseline vs candidate | per-experiment baseline runs + deltas |
| 5 per-experiment + aggregate | report + console output |
| 6 regressions despite aggregate | independent `regressions` list; selftest scenario |
| 7 stored alongside candidate | us020 validation/ records + candidate `last_validation` |
| 8 never validated when incomplete | `validated` gating + exit code |
| 9 user decides application | reminder printed; no apply path exists |

## Tests

`python us021-validate/validate.py selftest` — 16 known-input checks
over a synthetic fixture (injected spec runner): designation +
enforcement in both consumers, verbatim overrides, incomplete → not
validated, calibration-experiment exclusion, per-experiment/aggregate
reporting, complete → validated, no phantom regressions, explicit
regression flagging, unknown ids handled.

Live check (real dataset): validated `us016-smoke:best` on the 3 true
held-out experiments (calibration experiment salt-050 excluded):
all 3 improved vs baseline, aggregate 1.097 → 0.983, validated=true.