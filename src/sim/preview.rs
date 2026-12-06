use crate::sim::genome::Genome;
use crate::sim::substrate::Substrate;
use crate::sim::world::{DT, World};
use std::f32::consts::FRAC_PI_2;

pub const PREVIEW_MAX_CELLS: usize = 44;
pub const PREVIEW_TOTAL_STEPS: usize = 420;

/// Runs a deterministic miniature development simulation for the Genome tab preview.
/// All cells receive generous uniform growth energy so multicellular layouts can be
/// inspected cleanly at any point on the timeline (0.0..=1.0), regardless of cell type.
pub fn simulate_preview(genome: &Genome, timeline: f32) -> World {
    let mut sub = Substrate {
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
    // Start upright (-PI/2) at center for clear symmetrical preview reading
    world.seed_with_angle(genome, genome.initial_mode, [0.0, 0.0], Some(-FRAC_PI_2));

    let target_steps = (timeline.clamp(0.0, 1.0) * PREVIEW_TOTAL_STEPS as f32).round() as usize;
    for _ in 0..target_steps {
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
        world.step();
        if world.cells.len() >= PREVIEW_MAX_CELLS {
            // Let bonds settle smoothly without spawning further cells
            for cell in &mut world.cells {
                let cap = cell.mode_ref().split_mass - 0.15;
                cell.mass = cell.mass.min(cap);
            }
        }
    }
    world
}
