"""US-006: backend abstraction + registry (AC 3, 10).

A backend translates a neutral Experiment into its native execution calls
and normalizes results into a common structure. New backends register with
`register_backend` — no core (schema/executor) changes needed.

Normalized result structure (per repetition):
    {
      "backend": str, "repetition": int,
      "status": "ok" | "failed" | "incomplete",   # AC 7 explicit
      "error": str | None,
      "started_wall": float, "ended_wall": float, "duration_wall": float,
      "initial_conditions": {...},                # AC 5
      "samples": [ {...} , ... ],                 # AC 6 time series
      "final": { ... } | None,                    # AC 6 final state
      "readouts": [ {...} ],                      # per-cell final info
      "native": {...},                            # backend-specific extras
    }
"""
from __future__ import annotations

from schema import Experiment


class BackendError(RuntimeError):
    """A backend could not start or crashed mid-experiment."""


class Backend:
    """Base backend. Subclasses implement execute(); metadata is shared.

    `name` is a plain class attribute (not an instance field) so concrete
    backends declare it and instantiate with no arguments."""

    name: str = ""

    def execute(self, experiment: Experiment, repetition: int,
                out_dir) -> dict:
        raise NotImplementedError

    # ---------------------------------------------------------- helpers

    def _initial_conditions(self, experiment: Experiment) -> dict:
        """The exact initial state an experiment pins down (AC 5)."""
        return {
            "parameters": dict(experiment.parameters),
            "checkboxes": dict(experiment.checkboxes),
            "plate": dict(experiment.plate),
            "entities": [dict(e) for e in experiment.entities],
            "feed": experiment.feed,
            "duration_s": experiment.duration_s,
            "measure_every_s": experiment.measure_every_s,
        }

    def _meta(self, experiment: Experiment, repetition: int,
              start: float, end: float, status: str,
              error: str | None = None, samples=None, final=None,
              readouts=None, native=None) -> dict:
        return {
            "backend": self.name,
            "experiment_id": experiment.id,
            "definition_hash": experiment.definition_hash,
            "repetition": repetition,
            "status": status,
            "error": error,
            "started_wall": start,
            "ended_wall": end,
            "duration_wall": round(end - start, 3),
            "initial_conditions": self._initial_conditions(experiment),
            "samples": samples or [],
            "final": final,
            "readouts": readouts or [],
            "native": native or {},
        }


# ---------------------------------------------------------------- registry

_REGISTRY: dict[str, type[Backend]] = {}


def register_backend(cls: type[Backend]) -> type[Backend]:
    """Register a backend class by its `name` attribute (AC 10)."""
    _REGISTRY[cls.name] = cls
    return cls


def get_backend(name: str) -> Backend:
    if name not in _REGISTRY:
        raise BackendError(
            f"unknown backend {name!r} (registered: {sorted(_REGISTRY)})")
    return _REGISTRY[name]()


def available_backends() -> list[str]:
    return sorted(_REGISTRY)