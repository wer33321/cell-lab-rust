use crate::sim::genome::Genome;
use crate::sim::substrate::{PhysicsModel, Substrate};
use crate::sim::world::{CELL_LIMIT, DT, World};

pub const PREVIEW_MAX_CELLS: usize = 44;
pub const PREVIEW_TOTAL_STEPS: usize = 420;

/// Runs a deterministic miniature development simulation for the Genome tab preview.
/// All cells receive generous uniform growth energy so multicellular layouts can be
/// inspected cleanly at any point on the timeline (0.0..=1.0), regardless of cell type.
pub fn simulate_preview(genome: &Genome, timeline: f32) -> World {
    simulate_preview_with_physics(genome, timeline, PhysicsModel::Calibrated)
}

pub fn simulate_preview_with_physics(
    genome: &Genome,
    timeline: f32,
    physics_model: PhysicsModel,
) -> World {
    let mut world = initial_preview(genome, physics_model);
    for _ in 0..timeline_step(timeline) {
        advance_preview(&mut world);
    }
    world
}

fn initial_preview(genome: &Genome, physics_model: PhysicsModel) -> World {
    let mut sub = Substrate {
        physics_model,
        light_amount: 1.8,
        light_range: 1.0,
        nutrient_rate: 0.0,
        cell_aging: false,
        viscosity: 1.6,
        dynamic_friction: 0.08,
        static_friction: 0.0,
        ..Substrate::default()
    };
    sub.name = "Preview".into();
    let mut world = World::from_substrate(sub);
    let angle = if physics_model.is_legacy() {
        -std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    world.seed_with_angle(genome, genome.initial_mode, [0.0, 0.0], Some(angle));
    world
}

fn timeline_step(timeline: f32) -> usize {
    (timeline.clamp(0.0, 1.0) * PREVIEW_TOTAL_STEPS as f32).round() as usize
}

fn advance_preview(world: &mut World) {
    // Feed every preview cell uniformly so non-photocytes (Phagocytes, Devorocytes, etc.)
    // also grow and divide cleanly inside the Genome Preview canvas!
    let grow_allowed = world.cells.len() < PREVIEW_MAX_CELLS;
    if grow_allowed {
        for cell in &mut world.cells {
            let split_m = cell.mode_ref().split_mass;
            if cell.mass < split_m + 0.05 {
                cell.mass += 0.42 * DT;
            }
        }
    }
    world.step_with_limit(if world.substrate.physics_model.is_legacy() {
        CELL_LIMIT
    } else {
        PREVIEW_MAX_CELLS
    });
    if world.cells.len() >= PREVIEW_MAX_CELLS {
        // Let bonds settle smoothly without spawning further cells
        for cell in &mut world.cells {
            let cap = cell.mode_ref().split_mass - 0.15;
            cell.mass = cell.mass.min(cap);
        }
    }
}

#[derive(Default)]
pub struct DevelopmentPreview {
    genome: Option<Genome>,
    world: Option<World>,
    step: usize,
    checkpoints: Vec<(usize, World)>,
}

impl DevelopmentPreview {
    pub fn seek(&mut self, genome: &Genome, timeline: f32) -> &World {
        self.seek_with_physics(genome, timeline, PhysicsModel::Calibrated)
    }

    pub fn seek_with_physics(
        &mut self,
        genome: &Genome,
        timeline: f32,
        physics_model: PhysicsModel,
    ) -> &World {
        let target = timeline_step(timeline);
        if self.genome.as_ref() != Some(genome)
            || self
                .world
                .as_ref()
                .is_none_or(|world| world.substrate.physics_model != physics_model)
        {
            let initial = initial_preview(genome, physics_model);
            self.checkpoints.clear();
            self.checkpoints.push((0, initial.clone()));
            self.world = Some(initial);
            self.genome = Some(genome.clone());
            self.step = 0;
        }
        let (step, world) = self
            .checkpoints
            .iter()
            .rev()
            .find(|(step, _)| *step <= target)
            .expect("initial preview checkpoint");
        if target < self.step || *step > self.step {
            self.world = Some(world.clone());
            self.step = *step;
        }
        let world = self.world.as_mut().expect("initialized preview");
        while self.step < target {
            advance_preview(world);
            self.step += 1;
            if self.step.is_multiple_of(30)
                && self
                    .checkpoints
                    .last()
                    .is_none_or(|(step, _)| *step < self.step)
            {
                self.checkpoints.push((self.step, world.clone()));
            }
        }
        world
    }
}
