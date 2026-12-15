"""US-006: unified experiment framework — neutral experiment schema (AC 1, 2, 9).

An experiment is described once, in canonical terms, and executed against any
registered backend (original game via us004-runner, Rust sim via --test-cli).

Canonical parameter/checkbox names follow the Rust field names (they map
1:1 to physical concepts); backend-specific vocabularies live in `naming.py`.

Experiment definitions are stored SEPARATELY from execution results (AC 9):
results reference the definition by id + sha256 hash; the definition itself
lives in an experiment JSON file.
"""
from __future__ import annotations

import hashlib
import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1

CANONICAL_SLIDERS = [
    "radiation", "viscosity", "dynamic_friction", "static_friction",
    "nutrient_rate", "nutrient_chunk_size", "nutrient_lumpiness",
    "nutrient_lump_size", "nutrient_coating", "salinity", "light_amount",
    "light_range", "light_rotation", "gravity", "density",
    "density_gradient",
]
CANONICAL_CHECKBOXES = [
    "contamination", "kill_at_edge", "point_mutations_only", "cell_aging",
    "mobile_food", "nitrates_enabled",
]
# Rust-only plate parameters (no original counterpart — documented).
CANONICAL_PLATE = ["max_age_hours", "dish_diameter", "cell_limit",
                   "food_limit", "initial_nitrates", "name"]

ALLOWED_KEYS = {
    "schema", "id", "name", "description", "backends", "repetitions",
    "duration_s", "measure_every_s", "speed", "parameters", "checkboxes",
    "entities", "feed", "plate", "measure_final",
    # optional scientific metadata (US-007 catalogue; omitted from to_dict
    # when empty so pre-US-007 definitions keep identical hashes)
    "objective", "manipulates", "measures", "category", "tags",
}


class ExperimentError(ValueError):
    """Raised when an experiment definition fails schema validation."""


@dataclass
class Experiment:
    id: str
    name: str = ""
    description: str = ""
    backends: list[str] = field(default_factory=lambda: ["rust"])
    repetitions: int = 1
    duration_s: float = 60.0
    measure_every_s: float = 3.0
    speed: str | None = None          # original backend: low/normal/high/slow
    parameters: dict[str, float] = field(default_factory=dict)
    checkboxes: dict[str, bool] = field(default_factory=dict)
    entities: list[dict[str, Any]] = field(default_factory=list)
    feed: int | None = None
    plate: dict[str, Any] = field(default_factory=dict)
    measure_final: bool = True
    # optional scientific metadata (US-007)
    objective: str = ""
    manipulates: list[str] = field(default_factory=list)
    measures: list[str] = field(default_factory=list)
    category: str = ""
    tags: list[str] = field(default_factory=list)
    source_path: str | None = None
    _hash: str = field(default="", repr=False)

    # ------------------------------------------------------------- parsing

    @staticmethod
    def from_file(path: str | Path) -> "Experiment":
        path = Path(path)
        # utf-8-sig tolerates a BOM (PowerShell Set-Content writes one)
        text = path.read_text(encoding="utf-8-sig")
        try:
            data = json.loads(text)
        except json.JSONDecodeError as exc:
            raise ExperimentError(f"{path.name}: invalid JSON: {exc}") from exc
        exp = Experiment.from_dict(data, source=str(path))
        exp.validate()
        return exp

    @staticmethod
    def from_dict(data: dict[str, Any], source: str | None = None) -> "Experiment":
        if not isinstance(data, dict):
            raise ExperimentError("experiment must be a JSON object")
        version = data.get("schema", SCHEMA_VERSION)
        if version != SCHEMA_VERSION:
            raise ExperimentError(f"unsupported schema version {version}")
        exp_id = data.get("id")
        if not exp_id or not re.fullmatch(r"[a-z0-9][a-z0-9\-]*", str(exp_id)):
            raise ExperimentError(
                "id is required (lowercase kebab-case, e.g. 'salinity-stress')"
            )
        unknown = set(data) - ALLOWED_KEYS
        if unknown:
            raise ExperimentError(f"unknown top-level keys: {sorted(unknown)}")
        return Experiment(
            id=str(exp_id),
            name=data.get("name", str(exp_id)),
            description=data.get("description", ""),
            backends=list(data.get("backends", ["rust"])),
            repetitions=int(data.get("repetitions", 1)),
            duration_s=float(data.get("duration_s", 60.0)),
            measure_every_s=float(data.get("measure_every_s", 3.0)),
            speed=data.get("speed"),
            parameters={str(k): float(v) for k, v in
                        (data.get("parameters") or {}).items()},
            checkboxes={str(k): bool(v) for k, v in
                        (data.get("checkboxes") or {}).items()},
            entities=list(data.get("entities") or []),
            feed=data.get("feed"),
            plate=dict(data.get("plate") or {}),
            measure_final=bool(data.get("measure_final", True)),
            objective=str(data.get("objective") or ""),
            manipulates=[str(v) for v in (data.get("manipulates") or [])],
            measures=[str(v) for v in (data.get("measures") or [])],
            category=str(data.get("category") or ""),
            tags=[str(v) for v in (data.get("tags") or [])],
            source_path=source,
        )

    # ---------------------------------------------------------- validation

    def validate(self) -> None:
        from naming import (CANONICAL_TO_ORIGINAL_CHECKBOX,
                            CANONICAL_TO_ORIGINAL_SLIDER)

        if self.repetitions < 1:
            raise ExperimentError("repetitions must be >= 1")
        if self.duration_s <= 0:
            raise ExperimentError("duration_s must be > 0")
        if self.measure_every_s <= 0:
            raise ExperimentError("measure_every_s must be > 0")
        if not self.backends:
            raise ExperimentError("backends must not be empty")
        for field_name in ("manipulates", "measures", "tags"):
            value = getattr(self, field_name)
            if not isinstance(value, list) or not all(
                    isinstance(v, str) for v in value):
                raise ExperimentError(f"{field_name} must be a list of strings")
        if self.speed is not None and self.speed not in (
                "low", "normal", "high", "slow"):
            raise ExperimentError(f"speed {self.speed!r} invalid")
        for key in self.parameters:
            if key not in CANONICAL_SLIDERS:
                raise ExperimentError(f"unknown parameter {key!r}")
            if key not in CANONICAL_TO_ORIGINAL_SLIDER:
                raise ExperimentError(f"no original mapping for {key!r}")
        for key, value in self.checkboxes.items():
            if key not in CANONICAL_CHECKBOXES:
                raise ExperimentError(f"unknown checkbox {key!r}")
            if not isinstance(value, bool):
                raise ExperimentError(f"checkbox {key!r} must be boolean")
            if key != "nitrates_enabled" and \
                    key not in CANONICAL_TO_ORIGINAL_CHECKBOX:
                raise ExperimentError(f"no original mapping for {key!r}")
        for key in self.plate:
            if key not in CANONICAL_PLATE:
                raise ExperimentError(f"unknown plate parameter {key!r}")
        for i, entity in enumerate(self.entities):
            if not isinstance(entity, dict) or "kind" not in entity:
                raise ExperimentError(f"entities[{i}] requires 'kind'")
            pos = entity.get("position", [0.0, 0.0])
            if (not isinstance(pos, (list, tuple)) or len(pos) != 2
                    or not all(isinstance(v, (int, float)) for v in pos)):
                raise ExperimentError(
                    f"entities[{i}].position must be [x, y] numbers")
            if any(abs(float(v)) > 1.0 for v in pos):
                raise ExperimentError(
                    f"entities[{i}].position must be dish-normalized "
                    "(-1..1); screen/world units are backend-converted")
            if int(entity.get("count", 1)) < 1:
                raise ExperimentError(f"entities[{i}].count must be >= 1")

    # ------------------------------------------------------------ hashing

    @property
    def definition_hash(self) -> str:
        """sha256 over the canonical definition (results reference this)."""
        if not self._hash:
            payload = json.dumps(self.to_dict(), sort_keys=True,
                                 separators=(",", ":"))
            self._hash = hashlib.sha256(payload.encode()).hexdigest()
        return self._hash

    def to_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {
            "schema": SCHEMA_VERSION,
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "backends": self.backends,
            "repetitions": self.repetitions,
            "duration_s": self.duration_s,
            "measure_every_s": self.measure_every_s,
            "parameters": self.parameters,
            "checkboxes": self.checkboxes,
            "entities": self.entities,
            "plate": self.plate,
            "measure_final": self.measure_final,
        }
        if self.speed is not None:
            out["speed"] = self.speed
        if self.feed is not None:
            out["feed"] = self.feed
        # scientific metadata is part of the definition identity when present
        if self.objective:
            out["objective"] = self.objective
        if self.manipulates:
            out["manipulates"] = self.manipulates
        if self.measures:
            out["measures"] = self.measures
        if self.category:
            out["category"] = self.category
        if self.tags:
            out["tags"] = self.tags
        return out

    def save(self, path: str | Path) -> None:
        Path(path).write_text(json.dumps(self.to_dict(), indent=2),
                              encoding="utf-8")


def discover(roots: list[str | Path]) -> dict[str, Experiment]:
    """Find experiment definitions in directories (AC 10: drop a JSON file
    in an experiments dir and it is available without code changes)."""
    found: dict[str, Experiment] = {}
    for root in roots:
        root = Path(root)
        if not root.is_dir():
            continue
        for path in sorted(root.glob("*.json")):
            try:
                exp = Experiment.from_file(path)
            except (ExperimentError, OSError) as exc:
                print(f"[discover] skipping {path.name}: {exc}")
                continue
            if exp.id in found:
                print(f"[discover] duplicate id {exp.id}: {path.name} ignored "
                      f"(first seen: {found[exp.id].source_path})")
                continue
            found[exp.id] = exp
    return found