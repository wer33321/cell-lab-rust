#![cfg_attr(
    all(target_os = "windows", not(feature = "console"), not(test)),
    windows_subsystem = "windows"
)]

mod app;
mod physics_test;

use std::sync::{Arc, atomic::AtomicBool};

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        #[cfg(all(target_os = "windows", not(feature = "console")))]
        if !std::env::args().any(|arg| arg == "--smoke-test" || arg == "--ui-smoke-test") {
            show_startup_error(&error.to_string());
        }
        std::process::exit(1);
    }
}

#[cfg(all(target_os = "windows", not(feature = "console")))]
fn show_startup_error(error: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }
    let text: Vec<u16> = error.encode_utf16().chain(Some(0)).collect();
    let caption: Vec<u16> = "Cell Lab Rust".encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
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
    if args.iter().any(|arg| arg == "--physics-test") {
        return physics_test::run();
    }
    let ui_smoke = args.iter().any(|arg| arg == "--ui-smoke-test");
    if args.iter().any(|arg| arg != "--ui-smoke-test") {
        return Err(
            "Usage: cell-lab-rust [--smoke-test | --ui-smoke-test | --physics-test]".into(),
        );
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
