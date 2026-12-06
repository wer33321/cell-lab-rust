use cell_lab_rust::sim::{
    CELL_LIMIT, CellKind, Challenge, DT, Experiment, Genome, MODE_COUNT, World, distance,
};
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Vec2};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

const ACCENT: Color32 = Color32::from_rgb(94, 220, 173);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Seed,
    Inspect,
    Remove,
}

pub struct LabApp {
    world: World,
    genome: Genome,
    mode: usize,
    paused: bool,
    speed: usize,
    tool: Tool,
    zoom: f32,
    pan: Vec2,
    selected: Option<u64>,
    challenge: Option<Challenge>,
    challenge_hold: f32,
    challenge_won: bool,
    seeds_left: usize,
    accumulator: f32,
    status: String,
    error: bool,
    save_path: String,
    help_open: bool,
    ui_smoke: bool,
    frames: usize,
    screenshot_requested: bool,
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
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(17, 25, 35);
        style.visuals.window_fill = Color32::from_rgb(22, 33, 45);
        style.visuals.selection.bg_fill = Color32::from_rgb(35, 103, 87);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(35, 103, 87);
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        ctx.set_style(style);
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let save_path = base
            .join("CellLabRust")
            .join("sandbox.experiment.json")
            .to_string_lossy()
            .into_owned();
        Self {
            world: World::default(),
            genome: Genome::default(),
            mode: 0,
            paused: false,
            speed: 1,
            tool: Tool::Seed,
            zoom: 1.0,
            pan: Vec2::ZERO,
            selected: None,
            challenge: None,
            challenge_hold: 0.0,
            challenge_won: false,
            seeds_left: 8,
            accumulator: 0.0,
            status: "Click inside the dish to seed your genome. Press H for the guide.".into(),
            error: false,
            save_path,
            help_open: false,
            ui_smoke,
            frames: 0,
            screenshot_requested: false,
            rendered,
            started: Instant::now(),
        }
    }

    fn message(&mut self, message: impl Into<String>, error: bool) {
        self.status = message.into();
        self.error = error;
        if error {
            eprintln!("{}", self.status);
        }
    }

    fn reset(&mut self) {
        self.world = if let Some(challenge) = self.challenge {
            challenge.world()
        } else {
            World::empty()
        };
        if self.challenge == Some(Challenge::Hunters) {
            self.world.sprinkle(&Genome::default(), 0, 20);
        }
        if self.challenge.is_none() {
            self.world.feed(200);
        }
        self.selected = None;
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        self.seeds_left = 8;
        self.accumulator = 0.0;
        self.paused = false;
        self.message(
            "Dish reset. Edit a genome and seed your starting cells.",
            false,
        );
    }

    fn save(&mut self) -> Result<(), String> {
        let path = PathBuf::from(self.save_path.trim());
        if !path.is_absolute() {
            return Err("Choose an absolute save path.".into());
        }
        let json = Experiment::new(self.genome.clone(), self.world.clone()).to_json()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create save folder: {e}"))?;
        }
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, json).map_err(|e| format!("Cannot write save: {e}"))?;
        std::fs::rename(&temporary, &path).map_err(|e| format!("Cannot finish save: {e}"))?;
        Ok(())
    }

    fn load(&mut self) -> Result<(), String> {
        let path = PathBuf::from(self.save_path.trim());
        let size = std::fs::metadata(&path)
            .map_err(|e| format!("Cannot open experiment: {e}"))?
            .len();
        if size > 16 * 1024 * 1024 {
            return Err("Experiment exceeds the 16 MiB size limit.".into());
        }
        let json =
            std::fs::read_to_string(&path).map_err(|e| format!("Cannot read experiment: {e}"))?;
        let experiment = Experiment::from_json(&json)?;
        self.world = experiment.world;
        self.genome = experiment.genome;
        self.selected = None;
        self.challenge = None;
        self.challenge_hold = 0.0;
        self.challenge_won = false;
        self.accumulator = 0.0;
        self.paused = true;
        Ok(())
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if !ctx.wants_keyboard_input() {
            ctx.input(|input| {
                if input.key_pressed(egui::Key::Space) {
                    self.paused = !self.paused;
                }
                if input.key_pressed(egui::Key::H) {
                    self.help_open = !self.help_open;
                }
                if input.key_pressed(egui::Key::R) {
                    self.reset();
                }
            });
        }
        if !self.paused {
            let dt = ctx.input(|input| input.stable_dt).clamp(0.0, 0.1);
            self.accumulator += dt * self.speed as f32;
            let mut steps = 0;
            while self.accumulator >= DT && steps < 120 {
                self.advance();
                self.accumulator -= DT;
                steps += 1;
            }
            self.accumulator = self.accumulator.min(DT * 120.0);
        }
        if self.ui_smoke {
            self.frames += 1;
            if self.frames > 60 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let screenshot_size = ctx.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Screenshot { image, .. }
                        if image.size[0] >= 960 && image.size[1] >= 640 =>
                    {
                        Some(image.size)
                    }
                    _ => None,
                })
            });
            if let Some(size) = screenshot_size {
                self.rendered
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                println!(
                    "Native UI smoke test passed: {}x{} rendered framebuffer, {} cells, {} frames.",
                    size[0],
                    size[1],
                    self.world.cells.len(),
                    self.frames
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.started.elapsed().as_secs() > 30 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    fn advance(&mut self) {
        self.world.step();
        if let Some(challenge) = self.challenge
            && !self.challenge_won
        {
            if challenge.satisfied(&self.world) {
                self.challenge_hold += DT;
                if self.challenge_hold >= 10.0 {
                    self.challenge_won = true;
                    self.message("Challenge complete! Your organism survived.", false);
                }
            } else {
                self.challenge_hold = 0.0;
            }
        }
    }

    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CELL LAB / RUST")
                        .size(22.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.separator();
                if ui
                    .button(if self.paused { "Play" } else { "Pause" })
                    .clicked()
                {
                    self.paused = !self.paused;
                }
                if ui
                    .add_enabled(self.paused, egui::Button::new("Step"))
                    .clicked()
                {
                    self.advance();
                }
                egui::ComboBox::from_id_salt("speed")
                    .selected_text(format!("{}x speed", self.speed))
                    .show_ui(ui, |ui| {
                        for speed in [1, 2, 4, 8, 16] {
                            ui.selectable_value(&mut self.speed, speed, format!("{speed}x"));
                        }
                    });
                if ui.button("Reset dish").clicked() {
                    self.reset();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("How to play [H]").clicked() {
                        self.help_open = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} / {} cells     {:.1}s",
                            self.world.cells.len(),
                            CELL_LIMIT,
                            self.world.elapsed
                        ))
                        .monospace(),
                    );
                });
            });
            ui.add_space(7.0);
        });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("editor")
            .exact_width(310.0)
            .resizable(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.heading("Genome designer");
                    ui.label("Edits affect NEW seeds, not existing cells.");
                    ui.add(egui::TextEdit::singleline(&mut self.genome.name).char_limit(120));
                    ui.horizontal(|ui| {
                        for (index, name) in ["Sun", "Food", "Swim", "Hunt"].iter().enumerate() {
                            if ui
                                .button(*name)
                                .on_hover_text("Load starter genome")
                                .clicked()
                            {
                                self.genome = Genome::preset(index);
                                self.mode = 0;
                            }
                        }
                    });
                    ui.separator();
                    egui::ComboBox::from_id_salt("mode")
                        .selected_text(format!("Mode {}", self.mode + 1))
                        .show_ui(ui, |ui| {
                            for mode in 0..MODE_COUNT {
                                ui.selectable_value(
                                    &mut self.mode,
                                    mode,
                                    format!("Mode {}", mode + 1),
                                );
                            }
                        });
                    let mode = &mut self.genome.modes[self.mode];
                    egui::ComboBox::from_id_salt("kind")
                        .selected_text(mode.kind.name())
                        .show_ui(ui, |ui| {
                            for kind in CellKind::ALL {
                                ui.selectable_value(&mut mode.kind, kind, kind.name());
                            }
                        });
                    ui.small(match mode.kind {
                        CellKind::Photosynthetic => {
                            "Collects light. Crowded cells shade each other."
                        }
                        CellKind::Feeder => "Seeks and consumes the golden nutrient particles.",
                        CellKind::Swimmer => "Propels itself and pulls bonded neighbors.",
                        CellKind::Predator => "Consumes nutrients and drains neighboring prey.",
                        CellKind::Protective => "Low upkeep and strong resistance to predators.",
                    });
                    ui.add(
                        egui::Slider::new(&mut mode.split_energy, 1.4..=4.0)
                            .text("Division energy"),
                    );
                    ui.add(egui::Slider::new(&mut mode.speed, 0.0..=60.0).text("Movement"));
                    ui.add(
                        egui::Slider::new(&mut mode.split_angle, 0.0..=std::f32::consts::PI)
                            .text("Split angle"),
                    );
                    for (daughter, daughter_mode) in mode.daughters.iter_mut().enumerate() {
                        egui::ComboBox::from_id_salt(("daughter", daughter))
                            .selected_text(format!(
                                "Daughter {} -> mode {}",
                                daughter + 1,
                                *daughter_mode + 1
                            ))
                            .show_ui(ui, |ui| {
                                for target in 0..MODE_COUNT {
                                    ui.selectable_value(
                                        daughter_mode,
                                        target,
                                        format!("Mode {}", target + 1),
                                    );
                                }
                            });
                    }
                    ui.checkbox(&mut mode.adhesion, "Keep daughters bonded");
                    ui.separator();
                    ui.heading("Dish tools");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.tool, Tool::Seed, "Seed");
                        ui.selectable_value(&mut self.tool, Tool::Inspect, "Inspect");
                        ui.selectable_value(&mut self.tool, Tool::Remove, "Remove");
                    });
                    ui.label("Click to place the selected mode.");
                    if self.challenge.is_some() {
                        ui.colored_label(
                            ACCENT,
                            format!("{} starting seeds left", self.seeds_left),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Seed 8").clicked() {
                            let count = if self.challenge.is_some() {
                                self.seeds_left.min(8)
                            } else {
                                8
                            };
                            let added = self.world.sprinkle(&self.genome, self.mode, count);
                            if self.challenge.is_some() {
                                self.seeds_left -= added;
                            }
                            self.message(
                                format!(
                                    "Placed {added} cells. Existing cells retain their genome."
                                ),
                                added == 0,
                            );
                        }
                        if ui
                            .add_enabled(self.challenge.is_none(), egui::Button::new("Add food"))
                            .clicked()
                        {
                            self.world.feed(100);
                        }
                    });
                    ui.separator();
                    ui.collapsing("Environment", |ui| {
                        ui.add_enabled_ui(self.challenge.is_none(), |ui| {
                            let env = &mut self.world.environment;
                            ui.add(egui::Slider::new(&mut env.light, 0.0..=2.0).text("Sunlight"));
                            ui.add(
                                egui::Slider::new(&mut env.nutrients, 0.0..=3.0).text("Nutrients"),
                            );
                            ui.add(
                                egui::Slider::new(&mut env.mutation, 0.0..=0.25).text("Mutation"),
                            );
                            ui.add(
                                egui::Slider::new(&mut env.viscosity, 0.3..=3.0).text("Viscosity"),
                            );
                        });
                        if self.challenge.is_some() {
                            ui.small("Environment is fixed during challenges.");
                        }
                    });
                    ui.collapsing("Challenges", |ui| {
                        for challenge in Challenge::ALL {
                            if ui
                                .selectable_label(
                                    self.challenge == Some(challenge),
                                    challenge.name(),
                                )
                                .clicked()
                            {
                                self.challenge = Some(challenge);
                                self.reset();
                            }
                        }
                        if ui.button("Return to sandbox").clicked() {
                            self.challenge = None;
                            self.world.environment = Default::default();
                            self.challenge_hold = 0.0;
                            self.challenge_won = false;
                            self.message(
                                "Sandbox: environment editing and unlimited seeding enabled.",
                                false,
                            );
                        }
                    });
                    ui.collapsing("Save / load experiment", |ui| {
                        ui.small("Stores the dish and editor genome. Loading returns to sandbox.");
                        ui.add(egui::TextEdit::multiline(&mut self.save_path).desired_rows(2));
                        ui.horizontal(|ui| {
                            if ui.button("Save").clicked() {
                                match self.save() {
                                    Ok(()) => self.message("Experiment saved.", false),
                                    Err(e) => self.message(e, true),
                                }
                            }
                            if ui.button("Load").clicked() {
                                match self.load() {
                                    Ok(()) => self.message("Experiment loaded and paused.", false),
                                    Err(e) => self.message(e, true),
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                });
            });
    }

    fn dish(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(9, 16, 24)))
            .show(ctx, |ui| {
                let (response, painter) =
                    ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
                let rect = response.rect;
                if response.hovered() {
                    let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                    self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.6, 5.0);
                }
                if response.dragged_by(egui::PointerButton::Secondary) {
                    self.pan += ctx.input(|i| i.pointer.delta());
                }
                let scale = rect.width().min(rect.height()) / (self.world.radius() * 2.0 + 40.0)
                    * self.zoom;
                let center = rect.center() + self.pan;
                let to_screen =
                    |position: [f32; 2]| center + Vec2::new(position[0], position[1]) * scale;
                let radius = self.world.radius() * scale;
                painter.circle_filled(center, radius, Color32::from_rgb(16, 35, 40));
                painter.circle_stroke(
                    center,
                    radius,
                    Stroke::new(2.0_f32, Color32::from_rgb(58, 109, 111)),
                );
                for ring in [0.25, 0.5, 0.75] {
                    painter.circle_stroke(
                        center,
                        radius * ring,
                        Stroke::new(0.5_f32, Color32::from_rgb(24, 53, 57)),
                    );
                }
                for food in &self.world.food {
                    painter.circle_filled(
                        to_screen(*food),
                        1.6 * scale,
                        Color32::from_rgb(172, 147, 77),
                    );
                }
                let cells: std::collections::HashMap<_, _> =
                    self.world.cells.iter().map(|c| (c.id, c)).collect();
                for bond in &self.world.bonds {
                    if let (Some(a), Some(b)) = (cells.get(&bond.a), cells.get(&bond.b)) {
                        painter.line_segment(
                            [to_screen(a.position), to_screen(b.position)],
                            Stroke::new(1.6 * scale, Color32::from_rgb(143, 166, 153)),
                        );
                    }
                }
                for cell in &self.world.cells {
                    let point = to_screen(cell.position);
                    let radius = cell.radius() * scale;
                    let rgb = cell.kind().color();
                    let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    painter.circle_filled(point, radius, color.gamma_multiply(0.28));
                    painter.circle_stroke(point, radius, Stroke::new(1.2 * scale, color));
                    painter.circle_filled(point, radius * 0.25, color);
                    if matches!(cell.kind(), CellKind::Swimmer | CellKind::Predator) {
                        let direction = Vec2::new(cell.angle.cos(), cell.angle.sin());
                        let tail = point - direction * radius * 2.7;
                        painter.line_segment(
                            [point - direction * radius, tail],
                            Stroke::new(scale, color),
                        );
                    }
                    if self.selected == Some(cell.id) {
                        painter.circle_stroke(
                            point,
                            radius + 4.0,
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                    }
                }
                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let local = (pointer - center) / scale;
                    let position = [local.x, local.y];
                    match self.tool {
                        Tool::Seed => {
                            if self.challenge.is_some() && self.seeds_left == 0 {
                                self.message(
                                    "No starting seeds left. Reset to try a new genome.",
                                    true,
                                );
                            } else if self.world.seed(&self.genome, self.mode, position) {
                                if self.challenge.is_some() {
                                    self.seeds_left -= 1;
                                }
                                self.message("Cell seeded.", false);
                            } else {
                                self.message(
                                    "Place cells inside the dish; maximum population is 1000.",
                                    true,
                                );
                            }
                        }
                        Tool::Inspect | Tool::Remove => {
                            let id = self
                                .world
                                .cells
                                .iter()
                                .filter(|c| {
                                    distance(c.position, position) <= c.radius() + 3.0 / scale
                                })
                                .min_by(|a, b| {
                                    distance(a.position, position)
                                        .total_cmp(&distance(b.position, position))
                                })
                                .map(|c| c.id);
                            self.selected = id;
                            if self.tool == Tool::Remove
                                && let Some(id) = id
                            {
                                self.world.cells.retain(|c| c.id != id);
                                self.world.bonds.retain(|b| b.a != id && b.b != id);
                                self.world.deaths += 1;
                                self.selected = None;
                            }
                        }
                    }
                }
                painter.text(
                    rect.left_top() + Vec2::new(18.0, 18.0),
                    egui::Align2::LEFT_TOP,
                    if self.challenge.is_some() {
                        "CHALLENGE DISH"
                    } else {
                        "EXPERIMENTAL DISH"
                    },
                    egui::FontId::monospace(13.0),
                    ACCENT,
                );
                painter.text(
                    rect.left_bottom() + Vec2::new(18.0, -18.0),
                    egui::Align2::LEFT_BOTTOM,
                    "Scroll: zoom   |   Right-drag: pan   |   Space: pause   |   R: reset",
                    egui::FontId::monospace(12.0),
                    Color32::from_gray(150),
                );
                let graph_pos = rect.right_top() + Vec2::new(-18.0, 18.0);
                painter.text(
                    graph_pos,
                    egui::Align2::RIGHT_TOP,
                    format!(
                        "DIVISIONS {}\nDEATHS {}\nNUTRIENTS {}",
                        self.world.births,
                        self.world.deaths,
                        self.world.food.len()
                    ),
                    egui::FontId::monospace(12.0),
                    Color32::from_gray(180),
                );
            });
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        if let Some(challenge) = self.challenge {
            egui::Window::new(challenge.name())
                .anchor(egui::Align2::CENTER_TOP, [150.0, 75.0])
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.set_max_width(420.0);
                    ui.label(challenge.description());
                    ui.small("You have 8 starting seeds. You may edit genomes between seeds.");
                    ui.add(
                        egui::ProgressBar::new((self.challenge_hold / 10.0).min(1.0)).text(
                            if self.challenge_won {
                                "Complete!".into()
                            } else {
                                format!("{:.1} / 10 seconds sustained", self.challenge_hold)
                            },
                        ),
                    );
                });
        }
        if let Some(id) = self.selected
            && let Some(cell) = self.world.cells.iter().find(|c| c.id == id)
        {
            let cell = cell.clone();
            egui::Window::new("Cell inspector")
                .anchor(egui::Align2::RIGHT_BOTTOM, [-20.0, -70.0])
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("{} / cell {}", cell.genome.name, cell.id));
                    ui.label(format!("{} / mode {}", cell.kind().name(), cell.mode + 1));
                    ui.label(format!("Energy {:.2} / age {:.1}s", cell.energy, cell.age));
                    if ui.button("Copy this genome to editor").clicked() {
                        self.genome = cell.genome.clone();
                        self.mode = cell.mode;
                        self.message(
                            "Genome copied. Edits will affect newly seeded cells.",
                            false,
                        );
                    }
                });
        }
        egui::Window::new("How to play")
            .open(&mut self.help_open)
            .default_width(580.0)
            .default_pos(Pos2::new(370.0, 150.0))
            .show(ctx, |ui| {
                ui.heading("Build life, one mode at a time.");
                ui.label("1. Choose Sun, Food, Swim, or Hunt as a starter genome.");
                ui.label("2. Select one of 20 modes and edit its function and division rules.");
                ui.label("3. Set each daughter's mode. A cell inherits the whole genome.");
                ui.label("4. Seed cells in the dish and watch them grow, divide, or starve.");
                ui.label("5. Turn on adhesion to link daughter cells. Bonded cells share energy.");
                ui.separator();
                ui.label("Sun cells make energy from light. Feeders seek food particles. Swimmers need an energy source: bond them to sun cells. Predators drain prey. Protective cells resist predators.");
                ui.label("Energy pays for survival. At the division threshold, cells split, lose some energy, and switch to their programmed daughter modes. Cells die when energy runs out or at age 180 seconds.");
                ui.label("For a simple swimming colony, use the Swim preset. Mode 1 makes one sun cell and one swimmer, keeping them bonded.");
                ui.separator();
                ui.label("Challenges use fixed environments and eight starting seeds. Keep the target population alive for ten simulated seconds. Use Reset to retry. The food-chain challenge includes a starting prey population.");
                ui.label("Sandbox lets you change light, nutrient supply, viscosity, and mutation probability. Mutations alter daughter genomes, not the editor.");
                ui.label("Save/Load stores JSON experiments, including all living cells and their genomes. Loading enters the sandbox paused. Android saves are not compatible.");
                ui.separator();
                ui.small("Independent Rust adaptation inspired by Cell Lab by Petter Saterskog. Original code, artwork, levels, and Android file formats are not included.");
            });
    }
}

impl eframe::App for LabApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        self.header(ctx);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.colored_label(
                if self.error {
                    Color32::from_rgb(247, 129, 129)
                } else {
                    Color32::from_gray(190)
                },
                &self.status,
            );
            ui.add_space(3.0);
        });
        self.sidebar(ctx);
        self.dish(ctx);
        self.overlays(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> LabApp {
        LabApp::with_context(
            &egui::Context::default(),
            false,
            Arc::new(AtomicBool::new(false)),
        )
    }

    #[test]
    fn save_overwrites_and_load_restores_state_without_challenge_credit() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!(
            "cell-lab-rust-test-{}-{}.experiment.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        app.save_path = path.to_string_lossy().into_owned();
        app.save().unwrap();
        app.genome = Genome::preset(2);
        app.world.step();
        app.save().unwrap();
        let expected = serde_json::to_string(&app.world).unwrap();
        app.challenge = Some(Challenge::Sunshine);
        app.reset();
        app.load().unwrap();
        assert_eq!(app.genome.name, "Swimming colony");
        assert_eq!(serde_json::to_string(&app.world).unwrap(), expected);
        assert!(app.paused);
        assert_eq!(app.challenge, None);
        std::fs::write(&path, "{\"version\":999}").unwrap();
        assert!(app.load().is_err());
        assert_eq!(serde_json::to_string(&app.world).unwrap(), expected);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn single_steps_apply_the_full_sustained_challenge_requirement() {
        let mut app = app();
        app.challenge = Some(Challenge::Sunshine);
        app.reset();
        app.world.sprinkle(&Genome::default(), 0, 60);
        for _ in 0..300 {
            app.advance();
        }
        assert!(!app.challenge_won);
        assert!(app.challenge_hold > 4.9);
        app.world.cells.clear();
        app.advance();
        assert_eq!(app.challenge_hold, 0.0);
        app.world.sprinkle(&Genome::default(), 0, 60);
        for _ in 0..601 {
            app.advance();
        }
        assert!(app.challenge_won);
    }
}
