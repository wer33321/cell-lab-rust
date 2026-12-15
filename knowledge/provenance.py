"""US-011: provenance capture for experiment runs (AC 6).

Collects software versions, build hashes, and environment metadata so
every recorded result can be traced to the exact code it was produced
with. Degrades gracefully — a missing tool never fails a run; the field
is recorded as "unknown" instead.
"""
from __future__ import annotations

import hashlib
import subprocess
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parent.parent
RUST_BINARY = WORKSPACE / "target" / "debug" / "cell-lab-rust.exe"
APK_PACKAGE = "com.saterskog.cell_lab"


def _run(cmd: list[str], timeout: float = 4.0) -> str | None:
    try:
        out = subprocess.run(cmd, capture_output=True, text=True,
                            timeout=timeout, cwd=str(WORKSPACE))
        if out.returncode == 0:
            return out.stdout.strip()
    except Exception:
        pass
    return None


def git_provenance() -> dict:
    """Current git commit + dirty state (AC 6: versions)."""
    head = _run(["git", "rev-parse", "HEAD"])
    dirty = _run(["git", "status", "--porcelain"])
    return {
        "commit": head or "unknown",
        "dirty": bool(dirty) if dirty is not None else "unknown",
    }


def rust_binary_hash() -> dict:
    """sha256 of the debug binary that produced rust results."""
    if not RUST_BINARY.is_file():
        return {"path": str(RUST_BINARY), "sha256": "unknown"}
    h = hashlib.sha256()
    with open(RUST_BINARY, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return {"path": str(RUST_BINARY), "sha256": h.hexdigest()}


def apk_provenance() -> dict:
    """Original-game APK version via adb (best effort; WSA may be off)."""
    adb = Path.home() / ".rea-tools" / "platform-tools" / "adb.exe"
    if not adb.is_file():
        return {"version_name": "unknown", "note": "adb not found"}
    try:
        out = subprocess.run(
            [str(adb), "shell", "dumpsys", "package", APK_PACKAGE],
            capture_output=True, text=True, timeout=6.0)
        for line in out.stdout.splitlines():
            s = line.strip()
            if s.startswith("versionName="):
                return {"version_name": s.split("=", 1)[1]}
        return {"version_name": "unknown"}
    except Exception:
        return {"version_name": "unknown"}


def collect_provenance(include_apk: bool = False) -> dict:
    """Provenance block stored inside every run meta.json."""
    prov = {
        "git": git_provenance(),
        "rust_binary": rust_binary_hash(),
        "python": __import__("sys").version.split()[0],
    }
    if include_apk:
        prov["apk"] = apk_provenance()
    return prov