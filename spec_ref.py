"""US-006 spec parity checker: compares rust_telemetry.json trajectories from
`cargo run -- --physics-test` against a Python reference implementation of
PHYSICS_SPEC.md (sections 1.3 integration order, 2 position advance, 4 linear
viscous drag, dish-rim soft spring).

The Rust simulation runs in f32, so the reference mirrors its exact operation
order in single precision (struct pack/unpack) to reach bit-exact parity.

Usage: python spec_ref.py   (after running cargo run -- --physics-test)
"""
import json
import struct
import sys

TOL = 1.0e-4


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


DT = f32(1.0 / 60.0)
DISH = f32(260.0)


def rad_of(m):
    return f32(f32(3.4) + f32(max(m, 0.05) ** 0.5) * f32(2.35))


def check_free_drag(log):
    """Lone coasting cell: spec section 4 drag v -= 0.2*v*dt, section 2 x += v*dt."""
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
    """Swimming cell: thrust a=95*swim_force, drag, integration, rim soft spring
    (stiffness 500 in unit scale), metabolism mass drain from telemetry."""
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


def main():
    telemetry = json.load(open("rust_telemetry.json", encoding="utf-8"))
    results = {
        "free_drag": check_free_drag(telemetry["free_drag"]["tick_log"]),
        "flagellocyte_thrust": check_flagellocyte(
            telemetry["flagellocyte_thrust"]["tick_log"]
        ),
    }
    ok = True
    for name, (mv, mp) in results.items():
        good = mv < TOL and mp < TOL
        ok = ok and good
        print(f"{name}: max velocity delta {mv:.3e}, max position delta {mp:.3e} -> {'OK' if good else 'FAIL'}")
    print("PARITY", "OK" if ok else "FAIL")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
