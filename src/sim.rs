use serde::{Deserialize, Serialize};

pub const MODE_COUNT: usize = 20;
pub const CELL_LIMIT: usize = 1000;
pub const DT: f32 = 1.0 / 60.0;
const DISH_RADIUS: f32 = 240.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    #[default]
    Photosynthetic,
    Feeder,
    Swimmer,
    Predator,
    Protective,
}

impl CellKind {
    pub const ALL: [Self; 5] = [
        Self::Photosynthetic,
        Self::Feeder,
        Self::Swimmer,
        Self::Predator,
        Self::Protective,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Photosynthetic => "Photosynthetic",
            Self::Feeder => "Feeder",
            Self::Swimmer => "Swimmer",
            Self::Predator => "Predator",
            Self::Protective => "Protective",
        }
    }

    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Photosynthetic => [91, 216, 144],
            Self::Feeder => [239, 188, 95],
            Self::Swimmer => [98, 186, 246],
            Self::Predator => [242, 111, 131],
            Self::Protective => [186, 157, 244],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mode {
    pub kind: CellKind,
    pub split_energy: f32,
    pub daughters: [usize; 2],
    pub split_angle: f32,
    pub speed: f32,
    pub adhesion: bool,
}

impl Default for Mode {
    fn default() -> Self {
        Self {
            kind: CellKind::Photosynthetic,
            split_energy: 2.0,
            daughters: [0, 0],
            split_angle: 0.6,
            speed: 22.0,
            adhesion: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Genome {
    pub name: String,
    pub modes: Vec<Mode>,
}

impl Default for Genome {
    fn default() -> Self {
        Self {
            name: "Sun colony".into(),
            modes: vec![Mode::default(); MODE_COUNT],
        }
    }
}

impl Genome {
    pub fn preset(index: usize) -> Self {
        let mut genome = Self::default();
        match index {
            1 => {
                genome.name = "Foragers".into();
                genome.modes[0].kind = CellKind::Feeder;
            }
            2 => {
                genome.name = "Swimming colony".into();
                genome.modes[0].daughters = [1, 2];
                genome.modes[0].adhesion = true;
                genome.modes[1].adhesion = true;
                genome.modes[2].kind = CellKind::Swimmer;
                genome.modes[2].adhesion = true;
            }
            3 => {
                genome.name = "Hunters".into();
                genome.modes[0].kind = CellKind::Predator;
                genome.modes[0].speed = 35.0;
            }
            _ => {}
        }
        genome
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Environment {
    pub light: f32,
    pub nutrients: f32,
    pub mutation: f32,
    pub viscosity: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            light: 1.0,
            nutrients: 1.0,
            mutation: 0.0,
            viscosity: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cell {
    pub id: u64,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub angle: f32,
    pub energy: f32,
    pub age: f32,
    pub mode: usize,
    pub genome: Genome,
}

impl Cell {
    pub fn radius(&self) -> f32 {
        3.5 + self.energy.max(0.0).sqrt() * 1.5
    }

    pub fn kind(&self) -> CellKind {
        self.genome.modes[self.mode].kind
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bond {
    pub a: u64,
    pub b: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub environment: Environment,
    pub cells: Vec<Cell>,
    pub food: Vec<[f32; 2]>,
    pub bonds: Vec<Bond>,
    pub elapsed: f32,
    pub births: u64,
    pub deaths: u64,
    rng: u64,
    next_id: u64,
    food_budget: f32,
}

impl Default for World {
    fn default() -> Self {
        let mut world = Self::empty();
        for _ in 0..200 {
            let position = world.random_position();
            world.food.push(position);
        }
        let genome = Genome::default();
        for _ in 0..8 {
            let position = world.random_position();
            world.seed(&genome, 0, position);
        }
        world
    }
}

impl World {
    pub fn empty() -> Self {
        Self {
            environment: Environment::default(),
            cells: Vec::new(),
            food: Vec::new(),
            bonds: Vec::new(),
            elapsed: 0.0,
            births: 0,
            deaths: 0,
            rng: 0x04d5_95df_4d0f_3317,
            next_id: 1,
            food_budget: 0.0,
        }
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u32 << 24) as f32
    }

    fn random_position(&mut self) -> [f32; 2] {
        let angle = self.random() * std::f32::consts::TAU;
        let radius = self.random().sqrt() * (DISH_RADIUS - 12.0);
        [angle.cos() * radius, angle.sin() * radius]
    }

    pub fn seed(&mut self, genome: &Genome, mode: usize, position: [f32; 2]) -> bool {
        if self.cells.len() >= CELL_LIMIT || length(position) > DISH_RADIUS - 10.0 {
            return false;
        }
        let angle = self.random() * std::f32::consts::TAU;
        self.cells.push(Cell {
            id: self.next_id,
            position,
            velocity: [0.0; 2],
            angle,
            energy: 1.1,
            age: 0.0,
            mode,
            genome: genome.clone(),
        });
        self.next_id += 1;
        true
    }

    pub fn sprinkle(&mut self, genome: &Genome, mode: usize, count: usize) -> usize {
        let mut added = 0;
        for _ in 0..count.min(CELL_LIMIT) {
            let position = self.random_position();
            added += usize::from(self.seed(genome, mode, position));
        }
        added
    }

    pub fn feed(&mut self, count: usize) {
        for _ in 0..count.min(2000usize.saturating_sub(self.food.len())) {
            let position = self.random_position();
            self.food.push(position);
        }
    }

    pub fn step(&mut self) {
        self.elapsed += DT;
        self.food_budget += self.environment.nutrients * 12.0 * DT;
        let additions = self.food_budget.floor() as usize;
        self.food_budget -= additions as f32;
        self.feed(additions);

        let mut children = Vec::new();
        let mut new_bonds = Vec::new();
        let available = CELL_LIMIT.saturating_sub(self.cells.len());
        let grid = SpatialGrid::new(&self.cells);
        for i in 0..self.cells.len() {
            let mode = self.cells[i].genome.modes[self.cells[i].mode].clone();
            let mut shade = 0.0;
            if mode.kind == CellKind::Photosynthetic {
                for j in grid.neighbors(self.cells[i].position) {
                    if i != j && distance(self.cells[i].position, self.cells[j].position) < 14.0 {
                        shade += 0.08;
                    }
                }
            }
            let turn = (self.random() - 0.5) * 0.07;
            let cell = &mut self.cells[i];
            cell.age += DT;
            cell.angle += turn;
            let upkeep = match mode.kind {
                CellKind::Protective => 0.025,
                CellKind::Swimmer => 0.095,
                CellKind::Predator => 0.08,
                _ => 0.055,
            };
            cell.energy -= upkeep * DT;
            if mode.kind == CellKind::Photosynthetic {
                cell.energy += self.environment.light * 0.30 / (1.0 + shade) * DT;
            }
            if matches!(mode.kind, CellKind::Feeder | CellKind::Predator) {
                if let Some(index) = self
                    .food
                    .iter()
                    .position(|p| distance(*p, cell.position) < cell.radius() + 3.0)
                {
                    self.food.swap_remove(index);
                    cell.energy += 0.45;
                }
                if let Some(target) = self.food.iter().min_by(|a, b| {
                    distance(**a, cell.position).total_cmp(&distance(**b, cell.position))
                }) {
                    let delta = subtract(*target, cell.position);
                    cell.angle = delta[1].atan2(delta[0]);
                }
            }
            let speed = match mode.kind {
                CellKind::Swimmer | CellKind::Predator => mode.speed,
                CellKind::Feeder => mode.speed * 0.35,
                _ => 1.5,
            } / self.environment.viscosity;
            let direction = [cell.angle.cos(), cell.angle.sin()];
            for (axis, component) in direction.iter().enumerate() {
                cell.velocity[axis] = cell.velocity[axis] * 0.85 + component * speed * 0.15;
                cell.position[axis] += cell.velocity[axis] * DT;
            }
            confine(cell);
            if cell.energy >= mode.split_energy && children.len() < available {
                cell.energy = (cell.energy - 0.12) * 0.5;
                cell.age = 0.0;
                let parent_id = cell.id;
                let old_angle = cell.angle;
                let offset = cell.radius() + 0.5;
                let mut child = cell.clone();
                cell.mode = mode.daughters[0];
                cell.angle = old_angle - mode.split_angle;
                child.mode = mode.daughters[1];
                child.angle = old_angle + mode.split_angle;
                child.id = self.next_id;
                self.next_id += 1;
                for (axis, component) in direction.iter().enumerate() {
                    cell.position[axis] -= component * offset;
                    child.position[axis] += component * offset;
                }
                confine(cell);
                confine(&mut child);
                if mode.adhesion {
                    new_bonds.push(Bond {
                        a: parent_id,
                        b: child.id,
                    });
                }
                if self.random() < self.environment.mutation {
                    let target = (self.random() * MODE_COUNT as f32) as usize;
                    let adjustment = (self.random() - 0.5) * 0.4;
                    child.genome.modes[target].split_energy =
                        (child.genome.modes[target].split_energy + adjustment).clamp(1.4, 4.0);
                    if self.random() < 0.15 {
                        let kind = (self.random() * CellKind::ALL.len() as f32) as usize;
                        child.genome.modes[target].kind = CellKind::ALL[kind];
                    }
                }
                children.push(child);
            }
        }
        self.births += children.len() as u64;
        self.cells.extend(children);
        self.bonds.extend(new_bonds);
        self.resolve_contacts();
        self.resolve_bonds();
        let before = self.cells.len();
        self.cells
            .retain(|cell| cell.energy > 0.0 && cell.age < 180.0);
        self.deaths += (before - self.cells.len()) as u64;
        let ids: std::collections::HashSet<_> = self.cells.iter().map(|c| c.id).collect();
        self.bonds
            .retain(|bond| ids.contains(&bond.a) && ids.contains(&bond.b));
    }

    fn resolve_contacts(&mut self) {
        let grid = SpatialGrid::new(&self.cells);
        for i in 0..self.cells.len() {
            for j in grid.neighbors(self.cells[i].position) {
                if j <= i {
                    continue;
                }
                let (left, right) = self.cells.split_at_mut(j);
                let a = &mut left[i];
                let b = &mut right[0];
                let delta = subtract(b.position, a.position);
                let dist = length(delta);
                let contact = a.radius() + b.radius();
                if dist < contact {
                    let normal = if dist > 0.0001 {
                        [delta[0] / dist, delta[1] / dist]
                    } else {
                        [1.0, 0.0]
                    };
                    let push = (contact - dist) * 0.5;
                    for (axis, component) in normal.iter().enumerate() {
                        a.position[axis] -= component * push;
                        b.position[axis] += component * push;
                    }
                    if a.kind() == CellKind::Predator && b.kind() != CellKind::Predator {
                        transfer_energy(a, b);
                    } else if b.kind() == CellKind::Predator && a.kind() != CellKind::Predator {
                        transfer_energy(b, a);
                    }
                    confine(a);
                    confine(b);
                }
            }
        }
    }

    fn resolve_bonds(&mut self) {
        let indices: std::collections::HashMap<_, _> = self
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id, i))
            .collect();
        self.bonds.retain(|bond| {
            let (Some(&i), Some(&j)) = (indices.get(&bond.a), indices.get(&bond.b)) else {
                return false;
            };
            if i == j {
                return false;
            }
            let (i, j) = if i < j { (i, j) } else { (j, i) };
            let (left, right) = self.cells.split_at_mut(j);
            let a = &mut left[i];
            let b = &mut right[0];
            let delta = subtract(b.position, a.position);
            let dist = length(delta).max(0.001);
            if dist > 40.0 {
                return false;
            }
            let correction = (dist - a.radius() - b.radius() - 1.0) * 0.10;
            for (axis, component) in delta.iter().enumerate() {
                let shift = component / dist * correction;
                a.position[axis] += shift;
                b.position[axis] -= shift;
            }
            let transfer = (a.energy - b.energy) * 0.01;
            a.energy -= transfer;
            b.energy += transfer;
            confine(a);
            confine(b);
            true
        });
    }

    pub fn radius(&self) -> f32 {
        DISH_RADIUS
    }
}

fn transfer_energy(predator: &mut Cell, prey: &mut Cell) {
    let resistance = if prey.kind() == CellKind::Protective {
        0.1
    } else {
        1.0
    };
    let amount = (DT * 1.2 * resistance).min(prey.energy.max(0.0));
    prey.energy -= amount;
    predator.energy += amount * 0.75;
}

fn confine(cell: &mut Cell) {
    let radius = DISH_RADIUS - cell.radius();
    let dist = length(cell.position);
    if dist > radius {
        for axis in 0..2 {
            cell.position[axis] *= radius / dist;
            cell.velocity[axis] *= -0.5;
        }
        cell.angle += std::f32::consts::PI * 0.5;
    }
}

fn subtract(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(a: [f32; 2]) -> f32 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    length(subtract(a, b))
}

const GRID_WIDTH: usize = 25;
const GRID_SIZE: f32 = 20.0;

struct SpatialGrid {
    buckets: Vec<Vec<usize>>,
}

impl SpatialGrid {
    fn new(cells: &[Cell]) -> Self {
        let mut grid = Self {
            buckets: vec![Vec::new(); GRID_WIDTH * GRID_WIDTH],
        };
        for (index, cell) in cells.iter().enumerate() {
            let (x, y) = Self::coordinates(cell.position);
            grid.buckets[y * GRID_WIDTH + x].push(index);
        }
        grid
    }

    fn coordinates(position: [f32; 2]) -> (usize, usize) {
        let axis = |v: f32| {
            (((v + DISH_RADIUS) / GRID_SIZE).floor() as isize).clamp(0, GRID_WIDTH as isize - 1)
                as usize
        };
        (axis(position[0]), axis(position[1]))
    }

    fn neighbors(&self, position: [f32; 2]) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = Self::coordinates(position);
        (y.saturating_sub(1)..=(y + 1).min(GRID_WIDTH - 1)).flat_map(move |row| {
            (x.saturating_sub(1)..=(x + 1).min(GRID_WIDTH - 1))
                .flat_map(move |column| self.buckets[row * GRID_WIDTH + column].iter().copied())
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Experiment {
    pub version: u32,
    pub genome: Genome,
    pub world: World,
}

impl Experiment {
    pub fn new(genome: Genome, world: World) -> Self {
        Self {
            version: 1,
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
        serde_json::to_string_pretty(self).map_err(|e| format!("Cannot encode experiment: {e}"))
    }

    fn validate(&self) -> Result<(), String> {
        let range =
            |value: f32, min: f32, max: f32| value.is_finite() && (min..=max).contains(&value);
        let validate_genome = |genome: &Genome| {
            genome.name.len() <= 120
                && genome.modes.len() == MODE_COUNT
                && genome.modes.iter().all(|m| {
                    m.daughters.iter().all(|d| *d < MODE_COUNT)
                        && range(m.split_energy, 1.4, 4.0)
                        && range(m.split_angle, 0.0, std::f32::consts::PI)
                        && range(m.speed, 0.0, 60.0)
                })
        };
        let world = &self.world;
        let env = &world.environment;
        if self.version != 1 {
            return Err("Unsupported experiment version".into());
        }
        if !validate_genome(&self.genome)
            || !range(env.light, 0.0, 2.0)
            || !range(env.nutrients, 0.0, 3.0)
            || !range(env.mutation, 0.0, 0.25)
            || !range(env.viscosity, 0.3, 3.0)
            || !range(world.elapsed, 0.0, f32::MAX)
            || !range(world.food_budget, 0.0, 1.0)
            || world.rng == 0
            || world.next_id == u64::MAX
            || world.cells.len() > CELL_LIMIT
            || world.food.len() > 2000
            || world.bonds.len() > CELL_LIMIT * 2
        {
            return Err("Experiment contains invalid genome or environment values".into());
        }
        let mut ids = std::collections::HashSet::new();
        for cell in &world.cells {
            if cell.mode >= MODE_COUNT
                || !validate_genome(&cell.genome)
                || !range(cell.energy, 0.0, 100.0)
                || !range(cell.age, 0.0, 180.0)
                || !cell.angle.is_finite()
                || cell.velocity.iter().any(|v| !v.is_finite())
                || !cell.position.iter().all(|p| p.is_finite())
                || length(cell.position) > DISH_RADIUS
                || cell.id == 0
                || cell.id >= world.next_id
                || !ids.insert(cell.id)
            {
                return Err("Experiment contains invalid cell state".into());
            }
        }
        if world
            .food
            .iter()
            .any(|p| !p.iter().all(|v| v.is_finite()) || length(*p) > DISH_RADIUS)
            || world
                .bonds
                .iter()
                .any(|b| b.a == b.b || !ids.contains(&b.a) || !ids.contains(&b.b))
        {
            return Err("Experiment contains invalid food positions or cell bonds".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Challenge {
    Sunshine,
    Darkness,
    Partnership,
    Hunters,
}

impl Challenge {
    pub const ALL: [Self; 4] = [
        Self::Sunshine,
        Self::Darkness,
        Self::Partnership,
        Self::Hunters,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sunshine => "1. A little sunshine",
            Self::Darkness => "2. Life in the dark",
            Self::Partnership => "3. Better together",
            Self::Hunters => "4. Food chain",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Sunshine => "Grow at least 60 cells and sustain them for 10 seconds in sunlight.",
            Self::Darkness => {
                "Sustain 20 cells for 10 seconds without sunlight. Feeders can eat nutrients."
            }
            Self::Partnership => {
                "Sustain 10 swimmers and 10 photosynthetic cells with 10 bonds for 10 seconds."
            }
            Self::Hunters => "Sustain 8 predators and 20 other cells together for 10 seconds.",
        }
    }

    pub fn world(self) -> World {
        let mut world = World::empty();
        if self == Self::Darkness {
            world.environment.light = 0.0;
            world.environment.nutrients = 3.0;
        }
        world.feed(300);
        world
    }

    pub fn satisfied(self, world: &World) -> bool {
        let count = |kind| world.cells.iter().filter(|c| c.kind() == kind).count();
        match self {
            Self::Sunshine => world.cells.len() >= 60,
            Self::Darkness => world.cells.len() >= 20,
            Self::Partnership => {
                count(CellKind::Swimmer) >= 10
                    && count(CellKind::Photosynthetic) >= 10
                    && world.bonds.len() >= 10
            }
            Self::Hunters => {
                let predators = count(CellKind::Predator);
                predators >= 8 && world.cells.len() - predators >= 20
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunlight_drives_division_and_daughter_modes() {
        let mut world = World::empty();
        let mut genome = Genome::default();
        genome.modes[0].daughters = [1, 2];
        genome.modes[0].adhesion = true;
        world.seed(&genome, 0, [0.0; 2]);
        for _ in 0..240 {
            world.step();
        }
        assert_eq!(world.births, 1);
        assert_eq!(world.cells.len(), 2);
        assert_eq!(world.cells[0].mode, 1);
        assert_eq!(world.cells[1].mode, 2);
        assert_eq!(world.bonds.len(), 1);
    }

    #[test]
    fn starving_cells_die_and_food_supports_feeders() {
        let mut world = World::empty();
        world.environment.light = 0.0;
        world.seed(&Genome::default(), 0, [0.0; 2]);
        for _ in 0..1500 {
            world.step();
        }
        assert!(world.cells.is_empty());
        assert_eq!(world.deaths, 1);

        let mut world = World::empty();
        world.environment.light = 0.0;
        world.environment.nutrients = 0.0;
        world.seed(&Genome::preset(1), 0, [0.0; 2]);
        world.food = vec![[0.0; 2]; 5];
        for _ in 0..6 {
            world.step();
        }
        assert!(world.births > 0);
        assert!(world.food.len() < 5);
    }

    #[test]
    fn protective_cells_resist_predation() {
        let mut predator_world = World::empty();
        predator_world.seed(&Genome::preset(3), 0, [0.0; 2]);
        predator_world.seed(&Genome::default(), 0, [0.0; 2]);
        let mut protected_world = predator_world.clone();
        protected_world.cells[1].genome.modes[0].kind = CellKind::Protective;
        predator_world.resolve_contacts();
        protected_world.resolve_contacts();
        let normal_loss = 1.1 - predator_world.cells[1].energy;
        let protected_loss = 1.1 - protected_world.cells[1].energy;
        assert!(normal_loss > protected_loss * 9.0);
    }

    #[test]
    fn population_limit_and_dish_boundary_are_preserved() {
        let mut world = World::empty();
        assert_eq!(world.sprinkle(&Genome::default(), 0, 1200), CELL_LIMIT);
        for cell in &mut world.cells {
            cell.energy = 2.5;
        }
        for _ in 0..10 {
            world.step();
        }
        assert_eq!(world.cells.len(), CELL_LIMIT);
        assert!(
            world
                .cells
                .iter()
                .all(|c| length(c.position) + c.radius() <= DISH_RADIUS + 0.001)
        );
    }

    #[test]
    fn save_round_trip_preserves_deterministic_continuation() {
        let world = World::default();
        let json = Experiment::new(Genome::default(), world.clone())
            .to_json()
            .unwrap();
        let mut restored = Experiment::from_json(&json).unwrap().world;
        let mut original = world;
        for _ in 0..120 {
            restored.step();
            original.step();
        }
        assert_eq!(
            serde_json::to_string(&restored).unwrap(),
            serde_json::to_string(&original).unwrap()
        );
    }

    #[test]
    fn loading_rejects_bad_modes_versions_and_bonds() {
        let mut experiment = Experiment::new(Genome::default(), World::default());
        experiment.genome.modes[0].daughters[1] = MODE_COUNT;
        assert!(experiment.to_json().is_err());
        experiment.genome.modes[0].daughters[1] = 0;
        experiment.world.cells[0].mode = MODE_COUNT;
        let json = serde_json::to_string(&experiment).unwrap();
        assert!(Experiment::from_json(&json).is_err());
        experiment.world.cells[0].mode = 0;
        experiment.world.bonds.push(Bond { a: 1, b: 9999 });
        assert!(experiment.to_json().is_err());
        experiment.world.bonds.clear();
        experiment.version = 2;
        assert!(experiment.to_json().is_err());
    }

    #[test]
    fn all_challenges_are_solvable_with_the_eight_seed_budget() {
        for (index, challenge) in Challenge::ALL.into_iter().enumerate() {
            let mut world = challenge.world();
            if challenge == Challenge::Hunters {
                world.sprinkle(&Genome::default(), 0, 20);
            }
            world.sprinkle(&Genome::preset(index), 0, 8);
            let mut sustained_steps = 0;
            for _ in 0..10_800 {
                world.step();
                sustained_steps = if challenge.satisfied(&world) {
                    sustained_steps + 1
                } else {
                    0
                };
                if sustained_steps >= 601 {
                    break;
                }
            }
            assert!(
                sustained_steps >= 601,
                "{} not sustained: {} cells, {} bonds, {} swimmers, {} sun cells",
                challenge.name(),
                world.cells.len(),
                world.bonds.len(),
                world
                    .cells
                    .iter()
                    .filter(|c| c.kind() == CellKind::Swimmer)
                    .count(),
                world
                    .cells
                    .iter()
                    .filter(|c| c.kind() == CellKind::Photosynthetic)
                    .count()
            );
        }
    }
}
