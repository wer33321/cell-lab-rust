use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

pub const MODE_COUNT: usize = 40;
pub(crate) const LEGACY_MODE_COUNT: usize = 20;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum CellKind {
    #[default]
    #[serde(alias = "Photosynthetic")]
    Photocyte,
    #[serde(alias = "Feeder")]
    Phagocyte,
    #[serde(alias = "Swimmer")]
    Flagellocyte,
    #[serde(alias = "Predator")]
    Devorocyte,
    #[serde(alias = "Protective")]
    Keratinocyte,
    Lipocyte,
    Buoyocyte,
    Glueocyte,
    Virocyte,
    Nitrocyte,
    Myocyte,
    Neurocyte,
    Senseocyte,
    Stereocyte,
    Secrocyte,
    Stemocyte,
    Ciliocyte,
}

impl CellKind {
    pub const ALL: [Self; 17] = [
        Self::Phagocyte,
        Self::Flagellocyte,
        Self::Photocyte,
        Self::Devorocyte,
        Self::Lipocyte,
        Self::Keratinocyte,
        Self::Buoyocyte,
        Self::Glueocyte,
        Self::Virocyte,
        Self::Nitrocyte,
        Self::Myocyte,
        Self::Neurocyte,
        Self::Senseocyte,
        Self::Stereocyte,
        Self::Secrocyte,
        Self::Stemocyte,
        Self::Ciliocyte,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Photocyte => "Photocyte",
            Self::Phagocyte => "Phagocyte",
            Self::Flagellocyte => "Flagellocyte",
            Self::Devorocyte => "Devorocyte",
            Self::Keratinocyte => "Keratinocyte",
            Self::Lipocyte => "Lipocyte",
            Self::Buoyocyte => "Buoyocyte",
            Self::Glueocyte => "Glueocyte",
            Self::Virocyte => "Virocyte",
            Self::Nitrocyte => "Nitrocyte",
            Self::Myocyte => "Myocyte",
            Self::Neurocyte => "Neurocyte",
            Self::Senseocyte => "Senseocyte",
            Self::Stereocyte => "Stereocyte",
            Self::Secrocyte => "Secrocyte",
            Self::Stemocyte => "Stemocyte",
            Self::Ciliocyte => "Ciliocyte",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Photocyte => {
                "Harvests illumination into metabolic mass; crowded neighbors cast shade."
            }
            Self::Phagocyte => {
                "Ingests nutrient particles on contact. Coated particles must be dissolved by a lipase Secrocyte first."
            }
            Self::Flagellocyte => {
                "Drives forward thrust with a whipping flagellum, optionally modulated by signals."
            }
            Self::Devorocyte => {
                "Extracts mass from unshielded cells on contact, bypassing food dependence."
            }
            Self::Keratinocyte => {
                "Armors itself and directly adhesin-bonded neighbors against predation and viral injection."
            }
            Self::Lipocyte => {
                "Low-upkeep energy reservoir that supplies bonded partners. Its bonds do not conduct chemical signals."
            }
            Self::Buoyocyte => {
                "Holds an internal fluid vacuole of tunable density to float or sink under gravity."
            }
            Self::Glueocyte => {
                "Forms adhesin links on touch with other cells or anchors gently against the dish rim."
            }
            Self::Virocyte => {
                "Transfers a copy of its genome into unshielded cells of other strains on contact."
            }
            Self::Nitrocyte => {
                "Fixes nitrogen into substrate nitrates (usable by divisions and Secrocytes). It gains no energy of its own, so pair it with feeders."
            }
            Self::Myocyte => {
                "Muscle cell that contracts, extends, and bends adhesin joints in response to signals."
            }
            Self::Neurocyte => {
                "Generates, oscillates, or relays chemical signal substances (S1-S4) across bonded cells."
            }
            Self::Senseocyte => {
                "Measures local concentration of food, cells, light, walls, or scent and emits a signal."
            }
            Self::Stereocyte => {
                "Detects left-vs-right gradients of food, cells, light, or walls to steer colonies."
            }
            Self::Secrocyte => {
                "Releases chosen secretions: lipase to dissolve food coats, nutrients, scent, or toxin."
            }
            Self::Stemocyte => {
                "Differentiates into Child 1 or Child 2 mode when its signal trigger (or timer) fires."
            }
            Self::Ciliocyte => {
                "Rim cilia sweep nearby particles and unbonded cells tangentially around the membrane."
            }
        }
    }

    pub fn default_rgb(self) -> [f32; 3] {
        match self {
            Self::Photocyte => [0.76, 0.42, 0.50],
            // Matches the original game's default phagocyte genes (#AA6A9F at full draw).
            Self::Phagocyte => [0.667, 0.416, 0.624],
            Self::Flagellocyte => [0.36, 0.68, 0.88],
            Self::Devorocyte => [0.88, 0.30, 0.38],
            Self::Keratinocyte => [0.68, 0.58, 0.82],
            Self::Lipocyte => [0.92, 0.84, 0.45],
            Self::Buoyocyte => [0.62, 0.84, 0.92],
            Self::Glueocyte => [0.58, 0.80, 0.30],
            Self::Virocyte => [0.88, 0.34, 0.76],
            Self::Nitrocyte => [0.34, 0.52, 0.88],
            Self::Myocyte => [0.82, 0.32, 0.28],
            Self::Neurocyte => [0.82, 0.86, 0.90],
            Self::Senseocyte => [0.92, 0.58, 0.26],
            Self::Stereocyte => [0.90, 0.66, 0.34],
            Self::Secrocyte => [0.38, 0.78, 0.74],
            Self::Stemocyte => [0.86, 0.68, 0.78],
            Self::Ciliocyte => [0.46, 0.82, 0.58],
        }
    }

    pub fn starter_unlocked(self) -> bool {
        matches!(self, Self::Photocyte | Self::Phagocyte | Self::Flagellocyte)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalChannel {
    #[default]
    None,
    S1,
    S2,
    S3,
    S4,
}

impl SignalChannel {
    pub const ALL: [Self; 5] = [Self::None, Self::S1, Self::S2, Self::S3, Self::S4];

    pub fn index(self) -> Option<usize> {
        match self {
            Self::None => None,
            Self::S1 => Some(0),
            Self::S2 => Some(1),
            Self::S3 => Some(2),
            Self::S4 => Some(3),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::S1 => "S1",
            Self::S2 => "S2",
            Self::S3 => "S3",
            Self::S4 => "S4",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SenseTarget {
    #[default]
    Food,
    Cells,
    Light,
    Wall,
    Scent,
}

impl SenseTarget {
    pub const ALL: [Self; 5] = [
        Self::Food,
        Self::Cells,
        Self::Light,
        Self::Wall,
        Self::Scent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Food => "Nutrients",
            Self::Cells => "Other cells",
            Self::Light => "Light",
            Self::Wall => "Dish wall",
            Self::Scent => "Secreted scent",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SecretionKind {
    #[default]
    CoatingDissolver,
    Food,
    Scent,
    Toxin,
}

impl SecretionKind {
    pub const ALL: [Self; 4] = [Self::CoatingDissolver, Self::Food, Self::Scent, Self::Toxin];

    pub fn label(self) -> &'static str {
        match self {
            Self::CoatingDissolver => "Coat dissolver",
            Self::Food => "Nutrient drop",
            Self::Scent => "Scent plume",
            Self::Toxin => "Defense toxin",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NeuroMode {
    #[default]
    Steady,
    Oscillator,
    Amplifier,
    Inverter,
}

impl NeuroMode {
    pub const ALL: [Self; 4] = [
        Self::Steady,
        Self::Oscillator,
        Self::Amplifier,
        Self::Inverter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Steady => "Steady emitter",
            Self::Oscillator => "Rhythm pacemaker",
            Self::Amplifier => "Signal relay",
            Self::Inverter => "Signal inverter",
        }
    }
}

fn default_split_mass() -> f32 {
    1.8
}
fn default_split_ratio() -> f32 {
    0.5
}
fn default_nutrient_priority() -> f32 {
    1.0
}
fn default_color() -> [f32; 3] {
    CellKind::Photocyte.default_rgb()
}
fn default_stiffness() -> f32 {
    0.55
}
fn default_cytoskeleton() -> f32 {
    0.45
}
fn default_adhesin_length() -> f32 {
    0.12
}
fn default_max_connections() -> u8 {
    20
}
fn default_swim_force() -> f32 {
    0.55
}
fn default_buoyancy() -> f32 {
    0.15
}
fn default_signal_gain() -> f32 {
    1.0
}
fn default_stem_threshold() -> f32 {
    0.35
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub kind: CellKind,
    #[serde(default, alias = "adhesion")]
    pub make_adhesin: bool,
    #[serde(default = "default_true")]
    pub prioritize: bool,
    #[serde(default)]
    pub daughters: [usize; 2],
    #[serde(default = "default_keep_adhesin")]
    pub keep_adhesin: [bool; 2],
    #[serde(default)]
    pub mirror: [bool; 2],
    #[serde(default = "default_split_mass", alias = "split_energy")]
    pub split_mass: f32,
    #[serde(default = "default_split_ratio")]
    pub split_ratio: f32,
    #[serde(default = "default_nutrient_priority")]
    pub nutrient_priority: f32,
    #[serde(default)]
    pub split_angle: f32,
    #[serde(default)]
    pub child_angles: [f32; 2],
    #[serde(default = "default_color")]
    pub color: [f32; 3],
    #[serde(default = "default_stiffness")]
    pub adhesin_stiffness: f32,
    #[serde(default = "default_cytoskeleton")]
    pub cytoskeleton: f32,
    #[serde(default = "default_adhesin_length")]
    pub adhesin_length: f32,
    #[serde(default = "default_max_connections")]
    pub max_connections: u8,
    #[serde(default = "default_swim_force")]
    pub swim_force: f32,
    #[serde(default = "default_buoyancy")]
    pub buoyancy_density: f32,
    #[serde(default)]
    pub signal_out: SignalChannel,
    #[serde(default)]
    pub signal_in: SignalChannel,
    #[serde(default = "default_signal_gain")]
    pub signal_gain: f32,
    #[serde(default)]
    pub sense_target: SenseTarget,
    #[serde(default)]
    pub secretion: SecretionKind,
    #[serde(default)]
    pub neuro_mode: NeuroMode,
    #[serde(default = "default_stem_threshold")]
    pub stem_threshold: f32,
}

fn default_keep_adhesin() -> [bool; 2] {
    [true, true]
}

impl Default for Mode {
    fn default() -> Self {
        Self {
            kind: CellKind::Photocyte,
            make_adhesin: false,
            prioritize: true,
            daughters: [0, 0],
            keep_adhesin: [true, true],
            mirror: [false, false],
            split_mass: default_split_mass(),
            split_ratio: default_split_ratio(),
            nutrient_priority: default_nutrient_priority(),
            split_angle: 0.0,
            child_angles: [0.0, 0.0],
            color: CellKind::Photocyte.default_rgb(),
            adhesin_stiffness: default_stiffness(),
            cytoskeleton: default_cytoskeleton(),
            adhesin_length: default_adhesin_length(),
            max_connections: default_max_connections(),
            swim_force: default_swim_force(),
            buoyancy_density: default_buoyancy(),
            signal_out: SignalChannel::None,
            signal_in: SignalChannel::None,
            signal_gain: default_signal_gain(),
            sense_target: SenseTarget::Food,
            secretion: SecretionKind::CoatingDissolver,
            neuro_mode: NeuroMode::Steady,
            stem_threshold: default_stem_threshold(),
        }
    }
}

impl Mode {
    pub fn with_kind(kind: CellKind) -> Self {
        Self {
            kind,
            color: kind.default_rgb(),
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        self.daughters.iter().all(|d| *d < MODE_COUNT)
            && ok(self.split_mass, 0.8, 4.5)
            && ok(self.split_ratio, 0.15, 0.85)
            && ok(self.nutrient_priority, 0.1, 10.0)
            && ok(self.split_angle, -TAU, TAU)
            && self.child_angles.iter().all(|a| ok(*a, -TAU, TAU))
            && self.color.iter().all(|c| ok(*c, 0.0, 1.0))
            && ok(self.adhesin_stiffness, 0.0, 1.0)
            && ok(self.cytoskeleton, 0.1, 1.0)
            && ok(self.adhesin_length, 0.0, 1.0)
            && (1..=20).contains(&self.max_connections)
            && ok(self.swim_force, 0.0, 1.5)
            && ok(self.buoyancy_density, 0.0, 1.0)
            && ok(self.signal_gain, -3.0, 3.0)
            && ok(self.stem_threshold, 0.0, 1.0)
    }

    pub fn radius_for_mass(&self, mass: f32) -> f32 {
        let base = 3.4 + mass.max(0.05).sqrt() * 2.35;
        let cyto_scale = 1.0 + (self.cytoskeleton - 0.45) * 0.08;
        base * cyto_scale
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub name: String,
    #[serde(default)]
    pub initial_mode: usize,
    pub modes: Vec<Mode>,
}

impl Default for Genome {
    fn default() -> Self {
        let mut genome = Self {
            name: "Sun Colony".into(),
            initial_mode: 0,
            modes: Vec::with_capacity(MODE_COUNT),
        };
        genome.expand_modes();
        genome
    }
}

impl Genome {
    pub fn blank() -> Self {
        Self {
            name: "Untitled organism".into(),
            initial_mode: 0,
            modes: (0..MODE_COUNT)
                .map(|i| Mode {
                    daughters: [i, i],
                    ..Mode::with_kind(CellKind::Phagocyte)
                })
                .collect(),
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.len() <= 120
            && self.initial_mode < self.modes.len()
            && matches!(self.modes.len(), LEGACY_MODE_COUNT | MODE_COUNT)
            && self
                .modes
                .iter()
                .all(|mode| mode.is_valid() && mode.daughters.iter().all(|d| *d < self.modes.len()))
    }

    pub fn expand_modes(&mut self) {
        self.modes
            .extend((self.modes.len()..MODE_COUNT).map(|i| Mode {
                daughters: [i, i],
                ..Mode::default()
            }));
    }

    pub fn preset_count() -> usize {
        12
    }

    pub fn preset(index: usize) -> Self {
        let mut g = Self::default();
        match index {
            // 0: Simple single-cell photocyte bloom
            0 => {
                g.name = "Sun Colony".into();
                g.modes[0].kind = CellKind::Photocyte;
                g.modes[0].split_mass = 1.65;
            }
            // 1: Free-roaming phagocyte swarm
            1 => {
                g.name = "Foragers".into();
                g.modes[0] = Mode::with_kind(CellKind::Phagocyte);
                g.modes[0].daughters = [0, 0];
                g.modes[0].split_mass = 1.55;
            }
            // 2: Bonded photocyte + flagellocyte swimmer pair (Flagellocyte at rear pushing Photocyte!)
            2 => {
                g.name = "Solar Swimmer".into();
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [2, 1];
                g.modes[0].keep_adhesin = [false, true];
                g.modes[0].split_mass = 1.65;
                g.modes[0].adhesin_stiffness = 0.75;

                g.modes[1] = Mode::with_kind(CellKind::Photocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [1, 0];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 1.9;
                g.modes[1].nutrient_priority = 1.2;

                g.modes[2] = Mode::with_kind(CellKind::Flagellocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].split_mass = 3.6;
                g.modes[2].swim_force = 0.75;
                g.modes[2].nutrient_priority = 0.7;
            }
            // 3: Curling multicellular photosynthetic frond (shows off preview & angular springs!)
            3 => {
                g.name = "Spiral Frond".into();
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [0, 0];
                g.modes[0].keep_adhesin = [true, true];
                g.modes[0].split_mass = 1.85;
                g.modes[0].split_angle = 0.0;
                g.modes[0].child_angles = [0.22, -0.22];
                g.modes[0].adhesin_stiffness = 0.8;
                g.modes[0].adhesin_length = 0.08;
                g.modes[0].max_connections = 3;
            }
            // 4: Smart stereocyte + phagocyte + flagellocyte chemotaxis hunter
            4 => {
                g.name = "Smart Swimmer".into();
                // M1: Phagocyte spore -> Flagellocyte engine (rear) + Phagocyte head (front)
                g.modes[0] = Mode::with_kind(CellKind::Phagocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [2, 1];
                g.modes[0].split_mass = 1.25;
                g.modes[0].split_ratio = 0.42;
                g.modes[0].adhesin_stiffness = 0.8;
                g.modes[0].nutrient_priority = 1.8;

                // M2: Leading Phagocyte head releases new spores (M1) while keeping its engine
                g.modes[1] = Mode::with_kind(CellKind::Phagocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [1, 0];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 1.55;
                g.modes[1].nutrient_priority = 1.6;

                // M3: Rear Flagellocyte steers once bonded, and buds Stereocyte sensor when well-fed
                g.modes[2] = Mode::with_kind(CellKind::Flagellocyte);
                g.modes[2].make_adhesin = true;
                g.modes[2].daughters = [4, 3];
                g.modes[2].keep_adhesin = [true, true];
                g.modes[2].split_mass = 2.1;
                g.modes[2].swim_force = 0.48;
                g.modes[2].nutrient_priority = 0.55;

                g.modes[3] = Mode::with_kind(CellKind::Stereocyte);
                g.modes[3].daughters = [3, 3];
                g.modes[3].split_mass = 4.0;
                g.modes[3].sense_target = SenseTarget::Food;
                g.modes[3].signal_out = SignalChannel::S1;
                g.modes[3].signal_gain = 1.8;
                g.modes[3].nutrient_priority = 0.45;

                g.modes[4] = Mode::with_kind(CellKind::Flagellocyte);
                g.modes[4].daughters = [4, 4];
                g.modes[4].split_mass = 4.0;
                g.modes[4].swim_force = 0.55;
                g.modes[4].signal_in = SignalChannel::S1;
                g.modes[4].signal_gain = 1.8;
                g.modes[4].nutrient_priority = 0.5;
            }
            // 5: Buoyant sunlit raft (Buoyocyte + Photocyte + Lipocyte)
            5 => {
                g.name = "Surface Floater".into();
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [1, 2];
                g.modes[0].split_mass = 1.55;
                g.modes[0].adhesin_stiffness = 0.7;

                g.modes[1] = Mode::with_kind(CellKind::Photocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [0, 1];
                g.modes[1].keep_adhesin = [false, true];
                g.modes[1].split_mass = 1.9;

                g.modes[2] = Mode::with_kind(CellKind::Buoyocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].split_mass = 3.8;
                g.modes[2].buoyancy_density = 0.05;
                g.modes[2].nutrient_priority = 0.75;
            }
            // 6: Devorocyte predator with rear flagellum tail pushing head-first!
            6 => {
                g.name = "Predator Dart".into();
                g.modes[0] = Mode::with_kind(CellKind::Devorocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [2, 1];
                g.modes[0].split_mass = 1.6;
                g.modes[0].adhesin_stiffness = 0.85;

                g.modes[1] = Mode::with_kind(CellKind::Devorocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [1, 0];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 1.95;

                g.modes[2] = Mode::with_kind(CellKind::Flagellocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].split_mass = 3.9;
                g.modes[2].swim_force = 0.9;
                g.modes[2].nutrient_priority = 0.75;
            }
            // 7: Keratinocyte-armored Photocyte cluster
            7 => {
                g.name = "Armored Bloom".into();
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [1, 2];
                g.modes[0].split_mass = 1.6;
                g.modes[0].adhesin_stiffness = 0.75;

                g.modes[1] = Mode::with_kind(CellKind::Photocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [0, 1];
                g.modes[1].keep_adhesin = [false, true];
                g.modes[1].split_mass = 1.95;

                g.modes[2] = Mode::with_kind(CellKind::Keratinocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].split_mass = 3.8;
                g.modes[2].cytoskeleton = 0.85;
                g.modes[2].nutrient_priority = 0.7;
            }
            // 8: Glueocyte reef colony
            8 => {
                g.name = "Sticky Reef".into();
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].daughters = [0, 1];
                g.modes[0].split_mass = 1.6;

                g.modes[1] = Mode::with_kind(CellKind::Glueocyte);
                g.modes[1].daughters = [0, 1];
                g.modes[1].split_mass = 2.6;
                g.modes[1].max_connections = 6;
            }
            // 9: Virocyte contagion swimmer (rear Flagellocyte pushing Virocyte head)
            9 => {
                g.name = "Viral Vector".into();
                g.modes[0] = Mode::with_kind(CellKind::Virocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [2, 1];
                g.modes[0].split_mass = 1.7;

                g.modes[1] = Mode::with_kind(CellKind::Virocyte);
                g.modes[1].daughters = [1, 0];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 2.2;

                g.modes[2] = Mode::with_kind(CellKind::Flagellocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].split_mass = 3.8;
                g.modes[2].swim_force = 0.85;
            }
            // 10: Coated-food Nitrocyte starter -> Phagocyte + lipase Secrocyte symbiont
            10 => {
                g.name = "Lipase Symbiont".into();
                // M1: Nitrocyte seed fixes nitrates & builds initial mass in darkness, then buds M2 + M3
                g.modes[0] = Mode::with_kind(CellKind::Nitrocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [1, 2];
                g.modes[0].split_mass = 1.25;
                g.modes[0].adhesin_stiffness = 0.75;

                // M2: Phagocyte feeds on uncoated particles and buds Nitrocyte spores (M4)
                g.modes[1] = Mode::with_kind(CellKind::Phagocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [1, 3];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 1.65;
                g.modes[1].nutrient_priority = 1.4;

                // M3: Coating-dissolver Secrocyte strips nearby food coats so M2 can eat!
                g.modes[2] = Mode::with_kind(CellKind::Secrocyte);
                g.modes[2].daughters = [2, 2];
                g.modes[2].secretion = SecretionKind::CoatingDissolver;
                g.modes[2].split_mass = 3.8;
                g.modes[2].nutrient_priority = 0.8;

                // M4: Free Nitrocyte replenishes nitrates and splits into a fresh colony (M1)
                g.modes[3] = Mode::with_kind(CellKind::Nitrocyte);
                g.modes[3].make_adhesin = false;
                g.modes[3].daughters = [0, 3];
                g.modes[3].split_mass = 1.45;
                g.modes[3].nutrient_priority = 1.0;
            }
            // 11: Crawling Photocyte + Neurocyte + Myocyte + Ciliocyte organism
            11 => {
                g.name = "Rhythm Crawler".into();
                // M1: Photocyte core -> Photocyte trunk (M2) + Muscle builder (M3)
                g.modes[0] = Mode::with_kind(CellKind::Photocyte);
                g.modes[0].make_adhesin = true;
                g.modes[0].daughters = [1, 2];
                g.modes[0].split_mass = 1.5;
                g.modes[0].adhesin_stiffness = 0.8;

                // M2: Photocyte keeps feeding the organism and releases free spores (M1)
                g.modes[1] = Mode::with_kind(CellKind::Photocyte);
                g.modes[1].make_adhesin = false;
                g.modes[1].daughters = [1, 0];
                g.modes[1].keep_adhesin = [true, false];
                g.modes[1].split_mass = 1.85;
                g.modes[1].nutrient_priority = 1.3;

                // M3: Photocyte limb -> Myocyte (M4) + Pacemaker/Cilia stem (M5)
                g.modes[2] = Mode::with_kind(CellKind::Photocyte);
                g.modes[2].make_adhesin = true;
                g.modes[2].daughters = [3, 4];
                g.modes[2].keep_adhesin = [true, true];
                g.modes[2].split_mass = 1.55;

                // M4: Myocyte flexes to S1 rhythm
                g.modes[3] = Mode::with_kind(CellKind::Myocyte);
                g.modes[3].daughters = [3, 3];
                g.modes[3].signal_in = SignalChannel::S1;
                g.modes[3].signal_gain = 1.6;
                g.modes[3].split_mass = 3.9;
                g.modes[3].nutrient_priority = 0.75;

                // M5: Splits into Pacemaker Neurocyte (M6) + Ciliocyte sweeper (M7)
                g.modes[4] = Mode::with_kind(CellKind::Photocyte);
                g.modes[4].make_adhesin = true;
                g.modes[4].daughters = [5, 6];
                g.modes[4].keep_adhesin = [true, true];
                g.modes[4].split_mass = 1.55;

                g.modes[5] = Mode::with_kind(CellKind::Neurocyte);
                g.modes[5].daughters = [5, 5];
                g.modes[5].neuro_mode = NeuroMode::Oscillator;
                g.modes[5].signal_out = SignalChannel::S1;
                g.modes[5].signal_gain = 1.4;
                g.modes[5].split_mass = 3.9;
                g.modes[5].nutrient_priority = 0.7;

                g.modes[6] = Mode::with_kind(CellKind::Ciliocyte);
                g.modes[6].daughters = [6, 6];
                g.modes[6].swim_force = 0.75;
                g.modes[6].split_mass = 3.9;
                g.modes[6].nutrient_priority = 0.75;
            }
            _ => {}
        }
        g
    }

    pub fn preset_summary(index: usize) -> &'static str {
        match index {
            0 => "Self-dividing Photocytes for sunlit dishes.",
            1 => "Free-floating Phagocytes that thrive on nutrient particles.",
            2 => "Bonded Photocyte + Flagellocyte swimmer colony.",
            3 => "Multicellular curling plant demonstrating angular adhesin.",
            4 => "Stereocyte-steered Phagocyte + Flagellocyte food hunter.",
            5 => "Buoyocyte raft that rises toward shallow surface light.",
            6 => "Fast Flagellocyte-driven Devorocyte hunter.",
            7 => "Keratinocyte-shielded Photocyte colony immune to predators.",
            8 => "Photocyte + Glueocyte colony that weaves a living mat.",
            9 => "Motile Virocyte strain that converts rival cells.",
            10 => "Phagocyte + lipase Secrocyte + Nitrocyte for coated food.",
            11 => "Pacemaker Neurocyte driving Myocyte muscle and Ciliocyte sweeps.",
            _ => "Custom genome.",
        }
    }
}

pub fn snap_angle(radians: f32) -> f32 {
    let step = PI / 12.0; // 15-degree snaps
    (radians / step).round() * step
}

pub fn snap_unit(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}
