use crate::app::theme::{
    ACCENT_GOLD, ACCENT_GREEN, BG_BAR, BG_CARD, BG_PANEL, BORDER_GREEN, ERROR_RED, TEXT_MUTED,
    TEXT_PRIMARY, badge, card_frame, green_divider, parameter_slider, tab_button,
};
use cell_lab_rust::sim::{
    CellKind, Challenge, Difficulty, Genome, PhysicsModel, PlateSummary, Profile, Substrate,
};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuTab {
    Challenges,
    Experiments,
    GeneBank,
}

pub enum MenuAction {
    None,
    StartChallenge(Challenge),
    NewPlate(Substrate),
    QuickSandbox,
    OpenSavedPlate(PathBuf),
    DeleteSavedPlate(PathBuf),
    LoadGenomeIntoNewPlate(Genome),
    DuplicateGenomeToBank(Genome),
    DeleteBankGenome(usize),
    ToggleSandboxUnlock(bool),
    OpenGuide,
}

pub struct AdvancedPlateDraft {
    pub open: bool,
    pub substrate: Substrate,
}

impl Default for AdvancedPlateDraft {
    fn default() -> Self {
        Self {
            open: false,
            substrate: Substrate {
                name: "Custom Plate".into(),
                ..Substrate::blank_plate()
            },
        }
    }
}

pub fn draw_menu(
    ctx: &egui::Context,
    tab: &mut MenuTab,
    profile: &Profile,
    saved_plates: &[PlateSummary],
    advanced: &mut AdvancedPlateDraft,
) -> MenuAction {
    let mut action = MenuAction::None;

    // Top Header Bar
    egui::TopBottomPanel::top("menu_bar")
        .frame(
            egui::Frame::new()
                .fill(BG_BAR)
                .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
                .inner_margin(egui::Margin::symmetric(14, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CELL LAB")
                        .size(18.0)
                        .strong()
                        .color(ACCENT_GREEN),
                );
                ui.label(RichText::new("RUST").size(13.0).strong().color(ACCENT_GOLD));
                ui.add_space(18.0);
                if tab_button(ui, "CHALLENGES", *tab == MenuTab::Challenges).clicked() {
                    *tab = MenuTab::Challenges;
                }
                if tab_button(ui, "EXPERIMENTS", *tab == MenuTab::Experiments).clicked() {
                    *tab = MenuTab::Experiments;
                }
                if tab_button(ui, "GENE BANK", *tab == MenuTab::GeneBank).clicked() {
                    *tab = MenuTab::GeneBank;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Guide [H]").clicked() {
                        action = MenuAction::OpenGuide;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Quick Sandbox")
                                    .color(Color32::BLACK)
                                    .strong(),
                            )
                            .fill(ACCENT_GREEN),
                        )
                        .on_hover_text("Open a fresh sandbox plate immediately")
                        .clicked()
                    {
                        action = MenuAction::QuickSandbox;
                    }
                    ui.add_space(6.0);
                    badge(
                        ui,
                        &format!(
                            "{}/{} genes unlocked",
                            profile.unlocked_count(),
                            CellKind::ALL.len()
                        ),
                        Color32::from_rgb(38, 62, 34),
                        ACCENT_GREEN,
                    );
                    badge(
                        ui,
                        &format!(
                            "{}/{} challenges",
                            profile.completed_challenges.len(),
                            Challenge::ALL.len()
                        ),
                        Color32::from_rgb(56, 48, 24),
                        ACCENT_GOLD,
                    );
                });
            });
        });

    // Main Content Area
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(24, 16)),
        )
        .show(ctx, |ui| match *tab {
            MenuTab::Challenges => {
                let a = draw_challenges_tab(ui, profile);
                if !matches!(a, MenuAction::None) {
                    action = a;
                }
            }
            MenuTab::Experiments => {
                let a = draw_experiments_tab(ui, profile, saved_plates, advanced);
                if !matches!(a, MenuAction::None) {
                    action = a;
                }
            }
            MenuTab::GeneBank => {
                let a = draw_gene_bank_tab(ui, profile);
                if !matches!(a, MenuAction::None) {
                    action = a;
                }
            }
        });

    // Advanced Plate Configuration Modal
    if advanced.open {
        let mut open = true;
        egui::Window::new(
            RichText::new("Advanced New Plate Settings")
                .color(ACCENT_GOLD)
                .strong(),
        )
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let s = &mut advanced.substrate;
            ui.horizontal(|ui| {
                ui.label("Plate name:");
                ui.add(egui::TextEdit::singleline(&mut s.name).char_limit(60));
            });
            ui.horizontal(|ui| {
                ui.label("Physics:");
                egui::ComboBox::from_id_salt("advanced_physics")
                    .selected_text(s.physics_model.label())
                    .show_ui(ui, |ui| {
                        for model in PhysicsModel::ALL {
                            ui.selectable_value(&mut s.physics_model, model, model.label());
                        }
                    });
            });
            green_divider(ui);
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.nitrates_enabled, "Nitrates cycle");
                ui.checkbox(&mut s.mobile_food, "Mobile food");
                ui.checkbox(&mut s.kill_at_edge, "Kill at edge");
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.cell_aging, "Cell aging");
                ui.checkbox(&mut s.contamination, "Contamination");
                ui.checkbox(&mut s.point_mutations_only, "Point mutations");
            });
            green_divider(ui);
            ui.add(parameter_slider(&mut s.light_amount, 0.0..=2.0).text("Light amount"));
            ui.add(parameter_slider(&mut s.light_range, 0.0..=1.0).text("Light range"));
            ui.add_enabled(
                !s.physics_model.is_legacy(),
                parameter_slider(&mut s.light_rotation, 0.0..=1.0)
                    .text("Light rotation (rad/s; Calibrated)"),
            );
            ui.add(parameter_slider(&mut s.nutrient_rate, 0.0..=3.0).text("Nutrient rate"));
            ui.add(parameter_slider(&mut s.nutrient_coating, 0.0..=1.0).text("Nutrient coating"));
            ui.add(parameter_slider(&mut s.gravity, 0.0..=1.0).text("Gravity"));
            ui.add(parameter_slider(&mut s.density, 0.0..=1.0).text("Medium density"));
            ui.add(parameter_slider(&mut s.density_gradient, 0.0..=1.0).text("Density gradient"));
            ui.add(parameter_slider(&mut s.salinity, 0.0..=1.0).text("Salinity"));
            ui.add(parameter_slider(&mut s.radiation, 0.0..=1.0).text("Radiation"));
            if s.nitrates_enabled {
                ui.add(
                    parameter_slider(&mut s.initial_nitrates, 0.0..=1000.0)
                        .text("Initial nitrates"),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    advanced.open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("  Create Plate  ")
                                    .color(Color32::BLACK)
                                    .strong(),
                            )
                            .fill(ACCENT_GREEN),
                        )
                        .clicked()
                    {
                        action = MenuAction::NewPlate(s.clone());
                        advanced.open = false;
                    }
                });
            });
        });
        if !open {
            advanced.open = false;
        }
    }

    action
}

fn draw_challenges_tab(ui: &mut egui::Ui, profile: &Profile) -> MenuAction {
    let mut action = MenuAction::None;
    ui.label(
        RichText::new("Tutorials & Challenges")
            .size(19.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.label(
        RichText::new(
            "Complete challenges to unlock specialized cell types for Challenge Mode. All 17 types remain available in Sandbox Experiments.",
        )
        .size(12.5)
        .color(TEXT_MUTED),
    );
    ui.add_space(10.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for challenge in Challenge::ALL {
            let solved = profile.is_completed(challenge);
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(challenge.name())
                                    .size(15.0)
                                    .strong()
                                    .color(if solved { ACCENT_GREEN } else { TEXT_PRIMARY }),
                            );
                            let (bg, fg) = match challenge.difficulty() {
                                Difficulty::Tutorial => {
                                    (Color32::from_rgb(38, 72, 42), ACCENT_GREEN)
                                }
                                Difficulty::Easy => (
                                    Color32::from_rgb(32, 68, 74),
                                    Color32::from_rgb(112, 220, 224),
                                ),
                                Difficulty::Medium => (Color32::from_rgb(76, 58, 22), ACCENT_GOLD),
                                Difficulty::Hard => (Color32::from_rgb(82, 32, 36), ERROR_RED),
                            };
                            badge(ui, challenge.difficulty().label(), bg, fg);
                            if solved {
                                badge(
                                    ui,
                                    "SOLVED",
                                    Color32::from_rgb(34, 78, 38),
                                    Color32::from_rgb(154, 240, 144),
                                );
                            }
                        });
                        ui.label(
                            RichText::new(challenge.description())
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                        let unlocks = challenge.unlocks();
                        if !unlocks.is_empty() {
                            let names: Vec<_> = unlocks.iter().map(|k| k.name()).collect();
                            ui.label(
                                RichText::new(format!("Unlocks: {}", names.join(", ")))
                                    .size(11.5)
                                    .color(ACCENT_GOLD),
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_text = if solved { "Replay" } else { "Play" };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(btn_text).strong())
                                    .min_size(Vec2::new(92.0, 32.0)),
                            )
                            .clicked()
                        {
                            action = MenuAction::StartChallenge(challenge);
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    });
    action
}

fn draw_experiments_tab(
    ui: &mut egui::Ui,
    profile: &Profile,
    saved_plates: &[PlateSummary],
    advanced: &mut AdvancedPlateDraft,
) -> MenuAction {
    let mut action = MenuAction::None;
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(
                    RichText::new("  + New Plate  ")
                        .color(Color32::BLACK)
                        .size(14.0)
                        .strong(),
                )
                .fill(ACCENT_GREEN)
                .min_size(Vec2::new(140.0, 36.0)),
            )
            .clicked()
        {
            action = MenuAction::NewPlate(Substrate::blank_plate());
        }
        if ui
            .add(
                egui::Button::new(RichText::new("  New Advanced Plate...  ").size(13.5))
                    .fill(BG_CARD)
                    .min_size(Vec2::new(180.0, 36.0)),
            )
            .on_hover_text(
                "Configure gravity, density gradient, nitrates, light range, and food coating",
            )
            .clicked()
        {
            advanced.open = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut unlock_all = profile.sandbox_unlock_all;
            if ui
                .checkbox(&mut unlock_all, "All 17 cell types unlocked in Sandbox")
                .changed()
            {
                action = MenuAction::ToggleSandboxUnlock(unlock_all);
            }
        });
    });

    ui.add_space(12.0);
    ui.label(
        RichText::new("Saved Plates")
            .size(16.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.add_space(6.0);

    if saved_plates.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(
                    "No saved plates yet. Create a New Plate, design or seed organisms, and choose Save Plate from the dish toolbar menu.",
                )
                .color(TEXT_MUTED),
            );
        });
    } else {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for plate in saved_plates {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&plate.name).size(15.0).strong());
                            ui.label(
                                RichText::new(format!(
                                    "{} cells   |   Age {:.2} h",
                                    plate.cell_count, plate.age_hours
                                ))
                                .size(12.0)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Delete").clicked() {
                                action = MenuAction::DeleteSavedPlate(plate.path.clone());
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Open").strong())
                                        .min_size(Vec2::new(80.0, 28.0)),
                                )
                                .clicked()
                            {
                                action = MenuAction::OpenSavedPlate(plate.path.clone());
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    action
}

fn draw_gene_bank_tab(ui: &mut egui::Ui, profile: &Profile) -> MenuAction {
    let mut action = MenuAction::None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(
            RichText::new("Your Saved Genomes")
                .size(16.5)
                .strong()
                .color(ACCENT_GOLD),
        );
        ui.add_space(6.0);

        if profile.gene_bank.is_empty() {
            card_frame().show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Your Gene Bank is empty. Open any plate, edit a genome in the Genome tab, and click Save to store it here.",
                    )
                    .color(TEXT_MUTED),
                );
            });
        } else {
            for (idx, g) in profile.gene_bank.iter().enumerate() {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&g.name).size(14.5).strong());
                            ui.label(
                                RichText::new(format!(
                                    "Initial: M{} ({})  |  Modes used: {}",
                                    g.initial_mode + 1,
                                    g.modes[g.initial_mode].kind.name(),
                                    describe_genome_kinds(g)
                                ))
                                .size(12.0)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Delete").clicked() {
                                action = MenuAction::DeleteBankGenome(idx);
                            }
                            if ui
                                .add(
                                    egui::Button::new("Open in Lab")
                                        .min_size(Vec2::new(100.0, 28.0)),
                                )
                                .clicked()
                            {
                                action = MenuAction::LoadGenomeIntoNewPlate(g.clone());
                            }
                        });
                    });
                });
                ui.add_space(5.0);
            }
        }

        ui.add_space(12.0);
        ui.label(
            RichText::new("Built-in Starter Organisms")
                .size(16.5)
                .strong()
                .color(ACCENT_GREEN),
        );
        ui.add_space(6.0);

        for idx in 0..Genome::preset_count() {
            let g = Genome::preset(idx);
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&g.name).size(14.5).strong());
                        ui.label(
                            RichText::new(Genome::preset_summary(idx))
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(format!("Cell types: {}", describe_genome_kinds(&g)))
                                .size(11.5)
                                .color(ACCENT_GOLD),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Save copy").clicked() {
                            action = MenuAction::DuplicateGenomeToBank(g.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new("Open in Lab")
                                    .min_size(Vec2::new(100.0, 28.0)),
                            )
                            .clicked()
                        {
                            action = MenuAction::LoadGenomeIntoNewPlate(g);
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });

    action
}

fn describe_genome_kinds(genome: &Genome) -> String {
    let reach = crate::app::genome_editor::reachable_modes(genome);
    let mut kinds: Vec<&'static str> = Vec::new();
    for (i, used) in reach.iter().enumerate() {
        if *used {
            let name = genome.modes[i].kind.name();
            if !kinds.contains(&name) {
                kinds.push(name);
            }
        }
    }
    kinds.join(", ")
}
