"""US-015: CMA-ES optimisation wrapper.

Integrates the reputable `cma` (pycma, Hansen formulation) package with:
  * normalized [0,1] parameter space (bounds come from the US-013
    registry; decoding back to physical values happens in optimise.py),
  * per-seed determinism: pycma reseeds its sampling RNG at each
    construction, so a run using ONE runner instance (the normal loop
    pattern, one process per run) is fully reproducible from its seed;
    interleaving constructions of several seeded instances is not
  * checkpoint save/resume by injecting mean/sigma/covariance state.

AC coverage: algorithm integration (AC 2), seeds (AC 7), checkpoints
(AC 8). Future algorithms plug in beside this module (the optimiser
only needs ask/tell).
"""
from __future__ import annotations

import json
import warnings
from pathlib import Path

import numpy as np

warnings.filterwarnings("ignore", message=".*matplotlib.*")

import cma  # noqa: E402


class CMAESRunner:
    """Minimal ask/tell driver with checkpointing.

    Parameters are already normalized to [0, 1] by the caller; this class
    knows nothing about physics.
    """

    def __init__(self, x0: list[float], sigma0: float, *, popsize: int,
                 max_generations: int, seed: int, x_bounds_lo: float = 0.0,
                 x_bounds_hi: float = 1.0, tolfun: float = 0.0,
                 max_stagnation: int | None = None, verbose: int = -9):
        self.seed = seed
        self.dims = len(x0)
        # pycma's `seed` option is unreliable in this build: reproducibility
        # comes from seeding the global numpy RNG immediately before EACH
        # ask() — pycma samples through the global stream, so ask sequences
        # are identical across processes for a fixed seed (verified).
        self._rng = np.random.default_rng(seed)
        opts = {
            "popsize": popsize,
            "maxiter": max_generations,
            "verbose": verbose,
            "bounds": [x_bounds_lo, x_bounds_hi],  # normalized space
        }
        # explicit stopping criteria only: pycma's ENABLED-BY-DEFAULT
        # tolfun can silently end a run after one generation when the
        # objective is insensitive to the searched parameters, violating
        # the configured iteration limit (US-017 job semantics). Users
        # opt in via --tolfun / --stagnation.
        opts["tolfun"] = tolfun if tolfun else None
        if max_stagnation:
            opts["tolfunhist"] = max_stagnation
        self.es = cma.CMAEvolutionStrategy(list(x0), sigma0, opts)
        self.generation = 0
        self.history: list[dict] = []

    # -------------------------------------------------------------- loop

    def ask(self) -> list[list[float]]:
        np.random.seed(int(self._rng.integers(0, 2**31)))
        return [list(x) for x in self.es.ask()]

    def tell(self, xs: list[list[float]], fs: list[float]) -> None:
        self.es.tell(xs, fs)
        self.generation += 1

    def record(self, xs: list[list[float]], fs: list[float],
               extra: dict | None = None) -> None:
        best_i = int(np.argmin(fs))
        entry = {
            "generation": self.generation,
            "best_x": list(xs[best_i]),
            "best_f": float(fs[best_i]),
            "mean_x": [float(v) for v in self.es.result.xbest],
            "sigma": float(self.es.sigma),
            "n_invalid": int(extra.get("n_invalid", 0)) if extra else 0,
        }
        if extra:
            entry.update({k: v for k, v in extra.items()
                          if k != "n_invalid"})
        self.history.append(entry)

    def stop_requested(self) -> bool:
        s = bool(self.es.stop())
        if s and __import__("os").environ.get("CMAES_DEBUG"):
            print("CMAES stop reason:", self.es.stop(),
                  "gen:", self.generation, flush=True)
        return s

    def best(self) -> tuple[list[float], float]:
        x = [float(v) for v in self.es.result.xbest]
        f = float(self.es.result.fbest)
        return x, f

    # --------------------------------------------------------- checkpoint

    def save_checkpoint(self, path: Path, config: dict) -> None:
        state = {
            "format": "us015-cmaes-checkpoint-1",
            "seed": self.seed,
            "generation": self.generation,
            "xmean": [float(v) for v in self.es.mean],
            "sigma": float(self.es.sigma),
            "C": np.array(self.es.C).flatten().tolist(),
            "pc": np.array(self.es.pc).flatten().tolist()
            if self.es.pc is not None else None,
            "config": config,
            "history": self.history,
        }
        tmp = Path(str(path) + ".tmp")
        tmp.write_text(json.dumps(state), encoding="utf-8")
        tmp.replace(path)

    @staticmethod
    def from_checkpoint(path: Path,
                        max_generations: int | None = None) -> "CMAESRunner":
        """Load checkpoint state; `max_generations` overrides the saved
        budget (used to resume with a REMAINING-generation budget so the
        job iteration limit is not reset by interruption)."""
        state = json.loads(Path(path).read_text(encoding="utf-8"))
        if state.get("format") != "us015-cmaes-checkpoint-1":
            raise ValueError(f"unknown checkpoint format in {path}")
        cfg = state["config"]
        runner = CMAESRunner(
            state["xmean"], state["sigma"],
            popsize=cfg["popsize"],
            max_generations=(max_generations
                             if max_generations is not None
                             else cfg["max_generations"]),
            seed=cfg["seed"],
            x_bounds_lo=cfg.get("x_bounds_lo", 0.0),
            x_bounds_hi=cfg.get("x_bounds_hi", 1.0),
            tolfun=cfg.get("tolfun", 0.0),
            max_stagnation=cfg.get("max_stagnation"),
        )
        # inject distribution state so the search continues exactly where
        # it stopped (mean + covariance + step-size + generation counter)
        runner.es.mean[:] = state["xmean"]
        runner.es.sigma = state["sigma"]
        runner.es.C[:] = np.array(state["C"]).reshape(
            runner.dims, runner.dims)
        if state.get("pc") is not None and runner.es.pc is not None:
            runner.es.pc[:] = np.array(state["pc"])
        runner.generation = state["generation"]
        runner.history = state.get("history", [])
        return runner