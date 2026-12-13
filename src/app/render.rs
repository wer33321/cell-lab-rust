use cell_lab_rust::sim::{Bond, Cell, CellKind, SecretionKind, World, wrap_angle};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use std::collections::HashMap;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct RenderOptions {
    pub show_guides: bool,
    pub show_split_ring: bool,
    pub show_mode_labels: bool,
    pub dark_preview_bg: bool,
    pub selected_cell: Option<u64>,
    pub tweezers_cell: Option<u64>,
    pub tweezers_target: Option<Pos2>,
    pub boost_cursor: Option<(Pos2, f32)>,
    pub highlight_mode: Option<usize>,
}

pub fn dish_field_color(light_amount: f32) -> Color32 {
    let r = (216.75 + light_amount * 127.5).round().clamp(0.0, 255.0) as u8;
    let g = (216.75 + light_amount * 89.25).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, 255)
}

pub fn draw_world(
    painter: &egui::Painter,
    rect: Rect,
    world: &World,
    center: Pos2,
    scale: f32,
    opts: RenderOptions,
) {
    let to_screen = |p: [f32; 2]| center + Vec2::new(p[0], p[1]) * scale;
    let dish_r = world.radius() * scale;

    if !opts.dark_preview_bg {
        let field = dish_field_color(world.substrate.light_amount);
        painter.rect_filled(rect, 0.0, dish_field_color(0.0));

        if world.substrate.light_range < 1.0 && world.substrate.light_amount > 0.0 {
            const RINGS: usize = 24;
            const SEGMENTS: usize = 64;
            let directions: [[f32; 2]; SEGMENTS] = std::array::from_fn(|i| {
                let (sin, cos) = (TAU * i as f32 / SEGMENTS as f32).sin_cos();
                [cos, sin]
            });
            let light_direction = world.light_direction();
            let light_color = |pos| {
                dish_field_color(world.substrate.light_at_direction(
                    pos,
                    world.radius(),
                    light_direction,
                ))
            };
            let mut mesh = egui::Mesh::default();
            mesh.vertices.reserve(1 + RINGS * SEGMENTS);
            mesh.indices.reserve(3 * SEGMENTS * (2 * RINGS - 1));
            mesh.colored_vertex(center, light_color([0.0; 2]));
            for ring in 1..=RINGS {
                let fraction = ring as f32 / RINGS as f32;
                // Extra radial resolution near the rim resolves shallow light ranges.
                let radius = world.radius() * fraction * (2.0 - fraction);
                for (segment, direction) in directions.iter().enumerate() {
                    let pos = [direction[0] * radius, direction[1] * radius];
                    mesh.colored_vertex(to_screen(pos), light_color(pos));
                    let current = (1 + (ring - 1) * SEGMENTS + segment) as u32;
                    let next = (1 + (ring - 1) * SEGMENTS + (segment + 1) % SEGMENTS) as u32;
                    if ring == 1 {
                        mesh.add_triangle(0, current, next);
                    } else {
                        let inner = current - SEGMENTS as u32;
                        mesh.add_triangle(inner, current, next);
                        mesh.add_triangle(inner, next, next - SEGMENTS as u32);
                    }
                }
            }
            painter.add(mesh);
        } else {
            painter.circle_filled(center, dish_r, field);
        }

        // Subtle optical reticle
        let reticle = Color32::from_rgba_unmultiplied(60, 56, 82, 22);
        for frac in [0.33, 0.66].into_iter().filter(|_| opts.show_guides) {
            painter.circle_stroke(center, dish_r * frac, Stroke::new(1.0_f32, reticle));
        }

        // Crisp petri dish boundary ring
        let rim_color = if world.substrate.kill_at_edge {
            Color32::from_rgb(168, 42, 42)
        } else {
            Color32::from_rgb(24, 24, 28)
        };
        painter.circle_stroke(
            center,
            dish_r,
            Stroke::new((2.5 * scale.sqrt()).clamp(2.0, 5.0), rim_color),
        );
    } else {
        // Flat dark backdrop with the dish-framing ring, sampled from the original
        // genome screen: #202020 field and a solid #4C3200 annulus hugging the organism.
        painter.rect_filled(rect, 0.0, crate::app::theme::BG_PREVIEW);
        if !world.cells.is_empty() {
            let mut centroid = Vec2::ZERO;
            for cell in &world.cells {
                centroid += Vec2::new(cell.pos[0], cell.pos[1]);
            }
            centroid /= world.cells.len() as f32;
            let mut extent = 0.0_f32;
            for cell in &world.cells {
                let reach = cell.split_radius().max(cell.radius());
                let d = Vec2::new(cell.pos[0], cell.pos[1]) - centroid;
                extent = extent.max(d.length() + reach);
            }
            let ring_center = to_screen([centroid.x, centroid.y]);
            let inner = extent * 1.43 * scale;
            let thickness = (inner * 0.16).clamp(1.5, inner);
            painter.circle_stroke(
                ring_center,
                inner + thickness / 2.0,
                Stroke::new(thickness, Color32::from_rgb(76, 50, 0)),
            );
        }
    }

    // 1. Secretion plumes (behind cells & food)
    for plume in &world.plumes {
        let p = to_screen(plume.pos);
        let r = plume.radius * scale;
        if !rect.expand(r).contains(p) {
            continue;
        }
        let fade = (plume.ttl / 2.2).clamp(0.0, 1.0);
        let color = match plume.kind {
            SecretionKind::CoatingDissolver => {
                Color32::from_rgba_unmultiplied(54, 196, 184, (fade * 52.0) as u8)
            }
            SecretionKind::Scent => {
                Color32::from_rgba_unmultiplied(230, 178, 60, (fade * 42.0) as u8)
            }
            SecretionKind::Toxin => {
                Color32::from_rgba_unmultiplied(212, 52, 118, (fade * 56.0) as u8)
            }
            SecretionKind::Food => {
                Color32::from_rgba_unmultiplied(150, 112, 60, (fade * 40.0) as u8)
            }
        };
        painter.circle_filled(p, r, color);
    }

    // 2. Nutrient particles (tiny brown organic specks, pale-cyan coat ring when coated)
    for f in &world.food {
        let p = to_screen(f.pos);
        if !rect.expand(6.0).contains(p) {
            continue;
        }
        let r = ((0.45 + f.mass.sqrt() * 0.9) * scale).clamp(0.7, 8.0);
        if f.coating > 0.08 {
            let coat_alpha = (f.coating * 210.0).clamp(40.0, 220.0) as u8;
            painter.circle_filled(
                p,
                r + (1.0 * scale).clamp(0.8, 3.0),
                Color32::from_rgba_unmultiplied(115, 212, 226, coat_alpha),
            );
        }
        painter.circle_filled(p, r, Color32::from_rgb(138, 86, 40));
        if r > 2.2 {
            painter.circle_filled(
                p + Vec2::new(-r * 0.25, -r * 0.25),
                r * 0.35,
                Color32::from_rgb(176, 122, 66),
            );
        }
    }

    // 3. Split-size rings in preview / guide mode (under cells, warm translucent brown ring)
    if opts.show_split_ring {
        let ring_color = Color32::from_rgba_unmultiplied(166, 118, 34, 115);
        for cell in &world.cells {
            let p = to_screen(cell.pos);
            let sr = cell.split_radius() * scale;
            if !rect.expand(sr).contains(p) {
                continue;
            }
            painter.circle_stroke(
                p,
                sr,
                Stroke::new((3.0 * scale * 0.45).clamp(1.5, 6.0), ring_color),
            );
        }
    }

    // Lookup map for bonds
    let cell_map: HashMap<u64, &Cell> = world.cells.iter().map(|c| (c.id, c)).collect();

    // 4. Adhesin tethers (under cells for stretched/long bonds)
    for bond in &world.bonds {
        if let (Some(a), Some(b)) = (cell_map.get(&bond.a), cell_map.get(&bond.b)) {
            draw_bond_tether(painter, rect, a, b, bond, to_screen, scale);
        }
    }

    // 5. Cells + organelles + optional guides
    for cell in &world.cells {
        let p = to_screen(cell.pos);
        let r = cell.radius() * scale;
        if !rect.expand(r * 3.0).contains(p) {
            continue;
        }
        // The original marks only the cells of the edited mode (renderer compares
        // each cell mode with the editor's current mode) instead of ringing every cell.
        let mut cell_opts = opts;
        cell_opts.show_guides =
            opts.show_guides && opts.highlight_mode.is_none_or(|m| m == cell.mode);
        draw_cell(painter, cell, p, r, scale, cell_opts);
    }

    // 5b. Crisp adhesin junction clasps right at the membrane seam (over cell edges)
    for bond in &world.bonds {
        if let (Some(a), Some(b)) = (cell_map.get(&bond.a), cell_map.get(&bond.b)) {
            draw_bond_seam(painter, rect, a, b, bond, to_screen, scale);
        }
    }

    // 6. Active tweezers laser line / boost ring
    if let (Some(tid), Some(target)) = (opts.tweezers_cell, opts.tweezers_target)
        && let Some(cell) = cell_map.get(&tid)
    {
        let p = to_screen(cell.pos);
        painter.line_segment(
            [p, target],
            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(92, 224, 168, 200)),
        );
        painter.circle_stroke(
            p,
            cell.radius() * scale + 5.0,
            Stroke::new(2.0_f32, Color32::from_rgb(92, 224, 168)),
        );
        painter.circle_stroke(
            target,
            6.0,
            Stroke::new(1.5_f32, Color32::from_rgb(236, 170, 38)),
        );
    }
    if let Some((cursor, rad)) = opts.boost_cursor {
        painter.circle_filled(
            cursor,
            rad * scale,
            Color32::from_rgba_unmultiplied(116, 226, 98, 36),
        );
        painter.circle_stroke(
            cursor,
            rad * scale,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(116, 226, 98, 170)),
        );
    }
}

fn draw_bond_tether<F: Fn([f32; 2]) -> Pos2>(
    painter: &egui::Painter,
    rect: Rect,
    a: &Cell,
    b: &Cell,
    bond: &Bond,
    to_screen: F,
    scale: f32,
) {
    let pa = to_screen(a.pos);
    let pb = to_screen(b.pos);
    if !rect.expand(30.0).contains(pa) && !rect.expand(30.0).contains(pb) {
        return;
    }
    let is_muscle = a.kind() == CellKind::Myocyte || b.kind() == CellKind::Myocyte;
    let base_col = if is_muscle {
        Color32::from_rgb(172, 64, 58)
    } else {
        Color32::from_rgb(58, 66, 52)
    };
    let width = ((1.5 + bond.stiffness * 1.5) * scale * 0.55).clamp(1.2, 5.0);
    painter.line_segment([pa, pb], Stroke::new(width, base_col));
}

fn draw_bond_seam<F: Fn([f32; 2]) -> Pos2>(
    painter: &egui::Painter,
    rect: Rect,
    a: &Cell,
    b: &Cell,
    bond: &Bond,
    to_screen: F,
    scale: f32,
) {
    let pa = to_screen(a.pos);
    let pb = to_screen(b.pos);
    if !rect.expand(30.0).contains(pa) && !rect.expand(30.0).contains(pb) {
        return;
    }
    let delta = pb - pa;
    let dist = delta.length().max(0.001);
    let dir = delta / dist;
    let perp = Vec2::new(-dir.y, dir.x);
    let ra = a.radius() * scale;
    let rb = b.radius() * scale;
    let seam_t = (ra / (ra + rb).max(0.001)).clamp(0.25, 0.75);
    let seam = pa + delta * seam_t;

    let is_muscle = a.kind() == CellKind::Myocyte || b.kind() == CellKind::Myocyte;
    let clamp_col = if is_muscle {
        Color32::from_rgb(168, 42, 42)
    } else {
        Color32::from_rgb(36, 44, 34)
    };
    let bridge_half = (dist * 0.16).clamp(2.2, 11.0);
    let w = (scale * 0.65).clamp(1.2, 3.0);
    // Two parallel desmosome rails + central cross-bar right across the cell junction
    let spread = (2.0 * scale * 0.45).clamp(1.4, 5.2);
    for sign in [-1.0_f32, 1.0_f32] {
        let off = perp * (spread * sign);
        painter.line_segment(
            [
                seam - dir * bridge_half + off,
                seam + dir * bridge_half + off,
            ],
            Stroke::new(w, clamp_col),
        );
    }
    if scale > 1.1 || bond.stiffness > 0.3 {
        painter.line_segment(
            [seam - perp * (spread * 1.15), seam + perp * (spread * 1.15)],
            Stroke::new((w * 0.85).clamp(1.0, 2.5), Color32::from_rgb(20, 24, 20)),
        );
    }
}

pub fn draw_cell(
    painter: &egui::Painter,
    cell: &Cell,
    center: Pos2,
    radius: f32,
    scale: f32,
    opts: RenderOptions,
) {
    let rgb = cell.color_rgb();
    let base = Color32::from_rgb(
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
    );
    let wall = darken(base, 0.56);
    let inner = lighten(base, 0.18);
    let mode = cell.mode_ref();
    let kind = mode.kind;
    let fwd = Vec2::new(cell.angle.cos(), cell.angle.sin());
    let right = Vec2::new(-fwd.y, fwd.x);

    // 1. Exterior appendages (Flagellum / Cilia / Glue filaments)
    match kind {
        CellKind::Flagellocyte if !opts.dark_preview_bg => {
            let mut pts = Vec::with_capacity(9);
            let tail_len = radius * (1.8 + mode.swim_force * 1.2);
            let amp = radius * (0.28 + mode.swim_force * 0.22);
            for k in 0..=8 {
                let u = k as f32 / 8.0;
                let wave = (u * 5.2 - cell.phase).sin() * amp * u;
                let pt = center - fwd * (radius * 0.85 + tail_len * u) + right * wave;
                pts.push(pt);
            }
            painter.add(Shape::line(
                pts,
                Stroke::new((radius * 0.16).clamp(1.0, 3.2), darken(base, 0.48)),
            ));
        }
        CellKind::Ciliocyte if radius > 6.0 => {
            let count = 12;
            let stroke = Stroke::new((radius * 0.11).clamp(0.8, 2.2), darken(base, 0.45));
            for k in 0..count {
                let a = k as f32 * TAU / count as f32 + cell.angle;
                let n = Vec2::new(a.cos(), a.sin());
                let t = Vec2::new(-n.y, n.x);
                let wag = (cell.phase + k as f32 * 0.6).sin() * radius * 0.22;
                let p0 = center + n * radius;
                let p1 = center + n * (radius * 1.32) + t * wag;
                painter.line_segment([p0, p1], stroke);
            }
        }
        CellKind::Glueocyte if radius > 6.0 => {
            let count = 8;
            let col = Color32::from_rgba_unmultiplied(154, 206, 62, 180);
            for k in 0..count {
                let a = k as f32 * TAU / count as f32 + cell.angle;
                let n = Vec2::new(a.cos(), a.sin());
                let tip = center + n * (radius * 1.24);
                painter.line_segment([center + n * radius, tip], Stroke::new(1.0_f32, col));
                painter.circle_filled(tip, (radius * 0.14).clamp(1.0, 2.8), col);
            }
        }
        CellKind::Virocyte if radius > 6.0 => {
            let count = 7;
            let col = darken(base, 0.4);
            for k in 0..count {
                let a = k as f32 * TAU / count as f32 + cell.angle;
                let n = Vec2::new(a.cos(), a.sin());
                let tip = center + n * (radius * 1.26);
                painter.line_segment(
                    [center + n * (radius * 0.9), tip],
                    Stroke::new(1.3_f32, col),
                );
                painter.circle_filled(
                    tip,
                    (radius * 0.13).clamp(1.0, 2.6),
                    Color32::from_rgb(245, 92, 210),
                );
            }
        }
        _ => {}
    }

    // 2. Boost / division halo (microscope only; the preview ring replaces it)
    if cell.glow > 0.02 && !opts.dark_preview_bg {
        let a = (cell.glow * 140.0).min(180.0) as u8;
        painter.circle_filled(
            center,
            radius * (1.2 + cell.glow * 0.25),
            Color32::from_rgba_unmultiplied(144, 240, 128, a),
        );
    }

    // 3. Cell body & membrane wall
    // Original genome preview: flat gene-colour fill with a half-brightness rim.
    let wall_w = ((0.9 + mode.cytoskeleton * 1.6) * (radius / 8.0).clamp(0.6, 2.6)).clamp(1.0, 4.5);
    if opts.dark_preview_bg {
        painter.circle_filled(center, radius, base);
        painter.circle_stroke(
            center,
            radius,
            Stroke::new((radius * 0.09).clamp(1.0, 4.0), darken(base, 0.5)),
        );
    } else {
        painter.circle_filled(center, radius, base);
        if radius > 4.0 {
            painter.circle_filled(
                center + Vec2::new(-radius * 0.18, -radius * 0.18),
                radius * 0.62,
                Color32::from_rgba_unmultiplied(inner.r(), inner.g(), inner.b(), 110),
            );
        }
        painter.circle_stroke(center, radius, Stroke::new(wall_w, wall));
    }

    // 4. Distinct internal organelles per CellKind
    if radius > 3.2 && !opts.dark_preview_bg {
        match kind {
            CellKind::Photocyte => {
                let chloro = Color32::from_rgb(44, 174, 72);
                let chloro_hi = Color32::from_rgb(96, 218, 114);
                let detailed = radius > 18.0;
                let count = if detailed { 14 } else { 6 };
                let variation = (cell.id.wrapping_mul(2654435761) % 1024) as f32 / 1024.0;
                for k in 0..count {
                    let a = cell.angle + (k as f32 + variation) * 2.399_963;
                    let radial = 0.23 + 0.5 * ((k as f32 + 0.5) / count as f32).sqrt();
                    let p = center + Vec2::angled(a) * (radius * radial);
                    if detailed {
                        let direction = Vec2::angled(a + variation * TAU);
                        let side = Vec2::new(-direction.y, direction.x);
                        let points = (0..8)
                            .map(|segment| {
                                let t = segment as f32 * TAU / 8.0;
                                p + direction * (t.cos() * radius * 0.135)
                                    + side * (t.sin() * radius * 0.065)
                            })
                            .collect();
                        painter.add(Shape::convex_polygon(points, chloro, Stroke::NONE));
                    } else {
                        painter.circle_filled(p, (radius * 0.15).max(0.7), chloro);
                    }
                    if radius > 36.0 && k % 3 == 0 {
                        painter.circle_filled(p, radius * 0.035, chloro_hi);
                    }
                }
            }
            CellKind::Phagocyte => {
                // Warm digestive vacuoles
                let vac = Color32::from_rgba_unmultiplied(128, 76, 30, 150);
                for (ang, dist, sz) in [
                    (0.6_f32, 0.45_f32, 0.20_f32),
                    (2.7, 0.42, 0.16),
                    (4.5, 0.48, 0.15),
                ] {
                    let a = cell.angle + ang;
                    painter.circle_filled(
                        center + Vec2::new(a.cos(), a.sin()) * (radius * dist),
                        radius * sz,
                        vac,
                    );
                }
            }
            CellKind::Flagellocyte => {
                // Basal motor ring at tail attachment
                let base_pt = center - fwd * (radius * 0.62);
                painter.circle_filled(base_pt, radius * 0.22, darken(base, 0.45));
            }
            CellKind::Devorocyte => {
                // Predatory jaws / radial fangs
                let fang = Color32::from_rgb(138, 18, 30);
                let count = 8;
                for k in 0..count {
                    let a = cell.angle + k as f32 * TAU / count as f32;
                    let p0 = center + Vec2::new(a.cos(), a.sin()) * (radius * 0.55);
                    let p1 = center + Vec2::new(a.cos(), a.sin()) * (radius * 1.05);
                    painter
                        .line_segment([p0, p1], Stroke::new((radius * 0.15).clamp(1.0, 2.8), fang));
                }
                painter.circle_filled(center, radius * 0.34, Color32::from_rgb(168, 28, 42));
            }
            CellKind::Keratinocyte => {
                // Reinforced double armor shell + inner hexagonal frame
                painter.circle_stroke(
                    center,
                    radius * 0.74,
                    Stroke::new(
                        (wall_w * 0.9).clamp(1.0, 3.2),
                        Color32::from_rgb(225, 214, 244),
                    ),
                );
                let mut hex = Vec::with_capacity(7);
                for k in 0..=6 {
                    let a = cell.angle + k as f32 * TAU / 6.0;
                    hex.push(center + Vec2::new(a.cos(), a.sin()) * (radius * 0.56));
                }
                painter.add(Shape::line(hex, Stroke::new(1.1_f32, wall)));
            }
            CellKind::Lipocyte => {
                // Glowing golden lipid droplets
                let gold = Color32::from_rgb(252, 224, 96);
                let gold_rim = Color32::from_rgb(198, 152, 34);
                for (dx, dy, sz) in [
                    (-0.26, -0.18, 0.30),
                    (0.28, -0.10, 0.26),
                    (0.02, 0.28, 0.28),
                ] {
                    let pt = center + fwd * (dx * radius) + right * (dy * radius);
                    painter.circle_filled(pt, radius * sz, gold);
                    painter.circle_stroke(pt, radius * sz, Stroke::new(0.8_f32, gold_rim));
                }
            }
            CellKind::Buoyocyte => {
                // Translucent buoyancy vacuole bubble
                let bubble_r = radius * (0.62 - mode.buoyancy_density * 0.22).clamp(0.32, 0.65);
                let bubble_c = center + Vec2::new(0.0, -radius * 0.12);
                painter.circle_filled(
                    bubble_c,
                    bubble_r,
                    Color32::from_rgba_unmultiplied(235, 250, 255, 195),
                );
                painter.circle_stroke(
                    bubble_c,
                    bubble_r,
                    Stroke::new(1.0_f32, Color32::from_rgb(122, 186, 214)),
                );
            }
            CellKind::Glueocyte => {
                painter.circle_filled(center, radius * 0.35, Color32::from_rgb(186, 232, 76));
            }
            CellKind::Virocyte => {
                // Geometric capsid hexagon
                let mut poly = Vec::with_capacity(7);
                for k in 0..=6 {
                    let a = cell.angle + k as f32 * TAU / 6.0;
                    poly.push(center + Vec2::new(a.cos(), a.sin()) * (radius * 0.58));
                }
                painter.add(Shape::line(
                    poly,
                    Stroke::new(1.4_f32, Color32::from_rgb(255, 190, 245)),
                ));
            }
            CellKind::Nitrocyte => {
                // Cobalt nitrogen-fixation rings
                painter.circle_stroke(
                    center,
                    radius * 0.62,
                    Stroke::new(1.6_f32, Color32::from_rgb(138, 194, 255)),
                );
                painter.circle_filled(
                    center - fwd * (radius * 0.25),
                    radius * 0.16,
                    Color32::from_rgb(200, 232, 255),
                );
                painter.circle_filled(
                    center + fwd * (radius * 0.25),
                    radius * 0.16,
                    Color32::from_rgb(200, 232, 255),
                );
            }
            CellKind::Myocyte => {
                // Striated actin fiber bands
                let band_col = Color32::from_rgb(128, 28, 28);
                for off in [-0.42_f32, -0.14, 0.14, 0.42] {
                    let half = (1.0 - off * off).max(0.1).sqrt() * radius * 0.78;
                    let c = center + right * (off * radius);
                    painter.line_segment(
                        [c - fwd * half, c + fwd * half],
                        Stroke::new((radius * 0.12).clamp(1.0, 2.4), band_col),
                    );
                }
            }
            CellKind::Neurocyte => {
                // Glowing synaptic star pulsing with active signal
                let sig = mode
                    .signal_out
                    .index()
                    .map(|i| cell.signals[i].abs())
                    .unwrap_or(0.3);
                let pulse = Color32::from_rgb(
                    (220.0 + sig * 35.0).min(255.0) as u8,
                    (230.0 + sig * 25.0).min(255.0) as u8,
                    (130.0 + sig * 120.0).min(255.0) as u8,
                );
                for k in 0..5 {
                    let a = cell.angle + k as f32 * TAU / 5.0;
                    painter.line_segment(
                        [
                            center,
                            center + Vec2::new(a.cos(), a.sin()) * (radius * 0.72),
                        ],
                        Stroke::new(1.4_f32, pulse),
                    );
                }
                painter.circle_filled(center, radius * (0.28 + sig * 0.14), pulse);
            }
            CellKind::Senseocyte => {
                // Concentric sensory radar rings
                painter.circle_stroke(
                    center,
                    radius * 0.65,
                    Stroke::new(1.2_f32, Color32::from_rgb(255, 230, 160)),
                );
                painter.circle_stroke(
                    center,
                    radius * 0.36,
                    Stroke::new(1.2_f32, Color32::from_rgb(255, 200, 100)),
                );
            }
            CellKind::Stereocyte => {
                // Twin bilateral left/right sensor lobes
                let left_p = center + fwd * (radius * 0.25) - right * (radius * 0.36);
                let right_p = center + fwd * (radius * 0.25) + right * (radius * 0.36);
                painter.circle_filled(left_p, radius * 0.24, Color32::from_rgb(255, 236, 150));
                painter.circle_filled(right_p, radius * 0.24, Color32::from_rgb(255, 198, 92));
                painter.circle_stroke(left_p, radius * 0.24, Stroke::new(1.0_f32, wall));
                painter.circle_stroke(right_p, radius * 0.24, Stroke::new(1.0_f32, wall));
            }
            CellKind::Secrocyte => {
                // Secretory vesicles near membrane
                let vcol = match mode.secretion {
                    SecretionKind::CoatingDissolver => Color32::from_rgb(138, 248, 238),
                    SecretionKind::Food => Color32::from_rgb(196, 146, 76),
                    SecretionKind::Scent => Color32::from_rgb(246, 212, 92),
                    SecretionKind::Toxin => Color32::from_rgb(242, 86, 152),
                };
                for k in 0..5 {
                    let a = cell.angle + k as f32 * TAU / 5.0;
                    painter.circle_filled(
                        center + Vec2::new(a.cos(), a.sin()) * (radius * 0.56),
                        radius * 0.18,
                        vcol,
                    );
                }
            }
            CellKind::Stemocyte => {
                // Pluripotent concentric luminous rings
                painter.circle_stroke(
                    center,
                    radius * 0.60,
                    Stroke::new(1.6_f32, Color32::from_rgb(255, 234, 245)),
                );
                painter.circle_filled(center, radius * 0.28, Color32::from_rgb(255, 245, 250));
            }
            CellKind::Ciliocyte => {
                // Subtle spiral inner core
                painter.circle_stroke(
                    center,
                    radius * 0.48,
                    Stroke::new(1.3_f32, darken(base, 0.55)),
                );
            }
        }
    }

    // Nucleus spot at the arrow base (preview) or subtle body spot (microscope)
    if opts.dark_preview_bg && opts.show_guides && radius > 2.5 {
        painter.circle_filled(center, (radius * 0.13).clamp(1.2, 6.0), darken(base, 0.3));
    } else if !opts.show_guides && radius > 3.5 {
        painter.circle_filled(
            center,
            (radius * 0.18).clamp(1.0, 4.0),
            Color32::from_rgba_unmultiplied(wall.r(), wall.g(), wall.b(), 150),
        );
    }

    // 5. Genome Preview / Guide overlays: dashed split plane + bold orientation arrow!
    if opts.show_guides && radius > 4.5 {
        let hand = if cell.mirrored { -1.0 } else { 1.0 };
        let split_axis = wrap_angle(cell.angle + hand * mode.split_angle);
        // Split plane is perpendicular to split_axis
        let plane = Vec2::new(-(split_axis.sin()), split_axis.cos());
        let dash_stroke = Stroke::new((radius * 0.09).clamp(1.5, 3.8), Color32::from_rgb(0, 0, 0));
        for seg in [-0.95_f32, -0.45, 0.05, 0.55] {
            let p0 = center + plane * (seg * radius);
            let p1 = center + plane * ((seg + 0.35).min(0.95) * radius);
            painter.line_segment([p0, p1], dash_stroke);
        }

        // Bold orientation arrow pointing along `fwd`, starting at the nucleus dot
        let tip = center + fwd * (radius * 0.88);
        let tail = center - fwd * (radius * 0.1);
        let arrow_w = (radius * 0.11).clamp(2.0, 5.5);
        let arrow_col = Color32::from_rgb(0, 0, 0);
        painter.line_segment([tail, tip], Stroke::new(arrow_w, arrow_col));
        let head_len = radius * 0.34;
        let left_wing = tip - fwd * head_len + right * (head_len * 0.65);
        let right_wing = tip - fwd * head_len - right * (head_len * 0.65);
        painter.line_segment([tip, left_wing], Stroke::new(arrow_w, arrow_col));
        painter.line_segment([tip, right_wing], Stroke::new(arrow_w, arrow_col));
    }

    if opts.show_mode_labels && radius > 11.0 {
        painter.text(
            center + Vec2::new(0.0, radius + 7.0),
            egui::Align2::CENTER_TOP,
            format!("M{}", cell.mode + 1),
            egui::FontId::monospace((scale * 4.5).clamp(9.0, 12.0)),
            Color32::from_rgb(210, 224, 206),
        );
    }

    // Selection highlight
    if opts.selected_cell == Some(cell.id) {
        painter.circle_stroke(
            center,
            radius + 4.0,
            Stroke::new(2.2_f32, Color32::from_rgb(236, 170, 38)),
        );
    }
}

fn darken(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * factor) as u8,
        (c.g() as f32 * factor) as u8,
        (c.b() as f32 * factor) as u8,
    )
}

fn lighten(c: Color32, amount: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 + (255.0 - c.r() as f32) * amount) as u8,
        (c.g() as f32 + (255.0 - c.g() as f32) * amount) as u8,
        (c.b() as f32 + (255.0 - c.b() as f32) * amount) as u8,
    )
}
