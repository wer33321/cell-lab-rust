mod app;

use std::sync::{Arc, atomic::AtomicBool};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--smoke-test") {
        let mut world = cell_lab_rust::sim::World::default();
        for _ in 0..3600 {
            world.step();
        }
        let cells = world.cells.len();
        if !(60..=cell_lab_rust::sim::CELL_LIMIT).contains(&cells) || world.births == 0 {
            return Err(format!("Simulation smoke test failed: {cells} cells").into());
        }
        let encoded = cell_lab_rust::sim::Experiment::new(Default::default(), world).to_json()?;
        cell_lab_rust::sim::Experiment::from_json(&encoded)?;
        println!(
            "Simulation smoke test passed: {cells} cells after 60 simulated seconds; save/load validated."
        );
        return Ok(());
    }
    let ui_smoke = args.iter().any(|arg| arg == "--ui-smoke-test");
    if args.iter().any(|arg| arg != "--ui-smoke-test") {
        return Err("Usage: cell-lab-rust [--smoke-test | --ui-smoke-test]".into());
    }
    let rendered = Arc::new(AtomicBool::new(false));
    let report = Arc::clone(&rendered);
    let options = eframe::NativeOptions {
        vsync: false,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(format!(
                "Cell Lab Rust v{} - Evolution Sandbox",
                env!("CARGO_PKG_VERSION")
            ))
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Cell Lab Rust",
        options,
        Box::new(move |cc| Ok(Box::new(app::LabApp::new(cc, ui_smoke, report)))),
    )?;
    if ui_smoke && !rendered.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Native UI smoke test failed: no rendered framebuffer received".into());
    }
    Ok(())
}
