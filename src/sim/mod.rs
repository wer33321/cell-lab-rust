pub mod challenges;
pub mod genome;
pub mod preview;
pub mod storage;
pub mod substrate;
pub mod world;

pub use challenges::{Challenge, Difficulty};
pub use genome::{
    CellKind, Genome, MODE_COUNT, Mode, NeuroMode, SecretionKind, SenseTarget, SignalChannel,
    snap_angle, snap_unit,
};
pub use preview::{PREVIEW_MAX_CELLS, PREVIEW_TOTAL_STEPS, simulate_preview};
pub use storage::{
    EXPERIMENT_VERSION, Experiment, PlateSummary, Profile, data_dir, list_saved_plates,
    load_plate_from, load_profile, plates_dir, profile_path, sanitize_filename, save_plate_to,
    save_profile,
};
pub use substrate::Substrate;
pub use world::{
    Bond, CELL_LIMIT, Cell, DISH_RADIUS, DT, FOOD_LIMIT, FoodParticle, Plume, SECONDS_PER_HOUR,
    World, distance, length, subtract, wrap_angle,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunlight_drives_division_and_daughter_modes() {
        let mut world = World::empty();
        let mut genome = Genome::default();
        genome.modes[0].daughters = [1, 2];
        genome.modes[0].make_adhesin = true;
        genome.modes[0].split_mass = 1.6;
        world.seed(&genome, 0, [0.0; 2]);
        for _ in 0..300 {
            world.step();
        }
        assert_eq!(world.births, 1);
        assert_eq!(world.cells.len(), 2);
        assert_eq!(world.cells[0].mode, 1);
        assert_eq!(world.cells[1].mode, 2);
        assert_eq!(world.bonds.len(), 1);
    }

    #[test]
    fn priority_weighted_nutrient_transfer_reaches_weighted_equilibrium() {
        let mut world = World::empty();
        world.substrate.light_amount = 0.0;
        world.substrate.salinity = 1.0;
        let mut genome = Genome::default();
        genome.modes[0].make_adhesin = true;
        genome.modes[0].daughters = [1, 2];
        genome.modes[0].split_mass = 1.4;
        genome.modes[1].nutrient_priority = 3.0;
        genome.modes[1].split_mass = 4.0;
        genome.modes[2].nutrient_priority = 1.0;
        genome.modes[2].split_mass = 4.0;
        world.seed(&genome, 0, [0.0; 2]);
        world.cells[0].mass = 1.5;
        world.step(); // divides into mode 1 (prio 3) and mode 2 (prio 1)
        assert_eq!(world.cells.len(), 2);
        assert_eq!(world.bonds.len(), 1);
        world.cells[0].mass = 1.2;
        world.cells[1].mass = 1.2;
        for _ in 0..180 {
            world.resolve_bonds();
        }
        assert!(
            world.cells[0].mass > world.cells[1].mass * 2.2,
            "high priority cell should hold ~3x mass: {:.2} vs {:.2}",
            world.cells[0].mass,
            world.cells[1].mass
        );
    }

    #[test]
    fn mirror_flips_handedness_of_child_angles() {
        let mut world = World::empty();
        let mut genome = Genome::default();
        genome.modes[0].make_adhesin = true;
        genome.modes[0].daughters = [0, 0];
        genome.modes[0].mirror = [false, true];
        genome.modes[0].split_angle = 0.5;
        genome.modes[0].split_mass = 1.2;
        world.seed_with_angle(&genome, 0, [0.0; 2], Some(0.0));
        world.cells[0].mass = 1.3;
        world.step();
        assert_eq!(world.cells.len(), 2);
        assert!(!world.cells[0].mirrored);
        assert!(world.cells[1].mirrored);
    }

    #[test]
    fn keratinocyte_protects_bonded_neighbor_from_predation_and_virus() {
        // Unprotected Photocyte vs Devorocyte
        let mut w_unprot = World::empty();
        w_unprot.seed(&Genome::preset(6), 0, [0.0; 2]);
        w_unprot.seed(&Genome::preset(0), 0, [1.0, 0.0]);
        let start_m = w_unprot.cells[1].mass;
        w_unprot.resolve_contacts();
        let unprot_loss = start_m - w_unprot.cells[1].mass;

        // Photocyte bonded to a Keratinocyte
        let mut w_prot = World::empty();
        w_prot.seed(&Genome::preset(6), 0, [0.0; 2]);
        w_prot.seed(&Genome::preset(0), 0, [1.0, 0.0]);
        let mut ker_g = Genome::default();
        ker_g.modes[0] = Mode::with_kind(CellKind::Keratinocyte);
        w_prot.seed(&ker_g, 0, [20.0, 0.0]);
        let photo_id = w_prot.cells[1].id;
        let ker_id = w_prot.cells[2].id;
        w_prot.bonds.push(Bond {
            a: photo_id,
            b: ker_id,
            anchor_a: 0.0,
            anchor_b: std::f32::consts::PI,
            rest_gap: 1.0,
            stiffness: 0.5,
        });
        let start_m2 = w_prot.cells[1].mass;
        w_prot.resolve_contacts();
        let prot_loss = start_m2 - w_prot.cells[1].mass;
        assert!(
            unprot_loss > prot_loss * 10.0,
            "keratinocyte neighbor should be shielded: unprot={unprot_loss:.4}, prot={prot_loss:.4}"
        );
    }

    #[test]
    fn coated_food_requires_lipase_secrocyte_for_full_digestion() {
        let mut world = World::empty();
        world.substrate.light_amount = 0.0;
        world.substrate.nutrient_rate = 0.0;
        world.substrate.nutrient_coating = 0.9;
        world.food.push(FoodParticle {
            pos: [0.0, 0.0],
            vel: [0.0; 2],
            mass: 0.8,
            coating: 0.9,
        });
        let mut sec_g = Genome::default();
        sec_g.modes[0] = Mode::with_kind(CellKind::Secrocyte);
        sec_g.modes[0].secretion = SecretionKind::CoatingDissolver;
        world.seed(&sec_g, 0, [5.0, 0.0]);
        for _ in 0..90 {
            world.step();
        }
        assert!(
            world.food[0].coating < 0.2,
            "lipase plume should dissolve food coating, got {}",
            world.food[0].coating
        );
    }

    #[test]
    fn stereocyte_emits_signed_signal_for_food_gradient() {
        let mut world = World::empty();
        world.substrate.light_amount = 0.0;
        world.substrate.nutrient_rate = 0.0;
        let mut g = Genome::default();
        g.modes[0] = Mode::with_kind(CellKind::Stereocyte);
        g.modes[0].sense_target = SenseTarget::Food;
        g.modes[0].signal_out = SignalChannel::S1;
        g.modes[0].signal_gain = 2.0;
        // Facing +x (angle 0); right-hand side is +y
        world.seed_with_angle(&g, 0, [0.0, 0.0], Some(0.0));
        world.food.push(FoodParticle {
            pos: [0.0, 20.0],
            vel: [0.0; 2],
            mass: 1.0,
            coating: 0.0,
        });
        for _ in 0..10 {
            world.step();
        }
        assert!(
            world.cells[0].signals[0] > 0.2,
            "food on right should yield positive S1 signal, got {}",
            world.cells[0].signals[0]
        );
    }

    #[test]
    fn ciliocyte_sweeps_nearby_food_particles() {
        let mut world = World::empty();
        world.substrate.light_amount = 0.0;
        world.substrate.nutrient_rate = 0.0;
        let mut g = Genome::default();
        g.modes[0] = Mode::with_kind(CellKind::Ciliocyte);
        g.modes[0].swim_force = 1.0;
        world.seed(&g, 0, [0.0, 0.0]);
        world.food.push(FoodParticle {
            pos: [12.0, 0.0],
            vel: [0.0; 2],
            mass: 0.5,
            coating: 0.0,
        });
        for _ in 0..10 {
            world.step();
        }
        assert!(
            world.food[0].pos[1].abs() > 0.3,
            "ciliocyte should push nearby food tangentially, pos={:?}",
            world.food[0].pos
        );
    }

    #[test]
    fn genome_preview_grows_multicellular_structure() {
        let preview = simulate_preview(&Genome::preset(3), 1.0);
        assert!(preview.cells.len() >= 10);
        assert!(preview.bonds.len() >= 9);
    }

    #[test]
    fn population_limit_and_dish_boundary_are_preserved() {
        let mut world = World::empty();
        assert_eq!(world.sprinkle(&Genome::default(), 0, 1500), CELL_LIMIT);
        for cell in &mut world.cells {
            cell.mass = 2.5;
        }
        for _ in 0..10 {
            world.step();
        }
        assert_eq!(world.cells.len(), CELL_LIMIT);
        assert!(
            world
                .cells
                .iter()
                .all(|c| length(c.pos) + c.radius() <= DISH_RADIUS + 0.01)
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
        let mut exp = Experiment::new(Genome::default(), World::default());
        exp.genome.modes[0].daughters[1] = MODE_COUNT;
        assert!(exp.to_json().is_err());
        exp.genome.modes[0].daughters[1] = 0;
        exp.world.cells[0].mode = MODE_COUNT;
        let json = serde_json::to_string(&exp).unwrap();
        assert!(Experiment::from_json(&json).is_err());
        exp.world.cells[0].mode = 0;
        exp.world.bonds.push(Bond {
            a: 1,
            b: 9999,
            anchor_a: 0.0,
            anchor_b: 0.0,
            rest_gap: 0.0,
            stiffness: 0.5,
        });
        assert!(exp.to_json().is_err());
        exp.world.bonds.clear();
        exp.version = 99;
        assert!(exp.to_json().is_err());
    }

    #[test]
    fn legacy_cell_type_names_still_load() {
        let kind: CellKind = serde_json::from_str("\"Swimmer\"").unwrap();
        assert_eq!(kind, CellKind::Flagellocyte);
    }

    #[test]
    fn all_twelve_challenges_are_solvable_within_seed_budget() {
        let mut failures = Vec::new();
        for challenge in Challenge::ALL {
            let mut world = challenge.world();
            let preset = Genome::preset(challenge.suggested_preset());
            world.sprinkle(&preset, preset.initial_mode, challenge.seed_limit());
            let mut sustained = 0;
            for _ in 0..12_600 {
                world.step();
                sustained = if challenge.satisfied(&world) {
                    sustained + 1
                } else {
                    0
                };
                if sustained >= 601 {
                    break;
                }
            }
            if sustained < 601 {
                failures.push(format!(
                    "{} -> {} cells, {} bonds, nitrates {:.1}, kinds {:?}",
                    challenge.name(),
                    world.cells.len(),
                    world.bonds.len(),
                    world.nitrates,
                    CellKind::ALL
                        .iter()
                        .map(|k| (
                            k.name(),
                            world.cells.iter().filter(|c| c.kind() == *k).count()
                        ))
                        .filter(|(_, n)| *n > 0)
                        .collect::<Vec<_>>()
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "Unsolved challenges:\n{}",
            failures.join("\n")
        );
    }
}
