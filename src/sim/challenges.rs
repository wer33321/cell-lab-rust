use crate::sim::genome::{CellKind, Genome, Mode};
use crate::sim::substrate::Substrate;
use crate::sim::world::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Tutorial,
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tutorial => "Tutorial",
            Self::Easy => "Easy",
            Self::Medium => "Medium",
            Self::Hard => "Hard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Challenge {
    SunlitBloom,
    DarkForaging,
    BondedSwimmers,
    LivingGeometry,
    SurfaceDrift,
    ScentOfNutrients,
    TrophicCascade,
    LivingArmor,
    AdhesiveReef,
    StrainConversion,
    CoatedSpores,
    NeuromuscularPulse,
}

impl Challenge {
    pub const ALL: [Self; 12] = [
        Self::SunlitBloom,
        Self::DarkForaging,
        Self::BondedSwimmers,
        Self::LivingGeometry,
        Self::SurfaceDrift,
        Self::ScentOfNutrients,
        Self::TrophicCascade,
        Self::LivingArmor,
        Self::AdhesiveReef,
        Self::StrainConversion,
        Self::CoatedSpores,
        Self::NeuromuscularPulse,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::SunlitBloom => "sunlit_bloom",
            Self::DarkForaging => "dark_foraging",
            Self::BondedSwimmers => "bonded_swimmers",
            Self::LivingGeometry => "living_geometry",
            Self::SurfaceDrift => "surface_drift",
            Self::ScentOfNutrients => "scent_of_nutrients",
            Self::TrophicCascade => "trophic_cascade",
            Self::LivingArmor => "living_armor",
            Self::AdhesiveReef => "adhesive_reef",
            Self::StrainConversion => "strain_conversion",
            Self::CoatedSpores => "coated_spores",
            Self::NeuromuscularPulse => "neuromuscular_pulse",
        }
    }

    pub fn difficulty(self) -> Difficulty {
        match self {
            Self::SunlitBloom | Self::DarkForaging | Self::BondedSwimmers => Difficulty::Tutorial,
            Self::LivingGeometry | Self::SurfaceDrift => Difficulty::Easy,
            Self::ScentOfNutrients
            | Self::TrophicCascade
            | Self::LivingArmor
            | Self::AdhesiveReef => Difficulty::Medium,
            Self::StrainConversion | Self::CoatedSpores | Self::NeuromuscularPulse => {
                Difficulty::Hard
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::SunlitBloom => "Tutorial I: Sunlit Bloom",
            Self::DarkForaging => "Tutorial II: Dark Foraging",
            Self::BondedSwimmers => "Tutorial III: Bonded Swimmers",
            Self::LivingGeometry => "1. Living Geometry",
            Self::SurfaceDrift => "2. Surface Drift",
            Self::ScentOfNutrients => "3. Scent of Nutrients",
            Self::TrophicCascade => "4. Trophic Cascade",
            Self::LivingArmor => "5. Living Armor",
            Self::AdhesiveReef => "6. Adhesive Reef",
            Self::StrainConversion => "7. Strain Conversion",
            Self::CoatedSpores => "8. Coated Spores",
            Self::NeuromuscularPulse => "9. Neuromuscular Pulse",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SunlitBloom => {
                "Bright light fills the dish. Grow at least 50 cells and sustain them for 10 seconds."
            }
            Self::DarkForaging => {
                "No illumination, but nutrient particles drift through the dish. Use Phagocytes to sustain 24 cells."
            }
            Self::BondedSwimmers => {
                "Link Photocytes and Flagellocytes with Make adhesin. Sustain 10 Photocytes, 10 Flagellocytes, and 10 bonds."
            }
            Self::LivingGeometry => {
                "Engineer a multicellular structure with adhesin and angled child splits. Sustain 35 cells and 28 bonds."
            }
            Self::SurfaceDrift => {
                "Gravity pulls cells down while light only penetrates the top of the dish. Float with Buoyocytes to sustain 18 cells."
            }
            Self::ScentOfNutrients => {
                "Sparse nutrient clusters in darkness. Pair Phagocytes with Stereocytes and Flagellocytes to sustain 20 cells and 4 Flagellocytes."
            }
            Self::TrophicCascade => {
                "Twenty resident Photocytes occupy the dish. Sustain 8 Devorocytes alongside at least 20 other cells."
            }
            Self::LivingArmor => {
                "Wild Devorocytes patrol the dish. Shield Photocytes with directly bonded Keratinocytes to sustain 30 Photocytes and 6 Keratinocytes."
            }
            Self::AdhesiveReef => {
                "Use Glueocytes to bind passing cells into a reef. Sustain at least 40 bonds with Glueocytes active."
            }
            Self::StrainConversion => {
                "Thirty resident Photocytes thrive here. Deploy Virocytes to convert and sustain at least 25 Virocytes."
            }
            Self::CoatedSpores => {
                "Dark, nitrate-limited dish with coated food particles. Combine Phagocytes, coating-dissolver Secrocytes, and Nitrocytes to sustain 14 cells and 3 Secrocytes."
            }
            Self::NeuromuscularPulse => {
                "Coordinate Neurocyte rhythms with Myocytes and Ciliocytes in sunlit water. Sustain 25 cells, 4 Myocytes, and 4 Ciliocytes."
            }
        }
    }

    pub fn unlocks(self) -> &'static [CellKind] {
        match self {
            Self::SunlitBloom => &[CellKind::Lipocyte, CellKind::Glueocyte],
            Self::DarkForaging => &[CellKind::Buoyocyte, CellKind::Keratinocyte],
            Self::BondedSwimmers => &[CellKind::Devorocyte, CellKind::Stereocyte],
            Self::LivingGeometry => &[CellKind::Senseocyte, CellKind::Ciliocyte],
            Self::SurfaceDrift => &[CellKind::Nitrocyte, CellKind::Secrocyte],
            Self::ScentOfNutrients => &[CellKind::Neurocyte, CellKind::Myocyte],
            Self::TrophicCascade => &[CellKind::Virocyte],
            Self::LivingArmor => &[CellKind::Stemocyte],
            _ => &[],
        }
    }

    pub fn seed_limit(self) -> usize {
        8
    }

    pub fn suggested_preset(self) -> usize {
        match self {
            Self::SunlitBloom => 0,
            Self::DarkForaging => 1,
            Self::BondedSwimmers => 2,
            Self::LivingGeometry => 3,
            Self::SurfaceDrift => 5,
            Self::ScentOfNutrients => 4,
            Self::TrophicCascade => 6,
            Self::LivingArmor => 7,
            Self::AdhesiveReef => 8,
            Self::StrainConversion => 9,
            Self::CoatedSpores => 10,
            Self::NeuromuscularPulse => 11,
        }
    }

    pub fn world(self) -> World {
        let mut sub = Substrate {
            name: self.name().into(),
            ..Substrate::default()
        };
        match self {
            Self::SunlitBloom => {
                sub.light_amount = 1.25;
                sub.nutrient_rate = 0.2;
            }
            Self::DarkForaging => {
                sub.light_amount = 0.0;
                sub.nutrient_rate = 2.6;
                sub.nutrient_chunk_size = 0.85;
                sub.mobile_food = true;
            }
            Self::BondedSwimmers => {
                sub.light_amount = 1.3;
                sub.nutrient_rate = 0.3;
            }
            Self::LivingGeometry => {
                sub.light_amount = 1.35;
                sub.nutrient_rate = 0.0;
            }
            Self::SurfaceDrift => {
                sub.light_amount = 1.55;
                sub.light_range = 0.48;
                sub.gravity = 0.55;
                sub.density = 0.45;
                sub.density_gradient = 0.35;
                sub.nutrient_rate = 0.0;
            }
            Self::ScentOfNutrients => {
                sub.light_amount = 0.0;
                sub.nutrient_rate = 2.8;
                sub.nutrient_chunk_size = 0.9;
                sub.nutrient_lumpiness = 0.65;
                sub.nutrient_lump_size = 7;
                sub.mobile_food = true;
            }
            Self::TrophicCascade => {
                sub.light_amount = 1.3;
                sub.nutrient_rate = 0.2;
            }
            Self::LivingArmor => {
                sub.light_amount = 1.35;
                sub.nutrient_rate = 0.1;
            }
            Self::AdhesiveReef => {
                sub.light_amount = 1.25;
                sub.nutrient_rate = 0.2;
            }
            Self::StrainConversion => {
                sub.light_amount = 1.25;
                sub.nutrient_rate = 0.2;
            }
            Self::CoatedSpores => {
                sub.light_amount = 0.0;
                sub.nutrient_rate = 2.8;
                sub.nutrient_chunk_size = 0.9;
                sub.nutrient_coating = 0.85;
                sub.nitrates_enabled = true;
                sub.initial_nitrates = 90.0;
                sub.mobile_food = true;
            }
            Self::NeuromuscularPulse => {
                sub.light_amount = 1.4;
                sub.nutrient_rate = 0.2;
            }
        }
        let mut world = World::from_substrate(sub);
        let initial_food = if world.substrate.nutrient_rate > 1.5 {
            340
        } else {
            160
        };
        world.feed(initial_food);

        match self {
            Self::TrophicCascade => {
                world.sprinkle(&Genome::preset(0), 0, 22);
            }
            Self::LivingArmor => {
                let mut wild = Genome {
                    name: "Wild Hunter".into(),
                    ..Default::default()
                };
                wild.modes[0] = Mode::with_kind(CellKind::Devorocyte);
                wild.modes[0].make_adhesin = true;
                wild.modes[0].daughters = [0, 1];
                wild.modes[0].split_mass = 2.6;
                wild.modes[1] = Mode::with_kind(CellKind::Flagellocyte);
                wild.modes[1].daughters = [1, 1];
                wild.modes[1].split_mass = 4.0;
                wild.modes[1].swim_force = 0.65;
                world.sprinkle(&wild, 0, 5);
            }
            Self::StrainConversion => {
                world.sprinkle(&Genome::preset(0), 0, 32);
            }
            _ => {}
        }
        world
    }

    pub fn satisfied(self, world: &World) -> bool {
        let count = |kind| world.cells.iter().filter(|c| c.kind() == kind).count();
        match self {
            Self::SunlitBloom => world.cells.len() >= 50,
            Self::DarkForaging => world.cells.len() >= 24,
            Self::BondedSwimmers => {
                count(CellKind::Photocyte) >= 10
                    && count(CellKind::Flagellocyte) >= 10
                    && world.bonds.len() >= 10
            }
            Self::LivingGeometry => world.cells.len() >= 35 && world.bonds.len() >= 28,
            Self::SurfaceDrift => count(CellKind::Buoyocyte) >= 4 && world.cells.len() >= 18,
            Self::ScentOfNutrients => world.cells.len() >= 20 && count(CellKind::Flagellocyte) >= 4,
            Self::TrophicCascade => {
                let pred = count(CellKind::Devorocyte);
                pred >= 8 && world.cells.len().saturating_sub(pred) >= 20
            }
            Self::LivingArmor => {
                count(CellKind::Photocyte) >= 30 && count(CellKind::Keratinocyte) >= 6
            }
            Self::AdhesiveReef => count(CellKind::Glueocyte) >= 2 && world.bonds.len() >= 40,
            Self::StrainConversion => count(CellKind::Virocyte) >= 25,
            Self::CoatedSpores => world.cells.len() >= 14 && count(CellKind::Secrocyte) >= 3,
            Self::NeuromuscularPulse => {
                world.cells.len() >= 25
                    && count(CellKind::Myocyte) >= 4
                    && count(CellKind::Ciliocyte) >= 4
            }
        }
    }
}
