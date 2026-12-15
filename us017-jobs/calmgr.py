"""US-017: robust calibration job manager.

Infrastructure for USER-CONTROLLED calibration jobs on top of the
us015 optimiser. Launching this module never starts an optimisation by
itself (AC 10): jobs are created (`create`) and only ever run when the
user explicitly invokes `run <id>`; `selftest` runs bounded synthetic
jobs explicitly tagged `infrastructure-test` (AC 11).

Job lifecycle / safety properties:
  * configuration (AC 1/2): iteration limits, population size, parameter
    selection, dataset, stopping criteria, seeds, weights, priority;
  * observability (AC 3): state.json records status, current generation,
    evaluations completed, invalid-evaluation count, best candidate and
    the per-generation fitness history; a monitor thread refreshes it
    while the job runs; the optimiser console log is captured;
  * checkpoint/recovery (AC 4): every control transition persists the
    CMA-ES checkpoint first; `resume` restarts from it with the
    REMAINING generation budget;
  * pause/resume/cancel (AC 5): cooperative control files
    (control/pause, control/resume, control/cancel) checked between
    generations; the optimiser checkpoints before pausing or exiting;
  * failed evaluations (AC 6) are recorded by the optimiser (penalty +
    error per candidate) and surfaced here as `evaluations_invalid`;
    process-level failures mark the job `failed` with a log tail and
    never corrupt state.json (atomic writes);
  * exclusivity (AC 7): an OS-level exclusive lock on the job directory
    (released automatically if the process dies) allows only ONE runner
    per job at a time;
  * CPU control (AC 8): optional Windows priority class and BLAS thread
    limits for the child process;
  * dataset jobs need NO Android game (AC 9): reference data is read
    from the stored us014 dataset only.

Usage:
    python calmgr.py create myjob --dataset calibration-ref --experiment
        salt-050-mid-salinity --include viscosity --generations 10
    python calmgr.py run myjob
    python calmgr.py status myjob | list | pause myjob | resume myjob |
        cancel myjob [--force]
    python calmgr.py selftest        # bounded infrastructure tests
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
JOBS_DIR = HERE / "jobs"
OPTIMISE = WORKSPACE / "us015-optimise" / "optimise.py"
DATASETS_DIR = WORKSPACE / "us014-dataset" / "datasets"

ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]*$")
JOB_ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]*$")  # job dirs are kebab-case

TERMINAL_STATES = ("completed", "cancelled", "failed")
PAUSE_POLL_S = 3.0


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


# ------------------------------------------------------------------- paths

def job_dir(job_id: str) -> Path:
    return JOBS_DIR / job_id


def cfg_path(job_id: str) -> Path:
    return job_dir(job_id) / "job.json"


def state_path(job_id: str) -> Path:
    return job_dir(job_id) / "state.json"


def control_dir(job_id: str) -> Path:
    return job_dir(job_id) / "control"


def optimise_dir(job_id: str) -> Path:
    return job_dir(job_id) / "optimise-run"


def lock_path(job_id: str) -> Path:
    return job_dir(job_id) / "lock"


# ------------------------------------------------------------- state i/o

def atomic_write_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = Path(str(path) + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(data, indent=1, default=str),
                   encoding="utf-8")
    tmp.replace(path)


def read_json(path: Path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def load_state(job_id: str) -> dict:
    st = read_json(state_path(job_id))
    return st if isinstance(st, dict) else {}


def save_state(job_id: str, **updates) -> dict:
    st = load_state(job_id)
    st.update(updates)
    st["updated_at"] = _now_iso()
    atomic_write_json(state_path(job_id), st)
    return st


# ------------------------------------------------------------------- lock

class JobLock:
    """OS-level exclusive lock (msvcrt): released automatically when the
    owning process dies, so stale locks cannot wedge a job (AC 7)."""

    def __init__(self, path: Path):
        self.path = path
        self._fh = None

    def acquire(self) -> bool:
        import msvcrt
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self._fh = open(self.path, "a+")
        try:
            self._fh.seek(0)
            self._fh.write("\0")
            self._fh.flush()
            self._fh.seek(0)
            msvcrt.locking(self._fh.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            self._fh.close()
            self._fh = None
            return False
        return True

    def release(self) -> None:
        import msvcrt
        if self._fh is not None:
            try:
                self._fh.seek(0)
                msvcrt.locking(self._fh.fileno(), msvcrt.LK_UNLCK, 1)
            except OSError:
                pass
            self._fh.close()
            self._fh = None

    @property
    def held(self) -> bool:
        return self._fh is not None


# ------------------------------------------------------------ config i/o

DEFAULT_CONFIG = {
    # AC 2: every knob the user may configure before starting
    "kind": "calibration",  # AC 11: infrastructure tests are tagged
    "synthetic": None,       # "quadratic" for the synthetic objective
    "dataset": "calibration-ref",
    "experiment": None,
    "target": "original",
    "include": None,         # comma list of parameter names
    "popsize": 8,
    "generations": 12,
    "sigma": 0.3,
    "seed": 20261215,
    "tolfun": 0.0,
    "stagnation": None,
    "eval_timeout": 240.0,
    "weights_file": None,
    "severe_threshold": 2.0,
    "severe_weight": 4.0,
    "baseline": False,
    "priority": None,        # idle | below_normal | normal | high (AC 8)
    "threads": 1,            # BLAS/OpenMP thread limit (AC 8)
    "note": "",
}


def validate_config(cfg: dict) -> list[str]:
    errs = []
    if not isinstance(cfg.get("popsize"), int) or cfg["popsize"] < 4:
        errs.append("popsize must be an integer >= 4")
    if not isinstance(cfg.get("generations"), int) or cfg["generations"] < 1:
        errs.append("generations must be an integer >= 1")
    if not cfg.get("synthetic") and not cfg.get("experiment"):
        errs.append("dataset mode needs --experiment (or use --synthetic)")
    if not cfg.get("synthetic"):
        ds = DATASETS_DIR / str(cfg.get("dataset"))
        if not (ds / "current.lock.json").exists():
            errs.append(f"dataset '{cfg.get('dataset')}' not found")
    if cfg.get("priority") not in (None, "idle", "below_normal",
                                   "normal", "high"):
        errs.append("priority must be idle|below_normal|normal|high")
    if not isinstance(cfg.get("threads"), int) or cfg["threads"] < 1:
        errs.append("threads must be an integer >= 1")
    eid = cfg.get("experiment")
    if eid and heldout_blocks_experiment(eid):
        errs.append(f"experiment '{eid}' is designated held-out "
                    f"(US-021): held-out experiments may not be used "
                    f"for calibration")
    return errs


HELDOUT_JSON = WORKSPACE / "us021-validate" / "heldout.json"


def heldout_blocks_experiment(experiment_id: str) -> bool:
    """US-021 AC 1/2: designated held-out experiments may never be used
    for calibration."""
    try:
        data = json.loads(HELDOUT_JSON.read_text(encoding="utf-8"))
        return experiment_id in (data if isinstance(data, dict) else {})
    except (OSError, json.JSONDecodeError):
        return False


# ------------------------------------------------------------ child build

def build_optimise_cmd(job_id: str, cfg: dict, remaining_budget: int | None,
                       ) -> list[str]:
    cmd = [sys.executable, str(OPTIMISE), "run",
           "--name", job_id,  # unique run id in result.json (US-020/023)
           "--out", str(optimise_dir(job_id)),
           "--popsize", str(cfg["popsize"]),
           "--generations", str(remaining_budget
                                if remaining_budget is not None
                                else cfg["generations"]),
           "--sigma", str(cfg["sigma"]),
           "--seed", str(cfg["seed"]),
           "--eval-timeout", str(cfg["eval_timeout"]),
           "--severe-threshold", str(cfg["severe_threshold"]),
           "--severe-weight", str(cfg["severe_weight"]),
           "--control-dir", str(control_dir(job_id))]
    if cfg.get("synthetic"):
        cmd += ["--synthetic", str(cfg["synthetic"])]
    else:
        cmd += ["--dataset", str(cfg["dataset"]),
                "--experiment", str(cfg["experiment"]),
                "--target", str(cfg.get("target", "original"))]
    if cfg.get("include"):
        cmd += ["--include", str(cfg["include"])]
    if cfg.get("weights_file"):
        cmd += ["--weights-file", str(cfg["weights_file"])]
    if cfg.get("stagnation"):
        cmd += ["--stagnation", str(cfg["stagnation"])]
    if cfg.get("baseline"):
        cmd.append("--baseline")
    if cfg.get("priority"):
        cmd += ["--priority", str(cfg["priority"])]
    return cmd


def child_env(cfg: dict) -> dict:
    """CPU control (AC 8): cap BLAS/OpenMP threads in the child."""
    env = os.environ.copy()
    n = str(max(int(cfg.get("threads", 1)), 1))
    for var in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                "MKL_NUM_THREADS", "NUMEXPR_NUM_THREADS"):
        env[var] = n
    return env


# ------------------------------------------------------------ monitor/progress

def sync_progress(job_id: str) -> dict:
    """Copy the optimiser's per-generation history into state.json so a
    separate `status` call sees live progress (AC 3)."""
    hist = read_json(optimise_dir(job_id) / "history.json")
    if not isinstance(hist, list) or not hist:
        return load_state(job_id)
    gens = []
    evals = invalid = 0
    best_f = None
    for entry in hist:
        gf = entry.get("best_f")
        evals += len(entry.get("evaluations", []) or [])
        invalid += int(entry.get("n_invalid", 0) or 0)
        if isinstance(gf, (int, float)):
            if best_f is None or gf < best_f:
                best_f = float(gf)
        gens.append({"generation": entry.get("generation"),
                     "best_f": gf,
                     "n_invalid": entry.get("n_invalid", 0)})
    return save_state(job_id,
                      current_generation=max(
                          (g["generation"] or 0) for g in gens),
                      generations_done=len(gens),
                      evaluations_total=evals,
                      evaluations_invalid=invalid,
                      best_fitness=best_f,
                      fitness_history=gens)


def _tail(path: Path, n: int = 12) -> str:
    try:
        lines = Path(path).read_text(encoding="utf-8",
                                     errors="replace").splitlines()
        return "\n".join(lines[-n:])
    except OSError:
        return "(no log)"


# ------------------------------------------------------------------- run

def cmd_run(job_id: str, cfg: dict | None = None) -> int:
    """Blocking foreground run of one job. Explicit user action only
    (AC 1/10): nothing else in this system launches jobs."""
    lock = JobLock(lock_path(job_id))
    if not lock.acquire():
        print(f"job '{job_id}' is already being modified by another "
              f"runner (lock held) — refusing to start a conflicting "
              f"job (AC 7)")
        return 2
    try:
        cfg = cfg if cfg is not None else read_json(cfg_path(job_id))
        if not isinstance(cfg, dict):
            print(f"no job config found for '{job_id}'")
            return 2
        st = load_state(job_id)
        if st.get("status") in TERMINAL_STATES:
            print(f"job '{job_id}' already {st['status']} — create a "
                  f"new job to run it again")
            return 2

        # recovery (AC 4): resume from checkpoint with remaining budget
        ck = read_json(optimise_dir(job_id) / "checkpoint.json")
        done_gens = int(ck.get("generation", 0)) if ck else 0
        remaining = max(cfg["generations"] - done_gens, 0)
        if ck and remaining == 0:
            print("checkpoint already used the full generation budget")
            save_state(job_id, status="completed")
            return 0
        for name in ("pause", "resume", "cancel"):
            (control_dir(job_id) / name).unlink(missing_ok=True)

        cmd = build_optimise_cmd(job_id, cfg,
                                 remaining if done_gens else None)
        od = optimise_dir(job_id)
        od.mkdir(parents=True, exist_ok=True)
        log_path = od / "console.log"
        save_state(job_id,
                   status="running", pid=os.getpid(),
                   started_at=st.get("started_at", _now_iso()),
                   resumed_done_generations=done_gens,
                   control={})
        print(f"job '{job_id}' ({cfg.get('kind')}): starting "
              f"({done_gens} generations already done)")
        print(f"  console log: {log_path}")

        stop = threading.Event()

        def monitor():
            while not stop.wait(PAUSE_POLL_S):
                try:
                    sync_progress(job_id)
                except Exception:
                    pass  # never let observability kill the job

        th = threading.Thread(target=monitor, daemon=True)
        th.start()
        try:
            with open(log_path, "a", encoding="utf-8") as log:
                proc = subprocess.Popen(
                    cmd, stdout=log, stderr=subprocess.STDOUT,
                    cwd=str(WORKSPACE), env=child_env(cfg))
            code = proc.wait()
        finally:
            stop.set()
        sync_progress(job_id)

        cancelled = (control_dir(job_id) / "cancel").exists() or code == 3
        paused = (not cancelled
                  and (control_dir(job_id) / "pause").exists())
        result = read_json(od / "result.json")
        if cancelled:
            save_state(job_id, status="cancelled",
                       last_exit_code=code)
            print(f"job '{job_id}' cancelled safely; checkpoint retained "
                  f"in {optimise_dir(job_id)} for resume/inspection")
            return 0
        if paused:
            save_state(job_id, status="paused")
            print(f"job '{job_id}' paused; resume with "
                  f"`python calmgr.py resume {job_id}`")
            return 0
        if code in (0, 1):
            best_params = (result or {}).get("best_parameters")
            save_state(job_id, status="completed",
                       last_exit_code=code,
                       best_parameters=best_params)
            print(f"job '{job_id}' completed: "
                  f"{load_state(job_id).get('evaluations_total')} "
                  f"evaluations, best fitness "
                  f"{load_state(job_id).get('best_fitness')}")
            return 0
        save_state(job_id, status="failed", last_exit_code=code,
                   last_error=_tail(log_path))
        print(f"job '{job_id}' FAILED (exit {code}); log tail:\n"
              f"{_tail(log_path)}")
        return 1
    finally:
        lock.release()


# ---------------------------------------------------------- pause/resume/cancel

def _require_job(job_id: str) -> bool:
    if not job_dir(job_id).exists():
        print(f"unknown job '{job_id}' (us017-jobs/jobs/{job_id})")
        return False
    return True


def cmd_pause(job_id: str) -> int:
    if not _require_job(job_id):
        return 2
    st = load_state(job_id)
    if st.get("status") != "running":
        print(f"job '{job_id}' is not running (status="
              f"{st.get('status')}); nothing to pause")
        return 2
    control_dir(job_id).mkdir(parents=True, exist_ok=True)
    (control_dir(job_id) / "pause").write_text(_now_iso(),
                                               encoding="utf-8")
    (control_dir(job_id) / "resume").unlink(missing_ok=True)
    save_state(job_id, control={"pause": True})
    print(f"pause requested for '{job_id}'; the runner checkpoints and "
          f"waits between generations")
    return 0


def cmd_resume(job_id: str) -> int:
    if not _require_job(job_id):
        return 2
    st = load_state(job_id)
    status = st.get("status")
    # a live runner ALWAYS holds the job lock; acquiring it ourselves
    # therefore means nobody is running (or the runner died).
    lk = JobLock(lock_path(job_id))
    lock_free = lk.acquire()
    if lock_free:
        lk.release()
        if status in ("paused", "running"):
            # runner is gone: restart from the checkpoint (AC 4);
            # cmd_run re-acquires the lock itself.
            cfg = read_json(cfg_path(job_id))
            if not isinstance(cfg, dict):
                print("no job config found")
                return 2
            print(f"restarting '{job_id}' from checkpoint "
                  f"({st.get('generations_done', 0)} generations done)")
            return cmd_run(job_id, cfg)
        print(f"job '{job_id}' is not paused (status={status})")
        return 2
    # runner alive: if it is waiting in its in-process pause loop, wake it
    if not (control_dir(job_id) / "pause").exists():
        print(f"job '{job_id}' has no pending pause (status={status})")
        return 2
    (control_dir(job_id) / "resume").write_text(_now_iso(),
                                                encoding="utf-8")
    (control_dir(job_id) / "pause").unlink(missing_ok=True)
    save_state(job_id, control={"pause": False, "resume": True},
               status="running")
    print(f"resume signal written for '{job_id}' (in-process wait)")
    return 0


def cmd_cancel(job_id: str, force: bool = False) -> int:
    if not _require_job(job_id):
        return 2
    st = load_state(job_id)
    if st.get("status") in TERMINAL_STATES:
        print(f"job '{job_id}' already {st['status']}")
        return 2
    lk = JobLock(lock_path(job_id))
    if lk.acquire():
        # nobody is running: mark directly and clean control files
        for name in ("pause", "resume", "cancel"):
            (control_dir(job_id) / name).unlink(missing_ok=True)
        save_state(job_id, status="cancelled",
                   cancel_reason="forced (no runner process)")
        lk.release()
        print(f"job '{job_id}' marked cancelled")
        return 0
    lk.release()
    if not force:
        print(f"a runner is holding '{job_id}'; cancel signal queued "
              f"(it takes effect at the next generation boundary)")
    control_dir(job_id).mkdir(parents=True, exist_ok=True)
    (control_dir(job_id) / "cancel").write_text(_now_iso(),
                                                encoding="utf-8")
    save_state(job_id, control={"cancel": True})
    print(f"cancel signal written; runner exits safely after checkpointing")
    return 0


# ---------------------------------------------------------------- views

def cmd_status(job_id: str) -> int:
    if not _require_job(job_id):
        return 2
    cfg = read_json(cfg_path(job_id)) or {}
    st = load_state(job_id)
    lk = JobLock(lock_path(job_id))
    alive = lk.acquire()
    lk.release()
    print(f"job '{job_id}'  kind={cfg.get('kind')}  "
          f"objective={'synthetic' if cfg.get('synthetic') else cfg.get('dataset')}")
    for k in ("status", "current_generation", "generations_done",
              "evaluations_total", "evaluations_invalid",
              "best_fitness", "started_at", "updated_at",
              "last_exit_code", "last_error"):
        if k in st:
            print(f"  {k}: {st[k]}")
    if st.get("best_parameters"):
        print(f"  best_parameters: {json.dumps(st['best_parameters'])}")
    fh = st.get("fitness_history") or []
    if fh:
        print("  fitness history (generation: best):")
        for g in fh[-8:]:
            print(f"    gen {g.get('generation')}: {g.get('best_f')}"
                  f"  invalid={g.get('n_invalid')}")
    print(f"  runner alive: {not alive}")
    ctl = [p.name for p in control_dir(job_id).glob("*")] \
        if control_dir(job_id).exists() else []
    if ctl:
        print(f"  control signals pending: {', '.join(sorted(ctl))}")
    return 0


def cmd_list() -> int:
    if not JOBS_DIR.exists():
        print("(no jobs)")
        return 0
    for d in sorted(JOBS_DIR.iterdir()):
        if not d.is_dir():
            continue
        st = load_state(d.name)
        cfg = read_json(d / "job.json") or {}
        print(f"{d.name:<28} {st.get('status', '(never run)'):<12} "
              f"kind={cfg.get('kind', '?'):<19} "
              f"gen {st.get('current_generation', 0)}/"
              f"{cfg.get('generations', '?')}  "
              f"evals {st.get('evaluations_total', 0)}")
    return 0


# ------------------------------------------------------------------ create

def cmd_create(job_id: str, cfg_overrides: dict) -> int:
    if not ID_RE.match(job_id):
        print("job id must match [a-z0-9][a-z0-9-]*")
        return 2
    if job_dir(job_id).exists():
        print(f"job '{job_id}' already exists — pick another id")
        return 2
    cfg = dict(DEFAULT_CONFIG)
    cfg.update({k: v for k, v in cfg_overrides.items() if v is not None})
    errs = validate_config(cfg)
    if errs:
        for e in errs:
            print(f"config error: {e}")
        return 2
    job_dir(job_id).mkdir(parents=True, exist_ok=True)
    atomic_write_json(cfg_path(job_id), cfg)
    save_state(job_id, status="created", created_at=_now_iso())
    print(f"job '{job_id}' created (AC 1: run it manually with "
          f"`python calmgr.py run {job_id}`)")
    return 0


# ---------------------------------------------------------------- selftest

def cmd_selftest() -> int:
    """Bounded infrastructure tests (AC 10/11): synthetic micro-jobs and
    ONE short controlled dataset job — never substantial, overnight, or
    unattended work. Every job created here is tagged
    kind=infrastructure-test."""
    fails = 0
    stamp = time.strftime("%H%M%S")

    def check(name, ok, detail=""):
        nonlocal fails
        print(("PASS " if ok else "FAIL ") + name +
              ("" if ok else f"  ({detail})"))
        fails += 0 if ok else 1

    # 1. create + validation ------------------------------------------------
    ok = cmd_create(f"st-syn-{stamp}", {
        "kind": "infrastructure-test", "synthetic": "quadratic",
        "popsize": 4, "generations": 2, "note": "selftest"}) == 0
    check("create synthetic infrastructure-test job", ok)
    ok = cmd_create(f"st-bad-{stamp}", {"synthetic": None,
                                        "experiment": None}) == 2
    check("invalid config rejected", ok)

    # 2. full tiny run: completion + observability --------------------------
    rc = cmd_run(f"st-syn-{stamp}")
    st = load_state(f"st-syn-{stamp}")
    check("synthetic job completes", rc == 0
          and st.get("status") == "completed", st.get("status"))
    check("progress recorded (gen/evals/fitness history)",
          st.get("generations_done") == 2
          and st.get("evaluations_total", 0) >= 8
          and len(st.get("fitness_history", [])) == 2, st)

    # 3. lock exclusivity (AC 7): a second runner must be refused ---------
    lk = JobLock(lock_path(f"st-syn-{stamp}"))
    held = lk.acquire()
    try:
        rc3 = cmd_run(f"st-syn-{stamp}")
        check("conflicting runner refused while lock held",
              held and rc3 == 2, rc3)
    finally:
        lk.release()
    rel = JobLock(lock_path(f"st-syn-{stamp}"))
    check("lock released cleanly after test", rel.acquire())
    rel.release()

    # 4. cancel path on a real dataset job (bounded, AC 9/10) -------------
    job = f"st-cancel-{stamp}"
    # viscosity AND salinity: fitness is provably sensitive to salinity,
    # so the job keeps iterating and the cancel path gets exercised
    # (a viscosity-only run is fitness-flat and would end early).
    ok = cmd_create(job, {
        "kind": "infrastructure-test",
        "dataset": "calibration-ref", "experiment": "salt-050-mid-salinity",
        "include": "viscosity,salinity", "popsize": 6, "generations": 40,
        "eval_timeout": 120.0,
        "note": "selftest cancel path"}) == 0
    check("create dataset control-test job", ok)
    runner = threading.Thread(target=cmd_run, args=(job,), daemon=True)
    runner.start()
    deadline = time.time() + 90
    while time.time() < deadline \
            and load_state(job).get("status") != "running":
        time.sleep(1)
    check("dataset job reaches running without Android game (AC 9)",
          load_state(job).get("status") == "running",
          load_state(job))
    time.sleep(8)  # let at least one generation boundary appear
    cmd_cancel(job)
    runner.join(timeout=180)
    st = load_state(job)
    check("cancel honoured safely", st.get("status") == "cancelled",
          st.get("status"))
    ck = read_json(optimise_dir(job) / "checkpoint.json")
    hist = read_json(optimise_dir(job) / "history.json")
    check("checkpoint persisted on cancel (AC 4)", ck is not None)
    check("history/history recorded for failed-eval accounting (AC 3)",
          isinstance(hist, list) and len(hist) >= 1, hist)

    # 5. infrastructure vs calibration distinction (AC 11) -----------------
    cfgs = [read_json(job_dir(d.name) / "job.json") or {}
            for d in JOBS_DIR.iterdir() if d.is_dir()]
    check("selftest jobs tagged infrastructure-test",
          all(c.get("kind") == "infrastructure-test"
              for c in cfgs if c))
    print("\nNOTE: no substantial/overnight job was launched (AC 10); "
          "every selftest job was bounded and user-initiated.")
    print(f"\n{'ALL SELFTEST CHECKS PASSED' if not fails else str(fails) + ' FAILURES'}")
    return 1 if fails else 0


# -------------------------------------------------------------------- cli

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="calmgr.py",
                                 description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    c = sub.add_parser("create", help="configure a new job (AC 1/2)")
    c.add_argument("id")
    c.add_argument("--synthetic", default=None,
                   help="use the synthetic objective instead of a dataset")
    c.add_argument("--dataset", default=None)
    c.add_argument("--experiment", default=None)
    c.add_argument("--target", default=None,
                   choices=["original", "rust"])
    c.add_argument("--include", default=None,
                   help="comma list of parameter names to optimise")
    c.add_argument("--popsize", type=int, default=None)
    c.add_argument("--generations", type=int, default=None)
    c.add_argument("--sigma", type=float, default=None)
    c.add_argument("--seed", type=int, default=None)
    c.add_argument("--tolfun", type=float, default=None)
    c.add_argument("--stagnation", type=int, default=None)
    c.add_argument("--eval-timeout", type=float, default=None)
    c.add_argument("--weights-file", default=None)
    c.add_argument("--severe-threshold", type=float, default=None)
    c.add_argument("--severe-weight", type=float, default=None)
    c.add_argument("--baseline", action="store_true", default=None)
    c.add_argument("--priority", default=None,
                   choices=["idle", "below_normal", "normal", "high"])
    c.add_argument("--threads", type=int, default=None)
    c.add_argument("--note", default=None)

    r = sub.add_parser("run", help="manually start a job (explicit only)")
    r.add_argument("id")
    sub.add_parser("list")
    for name in ("status", "pause", "resume"):
        s = sub.add_parser(name)
        s.add_argument("id")
    cc = sub.add_parser("cancel")
    cc.add_argument("id")
    cc.add_argument("--force", action="store_true")
    sub.add_parser("selftest",
                   help="bounded infrastructure tests (tagged "
                        "infrastructure-test)")

    args = ap.parse_args(argv)
    if args.cmd == "create":
        overrides = {
            "kind": "calibration",
            "synthetic": args.synthetic, "dataset": args.dataset,
            "experiment": args.experiment, "target": args.target,
            "include": args.include, "popsize": args.popsize,
            "generations": args.generations, "sigma": args.sigma,
            "seed": args.seed, "tolfun": args.tolfun,
            "stagnation": args.stagnation,
            "eval_timeout": args.eval_timeout,
            "weights_file": args.weights_file,
            "severe_threshold": args.severe_threshold,
            "severe_weight": args.severe_weight,
            "baseline": True if args.baseline else None,
            "priority": args.priority, "threads": args.threads,
            "note": args.note,
        }
        return cmd_create(args.id, overrides)
    if args.cmd == "run":
        return cmd_run(args.id)
    if args.cmd == "list":
        return cmd_list()
    if args.cmd == "status":
        return cmd_status(args.id)
    if args.cmd == "pause":
        return cmd_pause(args.id)
    if args.cmd == "resume":
        return cmd_resume(args.id)
    if args.cmd == "cancel":
        return cmd_cancel(args.id, args.force)
    if args.cmd == "selftest":
        return cmd_selftest()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())