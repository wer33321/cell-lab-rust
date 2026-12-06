mod genome_editor;
mod menu;
mod plate;
mod render;
mod theme;

use cell_lab_rust::sim::{
    CELL_LIMIT, CellKind, Challenge, DT, Experiment, Genome, PhysicsModel, PlateSummary, Profile,
    Substrate, World, data_dir, list_saved_plates, load_plate_from, load_profile, plates_dir,
    profile_path, sanitize_filename, save_plate_to, save_profile,
};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use genome_editor::{GenomeAction, GenomeEditorState};
use menu::{AdvancedPlateDraft, MenuAction, MenuTab, draw_menu};
use plate::{
    MicroscopeEvent, PlateTab, SubstrateAction, Temperature, Tool, ToolbarAction,
    draw_microscope_tab, draw_plate_info_modal, draw_plate_toolbar, draw_substrate_tab,
};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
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
    zoom: f32,
    pan: Vec2,
    show_guides: bool,
    selected_cell: Option<u64>,
    tweezers_cell: Option<u64>,
    challenge: Option<Challenge>,
    challenge_hold: f32,
    challenge_won: bool,
    seeds_left: usize,
    accumulator: f32,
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
    smoke_captures: u8,
    rendered: Arc<AtomicBool>,
    started: Instant,
}

impl LabApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        ui_smoke: bool,
        rendered: Arc<AtomicBool>,
    ) -> Self {
        Self::with_context(&cc.egui_ctx, ui_smoke, rendered)
    }

    fn with_context(ctx: &egui::Context, ui_smoke: bool, rendered: Arc<AtomicBool>) -> Self {
        apply_theme(ctx);
        let profile_file = profile_path();
        let plates_folder = plates_dir();
        let profile = load_profile(&profile_file);
        let saved_plates = list_saved_plates(&plates_folder);
        let save_path = data_dir()
            .join("sandbox.experiment.json")
            .to_string_lossy()
            .into_owned();

        // Start on MainMenu normally; jump straight into a lively Plate for the automated UI smoke test
        let mut world = World::default();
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

        Self {
            screen,
            menu_tab: MenuTab::Challenges,
            plate_tab: PlateTab::Microscope,
            profile,
            profile_file,
            plates_folder,
            saved_plates,
            advanced_draft: AdvancedPlateDraft::default(),
            world,
            genome,
            genome_editor: GenomeEditorState::default(),
            tool: Tool::Synthesizer,
            temperature: Temperature::Observe,
            resume_temperature: Temperature::Observe,
            zoom: 1.0,
            pan: Vec2::ZERO,
            show_guides: false,
            selected_cell: None,
            tweezers_cell: None,
            challenge: None,
            challenge_hold: 0.0,
            challenge_won: false,
            seeds_left: 8,
            accumulator: 0.0,
            status: "Welcome to Cell Lab Rust. Choose a Challenge, open a New Plate, or browse the Gene Bank.".into(),
            error: false,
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
        }
    }

    fn message(&mut self, msg: impl Into<String>, error: bool) {
        self.status = msg.into();
        self.error = error;
    }

    fn persist_profile(&mut self) {
        if let Err(e) = save_profile(&self.profile_file, &self.profile) {
            self.message(e, true);
        }
    }

    fn refresh_saved_plates(&mut self) {
        self.saved_plates = list_saved_plates(&self.plates_folder);
    }

    fn start_challenge(&mut self, ch: Challenge) {
        self.challenge = Some(ch);
        self.accumulator = 0.0;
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
        self.accumulator = 0.0;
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
        self.accumulator = 0.0;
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
        self.accumulator = 0.0;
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

        if self.screen == Screen::Plate && self.temperature != Temperature::Freeze {
            let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
            self.accumulator += dt * self.temperature.speed_multiplier();
            let mut steps = 0;
            while self.accumulator >= DT && steps < 90 {
                self.advance();
                self.accumulator -= DT;
                steps += 1;
            }
            self.accumulator = self.accumulator.min(DT * 90.0);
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
                        self.world.set_physics_model(PhysicsModel::LegacyV03);
                        self.plate_tab = PlateTab::Substrate;
                    }
                    120 => capture("legacy"),
                    128 => {
                        self.screen = Screen::MainMenu;
                        self.menu_tab = MenuTab::Experiments;
                    }
                    136 => capture("menu"),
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
                    "legacy" => 128,
                    _ => 0,
                };
                println!(
                    "UI capture: {tag}, {}x{}, {} cells",
                    image.size[0],
                    image.size[1],
                    self.world.cells.len()
                );
                if self.smoke_captures == if dump_dir.is_some() { 255 } else { 1 } {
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
        if self.ui_smoke
            || (self.screen == Screen::Plate && self.temperature != Temperature::Freeze)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn advance(&mut self) {
        self.world.step();
        if let Some(ch) = self.challenge
            && !self.challenge_won
        {
            if ch.satisfied(&self.world) {
                self.challenge_hold += DT;
                if self.challenge_hold >= 10.0 {
                    self.challenge_won = true;
                    let newly_solved = !self.profile.is_completed(ch);
                    self.profile.mark_completed(ch);
                    self.persist_profile();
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
            } else {
                self.challenge_hold = 0.0;
            }
        }
    }

    fn draw_modals(&mut self, ctx: &egui::Context) {
        show_help_popup(ctx, &mut self.help_popup);
        draw_plate_info_modal(ctx, &mut self.plate_info_open, &self.world);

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

impl eframe::App for LabApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
                    MenuAction::NewPlate(sub) => self.start_new_plate(sub, None),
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
                        self.profile.save_genome(g);
                        self.persist_profile();
                        self.message(format!("Saved '{name}' to your Gene Bank."), false);
                    }
                    MenuAction::DeleteBankGenome(idx) => {
                        self.profile.delete_genome(idx);
                        self.persist_profile();
                        self.message("Removed genome from Gene Bank.", false);
                    }
                    MenuAction::ToggleSandboxUnlock(val) => {
                        self.profile.sandbox_unlock_all = val;
                        self.persist_profile();
                    }
                    MenuAction::OpenGuide => {
                        self.guide_open = true;
                    }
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
                                        format!("Synthesized {added} cells (max {CELL_LIMIT})."),
                                        added == 0,
                                    );
                                }
                                MicroscopeEvent::AddFood => {
                                    self.world.feed(100);
                                    self.message("Added 100 nutrient chunks.", false);
                                }
                                MicroscopeEvent::NextChallenge(next) => {
                                    self.start_challenge(next);
                                }
                            }
                        }
                        PlateTab::Genome => {
                            self.genome_editor.physics_model = self.world.substrate.physics_model;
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
                                    self.profile.save_genome(self.genome.clone());
                                    self.persist_profile();
                                    self.message(format!("Saved '{name}' to Gene Bank."), false);
                                }
                                GenomeAction::Loaded(name) => {
                                    self.message(format!("Loaded genome '{name}'."), false);
                                }
                            }
                        }
                    });
            }
        }

        self.draw_modals(ctx);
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

    fn test_app() -> LabApp {
        let mut app = LabApp::with_context(
            &egui::Context::default(),
            false,
            Arc::new(AtomicBool::new(false)),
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
        app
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
    fn a_new_blank_plate_starts_frozen_empty_and_resets_pending_simulation_time() {
        let mut app = test_app();
        app.accumulator = 0.8;
        app.start_new_plate(Substrate::blank_plate(), None);
        assert_eq!(app.temperature, Temperature::Freeze);
        assert!(app.world.cells.is_empty() && app.world.food.is_empty());
        assert_eq!(app.world.elapsed, 0.0);
        assert_eq!(app.accumulator, 0.0);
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
}
