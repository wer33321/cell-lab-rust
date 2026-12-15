//! US-005: structured testing interface for the Rust simulation.
//!
//! Exposes the same conceptual information the original-game instrumentation
//! does (see `us004-runner/VARIABLES.md`): substrate variables under their
//! ORIGINAL slider/checkbox names, per-cell entity diagnostics matching the
//! original info-tool readout, and deterministic entity operations.
//!
//! Deliberately additive: this module reads simulation state through public
//! fields/methods and never alters simulation behaviour.
//!
//! Quick start (Rust):
//! ```
//! use cell_lab_rust::sim::testing::LabSession;
//! # fn demo() -> Result<(), Box<dyn std::error::Error>> {
//! let mut session = LabSession::new();
//! session.set_variable("salinity", 0.6)?;
//! let id = session.spawn_cell("phagocyte", [0.0, 0.0], None)?;
//! session.step_ticks(60);
//! let _snapshot = session.sample();
//! let _readout = session.inspect_cell(id, None);
//! # Ok(())
//! # }
//! ```
//!
//! Headless CLI (same session object): `cargo run -- --test-cli <cmd> ...`
//! See `us004-runner/RUST-INTERFACE.md` for the command reference and the
//! documented differences vs the original-game interface.

use super::genome::{CellKind, Genome};
use super::substrate::Substrate;
use super::world::{Cell, World};

/// Original-game slider names mapped onto Rust `Substrate` fields.
///
/// Laws match the original's `onProgressChanged` (o.txt L131-225); the Rust
/// game stores the same physical values. `max_age_hours` is Rust-only (no
/// original counterpart — documented in GAPS.md of us004-runner).
const SLIDERS: [(&str, &str, f32, f32); 17] = [
    ("radiation", "radiation", 0.0, 0.09),
    ("viscosity", "viscosity", 0.2, 3.0),
    ("dynamic_friction", "dynamic_friction", 0.0, 1.0),
    ("static_friction", "static_friction", 0.0, 1.0),
    ("nutrient_rate", "nutrient_rate", 0.0, 3.0),
    ("nutrient_chunk_size", "nutrient_chunk_size", 0.0216, 1.152),
    ("nutrient_lumpiness", "nutrient_lumpiness", 0.0, 1.0),
    ("nutrient_lump_size", "nutrient_lump_size", 1.0, 1000.0),
    ("nutrient_coating", "nutrient_coating", 0.0, 1.0),
    ("salinity", "salinity", 0.0, 1.0),
    ("light_amount", "light_amount", 0.0, 2.0),
    ("light_range", "light_range", 0.0, 1.0),
    ("light_rotation", "light_rotation", 0.0, 1.0),
    ("gravity", "gravity", 0.0, 1.0),
    // density/gradient: Rust-native laws (original displays -3.3..3.3 and a
    // descending 0..-2 gradient; documented in RUST-INTERFACE.md).
    ("density", "density", -3.3, 3.3),
    ("density_gradient", "density_gradient", 0.0, 1.0),
    ("max_age_hours", "max_age_hours", 1.0, 48.0),
];

/// Parse a `CellKind` from its display name (case-insensitive).
pub fn parse_kind(name: &str) -> Result<CellKind, String> {
    CellKind::ALL
        .iter()
        .find(|k| k.name().eq_ignore_ascii_case(name))
        .copied()
        .ok_or_else(|| format!("unknown cell kind {name:?}"))
}

/// Set a substrate slider by original name. Errors on unknown names and
/// out-of-range values (range checked against the ORIGINAL slider laws).
pub fn set_slider(substrate: &mut Substrate, name: &str, value: f32) -> Result<(), String> {
    let (lo, hi) = SLIDERS
        .iter()
        .find(|(orig, _, _, _)| *orig == name)
        .map(|(_, _, lo, hi)| (*lo, *hi))
        .ok_or_else(|| format!("unknown slider {name:?}"))?;
    if !value.is_finite() || value < lo || value > hi {
        return Err(format!("{name} {value} outside [{lo}, {hi}]"));
    }
    match name {
        "radiation" => substrate.radiation = value,
        "viscosity" => substrate.viscosity = value,
        "dynamic_friction" => substrate.dynamic_friction = value,
        "static_friction" => substrate.static_friction = value,
        "nutrient_rate" => substrate.nutrient_rate = value,
        "nutrient_chunk_size" => substrate.nutrient_chunk_size = value,
        "nutrient_lumpiness" => substrate.nutrient_lumpiness = value,
        // Quantized: the original law p*0.19+0.01 is a continuous float, so
        // a fractional request snaps to the nearest integer lump count; the
        // readback converts back through the same quantization.
        "nutrient_lump_size" => substrate.nutrient_lump_size = (value.round() as usize).max(1),
        "nutrient_coating" => substrate.nutrient_coating = value,
        "salinity" => substrate.salinity = value,
        "light_amount" => substrate.light_amount = value,
        "light_range" => substrate.light_range = value,
        "light_rotation" => substrate.light_rotation = value,
        "gravity" => substrate.gravity = value,
        "density" => substrate.density = value,
        "density_gradient" => substrate.density_gradient = value,
        "max_age_hours" => substrate.max_age_hours = value,
        _ => unreachable!(),
    }
    if !substrate.is_valid() {
        return Err(format!("{name}={value} leaves the substrate invalid"));
    }
    Ok(())
}

/// Read back a substrate slider by original name.
pub fn get_slider(substrate: &Substrate, name: &str) -> Result<f32, String> {
    match name {
        "radiation" => Ok(substrate.radiation),
        "viscosity" => Ok(substrate.viscosity),
        "dynamic_friction" => Ok(substrate.dynamic_friction),
        "static_friction" => Ok(substrate.static_friction),
        "nutrient_rate" => Ok(substrate.nutrient_rate),
        "nutrient_chunk_size" => Ok(substrate.nutrient_chunk_size),
        "nutrient_lumpiness" => Ok(substrate.nutrient_lumpiness),
        "nutrient_lump_size" => Ok(substrate.nutrient_lump_size as f32),
        "nutrient_coating" => Ok(substrate.nutrient_coating),
        "salinity" => Ok(substrate.salinity),
        "light_amount" => Ok(substrate.light_amount),
        "light_range" => Ok(substrate.light_range),
        "light_rotation" => Ok(substrate.light_rotation),
        "gravity" => Ok(substrate.gravity),
        "density" => Ok(substrate.density),
        "density_gradient" => Ok(substrate.density_gradient),
        "max_age_hours" => Ok(substrate.max_age_hours),
        _ => Err(format!("unknown slider {name:?}")),
    }
}

/// Toggle an original-named checkbox on the substrate.
pub fn set_checkbox(substrate: &mut Substrate, name: &str) -> Result<bool, String> {
    let next = match name {
        "contamination" => !substrate.contamination,
        "kill_at_edge" => !substrate.kill_at_edge,
        "point_mutations_only" => !substrate.point_mutations_only,
        "cell_aging" => !substrate.cell_aging,
        "mobile_food" => !substrate.mobile_food,
        "nitrates_enabled" => !substrate.nitrates_enabled,
        _ => return Err(format!("unknown checkbox {name:?}")),
    };
    match name {
        "contamination" => substrate.contamination = next,
        "kill_at_edge" => substrate.kill_at_edge = next,
        "point_mutations_only" => substrate.point_mutations_only = next,
        "cell_aging" => substrate.cell_aging = next,
        "mobile_food" => substrate.mobile_food = next,
        "nitrates_enabled" => substrate.nitrates_enabled = next,
        _ => unreachable!(),
    }
    Ok(next)
}

/// One structured state sample: the same aggregates the original's
/// sample-info overlay exposes (`Substrate age / Number of cells /
/// Amount of food`) plus the counters the original stats logger records.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Sample {
    pub t_wall: f64,
    pub sim_seconds: f32,
    pub age_hours: f32,
    pub cells: usize,
    pub food_particles: usize,
    pub food_mass: f32,
    pub bonds: usize,
    pub nitrates: f32,
    pub births: u64,
    pub deaths: u64,
    pub light_direction: [f32; 2],
}

/// Per-cell diagnostics mirroring the original info-tool readout concepts
/// (p.txt `a(CellWorld, int)`).
///
/// NOTE ON UNITS: the original overlay converts to display units (mass =
/// `cell.w*10` "ng", diameter = `cell.d*1000` "μm"). The Rust simulation
/// uses its own abstract world units, so `mass` and `radius` are reported
/// raw here — they are the same *concepts* but not numerically calibrated
/// to the original's display scale. Age is converted to hours via the same
/// `SECONDS_PER_HOUR` the sim uses internally. See RUST-INTERFACE.md.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct CellReadout {
    pub id: u64,
    pub kind: String,
    pub strain_id: u64,
    pub age_hours: f32,
    /// Raw sim mass (original displays mass*10 as "ng").
    pub mass: f32,
    /// Raw sim radius in world units (DISH_RADIUS is 260; original displays
    /// diameter*1000 as "μm"). Not the same scale as the original overlay.
    pub radius: f32,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub angle: f32,
    pub angular_velocity: f32,
    pub mode: usize,
    pub mirrored: bool,
    /// Signal levels S1-S4 (original `cell.U[i]`, clamped to +/-1).
    pub signals: [f32; 4],
    pub color_rgb: [f32; 3],
    pub genes: serde_json::Value,
}

/// A controllable session over the Rust simulation with original-named
/// variables. Owns the world; every operation is deterministic when a
/// fixed genome and position are given (the sim itself is seeded).
#[derive(Clone, Debug)]
pub struct LabSession {
    pub world: World,
    started: std::time::Instant,
}

impl LabSession {
    /// Fresh session on a clean default substrate (no entities, no food):
    /// a reproducible blank baseline for experiments.
    pub fn new() -> Self {
        Self {
            world: World::empty(),
            started: std::time::Instant::now(),
        }
    }

    /// Fresh session from a specific substrate (reproducible initial state,
    /// AC 4): applies the substrate, empties entities, resets counters.
    pub fn from_substrate(substrate: Substrate) -> Self {
        Self {
            world: World::from_substrate(substrate),
            started: std::time::Instant::now(),
        }
    }

    /// Reset to a blank plate (the original's "New Plate" quick sandbox
    /// with all sliders at default). Deterministic entities: none.
    pub fn reset(&mut self) {
        self.world = World::empty();
        self.started = std::time::Instant::now();
    }

    /// Apply a controlled substrate configuration (AC 3): validates, then
    /// replaces the substrate in place. Returns the original error text.
    pub fn apply_substrate(&mut self, substrate: &Substrate) -> Result<(), String> {
        self.world.apply_substrate(substrate.clone())
    }

    // ------------------------------------------------------------- variables

    /// Set a substrate slider by original name (see `set_slider`).
    pub fn set_variable(&mut self, name: &str, value: f32) -> Result<(), String> {
        set_slider(&mut self.world.substrate, name, value)
    }

    /// Read a substrate slider by original name.
    pub fn get_variable(&self, name: &str) -> Result<f32, String> {
        get_slider(&self.world.substrate, name)
    }

    /// Toggle a substrate checkbox by original name; returns the new state.
    pub fn toggle_variable(&mut self, name: &str) -> Result<bool, String> {
        set_checkbox(&mut self.world.substrate, name)
    }

    /// Set the dish's radius-scale (original quick-sandbox `radius` extra).
    pub fn set_dish_radius(&mut self, radius: f32) -> Result<(), String> {
        if !(radius.is_finite()) || radius <= 0.0 {
            return Err(format!("dish radius {radius} invalid"));
        }
        self.world.substrate.dish_diameter = radius * super::world::DISH_RADIUS * 2.0;
        if !self.world.substrate.is_valid() {
            return Err("invalid dish radius".into());
        }
        Ok(())
    }

    /// Advance the simulation by `ticks` fixed steps (AC 7).
    pub fn step_ticks(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.world.step();
        }
    }

    // -------------------------------------------------------------- entities

    /// Spawn a cell of the given kind at `position`. `angle` defaults to
    /// random. Returns the new cell id (AC 3, original synthesizer tool).
    pub fn spawn_cell(
        &mut self,
        kind: &str,
        position: [f32; 2],
        angle: Option<f32>,
    ) -> Result<u64, String> {
        let cell_kind = parse_kind(kind)?;
        let mut genome = Genome::blank();
        genome.name = format!("{kind}");
        genome.modes[0] = super::genome::Mode::with_kind(cell_kind);
        genome.initial_mode = 0;
        let before = self.world.next_id;
        if !self.world.seed_with_angle(&genome, 0, position, angle) {
            return Err(format!(
                "spawn rejected for kind {kind} (cell limit or outside dish)"
            ));
        }
        // seed() only validates; find the fresh id (ids are sequential).
        let id = self
            .world
            .cells
            .last()
            .map(|c| c.id)
            .unwrap_or(before);
        Ok(id)
    }

    /// Remove a cell by id (original Cell removal tool).
    pub fn remove_cell(&mut self, id: u64) -> Result<(), String> {
        if self.world.remove_cell(id) {
            Ok(())
        } else {
            Err(format!("no cell with id {id}"))
        }
    }

    /// Direct field-level cell modification by id (the write path the future
    /// algorithm needs — mass, position, velocity, mode, signals, genome
    /// modes). Only listed fields are touched; everything else is left to
    /// the simulation. This is an explicit experiment control, i.e. the
    /// instrumented change, not an invalidating optimisation.
    pub fn modify_cell(
        &mut self,
        id: u64,
        mass: Option<f32>,
        position: Option<[f32; 2]>,
        velocity: Option<[f32; 2]>,
        mode: Option<usize>,
        signals: Option<[f32; 4]>,
    ) -> Result<(), String> {
        let limit = self.world.radius() - 2.0;
        let cell = self
            .world
            .cells
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("no cell with id {id}"))?;
        if let Some(m) = mass {
            if !m.is_finite() || m < 0.0 {
                return Err(format!("mass {m} invalid"));
            }
            cell.mass = m;
        }
        if let Some(p) = position {
            if super::world::length(p) > limit {
                return Err("position outside dish".into());
            }
            cell.pos = p;
        }
        if let Some(v) = velocity {
            cell.vel = v;
        }
        if let Some(mode) = mode {
            if mode >= cell.genome.modes.len().max(1) {
                return Err(format!("mode {mode} beyond genome modes"));
            }
            cell.mode = mode;
        }
        if let Some(s) = signals {
            cell.signals = s.map(|v| v.clamp(-1.0, 1.0));
        }
        Ok(())
    }

    // --------------------------------------------------------------- readout

    /// Structured aggregate sample (AC 5): same concepts as the original's
    /// per-tick sample-info overlay, plus logger counters.
    pub fn sample(&self) -> Sample {
        let w = &self.world;
        Sample {
            t_wall: self.started.elapsed().as_secs_f64(),
            sim_seconds: w.elapsed,
            age_hours: w.age_hours(),
            cells: w.cells.len(),
            food_particles: w.food.len(),
            food_mass: w.total_food_mass(),
            bonds: w.bonds.len(),
            nitrates: w.nitrates,
            births: w.births,
            deaths: w.deaths,
            light_direction: w.light_direction(),
        }
    }

    /// Per-cell info-tool readout (AC 6). Tapping semantics equivalent:
    /// `position` picks the nearest cell within a hit pad (the original's
    /// hit test uses the same idea, CellWorld `a(double,double)`), or an
    /// explicit `id` selects directly.
    pub fn inspect_cell(&self, id_or_none: u64, position: Option<[f32; 2]>) -> CellReadout {
        let cell = if let Some(pos) = position {
            let id = self.world.pick_cell(pos, 30.0);
            self.world
                .cells
                .iter()
                .find(|c| Some(c.id) == id)
        } else {
            self.world.cells.iter().find(|c| c.id == id_or_none)
        };
        cell.map(readout_of).unwrap_or_else(|| empty_readout(id_or_none))
    }

    /// Readouts for every living cell (future per-cell variable algorithm
    /// will iterate this; ids stay stable across samples).
    pub fn inspect_all(&self) -> Vec<CellReadout> {
        self.world.cells.iter().map(readout_of).collect()
    }
}

fn readout_of(cell: &Cell) -> CellReadout {
    CellReadout {
        id: cell.id,
        kind: cell.kind().name().to_string(),
        strain_id: cell.strain_id,
        age_hours: cell.age / super::world::SECONDS_PER_HOUR,
        mass: cell.mass,
        radius: cell.radius(),
        position: cell.pos,
        velocity: cell.vel,
        angle: cell.angle,
        angular_velocity: cell.angular_vel,
        mode: cell.mode + 1, // original overlay shows D+1 (M1..)
        mirrored: cell.mirrored,
        signals: cell.signals.map(|v| v.clamp(-1.0, 1.0)),
        color_rgb: cell.color_rgb(),
        genes: serde_json::to_value(&cell.genome).unwrap_or_default(),
    }
}

fn empty_readout(id: u64) -> CellReadout {
    CellReadout {
        id,
        kind: String::new(),
        strain_id: 0,
        age_hours: 0.0,
        mass: 0.0,
        radius: 0.0,
        position: [0.0; 2],
        velocity: [0.0; 2],
        angle: 0.0,
        angular_velocity: 0.0,
        mode: 0,
        mirrored: false,
        signals: [0.0; 4],
        color_rgb: [0.0, 0.0, 0.0],
        genes: serde_json::Value::Null,
    }
}

impl Default for LabSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_roundtrip_uses_original_names() {
        let mut session = LabSession::new();
        session.set_variable("salinity", 0.6).unwrap();
        assert!((session.get_variable("salinity").unwrap() - 0.6).abs() < 1e-6);
        session.set_variable("density_gradient", 0.8).unwrap();
        assert!(session.set_variable("salinity", 2.0).is_err());
        assert!(session.set_variable("nope", 0.0).is_err());
        // cell_aging defaults true; toggling flips it off
        assert!(!session.toggle_variable("cell_aging").unwrap());
    }

    #[test]
    fn spawn_modify_inspect_are_deterministic_and_id_stable() {
        let mut session = LabSession::new();
        let id = session.spawn_cell("phagocyte", [0.0, 0.0], Some(0.0)).unwrap();
        session.modify_cell(id, Some(2.0), None, None, None, None).unwrap();
        let readout = session.inspect_cell(id, None);
        assert_eq!(readout.id, id);
        assert_eq!(readout.kind, "Phagocyte");
        assert!((readout.mass - 2.0).abs() < 1e-4); // raw sim mass
        assert!(readout.radius > 0.0);
        let picked = session.inspect_cell(0, Some([0.0, 0.0]));
        assert_eq!(picked.id, id); // position-based pick finds the cell
        assert!(session.remove_cell(id).is_ok());
        assert!(session.remove_cell(id).is_err());
    }

    #[test]
    fn sample_counters_track_the_world() {
        let mut session = LabSession::new();
        let before = session.sample();
        assert_eq!(before.food_particles, 0);
        assert_eq!(before.cells, 0);
        session.spawn_cell("phagocyte", [0.0, 0.0], Some(0.0)).unwrap();
        session.world.feed(10);
        session.step_ticks(120);
        let after = session.sample();
        assert!(after.food_particles > 0);
        assert!(after.sim_seconds > before.sim_seconds);
        assert!((after.age_hours * 30.0 - after.sim_seconds).abs() < 1e-3);
    }
}