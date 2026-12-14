use crate::sim::genome::{CellKind, Genome, Mode, NeuroMode, SecretionKind, SenseTarget};
use crate::sim::substrate::Substrate;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

pub const CELL_LIMIT: usize = 1200;
pub const FOOD_LIMIT: usize = 2400;
pub const DT: f32 = 1.0 / 60.0;
pub const SECONDS_PER_HOUR: f32 = 30.0;
pub const DISH_RADIUS: f32 = 260.0;
/// Display-unit scale: the original dish radius is 1.0 world unit.
pub const UNIT_SCALE: f32 = DISH_RADIUS;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoodParticle {
    pub pos: [f32; 2],
    #[serde(default)]
    pub vel: [f32; 2],
    pub mass: f32,
    #[serde(default)]
    pub coating: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plume {
    pub pos: [f32; 2],
    pub kind: SecretionKind,
    pub radius: f32,
    pub ttl: f32,
    pub source_strain: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub id: u64,
    #[serde(alias = "position")]
    pub pos: [f32; 2],
    #[serde(default, alias = "velocity")]
    pub vel: [f32; 2],
    pub angle: f32,
    #[serde(default)]
    pub angular_vel: f32,
    #[serde(alias = "energy")]
    pub mass: f32,
    #[serde(default)]
    pub age: f32,
    #[serde(default)]
    pub(crate) age_correction: f32,
    pub mode: usize,
    #[serde(default)]
    pub mirrored: bool,
    #[serde(default)]
    pub signals: [f32; 4],
    pub genome: Genome,
    #[serde(default)]
    pub strain_id: u64,
    #[serde(default)]
    pub phase: f32,
    #[serde(default)]
    pub glow: f32,
    #[serde(default)]
    pub wall_glued: bool,
    /// Per-tick force accumulator (original `cell.g/h`: summed forces, divided by
    /// mass in step 13). Default 0 keeps old saves compatible.
    #[serde(default, skip)]
    pub(crate) force_acc: [f32; 2],
    /// Per-tick torque accumulator (original `cell.j`).
    #[serde(default, skip)]
    pub(crate) torque_acc: f32,
    /// Damping state (original `cell.q`, step 13 `cell.q += cell.i*dt*10`).
    #[serde(default, skip)]
    pub(crate) damp: f32,
    /// Per-tick spin accumulator (original `cell.i`): reset each tick to
    /// `-0.3*q`, then bonded partners exchange `±(q_partner - q_self)` in
    /// the bond pass so spin damping equalizes across a colony.
    #[serde(default, skip)]
    pub(crate) spin_acc: f32,
}

impl Cell {
    pub fn mode_ref(&self) -> &Mode {
        &self.genome.modes[self.mode.min(self.genome.modes.len() - 1)]
    }

    pub fn kind(&self) -> CellKind {
        self.mode_ref().kind
    }

    pub fn radius(&self) -> f32 {
        self.mode_ref().radius_for_mass(self.mass)
    }

    pub fn split_radius(&self) -> f32 {
        let m = self.mode_ref();
        m.radius_for_mass(m.split_mass)
    }

    pub fn color_rgb(&self) -> [f32; 3] {
        self.mode_ref().color
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bond {
    pub a: u64,
    pub b: u64,
    #[serde(default)]
    pub anchor_a: f32,
    #[serde(default)]
    pub anchor_b: f32,
    #[serde(default)]
    pub rest_gap: f32,
    #[serde(default = "default_bond_stiffness")]
    pub stiffness: f32,
}

fn default_bond_stiffness() -> f32 {
    0.55
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    #[serde(alias = "environment")]
    pub substrate: Substrate,
    pub cells: Vec<Cell>,
    pub food: Vec<FoodParticle>,
    pub bonds: Vec<Bond>,
    #[serde(default)]
    pub plumes: Vec<Plume>,
    #[serde(default = "default_nitrates")]
    pub nitrates: f32,
    pub elapsed: f32,
    #[serde(default)]
    pub(crate) elapsed_correction: f32,
    #[serde(default)]
    pub(crate) light_phase: f32,
    pub births: u64,
    pub deaths: u64,
    pub(crate) rng: u64,
    pub(crate) next_id: u64,
    pub(crate) food_budget: f32,
    #[serde(default)]
    contam_timer: f32,
    #[serde(default)]
    pub(crate) food_cluster: Option<NutrientCluster>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct NutrientCluster {
    pub center: [f32; 2],
    pub remaining: usize,
}

fn default_nitrates() -> f32 {
    120.0
}

impl Default for World {
    fn default() -> Self {
        let mut world = Self::from_substrate(Substrate::default());
        world.feed(220);
        let genome = Genome::preset(0);
        world.sprinkle(&genome, genome.initial_mode, 8);
        world
    }
}

impl World {
    pub fn empty() -> Self {
        Self::from_substrate(Substrate::default())
    }

    pub fn from_substrate(substrate: Substrate) -> Self {
        let nitrates = substrate.initial_nitrates;
        Self {
            substrate,
            cells: Vec::new(),
            food: Vec::new(),
            bonds: Vec::new(),
            plumes: Vec::new(),
            nitrates,
            elapsed: 0.0,
            elapsed_correction: 0.0,
            light_phase: 0.0,
            births: 0,
            deaths: 0,
            rng: 0x04d5_95df_4d0f_3317,
            next_id: 1,
            food_budget: 0.0,
            contam_timer: 0.0,
            food_cluster: None,
        }
    }

    pub fn sterilize(&mut self) {
        self.cells.clear();
        self.bonds.clear();
        self.plumes.clear();
        self.food.clear();
        self.elapsed = 0.0;
        self.elapsed_correction = 0.0;
        self.light_phase = 0.0;
        self.births = 0;
        self.deaths = 0;
        self.nitrates = self.substrate.initial_nitrates;
        self.food_budget = 0.0;
        self.contam_timer = 0.0;
        self.food_cluster = None;
        let initial_food = ((self.substrate.nutrient_rate * 140.0) as usize).min(360);
        self.feed(initial_food);
    }

    pub fn age_hours(&self) -> f32 {
        self.elapsed / SECONDS_PER_HOUR
    }

    pub fn light_direction(&self) -> [f32; 2] {
        let (sin, cos) = self.light_phase.sin_cos();
        [-sin, -cos]
    }

    pub fn total_food_mass(&self) -> f32 {
        self.food.iter().map(|f| f.mass).sum::<f32>().max(0.0)
    }

    pub fn radius(&self) -> f32 {
        self.substrate.dish_diameter * 0.5
    }

    pub fn apply_substrate(&mut self, substrate: Substrate) -> Result<(), String> {
        if !substrate.is_valid() {
            return Err("Settings require finite, physically valid values; fractions must remain between 0 and 1 and cell multipliers between 0 and 1000.".into());
        }
        let radius = substrate.dish_diameter * 0.5;
        if self.cells.iter().any(|cell| cell.radius() > radius) {
            return Err("The dish diameter cannot be smaller than an existing cell.".into());
        }
        let resized = substrate.dish_diameter != self.substrate.dish_diameter;
        self.substrate = substrate;
        if resized {
            self.food_cluster = None;
            for cell in &mut self.cells {
                clamp_to_dish(cell, radius);
            }
            for food in &mut self.food {
                let max_r = (radius - 3.0).max(0.0);
                let distance = length(food.pos);
                if distance > max_r {
                    food.pos[0] *= max_r / distance;
                    food.pos[1] *= max_r / distance;
                }
            }
        }
        if !self.substrate.mobile_food {
            for food in &mut self.food {
                food.vel = [0.0; 2];
            }
        }
        Ok(())
    }

    pub(crate) fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u32 << 24) as f32
    }

    pub(crate) fn random_position(&mut self) -> [f32; 2] {
        let angle = self.random() * TAU;
        let radius = self.random().sqrt() * (self.radius() - 14.0).max(0.0);
        [angle.cos() * radius, angle.sin() * radius]
    }

    pub fn seed(&mut self, genome: &Genome, mode: usize, position: [f32; 2]) -> bool {
        self.seed_with_angle(genome, mode, position, Some(0.0))
    }

    pub fn seed_with_angle(
        &mut self,
        genome: &Genome,
        mode: usize,
        position: [f32; 2],
        angle: Option<f32>,
    ) -> bool {
        if self.cells.len() >= self.substrate.cell_capacity()
            || length(position) > self.radius() - 8.0
        {
            return false;
        }
        let angle = angle.unwrap_or_else(|| self.random() * TAU);
        let phase = self.random() * TAU;
        let mode = mode.min(genome.modes.len() - 1);
        let strain_id = hash_genome_name(&genome.name);
        let initial_mass = (genome.modes[mode].split_mass * 0.62).clamp(0.75, 1.45);
        self.cells.push(Cell {
            id: self.next_id,
            pos: position,
            vel: [0.0; 2],
            angle,
            angular_vel: 0.0,
            mass: initial_mass,
            age: 0.0,
            age_correction: 0.0,
            mode,
            mirrored: false,
            signals: [0.0; 4],
            genome: genome.clone(),
            strain_id,
            phase,
            glow: 0.65,
            wall_glued: false,
            force_acc: [0.0; 2],
            torque_acc: 0.0,
            damp: 0.0,
            spin_acc: 0.0,
        });
        self.next_id += 1;
        true
    }

    pub fn sprinkle(&mut self, genome: &Genome, mode: usize, count: usize) -> usize {
        let mut added = 0;
        let capacity = self.substrate.cell_capacity();
        let attempts = capacity.saturating_sub(self.cells.len());
        for _ in 0..count.min(attempts) {
            let pos = self.random_position();
            added += usize::from(self.seed_with_angle(genome, mode, pos, None));
        }
        added
    }

    pub fn feed(&mut self, count: usize) {
        let remaining = self
            .substrate
            .food_capacity()
            .saturating_sub(self.food.len());
        let mut to_add = count.min(remaining);
        while to_add > 0 {
            if self.substrate.nutrient_lumpiness <= 0.01 {
                self.food_cluster = None;
            }
            if self.food_cluster.is_none() && self.random() < self.substrate.nutrient_lumpiness {
                self.food_cluster = Some(NutrientCluster {
                    center: self.random_position(),
                    remaining: self.substrate.nutrient_lump_size,
                });
            }
            let (center, clustered) = if let Some(cluster) = &mut self.food_cluster {
                let center = cluster.center;
                cluster.remaining = cluster.remaining.saturating_sub(1);
                if cluster.remaining == 0 {
                    self.food_cluster = None;
                }
                (center, true)
            } else {
                (self.random_position(), false)
            };
            self.feed_particle(center, clustered);
            to_add -= 1;
        }
    }

    /// Fills food up to `substrate.food_limit`, returning the number of added particles.
    /// Returns `None` when `food_limit == 0` (unlimited) so no unbounded allocation occurs.
    pub fn fill_food(&mut self) -> Option<usize> {
        if self.substrate.food_limit == 0 {
            return None;
        }
        let before = self.food.len();
        let remaining = self.substrate.food_limit.saturating_sub(before);
        if remaining > 0 {
            self.feed(remaining);
        }
        Some(self.food.len() - before)
    }

    fn feed_particle(&mut self, center: [f32; 2], clustered: bool) {
        let jitter_a = self.random() * TAU;
        let jitter_r = if clustered {
            self.random().sqrt() * 14.0
        } else {
            0.0
        };
        let mut pos = [
            center[0] + jitter_a.cos() * jitter_r,
            center[1] + jitter_a.sin() * jitter_r,
        ];
        let len = length(pos);
        let max_r = (self.radius() - 8.0).max(0.0);
        if len > max_r {
            pos[0] *= max_r / len;
            pos[1] *= max_r / len;
        }
        let jitter_m = 0.85 + self.random() * 0.3;
        let mass = self.substrate.nutrient_chunk_size * 0.62 * jitter_m;
        self.food.push(FoodParticle {
            pos,
            vel: [0.0; 2],
            mass,
            coating: self.substrate.nutrient_coating,
        });
    }

    pub fn pick_cell(&self, pos: [f32; 2], hit_pad: f32) -> Option<u64> {
        self.cells
            .iter()
            .filter(|c| distance(c.pos, pos) <= c.radius() + hit_pad)
            .min_by(|a, b| distance(a.pos, pos).total_cmp(&distance(b.pos, pos)))
            .map(|c| c.id)
    }

    pub fn remove_cell(&mut self, id: u64) -> bool {
        let before = self.cells.len();
        self.cells.retain(|c| c.id != id);
        if self.cells.len() < before {
            self.bonds.retain(|b| b.a != id && b.b != id);
            self.deaths += 1;
            true
        } else {
            false
        }
    }

    pub fn tweezers_pull(&mut self, id: u64, target: [f32; 2]) {
        let dish_radius = self.radius();
        if let Some(cell) = self.cells.iter_mut().find(|c| c.id == id) {
            let max_r = (dish_radius - cell.radius()).max(0.0);
            let mut t = target;
            let len = length(t);
            if len > max_r {
                t[0] *= max_r / len;
                t[1] *= max_r / len;
            }
            let delta = subtract(t, cell.pos);
            cell.pos[0] += delta[0] * 0.45;
            cell.pos[1] += delta[1] * 0.45;
            cell.vel[0] = delta[0] * 6.0;
            cell.vel[1] = delta[1] * 6.0;
            cell.wall_glued = false;
        }
    }

    pub fn boost_at(&mut self, pos: [f32; 2], radius: f32, mass: f32) -> usize {
        let mut boosted = 0;
        for cell in &mut self.cells {
            if distance(cell.pos, pos) <= cell.radius() + radius {
                cell.mass = (cell.mass + mass).min(cell.mode_ref().split_mass * 1.35 + 1.5);
                cell.glow = 1.0;
                boosted += 1;
            }
        }
        boosted
    }

    pub fn step(&mut self) {
        self.step_with_limit(self.substrate.cell_capacity());
    }

    pub(crate) fn step_with_limit(&mut self, cell_limit: usize) {
        advance_clock(&mut self.elapsed, &mut self.elapsed_correction);
        let dish_radius = self.radius();
        let food_limit = self.substrate.food_capacity();
        let cell_limit = cell_limit.min(self.substrate.cell_capacity());
        self.light_phase = (self.light_phase + self.substrate.light_rotation * DT).rem_euclid(TAU);
        let light_direction = self.light_direction();

        // 1. Food spawning
        let chunk_size = self.substrate.nutrient_chunk_size;
        let rate_scale = self.substrate.nutrient_rate / chunk_size * 9.5;
        self.food_budget += rate_scale * DT;
        let additions = self.food_budget.floor() as usize;
        self.food_budget = self.food_budget.fract();
        if additions > 0 {
            self.feed(additions);
        }

        // 2. Random contamination (optional substrate checkbox)
        if self.substrate.contamination {
            self.contam_timer += DT;
            if self.contam_timer >= 6.0 {
                self.contam_timer = 0.0;
                if self.cells.len() < cell_limit && self.random() < 0.35 {
                    let kind_pick = match (self.random() * 4.0) as usize {
                        0 => CellKind::Phagocyte,
                        1 => CellKind::Photocyte,
                        2 => CellKind::Flagellocyte,
                        _ => CellKind::Devorocyte,
                    };
                    let mut g = Genome {
                        name: format!("Wild {}", kind_pick.name()),
                        ..Default::default()
                    };
                    g.modes[0] = Mode::with_kind(kind_pick);
                    g.modes[0].daughters = [0, 0];
                    g.modes[0].split_mass = 1.65;
                    let pos = self.random_position();
                    self.seed(&g, 0, pos);
                }
            }
        }

        // 3. Update mobile food & plumes
        self.step_food_and_plumes();

        // 4. Spatial indices + Keratinocyte shielding lookup
        let cell_grid = SpatialGrid::new(&self.cells, dish_radius);
        let food_grid = SpatialGrid::from_positions(self.food.iter().map(|f| f.pos), dish_radius);
        let mut keratin_protected = vec![false; self.cells.len()];
        for (i, c) in self.cells.iter().enumerate() {
            if c.kind() == CellKind::Keratinocyte {
                keratin_protected[i] = true;
            }
        }
        if !self.bonds.is_empty() {
            let id_to_idx: HashMap<u64, usize> = self
                .cells
                .iter()
                .enumerate()
                .map(|(i, c)| (c.id, i))
                .collect();
            for bond in &self.bonds {
                if let (Some(&ia), Some(&ib)) = (id_to_idx.get(&bond.a), id_to_idx.get(&bond.b)) {
                    if self.cells[ia].kind() == CellKind::Keratinocyte {
                        keratin_protected[ib] = true;
                    }
                    if self.cells[ib].kind() == CellKind::Keratinocyte {
                        keratin_protected[ia] = true;
                    }
                }
            }
        }

        // Precompute cell positions snapshot for sensing / shading without aliasing borrows
        let snap_pos: Vec<[f32; 2]> = self.cells.iter().map(|c| c.pos).collect();
        let snap_strain: Vec<u64> = self.cells.iter().map(|c| c.strain_id).collect();
        let snap_rad: Vec<f32> = self.cells.iter().map(|c| c.radius()).collect();
        let max_radius = snap_rad.iter().copied().fold(0.0_f32, f32::max);

        // 5. Per-cell metabolism, sensing, propulsion, secretion, mitosis
        let mut children: Vec<Cell> = Vec::new();
        let mut new_bonds: Vec<Bond> = Vec::new();
        let mut splits: HashMap<u64, SplitTransfer> = HashMap::new();
        let mut new_plumes: Vec<Plume> = Vec::new();
        let mut eaten_food: Vec<usize> = Vec::new();
        let mut food_claimed = vec![false; self.food.len()];
        let mut food_pushes: Vec<(usize, [f32; 2])> = Vec::new();
        let mut cilia_cell_pushes: Vec<(usize, [f32; 2])> = Vec::new();
        let mut edge_killed: Vec<usize> = Vec::new();
        let mut signal_sources: Vec<(u64, usize, f32)> = Vec::new();

        let available = cell_limit.saturating_sub(self.cells.len());
        let salinity_mult = self.substrate.salinity_upkeep_factor();
        let max_age_sec = self.substrate.max_age_hours * SECONDS_PER_HOUR;

        for i in 0..self.cells.len() {
            let mode = self.cells[i].mode_ref().clone();
            let pos = self.cells[i].pos;
            let angle = self.cells[i].angle;
            let rad = snap_rad[i];
            let local_light = self
                .substrate
                .light_at_direction(pos, dish_radius, light_direction);
            let local_density = self.substrate.density_at(pos, dish_radius);
            let strain = snap_strain[i];

            // Photocyte shading from crowded neighbors
            let mut shade = 0.0;
            if mode.kind == CellKind::Photocyte {
                for j in cell_grid.neighbors_within(pos, rad + max_radius + 5.0) {
                    if i != j {
                        let d = distance(pos, snap_pos[j]);
                        let reach = rad + snap_rad[j] + 5.0;
                        if d < reach {
                            shade += (1.0 - d / reach)
                                * 0.22
                                * self.substrate.cell_tuning.photocyte_shading;
                        }
                    }
                }
            }

            // Sensing (Senseocyte / Stereocyte)
            let mut sensed_val = 0.0_f32;
            if matches!(mode.kind, CellKind::Senseocyte | CellKind::Stereocyte) {
                let fwd = [angle.cos(), angle.sin()];
                let right = [-fwd[1], fwd[0]];
                let stereo = mode.kind == CellKind::Stereocyte;
                let range =
                    (72.0 * self.substrate.cell_tuning.sensing_range).min(dish_radius * 2.0);
                match mode.sense_target {
                    SenseTarget::Food => {
                        let mut sum = 0.0_f32;
                        for fi in food_grid.neighbors_within(pos, range) {
                            let dvec = subtract(self.food[fi].pos, pos);
                            let d = length(dvec);
                            if d > 0.5 && d < range {
                                let w = (1.0 - d / range) * self.food[fi].mass;
                                if stereo {
                                    let side = (dvec[0] * right[0] + dvec[1] * right[1]) / d;
                                    sum += side * w * 2.2;
                                } else {
                                    sum += w * 0.45;
                                }
                            }
                        }
                        sensed_val = sum;
                    }
                    SenseTarget::Cells => {
                        let mut sum = 0.0_f32;
                        for j in cell_grid.neighbors_within(pos, range) {
                            if j != i && snap_strain[j] != strain {
                                let dvec = subtract(snap_pos[j], pos);
                                let d = length(dvec);
                                if d > 0.5 && d < range {
                                    let w = 1.0 - d / range;
                                    if stereo {
                                        let side = (dvec[0] * right[0] + dvec[1] * right[1]) / d;
                                        sum += side * w * 2.0;
                                    } else {
                                        sum += w * 0.6;
                                    }
                                }
                            }
                        }
                        sensed_val = sum;
                    }
                    SenseTarget::Light => {
                        if stereo {
                            let p_l = [pos[0] - right[0] * 18.0, pos[1] - right[1] * 18.0];
                            let p_r = [pos[0] + right[0] * 18.0, pos[1] + right[1] * 18.0];
                            let diff = self.substrate.light_at_direction(
                                p_r,
                                dish_radius,
                                light_direction,
                            ) - self.substrate.light_at_direction(
                                p_l,
                                dish_radius,
                                light_direction,
                            );
                            sensed_val = diff * 12.0;
                        } else {
                            sensed_val = local_light * 0.7;
                        }
                    }
                    SenseTarget::Wall => {
                        let dist_center = length(pos);
                        let proximity = ((dist_center / dish_radius) - 0.55).max(0.0) * 2.5;
                        if stereo && dist_center > 1.0 {
                            let out = [pos[0] / dist_center, pos[1] / dist_center];
                            let side = out[0] * right[0] + out[1] * right[1];
                            sensed_val = side * proximity * 2.0;
                        } else {
                            sensed_val = proximity;
                        }
                    }
                    SenseTarget::Scent => {
                        let mut sum = 0.0_f32;
                        for pl in &self.plumes {
                            if pl.kind == SecretionKind::Scent {
                                let dvec = subtract(pl.pos, pos);
                                let d = length(dvec);
                                if d > 0.5 && d < range + pl.radius {
                                    let w = 1.0 - d / (range + pl.radius);
                                    if stereo {
                                        let side = (dvec[0] * right[0] + dvec[1] * right[1]) / d;
                                        sum += side * w * 2.0;
                                    } else {
                                        sum += w;
                                    }
                                }
                            }
                            // Spec §14.2: the Stereocyte directional signal is mirrored by
                            // the cell's handedness (`fSqrt *= cell.y ? -1 : 1`).
                            if stereo && self.cells[i].mirrored {
                                sensed_val = -sensed_val;
                            }
                        }
                        sensed_val = sum;
                    }
                }
            }

            // Phagocyte eating (spec 12.2): transfer is rate-limited to
            // 1.0 mass/s and capped so the cell never exceeds the eating cap;
            // momentum is conserved by rescaling velocity with the mass change.
            let mut food_gain = 0.0_f32;
            if mode.kind == CellKind::Phagocyte {
                let reach =
                    (rad + 5.2 * self.substrate.cell_tuning.phagocyte_reach).min(dish_radius * 2.0);
                let eat_cap = mode.split_mass * 1.35 + 1.5;
                for fi in food_grid.neighbors_within(pos, reach) {
                    if !food_claimed[fi] && distance(self.food[fi].pos, pos) <= reach {
                        let coating = self.food[fi].coating;
                        if coating > 0.001 {
                            continue;
                        }
                        let food_mass = self.food[fi].mass;
                        let cur_mass = self.cells[i].mass;
                        let room = (eat_cap - cur_mass).max(0.0);
                        // Original rate: 1.0 unit-mass/s; display mass scale is
                        // ~5x the original (split_mass 1.8 vs eating cap 0.36).
                        let transfer = (food_mass
                            .min(room)
                            .min(5.0 * DT * self.substrate.cell_tuning.digestion))
                        .max(0.0);
                        if transfer > 0.0 {
                            let old_mass = cur_mass;
                            let new_mass = old_mass + transfer;
                            // Momentum-conserving dilution: v *= old/new.
                            let scale = old_mass / new_mass.max(1.0e-6);
                            self.cells[i].vel[0] *= scale;
                            self.cells[i].vel[1] *= scale;
                            food_gain += transfer;
                            self.food[fi].mass -= transfer;
                            if self.food[fi].mass <= 0.0 {
                                food_claimed[fi] = true;
                                eaten_food.push(fi);
                            }
                            break;
                        }
                    }
                }
            }

            // Ciliocyte tangential sweeping of nearby food & unbonded cells
            if mode.kind == CellKind::Ciliocyte {
                let sweep_r =
                    (rad + 18.0 * self.substrate.cell_tuning.cilia_reach).min(dish_radius * 2.0);
                let dir_sign = if self.cells[i].mirrored { -1.0 } else { 1.0 };
                let strength =
                    mode.swim_force * 48.0 * dir_sign * self.substrate.cell_tuning.cilia_strength;
                for fi in food_grid.neighbors_within(pos, sweep_r) {
                    let dv = subtract(self.food[fi].pos, pos);
                    let d = length(dv);
                    if d > 0.5 && d < sweep_r {
                        let t = [-dv[1] / d, dv[0] / d];
                        let falloff = 1.0 - d / sweep_r;
                        food_pushes
                            .push((fi, [t[0] * strength * falloff, t[1] * strength * falloff]));
                    }
                }
                for j in cell_grid.neighbors_within(pos, sweep_r + max_radius) {
                    if j != i {
                        let dv = subtract(snap_pos[j], pos);
                        let d = length(dv);
                        if d > 0.5 && d < sweep_r + snap_rad[j] {
                            let t = [-dv[1] / d, dv[0] / d];
                            let falloff = 1.0 - d / (sweep_r + snap_rad[j]);
                            cilia_cell_pushes.push((
                                j,
                                [
                                    t[0] * strength * 0.65 * falloff,
                                    t[1] * strength * 0.65 * falloff,
                                ],
                            ));
                        }
                    }
                }
            }

            // Toxin plume exposure
            let mut toxin_dmg = 0.0_f32;
            for pl in &self.plumes {
                if pl.kind == SecretionKind::Toxin
                    && pl.source_strain != strain
                    && distance(pl.pos, pos) < pl.radius + rad
                {
                    let shield = if keratin_protected[i] {
                        keratin_pass(0.1, self.substrate.cell_tuning.keratin_protection)
                    } else {
                        1.0
                    };
                    toxin_dmg += 0.45 * shield * DT * self.substrate.cell_tuning.toxin_damage;
                }
            }

            let brownian_x =
                (self.random() - 0.5) * 4.0 * self.substrate.cell_tuning.brownian_motion;
            let brownian_y =
                (self.random() - 0.5) * 4.0 * self.substrate.cell_tuning.brownian_motion;
            let turn_noise =
                (self.random() - 0.5) * 0.10 * self.substrate.cell_tuning.brownian_motion;
            let mut_roll = self.random();
            let elapsed = self.elapsed;
            let nitrates_enabled = self.substrate.nitrates_enabled;
            let mut nitrate_delta = 0.0_f32;
            let mut secrocyte_spawn_food = false;
            let mut secrocyte_plume = None;
            let mut mutate_last_child = false;

            let cell = &mut self.cells[i];
            // Spin accumulator reset (original d(double): `cell.i = -q*0.3`);
            // the bond pass later adds the pairwise q-difference on top.
            cell.spin_acc = -0.3 * cell.damp;
            // Fold rotational Brownian noise into the torque accumulator so it is
            // integrated (and damped) in step 13 like every other torque.
            cell.torque_acc += turn_noise * (0.7 * cell.mass * rad * rad).max(1.0e-6);
            advance_clock(&mut cell.age, &mut cell.age_correction);
            cell.glow = (cell.glow - DT * 1.4).max(0.0);

            // Basal upkeep (includes cytoskeleton cost + salinity multiplier)
            let base_upkeep = match mode.kind {
                CellKind::Lipocyte => 0.012,
                CellKind::Keratinocyte => 0.024,
                CellKind::Buoyocyte => 0.026,
                CellKind::Glueocyte => 0.030,
                CellKind::Flagellocyte => {
                    // Spec §14.1: flagellum upkeep is super-linear in the thrust
                    // gene param: fA * (0.008 + 0.0409756 * fA).
                    0.042
                        + mode.swim_force
                            * (0.008 + 0.0409756 * mode.swim_force)
                            * self.substrate.cell_tuning.flagellum_swim_upkeep
                }
                CellKind::Myocyte => 0.048,
                CellKind::Devorocyte | CellKind::Virocyte => 0.058,
                CellKind::Secrocyte => 0.045,
                CellKind::Ciliocyte => 0.045 + mode.swim_force * 0.025,
                _ => 0.036,
            };
            let cyto_upkeep = 1.0
                + (mode.cytoskeleton - 0.45).max(0.0)
                    * 0.35
                    * self.substrate.cell_tuning.cytoskeleton_upkeep;
            cell.mass -= (base_upkeep
                * cyto_upkeep
                * salinity_mult
                * self.substrate.cell_tuning.upkeep_for(mode.kind)
                * self.substrate.cell_tuning.global_upkeep)
                * DT
                + toxin_dmg;
            cell.mass += food_gain;

            // Cell-type specific energy / signals / forces
            let sig_in_val = mode
                .signal_in
                .index()
                .map(|idx| cell.signals[idx])
                .unwrap_or(0.0);

            match mode.kind {
                CellKind::Photocyte => {
                    let yield_rate = local_light * 0.34 / (1.0 + shade)
                        * self.substrate.cell_tuning.photosynthesis;
                    cell.mass += yield_rate * DT;
                }
                CellKind::Nitrocyte => {
                    // Matches the original NITROCYTE case, which only fixes the substrate
                    // nitrates; the cell itself gains no light, food, or "chemosynthesis" energy.
                    if nitrates_enabled {
                        nitrate_delta += 8.5 * DT * self.substrate.cell_tuning.nitrate_fixation;
                    }
                }
                CellKind::Lipocyte => {
                    // Lipocytes retain energy very efficiently; cap higher
                }
                CellKind::Virocyte => {
                    // Viral cells have a small light boost so free vectors survive long enough to infect
                    cell.mass +=
                        local_light * 0.08 * DT * self.substrate.cell_tuning.virocyte_energy;
                }
                CellKind::Senseocyte | CellKind::Stereocyte => {
                    if let Some(out) = mode.signal_out.index() {
                        let v =
                            (sensed_val * mode.signal_gain * self.substrate.cell_tuning.sensing)
                                .clamp(-1.0, 1.0);
                        if v != 0.0 {
                            signal_sources.push((cell.id, out, v * 5.0));
                        }
                    }
                }
                CellKind::Secrocyte => {
                    let sec_cost = self.substrate.cell_tuning.secretion_cost;
                    let has_nitrate = !nitrates_enabled || self.nitrates >= 1.5 * sec_cost;
                    if has_nitrate {
                        match mode.secretion {
                            SecretionKind::CoatingDissolver => {
                                if (elapsed * 3.0 + cell.phase).fract() < DT * 3.0 {
                                    secrocyte_plume = Some(SecretionKind::CoatingDissolver);
                                    if nitrates_enabled {
                                        nitrate_delta -= 0.4 * sec_cost;
                                    }
                                }
                            }
                            SecretionKind::Food => {
                                if cell.mass > 1.45 {
                                    cell.mass -= 0.48 * sec_cost;
                                    secrocyte_spawn_food = true;
                                    if nitrates_enabled {
                                        nitrate_delta -= 1.0 * sec_cost;
                                    }
                                }
                            }
                            SecretionKind::Scent | SecretionKind::Toxin => {
                                if cell.mass > 0.65
                                    && (elapsed * 2.5 + cell.phase).fract() < DT * 2.5
                                {
                                    cell.mass -= 0.04 * sec_cost;
                                    secrocyte_plume = Some(mode.secretion);
                                    if nitrates_enabled {
                                        nitrate_delta -= 0.5 * sec_cost;
                                    }
                                }
                            }
                        }
                    }
                }
                CellKind::Stemocyte => {
                    cell.mass +=
                        local_light * 0.10 * DT * self.substrate.cell_tuning.stemocyte_energy;
                    let triggered = if let Some(sig_idx) = mode.signal_in.index() {
                        cell.signals[sig_idx].abs() >= mode.stem_threshold
                    } else {
                        cell.age
                            >= (2.0 + mode.stem_threshold * 10.0)
                                * self.substrate.cell_tuning.stemocyte_timer
                    };
                    if triggered {
                        let target_mode = if sig_in_val < 0.0 {
                            mode.daughters[0]
                        } else {
                            mode.daughters[1]
                        };
                        cell.mode = target_mode.min(cell.genome.modes.len() - 1);
                        cell.age = 0.0;
                        cell.age_correction = 0.0;
                        cell.glow = 0.9;
                    }
                }
                _ => {}
            }

            // Propulsion & steering
            let fwd = [cell.angle.cos(), cell.angle.sin()];
            let mut accel = [brownian_x * 0.25, brownian_y * 0.25];
            if mode.kind == CellKind::Flagellocyte {
                // Signal modulates steering (differential turn) and/or thrust!
                let thrust_scale = if mode.signal_in != crate::sim::genome::SignalChannel::None {
                    cell.angular_vel += sig_in_val
                        * mode.signal_gain
                        * 14.0
                        * DT
                        * self.substrate.cell_tuning.flagellum_steering;
                    (1.0 + sig_in_val.abs() * 0.2).clamp(0.35, 1.45)
                } else {
                    1.0
                };
                let thrust = mode.swim_force
                    * 95.0
                    * thrust_scale
                    * self.substrate.cell_tuning.flagellum_thrust;
                accel[0] += fwd[0] * thrust;
                accel[1] += fwd[1] * thrust;
                cell.phase += DT * (8.0 + mode.swim_force * 14.0);
            } else if mode.kind == CellKind::Ciliocyte {
                cell.phase += DT * (6.0 + mode.swim_force * 10.0);
                // Mild tangential reaction traction
                let thrust = mode.swim_force * 16.0 * self.substrate.cell_tuning.cilia_thrust;
                accel[0] += fwd[0] * thrust;
                accel[1] += fwd[1] * thrust;
            } else {
                cell.phase += DT * 2.0;
            }

            // Gravity & Buoyancy
            if self.substrate.gravity > 0.001 {
                let cell_density = match mode.kind {
                    CellKind::Buoyocyte => mode.buoyancy_density,
                    CellKind::Lipocyte => 0.42,
                    CellKind::Keratinocyte => 0.62,
                    _ => 0.54,
                };
                // Positive y is downward; denser than medium sinks (+y), lighter rises (-y)
                let buoy_accel = (cell_density - local_density)
                    * self.substrate.gravity
                    * 240.0
                    * self.substrate.cell_tuning.buoyancy_strength;
                accel[1] += buoy_accel;
            }

            // Wall anchor for Glueocyte
            if cell.wall_glued {
                accel[0] *= 0.15;
                accel[1] *= 0.15;
                cell.vel[0] *= 0.7;
                cell.vel[1] *= 0.7;
            }

            // Propulsion forces accumulate (spec step 12: force = accel * mass);
            // velocity integration, friction clamps and position advance happen
            // in `integrate_cell_velocities` after the contacts/bonds force pass,
            // matching the original update1 order (f -> c(z,d) -> c(d)).
            cell.force_acc[0] += accel[0] * cell.mass;
            cell.force_acc[1] += accel[1] * cell.mass;

            // Boundary confinement / edge kill / Glueocyte rim stick
            let max_r = (dish_radius - rad).max(0.0);
            let dist_c = length(cell.pos);
            if dist_c > max_r && self.substrate.kill_at_edge {
                edge_killed.push(i);
            }
            cell.wall_glued = dist_c > max_r && mode.kind == CellKind::Glueocyte;

            // Spec d(int) rim: once a cell is past the rim the original applies
            // a soft spring force (quadratic in penetration depth, gene
            // softness a(6) ~ 1..2; the Mode carries no a(6) field so 1.0 is
            // used). It is a force, not a velocity clamp, so a crowded rim —
            // hundreds of cells pressed outward by division — can reach an
            // equilibrium instead of squeezing cells out of the dish.
            if dist_c > max_r && dist_c > 0.001 && !self.substrate.kill_at_edge {
                let penetration = dist_c - max_r;
                let pull = (150.0 * penetration + 40.0 * penetration * penetration).min(4000.0);
                cell.force_acc[0] -= (cell.pos[0] / dist_c) * pull * cell.mass;
                cell.force_acc[1] -= (cell.pos[1] / dist_c) * pull * cell.mass;
            }

            // Cap maximum mass (Lipocyte stores more)
            let mass_cap = if mode.kind == CellKind::Lipocyte {
                ((mode.split_mass * 1.4 + 4.0)
                    * self.substrate.cell_tuning.mass_storage
                    * self.substrate.cell_tuning.lipocyte_storage)
                    .min(100.0)
            } else {
                ((mode.split_mass * 1.25 + 2.0) * self.substrate.cell_tuning.mass_storage)
                    .min(100.0)
            };
            cell.mass = cell.mass.min(mass_cap);

            // Mitosis!
            let nitrate_cost = if nitrates_enabled {
                2.0 * self.substrate.cell_tuning.division_nitrate_cost
            } else {
                0.0
            };
            let can_divide = cell.mass >= mode.split_mass
                && cell.age > 0.5 * self.substrate.cell_tuning.division_min_age
                && children.len() < available
                && (!nitrates_enabled || self.nitrates + nitrate_delta >= nitrate_cost);

            if can_divide {
                nitrate_delta -= nitrate_cost;
                let cyto_cost =
                    (0.08 + mode.cytoskeleton * 0.08) * self.substrate.cell_tuning.division_cost;
                let usable = (cell.mass - cyto_cost).max(0.24);
                let m1 = usable * mode.split_ratio;
                let m2 = usable * (1.0 - mode.split_ratio);

                let hand = if cell.mirrored { -1.0 } else { 1.0 };
                let old_angle = cell.angle;
                let split_axis = wrap_angle(old_angle + hand * mode.split_angle);
                let axis_dir = [split_axis.cos(), split_axis.sin()];

                let d1_mode = mode.daughters[0].min(cell.genome.modes.len() - 1);
                let d2_mode = mode.daughters[1].min(cell.genome.modes.len() - 1);
                let a1 = wrap_angle(split_axis + hand * mode.child_angles[0]);
                let a2 = wrap_angle(split_axis + hand * mode.child_angles[1]);
                let mir1 = cell.mirrored ^ mode.mirror[0];
                let mir2 = cell.mirrored ^ mode.mirror[1];

                let r1 = cell.genome.modes[d1_mode].radius_for_mass(m1);
                let r2 = cell.genome.modes[d2_mode].radius_for_mass(m2);
                let gap = mode.adhesin_length * 8.5;
                // Spec 8: positional separation d8 = radius * 0.05 * 2 = r*0.1
                // along the split axis, applied equally to both daughters
                // (the original adds no velocity impulse; the push comes from
                // the fresh bond spring and overlap repulsion).
                let separation = rad * 0.1 * self.substrate.cell_tuning.division_force;
                let offset1 = separation;
                let offset2 = separation;
                let base_pos = cell.pos;
                let parent_id = cell.id;

                let mut child = cell.clone();
                // Daughter 1 replaces parent in-place
                cell.mode = d1_mode;
                cell.mass = m1;
                cell.age = 0.0;
                cell.age_correction = 0.0;
                cell.angle = a1;
                cell.mirrored = mir1;
                cell.glow = 0.5;
                cell.wall_glued = false;
                cell.pos = [
                    base_pos[0] - axis_dir[0] * offset1,
                    base_pos[1] - axis_dir[1] * offset1,
                ];
                clamp_to_dish(cell, dish_radius);

                // Daughter 2 is pushed as new child
                let child_id = self.next_id;
                self.next_id += 1;
                child.id = child_id;
                child.mode = d2_mode;
                child.mass = m2;
                child.age = 0.0;
                child.age_correction = 0.0;
                child.angle = a2;
                child.mirrored = mir2;
                child.glow = 0.5;
                child.wall_glued = false;
                child.pos = [
                    base_pos[0] + axis_dir[0] * offset2,
                    base_pos[1] + axis_dir[1] * offset2,
                ];
                clamp_to_dish(&mut child, dish_radius);
                // Momentum-conserving separation kick: impulse magnitudes are
                // mass-antiproportional (m1*dv1 = m2*dv2) so the pair's center
                // of mass stays put, while the daughters still push apart.
                let total_mass = m1 + m2;
                let kick = (r1 + r2) * 2.0 * self.substrate.cell_tuning.division_force;
                for (axis, direction) in axis_dir.iter().enumerate() {
                    cell.vel[axis] -= direction * kick * m2 / total_mass.max(1.0e-6);
                    child.vel[axis] += direction * kick * m1 / total_mass.max(1.0e-6);
                }

                let d1_max = cell.genome.modes[d1_mode].max_connections as usize;
                let d2_max = child.genome.modes[d2_mode].max_connections as usize;

                splits.insert(
                    parent_id,
                    SplitTransfer {
                        d1_id: parent_id,
                        d2_id: child_id,
                        old_angle,
                        split_axis,
                        a1,
                        a2,
                        keep: mode.keep_adhesin,
                    },
                );

                if mode.make_adhesin && d1_max > 0 && d2_max > 0 {
                    new_bonds.push(Bond {
                        a: parent_id,
                        b: child_id,
                        anchor_a: wrap_angle(split_axis - a1),
                        anchor_b: wrap_angle(split_axis + PI - a2),
                        rest_gap: gap,
                        stiffness: mode.adhesin_stiffness,
                    });
                }

                // Radiation mutations on daughter 2 (applied right after cell borrow ends)
                if self.substrate.radiation > 0.001 && mut_roll < self.substrate.radiation * 0.45 {
                    mutate_last_child = true;
                }

                children.push(child);
            }

            // Apply deferred side-effects outside cell borrow
            if mutate_last_child && let Some(last) = children.last_mut() {
                self.mutate_genome(&mut last.genome);
            }
            self.nitrates = (self.nitrates + nitrate_delta).max(0.0);
            if secrocyte_spawn_food && self.food.len() < food_limit {
                let p = [
                    pos[0] + angle.cos() * (rad + 4.0),
                    pos[1] + angle.sin() * (rad + 4.0),
                ];
                if length(p) < dish_radius - 4.0 {
                    self.food.push(FoodParticle {
                        pos: p,
                        vel: [angle.cos() * 12.0, angle.sin() * 12.0],
                        mass: 0.42,
                        coating: 0.0,
                    });
                }
            }
            if let Some(kind) = secrocyte_plume {
                let base_radius = match kind {
                    SecretionKind::CoatingDissolver => 36.0,
                    SecretionKind::Toxin => 28.0,
                    SecretionKind::Scent => 52.0,
                    SecretionKind::Food => 16.0,
                };
                new_plumes.push(Plume {
                    pos,
                    kind,
                    radius: (base_radius * self.substrate.cell_tuning.plume_radius)
                        .min(dish_radius * 2.0),
                    ttl: 2.2 * self.substrate.cell_tuning.plume_lifetime,
                    source_strain: strain,
                });
            }
        }

        for (fi, push) in food_pushes {
            if fi < self.food.len() {
                self.food[fi].vel[0] += push[0] * DT;
                self.food[fi].vel[1] += push[1] * DT;
                self.food[fi].pos[0] += push[0] * DT * 0.25;
                self.food[fi].pos[1] += push[1] * DT * 0.25;
                let max_r = (dish_radius - 3.0).max(0.0);
                let distance = length(self.food[fi].pos);
                if distance > max_r {
                    self.food[fi].pos[0] *= max_r / distance;
                    self.food[fi].pos[1] *= max_r / distance;
                }
            }
        }
        // Remove eaten particles after cilia impulses so pushed particles keep their identity.
        // Sorted descending by index so each swap_remove stays within the shrinking vector.
        eaten_food.sort_unstable();
        for fi in eaten_food.into_iter().rev() {
            self.food.swap_remove(fi);
        }
        for (ci, push) in cilia_cell_pushes {
            if ci < self.cells.len() {
                self.cells[ci].vel[0] += push[0] * DT;
                self.cells[ci].vel[1] += push[1] * DT;
            }
        }

        // Transfer existing adhesin bonds across splits according to keep_adhesin!
        if !splits.is_empty() {
            self.bonds.retain_mut(|bond| {
                let mut keep_bond = true;
                if let Some(st) = splits.get(&bond.a) {
                    let world_dir = st.old_angle + bond.anchor_a;
                    let on_d2 = (world_dir - st.split_axis).cos() >= 0.0;
                    if on_d2 {
                        if st.keep[1] {
                            bond.a = st.d2_id;
                            bond.anchor_a = wrap_angle(world_dir - st.a2);
                        } else {
                            keep_bond = false;
                        }
                    } else if st.keep[0] {
                        bond.a = st.d1_id;
                        bond.anchor_a = wrap_angle(world_dir - st.a1);
                    } else {
                        keep_bond = false;
                    }
                }
                if keep_bond && let Some(st) = splits.get(&bond.b) {
                    let world_dir = st.old_angle + bond.anchor_b;
                    let on_d2 = (world_dir - st.split_axis).cos() >= 0.0;
                    if on_d2 {
                        if st.keep[1] {
                            bond.b = st.d2_id;
                            bond.anchor_b = wrap_angle(world_dir - st.a2);
                        } else {
                            keep_bond = false;
                        }
                    } else if st.keep[0] {
                        bond.b = st.d1_id;
                        bond.anchor_b = wrap_angle(world_dir - st.a1);
                    } else {
                        keep_bond = false;
                    }
                }
                keep_bond && bond.a != bond.b
            });
        }

        // Edge kills
        if !edge_killed.is_empty() {
            edge_killed.sort_unstable();
            edge_killed.dedup();
            for idx in edge_killed.into_iter().rev() {
                if idx < self.cells.len() {
                    self.cells[idx].mass = -1.0;
                }
            }
        }

        self.births += children.len() as u64;
        self.cells.extend(children);
        self.bonds.extend(new_bonds);
        let plume_capacity = 160_usize.saturating_sub(self.plumes.len());
        self.plumes
            .extend(new_plumes.into_iter().take(plume_capacity));

        // 6. Contacts + Bonds (force accumulators, spec step 12)
        self.resolve_contacts();
        self.resolve_bonds();
        // 6b. Spec step 13: clamp/damp velocities and integrate (replaces the
        // legacy in-loop friction pass so order matches PHYSICS_SPEC 1.3).
        self.integrate_cell_velocities();
        self.step_signals(&signal_sources);

        // 7. Death check (starvation or aging)
        let aging = self.substrate.cell_aging;
        let min_mass = 0.08 * self.substrate.cell_tuning.starvation_mass;
        let before = self.cells.len();
        self.cells
            .retain(|cell| cell.mass > min_mass && (!aging || cell.age < max_age_sec));
        self.deaths += (before - self.cells.len()) as u64;
        if before != self.cells.len() && !self.bonds.is_empty() {
            let alive: HashSet<u64> = self.cells.iter().map(|c| c.id).collect();
            self.bonds
                .retain(|b| alive.contains(&b.a) && alive.contains(&b.b));
        }
    }

    // The existing generators specify concentration targets; 5 * target balances the decay.
    fn step_signals(&mut self, sensor_sources: &[(u64, usize, f32)]) {
        if sensor_sources.is_empty()
            && !self.cells.iter().any(|cell| {
                cell.kind() == CellKind::Neurocyte || cell.signals.iter().any(|&s| s != 0.0)
            })
        {
            return;
        }
        let decay_rate = 5.0 * self.substrate.cell_tuning.signal_decay;
        let diffusion_rate = 5.0 * self.substrate.cell_tuning.signal_diffusion;
        let indices: HashMap<u64, usize> = if self.bonds.is_empty() && sensor_sources.is_empty() {
            HashMap::new()
        } else {
            self.cells
                .iter()
                .enumerate()
                .map(|(i, c)| (c.id, i))
                .collect()
        };
        let edges: Vec<[usize; 2]> = self
            .bonds
            .iter()
            .filter_map(|bond| {
                let a = indices[&bond.a];
                let b = indices[&bond.b];
                (self.cells[a].kind() != CellKind::Lipocyte
                    && self.cells[b].kind() != CellKind::Lipocyte)
                    .then_some([a, b])
            })
            .collect();
        let mut production = vec![[0.0; 4]; self.cells.len()];
        for &(id, channel, rate) in sensor_sources {
            let i = indices[&id];
            if matches!(
                self.cells[i].kind(),
                CellKind::Senseocyte | CellKind::Stereocyte
            ) {
                production[i][channel] = rate;
            }
        }
        let mut current: Vec<[f32; 4]> = self.cells.iter().map(|cell| cell.signals).collect();
        let mut next = vec![[0.0; 4]; self.cells.len()];
        let dt = DT / 4.0;
        for _ in 0..4 {
            for (i, cell) in self.cells.iter().enumerate() {
                let mode = cell.mode_ref();
                if mode.kind == CellKind::Neurocyte {
                    production[i] = [0.0; 4];
                    if let Some(out) = mode.signal_out.index() {
                        let input = mode
                            .signal_in
                            .index()
                            .map(|ch| current[i][ch])
                            .unwrap_or(0.0);
                        production[i][out] =
                            neural_target(mode, input, self.elapsed, cell.phase) * 5.0;
                    }
                }
                for ch in 0..4 {
                    next[i][ch] =
                        current[i][ch] + (production[i][ch] - decay_rate * current[i][ch]) * dt;
                }
            }
            for &[a, b] in &edges {
                for ch in 0..4 {
                    let flow = diffusion_rate * (current[b][ch] - current[a][ch]) * dt;
                    next[a][ch] += flow;
                    next[b][ch] -= flow;
                }
            }
            for signals in &mut next {
                for signal in signals {
                    *signal = signal.clamp(-1.0, 1.0);
                }
            }
            std::mem::swap(&mut current, &mut next);
        }
        for (cell, signals) in self.cells.iter_mut().zip(current) {
            cell.signals = signals;
        }
    }

    fn step_food_and_plumes(&mut self) {
        let dish_radius = self.radius();
        // Plumes dissolve food coating and decay
        for pl in &mut self.plumes {
            pl.ttl -= DT;
        }
        self.plumes.retain(|p| p.ttl > 0.0);

        let dissolvers: Vec<([f32; 2], f32)> = self
            .plumes
            .iter()
            .filter(|p| p.kind == SecretionKind::CoatingDissolver)
            .map(|p| (p.pos, p.radius))
            .collect();

        let mobile = self.substrate.mobile_food;
        let grav = self.substrate.gravity;
        let visc = (-self.substrate.viscosity * 1.6 * DT).exp();
        let t = self.elapsed;
        let lipase = self.substrate.cell_tuning.lipase_strength;
        for f in &mut self.food {
            if f.coating > 0.0 && !dissolvers.is_empty() {
                for &(p, r) in &dissolvers {
                    if distance(f.pos, p) < r {
                        f.coating = (f.coating - 1.2 * DT * lipase).max(0.0);
                    }
                }
            }
            if mobile {
                let swirl_x = ((f.pos[1] * 0.025 + t * 0.6).sin()) * 22.0;
                let swirl_y = ((f.pos[0] * 0.025 - t * 0.5).cos()) * 22.0;
                f.vel[0] += swirl_x * DT;
                f.vel[1] += swirl_y * DT;
                if grav > 0.001 {
                    f.vel[1] += grav * 26.0 * DT;
                }
                f.vel[0] *= visc;
                f.vel[1] *= visc;
                f.pos[0] += f.vel[0] * DT;
                f.pos[1] += f.vel[1] * DT;
                let dist = length(f.pos);
                let max_r = (dish_radius - 3.0).max(0.0);
                if dist > max_r {
                    f.pos[0] *= max_r / dist;
                    f.pos[1] *= max_r / dist;
                    f.vel[0] *= -0.4;
                    f.vel[1] *= -0.4;
                }
            } else {
                f.vel = [0.0; 2];
            }
        }
    }

    fn mutate_genome(&mut self, genome: &mut Genome) {
        let mode_count = genome.modes.len();
        let idx = (self.random() * mode_count as f32) as usize % mode_count;
        let m = &mut genome.modes[idx];
        if self.substrate.point_mutations_only {
            match (self.random() * 6.0) as usize {
                0 => m.split_mass = (m.split_mass + (self.random() - 0.5) * 0.35).clamp(0.9, 4.2),
                1 => m.split_angle = wrap_angle(m.split_angle + (self.random() - 0.5) * 0.4),
                2 => {
                    m.child_angles[0] = wrap_angle(m.child_angles[0] + (self.random() - 0.5) * 0.4)
                }
                3 => {
                    m.nutrient_priority =
                        (m.nutrient_priority + (self.random() - 0.5) * 0.5).clamp(0.2, 8.0)
                }
                4 => m.swim_force = (m.swim_force + (self.random() - 0.5) * 0.25).clamp(0.0, 1.0),
                _ => {
                    let ch = (self.random() * 3.0) as usize % 3;
                    m.color[ch] = (m.color[ch] + (self.random() - 0.5) * 0.25).clamp(0.1, 1.0);
                }
            }
        } else {
            let pick = (self.random() * 8.0) as usize;
            match pick {
                0 => {
                    let k =
                        (self.random() * CellKind::ALL.len() as f32) as usize % CellKind::ALL.len();
                    m.kind = CellKind::ALL[k];
                    m.color = m.kind.default_rgb();
                }
                1 => m.make_adhesin = !m.make_adhesin,
                2 => m.daughters[0] = (self.random() * mode_count as f32) as usize % mode_count,
                3 => m.daughters[1] = (self.random() * mode_count as f32) as usize % mode_count,
                4 => m.split_mass = (m.split_mass + (self.random() - 0.5) * 0.6).clamp(0.9, 4.2),
                5 => m.split_angle = (self.random() - 0.5) * TAU,
                6 => m.buoyancy_density = self.random(),
                _ => m.swim_force = self.random(),
            }
        }
    }

    pub fn resolve_contacts(&mut self) {
        let dish_radius = self.radius();
        let grid = SpatialGrid::new(&self.cells, dish_radius);
        let max_radius = self.cells.iter().map(Cell::radius).fold(0.0_f32, f32::max);
        let id_to_idx: HashMap<u64, usize> = self
            .cells
            .iter()
            .enumerate()
            .filter(|_| !self.bonds.is_empty())
            .map(|(i, c)| (c.id, i))
            .collect();
        let mut bond_counts: HashMap<u64, usize> = HashMap::new();
        let mut existing: HashSet<(u64, u64)> = HashSet::new();
        let mut keratin_protected = vec![false; self.cells.len()];
        for (i, c) in self.cells.iter().enumerate() {
            if c.kind() == CellKind::Keratinocyte {
                keratin_protected[i] = true;
            }
        }
        for b in &self.bonds {
            *bond_counts.entry(b.a).or_default() += 1;
            *bond_counts.entry(b.b).or_default() += 1;
            existing.insert((b.a.min(b.b), b.a.max(b.b)));
            if let (Some(&ia), Some(&ib)) = (id_to_idx.get(&b.a), id_to_idx.get(&b.b)) {
                if self.cells[ia].kind() == CellKind::Keratinocyte {
                    keratin_protected[ib] = true;
                }
                if self.cells[ib].kind() == CellKind::Keratinocyte {
                    keratin_protected[ia] = true;
                }
            }
        }

        let mut glue_bonds = Vec::new();
        for i in 0..self.cells.len() {
            for j in grid.neighbors_within(self.cells[i].pos, self.cells[i].radius() + max_radius) {
                if j <= i {
                    continue;
                }
                let infect_roll =
                    self.random() < (0.08 * self.substrate.cell_tuning.infection_chance).min(1.0);
                let prot_a = keratin_protected[i];
                let prot_b = keratin_protected[j];
                let (left, right) = self.cells.split_at_mut(j);
                let a = &mut left[i];
                let b = &mut right[0];
                let delta = subtract(b.pos, a.pos);
                let dist = length(delta);
                let contact = a.radius() + b.radius();
                if dist < contact {
                    let normal = if dist > 0.0001 {
                        [delta[0] / dist, delta[1] / dist]
                    } else {
                        [1.0, 0.0]
                    };
                    // Lighter cells are displaced more during compression.
                    let wa = b.mass / (a.mass + b.mass).max(0.0001);
                    let wb = a.mass / (a.mass + b.mass).max(0.0001);
                    let overlap = (contact - dist) * 0.85;
                    a.pos[0] -= normal[0] * overlap * wa;
                    a.pos[1] -= normal[1] * overlap * wa;
                    b.pos[0] += normal[0] * overlap * wb;
                    b.pos[1] += normal[1] * overlap * wb;

                    let (ka, kb) = (a.kind(), b.kind());

                    // Devorocyte predation (Keratinocyte protects self AND bonded neighbors!)
                    if ka == CellKind::Devorocyte && kb != CellKind::Devorocyte {
                        predate(
                            a,
                            b,
                            prot_b,
                            self.substrate.cell_tuning.predation,
                            self.substrate.cell_tuning.predation_efficiency,
                            self.substrate.cell_tuning.keratin_protection,
                        );
                    } else if kb == CellKind::Devorocyte && ka != CellKind::Devorocyte {
                        predate(
                            b,
                            a,
                            prot_a,
                            self.substrate.cell_tuning.predation,
                            self.substrate.cell_tuning.predation_efficiency,
                            self.substrate.cell_tuning.keratin_protection,
                        );
                    }

                    // Virocyte genome injection
                    if infect_roll {
                        let infect_cost = 0.08 * self.substrate.cell_tuning.infection_cost;
                        if ka == CellKind::Virocyte
                            && kb != CellKind::Virocyte
                            && !prot_b
                            && a.strain_id != b.strain_id
                        {
                            b.genome = a.genome.clone();
                            b.strain_id = a.strain_id;
                            b.mode = a.genome.initial_mode;
                            b.glow = 1.0;
                            a.mass = (a.mass - infect_cost).max(0.1);
                        } else if kb == CellKind::Virocyte
                            && ka != CellKind::Virocyte
                            && !prot_a
                            && a.strain_id != b.strain_id
                        {
                            a.genome = b.genome.clone();
                            a.strain_id = b.strain_id;
                            a.mode = b.genome.initial_mode;
                            a.glow = 1.0;
                            b.mass = (b.mass - infect_cost).max(0.1);
                        }
                    }

                    // Glueocyte spontaneous adhesion on touch
                    if ka == CellKind::Glueocyte || kb == CellKind::Glueocyte {
                        let key = (a.id.min(b.id), a.id.max(b.id));
                        let ca_n = bond_counts.get(&a.id).copied().unwrap_or(0);
                        let cb_n = bond_counts.get(&b.id).copied().unwrap_or(0);
                        let max_a = a.mode_ref().max_connections as usize;
                        let max_b = b.mode_ref().max_connections as usize;
                        if ca_n < max_a && cb_n < max_b && existing.insert(key) {
                            *bond_counts.entry(a.id).or_default() += 1;
                            *bond_counts.entry(b.id).or_default() += 1;
                            let theta = delta[1].atan2(delta[0]);
                            glue_bonds.push(Bond {
                                a: a.id,
                                b: b.id,
                                anchor_a: wrap_angle(theta - a.angle),
                                anchor_b: wrap_angle(theta + PI - b.angle),
                                rest_gap: 0.5,
                                stiffness: (0.45 * self.substrate.cell_tuning.glue_stiffness)
                                    .min(1.0),
                            });
                        }
                    }

                    clamp_to_dish(a, dish_radius);
                    clamp_to_dish(b, dish_radius);
                }
            }
        }
        self.bonds.extend(glue_bonds);
    }

    pub fn resolve_bonds(&mut self) {
        if self.bonds.is_empty() {
            return;
        }
        let dish_radius = self.radius();
        let indices: HashMap<u64, usize> = self
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id, i))
            .collect();
        let mut bond_counts: HashMap<u64, usize> = HashMap::new();
        for bond in &self.bonds {
            *bond_counts.entry(bond.a).or_default() += 1;
            *bond_counts.entry(bond.b).or_default() += 1;
        }

        self.bonds.retain(|bond| {
            let (Some(&i0), Some(&j0)) = (indices.get(&bond.a), indices.get(&bond.b)) else {
                return false;
            };
            if i0 == j0 {
                return false;
            }
            let swapped = i0 > j0;
            let (i, j) = if swapped { (j0, i0) } else { (i0, j0) };
            let (anchor_i, anchor_j) = if swapped {
                (bond.anchor_b, bond.anchor_a)
            } else {
                (bond.anchor_a, bond.anchor_b)
            };

            let (left, right) = self.cells.split_at_mut(j);
            let a = &mut left[i];
            let b = &mut right[0];
            let wa = b.mass / (a.mass + b.mass).max(0.0001);
            let wb = a.mass / (a.mass + b.mass).max(0.0001);
            let ma = a.mode_ref().clone();
            let mb = b.mode_ref().clone();

            let delta = subtract(b.pos, a.pos);
            let dist = length(delta).max(0.001);
            let ra = a.radius();
            let rb = b.radius();

            // Myocyte contraction & bending from signal channel
            let mut contract = 0.0_f32;
            let mut bend_a = 0.0_f32;
            let mut bend_b = 0.0_f32;
            let muscle_freq = 3.5 * self.substrate.cell_tuning.muscle_frequency;
            if ma.kind == CellKind::Myocyte {
                let s = ma
                    .signal_in
                    .index()
                    .map(|idx| a.signals[idx])
                    .unwrap_or_else(|| (self.elapsed * muscle_freq + a.phase).sin());
                contract += s * ma.signal_gain * 3.0 * self.substrate.cell_tuning.muscle_strength;
                bend_a = s * ma.signal_gain * 0.45 * self.substrate.cell_tuning.muscle_strength;
            }
            if mb.kind == CellKind::Myocyte {
                let s = mb
                    .signal_in
                    .index()
                    .map(|idx| b.signals[idx])
                    .unwrap_or_else(|| (self.elapsed * muscle_freq + b.phase).sin());
                contract += s * mb.signal_gain * 3.0 * self.substrate.cell_tuning.muscle_strength;
                bend_b = s * mb.signal_gain * 0.45 * self.substrate.cell_tuning.muscle_strength;
            }

            // 1. Adhesin spring force law (original Link, PHYSICS_SPEC 11.2),
            // computed in the original's unit scale and converted back.
            // reducedMass = 25*w1*w2/(w1+w2); perBond splits by bond count;
            // stretchGain = 1 + 2*|d|^2/0.0036; adhesinFac = 30*Cell.a/(Cell.a+2*link.l).
            // Anchors ride the membrane at the bond angle in the cell's own frame
            // (dCos5/dSin3 = cos(angle + link.c)), so a spinning cell swings its
            // anchors and over-stretched bonds snap instead of pumping capped
            // torques into the pair forever.
            let n_bonds_a = bond_counts.get(&a.id).copied().unwrap_or(1).max(1) as f32;
            let n_bonds_b = bond_counts.get(&b.id).copied().unwrap_or(1).max(1) as f32;
            let d31 = (25.0 * a.mass * b.mass) / (a.mass + b.mass).max(1.0e-6);
            let d32 = if n_bonds_a > n_bonds_b {
                d31 / n_bonds_a
            } else {
                d31 / n_bonds_b
            };
            let link_l = ma.adhesin_length.max(mb.adhesin_length) / UNIT_SCALE;
            let cell_a = 0.013416408; // Cell.a = sqrt(1.8e-4)
            let d_min = ra.min(rb) / UNIT_SCALE;
            let d_max = ra.max(rb) / UNIT_SCALE;
            // Myocyte contraction shortens the anchor rest offset (spec 11.2:
            // d16 += cos^2 * r * aa); extension lengthens it.
            let d4 = ((d_min * 0.4) + contract * d_min).clamp(0.0, d_min);
            let ext_a = (ra / UNIT_SCALE - d4).max(0.0) + link_l;
            let ext_b = (rb / UNIT_SCALE - d4).max(0.0) + link_l;
            let head_a = a.angle + anchor_i + bend_a;
            let head_b = b.angle + anchor_j + bend_b;
            let ca = [head_a.cos() * ext_a, head_a.sin() * ext_a];
            let cb = [head_b.cos() * ext_b, head_b.sin() * ext_b];
            let pa = [a.pos[0] / UNIT_SCALE, a.pos[1] / UNIT_SCALE];
            let pb = [b.pos[0] / UNIT_SCALE, b.pos[1] / UNIT_SCALE];
            let d33 = (pb[0] + cb[0]) - (pa[0] + ca[0]);
            let d34 = (pb[1] + cb[1]) - (pa[1] + ca[1]);
            // Original break rule: snap when the anchor separation exceeds
            // 2x membrane radius (dMax1 + dMax1 in the decompiled bond pass).
            // This includes rest-length allowance so healthy contact bonds
            // survive while deep interpenetration breaks instead of whipping
            // the colony apart.
            let break_len = 2.0 * d_max * self.substrate.cell_tuning.bond_break_stretch;
            if d33 * d33 + d34 * d34 > break_len * break_len {
                return false;
            }
            let d35 = 1.0 + (2.0 * (d33 * d33 + d34 * d34)) / 0.0036;
            let d36 = (30.0 * cell_a) / (cell_a + link_l * 2.0);
            // Anchor velocities include the angular cross term (spec 11.2).
            let va = [
                (a.vel[0] / UNIT_SCALE) + a.angular_vel * -ca[1],
                (a.vel[1] / UNIT_SCALE) + a.angular_vel * ca[0],
            ];
            let vb = [
                (b.vel[0] / UNIT_SCALE) + b.angular_vel * -cb[1],
                (b.vel[1] / UNIT_SCALE) + b.angular_vel * cb[0],
            ];
            let stiff = self.substrate.cell_tuning.bond_stiffness;
            let fx = ((vb[0] - va[0]) * d32 + d33 * d35 * d36) * UNIT_SCALE * stiff;
            let fy = ((vb[1] - va[1]) * d32 + d34 * d35 * d36) * UNIT_SCALE * stiff;
            // Stability clamp: the raw law can spike when anchors collide; cap
            // the impulse so a single bond never exceeds a fraction of the mass.
            let cap = 240.0;
            let fmag = length([fx, fy]);
            let scale = if fmag > cap { cap / fmag } else { 1.0 };
            let fx = fx * scale;
            let fy = fy * scale;
            // Accumulate as force (accel * mass); step 13 integrates with dt.
            a.force_acc[0] += fx;
            a.force_acc[1] += fy;
            b.force_acc[0] -= fx;
            b.force_acc[1] -= fy;
            // Torque about each center via anchor offsets (spec 11.2 cross
            // terms): the original is `cell.j += (-d37)*(d40 - cell.c) +
            // (d39 - cell.b)*d38` — a 2D cross product r x F with r the
            // midpoint-to-center offset. Using fy in the rx slot pumped
            // sustained spin into bonded pairs (v0.7.1 playtest bug).
            let mx = 0.5 * ((a.pos[0] + ca[0] * UNIT_SCALE) + (b.pos[0] + cb[0] * UNIT_SCALE));
            let my = 0.5 * ((a.pos[1] + ca[1] * UNIT_SCALE) + (b.pos[1] + cb[1] * UNIT_SCALE));
            a.torque_acc += (mx - a.pos[0]) * fy - (my - a.pos[1]) * fx;
            b.torque_acc += (mx - b.pos[0]) * (-fy) - (my - b.pos[1]) * (-fx);
            // Spin-state exchange (original d(int): `cell.i += d5; cell4.i -= d5`
            // with d5 the q-difference `(-cell.q) + cell4.q`): bonded pairs
            // equalize their damping state.
            let dq = b.damp - a.damp;
            a.spin_acc += dq;
            b.spin_acc -= dq;

            // 2. Angular spring (bending stiffness that preserves organism geometry!)
            if bond.stiffness > 0.01 && self.substrate.cell_tuning.bond_stiffness > 0.0 {
                let dir = [delta[0] / dist, delta[1] / dist];
                let theta_ab = delta[1].atan2(delta[0]);
                let theta_ba = wrap_angle(theta_ab + PI);
                let want_ab = a.angle + anchor_i + bend_a;
                let want_ba = b.angle + anchor_j + bend_b;
                let err_a = wrap_angle(theta_ab - want_ab);
                let err_b = wrap_angle(theta_ba - want_ba);
                let k_ang = ((0.06 + bond.stiffness * 0.36)
                    * self.substrate.cell_tuning.bond_stiffness)
                    .min(2.5);

                a.angle = wrap_angle(a.angle + err_a * k_ang * 0.38);
                b.angle = wrap_angle(b.angle + err_b * k_ang * 0.38);

                let tang = [-dir[1], dir[0]];
                let shift = ((err_a + err_b) * 0.5 * k_ang * 0.12 * dist).clamp(-2.5, 2.5);
                let shift_a = shift * 2.0 * wa;
                let shift_b = shift * 2.0 * wb;
                a.pos[0] += tang[0] * shift_a;
                a.pos[1] += tang[1] * shift_a;
                b.pos[0] -= tang[0] * shift_b;
                b.pos[1] -= tang[1] * shift_b;
            }

            // 3. Priority-weighted nutrient transport across adhesin
            let eff_prio = |c: &Cell, m: &Mode| -> f32 {
                let mut p = m.nutrient_priority;
                if m.prioritize && c.mass < 0.52 {
                    p += (0.52 - c.mass) * 6.5;
                }
                p.max(0.05)
            };
            let pa = eff_prio(a, &ma);
            let pb = eff_prio(b, &mb);
            let rate = if ma.kind == CellKind::Lipocyte || mb.kind == CellKind::Lipocyte {
                0.85 * self.substrate.cell_tuning.lipocyte_transfer
                    * self.substrate.cell_tuning.nutrient_transfer
            } else {
                0.50 * self.substrate.cell_tuning.nutrient_transfer
            };
            let raw_flow = (a.mass * pb - b.mass * pa) * rate * DT;
            let flow = raw_flow.clamp(-b.mass * 0.25, a.mass * 0.25);
            a.mass -= flow;
            b.mass += flow;

            clamp_to_dish(a, dish_radius);
            clamp_to_dish(b, dish_radius);
            true
        });
    }

    /// Original step 13 (`c(d)` per PHYSICS_SPEC section 1.3): integrate force
    /// accumulators into velocity with the damping state (`cell.q`), the
    /// Coulomb-style stop caps (d18/d19) and viscosity drag, then advance
    /// position and angle. Radii/velocities stay in display units; the original's
    /// unit-scale constants are folded via UNIT_SCALE where noted.
    pub(crate) fn integrate_cell_velocities(&mut self) {
        let dt = DT;
        let dish_radius = self.radius();
        // env.m (dynamic friction) gates the stop caps d16/d17 in the
        // original step 13 — not the fluid viscosity, which only feeds the
        // free-body drag term above.
        let dyn_fric = self.substrate.dynamic_friction;
        for cell in self.cells.iter_mut() {
            let mass = cell.mass.max(1.0e-6);
            let rad = cell.radius();
            let d5 = 0.7 * mass * rad * rad; // moment of inertia (display units)
            let d6 = cell.force_acc[0] / mass * dt;
            let d7 = cell.force_acc[1] / mass * dt;
            let d8 = (cell.torque_acc * dt) / d5.max(1.0e-12);

            // Damping state (original step 13): q += i*dt*10 with i reset to
            // -0.3*q and bond q-differences added in the bond pass; then
            // d9 = clamp(1 - 3q, 0, 4) and d10 = mass * d9. Feeding raw
            // angular velocity here instead drove d10 negative under sustained
            // spin, which made the velocity clamp amplify motion (playtest
            // v0.7.1 bug: ultra-fast spinning tore adhesin bonds apart).
            cell.damp += cell.spin_acc * dt * 10.0;
            let d9 = (1.0 - cell.damp * 3.0).clamp(0.0, 4.0);
            let d10 = mass * d9;

            let d12 = cell.vel[0] + d6;
            let d13 = cell.vel[1] + d7;
            let d14 = cell.angular_vel + d8;
            let speed_sq = d12 * d12 + d13 * d13;
            let speed = speed_sq.sqrt();

            // Spin-coupled drag caps (original d2/d3/d16..d19), gated by
            // env.m (dynamic friction). While not spinning the original keeps
            // d2 = 1, d3 = 0, so the linear cap still applies via d9.
            let (d2, d3) = if d14 != 0.0 && rad > 0.0 {
                let d_abs = speed / (rad * d14.abs());
                let d15 = d_abs * d_abs;
                let mut d2 = (0.1 * d_abs + d15) / ((0.1 * d_abs + d15) + 0.15);
                let mut d3 = (1.0 - (d15 + d_abs) / ((d_abs + d15) + 5.0)) * 0.65;
                if d2.is_nan() || d3.is_nan() {
                    d2 = 1.0;
                    d3 = 0.0;
                }
                (d2, d3)
            } else {
                (1.0, 0.0)
            };
            let d16 = d2 * dyn_fric * d10;
            let d17 = d3 * dyn_fric * mass;
            let d18 = (d16 / mass) * dt;
            // d19 divides by the moment of inertia in the ORIGINAL's unit
            // scale (0.7*m*r_unit^2), not display units: using the display
            // radius (258x larger) made angular friction ~66000x too weak,
            // so residual spin never decayed (v0.7.2 playtest: cells kept
            // spinning). Mass cancels, leaving d3*env.m/(0.7*r_unit^2)*dt.
            let d5_unit = 0.7 * mass * (rad / UNIT_SCALE).powi(2);
            let d19 = (d17 / d5_unit.max(1.0e-12)) * dt;

            if speed_sq <= d18 * d18 {
                cell.vel = [0.0; 2];
            } else if speed > 0.0 {
                let f = d18 / speed;
                cell.vel = [d12 - d12 * f, d13 - d13 * f];
            }
            cell.angular_vel = if d14.abs() <= d19 {
                0.0
            } else {
                d14 - cell.angular_vel.signum() * d19
            };

            // Linear viscous drag on the cell body (spec section 4 with env.g = 1):
            // v' = v - 0.2 * v * dt, applied before integration like the food path.
            cell.vel[0] -= 0.2 * cell.vel[0] * dt;
            cell.vel[1] -= 0.2 * cell.vel[1] * dt;

            cell.pos[0] += cell.vel[0] * dt;
            cell.pos[1] += cell.vel[1] * dt;
            cell.angle = wrap_angle(cell.angle + cell.angular_vel * dt);

            // Dish-rim safety clamp: the quadratic rim force applied in the
            // metabolic pass keeps normal penetration small; this guarantees a
            // cell center can never render outside the dish and cancels any
            // outward radial velocity at the boundary so the spring can pull
            // the cell back. Kill-at-edge keeps a hard clamp to max_r.
            let max_r = (dish_radius - rad).max(0.0);
            let dist_c = length(cell.pos);
            if dist_c > dish_radius && dist_c > 0.001 {
                if self.substrate.kill_at_edge {
                    let s = max_r / dist_c;
                    cell.pos[0] *= s;
                    cell.pos[1] *= s;
                } else {
                    let s = dish_radius / dist_c;
                    cell.pos[0] *= s;
                    cell.pos[1] *= s;
                    let nx = cell.pos[0] / dish_radius;
                    let ny = cell.pos[1] / dish_radius;
                    let radial = cell.vel[0] * nx + cell.vel[1] * ny;
                    if radial > 0.0 {
                        cell.vel[0] -= nx * radial;
                        cell.vel[1] -= ny * radial;
                    }
                }
            }

            cell.force_acc = [0.0; 2];
            cell.torque_acc = 0.0;
        }
    }
}

fn neural_target(mode: &Mode, input: f32, elapsed: f32, phase: f32) -> f32 {
    match mode.neuro_mode {
        NeuroMode::Steady => (0.65 * mode.signal_gain).clamp(-1.0, 1.0),
        NeuroMode::Oscillator => {
            let frequency = 1.2 + mode.signal_gain.abs() * 1.4;
            (elapsed * frequency + phase).sin()
        }
        NeuroMode::Amplifier => (input * mode.signal_gain * 1.5).clamp(-1.0, 1.0),
        NeuroMode::Inverter => (-input * mode.signal_gain).clamp(-1.0, 1.0),
    }
}

struct SplitTransfer {
    d1_id: u64,
    d2_id: u64,
    old_angle: f32,
    split_axis: f32,
    a1: f32,
    a2: f32,
    keep: [bool; 2],
}

fn keratin_pass(base_pass: f32, protection: f32) -> f32 {
    if protection == 1.0 {
        base_pass
    } else if protection < 1.0 {
        1.0 - (1.0 - base_pass) * protection
    } else {
        base_pass / protection
    }
}

fn predate(
    predator: &mut Cell,
    prey: &mut Cell,
    prey_protected: bool,
    strength: f32,
    efficiency: f32,
    keratin_protection: f32,
) {
    let mult = if prey_protected {
        keratin_pass(0.05, keratin_protection)
    } else {
        1.0
    };
    let amount = (DT * 1.65 * mult * strength).min((prey.mass - 0.05).max(0.0));
    prey.mass -= amount;
    predator.mass += amount * 0.80 * efficiency;
}

fn clamp_to_dish(cell: &mut Cell, dish_radius: f32) {
    let max_r = (dish_radius - cell.radius()).max(0.0);
    let dist = length(cell.pos);
    if dist > max_r {
        cell.pos[0] *= max_r / dist;
        cell.pos[1] *= max_r / dist;
    }
}

fn advance_clock(value: &mut f32, correction: &mut f32) {
    // Retain sub-ULP increments when a long-running clock outgrows a single timestep.
    let increment = DT - *correction;
    let next = *value + increment;
    *correction = (next - *value) - increment;
    *value = next;
}

pub fn wrap_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

pub fn subtract(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn length(a: [f32; 2]) -> f32 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    length(subtract(a, b))
}

fn hash_genome_name(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

const GRID_WIDTH: usize = 26;
struct SpatialGrid {
    offsets: [usize; GRID_WIDTH * GRID_WIDTH + 1],
    indices: Vec<usize>,
    radius: f32,
}

impl SpatialGrid {
    fn new(cells: &[Cell], radius: f32) -> Self {
        Self::from_positions(cells.iter().map(|c| c.pos), radius)
    }

    fn from_positions(positions: impl Iterator<Item = [f32; 2]> + Clone, radius: f32) -> Self {
        let mut offsets = [0; GRID_WIDTH * GRID_WIDTH + 1];
        for pos in positions.clone() {
            let (x, y) = Self::coords(pos, radius);
            offsets[y * GRID_WIDTH + x + 1] += 1;
        }
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        let mut heads = offsets;
        let mut indices = vec![0; offsets[GRID_WIDTH * GRID_WIDTH]];
        for (i, pos) in positions.enumerate() {
            let (x, y) = Self::coords(pos, radius);
            let bucket = y * GRID_WIDTH + x;
            indices[heads[bucket]] = i;
            heads[bucket] += 1;
        }
        Self {
            offsets,
            indices,
            radius,
        }
    }

    fn coords(pos: [f32; 2], radius: f32) -> (usize, usize) {
        let axis = |v: f32| {
            (((v + radius) / (radius * 2.0 / GRID_WIDTH as f32)).floor() as isize)
                .clamp(0, GRID_WIDTH as isize - 1) as usize
        };
        (axis(pos[0]), axis(pos[1]))
    }

    fn neighbors_within(&self, pos: [f32; 2], radius: f32) -> impl Iterator<Item = usize> + '_ {
        let ((x0, y0), (x1, y1)) = (
            Self::coords([pos[0] - radius, pos[1] - radius], self.radius),
            Self::coords([pos[0] + radius, pos[1] + radius], self.radius),
        );
        (y0..=y1).flat_map(move |row| {
            let start = self.offsets[row * GRID_WIDTH + x0];
            let end = self.offsets[row * GRID_WIDTH + x1 + 1];
            self.indices[start..end].iter().copied()
        })
    }
}
