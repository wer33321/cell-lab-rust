use crate::sim::challenges::Challenge;
use crate::sim::genome::{CellKind, Genome};
use crate::sim::world::{World, length};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const EXPERIMENT_VERSION: u32 = 5;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Experiment {
    pub version: u32,
    pub genome: Genome,
    pub world: World,
}

impl Experiment {
    pub fn new(genome: Genome, world: World) -> Self {
        Self {
            version: EXPERIMENT_VERSION,
            genome,
            world,
        }
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let experiment: Self =
            serde_json::from_str(json).map_err(|e| format!("Invalid experiment: {e}"))?;
        experiment.validate()?;
        Ok(experiment)
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        #[derive(Serialize)]
        struct CurrentExperiment<'a> {
            version: u32,
            genome: &'a Genome,
            world: &'a World,
        }
        serde_json::to_string_pretty(&CurrentExperiment {
            version: EXPERIMENT_VERSION,
            genome: &self.genome,
            world: &self.world,
        })
        .map_err(|e| format!("Cannot encode experiment: {e}"))
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(1..=EXPERIMENT_VERSION).contains(&self.version) {
            return Err("Unsupported experiment version".into());
        }
        let world = &self.world;
        if !self.genome.is_valid()
            || !world.substrate.is_valid()
            || !world.elapsed.is_finite()
            || world.elapsed < 0.0
            || !world.elapsed_correction.is_finite()
            || world.elapsed_correction.abs() > world.elapsed * f32::EPSILON + crate::sim::world::DT
            || !world.light_phase.is_finite()
            || !(0.0..std::f32::consts::TAU).contains(&world.light_phase)
            || !world.food_budget.is_finite()
            || !(0.0..=1.0).contains(&world.food_budget)
            || !world.nitrates.is_finite()
            || world.nitrates < 0.0
            || world.rng == 0
            || world.next_id == u64::MAX
            || world.bonds.len() > world.cells.len().saturating_mul(20)
            || world.food_cluster.as_ref().is_some_and(|cluster| {
                cluster.center.iter().any(|v| !v.is_finite())
                    || length(cluster.center) > world.radius()
                    || cluster.remaining == 0
            })
        {
            return Err("Experiment contains invalid genome or substrate values".into());
        }
        let mut ids = HashSet::new();
        for cell in &world.cells {
            if cell.mode >= cell.genome.modes.len()
                || !cell.genome.is_valid()
                || !cell.mass.is_finite()
                || !(0.0..=100.0).contains(&cell.mass)
                || !cell.age.is_finite()
                || cell.age < 0.0
                || !cell.age_correction.is_finite()
                || cell.age_correction.abs() > cell.age * f32::EPSILON + crate::sim::world::DT
                || !cell.angle.is_finite()
                || !cell.angular_vel.is_finite()
                || cell.vel.iter().any(|v| !v.is_finite())
                || !cell.pos.iter().all(|p| p.is_finite())
                || length(cell.pos) > world.radius() + 1.0
                || cell.signals.iter().any(|s| !s.is_finite())
                || cell.id == 0
                || cell.id >= world.next_id
                || !ids.insert(cell.id)
            {
                return Err("Experiment contains invalid cell state".into());
            }
        }
        if world.food.iter().any(|f| {
            !f.pos.iter().all(|v| v.is_finite())
                || !f.vel.iter().all(|v| v.is_finite())
                || !f.mass.is_finite()
                || f.mass <= 0.0
                || !f.coating.is_finite()
                || length(f.pos) > world.radius() + 1.0
        }) || world
            .bonds
            .iter()
            .any(|b| b.a == b.b || !ids.contains(&b.a) || !ids.contains(&b.b))
        {
            return Err("Experiment contains invalid food particles or adhesin bonds".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct PlateSummary {
    pub path: PathBuf,
    pub name: String,
    pub cell_count: usize,
    pub age_hours: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub completed_challenges: Vec<String>,
    #[serde(default = "default_true")]
    pub sandbox_unlock_all: bool,
    #[serde(default)]
    pub gene_bank: Vec<Genome>,
}

fn default_true() -> bool {
    true
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            completed_challenges: Vec::new(),
            sandbox_unlock_all: true,
            gene_bank: Vec::new(),
        }
    }
}

impl Profile {
    pub fn is_completed(&self, challenge: Challenge) -> bool {
        self.completed_challenges
            .iter()
            .any(|id| id == challenge.id())
    }

    pub fn mark_completed(&mut self, challenge: Challenge) {
        if !self.is_completed(challenge) {
            self.completed_challenges.push(challenge.id().into());
        }
    }

    pub fn is_kind_unlocked(&self, kind: CellKind, in_challenge: bool) -> bool {
        if !in_challenge && self.sandbox_unlock_all {
            return true;
        }
        if kind.starter_unlocked() {
            return true;
        }
        for c in Challenge::ALL {
            if self.is_completed(c) && c.unlocks().contains(&kind) {
                return true;
            }
        }
        false
    }

    pub fn unlocked_count(&self) -> usize {
        CellKind::ALL
            .iter()
            .filter(|k| self.is_kind_unlocked(**k, true))
            .count()
    }

    pub fn save_genome(&mut self, genome: Genome) {
        if let Some(existing) = self.gene_bank.iter_mut().find(|g| g.name == genome.name) {
            *existing = genome;
        } else {
            self.gene_bank.push(genome);
        }
    }

    pub fn delete_genome(&mut self, index: usize) {
        if index < self.gene_bank.len() {
            self.gene_bank.remove(index);
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("CellLabRust")
}

pub fn plates_dir() -> PathBuf {
    data_dir().join("plates")
}

pub fn profile_path() -> PathBuf {
    data_dir().join("profile.json")
}

pub fn load_profile(path: &Path) -> Profile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Profile>(&s).ok())
        .map(|mut p| {
            p.gene_bank.retain(Genome::is_valid);
            p
        })
        .unwrap_or_default()
}

pub fn save_profile(path: &Path, profile: &Profile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| format!("Cannot serialize profile: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Cannot save profile: {e}"))
}

pub fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        "plate".into()
    } else {
        trimmed.chars().take(60).collect()
    }
}

pub fn save_plate_to(path: &Path, experiment: &Experiment) -> Result<(), String> {
    let json = experiment.to_json()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create save folder: {e}"))?;
    }
    std::fs::write(path, json).map_err(|e| format!("Cannot write plate: {e}"))
}

pub fn load_plate_from(path: &Path) -> Result<Experiment, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Cannot read plate: {e}"))?;
    Experiment::from_json(&text)
}

pub fn list_saved_plates(dir: &Path) -> Vec<PlateSummary> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(exp) = load_plate_from(&path) {
            out.push(PlateSummary {
                path,
                name: exp.world.substrate.name.clone(),
                cell_count: exp.world.cells.len(),
                age_hours: exp.world.age_hours(),
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}
