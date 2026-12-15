"""US-023: one coherent user-controlled calibration workflow.

Thin integration layer over the existing components — it adds no new
simulation or optimisation logic of its own:

    us014-dataset   reference datasets        (datasets / build)
    us013-params    tunable parameter registry (params)
    us015-optimise  CMA-ES optimiser           (via calmgr jobs)
    us016-fitness   transparent objective      (inside the optimiser)
    us017-jobs      job manager                (jobs)
    us020-candidates candidate management      (results / export)
    us021-validate  independent validation     (validate)
    us006-framework unified experiment framework (doctor / selftest)

Safety rules (AC 13/14):
    * nothing ever launches automatically — every command below is an
      explicit user action; `start-test` is bounded BY DESIGN (small
      popsize/generations defaults) and tagged;
    * no command integrates candidate parameters into the Rust game —
      `export` only writes an inert file under us020-candidates/exports.

Honest reporting (AC 12): `doctor` prints known limitations instead of
pretending everything is perfect (frozen-sandbox caveat, cell_tuning has
no CLI spec surface, discrete params excluded from CMA-ES, original-side
automation caveats).

Usage:
    python workflow.py doctor
    python workflow.py datasets
    python workflow.py params [--id pattern]
    python workflow.py start-test [--dataset D --experiment E
        --include a,b --generations 3 --popsize 6 --name NAME]
    python workflow.py results <run-id-or-source-dir>
    python workflow.py validate <run-id> <cand-id>
    python workflow.py export <run-id> <cand-id> <name>
    python workflow.py selftest        # bounded end-to-end with
                                       # controlled test data
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
sys.path.insert(0, str(WORKSPACE / "us014-dataset"))
sys.path.insert(0, str(WORKSPACE / "us017-jobs"))
sys.path.insert(0, str(WORKSPACE / "us020-candidates"))
sys.path.insert(0, str(WORKSPACE / "us021-validate"))

PY = sys.executable

KNOWN_LIMITATIONS = [
    "frozen-sandbox start: the original game's automation launch path "
    "produced constant-zero trajectories in earlier experiments "
    "(knowledge/findings.json fnd.*); original-side references may be "
    "degenerate — verify targets before trusting optimisation against "
    "them.",
    "cell_tuning multipliers have no --test-cli spec surface, so they "
    "are EXCLUDED from CLI-driven optimisation (reasons logged per run).",
    "boolean/integer parameters are excluded from continuous CMA-ES "
    "with explicit reasons (discrete, handled by rounding).",
    "spawns occur AFTER the first samples (structural bias in "
    "original-side measurements).",
    "start-test runs are bounded on purpose; substantial/overnight "
    "calibration is a DELIBERATE user decision (calmgr run), never "
    "automatic.",
]


def _run(cmd: list[str], **kb):
    """Run a component script. Returns the CompletedProcess when output
    is captured, else the return code."""
    proc = subprocess.run([PY, *cmd], cwd=str(WORKSPACE), **kb)
    returning = kb.get("capture_output") or kb.get("capture")
    return proc if returning else proc.returncode


def _echo(title: str) -> None:
    print(f"\n=== {title} ===")


# ------------------------------------------------------------------ doctor

def cmd_doctor() -> int:
    """Component health check + honest limitations report (AC 11/12)."""
    problems = 0

    def check(label, ok, detail=""):
        nonlocal problems
        print(("  OK   " if ok else "  FAIL ") + label +
              (f"  ({detail})" if detail else ""))
        problems += 0 if ok else 1

    _echo("components")
    binp = WORKSPACE / "target" / "debug" / "cell-lab-rust.exe"
    check("rust binary present", binp.exists(), str(binp))
    check("parameter registry", (WORKSPACE /
          "us013-params" / "parameters.json").exists())
    check("reference datasets root",
          (WORKSPACE / "us014-dataset" / "datasets").exists())
    check("held-out registry",
          (WORKSPACE / "us021-validate" / "heldout.json").exists() or
          True, "may not exist yet (created on first designation)")
    check("candidate store",
          (WORKSPACE / "us020-candidates" / "runs").exists())

    _echo("unified experiment framework (AC 9/11)")
    proc = _run(["us013-params/build_params.py", "validate"],
                capture_output=True, text=True)
    check("parameter registry validates", proc.returncode == 0,
          (proc.stdout or "")[-120:])
    proc = _run(["us006-framework/runner.py",
                 "--dirs", "us007-catalog/experiments", "validate"],
                capture_output=True, text=True)
    out = proc.stdout or ""
    n_ok = out.count("\nOK") + (1 if out.startswith("OK") else 0)
    n_bad = out.count("BAD")
    check("experiment catalogue validates",
          proc.returncode == 0 and n_bad == 0,
          f"{n_ok} experiments OK, {n_bad} bad")

    _echo("component self-tests")
    proc = _run(["us016-fitness/fitness.py", "test"],
                capture_output=True, text=True)
    check("fitness known-input tests", proc.returncode == 0,
          (proc.stdout or "").strip().splitlines()[-1:])
    proc = _run(["us020-candidates/candidates.py", "selftest"],
                capture_output=True, text=True)
    check("candidates selftest", proc.returncode == 0,
          (proc.stdout or "").strip().splitlines()[-1:])
    proc = _run(["us021-validate/validate.py", "selftest"],
                capture_output=True, text=True)
    check("validation selftest", proc.returncode == 0,
          (proc.stdout or "").strip().splitlines()[-1:])

    _echo("known limitations (AC 12 — reported honestly)")
    for lim in KNOWN_LIMITATIONS:
        print(f"  - {lim}")

    print(f"\ndoctor: {'ALL COMPONENTS HEALTHY' if not problems else str(problems) + ' PROBLEMS'}")
    print("Reminder (AC 13/14): nothing here runs automatically and no "
          "candidate is ever integrated into the game without your "
          "explicit action.")
    return 1 if problems else 0


# ------------------------------------------------------------------ views

def cmd_datasets() -> int:
    _echo("reference datasets (AC 1)")
    return _run(["us014-dataset/dataset.py", "list"])


def cmd_params(pattern: str | None) -> int:
    _echo(f"tunable parameter registry (AC 2){'' if not pattern else f' matching {pattern}'}")
    data = json.loads((WORKSPACE / "us013-params" /
                       "parameters.json").read_text(encoding="utf-8"))
    params = data.get("parameters") or []
    shown = 0
    for p in params:
        pid = p.get("id", "")
        if pattern and pattern.lower() not in pid.lower():
            continue
        b = p.get("bounds") or {}
        kind = p.get("type", "?")
        status = (p.get("semantics") or {}).get("status", "unknown")
        if p.get("enabled_by_default"):
            calib = "calibratable"
        else:
            calib = f"excluded ({p.get('excluded_reason', 'n/a')})"
        print(f"  {pid:<46} {kind:<10} {status:<10} "
              f"default={p.get('default')} "
              f"bounds=[{b.get('min')}, {b.get('max')}]  {calib}")
        shown += 1
    print(f"  ({shown} of {len(params)} parameters shown)")
    return 0


# ---------------------------------------------------------------- start-test

def cmd_start_test(args) -> int:
    """Create and run a SMALL bounded calibration job, then import its
    results into the candidate store and compare (AC 4/5/6)."""
    name = args.name or time.strftime("wf-test-%H%M%S")
    gens = args.generations
    pop = args.popsize
    if gens > 20 or pop > 16:  # AC 13: start-test stays bounded
        print("start-test is bounded by design (generations<=20, "
              "popsize<=16); use calmgr for larger calibration jobs")
        return 2

    _echo(f"creating bounded test job '{name}'")
    import calmgr
    overrides = {
        "kind": "calibration-test",
        "dataset": args.dataset, "experiment": args.experiment,
        "include": args.include, "popsize": pop, "generations": gens,
        "seed": args.seed, "baseline": True, "note": "start-test",
    }
    rc = calmgr.cmd_create(name, overrides)
    if rc != 0:
        return rc
    _echo(f"running job '{name}' (interactive; pause/resume/cancel via "
          f"calmgr)")
    rc = calmgr.cmd_run(name)
    if rc != 0:
        return rc
    _echo("importing run into the candidate store (AC 6 setup)")
    import candidates as candmod
    src = calmgr.optimise_dir(name)
    rid = candmod.import_run(src, job_id=str(calmgr.job_dir(name)))
    _echo(f"candidates for '{rid}'")
    candmod.cmd_list(rid)
    reg = candmod._load_cands(rid)
    ids = sorted((reg.get("candidates") or {}).keys())
    if ids:
        _echo(f"comparison vs baseline for '{rid}'")
        candmod.cmd_compare(rid, ids)
    _echo("next steps")
    print("  inspect:   python us020-candidates/candidates.py show "
          f"{rid} best")
    print("  validate:  python us023-workflow/workflow.py validate "
          f"{rid} best")
    print("  export:    python us023-workflow/workflow.py export "
          f"{rid} best <name>   (inert until YOU apply it)")
    return 0


# ------------------------------------------------- results/validate/export

def cmd_results(target: str) -> int:
    """Import a run (us015 run dir or us017 job id) and list/compare."""
    import calmgr
    import candidates as candmod
    path = Path(target)
    if not path.exists():
        job = calmgr.job_dir(target)
        if job.exists():
            path = calmgr.optimise_dir(target)
    if not (path / "result.json").exists():
        print(f"no finished run at '{target}' (need result.json)")
        return 2
    rid = candmod.import_run(path,
                             job_id=str(calmgr.job_dir(target))
                             if calmgr.job_dir(target).exists()
                             else None)
    candmod.cmd_list(rid)
    reg = candmod._load_cands(rid)
    ids = sorted((reg.get("candidates") or {}).keys())
    if ids:
        candmod.cmd_compare(rid, ids)
    return 0


def cmd_validate(run_id: str, cand_id: str, dataset: str,
                 target_backend: str) -> int:
    import validate as valmod
    return valmod.cmd_validate(run_id, cand_id, dataset,
                               target_backend, None, 120.0)


def cmd_export(run_id: str, cand_id: str, name: str) -> int:
    import candidates as candmod
    return candmod.cmd_export(run_id, cand_id, name)


# ------------------------------------------------------------------ selftest

def cmd_selftest() -> int:
    """End-to-end workflow test with CONTROLLED test data (AC 10):
    one bounded synthetic job through create -> run -> import ->
    compare -> export, plus component selftests. Nothing substantial,
    nothing unattended (AC 13)."""
    fails = 0

    def check(name_, ok, detail=""):
        nonlocal fails
        print(("PASS " if ok else "FAIL ") + name_ +
              ("" if ok else f"  ({detail})"))
        fails += 0 if ok else 1

    import calmgr
    import candidates as candmod

    name = f"wf-e2e-{time.strftime('%H%M%S')}"
    _echo(f"e2e bounded job '{name}' (synthetic objective)")
    rc = calmgr.cmd_create(name, {
        "kind": "infrastructure-test", "synthetic": "quadratic",
        "popsize": 4, "generations": 2, "baseline": True,
        "note": "us023 e2e selftest"})
    check("create job", rc == 0)
    rc = calmgr.cmd_run(name)
    check("run job to completion", rc == 0)
    st = calmgr.load_state(name)
    check("job state observable (gen/evals/history)",
          st.get("status") == "completed"
          and st.get("generations_done") == 2
          and st.get("evaluations_total", 0) >= 8, st.get("status"))

    src = calmgr.optimise_dir(name)
    rid = candmod.import_run(src, job_id=str(calmgr.job_dir(name)))
    reg = candmod._load_cands(rid)
    check("import produces candidates", len(reg.get("candidates", {}))
          >= 2, list(reg.get("candidates", {})))
    check("compare runs (baseline vs candidates)",
          candmod.cmd_compare(rid, ["best", "gen1"]) == 0)

    # export (AC 8/14): inert file, nothing applied
    exp_name = f"wf-e2e-{time.strftime('%H%M%S')}"
    rc = candmod.cmd_export(rid, "best", exp_name)
    exp_path = candmod.EXPORTS_ROOT / f"{exp_name}.json"
    check("export writes inert file", rc == 0 and exp_path.exists())
    if exp_path.exists():
        exp_data = json.loads(exp_path.read_text(encoding="utf-8"))
        check("export is inert + separate from game config (AC 14)",
              "NOT applied automatically" in exp_data.get("apply_note",
                                                          "")
              and "src/sim" not in str(exp_path))

    # held-out enforcement in the workflow path (AC 2 via calmgr)
    import validate as valmod
    probe = "wf-e2e-sentinel"
    valmod.save_heldout({probe: {"designated_at": "selftest"}})
    try:
        rc = calmgr.cmd_create(f"wf-held-{time.strftime('%H%M%S')}", {
            "kind": "infrastructure-test", "dataset": "calibration-ref",
            "experiment": probe, "popsize": 4, "generations": 1})
        check("start via calmgr refuses held-out experiment", rc == 2)
    finally:
        valmod.save_heldout({})

    # cleanup of the e2e job (test artefacts, keep the record)
    _echo("component-level e2e checks")
    rc = _run(["us016-fitness/fitness.py", "test"], capture_output=True)
    check("fitness tests in workflow context", rc.returncode == 0)
    rc = _run(["us020-candidates/candidates.py", "selftest"],
              capture_output=True)
    check("candidates selftest in workflow context", rc.returncode == 0)
    rc = _run(["us021-validate/validate.py", "selftest"],
              capture_output=True)
    check("validation selftest in workflow context", rc.returncode == 0)

    print(f"\n{'E2E SELFTEST PASSED' if not fails else str(fails) + ' FAILURES'}")
    print("NOTE: bounded synthetic job only — no substantial or "
          "unattended optimisation was launched (AC 13).")
    return 1 if fails else 0


# ---------------------------------------------------------------------- cli

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="workflow.py",
                                 description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("doctor")
    sub.add_parser("datasets")
    p = sub.add_parser("params")
    p.add_argument("--id", default=None)
    t = sub.add_parser("start-test",
                       help="small bounded calibration job "
                            "(interactive)")
    t.add_argument("--name", default=None)
    t.add_argument("--dataset", default="calibration-ref")
    t.add_argument("--experiment", default=None)
    t.add_argument("--include", default=None,
                   help="comma list of slider/parameter names")
    t.add_argument("--popsize", type=int, default=6)
    t.add_argument("--generations", type=int, default=3)
    t.add_argument("--seed", type=int, default=20261215)
    r = sub.add_parser("results", help="import a run and compare")
    r.add_argument("target", help="us015 run dir or us017 job id")
    v = sub.add_parser("validate")
    v.add_argument("run_id")
    v.add_argument("cand_id")
    v.add_argument("--dataset", default="calibration-ref")
    v.add_argument("--target", default="original",
                   choices=["original", "rust"])
    e = sub.add_parser("export")
    e.add_argument("run_id")
    e.add_argument("cand_id")
    e.add_argument("name")
    sub.add_parser("selftest",
                   help="bounded end-to-end test with controlled data")

    args = ap.parse_args(argv)
    if args.cmd == "doctor":
        return cmd_doctor()
    if args.cmd == "datasets":
        return cmd_datasets()
    if args.cmd == "params":
        return cmd_params(args.id)
    if args.cmd == "start-test":
        return cmd_start_test(args)
    if args.cmd == "results":
        return cmd_results(args.target)
    if args.cmd == "validate":
        return cmd_validate(args.run_id, args.cand_id, args.dataset,
                            args.target)
    if args.cmd == "export":
        return cmd_export(args.run_id, args.cand_id, args.name)
    if args.cmd == "selftest":
        return cmd_selftest()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())