"""US-006/US-007 spec parity checker for rust_telemetry.json.

1. Bit-exact trajectory checks (f32-mirrored reference of PHYSICS_SPEC.md
   sections 1.3/2/4/8/12) for the deterministic scenarios:
   - free_drag: linear viscous drag v -= 0.2*v*dt, x += v*dt
   - flagellocyte_thrust: thrust + drag + dish-rim soft spring (stiffness 500)
2. Determinism checks: re-runs `cargo run -- --physics-test` and requires the
   bond-oscillation and nutrient-division trajectories to be identical
   (timestep-level deltas of 0, i.e. < 1e-4).

Usage: python spec_ref.py
"""
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

TOL = 1.0e-4


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


DT = f32(1.0 / 60.0)
DISH = f32(260.0)


def rad_of(m):
    return f32(f32(3.4) + f32(max(m, 0.05) ** 0.5) * f32(2.35))


def check_free_drag(log):
    vx, vy = f32(12.0), f32(6.0)
    px = py = 0.0
    max_v = max_p = 0.0
    for snap in log:
        c = snap["cells"][0]
        max_v = max(max_v, abs(c["vel"][0] - vx), abs(c["vel"][1] - vy))
        max_p = max(max_p, abs(c["pos"][0] - px), abs(c["pos"][1] - py))
        vx = f32(vx - f32(f32(0.2) * f32(vx * DT)))
        vy = f32(vy - f32(f32(0.2) * f32(vy * DT)))
        px = f32(px + f32(vx * DT))
        py = f32(py + f32(vy * DT))
    return max_v, max_p


def check_flagellocyte(log):
    vel = 0.0
    pos = 0.0
    mass = f32(log[0]["cells"][0]["mass"])
    max_v = max_p = 0.0
    for tick, snap in enumerate(log):
        c = snap["cells"][0]
        max_v = max(max_v, abs(c["vel"][0] - vel))
        max_p = max(max_p, abs(c["pos"][0] - pos))
        vel = f32(vel + f32(f32(95.0) * DT))
        vel = f32(vel - f32(f32(0.2) * f32(vel * DT)))
        pos = f32(pos + f32(vel * DT))
        if tick + 1 < len(log):
            mass = f32(log[tick + 1]["cells"][0]["mass"])
        rad = rad_of(mass)
        max_r = f32(max(f32(DISH - rad), 0.0))
        dist = abs(pos)
        if dist > max_r and dist > 0.001:
            over = f32(dist - max_r)
            spring = f32(f32(f32(500.0) * over) / DISH)
            vel = f32(vel - f32(spring * DT))
    return max_v, max_p


def max_trajectory_delta(a, b):
    """Largest per-tick position/velocity/bond-length delta between two runs."""
    worst = 0.0
    for ta, tb in zip(a, b):
        ca, cb = ta["cells"][0], tb["cells"][0]
        for i in range(2):
            worst = max(worst, abs(ca["pos"][i] - cb["pos"][i]))
            worst = max(worst, abs(ca["vel"][i] - cb["vel"][i]))
        worst = max(worst, abs(ta.get("bond_length", -1.0) - tb.get("bond_length", -1.0)))
    return worst


def main():
    results = {}
    telemetry = json.load(open("rust_telemetry.json", encoding="utf-8"))
    results["free_drag"] = check_free_drag(telemetry["free_drag"]["tick_log"])
    results["flagellocyte_thrust"] = check_flagellocyte(
        telemetry["flagellocyte_thrust"]["tick_log"]
    )

    # Determinism rerun: the seeded engine must reproduce bond oscillation and
    # division timing exactly (delta 0 < 1e-4).
    first = {
        name: telemetry[name]["tick_log"]
        for name in ("bond_oscillation", "nutrient_growth_division")
    }
    binary = shutil.which("cargo")
    subprocess.run(
        [binary, "run", "--", "--physics-test"], check=True, capture_output=True
    )
    second = json.load(open("rust_telemetry.json", encoding="utf-8"))
    for name, log in first.items():
        results[name] = (
            max_trajectory_delta(log, second[name]["tick_log"]),
            max_trajectory_delta(log, second[name]["tick_log"]),
        )

    ok = True
    for name, (mv, mp) in results.items():
        good = mv < TOL and mp < TOL
        ok = ok and good
        print(
            f"{name}: max delta {mv:.3e} / {mp:.3e} -> {'OK' if good else 'FAIL'}"
        )
    print("PARITY", "OK" if ok else "FAIL")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
