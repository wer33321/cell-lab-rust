# Bug Tracker

Format: each entry carries a status tag — `[OPEN]` (must fix), `[FIXED]`
(resolved, kept for the record), or `[INFO]` (observation, no action).

## Visual / UI audit (US-008, 2026-12-14)

All 13 automated UI captures (`CELL_LAB_UI_DUMP=ui_captures cargo run --
--ui-smoke-test`) were rendered and inspected for bounds clipping,
text-to-border collisions, contrast, and alpha-blending artifacts:

- `microscope`, `substrate`, `genome`, `genome-small` (960x640),
  `dense` (1200 cells), `illumination`, `guide`, `menu`, `controls`,
  `settings`, `genome-save`, `genome-load`, `advanced-plate`.

Findings:

- [FIXED] Physics-test PNG frames rendered as flat field color: the
  hand-rolled encoder sliced each scanline at byte offset `y*width`
  instead of `y*width*4`, shifting rows ~4x and pushing drawn cells out
  of frame. Fixed in `src/physics_test.rs::encode_png`; the frame-writer
  unit test now decodes stored-block PNG pixels and asserts >1000 visible
  cell-colored pixels (US-007, commit 8ab26a0).
- [FIXED] Flagellocyte upkeep was linear in the thrust gene param.
  Spec §14.1 defines a super-linear cost `fA*(0.008 + 0.0409756*fA)`;
  Rust now uses the exact spec coefficients (`src/sim/world.rs`).
- [FIXED] Stereocyte directional sensing lacked the spec §14.2 handedness
  mirror (`fSqrt *= cell.y ? -1 : 1`); Rust now negates the sensed signal
  for mirrored Stereocytes.
- [INFO] Genome tab at 960x640 clips the bottom slider rows; the panel is
  scrollable and egui lays out correctly at the default 1280x820. No fix
  needed.
- [INFO] Popups (Save/Load Genome, Settings, Advanced Plate) intentionally
  layer above the open Field Guide window; title bars, close buttons, and
  text stay inside window bounds in all captures.

- [FIXED] Cells escaped the dish rim (US-011 playtest, reported via
  v0.7.0): the linear post-integration velocity nudge (stiffness 500/260 per
  px, applied after position advance) was too weak — fast swimmers blew
  through the boundary (harness flagellocyte reached x=424 in a 260-radius
  dish) and crowded rims squeezed cells outward so they rendered outside the
  petri dish. Fix: quadratic rim spring force in the metabolic force pass
  (PHYSICS_SPEC §16) plus a hard post-integration clamp guaranteeing cell
  centers never pass the dish radius. Regression test
  `rim_never_lets_cells_escape_the_dish` fails on the old code (423 > 260)
  and passes with the fix; spec parity switched to bit-exact pre-rim plus
  containment contract post-rim (sub-pixel spring equilibrium is chaotic).

- [FIXED] Cells spun ultra fast and tore each other's adhesin connections
  apart (US-011 playtest, reported via v0.7.1): three fidelity gaps in the
  bond/spin system compounded. (1) The spin-damping accumulator fed raw
  angular velocity instead of the original self-decaying `-0.3*q` state
  with pairwise bond q-exchange. (2) Bond torque used `fy` in the r×F cross
  product (`(-fy)*dy + dx*fy`) instead of the original
  `rx*Fy - ry*Fx`, pumping rotational energy into bonded pairs every tick.
  (3) The stop caps d16..d19 were gated by fluid viscosity instead of
  env.m (dynamic friction), and bond anchors rode the center-line instead
  of the cell's heading with a break rule ~4x looser than the original
  (center distance ≈12 radii vs anchor separation > 2× max radius), so
  interpenetrated pairs pinned capped torques instead of snapping.
  Fix: faithful q state (`spin_acc`), corrected cross product, env.m gating
  (default dynamic friction 0.15), heading-attached anchors, the original
  2·dMax break law, and a unit-scale moment of inertia for the angular stop
  cap d19 (the port had left the radius in display pixels, making angular
  friction ~66000x too weak so residual spin never decayed — cells kept
  spinning even after the other fixes). Regression test
  `bonded_colony_spin_decays_and_stays_bounded` fails on the old code
  (peak 662 rad/s, residual drift 35 px/tick) and passes with the fix; the
  dense-colony probe now peaks below 0.8 rad/s (was 19.3 with the earlier
  partial fix, 662 on old code) and holds ≈600–900 stable bonds instead of
  churning 922 → 404. Live Flagello playtest: contained ecosystem, 296
  births, bounded spin, bonds stable.

## Open items

_None._