"""US-024: local control server for the calibration/test dashboard.

A dependency-free (Python stdlib) localhost server that turns the
static dashboard into a live control surface:

  * serves the dashboard site (us010-dashboard/site) at /
  * experiment runner: run catalogue experiments (rust and/or
    original backend) with live log streaming and run history
  * configs: create/edit named parameter configurations (bounds from
    the US-013 registry), diff two configs, import saved game plates,
    launch the game with a config (--apply-config, US-024 Rust flag),
    stop the launched game
  * fitness studio: read/write the US-016 weights file, preview a
    scoring of any saved run pair with the current weights
  * job control: calmgr create/run/pause/resume/cancel via API
  * compare: per-variable deltas + trajectories for any two runs

Safety: binds 127.0.0.1 only; all writes stay inside the project tree
(or the game's own data folder when explicitly asked); the server only
ever stops game processes it launched itself; nothing ever applies a
calibration candidate automatically.

Usage:  python us024-control/control_server.py [--port 8765]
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
import uuid
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlparse

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
SITE = WORKSPACE / "us010-dashboard" / "site"
CONFIGS_ROOT = HERE / "configs"
RESULTS_ROOT = HERE / "results"
LOGS_ROOT = HERE / "logs"
FITNESS_FILE = HERE / "fitness-weights.json"
RUNS_FILE = HERE / "runs-history.json"
GAME_BIN = next(
    (p for p in (WORKSPACE / "target" / "release" / "cell-lab-rust.exe",
                 WORKSPACE / "target" / "debug" / "cell-lab-rust.exe")
     if p.is_file()),
    WORKSPACE / "target" / "debug" / "cell-lab-rust.exe")
GAME_PLATES = Path(os.environ.get("LOCALAPPDATA", ".")) / "CellLabRust" / "plates"

sys.path.insert(0, str(WORKSPACE / "us006-framework"))
sys.path.insert(0, str(WORKSPACE / "us016-fitness"))
sys.path.insert(0, str(WORKSPACE / "us017-jobs"))

DEF_ROOTS = [WORKSPACE / "us007-catalog" / "experiments",
             WORKSPACE / "us006-framework" / "experiments"]
RESULT_ROOTS = [WORKSPACE / "us006-framework" / "results",
                WORKSPACE / "us006-framework" / "results-verify",
                WORKSPACE / "us007-catalog" / "results-sample",
                WORKSPACE / "us009-compare" / "results",
                WORKSPACE / "us009-compare" / "results-e2e",
                WORKSPACE / "us007-catalog" / "results-x13-smoke",
                RESULTS_ROOT]

STATE: dict = {"runs": {}, "game": None, "threads": {}}
STATE_LOCK = threading.Lock()
ID_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")


# ------------------------------------------------------------------- utils

def _atomic_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(data, indent=1, default=str), encoding="utf-8")
    tmp.replace(path)


def _read_json(path: Path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def _tail(path: Path, n: int = 60) -> str:
    try:
        lines = Path(path).read_text(encoding="utf-8",
                                     errors="replace").splitlines()
        return "\n".join(lines[-n:])
    except OSError:
        return "(no log yet)"


def load_params_registry() -> list[dict]:
    data = _read_json(WORKSPACE / "us013-params" / "parameters.json") or {}
    return data.get("parameters") or []


def registry_by_name() -> dict:
    out = {}
    for p in load_params_registry():
        out[p["id"].split(".", 2)[-1]] = p
    return out


# --------------------------------------------------------------- experiments

def catalog() -> list[dict]:
    import schema
    found = {}
    for root in DEF_ROOTS:
        if not root.is_dir():
            continue
        for path in sorted(root.glob("*.json")):
            try:
                exp = schema.Experiment.from_file(path)
                exp.validate()
            except Exception:
                continue
            found.setdefault(exp.id, {
                "id": exp.id, "name": exp.name or exp.id,
                "category": exp.category, "backends": exp.backends,
                "duration_s": exp.duration_s,
                "measure_every_s": exp.measure_every_s,
                "repetitions": exp.repetitions,
                "entities": len(exp.entities),
            })
    return sorted(found.values(), key=lambda e: e["id"])


def find_latest_samples(experiment: str, backend: str,
                        root: str | None = None) -> tuple[list, str] | None:
    """Newest samples.json for (experiment, backend); newest mod-time
    wins across result roots (optionally filtered to one root name)."""
    best = None
    for rroot in RESULT_ROOTS:
        if root and root not in str(rroot):
            continue
        rep_root = rroot / experiment / backend
        if not rep_root.is_dir():
            continue
        for rep_dir in sorted(rep_root.iterdir()):
            sp = rep_dir / "samples.json"
            if not sp.is_file():
                continue
            meta = rep_dir / "meta.json"
            mtime = meta.stat().st_mtime if meta.is_file() \
                else sp.stat().st_mtime
            if best is None or mtime >= best[0]:
                best = (mtime, sp,
                        str(rroot.relative_to(WORKSPACE)))
    if best is None:
        return None
    samples = _read_json(best[1]) or []
    return samples, best[2]


# ------------------------------------------------------------------- runs

def start_run(payload: dict) -> dict:
    ids = payload.get("ids") or []
    if not ids:
        raise ValueError("ids required")
    for i in ids:
        if not ID_RE.match(str(i)):
            raise ValueError(f"bad experiment id {i!r}")
    backend = payload.get("backend") or None
    reps = payload.get("reps")
    rid = ("run-" + time.strftime("%Y%m%d-%H%M%S") + "-"
           + uuid.uuid4().hex[:6])
    out = RESULTS_ROOT / rid
    cmd = [sys.executable,
           str(WORKSPACE / "us006-framework" / "runner.py"),
           "--dirs", str(DEF_ROOTS[0]), "run", *map(str, ids),
           "--out", str(out)]
    if backend:
        cmd += ["--backend", str(backend)]
    if isinstance(reps, int) and reps > 0:
        cmd += ["--reps", str(reps)]
    LOGS_ROOT.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_ROOT / f"{rid}.log"
    log = open(log_path, "w", encoding="utf-8")
    proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT,
                            cwd=str(WORKSPACE))
    record = {"id": rid, "status": "running", "ids": list(map(str, ids)),
              "backend": backend, "reps": reps,
              "started": time.strftime("%Y-%m-%dT%H:%M:%S"),
              "pid": proc.pid, "log": str(log_path),
              "out": str(out.relative_to(WORKSPACE))}
    with STATE_LOCK:
        STATE["runs"][rid] = record
        _persist_runs()

    def _watch():
        code = proc.wait()
        log.close()
        with STATE_LOCK:
            rec = STATE["runs"].get(rid, {})
            if rec.get("status") != "cancelled":
                rec["status"] = "completed" if code == 0 else "failed"
            rec["exit_code"] = code
            rec["finished"] = time.strftime("%Y-%m-%dT%H:%M:%S")
            _persist_runs()

    threading.Thread(target=_watch, daemon=True).start()
    return record


def _run_progress(rec: dict) -> dict:
    """Completed/total repetitions parsed from the live runner log."""
    done = total = 0
    try:
        log = Path(rec.get("log") or "")
        if log.is_file():
            text = log.read_text(encoding="utf-8", errors="replace")
            done = sum(1 for line in text.splitlines()
                       if ": PASS" in line or ": FAIL" in line
                       or ": PARTIAL" in line)
    except OSError:
        pass
    # expected repetition count from the experiment definitions
    from schema import Experiment, discover
    try:
        found = discover(DEF_ROOTS)
        for eid in rec.get("ids") or []:
            exp = found.get(eid)
            if exp is None:
                continue
            total += (rec.get("reps") or exp.repetitions)
    except Exception:
        total = 0
    return {"done": done, "total": total or None}


def stop_run(rid: str) -> dict:
    """Kill a running experiment batch (the runner AND its children).

    Only runs this server started can be stopped; PIDs come from the
    server's own record, never from a name-based search.
    """
    with STATE_LOCK:
        rec = STATE["runs"].get(rid)
    if rec is None:
        raise ValueError("unknown run")
    if rec.get("status") != "running":
        raise ValueError("run is not active")
    pid = rec.get("pid")
    if not pid:
        raise ValueError("no process id recorded")
    subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"],
                   capture_output=True)
    with STATE_LOCK:
        rec["status"] = "cancelled"
        rec["finished"] = time.strftime("%Y-%m-%dT%H:%M:%S")
        _persist_runs()
    return {"stopped": rid}


def run_series(rid: str) -> dict:
    """Stored samples for a run (exists per rep as soon as it finishes)."""
    with STATE_LOCK:
        rec = STATE["runs"].get(rid)
    out = None
    if rec is None:
        for d in sorted(RESULTS_ROOT.iterdir(), reverse=True):
            if d.name == rid and d.is_dir():
                out = d
                break
    else:
        p = WORKSPACE / rec.get("out", "")
        out = p if p.is_dir() else None
    if out is None:
        raise ValueError("no results directory for this run yet")
    series: dict = {}
    for exp_dir in sorted(out.iterdir()):
        if not exp_dir.is_dir():
            continue
        for be_dir in sorted(exp_dir.iterdir()):
            if not be_dir.is_dir():
                continue
            for rep in sorted(be_dir.glob("rep-*")):
                samples = _read_json(rep / "samples.json")
                if samples:
                    series[f"{exp_dir.name}/{be_dir.name}/rep-"
                           f"{rep.name.split('-', 1)[1]}"] = samples
    return {"run": rid, "series": series}


def monitor_runs() -> None:
    """Ingest runs executed outside this server so history stays whole."""
    if not RESULTS_ROOT.is_dir():
        return
    for d in sorted(RESULTS_ROOT.iterdir(), reverse=True)[:60]:
        if not d.is_dir() or d.name in STATE["runs"]:
            continue
        metas = list(d.glob("*/*/meta.json"))
        if metas:
            STATE["runs"][d.name] = {
                "id": d.name, "status": "completed (external)",
                "ids": sorted({p.parent.parent.name for p in metas}),
                "backend": "mixed", "started": "",
                "log": "", "out": str(d.relative_to(WORKSPACE))}
            _persist_runs()


def _persist_runs() -> None:
    _atomic_json(RUNS_FILE, list(STATE["runs"].values()))


# ------------------------------------------------------------------- configs

def configs_list() -> list[dict]:
    out = []
    if CONFIGS_ROOT.is_dir():
        for p in sorted(CONFIGS_ROOT.glob("*.json")):
            c = _read_json(p) or {}
            c["name"] = p.stem
            out.append(c)
    return out


def config_save(name: str, parameters: dict) -> dict:
    if not ID_RE.match(name or ""):
        raise ValueError("bad config name "
                         "(letters, digits, dot, dash, underscore)")
    reg = registry_by_name()
    unknown = [k for k in parameters if k not in reg]
    if unknown:
        raise ValueError(f"unknown parameter(s): {unknown[:8]}")
    cfg = {"name": name,
           "created": next((c.get("created") for c in configs_list()
                            if c["name"] == name),
                           time.strftime("%Y-%m-%dT%H:%M:%S")),
           "updated": time.strftime("%Y-%m-%dT%H:%M:%S"),
           "parameters": {k: v for k, v in parameters.items()}}
    _atomic_json(CONFIGS_ROOT / f"{name}.json", cfg)
    return cfg


def config_delete(name: str) -> None:
    p = CONFIGS_ROOT / f"{name}.json"
    if p.is_file():
        p.unlink()
    else:
        raise ValueError("no such config")


def config_diff(a: dict, b: dict) -> list[dict]:
    keys = sorted(set(a.get("parameters", {})) | set(b.get("parameters", {})))
    rows = []
    for k in keys:
        va, vb = a["parameters"].get(k), b["parameters"].get(k)
        if va != vb:
            rows.append({"parameter": k, "a": va, "b": vb,
                         "delta": (None if not isinstance(va, (int, float))
                                   or not isinstance(vb, (int, float))
                                   else vb - va)})
    return rows


def import_plate(plate_name: str, config_name: str) -> dict:
    """Snapshot a saved game plate into a config (known substrate keys)."""
    data = _read_json(GAME_PLATES / plate_name)
    if not isinstance(data, dict):
        raise ValueError("plate not readable")
    substrate = (data.get("world") or {}).get("substrate") or {}
    reg = registry_by_name()
    params = {}
    for key, value in substrate.items():
        if key in reg and isinstance(value, (int, float)) \
                and not isinstance(value, bool):
            params[key] = value
    if not params:
        raise ValueError("plate has no known substrate parameters")
    return config_save(config_name, params)


# --------------------------------------------------------------- game launch

def _alive(pid: int) -> bool:
    from ctypes import byref, c_void_p, windll, wintypes
    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
    kernel32 = windll.kernel32
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,
                                  False, pid)
    if not handle:
        return False
    code = wintypes.DWORD()
    ok = kernel32.GetExitCodeProcess(c_void_p(handle), byref(code))
    kernel32.CloseHandle(c_void_p(handle))
    return bool(ok) and code.value == 259  # STILL_ACTIVE


def launch_game(config_name: str | None, spec: dict | None) -> dict:
    with STATE_LOCK:
        cur = STATE.get("game")
        if isinstance(cur, dict) and cur.get("pid") and _alive(cur["pid"]):
            raise ValueError("a game launched from this server is still "
                             "running; stop it first (or close its window "
                             "and press Stop)")
    if config_name:
        cfg = next((c for c in configs_list() if c["name"] == config_name),
                   None)
        if cfg is None:
            raise ValueError("no such config")
        payload = {"substrate": cfg["parameters"]}
    elif spec:
        payload = spec
    else:
        raise ValueError("config or spec required")
    fname = f"launch-{uuid.uuid4().hex[:8]}.json"
    _atomic_json(HERE / fname, payload)
    proc = subprocess.Popen([str(GAME_BIN), "--apply-config",
                             str(HERE / fname)], cwd=str(WORKSPACE))
    rec = {"pid": proc.pid, "config": config_name,
           "launched": time.strftime("%Y-%m-%dT%H:%M:%S"),
           "spec_file": fname}
    with STATE_LOCK:
        STATE["game"] = rec
    return rec


def stop_game() -> dict:
    with STATE_LOCK:
        rec = STATE.get("game")
    if not isinstance(rec, dict) or not rec.get("pid"):
        return {"stopped": False, "reason": "no game launched here"}
    try:
        subprocess.run(["taskkill", "/PID", str(rec["pid"]), "/T", "/F"],
                       capture_output=True, timeout=10)
    except Exception:
        pass
    with STATE_LOCK:
        STATE["game"] = None
    return {"stopped": True}


def game_state() -> dict:
    with STATE_LOCK:
        rec = STATE.get("game")
    if isinstance(rec, dict) and rec.get("pid"):
        return {**rec, "alive": _alive(rec["pid"])}
    return {"alive": False}


# ------------------------------------------------------------------- fitness

def fitness_get() -> dict:
    from fitness import (DEFAULT_WEIGHTS, SEVERE_THRESHOLD,
                         SEVERE_WEIGHT)
    data = _read_json(FITNESS_FILE) or {}
    return {"weights": data.get("weights", DEFAULT_WEIGHTS),
            "severe_threshold": data.get(
                "severe_threshold", SEVERE_THRESHOLD),
            "severe_weight": data.get("severe_weight", SEVERE_WEIGHT),
            "saved": bool(data),
            "file": str(FITNESS_FILE.relative_to(WORKSPACE))}


def fitness_save(payload: dict) -> dict:
    from fitness import DEFAULT_WEIGHTS
    w = dict(DEFAULT_WEIGHTS)
    w.update(payload.get("weights") or {})
    for k, v in w.items():
        if not isinstance(v, (int, float)) or v < 0:
            raise ValueError(f"weight {k} must be a number >= 0")
    out = {"weights": w,
           "severe_threshold": float(payload.get("severe_threshold",
                                               2.0)),
           "severe_weight": float(payload.get("severe_weight", 4.0)),
           "updated": time.strftime("%Y-%m-%dT%H:%M:%S")}
    _atomic_json(FITNESS_FILE, out)
    return out


def fitness_preview(payload: dict) -> dict:
    """Score a saved run pair with the CURRENT fitness settings."""
    from fitness import compute_fitness
    a = find_latest_samples(payload.get("experiment_a"),
                            payload.get("backend_a", "original"))
    b = find_latest_samples(payload.get("experiment_b"),
                            payload.get("backend_b", "rust"))
    if a is None or b is None:
        raise ValueError("one of the two runs has no stored samples")
    cfg = fitness_get()
    res = compute_fitness({"samples": b[0]}, {"samples": a[0]},
                          weights=cfg["weights"],
                          severe_threshold=cfg["severe_threshold"],
                          severe_weight=cfg["severe_weight"])
    return {"total": res.total, "severe_hits": res.severe_hits,
            "components": [c.to_dict() for c in res.components],
            "weights": cfg["weights"],
            "a": {"experiment": payload["experiment_a"],
                  "backend": payload.get("backend_a", "original"),
                  "root": a[1]},
            "b": {"experiment": payload["experiment_b"],
                  "backend": payload.get("backend_b", "rust"),
                  "root": b[1]}}


# ------------------------------------------------------------------- compare

def compare_runs(payload: dict) -> dict:
    from fitness import aligned_rel_rmse, derive_categorical
    a = find_latest_samples(payload.get("experiment_a"),
                            payload.get("backend_a", "original"))
    b = find_latest_samples(payload.get("experiment_b"),
                            payload.get("backend_b", "rust"))
    if a is None or b is None:
        raise ValueError("one of the two runs has no stored samples")
    sa, sb = a[0], b[0]
    channels = {}
    for ch in ("cells", "food_mass", "age_hours"):
        va = [float(r[ch]) for r in sa
              if isinstance(r.get(ch), (int, float))]
        vb = [float(r[ch]) for r in sb
              if isinstance(r.get(ch), (int, float))]
        channels[ch] = {"rmse": aligned_rel_rmse(vb, va),
                        "a_mean": (sum(va) / len(va)) if va else None,
                        "b_mean": (sum(vb) / len(vb)) if vb else None,
                        "n_a": len(va), "n_b": len(vb)}
    return {"experiment_a": payload["experiment_a"],
            "backend_a": payload.get("backend_a", "original"),
            "root_a": a[1],
            "experiment_b": payload["experiment_b"],
            "backend_b": payload.get("backend_b", "rust"),
            "root_b": b[1], "channels": channels,
            "categorical_a": derive_categorical(sa),
            "categorical_b": derive_categorical(sb),
            "series_a": sa[:200], "series_b": sb[:200]}


# ---------------------------------------------------------------------- jobs

def jobs_list() -> list[dict]:
    import calmgr
    out = []
    root = calmgr.JOBS_DIR
    if root.is_dir():
        for d in sorted(root.iterdir()):
            if not d.is_dir():
                continue
            st = calmgr.load_state(d.name)
            cfg = calmgr.read_json(d / "job.json") or {}
            out.append({"id": d.name, "status": st.get("status"),
                        "kind": cfg.get("kind"),
                        "current_generation":
                            st.get("current_generation"),
                        "generations_budget": cfg.get("generations"),
                        "evaluations_total": st.get("evaluations_total"),
                        "best_fitness": st.get("best_fitness"),
                        "updated_at": st.get("updated_at")})
    return out


def job_action(action: str, job_id: str, payload: dict) -> dict:
    import calmgr
    if action == "create":
        rc = calmgr.cmd_create(job_id, {
            k: v for k, v in payload.items()
            if v is not None and k != "id"})
        if rc != 0:
            raise ValueError("create failed (config validation rejected "
                             "it — held-out experiments are refused)")
        return {"created": job_id}
    if action == "run":
        t = STATE["threads"].get(job_id)
        if t is not None and t.is_alive():
            raise ValueError("job already running in this server")
        t = threading.Thread(target=calmgr.cmd_run, args=(job_id,),
                             daemon=True)
        with STATE_LOCK:
            STATE["threads"][job_id] = t
        t.start()
        return {"running": job_id}
    if action == "pause":
        if calmgr.cmd_pause(job_id) != 0:
            raise ValueError("pause not possible right now "
                             "(job not running?)")
        return {"paused": job_id}
    if action == "resume":
        # cmd_resume may RESTART the job in-process (blocking), so never
        # call it on the HTTP thread
        def _do_resume():
            try:
                calmgr.cmd_resume(job_id)
            except Exception:
                pass
        threading.Thread(target=_do_resume, daemon=True).start()
        return {"resumed": job_id}
    if action == "cancel":
        if calmgr.cmd_cancel(job_id, bool(payload.get("force"))) != 0:
            raise ValueError("cancel not possible right now")
        return {"cancelled": job_id}
    raise ValueError("unknown job action")


# ---------------------------------------------------------------------- HTTP

class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):  # keep the console quiet
        pass

    def _send(self, code: int, data, ctype="application/json"):
        if isinstance(data, bytes):
            body = data
        elif isinstance(data, str):
            body = data.encode("utf-8")
        else:
            body = json.dumps(data, default=str).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", ctype + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def _body(self) -> dict:
        length = int(self.headers.get("Content-Length") or 0)
        if not length:
            return {}
        try:
            return json.loads(self.rfile.read(length).decode("utf-8"))
        except json.JSONDecodeError:
            return {}

    def do_GET(self):  # noqa: N802
        url = urlparse(self.path)
        path = unquote(url.path)
        q = parse_qs(url.query)
        try:
            if path in ("/", "/index.html"):
                f = SITE / "index.html"
                if not f.is_file():
                    return self._send(
                        500, "dashboard not built (run us010-dashboard/"
                             "build_dashboard.py)", "text/plain")
                return self._send(200, f.read_bytes(), "text/html")
            if path == "/data.js":
                f = SITE / "data.js"
                if f.is_file():
                    return self._send(200, f.read_bytes(),
                                      "application/javascript")
                return self._send(404, b"no data.js", "text/plain")
            if path == "/api/health":
                monitor_runs()
                return self._send(200, {"ok": True, "server": True,
                                        "game": game_state()})
            if path == "/api/experiments":
                return self._send(200, catalog())
            if path == "/api/runs":
                monitor_runs()
                with STATE_LOCK:
                    runs = list(STATE["runs"].values())
                for rec in runs:
                    if rec.get("status") == "running":
                        rec["progress"] = _run_progress(rec)
                return self._send(200, runs)
            m = re.match(r"^/api/runs/([^/]+)/series$", path)
            if m:
                return self._send(200, run_series(m.group(1)))
            if m is None:
                m = re.match(r"^/api/runs/([^/]+)/log$", path)
            if m:
                with STATE_LOCK:
                    rec = STATE["runs"].get(m.group(1))
                log = rec.get("log") if rec else None
                tail = int((q.get("tail") or ["80"])[0])
                return self._send(
                    200, {"id": m.group(1),
                          "status": rec.get("status") if rec else "?",
                          "log": _tail(Path(log), tail) if log
                          else "(no log)"})
            if path == "/api/configs":
                return self._send(200, configs_list())
            if path == "/api/plates":
                plates = sorted(p.name for p in GAME_PLATES.glob("*.json"))\
                    if GAME_PLATES.is_dir() else []
                return self._send(200, plates)
            if path == "/api/fitness":
                return self._send(200, fitness_get())
            if path == "/api/jobs":
                return self._send(200, jobs_list())
            if path == "/api/game":
                return self._send(200, game_state())
            m = re.match(r"^/api/configs/([^/]+)/diff$", path)
            if m:
                other = (q.get("with") or [""])[0]
                a = next((c for c in configs_list()
                          if c["name"] == m.group(1)), None)
                b = next((c for c in configs_list()
                          if c["name"] == other), None)
                if a is None or b is None:
                    return self._send(404, {"error": "config not found"})
                return self._send(200, config_diff(a, b))
            if path == "/api/series":
                found = find_latest_samples((q.get("experiment") or [""])[0],
                                            (q.get("backend") or ["rust"])[0])
                return self._send(200, {
                    "samples": found[0] if found else [],
                    "root": found[1] if found else None})
            return self._send(404, {"error": "not found"})
        except Exception as exc:
            return self._send(500, {"error": f"{type(exc).__name__}: {exc}"})

    def do_POST(self):  # noqa: N802
        url = urlparse(self.path)
        path = unquote(url.path)
        body = self._body()
        try:
            if path == "/api/runs":
                return self._send(200, start_run(body))
            m = re.match(r"^/api/runs/([^/]+)/stop$", path)
            if m:
                return self._send(200, stop_run(m.group(1)))
            if path == "/api/configs":
                return self._send(200, config_save(
                    body.get("name") or "", body.get("parameters") or {}))
            m = re.match(r"^/api/configs/([^/]+)/launch$", path)
            if m:
                return self._send(200, launch_game(m.group(1), None))
            if path == "/api/game/launch-spec":
                return self._send(200, launch_game(None, body))
            if path == "/api/game/stop":
                return self._send(200, stop_game())
            m = re.match(r"^/api/plates/([^/]+)/snapshot$", path)
            if m:
                return self._send(
                    200, import_plate(
                        m.group(1),
                        body.get("name")
                        or ("plate-" + re.sub(r"[^A-Za-z0-9]+", "-",
                                              m.group(1)).strip("-"))))
            if path == "/api/fitness":
                return self._send(200, fitness_save(body))
            if path == "/api/fitness/preview":
                return self._send(200, fitness_preview(body))
            if path == "/api/compare":
                return self._send(200, compare_runs(body))
            if path == "/api/jobs":
                return self._send(
                    200, job_action("create", body.get("id") or "", body))
            m = re.match(r"^/api/jobs/([^/]+)/(run|pause|resume|cancel)$",
                         path)
            if m:
                return self._send(
                    200, job_action(m.group(2), m.group(1), body))
            return self._send(404, {"error": "not found"})
        except ValueError as exc:
            return self._send(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        except Exception as exc:
            return self._send(500, {"error": f"{type(exc).__name__}: {exc}"})

    def do_DELETE(self):  # noqa: N802
        m = re.match(r"^/api/configs/([^/]+)$", urlparse(self.path).path)
        if m:
            try:
                config_delete(m.group(1))
                return self._send(200, {"deleted": m.group(1)})
            except ValueError as exc:
                return self._send(404, {"error": str(exc)})
        return self._send(404, {"error": "not found"})


def main() -> int:
    ap = argparse.ArgumentParser(prog="control_server.py",
                                 description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=int, default=8765)
    ap.add_argument("--host", default="127.0.0.1",
                    help="localhost only, by design")
    args = ap.parse_args()
    # restore previous run records (statuses like cancelled survive restarts;
    # anything recorded as still "running" cannot be — its process is gone)
    hist = _read_json(RUNS_FILE)
    if isinstance(hist, list):
        for rec in hist:
            if not isinstance(rec, dict) or not rec.get("id"):
                continue
            if rec.get("status") == "running":
                rec["status"] = "interrupted"
            STATE["runs"].setdefault(rec["id"], rec)
    monitor_runs()
    srv = ThreadingHTTPServer((args.host, args.port), Handler)
    print(f"control server on http://{args.host}:{args.port} "
          f"(dashboard + APIs) — Ctrl+C stops it")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("stopping")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())