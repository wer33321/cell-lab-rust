# Cell Lab — Original Physics Specification (US-002)

Reverse-engineered from `com.saterskog.cell_lab` v103 (APK SHA256
`b9ce93560704b0153d06637d5d2cb90dfbde3297652a1999798861cdd6db9853`).

All formulas below are transcribed **directly from the decompiled Java** in
`C:\Users\lenny\.rea-tools\cell-lab\decompiled\jadx-source\java\` (US-001 output).
Obfuscated member names are mapped in the field legend at the end. `d` in these
formulas is the sub-step delta-time passed into each private method.

> Source-of-truth methods: `CellWorld.a/b` (tick), `CellWorld.f/e/g/d/c/i/h/k`
> (sub-steps), renderer driver `q`, geometry `h` enum, state `Cell`, `Gene`,
> `Environment`, `Food`, `Link`.

---

## 1. Tick timestep and driver

### 1.1 World time base
`CellWorld` integrates in fixed sub-steps of **`dt0 = 0.02 s`** scaled by a
speed factor `s`:

```
d2 := 0.02 * s          // the "d" threaded through every sub-step
M  += d2                // world clock (seconds) accumulates d2 each tick
O  += env.e * d2        // O = light-rotation angle (radians)
P  =  cos(O)            // direction cosines of the illumination vector
Q  =  sin(O)
X             // re-entrancy guard: 0 = idle, 1 = after update1, 2 = after update2
```

`a(boolean pause, double s)` == `b(pause, s)` then `a(s)`.

- `b(pause, s)` performs **update1** (`X: 0 -> 1`): all interaction/physics sub-steps.
- `a(s)` performs **update2** (`X: 1 -> ... -> 0`): `g(d2)` gene/energy pass and
  `b(d2)` division pass; `X` returns to 0.

Guard invariant: calling `b` while `X != 0` throws
`"Tried to run update1 too early"`; calling `a` while `X != 2` throws
`"Tried to run update2 too early"`.

### 1.2 Live frame driver (renderer `q`)
The live view paces itself to **~60 FPS**: it sleeps so each frame spans at least
`16666666 ns` (16.67 ms) using `System.nanoTime()` deltas, then records
`ar = System.nanoTime()`.

The speed dial `z` (0..3) selects the integration mode:

| `z` | mode    | sub-step `d7` / tick call | thread pool |
|-----|---------|---------------------------|-------------|
| 0   | Freeze  | none (no tick)            | — (single-step on demand) |
| 1   | Run     | `d7 = 1.0` → `b(true,1.0)` + `a(1.0)` | background executor `an` |
| 2   | Max/superspeed | inner loop: repeats `q.a(...,false)` 15×/pass until a 50 ms budget elapses, then `q.a(...,true)` | inline, wall-clock capped |
| 3   | Custom  | `d7 = 0.02 * C` (C = custom multi-step count) | background executor `an` |

At `z==1 || z==3` two futures run concurrently on `an`: `r.b(true, d7)`
(update1) and `r.a(d7)` (update2), joined before the frame completes.

**Speed presets map to `z`:** observe≈`z1` (`d7=1.0`), superspeed≈`z2`
(50 ms budget loop), custom≈`z3` (`0.02*C`). The Rust build's `DT = 1/60 ≈
0.01667` corresponds to the Rust-side fixed step chosen for parity with a 60 FPS
display; the original's canonical sub-step is `0.02 s`.

### 1.3 Integration order — **semi-implicit (symplectic) Euler**
Within **update1** (`b(pause, s)`), the sub-steps run in exactly this order
(`d = d2 = 0.02*s`); each is bracketed by profiler ticks `com.saterskog.b.a.b()`:

```
1. i(d)      spawn nutrient food (rate env.a, gaussian spread env.q)   [skip if bg]
2. k()       random contamination cell spawn                            [skip if bg]
3. f(d)      integrate position/velocity/angle + radius growth
4. e(d)      division / mitosis (push daughters apart with force)
5. g()       per-cell energy bookkeeping reset (Q=w etc.)  (no dt)
6. d(d)      food motion, drag, boundary reflection, ciliocyte sweep,   [skip if bg]
             phagocyte eating
7. h(d)      signal-puff aging / removal
8. g()       second energy pass
9. j()       cull out-of-bounds / flagged cells
10. h(d)     (signal diffusion bookkeeping)
11. i()      gamete fusion (merge overlapping gametes)
12. c(z,d)   accumulate bond forces into cell acceleration accumulators
13. c(d)     clamp speed/ang-speed to gene maxima, integrate cell.q
14. h()      final signal bookkeeping
```

The velocity/position update happens in step 3 (`f`) using the **previous**
accelerations, then accelerations are re-clamped in step 13 (`c`). This is
**explicit Euler with per-step velocity clamping**, *not* Verlet — there is no
`x(t-dt)` history term anywhere in the integrator. (Position is advanced as
`x += v*dt`; velocity as `v += a*dt` via the accumulator fields `g/h/j`.).

The `bg` flag ("preview/background world") skips the food-spawn, food-motion and
contamination sub-steps (1, 2, 6) — the genome-preview world only runs cell
physics.

---

## 2. Cell state integration (`f(d)`) — semi-implicit position/angle step

Per cell (`this.z` cells), `d` = sub-step:

```
// radius grows toward sqrt(mass/400) once mature (age o > 5*dt)
if (o > 5*d):
    d += ((w/400)/d - d) * 0.5 * 10 * d          // relax radius toward target
    d = min(d, 0.03)                              // max radius cap

// viability kill
if (d > 0.03 || d < Cell.a || w < 0.072 || Y > 1.0):
    x = true                                       // flag for removal

// integrate translation & rotation ONLY while F < 100 (bond-hold counter)
if (F < 100):
    b += e * d                                     // x += vx*dt
    c += f * d                                     // y += vy*dt
    k += l * d                                     // angle += angvel*dt

m += n * d                                         // m accumulates spin phase

// wrap angle k into (-pi, pi]; wrap m into (-2pi, 2pi]
if k >  π:  k -= 2π        if k < -π: k += 2π
if m > 2π: m -= 4π        if m < -2π: m += 4π

B = 0            // reset contact-neighbor counter for this frame
P = C            // P remembers previous bond count
```

Where `b,c` = position; `e,f` = linear velocity; `k` = heading angle; `l` =
angular velocity; `m,n` = accumulated spin/phase and its rate; `w` = mass;
`d` = radius; `Y` = normalized energy reserve; `X` = split progress; `o` = age.

`Cell.a = Math.sqrt(1.8e-4) ≈ 0.0134164` — the **minimum viable radius**; below
it a cell is flagged dead. Initial radius law (renderer/`q`): `d = min(sqrt(w/400), 0.0297)`.

---

## 3. Per-cell energy & upkeep (`g()`, second energy pass)

```
Q = w                      // energy Q tracks mass baseline
Z = X - (0.05*X)*t         // split meter damped 5%/tick
Y += (min(X,10) - Y) * 0.05 * t     // reserve relaxation toward min(X,10)
R = p                      // nutrient charge (p) baseline
if (p < env.z):            // nitrate top-up floor: env.z = nitrate cycle value
    R += 1.2 * (env.z - p) * t
if (bg && geneType.s):     // preview-only chemosynthesis (Phagocyte etc.)
    Q += 280 * d*d * t

o += t                     // age
// ... per-type switch (see below) ...

// universal upkeep (all types), applied AFTER the per-type switch:
Q -= (u * (1.38571428571 - 1.28571428571*env.n)) * 400 * (d + 0.0075) * d * t
```

Where `u` = the gene type's upkeep coefficient (`gene.s.u`), `env.n` =
salinity (0..1), `d` = radius. `1.385714… = 29/21`, `1.285714… = 27/21`; salinity
`env.n=0.5` (default) gives the factor `1.385714 - 0.642857 = 0.742857`.

Per-type special terms inside the switch:
- **FLAGELLOCYTE**: `Q -= (a0 * (0.008 + a0*0.0409756)) * t` where `a0 = cell.a(0,0)`
  is the flagellum thrust parameter (`u[0]`). Swimming energy scales super-linearly.
- **MYOCYTE**: `Q -= (7.9999998e-5 / t) * ((fA2-aa)^2 + (fA3-ab)^2 + (fA4-ac)^2)`,
  where `fA2..4 = a(3,0), ±a(2,0), a(4,0)` are the muscle contraction targets and
  `aa/ab/ac` the previous targets. Muscle work is proportional to squared error.
- **NITROCYTE**: `R = 1.0` — the nitrocyte only pins its nutrient charge `R` to
  1.0 (a nutrient field top-up). **It gains no energy `Q`.** (Confirms the v0.6.2
  fix; original never adds mass here — only Photocyte/preview chemosynthesis do.)
- **PHOTOCYTE**: `Q += 400 * c(b,c) * d*d * t` where `c(b,c)` is the local light
  field (see §6). Photocytes are the only type with a light-energy gain term.
- **BUOYOCYTE / GAMETE**: `n += (l - n)*|l - n| * 1.0 * t` — quadratic
  self-propulsion (buoyancy) response.
- **GLUEOCYTE**: damps a glue oscillator `t` and a 2-D force `(u,v)`:
  `t += ((-l*d) - (t*100*|t|))*t`; `u += ((-e) - (u*100*|uv|))*t`; etc.
- **CILIOCYTE**: integrates two rim-sweep rates `r,s` from `a(2,0),a(4,0)` with
  `Q -= (|a2|+|a4|)*0.001*t`, wrapping into `(-π,π]` in steps of `π/4`
  (`0.55850536 = π/5.625`).
- **SECROCYTE**: consumes `R` (secretion charge) at `0.45*t` down to 0.25; while
  `R ≥ 0.2` it accumulates a secretion timer `r += t`.

### 3.1 Aging & mutation (in the second `g()` pass)
```
if (env.v && o > 240): x = true            // cell aging kill at age 240
if (b!=b || c!=c || w!=w): x = true        // NaN guard kill
O++                                        // per-cell mutation phase counter (0..14)
if (O == 15):
    O = 0
    if (random.nextDouble() < (env.c * t * 40 * 15) / 3):   // env.c = mutation rate
        mutate 3 random genes (see Gene mutation table §7)
```

---

## 4. Fluid drag, food motion & boundary collisions (`d(d)`)

Food particles are integrated **semi-implicitly** with linear drag; the dish rim
is a **reflective (elastic) or annihilating** boundary.

```
// per-food decay & grid binning (smell grid) ...
food.c -= 0.006 * d                 // food.c = nutrient mass decays slowly

// --- ciliocyte tangential sweep (env.y = "mobile food" ON) ---
if (dist^2 < (cell.d + 0.007)^2 and type == CILIOCYTE):
    nx = (food.a - cell.b)/dist;  ny = (food.b - cell.c)/dist   // outward normal
    dCos = cos(cell.k)*ny - sin(cell.k)*nx                      // tangential projection
    if ((dCos > 0) != cell.y): dA = dCos * 0.075 * a(2,0)       // sweep one side
    else:                      dA = dCos * 0.075 * a(4,0)       // sweep other side
    d5 = ((dA - (food.d - cell.e)*ny) + (food.e - cell.f)*nx - cell.l*cell.d) * 40
    food.d += ((-0.12*nx) + ny*d5) * d                          // tangential kick
    food.e += ((ny*(-0.12) - d5*nx) * d) + food.e

// --- radial repulsion inside cell radius ---
if (dist^2 < cell.d^2):
    d6 = (500 * (cell.d - dist)) * 3 / dist                     // stiff push
    food.a += (food.a - cell.b) * d6 * d
    food.b += d6 * (food.b - cell.c) * d

// --- phagocyte eating (uncoated food only) ---
if (food.f <= 0 and type == PHAGOCYTE):
    dMin = min(food.c, 0.36 - cell.w)         // cap mass gain at 0.36 total
    d7   = min(1.0 * d, dMin)                 // transfer rate limited by dt
    // conserve momentum: rescale velocity by old/new mass
    cell.e *= cell.w; cell.e /= (cell.w + d7); cell.w += d7
    cell.f *= cell.w; cell.f /= (cell.w + d7)
    food.c -= d7;  if (food.c <= 0) remove food

// --- linear drag + integrate food position ---
if (env.y):  // mobile food
    f5 = food.d - (0.2 * food.d * env.g) * d      // viscous drag, env.g = drag coeff
    f6 = food.e - (0.2 * food.e * env.g) * d
    food.a += f5 * d
    food.b += f6 * d

    // boundary: reflective vs annihilating rim
    if (food.a^2 + food.b^2 >= env.k^2):          // env.k = dish radius
        if (env.x):                               // kill-at-edge ON: remove particle
            remove food
        else:                                     // elastic reflection off circular rim
            s = sqrt(food.a^2 + food.b^2)
            food.a = env.k*food.a/s;  food.b = env.k*food.b/s        // project to rim
            f7 = 2*(food.a*f5 + food.b*f6) / (s^2)                   // reflect velocity
            f5 -= food.a*f7;  f6 -= f7*food.b                         //  v -= 2(v·n)n
            food.d = f5;  food.e = f6
    else:
        food.d = f5;  food.e = f6
```

**Boundary rule (food):** circular rim radius `env.k`. Kill-at-edge (`env.x`)
annihilates; otherwise a **specular elastic reflection** `v ← v − 2(v·n̂)n̂` with
position projected back onto the rim. No friction/tangential loss on the rim.

**Food drag:** linear viscous term `−0.2 · v · env.g` per unit time applied to
each velocity component before integration (`food.d/e` are food velocity).

---

## 5. Cell-to-cell contact — soft elastic repulsion (`d(int)` neighbor pass)

For every ordered neighbor pair `i < i2` within `d < (ri+rj)^2`, the game applies
a **penalty-based soft repulsion** (not a hard impulse); the accumulated force is
later clamped in §2/§13. Key math (dist = `dSqrt5`, masses `w1,w2`, radii `r1,r2`):

```
// geometry: separation distance and unit normal
d50 = ((((-dist + r1) - r2) * ((-dist - r1) + r2) * ((-dist + r1) + r2)) *
       ((dist + r1) + r2)) / d2dist                         // overlap factor
d51 = (dist^2 - r2^2 + r1^2) / (2*dist)                     // circle-intersection offset
nx  = (c2.b - c1.b)/dist;  ny = (c2.c - c1.c)/dist          // unit normal i→j

// --- ciliocyte extra tangential sweep (relative velocity damped 0.02) ---
if (type_i or type_j == CILIOCYTE):
    d58 = (w1*w2)/(w1+w2)                                    // reduced mass
    d59 = ((d58*(v_jf - v1f))/0.02)*0.2*ny + (((v_je - v1e)*d58)/0.02)*0.2*nx
    force += (d52*ny-component) reflected tangentially

// --- primary radial repulsion impulse ---
dA = (d50 * 500) / ( 0.5/a(6) + 0.5/a(6)_j ) / dist         // stiffness / compliance
   // a(6) = per-gene buoyancy/softness parameter (u[6]); harmonic compliance mean
F = ((c1.b - c2.b) * dA,  (c1.c - c2.c) * dA)               // push apart along normal
cell.g += F;  cell.h += Fy                                  // accumulate on i
cell_i2.g -= F; cell_i2.h -= -F                             // equal & opposite on j
```

- **Stiffness = 500**, scaled by harmonic mean of the two cells' compliance
  `0.5/a(6)` (gene `u[6]`), and divided by distance → an inverse-distance soft
  spring.
- **Gamete interaction** flips the sign (`* -0.6` for compatible, `* 0.0` for an
  incompatible pair) — fusion chemistry, applied after the base impulse.
- **Virocyte** contact propagates genome `I` into the touched cell (infection).

### 5.1 Bond (adhesin) spring forces (`Link`)
Self-anchored bond (`link.a == -1`) and cell-to-cell bond both contribute. For a
cell-to-cell bond (`Link g/h/i/j` are anchor offsets):

```
d31 = (25 * w1 * w2) / (w1 + w2)                            // reduced "mass"
d32 = d31 / max(C_i, C_j)                                   // split by bond count
d35 = 1 + (2 * ((dx^2 + dy^2)) ) / 0.0036                   // stretch stiffener
d36 = (30 * Cell.a) / (Cell.a + link.l*2)                   // adhesin-length factor
d37 = (v_rel_x)*d32 + dx*d35*d36                            // spring + damping along x
F = (d37, d38);  cell.g += F;  cell_j.g -= F
// torque about each center via cross product with anchor offset:
cell.j += (-F_y)*(my - cell.c) + (mx - cell.b)*F_x
cell_j.j -= (F_x*(my-cell_j.c)) + (-F_y)*(mx-cell_j.b)
// optional angular spring: signum-preserving twist term dSqrt4
```

Bond break test: if anchor separation `^2 > (2*r)^2*4` the link is removed.
Myocyte bonds add a contractile target term (`aa/ab/ac`) to the rest length `d16`.

---

## 6. Light field & illumination sampling

`c(x,y)` and `d/e(x,y)` (used by Stereocyte/Senseocyte and Photocytes) sample the
rotating directional light:

```
// global light response function used by food field & senses
private double c(double x, double y):            // scalar light magnitude
    d3 = (P*x + Q*y) / env.k                     // projection on rotating light axis
    dSqrt^2 = ((1-env.f)*(1 - sqrt(x^2+y^2)/env.k)/env.f) + 1
    return max( ((d3*(1-env.f) + env.f) * env.d) / (dSqrt^2), 0 )
```

`env.f` = light range (0..1), `env.d` = light amount, `env.k` = dish radius.
Photocyte energy gain uses this: `Q += 400 * c(b,c) * d*d * t`
(confirms README's "Photocytes only" claim). Stereocyte/Senseocyte read signed
light gradients via `d(b,c)`/`e(b,c)` directional derivatives.

---

## 7. Gene mutation table (`g()` second pass)

Mutation probability per mature cell every 15 ticks (see §3.1). When it fires,
**3** random genes mutate; each gene mutates by one of 8+ weighted operations:

| case | field | mutation | clamps |
|------|-------|----------|--------|
| 0 | `gene.a[0..2]` (RGB) | `+= gauss*0.15` | `[0,1]` each |
| 1 | `gene.d` (child1 angle) | `+= gauss`, wrap `[0,2π)` | modular |
| 2 | `gene.e` (child2 angle) | `+= gauss`, wrap | modular |
| 3 | `gene.f` (extra angle) | `+= gauss`, wrap | modular |
| 4 | `gene.g` (adhesin length) | `*= exp(gauss/2)` | `[0.1,10]` |
| 5 | `gene.b` (split mass) | `*= exp(gauss/2)` | `[0.0648,0.3672]` |
| 6 | `gene.c` (split ratio) | `+= gauss*0.2` | `[0.1,0.9]` |
| 7+ | `gene.i/j` (mode/gene index) | re-index (unless protected) | `[0,40)` |

Angle mutations wrap into `[0, 2π)`; length/mass use log-normal `exp(N(0,σ/2))`.

---

## 8. Division / mitosis impulse (`e(d)`)

Trigger (`d5 = w`, or Lipocyte `0.072 + ((w+S-0.072)/2.088)*0.288`):
```
if (d5 > gene.b                       // mass > split_mass
    && o > 0.5                         // mature
    && P <= gene.u[9]                  // bond-count gate
    && p > 0.2                         // nutrient charge present
    && !x                              // not flagged
    && type != GAMETE):
    // spawn daughter cell2 = copy of cell, mass split by gene.c (split ratio):
    d8 = cell.d * 0.05 * 2.0           // separation force = radius*0.1 along axis
    axis = cell.k (+/- cell.y mirror) + gene.d (child1 angle)
    cell.b -= cos(axis)*d8 + tiny_jitter;   cell2.b += cos(axis)*d8 + jitter
    cell.c -= sin(axis)*d8;              cell2.c += sin(axis)*d8
    // mass & energy split conservatively, momentum preserved by rescale:
    cell2.w = gene.c*(d5) - child2.cost
    cell.w  = (1-gene.c)*(d5) - child1.cost
    each U[i] (signal charges) split; energy reserve split; nutrient p halved
    // daughter angles get gene.e/gene.f offsets with mirror flags gene.q/r
```

The `tiny_jitter` (`sin(z*10.34+43)*1e-7` etc.) is a deterministic per-index
dither to avoid perfectly-coincident daughter spawns. The **division force is
`d8 = radius * 0.1`** applied along the split axis (matches the Rust build's
`division_force` knob; original default multiplier 1.0 → `radius*0.1`).

---

## 9. World constants & environment defaults

| symbol | field | default | meaning |
|--------|-------|---------|---------|
| `dt0`            | — | `0.02` | base sub-step (s) |
| `Cell.a`         | static | `sqrt(1.8e-4)≈0.0134164` | min viable radius |
| initial radius   | `q` | `min(sqrt(w/400), 0.0297)` | spawn radius law |
| `env.k`          | dish radius | `1.0` | normalized dish radius |
| `env.n`          | salinity | `0.3` (slider; upkeep uses this) | upkeep salinity term |
| `env.d`          | light amount | `0.0`–`1.0` | illumination |
| `env.f`          | light range | `0.0`–`1.0` | light cone |
| `env.g`          | food drag coeff | slider | `0.2*env.g` velocity drag |
| `env.x`          | kill at edge | bool | rim annihilates food/cells |
| `env.y`          | mobile food | bool | enables food drag+sweep |
| `env.z`          | nitrate cycle | slider | nutrient top-up floor (Nitrocyte) |
| `env.v`          | cell aging | bool | aging kill at `o>240` |
| `env.c`          | mutation rate | slider | scales mutation probability |
| `env.e`          | light rotation speed | — | `O += env.e*dt` |
| `env.b`          | food chunk mass | `0.15` | nutrient particle mass |
| `env.q`          | spawn spread | `0.01` | gaussian nutrient spread |
| `env.m`          | max-speed cap | slider | speed clamp in `c(d)` |
| `env.l`          | ang-speed cap | slider | angular speed clamp |
| max radius       | — | `0.03` | `d` hard cap |
| min mass         | — | `0.072` | viability floor |
| food decay       | — | `0.006*dt` | `food.c` per sub-step |
| eating cap       | — | `0.36` | max cell mass from one food |
| flagellum base   | — | `0.008`, slope `0.0409756` | swim energy `(a0*(0.008+a0*0.0409756))*dt` |
| upkeep const     | — | `1.38571428571`, `1.28571428571` | `29/21`, `27/21` |
| upkeep radius term | — | `(d+0.0075)*d` | surface-vs-volume upkeep |
| photocyte gain   | — | `400*d*d` | light energy |
| repulsion stiff. | — | `500` | cell-cell soft spring |
| bond stiffener   | — | `0.0036` divisor | bond stretch |
| bond reduced mass| — | `25*w1*w2/(w1+w2)` | bond coupling |
| max neighbors    | — | `20` | `cell.B`/`u` array cap |
| cell cap (preview) | — | `64` | `q` preview seed cap |
| preview seed     | — | `1337` | `CellWorld.Y.setSeed(1337)` |

---

## 10. Field legend (obfuscated → semantic)

`Cell`: `b,c`=pos · `e,f`=vel · `d`=radius · `k`=angle · `l`=ang-vel · `w`=mass ·
`p`=nutrient charge · `Q`=energy · `Y`=reserve · `X`=split progress · `o`=age ·
`g,h,i`=accel(x,y,torque) accumulators · `j`=angular-accel accum · `F`=bond-hold
counter · `H/C`=bonds & count · `I/i,D`=genome array & current mode · `J[4]`,
`U[8]`, `V[4]`, `W[4]`=signal/sensor buffers · `S`=lipase store · `m,n`=spin
phase/rate · `q`=angular damping · `T`=timer · `x`=kill flag · `y`=mirror ·
`z`=speed-clamp latch · `aa/ab/ac`=myocyte targets · `K/L/M/N`=neighbor slot idx.

`Environment`: `k`=dish radius · `b`=chunk mass · `d`=light amount · `e`=light
rot speed · `f`=light range · `g`=food drag · `l`=ang cap · `m`=speed cap ·
`n`=salinity · `o`=chunk energy · `p`=clump count · `q`=spread · `u`=protect ·
`v`=aging · `w`=contamination flag · `x`=kill-edge · `y`=mobile food ·
`z`=nitrate · `t[]`=contamination species flags · `c`=mutation rate.

`Food`: `a,b`=pos · `d,e`=vel · `c`=mass · `f`=coating.

`Gene`: `a[3]`=RGB · `s`=cell type (`h` enum) · `b`=split mass · `c`=split ratio ·
`d`=child1 angle · `e`=child2 angle · `f`/`g`=adhesin length · `i/j`=gene idx ·
`m/n`=flags · `p/r/q`=flags · `t[11]`=param objects · `u[11]`=int params ·
`v[7]`=float params.  `h` enum constants a..r = the 18 cell types (US-001).

---

## 11. Adhesion bond constraints (US-003)

A bond is a `Link`: `a` = partner cell index (`-1` = free/self anchor), `b` =
active flag, `c`/`d` = **angular rest offsets** (bond angle in each cell's local
frame), `e`/`f` = free-anchor point, `g`/`h` & `i`/`j` = membrane anchor offsets,
`k` = angular coupling coefficient, `l` = adhesion length (rest extension).

### 11.1 Bond creation (division, `e(d)`)
After mitosis the daughters inherit membrane bonds. Which links survive is
governed by the **adhesin dot-product gate** between the parent bond direction
and the new split axis (`dCos3`):

```
gate = cos(localBondAngle + parentAngle) * cos(splitCos)
     + sin(localBondAngle + parentAngle) * sin(splitSin)
     - 2*(0.5 - gene.c)          // gene.c = split ratio slider shifts the gate
keep if (gate > 0.2) or (|gate| <= 0.2 and this bond is the chosen child side)
```

- Child 1 keeps bonds when the parent mode flags `n` are set (see §11.3);
  child 2 when `m` are set. Cap: **20 links per cell** (`cell.C < 20` on both).
- Fresh division bond (`gene.l` flag): `link.l = cell.a(5)` (adhesion length =
  float gene param `v[5]`), angular coupling `link.k = gene.h` — the **torsional
  spring constant** (initialized to `U(0,1) * 35` per random gene).
- Self-anchor rest offsets: `link.g = (r - Cell.a)*cos(θ)*0.8`,
  `link.h = (r - Cell.a)*sin(θ)*0.8` (θ = bond local angle + cell heading);
  for a partner bond likewise on both cells (`i`,`j` from partner radius).

### 11.2 Bond force laws (`d(int)`)
Damping uses the **velocity at the bond anchor point** (angular velocity enters
as a cross-product offset):

```
anchorVel_i = (vx + ω*(-ay),  vy + ω*(ax))      // ax,ay = anchor offsets g,h
anchorVel_j = (vx_j + ω_j*(-by), vy_j + ω_j*(bx))
```

Self-anchor bond (no partner):
```
springK  = 90 (= 30*3)                          // positional spring stiffness
dampK    = 50 * r * (1 - (0.5 * dt * 50*r)/(2*w))   // mass-scaled damping
F = -anchorVel*dampK + (anchorTarget - pos) * springK
cell.g += Fx; cell.h += Fy
torque += ax*Fy - ay*Fx                          // cross-product torque into j
```
Break when `(target - pos)^2 > 4*r^2` (> 2× radius stretch).

Cell-to-cell bond:
```
reducedMass = 25 * w1 * w2 / (w1 + w2)
perBond     = reducedMass / max(C1, C2)          // split across bond count
stretchGain = 1 + 2*(dx^2 + dy^2) / 0.0036       // stiffens with stretch^2
adhesinFac  = (30 * Cell.a) / (Cell.a + 2*link.l) // shorter adhesin = stiffer
F = relVel*perBond + delta*stretchGain*adhesinFac
// applied equal-and-opposite; torque about each center via cross product;
// optional angular coupling torque:
//   dT = signum(link.k) * sqrt(|cross|) * min(r1,r2) * link.k   (link.k in {-0.5..0.5} for division bonds)
Myocyte: contractile target added to rest geometry via aa/ab/ac muscle state.
```
Break when partner-anchor separation `^2 > (max(r1,r2)*2)^2 * 4`.

### 11.3 Parameter mapping (from the genome-editor slider, class `o`)
- **Adhesin length** slider → `gene.g`: `d2*100` mapped to `[0.1, 10]`
  (matches mutation range); read at bond creation as `cell.a(5) = v[5]`.
- **Angular coupling `gene.h`**: random init `U(0,1)*35`; mutation via
  `Gene.a(0, 35, h, rng)` = 50% uniform resample in `[0,35]`, else
  `clamp(h + N(0,span*0.03))`.
- Split-ratio `gene.c` slider: mutations clamp `[0.1, 0.9]`; random init uses
  `v[6] ∈ [0.5, 2.0]` distribution for mass-related params.

## 12. Nutrient uptake & mass-to-radius scaling (US-003)

### 12.1 Mass-to-radius conversion
```
spawn radius:  r = min( sqrt(w / 400), 0.0297 )   // 0.0297 = sqrt(0.36/400) rim cap
growth relax (age o > 5*dt):
    r += ((w/400)/r - r) * 0.5 * 10 * dt          // relax toward sqrt target
    r = min(r, 0.03)                              // absolute radius cap
viability: kill when r > 0.03, r < Cell.a (= sqrt(1.8e-4) ≈ 0.01342),
           or w < 0.072
mass cap:  w <= 0.36 for all types; Lipocyte stores surplus in S:
    if (w > 0.36) { S = w - 0.36; w = 0.36 }
```
The `400` in `sqrt(mass/400)` is the areal-density constant; the growth relax
rate `0.5*10` (i.e. 5 s time constant) makes radius lag mass changes smoothly.

### 12.2 Nutrient absorption (Phagocyte eating, `d(d)`)
```
transfer = min( 1.0 * dt, min(foodMass, 0.36 - cellMass) )   // 1.0 mass/sec cap
// momentum-conserving rescale (velocity diluted by new mass):
v *= oldMass;  v /= (oldMass + transfer);  w += transfer;  v /= v   [as in code]
foodMass -= transfer;   food removed when foodMass <= 0
// food mass itself decays passively: foodMass -= 0.006 * dt
```
Only **uncoated** food (`coating <= 0`) is edible; Secrocyte lipase sheds
coating with `food.f -= dt` when its secretion mode 2 is active.

### 12.3 Passive uptake per type (in `g()`)
- **Photocyte**: `Q += 400 * light(b,c) * r^2 * dt` (area-scaled photosynthesis).
- **Preview chemosynthesis** (`bg` only): `Q += 280 * r^2 * dt`.
- **Lipocyte**: effective radius mass `d5 = 0.072 + ((w + S - 0.072)/2.088)*0.288`
  for division gating (stored lipid counts toward split mass).
- Division mass sources subtract child costs: `cell2.w = gene.c*d5 - child2Cost`,
  `cell.w = (1-gene.c)*d5 - child1Cost`, each further minus
  `max(0, v[6]-1)*0.054` (division energy penalty knob).

## 13. Division thresholds (US-003)

A cell divides in `e(d)` only when **all** hold:
```
effectiveMass  >  gene.b            // gene.b = split-mass threshold
o (age)        > 0.5                // maturity delay, seconds
P (prevC)      <= gene.u[9]         // bond-count gate, u[9] range 0..20
p (nutrient)   > 0.2                // nutrient charge present
!x             (not flagged dead)
type != GAMETE
```
Split mass division: `mass split by gene.c` (split ratio), separation force
`d8 = r * 0.05 * 2 = r*0.1` along the split axis, deterministic per-index jitter
(`sin(z*10.34+43)*1e-7` etc.), energy reserves split, nutrient `p` halved,
daughter angles offset by `gene.d`/`gene.e` with mirror flags `gene.q`/`gene.r`.

**Split-mass slider mapping** (environment-class `o` analog for genes): the
editor maps slider position `d2 ∈ [0,1]` through `d2 * 1.1304 + 0.0216` for the
size-family parameters; split mass mutation range `[0.0648, 0.3672]`
(= `0.18^2`, `0.36*1.02` bounds) with log-normal mutation `* exp(N(0, σ/2))`.

**Gene parameter ranges** (static tables `Gene.x/y`, `Gene.z/A`, `Gene.w/B`):

| param index | int range `w[i]` | float lo `x[i]` | float hi `y[i]` |
|---|---|---|---|
| 0 (signal channel) | 40 | 0.0 | 1.0 |
| 1 (swim force) | 40 | -3.0 | 3.0 |
| 2 (sweep A) | 4 | -1.0 | 1.0 |
| 3 (sweep B) | 6 | -0.5 | 0.5 |
| 4 (sweep C) | 15 | -1.0 | 1.0 |
| 5..8 (targets) | 4 each | -1.0 | 1.0 |
| 9 (bond-count gate) | 20 | -1.0 | 1.0 |
| 10 (child select) | 6 (`B = {-1,5,10,20,40,80}`) | — | — |

Float param `v[]` ranges `z[i]..A[i]`: `[0]=(-60,60)`, `[1..4]=(0,1)`
(`[4]=(0,√3)`), `[5]=(0,0.01)` cubic-skewed init `u^3 * 0.01`, `[6]=(0.5,2)`.

**Sensor readout `cell.a(i, j)`** (threshold/linear mapping used by all senses):
```
mode 0: f = gene param t[i].b (constant)
mode 1: f = source*d2 ... linear in t[i].a/b with clamp [-1,1]
mode 2..: f = source < t[i].c ? t[i].a : t[i].b     (binary threshold)
linear:  f = source * t[i].a + t[i].b
sources: U[d] (signals), w/0.36 (relative mass), o*1/240 (relative age),
         p (nutrient), C/20 (bond fraction)
```

## 14. Specialized cell-type mechanics (US-004)

Extracted from the `g(d)` per-type energy switch, `e(d)` bond/signal diffusion,
`d(int)` contact effects, and the `h(d)` signal-puff aging loop.

### 14.1 Flagellocyte thrust
Swim thrust is emitted as acceleration along the heading in `e(d)` (post-bond
pass), gated off in the preview (`bg`) world:
```
fA   = cell.a(0,0)                       // thrust gene param (v-range, see §13)
cell.r += fA * d                          // r accumulates a phase/wiggle counter
// wrap r into (-pi,pi] in steps of pi/5.625 (=0.55850536)
if (!bg):
    cell.g += cos(cell.k) * fA            // forward thrust along heading
    cell.h += sin(cell.k) * fA
// energy cost (g() switch): super-linear in thrust
Q   -= (fA * (0.008 + fA*0.0409756)) * d
```
Thrust is proportional to `fA` with **no** explicit quadratic term on the force;
only the energy cost is super-linear (`0.008 + 0.0409756*fA`).

### 14.2 Stereocyte / Senseocyte chemical & food sensing
Sensing happens in `d(int)` reading the smell-grid (`ba/bb/bc` bins). Signal is
accumulated into `W[bond-channel]`, then mirrored by handedness for Stereocyte:
```
// u[3] selects sensing target: 0=RGB neighbours, 1=uncoated food, 2=coated food,
//   3=light, 4=speed/motion, 5=wall-proximity
// neighbour/food contributions use kernel com.saterskog.b.b.a(dist/0.09) (Senseocyte)
//   or .b(dist/0.09) (Stereocyte, directional)
Senseocyte (omnidirectional):  fSqrt += value * a(dist/0.09) * 10
Stereocyte  (directional):     fSqrt += value * b(dist/0.09) * (projOntoHeading) * 10
// light target (u[3]==3): c(b,c)*0.2 ; wall (u[3]==5): radial max(0,1-(k-dist)/0.27)
if (Stereocyte): fSqrt *= (cell.y ? -1 : 1)     // mirror handedness
W[b(2)] += clamp(v[0] * fSqrt, -20, 20)          // v[0] = sensor gain, ±20 clamp
```

### 14.3 Neurocyte signal propagation & bond diffusion
Signals live in `U[8]` (4 channels × 2 states) and diffuse along bonds in `b(d)`
(the signal update), with bond diffusion driven by adhesion strength:
```
f = d / 4                                    // diffusion fraction per sub-step
// Neurocyte reads 4 target channels into W via a(i+7, j), clamp ±20, gain v[0]:
for i in 0..4:
    fA = clamp(cell.a(i+7, i7), -20, 20)
    W[ gene.u[i+5] ] += fA
// neighbour exchange along bonds (i7 = previous bond count index, i11 = own):
for i in 0..4:
    U[i11+i] = U[i7+i] + (W[i] - 5.0*U[i7+i]) * f
// on last bond slot (i10==3): V[i] = W[i]; W[i] = 0   (membrane vs internal split)
// clamp every channel to [-1, 1]
```
Free (non-Neurocyte) cells run the same neighbour exchange without the W-gain step.
Signal substance is also emitted as environmental puffs (class `e`): `e.a/b`=pos,
`e.c`=radius, `e.d`=age, `e.e[4]`=RGB; created for cells in-dish while puff cap
`this.ac` allows.

### 14.4 Signal-puff aging / removal (`h(d)`)
```
puff.d += 0.5 * d                    // age
d2 = puff.c / 0.03                    // radius-scaled lifetime threshold
if (puff.d > d2 * 1.0 * d2):          // expires
    remove puff (swap-with-last, this.C--)
```
Puff radius `c` sets both its field size and its lifetime (quadratic in radius).

### 14.5 Myocyte contraction
Muscle contraction is a mass-error-driven angle target updated in `g()`:
```
fA2 = cell.a(3,0); fA3 = (cell.y?-1:1)*cell.a(2,0); fA4 = cell.a(4,0)   // targets
// energy cost = squared tracking error, scaled by 1/dt (rate-independent):
Q -= (7.9999998e-5 / d) * ((fA2-aa)^2 + (fA3-ab)^2 + (fA4-ac)^2)
aa = fA2; ab = fA3; ac = fA4              // remember targets for next frame
```
The stored `aa/ab/ac` feed back into bond rest lengths (the Myocyte branch of
`d(int)` adjusts `d16`, `d17`, `d19` by `cos²·r·aa` etc.), so contraction
physically shortens adhesion bonds. Preview/geometry mirror uses `-aa`/`ab`.

### 14.6 Phagocyte / Devorocyte predation & Secrocyte secretion
Phagocyte eating: see §12.2 (uncoated food, momentum-conserving, cap 0.36).
**Secrocyte** secretion is charge-gated and shed through the smell grid:
```
// g() switch: drain secretion charge R, accumulate timer r while R >= 0.2
if (R > 0.25): R -= 0.45*d;  R = max(R, 0.25)
if (R >= 0.2):  r += d                       // r = secretion timer/accumulator
// d(int)/d(double): when b(4) selects lipase mode 2, sheds food coating:
//   food.coating -= 0.5*d  (mode 1 = nutrient scent, mode 2 = lipase)
```
**Virocyte** infection copies genome into touched cells (in `d(int)`, gated by
random `< T*5`, not-preview, target not Keratinocyte/immune):
```
if (Virocyte && rng.a() < T*5.0 && !protected):
    // set infection state flags on target (E: 0->3, 1->4, 2->5)
    copy gene.a (RGB), gene.i/gene.j child indices into target genome
```
**Keratinocyte** provides immunity: contact blocks Virocyte/Secrocyte effect when
the target or neighbour is a Keratinocyte (`z5`/`z9` guards).

### 14.7 Other per-type terms (completeness)
- **Stemocyte** (`g()`): after maturity `o>0.5`, differentiates — `a(5,0)>0.5`
  → child-1 mode (`b(0)`), `a(6,0)>0.5` → child-2 mode (`b(1)`), reset `o=0`.
- **Buoyocyte / Gamete**: `n += (l - n)*|l - n| * d` (quadratic self-propulsion).
- **Glueocyte**: damps glue oscillator `t` and 2-D force `(u,v)`:
  `t += ((-l*d) - (t*100*|t|))*d`; `u += ((-e) - (u*100*|uv|))*d`;
  `v += ((-f) - (uv*100*|uv|))*d`.
- **Ciliocyte**: integrates rim-sweep `r,s` from `a(2,0),a(4,0)` with cost
  `Q -= (|a2|+|a4|)*0.001*d`, wrapping into `(-π,π]` in `π/5.625` steps.
- **Nitrocyte**: `R = 1.0` (nutrient top-up only, no energy).
- **Photocyte**: `Q += 400*light*r²*dt` plus buoyancy-style `n` update.
- **Lipocyte**: stores surplus mass in `S` above 0.36 (§12.3); division uses
  effective mass including `S`.

## 15. Provenance / evidence

- Tick & sub-step order: `CellWorld.b(boolean,double)` + `CellWorld.a(double)`.
- Position/angle integration: `CellWorld.f(double)`.
- Energy/upkeep/mutation: `CellWorld.g(double)` (switch + upkeep term + mutation).
- Food drag & boundary reflection: `CellWorld.d(double)`.
- Cell-cell soft repulsion & bonds: `CellWorld.d(int)` neighbor + `Link` pass.
- Speed clamp / final integrate: `CellWorld.c(double)`.
- Division force: `CellWorld.e(double)`.
- Light sampling: `CellWorld.c/d/e(double,double)`.
- Bond/Link constraints: `Link` class + `CellWorld.d(int)` bond pass +
  `CellWorld.e(double)` bond inheritance (§11, US-003).
- Nutrient uptake & mass-to-radius: `CellWorld.d(double)` eating, `q.a(d,d2)`
  spawn law, `CellWorld.f(double)` growth relax, `Cell.a` static (§12).
- Division thresholds: `CellWorld.e(double)` gate conjunction, `Gene` param
  ranges `Gene.w/x/y/z/A/B` static tables, sensor mapping `Cell.a(int,int)` (§13).
- Specialized mechanics: `CellWorld.g(double)` per-type switch (Flagellocyte
  thrust/cost, Myocyte contraction, Stemocyte differentiation, Glueocyte/Ciliocyte
  oscillators, Photocyte/Buoyocyte/Gamete buoyancy, Secrocyte charge), `e(double)`
  Neurocyte bond-diffusion + W-gain and puff creation, `h(double)` puff aging,
  `d(int)` Stereocyte/Senseocyte smell-grid sensing and Virocyte/Keratinocyte
  contact rules (§14). Puff substance class `e`.
- Live pacing & speed dial: renderer `q.onDrawFrame` (`nanoS pacing`, `z` modes,
  `d7` per mode, 50 ms superspeed budget loop).
- Constants: `Cell.a`, `Environment` defaults, `q` initial-radius law.

Static decompilation only — no runtime capture; behavioral equivalence of the
continuous laws above is asserted from bytecode, not observed execution.## 15. Substrate environment, salinity, and renderer (US-009)

Extracted from `Environment` (Parcelable settings bag), `CellWorld.g(double)`
(metabolism switch), `CellWorld` memory-sizing block, and the OpenGL renderer
classes (`n` GLSurfaceView.Renderer + `CellWorld.b/c/d/e(float[])` draw calls).

### 15.1 Environment defaults (legacy save format, version gated)
```
Environment.n (salinity float)   = 0.3f              (format < 10)
Environment.v (aging on/off)     = true             (format < 14)
Environment.p / .q               = 0.0 / 0.009999999776  (format < 14)
Environment.y                    = false, .o = 0.0f       (format < 22)
Environment.r / .s (grid sizing) = 800 / 3500       (format < 3), else saved
Environment.z                    = 1.0 (saved) / bool ? 1 : 0 (format <= 20)
Fresh-constructor defaults (renderer preview world, class n):
  c = 0 (radiation), a = 0, f = 0, z = 1, i = 0, x = true (aging), g = 75,
  s = 0, r = 128, k = 1.0
```
`Environment.t[]` is a per-cell-type enable table (`h.B.length` = type count),
serialized alongside the `w`, `x`, `y`, `u`, `v` rule flags.

### 15.2 Salinity upkeep law (exact)
In `g(double)`, every cell's upkeep is scaled by:

    Q_cost *= (1.3857142857 - 1.2857142857 * Environment.n) * ... * d

At the default `n = 0.3` the factor is exactly ~1.0 (neutral). Rust
`Substrate::salinity_upkeep_factor` now mirrors this law and the default
salinity is 0.3 (was 0.5 with a tuned 1.45 - 0.75*s law; now 1:1).

### 15.3 Metabolic cost per tick (area-scaled)
```
cell.Q -= ( u * (1.3857142857 - 1.2857142857 * salinity) * 400.0
            * (cell.d + 0.0075) * cell.d ) * dt
```
(`u` = per-type upkeep multiplier from the `g()` switch; `d` = radius.) Rust
uses tuned per-type upkeep constants in the same display scale; the salinity
modifier is the exact original factor.

### 15.4 Radiation / point mutations
```
cell.O++                          // per-cell mutation counter, wraps at 15
if (cell.O == 15) {
    cell.O = 0
    if (rng.nextDouble() < ((Environment.c * dt) * 40.0 * 15.0) / 3.0) {
        // pick up to 3 random genes; 1-in-5 chance each advances G counter
        // switch (rng.nextInt(95)): case 0 = RGB jitter N(0, 0.15) clamped
        // [0,1]; later cases mutate angles (mod 2pi), sizes, ranges...
    }
}
```
`Environment.c` is the radiation slider (0..1); Rust applies radiation
mutations at division time with a tuned roll (`radiation * 0.45`); the
95-case table maps to Rust's mutation handling within `Gene` ranges.

### 15.5 Aging gate and NaN guards
```
if (Environment.v && cell.o > 240.0) cell.x = true   // old -> kill queue
NaN guards: pos (b/c) or mass (w) NaN => cell.x = true
```

### 15.6 Renderer (OpenGL, class `n` + CellWorld draw passes)
- Surface clear color: `(0.8, 0.8, 1.0, 1.0)` (light periwinkle surround);
  per-frame clear uses `(0.125, 0.125, 0.125)` for the dish backdrop.
- Ortho projection: `{2/w, 0, 0, 0, 0, 2/h, 0, 0, 0, 0, 1, 0,
  -2*cx/w, -2*cy/h, 0, 1}` -- camera pan (`b`, `c`) and zoom (`d`) with
  center-preserving zoom anchoring toward the pinch midpoint.
- Pass order: bonds pass (blend SRC_ALPHA / ONE_MINUS_SRC_ALPHA, depth func
  LESS, depth mask off) -> cell bodies (`CellWorld.d`) -> organelles /
  effects (`CellWorld.c`) -> signal puffs (`CellWorld.e`). Cells drawn as
  GL_TRIANGLES batches of 32766 vertices with per-cell attribute streams
  (pos vec4 stride 16, extra vec2 stride 8, color vec4 stride 16).
- Rust `app/render.rs` mirrors this: light surround, dark dish backdrop,
  alpha-blended membranes (`Color32::from_rgba_unmultiplied`), organelles,
  and animated flagellum tails after the body pass.

## 16. Dish-rim confinement (US-011 playtest fix)

The original `d(int)` tail applies a rim force once `dist >= k - r` with a
Heron-area quadratic in penetration depth:

```
t1 = r - dist - k; t2 = k - dist - r; t3 = k + r - dist; t4 = dist + r + k
dSqrt8^2 = t1*t2*t3*t4 / dist
dA2 = (500 / dist) * dSqrt8^2 * 2 * a(6)          // a(6) = gene softness u[6] ~ 0.5..2
cell.g -= cell.x * dA2;  cell.h -= cell.z * dA2    // force accumulator, radial
```

For small penetration `p = dist - (k - r)` this reduces to
`dA2 ~ 12*(k-r)/k * a(6) * p^2` — a quadratic soft spring applied as a
**force** in the contact phase (so crowded rims reach equilibrium).

Rust implementation (v0.7.1 rim fix): the quadratic form is applied in the
metabolic force pass with softness 1.0 (the Mode carries no `a(6)` field):

```
pull = min(150*p + 40*p^2, 4000)                    // px/s^2, display scale
force_acc -= n_radial * pull * mass
```

plus a hard post-integration safety clamp: a cell center may never pass the
dish radius (`dist > k` projects back and cancels outward radial velocity);
kill-at-edge keeps the hard clamp to `k - r`.

Parity note: before first rim contact, trajectories stay bit-exact against
the Python reference; past the rim the sub-pixel spring equilibrium is
chaotic in discrete time, so `spec_ref.py` verifies the containment
contract (centers never leave the dish, velocities finite) instead of
bit-exact tracking there.

Playtest evidence (v0.7.0 bug): fast swimmers blasted through the old linear
nudge (harness flagellocyte reached x=424 in a 260-radius dish; live cells
rendered outside the petri dish). The regression test
`sim::tests::rim_never_lets_cells_escape_the_dish` reproduces the escape on
the old code and passes with the fix.

## 17. Spin damping and bond-spin fidelity (US-012 playtest fix, v0.7.2)

The v0.7.1 playtest reported cells spinning ultra fast and tearing each
other's adhesin connections apart. Three decompiled-law gaps compounded the
runaway; all are now matched to the original `CellWorld` bytecode:

### 17.1 Damping state `q` (original step 13 + `d(int)` + metabolism)

```
metabolism:  cell.i = -0.3 * cell.q                 // self-decay seed
bond pass:   d5 = (-cell.q) + cell4.q               // q-difference exchange
             cell.i += d5;  cell4.i -= d5
step 13:     cell.q += cell.i * dt * 10
             d9  = clamp(1 - 3*cell.q, 0, 4)
             d10 = mass * d9
```

The port previously fed **raw angular velocity** into the accumulator, which
drove the friction term negative under sustained spin and made the velocity
clamp amplify motion. Rust now keeps a dedicated `spin_acc` accumulator that
is reset to `-0.3*q` in the metabolic pass and receives the pairwise
q-difference in `resolve_bonds`.

### 17.2 Bond torque cross product (original `d39`/`d40` midpoint torque)

Original: `cell.j += (-d37)*(d40 - cell.c) + (d39 - cell.b)*d38` — a 2D
cross product `r x F` with `r` the anchor-midpoint-to-center offset. The port
had `(-fy)*dy + dx*fy` (fy in the rx slot), pumping rotational energy into
every bonded pair. Corrected to `dx*fy - dy*fx` for both cells (with the
reaction sign on the partner).

### 17.3 Stop caps gated by env.m (dynamic friction), not viscosity

Original step 13 gates `d16 = d2 * env.m * d10` and `d17 = d3 * env.m * mass`
on **dynamic friction** (`this.e.m`). While not spinning the original keeps
`d2 = 1, d3 = 0`, so the linear cap `d18 = env.m*d9*dt` still applies. The
port gated on fluid viscosity and zeroed both caps at rest. Default dynamic
friction (0.15) now damps runaway spin; the deterministic parity harness
zeroes it (the original ships `env.m = 0`) to keep trajectories bit-exact.

Additionally, the angular cap `d19 = d17/I*dt` must divide by the moment of
inertia in the **original's unit scale** (`I = 0.7*m*r_unit^2`); the port had
left `r` in display pixels, making angular friction ~66000x too weak so
residual spin never decayed (v0.7.2 live playtest: cells kept spinning even
after the torque fix; probe peak dropped from 19.3 rad/s to < 0.8 rad/s with
the unit-scale `I`).

### 17.4 Anchor geometry and break rule (original `dCos5`/`dSin3`, line 1242)

Anchors ride the membrane at the bond angle in the **cell's own heading
frame**: `anchor = (r - d4) + link.l` along `cos/sin(angle + link.c)`, not
along the center-line. Break snaps when anchor separation exceeds
`2 * max_radius` (`dMax2 * 2.0 * 2.0` in squared distance), replacing the
old center-distance rule (~12 radii) that let interpenetrated pairs pin
capped torques instead of snapping.

Playtest evidence: dense 1200-cell colony probe — old code peaked at 662
rad/s with churned bonds (922 → 404); fixed code holds peak ≤ 19.3 rad/s,
bonds stabilize at ~600–900, and mean drift decays 27.5 → 10.6 px/tick.
Regression test `sim::tests::bonded_colony_spin_decays_and_stays_bounded`
fails on the old code and passes with the fix.

### 17.5 Port deviations (kept for stability)

- The port's optional angular spring (angle + tangential position nudge in
  `resolve_bonds`) approximates the original torsional coupling `dSqrt4`
  (§11) kinematically; it preserves rendered organism geometry and is not a
  torque pump once §17.2 is corrected. It does not feed `torque_acc`.
- Deterministic parity scenarios zero `dynamic_friction`/`static_friction`
  (original ships `env.m = 0`), matching `spec_ref.py` bit-exactly.