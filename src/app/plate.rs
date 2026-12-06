use crate::app::render::{RenderOptions, draw_world};
use crate::app::settings::{draw_plate_bounds, draw_substrate_groups, limit_label};
use crate::app::theme::{
    ACCENT_GOLD, ACCENT_GREEN, BG_BAR, BG_CARD, BORDER_GREEN, ERROR_RED, HelpPopup, TEXT_MUTED,
    TEXT_PRIMARY, badge, card_frame, green_divider, help_label, parameter_controls,
    parameter_slider, tab_button, zoom_at,
};
use cell_lab_rust::sim::{Challenge, Genome, PhysicsModel, World, distance};
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateTab {
    Substrate,
    Microscope,
    Genome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Synthesizer,
    Tweezers,
    Boost,
    Remove,
    Diagnostics,
}

impl Tool {
    pub const ALL: [Self; 5] = [
        Self::Synthesizer,
        Self::Tweezers,
        Self::Boost,
        Self::Remove,
        Self::Diagnostics,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Synthesizer => "Cell Synthesizer",
            Self::Tweezers => "Optical Tweezers",
            Self::Boost => "Cell Boost",
            Self::Remove => "Cell Removal",
            Self::Diagnostics => "Cell Diagnostics",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Synthesizer => "Add [1]",
            Self::Tweezers => "Tweezers [2]",
            Self::Boost => "Boost [3]",
            Self::Remove => "Remove [4]",
            Self::Diagnostics => "Inspect [5]",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Synthesizer => "Click in the dish to place a cell using the active genome.",
            Self::Tweezers => "Click and drag any cell to pull it and its bonded colony.",
            Self::Boost => "Click or hold over cells to inject nutrient mass.",
            Self::Remove => "Click a cell to remove it from the dish.",
            Self::Diagnostics => "Click a cell to inspect its physiology, signals, and genome.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temperature {
    Freeze,
    SlowObserve,
    Observe,
    Incubate,
    Turbo,
    Custom,
    Superspeed,
}

impl Temperature {
    pub const ALL: [Self; 7] = [
        Self::Freeze,
        Self::SlowObserve,
        Self::Observe,
        Self::Incubate,
        Self::Turbo,
        Self::Custom,
        Self::Superspeed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Freeze => "Freeze (0x)",
            Self::SlowObserve => "Slow observe (0.45x)",
            Self::Observe => "Observe (1x)",
            Self::Incubate => "Incubate (6x)",
            Self::Turbo => "Turbo (14x)",
            Self::Custom => "Custom speed",
            Self::Superspeed => "Superspeed (maximum throughput)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Freeze => "Freeze",
            Self::SlowObserve => "Slow",
            Self::Observe => "Observe",
            Self::Incubate => "Incubate",
            Self::Turbo => "Turbo",
            Self::Custom => "Custom",
            Self::Superspeed => "Superspeed",
        }
    }

    pub fn speed_multiplier(self) -> f32 {
        match self {
            Self::Freeze => 0.0,
            Self::SlowObserve => 0.45,
            Self::Observe => 1.0,
            Self::Incubate => 6.0,
            Self::Turbo => 14.0,
            Self::Custom | Self::Superspeed => 0.0,
        }
    }
}

pub enum ToolbarAction {
    None,
    BackToMenu,
    SavePlate,
    Sterilize,
    ResetChallenge,
    OpenJsonModal,
    SingleStep,
    OpenGuide,
    ToggleControls,
    OpenSettings,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_plate_toolbar(
    ctx: &egui::Context,
    plate_name: &str,
    tab: &mut PlateTab,
    tool: &mut Tool,
    temp: &mut Temperature,
    in_challenge: bool,
    cell_count: usize,
    age_hours: f32,
) -> ToolbarAction {
    let mut action = ToolbarAction::None;

    egui::TopBottomPanel::top("plate_toolbar")
        .frame(
            egui::Frame::new()
                .fill(BG_BAR)
                .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
                .inner_margin(egui::Margin::symmetric(10, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let back_label = format!("<  {}", truncate_label(plate_name, 22));
                if ui
                    .add(
                        egui::Button::new(RichText::new(back_label).size(13.5).strong())
                            .frame(false),
                    )
                    .on_hover_text("Return to Main Menu")
                    .clicked()
                {
                    action = ToolbarAction::BackToMenu;
                }

                ui.add_space(10.0);
                if tab_button(ui, "SUBSTRATE", *tab == PlateTab::Substrate).clicked() {
                    *tab = PlateTab::Substrate;
                }
                if tab_button(ui, "MICROSCOPE", *tab == PlateTab::Microscope).clicked() {
                    *tab = PlateTab::Microscope;
                }
                if tab_button(ui, "GENOME", *tab == PlateTab::Genome).clicked() {
                    *tab = PlateTab::Genome;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("?").on_hover_text("How to play [H]").clicked() {
                        action = ToolbarAction::OpenGuide;
                    }

                    // Temperature / speed dropdown
                    egui::ComboBox::from_id_salt("temp_combo")
                        .width(120.0)
                        .selected_text(format!("Temp: {}", temp.short()))
                        .show_ui(ui, |ui| {
                            for t in Temperature::ALL {
                                ui.selectable_value(temp, t, t.label());
                            }
                        });

                    if *temp == Temperature::Freeze && ui.button("Step").clicked() {
                        action = ToolbarAction::SingleStep;
                    }
                    if *tab == PlateTab::Microscope && ui.button("Controls").clicked() {
                        action = ToolbarAction::ToggleControls;
                    }

                    // Tool dropdown
                    egui::ComboBox::from_id_salt("tool_combo")
                        .width(128.0)
                        .selected_text(format!("Tool: {}", tool.short()))
                        .show_ui(ui, |ui| {
                            for t in Tool::ALL {
                                ui.selectable_value(tool, t, t.name())
                                    .on_hover_text(t.hint());
                            }
                        });

                    // Dish actions menu button
                    ui.menu_button("Dish", |ui| {
                        if ui.button("Settings...").clicked() {
                            action = ToolbarAction::OpenSettings;
                            ui.close();
                        }
                        if !in_challenge && ui.button("Save Plate to Experiments").clicked() {
                            action = ToolbarAction::SavePlate;
                            ui.close();
                        }
                        if in_challenge {
                            if ui.button("Reset Challenge [R]").clicked() {
                                action = ToolbarAction::ResetChallenge;
                                ui.close();
                            }
                        } else if ui.button("Sterilize Dish [R]").clicked() {
                            action = ToolbarAction::Sterilize;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Import / Export JSON...").clicked() {
                            action = ToolbarAction::OpenJsonModal;
                            ui.close();
                        }
                    });

                    ui.add_space(6.0);
                    if ctx.content_rect().width() >= 1100.0 {
                        ui.label(
                            RichText::new(format!("{cell_count} cells  |  {age_hours:.2} h"))
                                .monospace()
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    }
                });
            });
        });

    action
}

pub enum SubstrateAction {
    None,
    OpenInfo,
    LoadSuggestedPreset,
    ResetChallenge,
    Error(String),
}

#[allow(clippy::too_many_arguments)]
pub fn draw_substrate_tab(
    ui: &mut egui::Ui,
    world: &mut World,
    challenge: Option<Challenge>,
    challenge_hold: f32,
    challenge_won: bool,
    seeds_left: usize,
    help_popup: &mut Option<HelpPopup>,
) -> SubstrateAction {
    let mut action = SubstrateAction::None;
    let locked = challenge.is_some();

    egui::Frame::new()
        .fill(BG_CARD)
        .inner_margin(egui::Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Summary Strip
                card_frame().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Age: {:.2} h   |   Cells: {} / {}   |   Food: {:.1} ({} chunks)   |   Bonds: {}",
                                world.age_hours(),
                                world.cells.len(),
                                limit_label(world.substrate.cell_limit),
                                world.total_food_mass(),
                                world.food.len(),
                                world.bonds.len()
                            ))
                            .monospace()
                            .size(13.0)
                            .color(TEXT_PRIMARY),
                        );
                        if world.substrate.nitrates_enabled {
                            ui.label(
                                RichText::new(format!("  |  Nitrates: {:.1}", world.nitrates))
                                    .monospace()
                                    .size(13.0)
                                    .color(Color32::from_rgb(138, 194, 255)),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Info").clicked() {
                                action = SubstrateAction::OpenInfo;
                            }
                        });
                    });
                });

                ui.add_space(10.0);

                // Challenge Briefing Card if active
                if let Some(ch) = challenge {
                    card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(ch.name())
                                    .size(15.5)
                                    .strong()
                                    .color(ACCENT_GOLD),
                            );
                            badge(
                                ui,
                                ch.difficulty().label(),
                                Color32::from_rgb(56, 48, 24),
                                ACCENT_GOLD,
                            );
                            if challenge_won {
                                badge(
                                    ui,
                                    "COMPLETED",
                                    Color32::from_rgb(36, 80, 42),
                                    ACCENT_GREEN,
                                );
                            }
                        });
                        ui.label(RichText::new(ch.description()).size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Seeds remaining: {seeds_left} / {}", ch.seed_limit()))
                                    .color(ACCENT_GREEN)
                                    .strong(),
                            );
                            ui.add_space(12.0);
                            ui.add(
                                egui::ProgressBar::new((challenge_hold / 10.0).clamp(0.0, 1.0))
                                    .desired_width(220.0)
                                    .text(if challenge_won {
                                        "Target sustained!".to_string()
                                    } else {
                                        format!("{challenge_hold:.1} / 10.0 s sustained")
                                    }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Reset Challenge").clicked() {
                                    action = SubstrateAction::ResetChallenge;
                                }
                                if ui
                                    .button("Load Reference Genome")
                                    .on_hover_text("Load a verified starter organism for this challenge into the Genome Editor")
                                    .clicked()
                                {
                                    action = SubstrateAction::LoadSuggestedPreset;
                                }
                            });
                        });
                    });
                    ui.add_space(10.0);
                }

                if locked {
                    ui.label(
                        RichText::new("Substrate parameters are locked during challenges. Switch to Microscope or Genome to experiment.")
                            .size(12.0)
                            .color(ACCENT_GOLD),
                    );
                    ui.add_space(6.0);
                }

                // Editable plate name when in sandbox
                let mut physics_model = world.substrate.physics_model;
                ui.add_enabled_ui(!locked, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Plate name:").color(TEXT_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut world.substrate.name)
                                .char_limit(60)
                                .desired_width(260.0),
                        );
                        ui.add_space(20.0);
                        ui.label(RichText::new("Physics:").color(TEXT_MUTED));
                        egui::ComboBox::from_id_salt("plate_physics")
                            .selected_text(physics_model.label())
                            .show_ui(ui, |ui| {
                                for model in PhysicsModel::ALL {
                                    ui.selectable_value(&mut physics_model, model, model.label());
                                }
                            })
                            .response
                            .on_hover_text(
                                "Legacy preserves v0.3 simulation dynamics. Calibrated applies the new rules. Switching can change how existing organisms develop.",
                            );
                    });
                    world.set_physics_model(physics_model);
                    let before = world.substrate.clone();
                    let mut draft = before.clone();
                    egui::CollapsingHeader::new("Advanced plate settings and unrestricted inputs")
                        .show(ui, |ui| {
                            draw_plate_bounds(ui, &mut draft);
                            draw_substrate_groups(ui, &mut draft);
                        });
                    if draft != before && let Err(error) = world.apply_substrate(draft) {
                        action = SubstrateAction::Error(error);
                    }
                });
                green_divider(ui);

                // Two-column Substrate Controls
                ui.add_enabled_ui(!locked, |ui| {
                    ui.columns(2, |cols| {
                        // Left Column: Checkboxes + Advanced Physics
                        cols[0].label(
                            RichText::new("Dish Rules & Environment")
                                .size(14.0)
                                .strong()
                                .color(ACCENT_GOLD),
                        );
                        cols[0].add_space(6.0);
                        let sub = &mut world.substrate;

                        check_help(
                            &mut cols[0],
                            &mut sub.contamination,
                            "Random-cell contamination",
                            "Contamination",
                            "Periodically introduces random wild cells into the dish to test whether your organism can outcompete intruders.",
                            help_popup,
                        );
                        check_help(
                            &mut cols[0],
                            &mut sub.kill_at_edge,
                            "Kill cells at dish edge",
                            "Kill cells at edge",
                            "Makes the glass rim lethal: any cell touching the outer wall dies immediately.",
                            help_popup,
                        );
                        check_help(
                            &mut cols[0],
                            &mut sub.point_mutations_only,
                            "Point mutations only",
                            "Point mutations only",
                            "Restricts radiation mutations to small numeric tweaks instead of abrupt cell-type or wiring changes.",
                            help_popup,
                        );
                        check_help(
                            &mut cols[0],
                            &mut sub.cell_aging,
                            "Cell aging",
                            "Cell aging",
                            "Cells die of senescence after reaching the maximum cell age unless they divide first.",
                            help_popup,
                        );
                        check_help(
                            &mut cols[0],
                            &mut sub.mobile_food,
                            "Mobile food",
                            "Mobile food",
                            "Calibrated: enables ambient drift and gravity for food. When disabled, food stays fixed unless actively pushed by cells. Legacy preserves v0.3 food motion.",
                            help_popup,
                        );
                        check_help(
                            &mut cols[0],
                            &mut sub.nitrates_enabled,
                            "Nitrates cycle",
                            "Nitrates cycle",
                            "Cell divisions and Secrocyte secretions consume substrate nitrates, requiring Nitrocytes to replenish the pool.",
                            help_popup,
                        );

                        cols[0].add_space(10.0);
                        cols[0].label(
                            RichText::new("Gravity, Buoyancy & Limits")
                                .size(14.0)
                                .strong()
                                .color(ACCENT_GOLD),
                        );
                        cols[0].add_space(6.0);

                        sub_slider(
                            &mut cols[0],
                            "Gravity:",
                            "Gravity",
                            "Pulls dense cells and food downward while pushing lighter Buoyocytes upward.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.gravity, 0.0..=1.0).fixed_decimals(2));
                            },
                        );
                        sub_slider(
                            &mut cols[0],
                            "Medium density:",
                            "Medium density",
                            "Baseline fluid density compared against each cell's density under gravity.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.density, 0.0..=1.0).fixed_decimals(2));
                            },
                        );
                        sub_slider(
                            &mut cols[0],
                            "Density gradient:",
                            "Density gradient",
                            "Makes deeper fluid denser than surface fluid so Buoyocytes settle at distinct depth layers.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.density_gradient, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[0],
                            "Max age (h):",
                            "Maximum cell age",
                            "Lifespan in simulated hours before an undivided cell dies when Cell aging is enabled.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.max_age_hours, 1.0..=48.0)
                                        .fixed_decimals(1),
                                );
                            },
                        );

                        // Right Column: Core Substrate Sliders
                        cols[1].label(
                            RichText::new("Substrate Physics & Nutrients")
                                .size(14.0)
                                .strong()
                                .color(ACCENT_GOLD),
                        );
                        cols[1].add_space(6.0);
                        let sub = &mut world.substrate;

                        sub_slider(
                            &mut cols[1],
                            "Radiation:",
                            "Radiation (mutation rate)",
                            "Probability that daughter cells mutate during division.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.radiation, 0.0..=1.0).fixed_decimals(2));
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Viscosity:",
                            "Viscosity",
                            "Fluid drag proportional to velocity. Higher viscosity slows swimming and drifting.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.viscosity, 0.2..=3.0).fixed_decimals(2));
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Dynamic friction:",
                            "Dynamic friction",
                            "Surface drag acting continuously on moving cells.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.dynamic_friction, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Static friction:",
                            "Static friction",
                            "Force threshold required before stationary cells begin sliding.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.static_friction, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Nutrient rate:",
                            "Nutrient rate",
                            "How quickly fresh nutrient particles appear across the dish.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.nutrient_rate, 0.0..=3.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Nutrient chunk size:",
                            "Nutrient chunk size",
                            "Mass carried by each individual nutrient drop. Larger drops appear less frequently for the same rate.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.nutrient_chunk_size, 0.2..=2.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Nutrient lumpiness:",
                            "Nutrient lumpiness",
                            "Tendency for new nutrient particles to spawn in concentrated clusters rather than uniformly.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.nutrient_lumpiness, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Nutrient lump size:",
                            "Nutrient lump size",
                            "Number of particles placed together in each nutrient cluster.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.nutrient_lump_size, 1..=15));
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Nutrient coating:",
                            "Nutrient coating",
                            "Protective shell around food particles. Calibrated physics requires a Coat-dissolver Secrocyte to strip it before ingestion. Legacy physics retains inefficient digestion through coatings.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.nutrient_coating, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Salinity:",
                            "Salinity",
                            "Low salinity increases osmotic upkeep cost; high salinity reduces metabolic drain and extends survival.",
                            help_popup,
                            |ui| {
                                ui.add(parameter_slider(&mut sub.salinity, 0.0..=1.0).fixed_decimals(2));
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Light amount:",
                            "Light amount",
                            "Overall illumination driving Photocytes and warming the optical microscope field.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.light_amount, 0.0..=2.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Light range:",
                            "Light range",
                            "At 1.0 the dish is evenly lit. Calibrated physics uses a curved field concentrated near the source-facing rim; zero leaves it unlit. Legacy physics retains the v0.3 linear depth cutoff.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut sub.light_range, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                        sub_slider(
                            &mut cols[1],
                            "Light rotation:",
                            "Light rotation",
                            "Calibrated physics only. Counter-clockwise motion of the light source, in radians per simulated second. Zero stops it at its current angle. Freeze pauses its motion with the rest of the plate.",
                            help_popup,
                            |ui| {
                                ui.add_enabled(
                                    !sub.physics_model.is_legacy(),
                                    parameter_slider(&mut sub.light_rotation, 0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                    });
                });
            });
        });

    action
}

pub enum MicroscopeEvent {
    None,
    Status(String, bool),
    CopyGenomeToEditor(Genome, usize, bool),
    SeedEight,
    AddFood,
    FillFood,
    NextChallenge(Challenge),
}

#[allow(clippy::too_many_arguments)]
pub fn draw_microscope_tab(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    world: &mut World,
    genome: &Genome,
    tool: Tool,
    zoom: &mut f32,
    pan: &mut Vec2,
    show_guides: &mut bool,
    selected_cell: &mut Option<u64>,
    tweezers_cell: &mut Option<u64>,
    challenge: Option<Challenge>,
    challenge_hold: f32,
    challenge_won: bool,
    seeds_left: &mut usize,
) -> MicroscopeEvent {
    let mut event = MicroscopeEvent::None;
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = response.rect;

    if response.hovered() {
        let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01
            && let Some(pointer) = response.hover_pos()
        {
            zoom_at(
                zoom,
                pan,
                rect.center(),
                pointer,
                (scroll * 0.0022).exp(),
                0.55..=12.0,
            );
        }
    }
    if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        *pan += ctx.input(|i| i.pointer.delta());
    }
    if response.double_clicked_by(egui::PointerButton::Secondary) {
        *zoom = 1.0;
        *pan = Vec2::ZERO;
    }

    let scale = rect.width().min(rect.height()) / (world.radius() * 2.0 + 36.0) * *zoom;
    let center = rect.center() + *pan;
    let screen_to_world = |p: Pos2| {
        let v = (p - center) / scale;
        [v.x, v.y]
    };

    let pointer_pos = response.interact_pointer_pos().or_else(|| {
        if response.hovered() {
            ctx.input(|i| i.pointer.hover_pos())
        } else {
            None
        }
    });

    // Tool interactions
    let primary_down = ctx.input(|i| i.pointer.primary_down());
    let boost_radius = 24.0;
    let mut tweezers_target = None;
    let mut boost_cursor = None;

    match tool {
        Tool::Synthesizer => {
            if response.clicked_by(egui::PointerButton::Primary)
                && let Some(ptr) = response.interact_pointer_pos()
            {
                let pos = screen_to_world(ptr);
                if challenge.is_some() && *seeds_left == 0 {
                    event = MicroscopeEvent::Status(
                        "No starting seeds remaining. Reset the challenge to try again.".into(),
                        true,
                    );
                } else if world.seed(genome, genome.initial_mode, pos) {
                    if challenge.is_some() {
                        *seeds_left = seeds_left.saturating_sub(1);
                    }
                    event = MicroscopeEvent::Status(
                        format!(
                            "Synthesized M{} ({}) from '{}'.",
                            genome.initial_mode + 1,
                            genome.modes[genome.initial_mode].kind.name(),
                            genome.name
                        ),
                        false,
                    );
                } else {
                    event = MicroscopeEvent::Status(
                        format!(
                            "Place cells inside the dish rim (cell limit: {}).",
                            limit_label(world.substrate.cell_limit)
                        ),
                        true,
                    );
                }
            }
        }
        Tool::Tweezers => {
            if response.drag_started_by(egui::PointerButton::Primary)
                && let Some(ptr) = response.interact_pointer_pos()
            {
                let pos = screen_to_world(ptr);
                *tweezers_cell = world.pick_cell(pos, (10.0 / scale).max(4.0));
            }
            if primary_down
                && let Some(tid) = *tweezers_cell
                && let Some(ptr) = pointer_pos
            {
                world.tweezers_pull(tid, screen_to_world(ptr));
                tweezers_target = Some(ptr);
            }
            if !primary_down {
                *tweezers_cell = None;
            }
        }
        Tool::Boost => {
            if let Some(ptr) = pointer_pos {
                boost_cursor = Some((ptr, boost_radius));
                if primary_down && response.is_pointer_button_down_on() && response.hovered() {
                    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
                    let initial = ctx.input(|i| i.pointer.primary_pressed());
                    let mass = if initial { 0.55 } else { dt * 3.3 };
                    let boosted = world.boost_at(screen_to_world(ptr), boost_radius, mass);
                    ctx.request_repaint();
                    if boosted > 0 && initial {
                        event = MicroscopeEvent::Status(
                            format!("Boosted {boosted} cell(s) with nutrient energy."),
                            false,
                        );
                    }
                }
            }
        }
        Tool::Remove => {
            if response.clicked_by(egui::PointerButton::Primary)
                && let Some(ptr) = response.interact_pointer_pos()
            {
                let pos = screen_to_world(ptr);
                if let Some(id) = world.pick_cell(pos, (6.0 / scale).max(3.0)) {
                    world.remove_cell(id);
                    if *selected_cell == Some(id) {
                        *selected_cell = None;
                    }
                    event = MicroscopeEvent::Status("Cell removed.".into(), false);
                }
            }
        }
        Tool::Diagnostics => {
            if response.clicked_by(egui::PointerButton::Primary)
                && let Some(ptr) = response.interact_pointer_pos()
            {
                let pos = screen_to_world(ptr);
                *selected_cell = world.pick_cell(pos, (7.0 / scale).max(3.0));
            }
        }
    }

    // Draw the optical microscope world!
    draw_world(
        &painter,
        rect,
        world,
        center,
        scale,
        RenderOptions {
            show_guides: *show_guides,
            show_split_ring: *show_guides,
            show_mode_labels: *show_guides,
            dark_preview_bg: false,
            selected_cell: *selected_cell,
            tweezers_cell: *tweezers_cell,
            tweezers_target,
            boost_cursor,
            highlight_mode: None,
        },
    );

    // Subtle floating HUD controls inside microscope corners
    egui::Area::new(egui::Id::new("microscope_hud_tl"))
        .fixed_pos(rect.left_top() + Vec2::new(12.0, 12.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 24, 21, 210))
                .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Tool: {}", tool.name()))
                                .color(ACCENT_GOLD)
                                .size(12.0)
                                .strong(),
                        );
                        if tool == Tool::Synthesizer {
                            ui.label(
                                RichText::new(format!(
                                    "  ->  {} (M{} {})",
                                    truncate_label(&genome.name, 16),
                                    genome.initial_mode + 1,
                                    genome.modes[genome.initial_mode].kind.name()
                                ))
                                .size(11.5)
                                .color(TEXT_PRIMARY),
                            );
                        }
                    });
                    if challenge.is_some() {
                        ui.label(
                            RichText::new(format!("Starting seeds left: {}", *seeds_left))
                                .size(11.5)
                                .color(ACCENT_GREEN),
                        );
                    }
                });
        });

    // Bottom-left quick bar
    egui::Area::new(egui::Id::new("microscope_hud_bl"))
        .fixed_pos(rect.left_bottom() + Vec2::new(12.0, -44.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 24, 21, 210))
                .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(show_guides, "Guides")
                            .on_hover_text("Show split planes, headings, and split-size rings");
                        if ui
                            .button(format!("{:.0}%", *zoom * 100.0))
                            .on_hover_text("Reset zoom & pan")
                            .clicked()
                        {
                            *zoom = 1.0;
                            *pan = Vec2::ZERO;
                        }
                        if ui.button("Seed 8").clicked() {
                            event = MicroscopeEvent::SeedEight;
                        }
                        if challenge.is_none() {
                            if ui.button("+ Food").clicked() {
                                event = MicroscopeEvent::AddFood;
                            }
                            let fill_hover = if world.substrate.food_limit == 0 {
                                "Maximum food particles is unlimited (0); set a finite limit in Controls to fill to max".to_string()
                            } else {
                                format!(
                                    "Fill food up to the plate's maximum limit ({} particles)",
                                    world.substrate.food_limit
                                )
                            };
                            if ui.button("Max Food").on_hover_text(fill_hover).clicked() {
                                event = MicroscopeEvent::FillFood;
                            }
                        }
                    });
                });
        });

    // Challenge objective pill at top-center
    if let Some(ch) = challenge {
        egui::Area::new(egui::Id::new("microscope_challenge_pill"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 52.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(20, 24, 21, 224))
                    .stroke(Stroke::new(
                        1.2_f32,
                        if challenge_won {
                            ACCENT_GREEN
                        } else {
                            ACCENT_GOLD
                        },
                    ))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_max_width(440.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(ch.name())
                                    .color(if challenge_won {
                                        ACCENT_GREEN
                                    } else {
                                        ACCENT_GOLD
                                    })
                                    .strong()
                                    .size(12.5),
                            );
                            if challenge_won {
                                badge(
                                    ui,
                                    "SOLVED!",
                                    Color32::from_rgb(36, 86, 40),
                                    Color32::from_rgb(164, 246, 152),
                                );
                                if let Some(pos) = Challenge::ALL.iter().position(|&c| c == ch)
                                    && let Some(&next) = Challenge::ALL.get(pos + 1)
                                    && ui.button("Next Challenge ->").clicked()
                                {
                                    event = MicroscopeEvent::NextChallenge(next);
                                }
                            }
                        });
                        ui.label(
                            RichText::new(ch.description())
                                .size(11.5)
                                .color(TEXT_PRIMARY),
                        );
                        ui.add(
                            egui::ProgressBar::new((challenge_hold / 10.0).clamp(0.0, 1.0))
                                .desired_height(14.0)
                                .text(if challenge_won {
                                    "Challenge complete!".to_string()
                                } else {
                                    format!("{challenge_hold:.1} / 10.0 s sustained")
                                }),
                        );
                    });
            });
    }

    // Cell Diagnostics Panel when a cell is selected
    if let Some(id) = *selected_cell {
        if let Some(cell) = world.cells.iter().find(|c| c.id == id).cloned() {
            let bonds_n = world
                .bonds
                .iter()
                .filter(|b| b.a == id || b.b == id)
                .count();
            let mut open = true;
            egui::Window::new(
                RichText::new("Cell Diagnostics")
                    .color(ACCENT_GOLD)
                    .strong(),
            )
            .open(&mut open)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-14.0, -40.0])
            .collapsible(false)
            .resizable(false)
            .default_width(250.0)
            .show(ctx, |ui| {
                let m = cell.mode_ref();
                ui.label(
                    RichText::new(format!("{} (#{})", cell.genome.name, cell.id))
                        .strong()
                        .size(13.0),
                );
                ui.label(
                    RichText::new(format!(
                        "{}  |  Mode M{}{}",
                        cell.kind().name(),
                        cell.mode + 1,
                        if cell.mirrored { " (Mirrored)" } else { "" }
                    ))
                    .color(ACCENT_GREEN)
                    .size(12.0),
                );
                ui.add_space(4.0);
                let frac = (cell.mass / m.split_mass).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .text(format!("Mass {:.2} / {:.2}", cell.mass, m.split_mass)),
                );
                ui.label(
                    RichText::new(format!(
                        "Age: {:.1} s  |  Bonds: {} / {}",
                        cell.age, bonds_n, m.max_connections
                    ))
                    .size(11.5)
                    .color(TEXT_MUTED),
                );
                // Signal channels readout
                ui.horizontal(|ui| {
                    for (idx, name) in ["S1", "S2", "S3", "S4"].iter().enumerate() {
                        let val = cell.signals[idx];
                        let col = if val.abs() > 0.05 {
                            ACCENT_GOLD
                        } else {
                            TEXT_MUTED
                        };
                        ui.label(
                            RichText::new(format!("{name}:{val:+.1}"))
                                .monospace()
                                .size(10.5)
                                .color(col),
                        );
                    }
                });
                green_divider(ui);
                ui.horizontal(|ui| {
                    if ui.button("Copy Genome").clicked() {
                        event = MicroscopeEvent::CopyGenomeToEditor(
                            cell.genome.clone(),
                            cell.mode,
                            false,
                        );
                    }
                    if ui.button("Open in Editor").clicked() {
                        event = MicroscopeEvent::CopyGenomeToEditor(
                            cell.genome.clone(),
                            cell.mode,
                            true,
                        );
                    }
                });
            });
            if !open {
                *selected_cell = None;
            }
        } else {
            *selected_cell = None;
        }
    }

    // Subtle right-top telemetry when in microscope
    painter.text(
        rect.right_top() + Vec2::new(-14.0, 12.0),
        egui::Align2::RIGHT_TOP,
        format!(
            "CELLS {}  |  BONDS {}  |  FOOD {}\nBIRTHS {}  |  DEATHS {}",
            world.cells.len(),
            world.bonds.len(),
            world.food.len(),
            world.births,
            world.deaths,
        ),
        egui::FontId::monospace(11.5),
        Color32::from_rgba_unmultiplied(32, 34, 42, 200),
    );

    event
}

fn check_help(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    help_title: &str,
    help_body: &str,
    popup: &mut Option<HelpPopup>,
) {
    ui.horizontal(|ui| {
        ui.checkbox(value, "");
        help_label(ui, label, help_title, help_body, popup);
    });
}

fn sub_slider(
    ui: &mut egui::Ui,
    label: &str,
    help_title: &str,
    help_body: &str,
    popup: &mut Option<HelpPopup>,
    widget: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    ui.spacing_mut().slider_width = (ui.available_width() - 224.0).max(60.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(146.0, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(146.0);
                help_label(ui, label, help_title, help_body, popup);
            },
        );
        parameter_controls(ui, widget);
    })
    .response
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn draw_plate_info_modal(ctx: &egui::Context, open: &mut bool, world: &World) {
    if !*open {
        return;
    }
    let mut stay = true;
    egui::Window::new(
        RichText::new("Substrate Statistics")
            .color(ACCENT_GOLD)
            .strong(),
    )
    .open(&mut stay)
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
    .default_width(340.0)
    .show(ctx, |ui| {
        ui.label(RichText::new(&world.substrate.name).size(15.0).strong());
        green_divider(ui);
        ui.label(format!(
            "Simulated age: {:.2} hours ({:.0} s)",
            world.age_hours(),
            world.elapsed
        ));
        ui.label(format!(
            "Living cells: {} / {}",
            world.cells.len(),
            limit_label(world.substrate.cell_limit)
        ));
        ui.label(format!("Adhesin bonds: {}", world.bonds.len()));
        ui.label(format!(
            "Total divisions: {}  |  Total deaths: {}",
            world.births, world.deaths
        ));
        ui.label(format!(
            "Food chunks: {} (total mass {:.1})",
            world.food.len(),
            world.total_food_mass()
        ));
        if world.substrate.nitrates_enabled {
            ui.label(format!("Available nitrates: {:.1}", world.nitrates));
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new("Population by Cell Type")
                .color(ACCENT_GREEN)
                .strong(),
        );
        let mut any = false;
        for kind in cell_lab_rust::sim::CellKind::ALL {
            let n = world.cells.iter().filter(|c| c.kind() == kind).count();
            if n > 0 {
                any = true;
                ui.label(format!("  {}: {}", kind.name(), n));
            }
        }
        if !any {
            ui.label(RichText::new("  (Dish is sterile)").color(TEXT_MUTED));
        }
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Close").clicked() {
                *open = false;
            }
        });
    });
    if !stay {
        *open = false;
    }
}

#[allow(dead_code)]
fn _keep_unused_color_import() -> Color32 {
    let _ = (BG_CARD, ERROR_RED, distance([0.0; 2], [0.0; 2]));
    BG_CARD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advanced_substrate_physics_selection_is_not_overwritten_by_the_main_selector() {
        fn render(
            ctx: &egui::Context,
            world: &mut World,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(1280.0, 1200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        draw_substrate_tab(ui, world, None, 0.0, false, 8, &mut None);
                    });
                },
            )
        }
        fn last_label(output: &egui::FullOutput, label: &str) -> Pos2 {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap_or_else(|| panic!("Missing visible control: {label}"))
        }
        fn click(ctx: &egui::Context, world: &mut World, pos: Pos2) {
            for pressed in [true, false] {
                let _ = render(
                    ctx,
                    world,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
        }
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.0);
        let mut world = World::empty();
        world.set_physics_model(PhysicsModel::LegacyV03);
        let _ = render(&ctx, &mut world, Vec::new());
        let output = render(&ctx, &mut world, Vec::new());
        click(
            &ctx,
            &mut world,
            last_label(&output, "Advanced plate settings and unrestricted inputs"),
        );
        let _ = render(&ctx, &mut world, Vec::new());
        let output = render(&ctx, &mut world, Vec::new());
        click(
            &ctx,
            &mut world,
            last_label(&output, PhysicsModel::LegacyV03.label()),
        );
        let output = render(&ctx, &mut world, Vec::new());
        click(
            &ctx,
            &mut world,
            last_label(&output, PhysicsModel::Calibrated.label()),
        );
        assert_eq!(world.substrate.physics_model, PhysicsModel::Calibrated);
        let _ = render(&ctx, &mut world, Vec::new());
        assert_eq!(world.substrate.physics_model, PhysicsModel::Calibrated);
    }

    #[test]
    fn opening_substrate_settings_does_not_modify_parameters() {
        let ctx = egui::Context::default();
        let mut world = World::empty();
        world.substrate.viscosity = 1.234567;
        world.substrate.max_age_hours = 1.5;
        let original = world.substrate.clone();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(960.0, 640.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    draw_substrate_tab(ui, &mut world, None, 0.0, false, 8, &mut None);
                });
            },
        );
        assert_eq!(world.substrate, original);
    }

    #[test]
    fn substrate_slider_stays_inside_its_column() {
        for width in [960.0, 1280.0] {
            let ctx = egui::Context::default();
            crate::app::theme::apply_theme(&ctx);
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(width, 640.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.columns(2, |columns| {
                            for column in columns {
                                let right = column.max_rect().right();
                                let mut value = 0.0;
                                let row = sub_slider(
                                    column,
                                    "Density gradient:",
                                    "Density",
                                    "Density",
                                    &mut None,
                                    |ui| {
                                        ui.add(
                                            parameter_slider(&mut value, 0.0..=1.0)
                                                .fixed_decimals(2),
                                        );
                                    },
                                );
                                assert!(
                                    row.rect.right() <= right,
                                    "slider overflows by {}",
                                    row.rect.right() - right
                                );
                            }
                        });
                    });
                },
            );
        }
    }
}
