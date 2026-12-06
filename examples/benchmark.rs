use cell_lab_rust::sim::{
    CellKind, DevelopmentPreview, Genome, Mode, SignalChannel, World, simulate_preview,
};
use std::{hint::black_box, time::Instant};

fn main() {
    for (name, count, mixed) in [
        ("sparse", 120, false),
        ("dense", 1200, false),
        ("mixed", 600, true),
    ] {
        let mut initial = World::empty();
        initial.substrate.cell_aging = false;
        initial.substrate.light_amount = 0.15;
        initial.substrate.nutrient_rate = 0.0;
        initial.feed(2400);
        let mut genome = Genome::default();
        for i in 0..count {
            let kind = if mixed {
                CellKind::ALL[i % CellKind::ALL.len()]
            } else {
                CellKind::Photocyte
            };
            genome.modes[0] = Mode {
                split_mass: 4.5,
                signal_out: SignalChannel::S1,
                ..Mode::with_kind(kind)
            };
            initial.sprinkle(&genome, 0, 1);
        }
        let mut samples = Vec::new();
        let mut population = 0;
        for _ in 0..7 {
            let mut world = initial.clone();
            let start = Instant::now();
            for _ in 0..300 {
                world.step();
            }
            samples.push(start.elapsed().as_secs_f64() * 1000.0 / 300.0);
            population = black_box(world.cells.len());
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{name}: start={count} end={population} median={:.3} ms/step",
            samples[3]
        );
    }
    let genome = Genome::preset(3);
    let start = Instant::now();
    for step in 0..=140 {
        black_box(simulate_preview(&genome, step as f32 / 140.0));
    }
    println!(
        "preview sweep: {:.1} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    let mut preview = DevelopmentPreview::default();
    let start = Instant::now();
    for step in 0..=140 {
        black_box(preview.seek(&genome, step as f32 / 140.0));
    }
    println!(
        "cached preview sweep: {:.1} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
}
