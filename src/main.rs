#![cfg_attr(
    all(target_os = "windows", not(feature = "console"), not(test)),
    windows_subsystem = "windows"
)]

mod app;
mod physics_test;

use std::sync::{Arc, atomic::AtomicBool};

fn usage() -> String {
    "Usage: cell-lab-rust [--smoke-test | --ui-smoke-test | --physics-test | --apply-config <file.json> | --test-cli <cmd> ...]\n\
     \n\
     --apply-config <file.json>   start the game with a saved configuration:\n\
       a flat substrate map or a {\"substrate\": {...}} spec object; sliders are\n\
       validated, plate keys (dish_diameter, cell_limit, ...) and checkboxes are\n\
       applied to the starting world and the new-plate draft (US-024).\n\
     \n\
     --test-cli commands (headless testing interface, US-005):\n\
       run [JSON_SPEC]                  run one experiment spec (default: built-in demo)\n\
       run --spec <file.json>           same, from a spec file\n\
       demo                             print the demo spec JSON\n\
       vars                             list substrate variables (slider names + ranges)\n\
     \n\
     Spec JSON:\n\
       {\"substrate\": {\"name\": \"<slider>\": value | \"contamination\": true, ...},\n\
        \"dish_radius\": 1.0,\n\
        \"spawn\": [{\"kind\": \"phagocyte\", \"pos\": [0,0], \"angle\": 0, \"count\": 1,\n\
                   \"stacked\": false, \"on_reject\": \"error\"|\"continue\"}, ...],\n\
        \"feed\": 10,\n\
        \"modify\": [{\"id\": 1, \"mass\": 2.0}, ...],\n\
        \"ticks\": 600, \"sample_every\": 60,\n\
        \"inspect\": [1, ...], \"inspect_after\": true}\n".to_string()
}

/// Headless testing interface (US-005). Runs a spec through the same
/// `sim::testing::LabSession` object the Rust library exposes and prints
/// the structured JSON result (samples + per-cell readouts).
fn test_cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    use cell_lab_rust::sim::testing::LabSession;

    let Some(cmd) = args.first() else {
        return Err(usage().into());
    };
    match cmd.as_str() {
        "demo" => {
            println!("{}", demo_spec_json());
            Ok(())
        }
        "vars" => {
            let session = LabSession::new();
            for name in [
                "radiation", "viscosity", "dynamic_friction", "static_friction",
                "nutrient_rate", "nutrient_chunk_size", "nutrient_lumpiness",
                "nutrient_lump_size", "nutrient_coating", "salinity", "light_amount",
                "light_range", "light_rotation", "gravity", "density",
                "density_gradient", "max_age_hours",
            ] {
                let value = session.get_variable(name)?;
                println!("slider {name}={value}");
            }
            for name in [
                "contamination", "kill_at_edge", "point_mutations_only", "cell_aging",
                "mobile_food", "nitrates_enabled",
            ] {
                println!("checkbox {name}");
            }
            Ok(())
        }
        "run" => {
            let spec_text = if args.get(1).map(|s| s.as_str()) == Some("--spec") {
                let text = std::fs::read_to_string(
                    args.get(2)
                        .ok_or("run --spec requires a file path")?,
                )?;
                // strip UTF-8 BOM (PowerShell Set-Content writes one by default)
                text.trim_start_matches('\u{feff}').to_string()
            } else {
                args.first()
                    .filter(|s| s.starts_with('{'))
                    .map(|s| s.clone())
                    .unwrap_or_else(|| demo_spec_json().to_string())
            };
            let spec: serde_json::Value = serde_json::from_str(&spec_text)?;
            let report = run_spec(&spec)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        _ => Err(usage().into()),
    }
}

fn demo_spec_json() -> String {
    serde_json::json!({
        "substrate": {"salinity": 0.6, "nutrient_rate": 1.5},
        "spawn": [{"kind": "phagocyte", "pos": [0.0, 0.0], "count": 3}],
        "feed": 10,
        "ticks": 600,
        "sample_every": 60,
        "inspect_after": true,
    })
    .to_string()
}

fn run_spec(
    spec: &serde_json::Value,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    use cell_lab_rust::sim::substrate::Substrate;
    use cell_lab_rust::sim::testing::LabSession;

    let mut base = Substrate::default();
    if let Some(entries) = spec.get("substrate").and_then(|v| v.as_object()) {
        for (key, value) in entries {
            if value.is_boolean() {
                if key == "cell_aging" || key == "contamination" || key == "kill_at_edge"
                    || key == "mobile_food" || key == "point_mutations_only"
                    || key == "nitrates_enabled"
                {
                    let want = value.as_bool().unwrap();
                    let current = match key.as_str() {
                        "cell_aging" => base.cell_aging,
                        "contamination" => base.contamination,
                        "kill_at_edge" => base.kill_at_edge,
                        "mobile_food" => base.mobile_food,
                        "point_mutations_only" => base.point_mutations_only,
                        _ => base.nitrates_enabled,
                    };
                    if current != want {
                        let _ = cell_lab_rust::sim::testing::set_checkbox(
                            &mut base, key,
                        );
                    }
                }
                continue;
            }
            let name = key.as_str();
            let numeric = value.as_f64().unwrap_or(f64::NAN) as f32;
            match name {
                "dish_diameter" => base.dish_diameter = numeric,
                "cell_limit" => base.cell_limit = numeric as usize,
                "food_limit" => base.food_limit = numeric as usize,
                "initial_nitrates" => base.initial_nitrates = numeric,
                "name" => base.name = value.as_str().unwrap_or("spec").to_string(),
                _ => {
                    // original slider name (validated inside set_slider)
                    cell_lab_rust::sim::testing::set_slider(&mut base, name, numeric)?;
                }
            }
        }
    }
    let mut session = LabSession::from_substrate(base);
    if let Some(radius) = spec.get("dish_radius").and_then(|v| v.as_f64()) {
        session.set_dish_radius(radius as f32)?;
    }

    let mut spawned_ids: Vec<u64> = Vec::new();
    let mut spawn_rejected = 0usize;
    if let Some(list) = spec.get("spawn").and_then(|v| v.as_array()) {
        for entry in list {
            let kind = entry
                .get("kind")
                .and_then(|v| v.as_str())
                .ok_or("spawn entry requires kind")?;
            let count = entry.get("count").and_then(|v| v.as_u64()).unwrap_or(1);
            let pos = entry
                .get("pos")
                .map(|p| {
                    [
                        p[0].as_f64().unwrap_or(0.0) as f32,
                        p[1].as_f64().unwrap_or(0.0) as f32,
                    ]
                })
                .unwrap_or([0.0, 0.0]);
            // "stacked": true places every spawn exactly at pos (the
            // overlap-resolution experiments); the default spreads
            // duplicates on a bounded sunflower spiral so large batches
            // stay inside the dish (the old linear spread fell outside it
            // past ~21 cells and every further spawn was rejected).
            let stacked = entry
                .get("stacked")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            // "on_reject": "continue" counts rejections instead of failing
            // the whole run (cell-cap/boundary experiments make the
            // rejection itself the measured phenomenon).
            let tolerate =
                entry.get("on_reject").and_then(|v| v.as_str()) == Some("continue");
            for i in 0..count {
                let spot = if stacked || i == 0 {
                    pos
                } else {
                    let r = 6.0 * ((i + 1) as f32).sqrt();
                    let a = i as f32 * 2.399963; // golden angle
                    [pos[0] + r * a.cos(), pos[1] + r * a.sin()]
                };
                match session.spawn_cell(kind, spot, None) {
                    Ok(id) => spawned_ids.push(id),
                    Err(_) if tolerate => spawn_rejected += 1,
                    Err(err) => return Err(err.into()),
                }
            }
        }
    }
    if let Some(count) = spec.get("feed").and_then(|v| v.as_u64()) {
        session.world.feed(count as usize);
    }
    if let Some(list) = spec.get("modify").and_then(|v| v.as_array()) {
        for entry in list {
            let id = entry
                .get("id")
                .and_then(|v| v.as_u64())
                .ok_or("modify entry requires id")?;
            let mass = entry.get("mass").and_then(|v| v.as_f64()).map(|v| v as f32);
            session.modify_cell(id, mass, None, None, None, None)?;
        }
    }

    let ticks = spec.get("ticks").and_then(|v| v.as_u64()).unwrap_or(600) as usize;
    let every = spec.get("sample_every").and_then(|v| v.as_u64()).unwrap_or(60).max(1) as usize;
    let mut samples = Vec::new();
    for tick in 0..=ticks {
        if tick % every == 0 {
            samples.push(session.sample());
        }
        if tick < ticks {
            session.step_ticks(1);
        }
    }
    let mut readouts = Vec::new();
    if spec.get("inspect_after").and_then(|v| v.as_bool()).unwrap_or(false) {
        for id in session.inspect_all() {
            readouts.push(id);
        }
    }
    Ok(serde_json::json!({
        "spec": spec,
        "spawned_ids": spawned_ids,
        "spawn_rejected": spawn_rejected,
        "samples": samples,
        "readouts": readouts,
    }))
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        #[cfg(all(target_os = "windows", not(feature = "console")))]
        if !std::env::args().any(|arg| {
            arg == "--smoke-test"
                || arg == "--ui-smoke-test"
                || arg == "--test-cli"
                || arg == "--physics-test"
                || arg == "run"
        }) {
            // Headless testing paths must NEVER block on a modal dialog:
            // a rejected spawn (e.g. outside the dish) used to wedge the
            // process forever when driven by the experiment framework.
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
    if let Some(index) = args.iter().position(|arg| arg == "--test-cli") {
        return test_cli(&args[index + 1..]);
    }
    // US-024: --apply-config <file.json> preloads a game configuration
    let mut args = args;
    let apply_config: Option<String> =
        if let Some(index) = args.iter().position(|arg| arg == "--apply-config") {
            let path = args
                .get(index + 1)
                .ok_or("--apply-config requires a file path")?
                .clone();
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read config {path}: {e}"))?;
            // remove the flag + path so the unknown-argument check below
            // only sees genuine flags
            args.remove(index + 1);
            args.remove(index);
            Some(text)
        } else {
            None
        };
    let ui_smoke = args.iter().any(|arg| arg == "--ui-smoke-test");
    if args.iter().any(|arg| arg != "--ui-smoke-test") {
        return Err(
            "Usage: cell-lab-rust [--smoke-test | --ui-smoke-test | --physics-test | --apply-config <file>]".into(),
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
        Box::new(move |cc| {
            Ok(Box::new(app::LabApp::new(
                cc, ui_smoke, report, apply_config.clone(),
            )))
        }),
    )?;
    if ui_smoke && !rendered.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Native UI smoke test failed: no rendered framebuffer received".into());
    }
    Ok(())
}
