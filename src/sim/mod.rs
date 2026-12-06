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
pub use preview::{
    DevelopmentPreview, PREVIEW_MAX_CELLS, PREVIEW_TOTAL_STEPS, simulate_preview,
    simulate_preview_with_physics,
};
pub use storage::{
    EXPERIMENT_VERSION, Experiment, PlateSummary, Profile, data_dir, list_saved_plates,
    load_plate_from, load_profile, plates_dir, profile_path, sanitize_filename, save_plate_to,
    save_profile,
};
pub use substrate::{CellTuning, MAX_CELL_TUNING, PhysicsModel, Substrate};
pub use world::{
    Bond, CELL_LIMIT, Cell, DISH_RADIUS, DT, FOOD_LIMIT, FoodParticle, Plume, SECONDS_PER_HOUR,
    World, distance, length, subtract, wrap_angle,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn signaling_world(kinds: &[CellKind]) -> World {
        let mut world = World::from_substrate(Substrate {
            light_amount: 0.0,
            nutrient_rate: 0.0,
            cell_aging: false,
            ..Substrate::default()
        });
        for (i, &kind) in kinds.iter().enumerate() {
            let mut genome = Genome::default();
            genome.modes[0] = Mode::with_kind(kind);
            genome.modes[0].split_mass = 4.5;
            genome.modes[0].signal_out = SignalChannel::S1;
            genome.modes[0].neuro_mode = NeuroMode::Steady;
            world.seed_with_angle(&genome, 0, [i as f32 * 16.0, 0.0], Some(0.0));
            world.cells[i].mass = 0.5;
            if i > 0 {
                world.bonds.push(Bond {
                    a: world.cells[0].id,
                    b: world.cells[i].id,
                    anchor_a: 0.0,
                    anchor_b: std::f32::consts::PI,
                    rest_gap: 2.0,
                    stiffness: 0.0,
                });
            }
        }
        world
    }

    #[test]
    fn calibrated_signal_decay_and_diffusion_match_reference_kinetics() {
        let dt = DT as f64 / 4.0;
        let common = (1.0 - 5.0 * dt).powi(4);
        let difference = (1.0 - 15.0 * dt).powi(4);
        for kind in [CellKind::Photocyte, CellKind::Lipocyte] {
            let mut world = signaling_world(&[CellKind::Photocyte, kind]);
            world.cells[0].signals[0] = 1.0;
            world.step();
            let expected = if kind == CellKind::Lipocyte {
                [common, 0.0]
            } else {
                [(common + difference) / 2.0, (common - difference) / 2.0]
            };
            for (cell, expected) in world.cells.iter().zip(expected) {
                assert!((cell.signals[0] as f64 - expected).abs() < 0.000001);
            }
        }
    }

    #[test]
    fn calibrated_signal_transport_is_symmetric_and_independent_of_bond_order() {
        let mut world = signaling_world(&[CellKind::Photocyte; 3]);
        world.cells[0].signals[0] = 1.0;
        let mut reversed = world.clone();
        reversed.cells.reverse();
        reversed.bonds.reverse();
        world.step();
        reversed.step();
        assert!(world.cells[1].signals[0] > 0.0);
        assert!((world.cells[1].signals[0] - world.cells[2].signals[0]).abs() < 0.000001);
        for cell in &world.cells {
            let other = reversed.cells.iter().find(|c| c.id == cell.id).unwrap();
            assert!((cell.signals[0] - other.signals[0]).abs() < 0.000001);
        }
    }

    #[test]
    fn calibrated_signal_generation_has_a_finite_response_and_survives_save_load() {
        let mut world = signaling_world(&[CellKind::Neurocyte]);
        world.step();
        let expected = 0.65 * (1.0 - (1.0 - 5.0 * DT as f64 / 4.0).powi(4));
        assert!((world.cells[0].signals[0] as f64 - expected).abs() < 0.000001);
        let saved = Experiment::new(Genome::default(), world.clone())
            .to_json()
            .unwrap();
        let mut restored = Experiment::from_json(&saved).unwrap().world;
        for _ in 0..120 {
            world.step();
            restored.step();
        }
        assert!((world.cells[0].signals[0] - 0.65).abs() < 0.0001);
        assert_eq!(
            serde_json::to_value(&world).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
    }

    #[test]
    fn light_range_matches_reference_field_samples() {
        let samples = [
            (0.0, [0.0, 0.0], 0.0),
            (0.25, [0.0, 0.0], 0.015625),
            (0.25, [0.0, -0.5], 0.1),
            (0.25, [0.3, -0.4], 0.088),
            (0.25, [0.0, 0.5], 0.0),
            (0.5, [0.0, 0.0], 0.125),
            (0.5, [0.0, -0.5], 1.0 / 3.0),
            (0.5, [1.0, 0.0], 0.5),
            (0.5, [0.0, -1.0], 1.0),
            (0.5, [0.0, 1.0], 0.0),
            (0.75, [0.0, 1.0], 0.5),
            (0.99, [0.0, 0.0], 0.970299),
            (1.0, [0.3, -0.4], 1.0),
        ];
        for light_amount in [0.3, 1.0, 2.0] {
            for (light_range, position, expected) in samples {
                let substrate = Substrate {
                    light_amount,
                    light_range,
                    ..Substrate::default()
                };
                let actual = substrate.light_at(
                    [position[0] * DISH_RADIUS, position[1] * DISH_RADIUS],
                    DISH_RADIUS,
                );
                assert!(
                    (actual - expected * light_amount).abs() < 0.00001,
                    "range={light_range}, position={position:?}: {actual} != {}",
                    expected * light_amount
                );
            }
        }
    }

    #[test]
    fn rotating_light_moves_the_field_without_jumping_when_stopped() {
        let mut world = World::from_substrate(Substrate {
            light_range: 0.5,
            light_rotation: std::f32::consts::FRAC_PI_4,
            nutrient_rate: 0.0,
            ..Substrate::default()
        });
        let sample = |world: &World, pos| {
            world
                .substrate
                .light_at_direction(pos, DISH_RADIUS, world.light_direction())
        };
        assert!((sample(&world, [0.0, -DISH_RADIUS]) - 1.0).abs() < 0.00001);
        for _ in 0..120 {
            world.step();
        }
        assert!((sample(&world, [-DISH_RADIUS, 0.0]) - 1.0).abs() < 0.00001);
        assert!(sample(&world, [DISH_RADIUS, 0.0]) < 0.00001);
        assert!((sample(&world, [0.0, -DISH_RADIUS]) - 0.5).abs() < 0.00001);
        let direction = world.light_direction();
        world.substrate.light_rotation = 0.0;
        for _ in 0..120 {
            world.step();
        }
        assert_eq!(world.light_direction(), direction);
        world.sterilize();
        assert!((sample(&world, [0.0, -DISH_RADIUS]) - 1.0).abs() < 0.00001);
    }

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
    fn forty_modes_work_in_division_preview_and_saved_experiments() {
        let mut genome = Genome::default();
        assert_eq!(genome.modes.len(), 40);
        genome.initial_mode = 39;
        genome.modes[39].daughters = [38, 39];
        genome.modes[39].split_mass = 1.4;
        let mut world = World::empty();
        world.seed(&genome, genome.initial_mode, [0.0; 2]);
        world.cells[0].mass = 1.8;
        world.cells[0].age = 1.0;
        world.step();
        assert_eq!(
            world.cells.iter().map(|cell| cell.mode).collect::<Vec<_>>(),
            [38, 39]
        );
        let experiment = Experiment::new(genome.clone(), world);
        let loaded = Experiment::from_json(&experiment.to_json().unwrap()).unwrap();
        assert_eq!(loaded.genome, genome);
        assert_eq!(loaded.world.cells[1].mode, 39);
        let preview = simulate_preview(&genome, 0.6);
        assert!(preview.cells.len() > 1);
        assert!(preview.cells.iter().all(|cell| cell.mode >= 38));
    }

    #[test]
    fn calibrated_division_waits_for_maturity_and_resets_daughter_ages() {
        let mut genome = Genome::default();
        genome.modes[0].split_mass = 0.8;
        let mut world = World::from_substrate(Substrate {
            light_amount: 0.0,
            nutrient_rate: 0.0,
            cell_aging: false,
            ..Substrate::default()
        });
        world.seed(&genome, 0, [0.0; 2]);
        world.cells[0].mass = 2.0;
        let mut legacy = world.clone();
        legacy.set_physics_model(PhysicsModel::LegacyV03);
        legacy.step();
        assert_eq!(legacy.cells.len(), 2);

        for _ in 0..29 {
            world.step();
            assert_eq!(world.cells.len(), 1);
        }
        let mut at_threshold = world.clone();
        at_threshold.cells[0].age = 0.5 - DT;
        at_threshold.step();
        assert_eq!(at_threshold.cells.len(), 1);
        at_threshold.step();
        assert_eq!(at_threshold.cells.len(), 2);
        for _ in 0..3 {
            if world.cells.len() == 2 {
                break;
            }
            world.step();
        }
        assert_eq!(world.cells.len(), 2);
        assert!((0.5..=0.5 + 2.0 * DT).contains(&world.elapsed));
        assert!(world.cells.iter().all(|cell| cell.age == 0.0));
        for _ in 0..12 {
            world.step();
        }
        assert_eq!(world.cells.len(), 2);
    }

    #[test]
    fn reported_immobile_food_ignores_gravity_and_residual_velocity() {
        let mut world = World::from_substrate(Substrate {
            gravity: 1.0,
            nutrient_rate: 0.0,
            mobile_food: false,
            ..Substrate::default()
        });
        world.food.push(FoodParticle {
            pos: [20.0, -30.0],
            vel: [4.0, 12.0],
            mass: 0.5,
            coating: 0.0,
        });
        for _ in 0..60 {
            world.step();
        }
        assert_eq!(world.food[0].pos, [20.0, -30.0]);
        assert_eq!(world.food[0].vel, [0.0; 2]);
        world.substrate.mobile_food = true;
        for _ in 0..60 {
            world.step();
        }
        assert!(world.food[0].pos[1] > -30.0);
    }

    #[test]
    fn long_superspeed_runs_keep_time_and_cell_age_advancing_after_save_load() {
        let mut world = World::from_substrate(Substrate {
            nutrient_rate: 0.0,
            light_amount: 0.0,
            cell_aging: false,
            ..Substrate::default()
        });
        let mut genome = Genome::default();
        genome.modes[0].split_mass = 4.0;
        world.seed(&genome, 0, [0.0; 2]);
        world.elapsed = 524288.0;
        world.cells[0].age = world.elapsed;
        let start = world.elapsed;
        for _ in 0..20 {
            world.step();
        }
        assert!(world.elapsed > start + 0.25);
        assert!(world.cells[0].age > start + 0.25);
        let json = Experiment::new(genome, world.clone()).to_json().unwrap();
        let mut restored = Experiment::from_json(&json).unwrap().world;
        for _ in 0..100 {
            world.step();
            restored.step();
        }
        assert!((world.elapsed - start - 2.0).abs() < 0.1);
        assert!((world.cells[0].age - start - 2.0).abs() < 0.1);
        assert_eq!(
            serde_json::to_string(&restored).unwrap(),
            serde_json::to_string(&world).unwrap()
        );
    }

    #[test]
    fn reported_division_separates_daughters_with_conserved_momentum() {
        let mut world = World::from_substrate(Substrate {
            light_amount: 0.0,
            nutrient_rate: 0.0,
            viscosity: 0.0,
            dynamic_friction: 0.0,
            static_friction: 1.0,
            cell_aging: false,
            ..Substrate::default()
        });
        let mut genome = Genome::default();
        genome.modes[0].make_adhesin = false;
        genome.modes[0].split_mass = 0.8;
        genome.modes[0].split_ratio = 0.2;
        genome.modes[0].daughters = [1, 2];
        genome.modes[1].split_mass = 4.0;
        genome.modes[2].split_mass = 4.0;
        world.seed_with_angle(&genome, 0, [0.0; 2], Some(0.0));
        world.cells[0].mass = 2.0;
        world.cells[0].age = 1.0;
        world.step();
        assert_eq!(world.cells.len(), 2);
        let a = &world.cells[0];
        let b = &world.cells[1];
        assert!(a.vel[0] < -1.0 && b.vel[0] > 1.0);
        assert!((a.mass * a.vel[0] + b.mass * b.vel[0]).abs() < 0.0001);
        let separation = distance(a.pos, b.pos);
        assert!(separation < a.radius() + b.radius());
        for _ in 0..30 {
            world.step();
        }
        assert!(distance(world.cells[0].pos, world.cells[1].pos) > separation + 5.0);
    }

    fn tuning_world(kind: CellKind) -> World {
        let mut world = World::from_substrate(Substrate {
            nutrient_rate: 0.0,
            light_amount: 0.0,
            viscosity: 0.0,
            dynamic_friction: 0.0,
            static_friction: 0.0,
            cell_aging: false,
            ..Substrate::default()
        });
        let mut genome = Genome::default();
        genome.modes[0] = Mode::with_kind(kind);
        genome.modes[0].split_mass = 4.5;
        world.seed_with_angle(&genome, 0, [0.0; 2], Some(0.0));
        world.cells[0].mass = 1.0;
        world
    }

    #[test]
    fn cell_upkeep_is_adjustable_for_every_type_without_changing_others() {
        for kind in CellKind::ALL {
            let mut normal = tuning_world(kind);
            let mut no_upkeep = normal.clone();
            no_upkeep.substrate.cell_tuning.upkeep.insert(kind, 0.0);
            normal.step();
            no_upkeep.step();
            assert!(
                no_upkeep.cells[0].mass > normal.cells[0].mass,
                "{} upkeep had no effect",
                kind.name()
            );
            let mut other_kind = tuning_world(kind);
            let mut unchanged = other_kind.clone();
            let other = CellKind::ALL.into_iter().find(|&k| k != kind).unwrap();
            other_kind.substrate.cell_tuning.upkeep.insert(other, 0.0);
            other_kind.step();
            unchanged.step();
            assert_eq!(other_kind.cells[0].mass, unchanged.cells[0].mass);
        }
    }

    #[test]
    fn division_tuning_controls_force_and_mass_cost() {
        let mut initial = tuning_world(CellKind::Photocyte);
        initial.cells[0].genome.modes[0].split_mass = 0.8;
        initial.cells[0].genome.modes[0].make_adhesin = false;
        initial.cells[0].mass = 2.0;
        initial.cells[0].age = 1.0;
        let mut no_force = initial.clone();
        no_force.substrate.cell_tuning.division_force = 0.0;
        let mut no_cost = initial.clone();
        no_cost.substrate.cell_tuning.division_cost = 0.0;
        initial.step();
        no_force.step();
        no_cost.step();
        assert_eq!(initial.cells.len(), 2);
        let relative = |world: &World| world.cells[1].vel[0] - world.cells[0].vel[0];
        assert!(relative(&initial) > 1.0);
        assert!(relative(&no_force).abs() < 0.00001);
        assert!(
            no_cost.cells.iter().map(|c| c.mass).sum::<f32>()
                > initial.cells.iter().map(|c| c.mass).sum::<f32>() + 0.08
        );
    }

    #[test]
    fn cell_ability_tuning_changes_live_simulation() {
        let mut photo = tuning_world(CellKind::Photocyte);
        photo.substrate.light_amount = 1.0;
        let mut no_photo = photo.clone();
        no_photo.substrate.cell_tuning.photosynthesis = 0.0;
        photo.step();
        no_photo.step();
        assert!(photo.cells[0].mass > no_photo.cells[0].mass);

        let mut feeder = tuning_world(CellKind::Phagocyte);
        feeder.food.push(FoodParticle {
            pos: [0.0; 2],
            vel: [0.0; 2],
            mass: 0.5,
            coating: 0.0,
        });
        let mut no_yield = feeder.clone();
        no_yield.substrate.cell_tuning.digestion = 0.0;
        feeder.step();
        no_yield.step();
        assert!(feeder.cells[0].mass > no_yield.cells[0].mass + 0.5);
        assert!(no_yield.food.is_empty());

        let mut swimmer = tuning_world(CellKind::Flagellocyte);
        let mut no_thrust = swimmer.clone();
        no_thrust.substrate.cell_tuning.flagellum_thrust = 0.0;
        swimmer.step();
        no_thrust.step();
        assert!(swimmer.cells[0].vel[0] > no_thrust.cells[0].vel[0]);

        let mut cilia = tuning_world(CellKind::Ciliocyte);
        cilia.food.push(FoodParticle {
            pos: [10.0, 0.0],
            vel: [0.0; 2],
            mass: 0.5,
            coating: 0.0,
        });
        let mut no_cilia = cilia.clone();
        no_cilia.substrate.cell_tuning.cilia_strength = 0.0;
        no_cilia.substrate.cell_tuning.cilia_thrust = 0.0;
        cilia.step();
        no_cilia.step();
        assert!(cilia.food[0].vel[1].abs() > 0.01);
        assert_eq!(no_cilia.food[0].vel, [0.0; 2]);
        assert!(cilia.cells[0].vel[0] > no_cilia.cells[0].vel[0]);

        let mut swimmer_cheap = tuning_world(CellKind::Flagellocyte);
        swimmer_cheap.cells[0].genome.modes[0].swim_force = 1.0;
        let mut swimmer_full = swimmer_cheap.clone();
        swimmer_cheap.substrate.cell_tuning.flagellum_swim_upkeep = 0.0;
        swimmer_cheap.step();
        swimmer_full.step();
        assert!(swimmer_cheap.cells[0].mass > swimmer_full.cells[0].mass);

        let mut instant_split = tuning_world(CellKind::Photocyte);
        instant_split.cells[0].genome.modes[0].split_mass = 0.8;
        instant_split.cells[0].mass = 2.0;
        instant_split.substrate.cell_tuning.division_min_age = 0.0;
        instant_split.step();
        assert_eq!(instant_split.cells.len(), 2);

        let mut fast_decay = signaling_world(&[CellKind::Photocyte, CellKind::Photocyte]);
        fast_decay.cells[0].signals[0] = 1.0;
        let mut no_decay = fast_decay.clone();
        no_decay.substrate.cell_tuning.signal_decay = 0.0;
        no_decay.substrate.cell_tuning.signal_diffusion = 0.0;
        fast_decay.step();
        no_decay.step();
        assert_eq!(no_decay.cells[0].signals[0], 1.0);
        assert_eq!(no_decay.cells[1].signals[0], 0.0);
        assert!(fast_decay.cells[0].signals[0] < 1.0);
        assert!(fast_decay.cells[1].signals[0] > 0.0);

        let mut high_storage = tuning_world(CellKind::Lipocyte);
        high_storage.substrate.cell_tuning.mass_storage = MAX_CELL_TUNING;
        high_storage.substrate.cell_tuning.lipocyte_storage = MAX_CELL_TUNING;
        high_storage.cells[0].mass = 150.0;
        high_storage.step();
        assert!(high_storage.cells[0].mass <= 100.0);
        assert!(
            Experiment::new(Genome::default(), high_storage)
                .to_json()
                .is_ok()
        );

        let mut nitro = tuning_world(CellKind::Nitrocyte);
        nitro.substrate.nitrates_enabled = true;
        let mut no_nitro = nitro.clone();
        no_nitro.substrate.cell_tuning.nitrate_fixation = 0.0;
        no_nitro.substrate.cell_tuning.nitrocyte_energy = 0.0;
        nitro.step();
        no_nitro.step();
        assert!(nitro.nitrates > no_nitro.nitrates);
        assert!(nitro.cells[0].mass > no_nitro.cells[0].mass);

        let mut sensor = tuning_world(CellKind::Senseocyte);
        sensor.substrate.light_amount = 1.0;
        sensor.cells[0].genome.modes[0].sense_target = SenseTarget::Light;
        sensor.cells[0].genome.modes[0].signal_out = SignalChannel::S1;
        let mut no_sense = sensor.clone();
        no_sense.substrate.cell_tuning.sensing = 0.0;
        sensor.step();
        no_sense.step();
        assert!(sensor.cells[0].signals[0] > 0.0);
        assert_eq!(no_sense.cells[0].signals[0], 0.0);
    }

    #[test]
    fn attack_infection_and_muscle_tuning_change_interactions() {
        let mut predator = tuning_world(CellKind::Devorocyte);
        let mut victim = Genome {
            name: "Victim".into(),
            ..Genome::default()
        };
        victim.modes[0].split_mass = 4.5;
        predator.seed_with_angle(&victim, 0, [5.0, 0.0], Some(0.0));
        let mut no_attack = predator.clone();
        no_attack.substrate.cell_tuning.predation = 0.0;
        predator.resolve_contacts();
        no_attack.resolve_contacts();
        assert!(predator.cells[1].mass < no_attack.cells[1].mass);

        let mut virus = tuning_world(CellKind::Virocyte);
        virus.seed_with_angle(&victim, 0, [5.0, 0.0], Some(0.0));
        let original_strain = virus.cells[1].strain_id;
        let mut no_infection = virus.clone();
        virus.substrate.cell_tuning.infection_chance = 1000.0;
        no_infection.substrate.cell_tuning.infection_chance = 0.0;
        virus.resolve_contacts();
        no_infection.resolve_contacts();
        assert_eq!(virus.cells[1].strain_id, virus.cells[0].strain_id);
        assert_eq!(no_infection.cells[1].strain_id, original_strain);

        let mut muscle = signaling_world(&[CellKind::Myocyte, CellKind::Photocyte]);
        muscle.cells[0].genome.modes[0].signal_in = SignalChannel::S1;
        muscle.cells[0].signals[0] = 1.0;
        let mut no_muscle = muscle.clone();
        no_muscle.substrate.cell_tuning.muscle_strength = 0.0;
        muscle.resolve_bonds();
        no_muscle.resolve_bonds();
        assert_ne!(muscle.cells[0].pos, no_muscle.cells[0].pos);
    }

    #[test]
    fn tuning_round_trips_validates_and_old_saves_default_to_original_values() {
        let mut world = tuning_world(CellKind::Flagellocyte);
        world
            .substrate
            .cell_tuning
            .upkeep
            .insert(CellKind::Flagellocyte, 0.25);
        world.substrate.cell_tuning.division_force = 3.5;
        world.substrate.cell_tuning.photosynthesis = 2.0;
        let json = Experiment::new(Genome::default(), world.clone())
            .to_json()
            .unwrap();
        let mut restored = Experiment::from_json(&json).unwrap().world;
        assert_eq!(restored.substrate.cell_tuning, world.substrate.cell_tuning);
        for _ in 0..10 {
            world.step();
            restored.step();
        }
        assert_eq!(
            serde_json::to_string(&world).unwrap(),
            serde_json::to_string(&restored).unwrap()
        );

        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["version"] = 4.into();
        old["world"]["substrate"]
            .as_object_mut()
            .unwrap()
            .remove("cell_tuning");
        let mut old = Experiment::from_json(&old.to_string()).unwrap();
        assert_eq!(old.world.substrate.cell_tuning, CellTuning::default());
        old.world.substrate.cell_tuning.division_force = 2.0;
        let saved: serde_json::Value = serde_json::from_str(&old.to_json().unwrap()).unwrap();
        assert_eq!(saved["version"], 5);
        assert_eq!(
            saved["world"]["substrate"]["cell_tuning"]["division_force"],
            2.0
        );

        for invalid in [-1.0, MAX_CELL_TUNING + 1.0, f32::NAN, f32::INFINITY] {
            let mut draft = world.substrate.clone();
            draft
                .cell_tuning
                .upkeep
                .insert(CellKind::Flagellocyte, invalid);
            assert!(world.apply_substrate(draft).is_err());
            assert_eq!(
                world
                    .substrate
                    .cell_tuning
                    .upkeep_for(CellKind::Flagellocyte),
                0.25
            );
        }
    }

    #[test]
    fn advanced_plate_limits_resize_and_uncapped_values_survive_save_load() {
        let mut world = World::from_substrate(Substrate {
            cell_limit: 3,
            food_limit: 5,
            dish_diameter: 1600.0,
            light_amount: 4.0,
            light_rotation: -2.0,
            viscosity: 8.0,
            nutrient_rate: 0.0,
            nutrient_chunk_size: 4.0,
            nutrient_lump_size: 100,
            gravity: 2.0,
            density: 3.0,
            max_age_hours: 100.0,
            initial_nitrates: 2000.0,
            ..Substrate::default()
        });
        assert!(world.substrate.is_valid());
        assert_eq!(world.sprinkle(&Genome::default(), 0, 8), 3);
        world.feed(8);
        assert_eq!(world.food.len(), 5);
        let mut settings = world.substrate.clone();
        settings.cell_limit = 2;
        settings.food_limit = 3;
        world.apply_substrate(settings).unwrap();
        assert_eq!(world.cells.len(), 3);
        assert_eq!(world.food.len(), 5);
        assert_eq!(world.sprinkle(&Genome::default(), 0, 1), 0);
        world.feed(1);
        let experiment = Experiment::new(Genome::default(), world.clone());
        let restored = Experiment::from_json(&experiment.to_json().unwrap()).unwrap();
        assert_eq!(restored.world.substrate, world.substrate);
        assert_eq!(restored.world.cells.len(), 3);

        let mut settings = world.substrate.clone();
        settings.cell_limit = 0;
        settings.food_limit = 0;
        world.apply_substrate(settings).unwrap();
        assert_eq!(world.sprinkle(&Genome::default(), 0, 1200), 1200);
        world.feed(2500);
        assert_eq!(world.cells.len(), 1203);
        assert_eq!(world.food.len(), 2505);
        let mut settings = world.substrate.clone();
        settings.dish_diameter = 400.0;
        world.apply_substrate(settings).unwrap();
        assert!(
            world
                .cells
                .iter()
                .all(|c| length(c.pos) + c.radius() <= 200.01)
        );
        assert!(world.food.iter().all(|f| length(f.pos) <= 197.01));
        let serialized = Experiment::new(Genome::default(), world.clone())
            .to_json()
            .unwrap();
        let mut restored = Experiment::from_json(&serialized).unwrap().world;
        restored.step();
        world.step();
        assert_eq!(
            serde_json::to_string(&restored).unwrap(),
            serde_json::to_string(&world).unwrap()
        );
        assert!(world.nitrates > 1000.0);
        let mut invalid = world.substrate.clone();
        invalid.dish_diameter = 0.0;
        assert!(world.apply_substrate(invalid).is_err());
    }

    #[test]
    fn twenty_mode_saves_keep_their_mutation_bounds_and_reject_missing_modes() {
        let mut genome = Genome::default();
        genome.modes.truncate(20);
        genome.initial_mode = 19;
        let mut world = World::from_substrate(Substrate {
            physics_model: PhysicsModel::LegacyV03,
            light_amount: 2.0,
            radiation: 1.0,
            point_mutations_only: false,
            cell_aging: false,
            ..Substrate::default()
        });
        world.seed(&genome, 19, [0.0; 2]);
        let experiment = Experiment::new(genome, world);
        let mut loaded = Experiment::from_json(&experiment.to_json().unwrap()).unwrap();
        for _ in 0..600 {
            loaded.world.step();
        }
        assert!(!loaded.world.cells.is_empty());
        assert!(loaded.world.cells.iter().all(|cell| {
            cell.genome.modes.len() == 20 && cell.genome.is_valid() && cell.mode < 20
        }));
        loaded.genome.modes[0].daughters[0] = 25;
        assert!(loaded.to_json().is_err());
        loaded.genome.modes[0].daughters[0] = 0;
        loaded.world.cells[0].mode = 25;
        assert!(loaded.to_json().is_err());
        let original = loaded.genome.clone();
        loaded.genome.expand_modes();
        assert_eq!(&loaded.genome.modes[..20], original.modes);
        assert!(loaded.genome.is_valid());
        assert!(
            loaded
                .world
                .cells
                .iter()
                .all(|cell| cell.genome.modes.len() == 20)
        );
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
        world.cells[0].age = 1.0;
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
        world.cells[0].age = 1.0;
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
    fn sensors_cover_their_full_radius_across_grid_boundaries() {
        for x in [-1.0, 1.0] {
            let mut world = World::empty();
            world.substrate.nutrient_rate = 0.0;
            let mut g = Genome::default();
            g.modes[0] = Mode::with_kind(CellKind::Senseocyte);
            g.modes[0].signal_out = SignalChannel::S1;
            world.seed_with_angle(&g, 0, [x, -1.0], Some(0.0));
            world.food.push(FoodParticle {
                pos: [x + 71.0, -1.0],
                vel: [0.0; 2],
                mass: 1.0,
                coating: 0.0,
            });
            world.step();
            assert!(world.cells[0].signals[0] > 0.0, "missed food at x={x}");
        }
    }

    #[test]
    fn cilia_push_the_same_particle_when_another_particle_is_eaten() {
        let mut world = World::empty();
        world.substrate.nutrient_rate = 0.0;
        let mut g = Genome::default();
        g.modes[0] = Mode::with_kind(CellKind::Phagocyte);
        world.seed_with_angle(&g, 0, [-100.0, 0.0], Some(0.0));
        g.modes[0] = Mode::with_kind(CellKind::Ciliocyte);
        world.seed_with_angle(&g, 0, [0.0, 0.0], Some(0.0));
        for pos in [[-100.0, 0.0], [12.0, 0.0]] {
            world.food.push(FoodParticle {
                pos,
                vel: [0.0; 2],
                mass: 0.2,
                coating: 0.0,
            });
        }
        world.step();
        assert_eq!(world.food.len(), 1);
        assert!(
            world.food[0].pos[1] > 0.0,
            "surviving particle lost its cilia impulse"
        );
    }

    #[test]
    fn coated_food_cannot_be_eaten_without_dissolving_the_shell() {
        let mut world = World::empty();
        world.substrate.nutrient_rate = 0.0;
        let mut g = Genome::default();
        g.modes[0] = Mode::with_kind(CellKind::Phagocyte);
        world.seed_with_angle(&g, 0, [0.0, 0.0], Some(0.0));
        world.food.push(FoodParticle {
            pos: [0.0; 2],
            vel: [0.0; 2],
            mass: 0.5,
            coating: 0.5,
        });
        for _ in 0..60 {
            world.step();
        }
        assert_eq!(world.food.len(), 1);
        world.plumes.push(Plume {
            pos: [0.0; 2],
            kind: SecretionKind::CoatingDissolver,
            radius: 36.0,
            ttl: 2.0,
            source_strain: 0,
        });
        for _ in 0..60 {
            world.step();
        }
        assert!(world.food.is_empty());
    }

    #[test]
    fn unequal_division_preserves_the_parents_center_of_mass() {
        let mut world = World::empty();
        world.substrate.nutrient_rate = 0.0;
        world.substrate.light_amount = 0.0;
        world.substrate.static_friction = 1.0;
        let mut g = Genome::default();
        g.modes[0].split_ratio = 0.2;
        world.seed_with_angle(&g, 0, [0.0; 2], Some(0.0));
        world.cells[0].mass = 2.0;
        world.cells[0].age = 1.0;
        world.step();
        assert_eq!(world.cells.len(), 2);
        let total: f32 = world.cells.iter().map(|c| c.mass).sum();
        for axis in 0..2 {
            let center: f32 = world
                .cells
                .iter()
                .map(|c| c.mass * c.pos[axis])
                .sum::<f32>()
                / total;
            assert!(center.abs() < 0.001, "division shifted center by {center}");
        }
    }

    #[test]
    fn synthesis_faces_right_but_sprinkling_varies_headings() {
        let mut world = World::empty();
        let genome = Genome::default();
        world.seed(&genome, 0, [0.0; 2]);
        assert_eq!(world.cells[0].angle, 0.0);
        world.sprinkle(&genome, 0, 8);
        assert!(world.cells[1..].iter().any(|c| c.angle != 0.0));
    }

    #[test]
    fn genome_preview_grows_multicellular_structure() {
        let preview = simulate_preview(&Genome::preset(3), 1.0);
        assert!(preview.cells.len() >= 10);
        assert!(preview.bonds.len() >= 9);
    }

    #[test]
    fn cached_preview_matches_direct_simulation_after_seeks_and_edits() {
        let mut cache = DevelopmentPreview::default();
        let mut genome = Genome::preset(3);
        for physics in [
            PhysicsModel::Calibrated,
            PhysicsModel::LegacyV03,
            PhysicsModel::Calibrated,
        ] {
            for time in [0.0, 0.25, 0.8, 0.3, 1.0, 0.0, 0.7] {
                let cached = cache.seek_with_physics(&genome, time, physics);
                let direct = simulate_preview_with_physics(&genome, time, physics);
                assert_eq!(cached.cells, direct.cells);
                assert_eq!(cached.bonds, direct.bonds);
                if !physics.is_legacy() {
                    assert!(cached.cells.len() <= PREVIEW_MAX_CELLS);
                }
            }
        }
        genome.modes[0].split_ratio = 0.25;
        assert_eq!(
            cache.seek(&genome, 0.6).cells,
            simulate_preview(&genome, 0.6).cells
        );
        genome.modes[0].split_mass = 0.8;
        assert!(cache.seek(&genome, 1.0).cells.len() <= PREVIEW_MAX_CELLS);
    }

    #[test]
    fn gradual_nutrient_emission_retains_cluster_size_and_save_state() {
        let mut world = World::empty();
        world.substrate.nutrient_lumpiness = 1.0;
        world.substrate.nutrient_lump_size = 5;
        world.feed(1);
        let json = Experiment::new(Genome::default(), world.clone())
            .to_json()
            .unwrap();
        let mut restored = Experiment::from_json(&json).unwrap().world;
        for _ in 0..4 {
            world.feed(1);
            restored.feed(1);
        }
        assert_eq!(world.food, restored.food);
        for a in &world.food {
            for b in &world.food {
                assert!(
                    distance(a.pos, b.pos) <= 28.01,
                    "a five-particle cluster was scattered"
                );
            }
        }
    }

    #[test]
    fn nutrient_mass_rate_is_independent_of_chunk_size() {
        for chunk in [0.2, 0.65, 2.0] {
            let mut world = World::empty();
            world.substrate.nutrient_chunk_size = chunk;
            for _ in 0..1200 {
                world.step();
            }
            let expected = 20.0 * 9.5 * 0.62;
            assert!(
                (world.total_food_mass() / expected - 1.0).abs() < 0.03,
                "chunk size {chunk}: expected {expected}, got {}",
                world.total_food_mass()
            );
        }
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
        let mut world = World::default();
        world.substrate.light_range = 0.6;
        world.substrate.light_rotation = 0.5;
        for _ in 0..45 {
            world.step();
        }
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
        exp.world.light_phase = f32::NAN;
        assert!(exp.to_json().is_err());
        exp.world.light_phase = 0.0;
        exp.world.substrate.light_rotation = f32::NAN;
        assert!(exp.to_json().is_err());
        exp.world.substrate.light_rotation = 0.0;
        exp.version = 99;
        assert!(exp.to_json().is_err());
    }

    #[test]
    fn legacy_cell_type_names_and_missing_light_state_still_load() {
        let kind: CellKind = serde_json::from_str("\"Swimmer\"").unwrap();
        assert_eq!(kind, CellKind::Flagellocyte);
        let exp = Experiment::new(Genome::default(), World::default());
        let mut json = serde_json::to_value(exp).unwrap();
        json["version"] = 2.into();
        let world = json["world"].as_object_mut().unwrap();
        world.remove("light_phase");
        world["substrate"]
            .as_object_mut()
            .unwrap()
            .remove("light_rotation");
        world["substrate"]
            .as_object_mut()
            .unwrap()
            .remove("physics_model");
        let loaded = Experiment::from_json(&json.to_string()).unwrap();
        assert_eq!(
            loaded.world.substrate.physics_model,
            PhysicsModel::LegacyV03
        );
        assert_eq!(loaded.world.substrate.light_rotation, 0.0);
        assert_eq!(loaded.world.light_phase, 0.0);
        let saved = loaded.to_json().unwrap();
        assert_eq!(
            Experiment::from_json(&saved)
                .unwrap()
                .world
                .substrate
                .physics_model,
            PhysicsModel::LegacyV03
        );
        assert_eq!(
            World::empty().substrate.physics_model,
            PhysicsModel::Calibrated
        );
    }

    #[test]
    fn changing_physics_preserves_the_plate_but_resets_model_specific_state() {
        let mut world = World::from_substrate(Substrate {
            light_rotation: 0.75,
            nutrient_lumpiness: 1.0,
            ..Substrate::default()
        });
        world.seed(&Genome::preset(3), 0, [0.0; 2]);
        world.feed(1);
        world.step();
        assert!(world.food_cluster.is_some());
        assert!(world.light_phase > 0.0);

        let mut expected = serde_json::to_value(&world).unwrap();
        world.set_physics_model(PhysicsModel::Calibrated);
        assert_eq!(serde_json::to_value(&world).unwrap(), expected);

        world.set_physics_model(PhysicsModel::LegacyV03);
        expected["substrate"]["physics_model"] = "legacy_v03".into();
        expected["light_phase"] = 0.0.into();
        expected["food_cluster"] = serde_json::Value::Null;
        assert_eq!(serde_json::to_value(&world).unwrap(), expected);
        for _ in 0..120 {
            world.step();
        }
        assert_eq!(world.light_phase, 0.0);
        world.set_physics_model(PhysicsModel::Calibrated);
        world.step();
        assert!(world.light_phase > 0.0);
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn legacy_trajectories_match_the_published_windows_build() {
        fn original_genome(mut genome: Genome) -> Genome {
            genome.modes.truncate(20);
            genome
        }

        fn fingerprint(world: &World) -> u64 {
            let mut value = serde_json::to_value(world).unwrap();
            let object = value.as_object_mut().unwrap();
            object.remove("light_phase");
            object.remove("food_cluster");
            object.remove("elapsed_correction");
            let substrate = object["substrate"].as_object_mut().unwrap();
            substrate.remove("physics_model");
            substrate.remove("light_rotation");
            substrate.remove("cell_limit");
            substrate.remove("food_limit");
            substrate.remove("dish_diameter");
            substrate.remove("cell_tuning");
            for cell in object["cells"].as_array_mut().unwrap() {
                cell.as_object_mut().unwrap().remove("age_correction");
            }
            value
                .to_string()
                .bytes()
                .fold(0xcbf29ce484222325_u64, |h, b| {
                    (h ^ b as u64).wrapping_mul(0x100000001b3)
                })
        }

        // Recorded from an isolated build of v0.3 commit 07618f1 on Windows x64.
        // Exact floating-point fingerprints are platform-specific.
        let expected = [
            [
                0x72686ed35fcdefa7,
                0x6c1320de4135833e,
                0xd50e99801c173319,
                0x7b15d906e37fce2a,
            ],
            [
                0x389d39cacfb9a415,
                0x1dc387920d529a69,
                0x324cbdbff0502ef0,
                0x92446cfac919ae91,
            ],
            [
                0x81bbcb25a6d9b593,
                0x83668b17ca124ac0,
                0x00be26ad43d4a722,
                0xef26f37c9bf96464,
            ],
        ];
        for (case, hashes) in expected.into_iter().enumerate() {
            let mut world = World::from_substrate(Substrate {
                physics_model: PhysicsModel::LegacyV03,
                cell_aging: false,
                ..Substrate::default()
            });
            match case {
                0 => {
                    world.substrate.light_amount = 0.0;
                    world.substrate.nutrient_rate = 3.0;
                    world.substrate.nutrient_chunk_size = 0.2;
                    world.substrate.nutrient_lumpiness = 1.0;
                    world.substrate.nutrient_lump_size = 5;
                    world.substrate.nutrient_coating = 0.8;
                    world.substrate.mobile_food = true;
                    for (kind, pos) in [
                        (CellKind::Phagocyte, [0.0, 0.0]),
                        (CellKind::Ciliocyte, [40.0, 0.0]),
                    ] {
                        let mut genome = original_genome(Genome::default());
                        genome.modes[0] = Mode::with_kind(kind);
                        genome.modes[0].daughters = [0, 0];
                        world.seed(&genome, 0, pos);
                    }
                    for (pos, coating) in [([0.0, 0.0], 0.0), ([44.0, 0.0], 0.8)] {
                        world.food.push(FoodParticle {
                            pos,
                            vel: [0.0; 2],
                            mass: 0.5,
                            coating,
                        });
                    }
                    world.feed(80);
                }
                1 => {
                    world.substrate.light_amount = 1.25;
                    world.substrate.light_range = 0.48;
                    world.substrate.radiation = 0.25;
                    world.substrate.nitrates_enabled = true;
                    world.substrate.nutrient_rate = 0.6;
                    for (index, kind) in CellKind::ALL.into_iter().enumerate() {
                        let mut genome = original_genome(Genome {
                            name: kind.name().into(),
                            ..Genome::default()
                        });
                        genome.modes[0] = Mode::with_kind(kind);
                        genome.modes[0].daughters = [0, 0];
                        genome.modes[0].make_adhesin = true;
                        genome.modes[0].split_mass = 1.3;
                        genome.modes[0].split_ratio = 0.28;
                        genome.modes[0].signal_in = SignalChannel::S1;
                        genome.modes[0].signal_out = SignalChannel::S1;
                        let pos = [
                            (index % 5) as f32 * 18.0 - 36.0,
                            (index / 5) as f32 * 18.0 - 27.0,
                        ];
                        world.seed(&genome, 0, pos);
                        world.cells.last_mut().unwrap().mass = 1.4;
                    }
                    world.feed(120);
                }
                2 => {
                    world.substrate.light_range = 0.8;
                    world.substrate.gravity = 0.4;
                    world.substrate.density_gradient = 0.4;
                    world.substrate.nutrient_rate = 0.0;
                    let mut genome = original_genome(Genome::preset(3));
                    genome.modes[0].split_ratio = 0.27;
                    world.sprinkle(&genome, 0, 6);
                    world.feed(20);
                }
                _ => unreachable!(),
            }
            let mut previous = 0;
            for (step, hash) in [0, 60, 300, 900].into_iter().zip(hashes) {
                for _ in previous..step {
                    world.step();
                }
                assert_eq!(fingerprint(&world), hash, "case {case}, step {step}");
                previous = step;
            }
        }
        for (timeline, hash) in [
            (0.25, 0xc91190413de5295e),
            (0.65, 0xc37d80fbd31ef9ae),
            (1.0, 0xad7398b271cc6277),
        ] {
            let world = simulate_preview_with_physics(
                &original_genome(Genome::preset(3)),
                timeline,
                PhysicsModel::LegacyV03,
            );
            assert_eq!(fingerprint(&world), hash, "preview at {timeline}");
        }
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

    #[test]
    fn fill_food_respects_finite_limits_and_rejects_unlimited() {
        let mut world = World::from_substrate(Substrate {
            food_limit: 50,
            nutrient_lumpiness: 0.7,
            nutrient_lump_size: 6,
            ..Substrate::default()
        });
        world.feed(12);
        assert_eq!(world.food.len(), 12);
        assert_eq!(world.fill_food(), Some(38));
        assert_eq!(world.food.len(), 50);
        assert_eq!(world.fill_food(), Some(0));

        // Lowering limit below existing food does not delete existing food or add more.
        let mut tighter = world.substrate.clone();
        tighter.food_limit = 20;
        world.apply_substrate(tighter).unwrap();
        assert_eq!(world.food.len(), 50);
        assert_eq!(world.fill_food(), Some(0));
        assert_eq!(world.food.len(), 50);

        // Unlimited food (0) has no finite maximum to fill to.
        let mut unlimited = world.substrate.clone();
        unlimited.food_limit = 0;
        world.apply_substrate(unlimited).unwrap();
        assert_eq!(world.fill_food(), None);
        assert_eq!(world.food.len(), 50);
    }
}
