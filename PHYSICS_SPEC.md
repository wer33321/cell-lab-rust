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

## 11. Provenance / evidence

- Tick & sub-step order: `CellWorld.b(boolean,double)` + `CellWorld.a(double)`.
- Position/angle integration: `CellWorld.f(double)`.
- Energy/upkeep/mutation: `CellWorld.g(double)` (switch + upkeep term + mutation).
- Food drag & boundary reflection: `CellWorld.d(double)`.
- Cell-cell soft repulsion & bonds: `CellWorld.d(int)` neighbor + `Link` pass.
- Speed clamp / final integrate: `CellWorld.c(double)`.
- Division force: `CellWorld.e(double)`.
- Light sampling: `CellWorld.c/d/e(double,double)`.
- Live pacing & speed dial: renderer `q.onDrawFrame` (`nanoS pacing`, `z` modes,
  `d7` per mode, 50 ms superspeed budget loop).
- Constants: `Cell.a`, `Environment` defaults, `q` initial-radius law.

Static decompilation only — no runtime capture; behavioral equivalence of the
continuous laws above is asserted from bytecode, not observed execution.