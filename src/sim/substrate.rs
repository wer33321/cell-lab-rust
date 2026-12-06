use crate::sim::genome::CellKind;
use crate::sim::world::{CELL_LIMIT, DISH_RADIUS, FOOD_LIMIT};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_CELL_TUNING: f32 = 1000.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CellTuning {
    pub upkeep: BTreeMap<CellKind, f32>,
    pub global_upkeep: f32,
    pub division_force: f32,
    pub division_cost: f32,
    pub division_min_age: f32,
    pub division_nitrate_cost: f32,
    pub cytoskeleton_upkeep: f32,
    pub mass_storage: f32,
    pub lipocyte_storage: f32,
    pub starvation_mass: f32,
    pub brownian_motion: f32,
    pub photosynthesis: f32,
    pub photocyte_shading: f32,
    pub digestion: f32,
    pub phagocyte_reach: f32,
    pub flagellum_thrust: f32,
    pub flagellum_steering: f32,
    pub flagellum_swim_upkeep: f32,
    pub cilia_strength: f32,
    pub cilia_thrust: f32,
    pub cilia_reach: f32,
    pub buoyancy_strength: f32,
    pub predation: f32,
    pub predation_efficiency: f32,
    pub keratin_protection: f32,
    pub infection_chance: f32,
    pub infection_cost: f32,
    pub virocyte_energy: f32,
    pub nitrate_fixation: f32,
    pub nitrocyte_energy: f32,
    pub sensing: f32,
    pub sensing_range: f32,
    pub signal_decay: f32,
    pub signal_diffusion: f32,
    pub muscle_strength: f32,
    pub muscle_frequency: f32,
    pub bond_stiffness: f32,
    pub bond_break_stretch: f32,
    pub nutrient_transfer: f32,
    pub lipocyte_transfer: f32,
    pub glue_stiffness: f32,
    pub toxin_damage: f32,
    pub lipase_strength: f32,
    pub secretion_cost: f32,
    pub plume_radius: f32,
    pub plume_lifetime: f32,
    pub stemocyte_energy: f32,
    pub stemocyte_timer: f32,
}

impl Default for CellTuning {
    fn default() -> Self {
        Self {
            upkeep: BTreeMap::new(),
            global_upkeep: 1.0,
            division_force: 1.0,
            division_cost: 1.0,
            division_min_age: 1.0,
            division_nitrate_cost: 1.0,
            cytoskeleton_upkeep: 1.0,
            mass_storage: 1.0,
            lipocyte_storage: 1.0,
            starvation_mass: 1.0,
            brownian_motion: 1.0,
            photosynthesis: 1.0,
            photocyte_shading: 1.0,
            digestion: 1.0,
            phagocyte_reach: 1.0,
            flagellum_thrust: 1.0,
            flagellum_steering: 1.0,
            flagellum_swim_upkeep: 1.0,
            cilia_strength: 1.0,
            cilia_thrust: 1.0,
            cilia_reach: 1.0,
            buoyancy_strength: 1.0,
            predation: 1.0,
            predation_efficiency: 1.0,
            keratin_protection: 1.0,
            infection_chance: 1.0,
            infection_cost: 1.0,
            virocyte_energy: 1.0,
            nitrate_fixation: 1.0,
            nitrocyte_energy: 1.0,
            sensing: 1.0,
            sensing_range: 1.0,
            signal_decay: 1.0,
            signal_diffusion: 1.0,
            muscle_strength: 1.0,
            muscle_frequency: 1.0,
            bond_stiffness: 1.0,
            bond_break_stretch: 1.0,
            nutrient_transfer: 1.0,
            lipocyte_transfer: 1.0,
            glue_stiffness: 1.0,
            toxin_damage: 1.0,
            lipase_strength: 1.0,
            secretion_cost: 1.0,
            plume_radius: 1.0,
            plume_lifetime: 1.0,
            stemocyte_energy: 1.0,
            stemocyte_timer: 1.0,
        }
    }
}

impl CellTuning {
    pub fn upkeep_for(&self, kind: CellKind) -> f32 {
        self.upkeep.get(&kind).copied().unwrap_or(1.0)
    }

    pub fn is_valid(&self) -> bool {
        let valid = |v: f32| v.is_finite() && (0.0..=MAX_CELL_TUNING).contains(&v);
        self.upkeep.values().copied().all(valid)
            && [
                self.global_upkeep,
                self.division_force,
                self.division_cost,
                self.division_min_age,
                self.division_nitrate_cost,
                self.cytoskeleton_upkeep,
                self.mass_storage,
                self.lipocyte_storage,
                self.starvation_mass,
                self.brownian_motion,
                self.photosynthesis,
                self.photocyte_shading,
                self.digestion,
                self.phagocyte_reach,
                self.flagellum_thrust,
                self.flagellum_steering,
                self.flagellum_swim_upkeep,
                self.cilia_strength,
                self.cilia_thrust,
                self.cilia_reach,
                self.buoyancy_strength,
                self.predation,
                self.predation_efficiency,
                self.keratin_protection,
                self.infection_chance,
                self.infection_cost,
                self.virocyte_energy,
                self.nitrate_fixation,
                self.nitrocyte_energy,
                self.sensing,
                self.sensing_range,
                self.signal_decay,
                self.signal_diffusion,
                self.muscle_strength,
                self.muscle_frequency,
                self.bond_stiffness,
                self.bond_break_stretch,
                self.nutrient_transfer,
                self.lipocyte_transfer,
                self.glue_stiffness,
                self.toxin_damage,
                self.lipase_strength,
                self.secretion_cost,
                self.plume_radius,
                self.plume_lifetime,
                self.stemocyte_energy,
                self.stemocyte_timer,
            ]
            .into_iter()
            .all(valid)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicsModel {
    // Missing metadata in older saves must not opt into new dynamics.
    #[default]
    LegacyV03,
    Calibrated,
}

impl PhysicsModel {
    pub const ALL: [Self; 2] = [Self::LegacyV03, Self::Calibrated];

    pub fn label(self) -> &'static str {
        match self {
            Self::LegacyV03 => "Legacy v0.3",
            Self::Calibrated => "Calibrated",
        }
    }

    pub fn is_legacy(self) -> bool {
        self == Self::LegacyV03
    }
}

fn default_true() -> bool {
    true
}
fn default_viscosity() -> f32 {
    1.0
}
fn default_dyn_friction() -> f32 {
    0.15
}
fn default_stat_friction() -> f32 {
    0.05
}
fn default_nutrient_rate() -> f32 {
    1.0
}
fn default_chunk_size() -> f32 {
    0.65
}
fn default_lumpiness() -> f32 {
    0.2
}
fn default_lump_size() -> usize {
    4
}
fn default_salinity() -> f32 {
    0.5
}
fn default_light_amount() -> f32 {
    1.0
}
fn default_light_range() -> f32 {
    1.0
}
fn default_density() -> f32 {
    0.5
}
fn default_max_age_hours() -> f32 {
    8.0
}
fn default_initial_nitrates() -> f32 {
    120.0
}
fn default_name() -> String {
    "New Plate".into()
}
fn default_cell_limit() -> usize {
    CELL_LIMIT
}
fn default_food_limit() -> usize {
    FOOD_LIMIT
}
fn default_dish_diameter() -> f32 {
    DISH_RADIUS * 2.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Substrate {
    #[serde(default)]
    pub physics_model: PhysicsModel,
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default)]
    pub contamination: bool,
    #[serde(default)]
    pub kill_at_edge: bool,
    #[serde(default = "default_true")]
    pub point_mutations_only: bool,
    #[serde(default = "default_true")]
    pub cell_aging: bool,
    #[serde(default)]
    pub mobile_food: bool,
    #[serde(default)]
    pub nitrates_enabled: bool,
    #[serde(default, alias = "mutation")]
    pub radiation: f32,
    #[serde(default = "default_viscosity")]
    pub viscosity: f32,
    #[serde(default = "default_dyn_friction")]
    pub dynamic_friction: f32,
    #[serde(default = "default_stat_friction")]
    pub static_friction: f32,
    #[serde(default = "default_nutrient_rate", alias = "nutrients")]
    pub nutrient_rate: f32,
    #[serde(default = "default_chunk_size")]
    pub nutrient_chunk_size: f32,
    #[serde(default = "default_lumpiness")]
    pub nutrient_lumpiness: f32,
    #[serde(default = "default_lump_size")]
    pub nutrient_lump_size: usize,
    #[serde(default)]
    pub nutrient_coating: f32,
    #[serde(default = "default_salinity")]
    pub salinity: f32,
    #[serde(default = "default_light_amount", alias = "light")]
    pub light_amount: f32,
    #[serde(default = "default_light_range")]
    pub light_range: f32,
    #[serde(default)]
    pub light_rotation: f32,
    #[serde(default)]
    pub gravity: f32,
    #[serde(default = "default_density")]
    pub density: f32,
    #[serde(default)]
    pub density_gradient: f32,
    #[serde(default = "default_max_age_hours")]
    pub max_age_hours: f32,
    #[serde(default = "default_initial_nitrates")]
    pub initial_nitrates: f32,
    #[serde(default = "default_cell_limit")]
    pub cell_limit: usize,
    #[serde(default = "default_food_limit")]
    pub food_limit: usize,
    #[serde(default = "default_dish_diameter")]
    pub dish_diameter: f32,
    #[serde(default)]
    pub cell_tuning: CellTuning,
}

impl Default for Substrate {
    fn default() -> Self {
        Self {
            physics_model: PhysicsModel::Calibrated,
            name: default_name(),
            contamination: false,
            kill_at_edge: false,
            point_mutations_only: true,
            cell_aging: true,
            mobile_food: false,
            nitrates_enabled: false,
            radiation: 0.0,
            viscosity: default_viscosity(),
            dynamic_friction: default_dyn_friction(),
            static_friction: default_stat_friction(),
            nutrient_rate: default_nutrient_rate(),
            nutrient_chunk_size: default_chunk_size(),
            nutrient_lumpiness: default_lumpiness(),
            nutrient_lump_size: default_lump_size(),
            nutrient_coating: 0.0,
            salinity: default_salinity(),
            light_amount: default_light_amount(),
            light_range: default_light_range(),
            light_rotation: 0.0,
            gravity: 0.0,
            density: default_density(),
            density_gradient: 0.0,
            max_age_hours: default_max_age_hours(),
            initial_nitrates: default_initial_nitrates(),
            cell_limit: default_cell_limit(),
            food_limit: default_food_limit(),
            dish_diameter: default_dish_diameter(),
            cell_tuning: CellTuning::default(),
        }
    }
}

impl Substrate {
    pub fn blank_plate() -> Self {
        Self {
            light_amount: 0.0,
            dynamic_friction: 0.0,
            static_friction: 0.0,
            nutrient_lumpiness: 0.0,
            point_mutations_only: false,
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        let nonnegative = |v: f32| v.is_finite() && v >= 0.0;
        let maximum_density = f64::from(self.density) + f64::from(self.density_gradient) * 0.5;
        let gravity_acceleration = f64::from(self.gravity) * (maximum_density + 2.0) * 240.0;
        self.name.len() <= 80
            && self.cell_tuning.is_valid()
            && ok(self.radiation, 0.0, 1.0)
            && nonnegative(self.viscosity)
            && nonnegative(self.dynamic_friction)
            && nonnegative(self.static_friction)
            && nonnegative(self.nutrient_rate)
            && self.nutrient_chunk_size.is_finite()
            && self.nutrient_chunk_size > 0.0
            && (self.nutrient_rate / self.nutrient_chunk_size * 9.5).is_finite()
            && ok(self.nutrient_lumpiness, 0.0, 1.0)
            && self.nutrient_lump_size > 0
            && ok(self.nutrient_coating, 0.0, 1.0)
            && ok(self.salinity, 0.0, 1.0)
            && nonnegative(self.light_amount)
            && ok(self.light_range, 0.0, 1.0)
            && self.light_rotation.is_finite()
            && nonnegative(self.gravity)
            && nonnegative(self.density)
            && nonnegative(self.density_gradient)
            && maximum_density <= f64::from(f32::MAX)
            && gravity_acceleration <= f64::from(f32::MAX).sqrt() / 4.0
            && self.max_age_hours.is_finite()
            && self.max_age_hours > 0.0
            && (self.max_age_hours * crate::sim::world::SECONDS_PER_HOUR).is_finite()
            && nonnegative(self.initial_nitrates)
            && self.dish_diameter.is_finite()
            && self.dish_diameter > 0.0
            && self.dish_diameter * 0.5 > 0.0
            && (self.dish_diameter * self.dish_diameter).is_finite()
    }

    pub fn cell_capacity(&self) -> usize {
        if self.cell_limit == 0 {
            usize::MAX
        } else {
            self.cell_limit
        }
    }

    pub fn food_capacity(&self) -> usize {
        if self.food_limit == 0 {
            usize::MAX
        } else {
            self.food_limit
        }
    }

    /// Illumination with the light source at the top of the dish.
    pub fn light_at(&self, pos: [f32; 2], dish_radius: f32) -> f32 {
        self.light_at_direction(pos, dish_radius, [0.0, -1.0])
    }

    /// The direction is a unit vector from the dish center toward the light source.
    pub fn light_at_direction(&self, pos: [f32; 2], dish_radius: f32, direction: [f32; 2]) -> f32 {
        if self.physics_model.is_legacy() {
            if self.light_amount <= 0.0001 {
                return 0.0;
            }
            if self.light_range >= 0.99 {
                return self.light_amount;
            }
            let depth = ((pos[1] + dish_radius) / (2.0 * dish_radius)).clamp(0.0, 1.0);
            let reach = self.light_range.max(0.1);
            return self.light_amount * (1.0 - depth / reach).clamp(0.0, 1.0).powf(0.85);
        }
        if self.light_amount == 0.0 || self.light_range == 0.0 {
            return 0.0;
        }
        if self.light_range == 1.0 {
            return self.light_amount;
        }
        let radial = (pos[0].hypot(pos[1]) / dish_radius).min(1.0);
        let projection =
            ((pos[0] * direction[0] + pos[1] * direction[1]) / dish_radius).clamp(-1.0, 1.0);
        let contrast = 1.0 - self.light_range;
        let falloff = self.light_range / (self.light_range + contrast * (1.0 - radial));
        let exposure = (self.light_range + contrast * projection).max(0.0);
        self.light_amount * exposure * falloff * falloff
    }

    /// Medium density at a world coordinate (denser toward bottom when density_gradient > 0).
    pub fn density_at(&self, pos: [f32; 2], dish_radius: f32) -> f32 {
        let depth = ((pos[1] + dish_radius) / (2.0 * dish_radius)).clamp(0.0, 1.0);
        let density = self.density + (depth - 0.5) * self.density_gradient;
        if self.physics_model.is_legacy() {
            density.clamp(0.0, 1.5)
        } else {
            density.max(0.0)
        }
    }

    /// Osmotic upkeep multiplier from salinity (low salinity costs extra upkeep; high salinity extends survival).
    pub fn salinity_upkeep_factor(&self) -> f32 {
        1.45 - self.salinity * 0.75
    }
}
