use crate::sim::world::{CELL_LIMIT, DISH_RADIUS, FOOD_LIMIT};
use serde::{Deserialize, Serialize};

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
