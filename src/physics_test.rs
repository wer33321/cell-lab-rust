//! Deterministic `--physics-test` CLI harness (US-005).
//!
//! Runs controlled scenarios (free drag, 2-cell bond oscillation, flagellocyte
//! thrust, nutrient growth/division), dumps per-tick telemetry to
//! `rust_telemetry.json`, and writes software-rendered PNG frames of the live
//! world state (no window required).

use cell_lab_rust::sim::{Bond, CellKind, DT, Genome, Mode, SignalChannel, Substrate, World};
use std::path::PathBuf;

type DynError = Box<dyn std::error::Error>;

const TICKS: usize = 240;
const FRAME_EVERY: usize = 40;
const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;
/// Ecosystem stress scenarios run far longer than the parity scenarios.
const ECOSYSTEM_TICKS: usize = 5200;

pub fn run() -> Result<(), DynError> {
    let telemetry_path = PathBuf::from("rust_telemetry.json");
    let frame_dir = PathBuf::from("physics_frames");
    std::fs::create_dir_all(&frame_dir)?;

    type Scenario = fn() -> (World, &'static str, usize);
    let scenarios: [(&str, Scenario); 5] = [
        ("free_drag", free_drag),
        ("bond_oscillation", bond_oscillation),
        ("flagellocyte_thrust", flagellocyte_thrust),
        ("nutrient_growth_division", nutrient_growth_division),
        ("ecosystem_multigen", ecosystem_multigen),
    ];

    let mut report = serde_json::Map::new();
    for (name, build) in scenarios {
        let (mut world, label, total_ticks) = build();
        // Long stress scenarios sample frames sparsely so the frame dir stays small.
        let frame_every = FRAME_EVERY.max(total_ticks / 6);
        let mut ticks = Vec::new();
        let mut frames: Vec<(usize, String)> = Vec::new();
        for tick in 0..total_ticks {
            if tick > 0 {
                world.step();
            }
            ticks.push(tick_snapshot(&world, tick));
            if tick % frame_every == 0 {
                let file = format!("{name}_t{tick:05}.png");
                write_png_frame(&frame_dir.join(&file), &world)?;
                frames.push((tick, file));
            }
        }
        let scenario = serde_json::json!({
            "label": label,
            "ticks": total_ticks,
            "dt": DT,
            "frames": frames.iter().map(|(t, f)| serde_json::json!({"tick": t, "file": f})).collect::<Vec<_>>(),
            "tick_log": ticks,
        });
        report.insert(name.to_string(), scenario);
        assert_no_nans(&world, name)?;
        println!(
            "scenario {name}: {total_ticks} ticks, {} frames, {cells} cells, {births} births",
            frames.len(),
            cells = world.cells.len(),
            births = world.births
        );
    }

    let meta = serde_json::json!({
        "harness": "cell-lab-rust --physics-test",
        "version": env!("CARGO_PKG_VERSION"),
        "dt": DT,
        "width": WIDTH,
        "height": HEIGHT,
    });
    let mut out = serde_json::Map::new();
    out.insert("meta".to_string(), meta);
    for (k, v) in report {
        out.insert(k, v);
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(out))?;
    std::fs::write(&telemetry_path, text)?;
    println!("telemetry written to {}", telemetry_path.display());
    Ok(())
}

fn tick_snapshot(world: &World, tick: usize) -> serde_json::Value {
    let cells: Vec<serde_json::Value> = world
        .cells
        .iter()
        .map(|c| {
            serde_json::json!({
                "id": c.id,
                "kind": format!("{:?}", c.kind()),
                "pos": c.pos,
                "vel": c.vel,
                "angle": c.angle,
                "angular_vel": c.angular_vel,
                "mass": c.mass,
                "age": c.age,
                "mode": c.mode,
            })
        })
        .collect();
    let bond_length = world
        .bonds
        .first()
        .map(|bond| {
            let pos_of = |id: u64| {
                world
                    .cells
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.pos)
                    .unwrap_or([0.0, 0.0])
            };
            let a = pos_of(bond.a);
            let b = pos_of(bond.b);
            let dx = a[0] - b[0];
            let dy = a[1] - b[1];
            (dx * dx + dy * dy).sqrt()
        })
        .unwrap_or(-1.0);
    serde_json::json!({
        "tick": tick,
        "elapsed": world.elapsed,
        "cell_count": world.cells.len(),
        "food_count": world.food.len(),
        "bond_count": world.bonds.len(),
        "bond_length": bond_length,
        "cells": cells,
    })
}

// ---------------------------------------------------------------- scenarios

fn fresh_substrate() -> Substrate {
    // Deterministic scenarios: no aging, no nutrient spawning, no Brownian
    // torque/force noise so trajectories match the Python spec reference
    // (`spec_ref.py`) tick-for-tick. Also zero the dynamic friction: the
    // original ships env.m = 0, which disables the d16..d19 stop caps and
    // keeps the parity trajectories pure thrust/drag.
    let mut substrate = Substrate {
        cell_aging: false,
        nutrient_rate: 0.0,
        mobile_food: false,
        dynamic_friction: 0.0,
        static_friction: 0.0,
        ..Substrate::default()
    };
    substrate.cell_tuning.brownian_motion = 0.0;
    substrate
}

/// Simple stem cell genome (kind index 0); the original game seeds the world
/// this way. Only the mode kinds matter for the scenarios.
fn base_genome_with_kinds(kinds: CellKind) -> Genome {
    let mut genome = Genome::default();
    genome.modes[0] = Mode::with_kind(kinds);
    genome
}

/// Scenario 1: free drag — a lone cell coasting with no propulsion.
fn free_drag() -> (World, &'static str, usize) {
    let mut world = World::from_substrate(fresh_substrate());
    let genome = base_genome_with_kinds(CellKind::Phagocyte);
    world.seed(&genome, 0, [0.0, 0.0]);
    world.cells[0].vel = [12.0, 6.0];
    (world, "free drag: lone cell coasting at [12,6]", TICKS)
}

/// Scenario 2: 2-cell spring oscillation — two glued cells perturbed apart.
fn bond_oscillation() -> (World, &'static str, usize) {
    let mut world = World::from_substrate(fresh_substrate());
    let mut genome = base_genome_with_kinds(CellKind::Glueocyte);
    genome.modes[0].make_adhesin = true;
    genome.modes[0].split_mass = 1.6;
    assert!(world.seed(&genome, 0, [-1.5, 0.0]));
    assert!(world.seed(&genome, 0, [1.5, 0.0]));
    assert_eq!(
        world.cells.len(),
        2,
        "both seeds must be placed for bonding"
    );
    world.cells[0].vel = [-8.0, 0.0];
    world.cells[1].vel = [8.0, 0.0];
    (
        world,
        "2-cell bond oscillation: glued pair pulled apart then released",
        TICKS,
    )
}

/// Scenario 3: flagellocyte thrust — sustained swim along +x.
fn flagellocyte_thrust() -> (World, &'static str, usize) {
    let mut world = World::from_substrate(fresh_substrate());
    let mut genome = base_genome_with_kinds(CellKind::Flagellocyte);
    genome.modes[0].swim_force = 1.0;
    world.seed_with_angle(&genome, 0, [0.0, 0.0], Some(0.0));
    (
        world,
        "flagellocyte thrust: swim_force 1.0 heading east",
        TICKS,
    )
}

/// Scenario 4: nutrient growth/division — photocyte in full light eats the
/// seeded food, grows, and splits once past the division threshold.
fn nutrient_growth_division() -> (World, &'static str, usize) {
    let mut world = World::from_substrate(Substrate {
        light_amount: 1.0,
        light_range: 1.0,
        cell_aging: false,
        nutrient_rate: 0.03,
        mobile_food: true,
        ..Substrate::default()
    });
    let mut genome = base_genome_with_kinds(CellKind::Photocyte);
    genome.modes[0].split_mass = 1.6;
    world.seed(&genome, 0, [0.0, 0.0]);
    world.feed(24);
    (
        world,
        "nutrient growth/division: photocyte in full light with 24 food particles",
        TICKS,
    )
}

/// Scenario 5 (US-010): multi-generation ecosystem stress. A mixed dish of
/// Phagocytes, Flagellocytes, Stereocytes, Neurocytes and Myocytes lives
/// under gravity and a rotating light gradient with nutrient spawning; the
/// run must survive 5000+ ticks with zero NaNs and produce multiple
/// generations of births.
fn ecosystem_multigen() -> (World, &'static str, usize) {
    let mut substrate = Substrate {
        gravity: 0.25,
        light_amount: 1.0,
        light_range: 0.35,
        light_rotation: 0.6,
        nutrient_rate: 0.05,
        mobile_food: true,
        cell_aging: true,
        ..Substrate::default()
    };
    substrate.cell_tuning.brownian_motion = 0.0;
    let mut world = World::from_substrate(substrate);
    // One bonded colony per species with a common split-mass so growth and
    // division churn through multiple generations within the stress window.
    let kinds = [
        (CellKind::Phagocyte, [-120.0, -60.0]),
        (CellKind::Flagellocyte, [120.0, -60.0]),
        (CellKind::Stereocyte, [-120.0, 80.0]),
        (CellKind::Neurocyte, [120.0, 80.0]),
        (CellKind::Myocyte, [0.0, 150.0]),
    ];
    for (kind, center) in kinds {
        let mut genome = base_genome_with_kinds(kind);
        genome.modes[0].split_mass = 1.6;
        genome.modes[0].signal_out = SignalChannel::S1;
        assert!(world.seed(&genome, 0, center));
        assert!(world.seed(&genome, 0, [center[0] + 14.0, center[1]]));
        let n = world.cells.len();
        world.bonds.push(Bond {
            a: world.cells[n - 2].id,
            b: world.cells[n - 1].id,
            anchor_a: 0.0,
            anchor_b: std::f32::consts::PI,
            rest_gap: 2.0,
            stiffness: 0.0,
        });
    }
    world.feed(600);
    (
        world,
        "ecosystem multigen: 5 species under gravity + rotating light, 5200 ticks",
        ECOSYSTEM_TICKS,
    )
}

fn assert_no_nans(world: &World, name: &str) -> Result<(), DynError> {
    for cell in &world.cells {
        if !cell
            .pos
            .iter()
            .chain(cell.vel.iter())
            .all(|v| v.is_finite())
            || !cell.mass.is_finite()
            || !cell.angle.is_finite()
        {
            return Err(format!("NaN/inf in cell {} of scenario {name}", cell.id).into());
        }
    }
    for food in &world.food {
        if !food.pos.iter().all(|v| v.is_finite()) || !food.mass.is_finite() {
            return Err(format!("NaN/inf food in scenario {name}").into());
        }
    }
    if !world.elapsed.is_finite() {
        return Err(format!("NaN elapsed in scenario {name}").into());
    }
    Ok(())
}

// ------------------------------------------------------------ PNG frame writer

fn write_png_frame(path: &std::path::Path, world: &World) -> Result<(), DynError> {
    let mut rgba = vec![0xA0u8; (WIDTH * HEIGHT * 4) as usize];
    // Content-aware zoom: fit cells/food into ~70% of the frame so bonds and
    // splits are clearly visible, but never zoom below the full-dish view.
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for c in &world.cells {
        let r = c.radius();
        min_x = min_x.min(c.pos[0] - r);
        min_y = min_y.min(c.pos[1] - r);
        max_x = max_x.max(c.pos[0] + r);
        max_y = max_y.max(c.pos[1] + r);
    }
    for f in &world.food {
        min_x = min_x.min(f.pos[0] - 1.0);
        min_y = min_y.min(f.pos[1] - 1.0);
        max_x = max_x.max(f.pos[0] + 1.0);
        max_y = max_y.max(f.pos[1] + 1.0);
    }
    let has_content = world.cells.len() + world.food.len() > 0;
    let (center_x, center_y, scale) = if has_content {
        let cxw = (min_x + max_x) * 0.5;
        let cyw = (min_y + max_y) * 0.5;
        let span_x = (max_x - min_x).max(8.0);
        let span_y = (max_y - min_y).max(8.0);
        let s = (WIDTH as f32 * 0.7 / span_x).min(HEIGHT as f32 * 0.7 / span_y);
        let s = s.max((HEIGHT as f32 * 0.8) / (world.radius() * 2.0));
        (cxw, cyw, s)
    } else {
        (0.0, 0.0, (HEIGHT as f32 * 0.8) / (world.radius() * 2.0))
    };
    // World origin maps to (cx, cy); `scale` is units -> pixels.
    let cx = WIDTH as f32 / 2.0 - center_x * scale;
    let cy = HEIGHT as f32 / 2.0 - center_y * scale;
    // Background: petri-dish field on dark surround, mirroring the microscope.
    let dish_r = world.radius() * scale;
    let dish_cx = cx;
    let dish_cy = cy;
    let field = dish_field_color(world);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let dx = x as f32 - dish_cx;
            let dy = y as f32 - dish_cy;
            if dx * dx + dy * dy <= dish_r * dish_r {
                let (r, g) = field;
                let off = ((y * WIDTH + x) * 4) as usize;
                rgba[off] = r;
                rgba[off + 1] = g;
                rgba[off + 2] = 216;
            }
        }
    }
    // Bonds: thin membrane lines between glued cells.
    let pos_of = |id: u64| {
        world
            .cells
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.pos)
            .unwrap_or([0.0, 0.0])
    };
    for bond in &world.bonds {
        let a = to_screen(pos_of(bond.a), cx, cy, scale);
        let b = to_screen(pos_of(bond.b), cx, cy, scale);
        stamp_line(&mut rgba, a, b, [70, 50, 30]);
    }
    // Food particles.
    for f in &world.food {
        let p = to_screen(f.pos, cx, cy, scale);
        stamp_disc(
            &mut rgba,
            p,
            (1.2 + f.mass.sqrt()) * scale.max(0.5),
            [138, 86, 40],
        );
    }
    // Cells.
    for c in &world.cells {
        let p = to_screen(c.pos, cx, cy, scale);
        let r = c.radius() * scale;
        let rgb = c.color_rgb();
        let col = [
            (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
            (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
            (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        stamp_disc(&mut rgba, p, r, col);
        // Heading tick.
        let tip = (p.0 + c.angle.cos() * r, p.1 + c.angle.sin() * r);
        stamp_line(&mut rgba, p, tip, [20, 20, 20]);
    }
    let png = encode_png(WIDTH, HEIGHT, &rgba);
    std::fs::write(path, png)?;
    Ok(())
}

fn to_screen(pos: [f32; 2], cx: f32, cy: f32, scale: f32) -> (f32, f32) {
    (cx + pos[0] * scale, cy + pos[1] * scale)
}

fn dish_field_color(world: &World) -> (u8, u8) {
    let light = world.substrate.light_amount;
    let r = (216.75 + light * 127.5).round().clamp(0.0, 255.0) as u8;
    let g = (216.75 + light * 89.25).round().clamp(0.0, 255.0) as u8;
    (r, g)
}

fn stamp_disc(rgba: &mut [u8], center: (f32, f32), radius: f32, color: [u8; 3]) {
    let r2 = radius.max(0.5) * radius.max(0.5);
    let x0 = (center.0 - radius).floor().max(0.0) as u32;
    let x1 = (center.0 + radius).ceil().min(WIDTH as f32 - 1.0) as u32;
    let y0 = (center.1 - radius).floor().max(0.0) as u32;
    let y1 = (center.1 + radius).ceil().min(HEIGHT as f32 - 1.0) as u32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - center.0;
            let dy = y as f32 + 0.5 - center.1;
            if dx * dx + dy * dy <= r2 {
                let off = ((y * WIDTH + x) * 4) as usize;
                rgba[off] = color[0];
                rgba[off + 1] = color[1];
                rgba[off + 2] = color[2];
            }
        }
    }
}

fn stamp_line(rgba: &mut [u8], a: (f32, f32), b: (f32, f32), color: [u8; 3]) {
    let steps = (((b.0 - a.0).abs() as u32)
        .max((b.1 - a.1).abs() as u32)
        .max(1)) as usize;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = (a.0 + (b.0 - a.0) * t)
            .round()
            .clamp(0.0, WIDTH as f32 - 1.0) as u32;
        let y = (a.1 + (b.1 - a.1) * t)
            .round()
            .clamp(0.0, HEIGHT as f32 - 1.0) as u32;
        let off = ((y * WIDTH + x) * 4) as usize;
        rgba[off] = color[0];
        rgba[off + 1] = color[1];
        rgba[off + 2] = color[2];
    }
}

/// Minimal stored-BMP-style PNG (8-bit RGB, no filtering, CRC32 + zlib stored blocks).
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    // PNG signature
    let mut out: Vec<u8> = vec![137, 80, 78, 71, 13, 10, 26, 10];
    // IHDR
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // color type RGB
    ihdr.extend_from_slice(&[0, 0, 0]); // compression, filter, interlace
    push_chunk(&mut out, b"IHDR", &ihdr);
    // IDAT: raw scanlines with filter byte 0 wrapped in zlib stored blocks.
    let mut payload = Vec::with_capacity((width as usize * 3 + 1) * height as usize);
    for y in 0..height {
        payload.push(0u8); // filter: none
        let start = (y as usize) * (width as usize) * 4;
        let row = &rgba[start..start + (width as usize) * 4];
        for x in 0..width {
            let src = (x * 4) as usize;
            payload.extend_from_slice(&row[src..src + 3]);
        }
    }
    let mut zlib = vec![0x78, 0x01]; // CMF/FLG, deflate at lowest compression
    let mut offset = 0usize;
    let total = payload.len();
    while offset < total {
        let block = (total - offset).min(65535);
        let final_block = offset + block >= total;
        zlib.push(final_block as u8);
        let len = block as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&payload[offset..offset + block]);
        offset += block;
    }
    zlib.extend_from_slice(&adler32(&payload).to_be_bytes());
    push_chunk(&mut out, b"IDAT", &zlib);
    // IEND
    push_chunk(&mut out, b"IEND", &[]);
    out
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc_input);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for chunk in data.chunks(5552) {
        for byte in chunk {
            a += *byte as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_encoder_produces_valid_signature_and_chunks() {
        let width = 8u32;
        let height = 4u32;
        let rgba = vec![0xFFu8; (width * height * 4) as usize];
        let png = encode_png(width, height, &rgba);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(&png[12..16], b"IHDR");
        let idat = png.windows(4).position(|w| w == b"IDAT");
        assert!(idat.is_some());
        // Trailing chunk: zero-length data + IEND type + CRC32.
        assert!(png.ends_with(&[0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82]));
    }

    #[test]
    fn frame_writer_renders_cells_at_spread_positions() {
        let (mut world, _, _) = bond_oscillation();
        for _ in 0..40 {
            world.step();
        }
        let dir = std::env::temp_dir().join("cell_lab_pt_frame_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("frame.png");
        write_png_frame(&path, &world).unwrap();
        let pixels = decode_stored_rgb(&std::fs::read(&path).unwrap());
        // The two bond-partner cells are photocytes (green). Their stamped
        // pixels must survive encoding (guards against row-offset bugs).
        let green = pixels
            .as_chunks()
            .0
            .iter()
            .filter(|p| **p == [147, 204, 76])
            .count();
        assert!(
            green > 1_000,
            "expected visible green cells, found {green} green pixels"
        );
    }

    /// Decode a PNG produced by `encode_png` (stored-block zlib, RGB, no filter).
    fn decode_stored_rgb(png: &[u8]) -> Vec<u8> {
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        // Locate IDAT payload (single IDAT chunk written by the encoder).
        let mut pos = 8usize;
        let mut idat = Vec::new();
        while pos + 8 <= png.len() {
            let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
            let kind = &png[pos + 4..pos + 8];
            if kind == b"IDAT" {
                idat.extend_from_slice(&png[pos + 8..pos + 8 + len]);
            }
            pos += 12 + len;
        }
        // Walk stored deflate blocks (skip 2-byte zlib header, 4-byte adler).
        let mut off = 2usize;
        let mut payload = Vec::new();
        loop {
            let final_block = idat[off] == 1;
            let len = u16::from_le_bytes(idat[off + 1..off + 3].try_into().unwrap()) as usize;
            payload.extend_from_slice(&idat[off + 5..off + 5 + len]);
            off += 5 + len;
            if final_block {
                break;
            }
        }
        assert_eq!(payload.len(), (width as usize * 3 + 1) * height as usize);
        // Strip filter bytes to get bare RGB.
        let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
        for y in 0..height as usize {
            let row = &payload[y * (width as usize * 3 + 1)..][1..];
            rgb.extend_from_slice(row);
        }
        rgb
    }

    #[test]
    fn scenarios_advance_deterministically() {
        let (mut world, _, _) = free_drag();
        let start = world.cells[0].pos;
        for _ in 0..10 {
            world.step();
        }
        assert!(world.cells[0].pos != start, "coasting cell should drift");
        assert!(world.elapsed > 0.0);
    }
}
