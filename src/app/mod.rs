mod genome_editor;
mod menu;
mod plate;
mod render;
mod settings;
mod simulation;
mod theme;

use cell_lab_rust::sim::{
    CELL_LIMIT, CellKind, Challenge, Experiment, Genome, PlateSummary, Profile, Substrate, World,
    data_dir, list_saved_plates, load_plate_from, load_profile, plates_dir, profile_path,
    sanitize_filename, save_plate_to, save_profile,
};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use genome_editor::{GenomeAction, GenomeEditorState};
use menu::{AdvancedPlateDraft, MenuAction, MenuTab, draw_menu};
use plate::{
    MicroscopeEvent, PlateTab, SubstrateAction, Temperature, Tool, ToolbarAction,
    draw_microscope_tab, draw_plate_info_modal, draw_plate_toolbar, draw_substrate_tab,
};
use settings::{
    AppSettings, draw_cell_tuning, draw_display_settings, draw_plate_bounds, draw_speed_settings,
    draw_substrate_groups, load_settings, save_settings,
};
use simulation::{RunMode, SimulationRunner, SimulationState, observe_challenge};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Instant,
};
use theme::{
    ACCENT_GOLD, ACCENT_GREEN, BG_BAR, BORDER_GREEN, ERROR_RED, HelpPopup, TEXT_MUTED, apply_theme,
    green_divider, show_help_popup,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    MainMenu,
    Plate,
}

pub struct LabApp {
    screen: Screen,
    menu_tab: MenuTab,
    plate_tab: PlateTab,
    profile: Profile,
    profile_file: PathBuf,
    plates_folder: PathBuf,
    saved_plates: Vec<PlateSummary>,
    advanced_draft: AdvancedPlateDraft,
    world: World,
    genome: Genome,
    genome_editor: GenomeEditorState,
    tool: Tool,
    temperature: Temperature,
    resume_temperature: Temperature,
    settings: AppSettings,
    settings_file: PathBuf,
    settings_open: bool,
    controls_open: bool,
    runner: Option<SimulationRunner>,
    reset_clock: bool,
    zoom: f32,
    pan: Vec2,
    show_guides: bool,
    selected_cell: Option<u64>,
    tweezers_cell: Option<u64>,
    challenge: Option<Challenge>,
    challenge_hold: f32,
    challenge_won: bool,
    seeds_left: usize,
    status: String,
    error: bool,
    save_path: String,
    json_modal_open: bool,
    plate_info_open: bool,
    guide_open: bool,
    help_popup: Option<HelpPopup>,
    ui_smoke: bool,
    frames: usize,
    screenshot_requested: bool,
    smoke_captures: u16,
    rendered: Arc<AtomicBool>,
    started: Instant,
}

/// US-024: apply a saved configuration JSON to a substrate. Accepts a
/// flat map of keys or a `{"substrate": {...}}` spec object (same shape
/// as the --test-cli run spec). Sliders are validated by set_slider;
/// plate keys and checkboxes are applied directly.
fn apply_config_text(
    substrate: &mut Substrate,
    text: &str,
) -> Result<(), String> {
    let parsed: serde_json::Value = serde_json::from_str(
        text.trim_start_matches('\u{feff}'),
    )
    .map_err(|e| format!("invalid config JSON: {e}"))?;
    let entries = parsed
        .get("substrate")
        .filter(|v| v.is_object())
        .unwrap_or(&parsed);
    let obj = entries
        .as_object()
        .ok_or("config must be a JSON object of substrate keys")?;
    for (key, value) in obj {
        if value.is_boolean() {
            let want = value.as_bool().unwrap();
            let current = match key.as_str() {
                "cell_aging" => substrate.cell_aging,
                "contamination" => substrate.contamination,
                "kill_at_edge" => substrate.kill_at_edge,
                "mobile_food" => substrate.mobile_food,
                "point_mutations_only" => substrate.point_mutations_only,
                "nitrates_enabled" => substrate.nitrates_enabled,
                _ => return Err(format!("unknown checkbox {key:?}")),
            };
            if current != want {
                cell_lab_rust::sim::testing::set_checkbox(substrate, key)?;
            }
            continue;
        }
        let name = key.as_str();
        let numeric = value.as_f64().unwrap_or(f64::NAN) as f32;
        match name {
            "dish_diameter" => substrate.dish_diameter = numeric,
            "cell_limit" => substrate.cell_limit = numeric as usize,
            "food_limit" => substrate.food_limit = numeric as usize,
            "initial_nitrates" => substrate.initial_nitrates = numeric,
            "name" => {
                substrate.name = value.as_str().unwrap_or("config").to_string()
            }
            _ => {
                cell_lab_rust::sim::testing::set_slider(substrate, name, numeric)?;
            }
        }
    }
    Ok(())
}

impl LabApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        ui_smoke: bool,
        rendered: Arc<AtomicBool>,
        apply_config: Option<String>,
    ) -> Self {
        Self::with_context(&cc.egui_ctx, ui_smoke, rendered, apply_config)
    }

    fn with_context(
        ctx: &egui::Context,
        ui_smoke: bool,
        rendered: Arc<AtomicBool>,
        apply_config: Option<String>,
    ) -> Self {
        apply_theme(ctx);
        let settings_file = data_dir().join("settings.json");
        let (settings, settings_error) = match if ui_smoke {
            Ok(AppSettings::default())
        } else {
            load_settings(&settings_file)
        } {
            Ok(settings) => (settings, None),
            Err(error) => (AppSettings::default(), Some(error)),
        };
        ctx.set_zoom_factor(settings.ui_scale);
        let show_guides = settings.show_guides;
        let profile_file = profile_path();
        let plates_folder = plates_dir();
        let profile = if ui_smoke {
            Profile::default()
        } else {
            load_profile(&profile_file)
        };
        let saved_plates = if ui_smoke {
            Vec::new()
        } else {
            list_saved_plates(&plates_folder)
        };
        let save_path = data_dir()
            .join("sandbox.experiment.json")
            .to_string_lossy()
            .into_owned();

        // Start on MainMenu normally; jump straight into a lively Plate for the automated UI smoke test
        let mut world = World::default();
        // US-024: preload a saved configuration (--apply-config). Applied
        // to the starting world AND the advanced new-plate draft so the
        // player's next plate inherits it.
        let config_error = apply_config.as_deref()
            .and_then(|text| apply_config_text(&mut world.substrate, text).err());
        let mut genome = Genome::preset(0);
        let screen = if ui_smoke {
            genome = Genome::preset(3);
            world.sprinkle(&Genome::preset(2), 0, 6);
            world.sprinkle(&genome, 0, 5);
            for _ in 0..240 {
                world.step();
            }
            Screen::Plate
        } else {
            Screen::MainMenu
        };

        let mut draft = AdvancedPlateDraft::default();
        if config_error.is_none() {
            // the draft plate inherits the applied configuration
            draft.substrate = world.substrate.clone();
        }
        let mut app = Self {
            screen,
            menu_tab: MenuTab::Challenges,
            plate_tab: PlateTab::Microscope,
            profile,
            profile_file,
            plates_folder,
            saved_plates,
            advanced_draft: draft,
            world,
            genome,
            genome_editor: GenomeEditorState::default(),
            tool: Tool::Synthesizer,
            temperature: Temperature::Observe,
            resume_temperature: Temperature::Observe,
            settings,
            settings_file,
            settings_open: false,
            controls_open: false,
            runner: None,
            reset_clock: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            show_guides,
            selected_cell: None,
            tweezers_cell: None,
            challenge: None,
            challenge_hold: 0.0,
            challenge_won: false,
            seeds_left: 8,
            error: settings_error.is_some(),
            status: settings_error.unwrap_or_else(|| "Welcome to Cell Lab Rust. Choose a Challenge, open a New Plate, or browse the Gene Bank.".into()),
            save_path,
            json_modal_open: false,
            plate_info_open: false,
            guide_open: false,
            help_popup: None,
            ui_smoke,
            frames: 0,
            screenshot_requested: false,
            smoke_captures: 0,
            rendered,
            started: Instant::now(),
        };
        if let Some(err) = config_error {
            app.message(format!("Config not applied: {err}"), true);
        } else if apply_config.is_some() {
            app.message(
                "Applied --apply-config: starting world and new-plate \
                 draft now use the saved configuration."
                    .to_string(),
                false,
            );
        }
        app
    }

    fn message(&mut self, msg: impl Into<String>, error: bool) {
        self.status = msg.into();
        self.error = error;
    }

    fn persist_profile(&mut self) -> bool {
        if let Err(e) = save_profile(&self.profile_file, &self.profile) {
            self.message(e, true);
            false
        } else {
            true
        }
    }

    fn save_bank_genome(&mut self, genome: Genome) -> Result<(), String> {
        if !genome.is_valid() {
            return Err("Cannot save an invalid genome.".into());
        }
        let mut profile = self.profile.clone();
        profile.save_genome(genome);
        save_profile(&self.profile_file, &profile)?;
        self.profile = profile;
        Ok(())
    }

    fn delete_bank_genome(&mut self, index: usize, expected_name: &str) -> Result<(), String> {
        let saved = self
            .profile
            .gene_bank
            .get(index)
            .ok_or("That saved genome no longer exists.")?;
        if saved.name != expected_name {
            return Err("The Gene Bank changed; select the genome again before deleting.".into());
        }
        let mut profile = self.profile.clone();
        profile.delete_genome(index);
        save_profile(&self.profile_file, &profile)?;
        self.profile = profile;
        Ok(())
    }

    fn refresh_saved_plates(&mut self) {
        self.saved_plates = list_saved_plates(&self.plates_folder);
    }

    fn start_challenge(&mut self, ch: Challenge) {
        self.challenge = Some(ch);
        self.reset_clock = true;
        self.world = ch.world();
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        self.seeds_left = ch.seed_limit();
        self.selected_cell = None;
        self.tweezers_cell = None;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.temperature = Temperature::Observe;
        self.tool = Tool::Synthesizer;
        self.screen = Screen::Plate;
        self.plate_tab = PlateTab::Microscope;
        // Ensure active editor genome only uses unlocked types in challenge mode
        if !genome_editor::genome_uses_only_unlocked(&self.genome, &self.profile, true) {
            self.genome = Genome::preset(0);
            self.genome_editor.mode = 0;
            self.genome_editor.invalidate_preview();
        }
        self.message(format!("{}: {}", ch.name(), ch.description()), false);
    }

    fn start_new_plate(&mut self, substrate: Substrate, initial_genome: Option<Genome>) {
        let blank = initial_genome.is_none();
        self.challenge = None;
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        self.world = World::from_substrate(substrate);
        let init_food = ((self.world.substrate.nutrient_rate * 150.0) as usize).min(360);
        if !blank {
            self.world.feed(init_food);
        }
        {
            self.genome = initial_genome.unwrap_or_else(Genome::blank);
            self.genome_editor.mode = self.genome.initial_mode;
            self.genome_editor.invalidate_preview();
        }
        self.selected_cell = None;
        self.tweezers_cell = None;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.temperature = Temperature::Freeze;
        self.reset_clock = true;
        self.tool = Tool::Synthesizer;
        self.screen = Screen::Plate;
        self.plate_tab = if blank {
            PlateTab::Substrate
        } else {
            PlateTab::Microscope
        };
        self.message(
            "Plate prepared and frozen. Set light or nutrients in Substrate, design a Genome, then seed cells in Microscope.",
            false,
        );
    }

    fn reset_plate(&mut self) {
        self.reset_clock = true;
        self.selected_cell = None;
        self.tweezers_cell = None;
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        if let Some(ch) = self.challenge {
            self.world = ch.world();
            self.seeds_left = ch.seed_limit();
            self.message(format!("Challenge reset: {}", ch.name()), false);
        } else {
            self.world.sterilize();
            self.message("Dish sterilized.", false);
        }
    }

    fn save_current_plate_to_library(&mut self) {
        let filename = format!(
            "{}.plate.json",
            sanitize_filename(&self.world.substrate.name)
        );
        let path = self.plates_folder.join(filename);
        let exp = Experiment::new(self.genome.clone(), self.world.clone());
        match save_plate_to(&path, &exp) {
            Ok(()) => {
                self.refresh_saved_plates();
                self.message(
                    format!(
                        "Plate '{}' saved to Experiments.",
                        self.world.substrate.name
                    ),
                    false,
                );
            }
            Err(e) => self.message(e, true),
        }
    }

    fn save_json_path(&mut self) -> Result<(), String> {
        let path = PathBuf::from(self.save_path.trim());
        if path.as_os_str().is_empty() {
            return Err("Enter a file path before saving.".into());
        }
        let exp = Experiment::new(self.genome.clone(), self.world.clone());
        save_plate_to(&path, &exp)
    }

    fn load_json_path(&mut self) -> Result<(), String> {
        let path = PathBuf::from(self.save_path.trim());
        let exp = load_plate_from(&path)?;
        self.open_experiment(exp);
        Ok(())
    }

    fn open_experiment(&mut self, exp: Experiment) {
        self.reset_clock = true;
        self.genome = exp.genome;
        self.genome_editor.mode = self.genome.initial_mode;
        self.genome_editor.invalidate_preview();
        self.world = exp.world;
        self.challenge = None;
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        self.selected_cell = None;
        self.tweezers_cell = None;
        self.temperature = Temperature::Freeze;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.screen = Screen::Plate;
        self.plate_tab = PlateTab::Microscope;
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if !ctx.wants_keyboard_input() {
            ctx.input(|input| {
                if input.key_pressed(egui::Key::H) {
                    self.guide_open = !self.guide_open;
                }
                if self.screen == Screen::Plate {
                    if input.key_pressed(egui::Key::F1) {
                        self.plate_tab = PlateTab::Substrate;
                    }
                    if input.key_pressed(egui::Key::F2) {
                        self.plate_tab = PlateTab::Microscope;
                    }
                    if input.key_pressed(egui::Key::F3) {
                        self.plate_tab = PlateTab::Genome;
                    }
                    if input.key_pressed(egui::Key::Space) {
                        self.temperature = if self.temperature == Temperature::Freeze {
                            self.resume_temperature
                        } else {
                            self.resume_temperature = self.temperature;
                            Temperature::Freeze
                        };
                    }
                    if input.key_pressed(egui::Key::R) {
                        self.reset_plate();
                    }
                    if input.key_pressed(egui::Key::Num1) {
                        self.tool = Tool::Synthesizer;
                    }
                    if input.key_pressed(egui::Key::Num2) {
                        self.tool = Tool::Tweezers;
                    }
                    if input.key_pressed(egui::Key::Num3) {
                        self.tool = Tool::Boost;
                    }
                    if input.key_pressed(egui::Key::Num4) {
                        self.tool = Tool::Remove;
                    }
                    if input.key_pressed(egui::Key::Num5) {
                        self.tool = Tool::Diagnostics;
                    }
                }
            });
        }

        if self.ui_smoke {
            self.frames += 1;
            let dump_dir = std::env::var_os("CELL_LAB_UI_DUMP").map(PathBuf::from);
            let capture = |tag: &str| {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    tag.to_owned(),
                )));
            };
            if dump_dir.is_some() {
                match self.frames {
                    15 => self.plate_tab = PlateTab::Microscope,
                    22 => capture("microscope"),
                    30 => {
                        self.plate_tab = PlateTab::Genome;
                        self.genome_editor.timeline = 0.55;
                    }
                    38 => capture("genome"),
                    46 => self.plate_tab = PlateTab::Substrate,
                    54 => capture("substrate"),
                    62 => {
                        self.plate_tab = PlateTab::Genome;
                        self.genome_editor.mode = self.genome.modes.len() - 1;
                        self.genome_editor.invalidate_preview();
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                            960.0, 640.0,
                        )));
                    }
                    70 => capture("genome-small"),
                    80 => {
                        self.plate_tab = PlateTab::Microscope;
                        self.world = World::empty();
                        self.world.sprinkle(&Genome::preset(0), 0, CELL_LIMIT);
                        self.world.feed(2400);
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                            1280.0, 820.0,
                        )));
                    }
                    88 => capture("dense"),
                    96 => {
                        self.world = World::from_substrate(Substrate {
                            light_amount: 1.5,
                            light_range: 0.35,
                            light_rotation: 0.6,
                            nutrient_rate: 0.0,
                            ..Substrate::default()
                        });
                        for _ in 0..90 {
                            self.world.step();
                        }
                    }
                    104 => capture("illumination"),
                    112 => {
                        self.plate_tab = PlateTab::Microscope;
                        self.guide_open = true;
                    }
                    120 => capture("guide"),
                    128 => {
                        self.screen = Screen::MainMenu;
                        self.menu_tab = MenuTab::Experiments;
                    }
                    136 => capture("menu"),
                    144 => {
                        self.screen = Screen::Plate;
                        self.plate_tab = PlateTab::Microscope;
                        self.world = World::from_substrate(Substrate {
                            nutrient_rate: 0.0,
                            light_amount: 0.0,
                            ..Substrate::default()
                        });
                        self.reset_clock = true;
                        self.temperature = Temperature::Superspeed;
                        self.settings.display_fps = 1;
                        self.controls_open = true;
                    }
                    152 => capture("controls"),
                    160 => self.settings_open = true,
                    168 => capture("settings"),
                    176 => {
                        self.settings_open = false;
                        self.controls_open = false;
                        self.temperature = Temperature::Freeze;
                        self.plate_tab = PlateTab::Genome;
                        self.profile.gene_bank = vec![Genome::preset(2)];
                        self.genome_editor.save_popup_open = true;
                        self.genome_editor.mode = 0;
                    }
                    184 => capture("genome-save"),
                    192 => {
                        self.genome_editor.save_popup_open = false;
                        self.genome_editor.load_popup_open = true;
                    }
                    200 => capture("genome-load"),
                    208 => {
                        self.genome_editor.load_popup_open = false;
                        self.screen = Screen::MainMenu;
                        self.advanced_draft.open = true;
                        self.advanced_draft.substrate.cell_limit = 10000;
                        self.advanced_draft.substrate.food_limit = 0;
                        self.advanced_draft.substrate.dish_diameter = 1200.0;
                    }
                    216 => capture("advanced-plate"),
                    _ => {}
                }
            } else if self.frames > 45 && !self.screenshot_requested {
                self.screenshot_requested = true;
                capture("microscope");
            }
            let captured: Vec<(String, Arc<egui::ColorImage>)> = ctx.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::Screenshot {
                            image, user_data, ..
                        } if image.size[0] >= 960 && image.size[1] >= 640 => {
                            let tag = user_data.data.as_ref()?.downcast_ref::<String>()?;
                            Some((tag.clone(), Arc::clone(image)))
                        }
                        _ => None,
                    })
                    .collect()
            });
            for (tag, image) in captured {
                if let Some(dir) = &dump_dir
                    && let Err(error) = dump_ppm(&dir.join(format!("{tag}.ppm")), &image)
                {
                    eprintln!("UI capture failed for {tag}: {error}");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                self.smoke_captures |= match tag.as_str() {
                    "microscope" => 1,
                    "genome" => 2,
                    "substrate" => 4,
                    "genome-small" => 8,
                    "dense" => 16,
                    "menu" => 32,
                    "illumination" => 64,
                    "guide" => 128,
                    "controls" => 256,
                    "settings" => 512,
                    "genome-save" => 1024,
                    "genome-load" => 2048,
                    "advanced-plate" => 4096,
                    _ => 0,
                };
                println!(
                    "UI capture: {tag}, {}x{}, {} cells",
                    image.size[0],
                    image.size[1],
                    self.world.cells.len()
                );
                if self.smoke_captures == if dump_dir.is_some() { 8191 } else { 1 } {
                    self.rendered
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    println!(
                        "Native UI smoke test passed: {}x{} rendered framebuffer, {} cells, {} frames.",
                        image.size[0],
                        image.size[1],
                        self.world.cells.len(),
                        self.frames
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            if self.started.elapsed().as_secs() > 30 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.ui_smoke {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if self.screen == Screen::Plate && self.run_mode().is_some() {
            ctx.request_repaint_after(self.settings.frame_interval());
        }
    }

    fn advance(&mut self) {
        self.world.step();
        if observe_challenge(
            &self.world,
            self.challenge,
            &mut self.challenge_hold,
            &mut self.challenge_won,
        ) {
            self.complete_challenge();
        }
    }

    fn complete_challenge(&mut self) {
        if let Some(ch) = self.challenge {
            let newly_solved = !self.profile.is_completed(ch);
            self.profile.mark_completed(ch);
            if !self.persist_profile() {
                return;
            }
            let unlocks = ch.unlocks();
            if newly_solved && !unlocks.is_empty() {
                let names: Vec<_> = unlocks.iter().map(|k| k.name()).collect();
                self.message(
                    format!(
                        "Challenge complete! Unlocked cell types: {}.",
                        names.join(", ")
                    ),
                    false,
                );
            } else {
                self.message("Challenge complete! Organism sustained the goal.", false);
            }
        }
    }

    fn run_mode(&self) -> Option<RunMode> {
        if self.screen != Screen::Plate {
            return None;
        }
        match self.temperature {
            Temperature::Freeze => None,
            Temperature::Superspeed => Some(RunMode::Maximum),
            Temperature::Custom => Some(RunMode::Rate(self.settings.custom_speed)),
            temperature => Some(RunMode::Rate(f64::from(temperature.speed_multiplier()))),
        }
    }

    fn run_frame(&mut self, ctx: &egui::Context) {
        let shared = self
            .runner
            .as_ref()
            .map(|runner| Arc::clone(&runner.shared));
        let mut state = shared.as_ref().map(|shared| match shared.lock() {
            Ok(state) => state,
            Err(error) => {
                self.temperature = Temperature::Freeze;
                self.message("Simulation worker failed; the plate has been frozen.", true);
                error.into_inner()
            }
        });
        if let Some(state) = &mut state {
            // The UI edits the authoritative world under the worker lock, never an older snapshot.
            std::mem::swap(&mut self.world, &mut state.world);
            self.challenge_hold = state.challenge_hold;
            if state.challenge_won && !self.challenge_won {
                self.challenge_won = true;
                self.complete_challenge();
            }
        }
        let settings_before = self.settings.clone();
        let temperature_before = self.temperature;
        let screen_before = self.screen;
        self.draw_ui(ctx);
        if self.screen != screen_before {
            ctx.request_repaint();
        }
        if self.temperature == Temperature::Freeze && temperature_before != Temperature::Freeze {
            self.resume_temperature = temperature_before;
        }
        if self.settings != settings_before {
            if self.settings.is_valid() {
                ctx.set_zoom_factor(self.settings.ui_scale);
                if self.settings.show_guides != settings_before.show_guides {
                    self.show_guides = self.settings.show_guides;
                }
                if !self.ui_smoke
                    && let Err(error) = save_settings(&self.settings_file, &self.settings)
                {
                    self.message(format!("Settings applied, but not saved: {error}"), true);
                }
            } else {
                self.settings = settings_before;
                self.message(
                    "Settings require positive FPS/speed and a UI scale from 0.5 to 3.",
                    true,
                );
            }
        }
        if let Some(state) = &mut state {
            let mode = self.run_mode().unwrap_or(state.mode);
            if state.mode != mode || self.reset_clock {
                state.epoch = state.epoch.wrapping_add(1);
                state.mode = mode;
            }
            state.challenge = self.challenge;
            state.challenge_hold = self.challenge_hold;
            state.challenge_won = self.challenge_won;
            std::mem::swap(&mut self.world, &mut state.world);
        }
        if self.run_mode().is_none()
            && let Some(runner) = &self.runner
        {
            runner.request_stop();
        }
        drop(state);
        match (self.run_mode(), self.runner.is_some()) {
            (Some(mode), false) => {
                let shared = Arc::new(Mutex::new(SimulationState {
                    world: std::mem::replace(&mut self.world, World::empty()),
                    challenge: self.challenge,
                    challenge_hold: self.challenge_hold,
                    challenge_won: self.challenge_won,
                    mode,
                    epoch: 1,
                }));
                match SimulationRunner::start(Arc::clone(&shared)) {
                    Ok(runner) => self.runner = Some(runner),
                    Err(error) => {
                        let mut state = shared.lock().expect("worker was not started");
                        std::mem::swap(&mut self.world, &mut state.world);
                        self.temperature = Temperature::Freeze;
                        self.message(error, true);
                    }
                }
            }
            (None, true) => {
                if let Some(mut runner) = self.runner.take() {
                    if let Err(error) = runner.stop() {
                        self.message(error, true);
                    }
                    let mut state = match runner.shared.lock() {
                        Ok(state) => state,
                        Err(error) => {
                            self.message("Simulation state was interrupted; inspect the frozen plate before saving.", true);
                            error.into_inner()
                        }
                    };
                    std::mem::swap(&mut self.world, &mut state.world);
                    self.challenge_hold = state.challenge_hold;
                }
            }
            _ => {}
        }
        self.reset_clock = false;
    }

    fn draw_modals(&mut self, ctx: &egui::Context) {
        show_help_popup(ctx, &mut self.help_popup);
        draw_plate_info_modal(ctx, &mut self.plate_info_open, &self.world);
        if self.settings_open {
            egui::Window::new("Settings")
                .open(&mut self.settings_open)
                .default_width(400.0)
                .show(ctx, |ui| {
                    draw_display_settings(ui, &mut self.settings);
                });
        }

        if self.json_modal_open {
            let mut open = true;
            egui::Window::new(
                RichText::new("Import / Export Plate JSON")
                    .color(ACCENT_GOLD)
                    .strong(),
            )
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Store or load a complete plate snapshot (substrate, live cells, bonds, and editor genome).")
                        .color(TEXT_MUTED)
                        .size(12.0),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.save_path)
                        .desired_rows(2)
                        .desired_width(410.0),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save JSON").clicked() {
                        match self.save_json_path() {
                            Ok(()) => {
                                self.message("Experiment JSON saved.", false);
                                self.json_modal_open = false;
                            }
                            Err(e) => self.message(e, true),
                        }
                    }
                    if ui.button("Load JSON").clicked() {
                        match self.load_json_path() {
                            Ok(()) => {
                                self.message("Experiment JSON loaded (frozen).", false);
                                self.json_modal_open = false;
                            }
                            Err(e) => self.message(e, true),
                        }
                    }
                });
            });
            if !open {
                self.json_modal_open = false;
            }
        }

        if self.guide_open {
            let mut open = true;
            egui::Window::new(RichText::new("Cell Lab Rust - Field Guide").color(ACCENT_GOLD).strong())
                .open(&mut open)
                .default_size([560.0, 520.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(RichText::new("Workflow").color(ACCENT_GREEN).strong().size(14.0));
                        ui.label("1. Pick a Challenge (with progressive cell-type unlocks) or open a New Plate under Experiments.");
                        ui.label("2. Open the GENOME tab to program up to 40 modes (M1-M40). Scrub the live development timeline on the left to preview how your organism folds and branches. Older genomes keep 20 modes until explicitly expanded.");
                        ui.label("3. Switch to MICROSCOPE, pick Cell Synthesizer [1], and click inside the dish to place seeds. Use Temp -> Incubate to speed up growth.");
                        ui.label("4. Click any green parameter label in Genome or Substrate for an instant explanation of its exact physics.");
                        green_divider(ui);
                        ui.label(RichText::new("Shortcuts").color(ACCENT_GREEN).strong().size(14.0));
                        ui.label("Space: Freeze / Observe   |   1-5: Tools (Add, Tweezers, Boost, Remove, Inspect)   |   Scroll: Zoom   |   Right/Middle drag: Pan   |   Double-click: Recenter   |   R: Sterilize / Reset   |   H: Guide");
                        green_divider(ui);
                        ui.label(RichText::new("All 17 Cell Types").color(ACCENT_GREEN).strong().size(14.0));
                        ui.add_space(4.0);
                        for kind in CellKind::ALL {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("{}:", kind.name())).color(ACCENT_GOLD).strong());
                                ui.label(kind.description());
                            });
                        }
                    });
                });
            if !open {
                self.guide_open = false;
            }
        }
    }
}

impl LabApp {
    fn draw_ui(&mut self, ctx: &egui::Context) {
        self.tick(ctx);

        // Status footer bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_BAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if self.error { ERROR_RED } else { TEXT_MUTED },
                        RichText::new(&self.status).size(12.0),
                    );
                });
            });

        match self.screen {
            Screen::MainMenu => {
                match draw_menu(
                    ctx,
                    &mut self.menu_tab,
                    &self.profile,
                    &self.saved_plates,
                    &mut self.advanced_draft,
                ) {
                    MenuAction::None => {}
                    MenuAction::StartChallenge(ch) => self.start_challenge(ch),
                    MenuAction::NewPlate(sub) => self.start_new_plate(*sub, None),
                    MenuAction::QuickSandbox => {
                        self.start_new_plate(Substrate::default(), Some(Genome::preset(0)));
                        self.temperature = Temperature::Observe;
                        self.message("Sandbox ready: sunlight and nutrients are available. Click to place cells.", false);
                    }
                    MenuAction::OpenSavedPlate(path) => match load_plate_from(&path) {
                        Ok(exp) => {
                            let name = exp.world.substrate.name.clone();
                            self.open_experiment(exp);
                            self.message(format!("Opened plate '{name}' (frozen)."), false);
                        }
                        Err(e) => self.message(e, true),
                    },
                    MenuAction::DeleteSavedPlate(path) => {
                        if let Err(e) = std::fs::remove_file(&path) {
                            self.message(format!("Cannot delete plate: {e}"), true);
                        } else {
                            self.refresh_saved_plates();
                            self.message("Saved plate deleted.", false);
                        }
                    }
                    MenuAction::LoadGenomeIntoNewPlate(g) => {
                        let sub = Substrate {
                            name: format!("{} Plate", g.name),
                            ..Default::default()
                        };
                        self.start_new_plate(sub, Some(g));
                    }
                    MenuAction::DuplicateGenomeToBank(g) => {
                        let name = g.name.clone();
                        match self.save_bank_genome(g) {
                            Ok(()) => {
                                self.message(format!("Saved '{name}' to your Gene Bank."), false)
                            }
                            Err(error) => self.message(error, true),
                        }
                    }
                    MenuAction::DeleteBankGenome(idx) => {
                        let result = self
                            .profile
                            .gene_bank
                            .get(idx)
                            .map(|g| g.name.clone())
                            .ok_or_else(|| "That genome no longer exists.".to_string())
                            .and_then(|name| self.delete_bank_genome(idx, &name));
                        match result {
                            Ok(()) => self.message("Removed genome from Gene Bank.", false),
                            Err(error) => self.message(error, true),
                        }
                    }
                    MenuAction::ToggleSandboxUnlock(val) => {
                        self.profile.sandbox_unlock_all = val;
                        self.persist_profile();
                    }
                    MenuAction::OpenGuide => {
                        self.guide_open = true;
                    }
                    MenuAction::OpenSettings => self.settings_open = true,
                }
            }
            Screen::Plate => {
                let plate_title = self
                    .challenge
                    .map(|c| c.name().to_string())
                    .unwrap_or_else(|| self.world.substrate.name.clone());
                match draw_plate_toolbar(
                    ctx,
                    &plate_title,
                    &mut self.plate_tab,
                    &mut self.tool,
                    &mut self.temperature,
                    self.challenge.is_some(),
                    self.world.cells.len(),
                    self.world.age_hours(),
                ) {
                    ToolbarAction::None => {}
                    ToolbarAction::BackToMenu => {
                        self.refresh_saved_plates();
                        self.screen = Screen::MainMenu;
                        return;
                    }
                    ToolbarAction::SavePlate => self.save_current_plate_to_library(),
                    ToolbarAction::Sterilize | ToolbarAction::ResetChallenge => self.reset_plate(),
                    ToolbarAction::OpenJsonModal => self.json_modal_open = true,
                    ToolbarAction::SingleStep => self.advance(),
                    ToolbarAction::OpenGuide => self.guide_open = true,
                    ToolbarAction::ToggleControls => self.controls_open = !self.controls_open,
                    ToolbarAction::OpenSettings => self.settings_open = true,
                }

                if self.plate_tab == PlateTab::Microscope && self.controls_open {
                    egui::SidePanel::right("simulation_controls")
                        .default_width(330.0)
                        .width_range(260.0..=500.0)
                        .frame(egui::Frame::new().fill(theme::BG_CARD).inner_margin(12))
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Simulation controls")
                                        .color(ACCENT_GOLD)
                                        .strong(),
                                );
                                if ui.button("Close").clicked() {
                                    self.controls_open = false;
                                }
                            });
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                egui::CollapsingHeader::new("Speed")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        if draw_speed_settings(
                                            ui,
                                            &mut self.temperature,
                                            &mut self.settings,
                                        ) {
                                            self.advance();
                                        }
                                    });
                                egui::CollapsingHeader::new("Display and settings").show(
                                    ui,
                                    |ui| {
                                        draw_display_settings(ui, &mut self.settings);
                                        if ui.button("Open Settings").clicked() {
                                            self.settings_open = true;
                                        }
                                    },
                                );
                                let before = self.world.substrate.clone();
                                let mut draft = before.clone();
                                if self.challenge.is_some() {
                                    ui.colored_label(
                                        ACCENT_GOLD,
                                        "Challenge-changing controls are locked.",
                                    );
                                }
                                ui.add_enabled_ui(self.challenge.is_none(), |ui| {
                                    egui::CollapsingHeader::new("Substrate")
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            draw_substrate_groups(ui, &mut draft);
                                        });
                                    egui::CollapsingHeader::new("Advanced plate settings")
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            draw_plate_bounds(ui, &mut draft);
                                        });
                                    egui::CollapsingHeader::new("Cell and division tuning")
                                        .show(ui, |ui| draw_cell_tuning(ui, &mut draft));
                                });
                                if draft != before
                                    && let Err(error) = self.world.apply_substrate(draft)
                                {
                                    self.message(error, true);
                                }
                                egui::CollapsingHeader::new("Live actions").show(ui, |ui| {
                                    ui.label(format!(
                                        "{} cells, {} food particles",
                                        self.world.cells.len(),
                                        self.world.food.len()
                                    ));
                                    ui.add_enabled_ui(self.challenge.is_none(), |ui| {
                                        if ui.button("Add 100 food particles").clicked() {
                                            self.world.feed(100);
                                        }
                                        if ui.button("Clear food particles").clicked() {
                                            self.world.food.clear();
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label("Current nitrates:");
                                            let mut nitrates = self.world.nitrates;
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut nitrates)
                                                        .range(0.0..=f32::MAX),
                                                )
                                                .changed()
                                            {
                                                if nitrates.is_finite() && nitrates >= 0.0 {
                                                    self.world.nitrates = nitrates;
                                                } else {
                                                    self.message(
                                                        "Nitrates must be finite and nonnegative.",
                                                        true,
                                                    );
                                                }
                                            }
                                        });
                                    });
                                });
                            });
                        });
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(Color32::from_rgb(20, 24, 21)))
                    .show(ctx, |ui| match self.plate_tab {
                        PlateTab::Substrate => {
                            match draw_substrate_tab(
                                ui,
                                &mut self.world,
                                self.challenge,
                                self.challenge_hold,
                                self.challenge_won,
                                self.seeds_left,
                                &mut self.help_popup,
                            ) {
                                SubstrateAction::None => {}
                                SubstrateAction::Error(error) => self.message(error, true),
                                SubstrateAction::OpenInfo => self.plate_info_open = true,
                                SubstrateAction::ResetChallenge => self.reset_plate(),
                                SubstrateAction::LoadSuggestedPreset => {
                                    if let Some(ch) = self.challenge {
                                        let preset = Genome::preset(ch.suggested_preset());
                                        let name = preset.name.clone();
                                        self.genome = preset;
                                        self.genome_editor.mode = self.genome.initial_mode;
                                        self.genome_editor.invalidate_preview();
                                        self.message(
                                            format!(
                                                "Loaded reference genome '{name}' into editor."
                                            ),
                                            false,
                                        );
                                    }
                                }
                            }
                        }
                        PlateTab::Microscope => {
                            match draw_microscope_tab(
                                ctx,
                                ui,
                                &mut self.world,
                                &self.genome,
                                self.tool,
                                &mut self.zoom,
                                &mut self.pan,
                                &mut self.show_guides,
                                &mut self.selected_cell,
                                &mut self.tweezers_cell,
                                self.challenge,
                                self.challenge_hold,
                                self.challenge_won,
                                &mut self.seeds_left,
                            ) {
                                MicroscopeEvent::None => {}
                                MicroscopeEvent::Status(msg, err) => self.message(msg, err),
                                MicroscopeEvent::CopyGenomeToEditor(g, mode, open_editor) => {
                                    let name = g.name.clone();
                                    self.genome = g;
                                    self.genome_editor.mode = mode;
                                    self.genome_editor.invalidate_preview();
                                    if open_editor {
                                        self.plate_tab = PlateTab::Genome;
                                    }
                                    self.message(
                                        format!("Copied genome '{name}' (mode M{}).", mode + 1),
                                        false,
                                    );
                                }
                                MicroscopeEvent::SeedEight => {
                                    let count = if self.challenge.is_some() {
                                        self.seeds_left.min(8)
                                    } else {
                                        8
                                    };
                                    let added = self.world.sprinkle(
                                        &self.genome,
                                        self.genome.initial_mode,
                                        count,
                                    );
                                    if self.challenge.is_some() {
                                        self.seeds_left = self.seeds_left.saturating_sub(added);
                                    }
                                    self.message(
                                        format!(
                                            "Synthesized {added} cells (limit {}).",
                                            settings::limit_label(self.world.substrate.cell_limit)
                                        ),
                                        added == 0,
                                    );
                                }
                                MicroscopeEvent::AddFood => {
                                    let before = self.world.food.len();
                                    self.world.feed(100);
                                    let added = self.world.food.len() - before;
                                    self.message(
                                        format!("Added {added} nutrient chunks."),
                                        added == 0,
                                    );
                                }
                                MicroscopeEvent::FillFood => match self.world.fill_food() {
                                    Some(added) => self.message(
                                        format!(
                                            "Added {added} nutrient chunks (limit {}).",
                                            self.world.substrate.food_limit
                                        ),
                                        added == 0,
                                    ),
                                    None => self.message(
                                        "Maximum food particles is unlimited (0); set a finite limit in Controls to fill to max.",
                                        true,
                                    ),
                                },
                                MicroscopeEvent::NextChallenge(next) => {
                                    self.start_challenge(next);
                                }
                            }
                        }
                        PlateTab::Genome => {
                            match self.genome_editor.ui(
                                ctx,
                                ui,
                                &mut self.genome,
                                &self.profile,
                                self.challenge.is_some(),
                                &mut self.help_popup,
                            ) {
                                GenomeAction::None => {}
                                GenomeAction::SaveToBank => {
                                    let name = self.genome.name.clone();
                                    match self.save_bank_genome(self.genome.clone()) {
                                        Ok(()) => self.message(
                                            format!("Saved '{name}' to Gene Bank."),
                                            false,
                                        ),
                                        Err(error) => self.message(error, true),
                                    }
                                }
                                GenomeAction::Loaded(name) => {
                                    self.message(format!("Loaded genome '{name}'."), false);
                                }
                                GenomeAction::DeleteFromBank(index, name) => {
                                    match self.delete_bank_genome(index, &name) {
                                        Ok(()) => self.message(
                                            format!("Deleted saved genome '{name}'."),
                                            false,
                                        ),
                                        Err(error) => self.message(error, true),
                                    }
                                }
                            }
                        }
                    });
            }
        }

        self.draw_modals(ctx);
    }
}

impl eframe::App for LabApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.run_frame(ctx);
    }
}

fn dump_ppm(path: &std::path::Path, image: &egui::ColorImage) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut buf = Vec::with_capacity(32 + image.pixels.len() * 3);
    write!(buf, "P6\n{} {}\n255\n", image.size[0], image.size[1])?;
    for px in &image.pixels {
        buf.extend_from_slice(&[px.r(), px.g(), px.b()]);
    }
    std::fs::write(path, buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_config_text_handles_flat_and_spec_shapes() {
        let mut s = Substrate::default();
        // flat map shape
        apply_config_text(
            &mut s,
            r#"{"salinity": 0.9, "contamination": true, "food_limit": 100,
                "name": "cfg-test"}"#,
        )
        .unwrap();
        assert!((s.salinity - 0.9).abs() < 1e-4);
        assert!(s.contamination);
        assert_eq!(s.food_limit, 100);
        assert_eq!(s.name, "cfg-test");
        // {"substrate": {...}} spec shape
        let mut s2 = Substrate::default();
        apply_config_text(
            &mut s2,
            r#"{"substrate": {"viscosity": 1.4, "cell_aging": false}}"#,
        )
        .unwrap();
        assert!((s2.viscosity - 1.4).abs() < 1e-4);
        // invalid slider name and out-of-range values are rejected
        let mut s3 = Substrate::default();
        assert!(apply_config_text(&mut s3, r#"{"nope": 1}"#).is_err());
        assert!(apply_config_text(
            &mut s3,
            r#"{"salinity": 99}"#, // outside the registry bound
        )
        .is_err());
        // garbage json is rejected without panicking
        assert!(apply_config_text(&mut s3, "not json").is_err());
    }

    fn test_app() -> LabApp {
        let mut app = LabApp::with_context(
            &egui::Context::default(),
            false,
            Arc::new(AtomicBool::new(false)),
            None,
        );
        // Isolate test profile writes inside temp dir
        app.profile_file = std::env::temp_dir().join(format!(
            "cell-lab-rust-profile-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        app.settings_file = app.profile_file.with_extension("settings.json");
        app.settings = AppSettings::default();
        app
    }

    #[test]
    fn deleting_bank_genomes_persists_without_touching_live_organisms_and_rolls_back_on_error() {
        let mut app = test_app();
        app.profile = Profile::default();
        let saved = Genome::preset(2);
        let name = saved.name.clone();
        app.save_bank_genome(saved).unwrap();
        let organisms = serde_json::to_string(&app.world.cells).unwrap();
        let editor = app.genome.clone();
        let original_path = app.profile_file.clone();
        let blocker = original_path.with_extension("blocked");
        std::fs::write(&blocker, "not a directory").unwrap();
        app.profile_file = blocker.join("profile.json");
        assert!(app.delete_bank_genome(0, &name).is_err());
        assert_eq!(app.profile.gene_bank.len(), 1);
        app.profile_file = original_path.clone();
        assert!(app.delete_bank_genome(0, "stale selection").is_err());
        app.delete_bank_genome(0, &name).unwrap();
        assert!(load_profile(&original_path).gene_bank.is_empty());
        assert_eq!(app.genome, editor);
        assert_eq!(serde_json::to_string(&app.world.cells).unwrap(), organisms);
        std::fs::remove_file(original_path).unwrap();
        std::fs::remove_file(blocker).unwrap();
    }

    #[test]
    fn low_fps_background_play_can_be_saved_frozen_and_reloaded_without_stale_worlds() {
        let mut app = test_app();
        app.start_new_plate(
            Substrate {
                nutrient_rate: 0.0,
                light_amount: 0.0,
                ..Substrate::default()
            },
            None,
        );
        app.temperature = Temperature::Superspeed;
        app.plate_tab = PlateTab::Microscope;
        app.settings.display_fps = 1;
        app.controls_open = true;
        let ctx = egui::Context::default();
        let draw = |app: &mut LabApp, events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1280.0, 820.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.run_frame(ctx),
            )
        };
        let _ = draw(&mut app, Vec::new());
        let shared = Arc::clone(&app.runner.as_ref().unwrap().shared);
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if shared.lock().unwrap().world.elapsed >= 2.0 {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let _ = draw(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(app.runner.is_none());
        assert_eq!(app.temperature, Temperature::Freeze);
        assert_eq!(app.resume_temperature, Temperature::Superspeed);
        assert!(app.world.elapsed >= 2.0);
        let frozen = serde_json::to_string(&app.world).unwrap();
        app.save_path = app
            .profile_file
            .with_extension("plate.json")
            .to_string_lossy()
            .into_owned();
        app.save_json_path().unwrap();
        let _ = draw(&mut app, Vec::new());
        assert_eq!(serde_json::to_string(&app.world).unwrap(), frozen);
        app.start_new_plate(Substrate::blank_plate(), None);
        app.load_json_path().unwrap();
        assert_eq!(serde_json::to_string(&app.world).unwrap(), frozen);
        std::fs::remove_file(&app.save_path).unwrap();
    }

    #[test]
    fn save_overwrites_and_load_restores_state_without_challenge_credit() {
        let mut app = test_app();
        let path = std::env::temp_dir().join(format!(
            "cell-lab-rust-test-{}-{}.experiment.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        app.save_path = path.to_string_lossy().into_owned();
        app.save_json_path().unwrap();
        app.genome = Genome::preset(2);
        app.world.step();
        app.save_json_path().unwrap();
        let expected = serde_json::to_string(&app.world).unwrap();
        app.start_challenge(Challenge::SunlitBloom);
        app.load_json_path().unwrap();
        assert_eq!(app.genome.name, "Solar Swimmer");
        assert_eq!(serde_json::to_string(&app.world).unwrap(), expected);
        assert_eq!(app.temperature, Temperature::Freeze);
        assert_eq!(app.challenge, None);
        std::fs::write(&path, "{\"version\":999}").unwrap();
        assert!(app.load_json_path().is_err());
        assert_eq!(serde_json::to_string(&app.world).unwrap(), expected);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(&app.profile_file);
    }

    #[test]
    fn single_steps_apply_sustained_challenge_and_unlock_genes() {
        let mut app = test_app();
        app.profile = Profile::default();
        assert!(!app.profile.is_kind_unlocked(CellKind::Lipocyte, true));
        app.start_challenge(Challenge::SunlitBloom);
        app.world.sprinkle(&Genome::preset(0), 0, 55);
        for _ in 0..300 {
            app.advance();
        }
        assert!(!app.challenge_won);
        assert!(app.challenge_hold > 4.9);
        app.world.cells.clear();
        app.advance();
        assert_eq!(app.challenge_hold, 0.0);
        app.world.sprinkle(&Genome::preset(0), 0, 55);
        for _ in 0..601 {
            app.advance();
        }
        assert!(app.challenge_won);
        assert!(app.profile.is_completed(Challenge::SunlitBloom));
        assert!(app.profile.is_kind_unlocked(CellKind::Lipocyte, true));
        let _ = std::fs::remove_file(&app.profile_file);
    }

    #[test]
    fn a_new_blank_plate_starts_frozen_empty() {
        let mut app = test_app();
        app.start_new_plate(Substrate::blank_plate(), None);
        assert_eq!(app.temperature, Temperature::Freeze);
        assert!(app.world.cells.is_empty() && app.world.food.is_empty());
        assert_eq!(app.world.elapsed, 0.0);
        assert!(app.plate_tab == PlateTab::Substrate);
        assert_eq!(app.genome.modes[0].kind, CellKind::Phagocyte);
        app.advance();
        assert!(app.world.elapsed > 0.0);
    }

    #[test]
    fn space_restores_the_previous_temperature() {
        let mut app = test_app();
        app.screen = Screen::Plate;
        app.temperature = Temperature::Incubate;
        let ctx = egui::Context::default();
        for expected in [Temperature::Freeze, Temperature::Incubate] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Space,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.tick(ctx));
            assert_eq!(app.temperature, expected);
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Space,
                        physical_key: None,
                        pressed: false,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |_| {},
            );
        }
    }

    #[test]
    fn microscope_max_food_button_fills_to_limit_and_hides_in_challenges() {
        fn find_label(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
            fn walk(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
                match shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    egui::Shape::Vec(items) => items.iter().find_map(|s| walk(s, label)),
                    _ => None,
                }
            }
            output.shapes.iter().find_map(|cs| walk(&cs.shape, label))
        }

        let mut app = test_app();
        app.start_new_plate(
            Substrate {
                food_limit: 250,
                ..Substrate::blank_plate()
            },
            None,
        );
        app.plate_tab = PlateTab::Microscope;

        let ctx = egui::Context::default();
        let draw = |app: &mut LabApp, events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1280.0, 820.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.run_frame(ctx),
            )
        };

        let _ = draw(&mut app, Vec::new());
        let output = draw(&mut app, Vec::new());

        let seed_pos = find_label(&output, "Seed 8").expect("Seed 8 button");
        let add_pos = find_label(&output, "+ Food").expect("+ Food button");
        let max_pos = find_label(&output, "Max Food").expect("Max Food button");
        assert!((seed_pos.y - max_pos.y).abs() < 4.0);
        assert!(seed_pos.x < add_pos.x && add_pos.x < max_pos.x);

        for pressed in [true, false] {
            let _ = draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(max_pos),
                    egui::Event::PointerButton {
                        pos: max_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(app.world.food.len(), 250);
        assert!(!app.error);

        // Unlimited food limit refuses safely without hanging or deleting food.
        let mut unlimited = app.world.substrate.clone();
        unlimited.food_limit = 0;
        app.world.apply_substrate(unlimited).unwrap();
        for pressed in [true, false] {
            let _ = draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(max_pos),
                    egui::Event::PointerButton {
                        pos: max_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(app.world.food.len(), 250);
        assert!(app.error);

        // Challenge mode hides both + Food and Max Food.
        app.start_challenge(Challenge::SunlitBloom);
        app.plate_tab = PlateTab::Microscope;
        let _ = draw(&mut app, Vec::new());
        let ch_output = draw(&mut app, Vec::new());
        assert!(find_label(&ch_output, "Seed 8").is_some());
        assert!(find_label(&ch_output, "+ Food").is_none());
        assert!(find_label(&ch_output, "Max Food").is_none());
    }
}
