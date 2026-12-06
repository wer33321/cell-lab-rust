use crate::app::render::{RenderOptions, draw_world};
use crate::app::theme::{
    ACCENT_GOLD, ACCENT_GREEN, BG_BAR, BG_CARD, BG_PREVIEW, BORDER_GREEN, HelpPopup, TEXT_MUTED,
    green_divider, help_label, parameter_controls, parameter_slider, zoom_at,
};
use cell_lab_rust::sim::{
    CellKind, DevelopmentPreview, Genome, MODE_COUNT, NeuroMode, PhysicsModel, Profile,
    SecretionKind, SenseTarget, SignalChannel, snap_angle, snap_unit,
};
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};
use std::collections::VecDeque;
use std::f32::consts::PI;

pub struct GenomeEditorState {
    pub mode: usize,
    pub timeline: f32,
    pub playing: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub snap_values: bool,
    pub show_mode_labels: bool,
    pub load_popup_open: bool,
    pub save_popup_open: bool,
    pending_delete: Option<(usize, String)>,
    pub physics_model: PhysicsModel,
    preview: DevelopmentPreview,
    fit_requested: bool,
}

impl Default for GenomeEditorState {
    fn default() -> Self {
        Self {
            mode: 0,
            timeline: 0.0,
            playing: false,
            zoom: 6.0,
            pan: Vec2::ZERO,
            snap_values: true,
            show_mode_labels: false,
            load_popup_open: false,
            save_popup_open: false,
            pending_delete: None,
            physics_model: PhysicsModel::Calibrated,
            preview: DevelopmentPreview::default(),
            fit_requested: true,
        }
    }
}

pub enum GenomeAction {
    None,
    SaveToBank,
    Loaded(String),
    DeleteFromBank(usize, String),
}

impl GenomeEditorState {
    pub fn invalidate_preview(&mut self) {
        self.preview = DevelopmentPreview::default();
        self.fit_requested = true;
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        genome: &mut Genome,
        profile: &Profile,
        in_challenge: bool,
        help_popup: &mut Option<HelpPopup>,
    ) -> GenomeAction {
        let mut action = GenomeAction::None;

        if self.playing {
            let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
            self.timeline += dt * 0.14;
            if self.timeline > 1.0 {
                self.timeline = 0.0;
            }
            ctx.request_repaint();
        }

        let total_rect = ui.available_rect_before_wrap();
        let split_x = total_rect.left() + (total_rect.width() * 0.50).clamp(320.0, 740.0);
        let left_rect = egui::Rect::from_min_max(
            total_rect.min,
            egui::pos2(split_x - 1.0, total_rect.bottom()),
        );
        let right_rect =
            egui::Rect::from_min_max(egui::pos2(split_x + 1.0, total_rect.top()), total_rect.max);

        // Divider between preview and controls
        ui.painter().line_segment(
            [
                egui::pos2(split_x, total_rect.top()),
                egui::pos2(split_x, total_rect.bottom()),
            ],
            Stroke::new(1.5_f32, BORDER_GREEN),
        );

        // RIGHT PANE: Full Mode Parameter Editor
        let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
        egui::Frame::new()
            .fill(BG_CARD)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(&mut right_ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::ScrollArea::vertical().show(ui, |ui| {
                    action = self.draw_controls_pane(ui, genome, profile, in_challenge, help_popup);
                });

                let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
                self.draw_preview_pane(ctx, &mut left_ui, genome);
            });

        // Gene Bank / Starter Load Modal
        if self.load_popup_open || self.save_popup_open {
            let saving = self.save_popup_open;
            let mut open = true;
            egui::Window::new(RichText::new(if saving { "Save Genome" } else { "Load Genome" }).color(ACCENT_GOLD).strong())
                .open(&mut open)
                .fade_in(false)
                .collapsible(false)
                .resizable(true)
                .default_size([460.0, 440.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    if saving {
                        ui.horizontal(|ui| {
                            ui.label("Save as:");
                            ui.add(egui::TextEdit::singleline(&mut genome.name).char_limit(60));
                        });
                        let replacing = profile.gene_bank.iter().any(|saved| saved.name == genome.name);
                        if ui.add_enabled(genome.is_valid(), egui::Button::new(if replacing { "Replace saved genome" } else { "Save to Gene Bank" })).clicked() {
                            action = GenomeAction::SaveToBank;
                        }
                        ui.label(RichText::new("Select a bank name to replace it, or enter a new name. Deleting a saved genome does not erase the active editor or living cells.").small().color(TEXT_MUTED));
                        green_divider(ui);
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if !profile.gene_bank.is_empty() {
                            ui.label(RichText::new("Your Gene Bank").color(ACCENT_GOLD).strong());
                            ui.add_space(4.0);
                            for (index, saved) in profile.gene_bank.iter().enumerate() {
                                let allowed = !in_challenge
                                    || genome_uses_only_unlocked(saved, profile, true);
                                ui.horizontal(|ui| {
                                    let btn = ui.add_enabled(
                                        allowed,
                                        egui::Button::new(&saved.name)
                                            .min_size(Vec2::new(180.0, 26.0)),
                                    );
                                    if btn.clicked() {
                                        if saving {
                                            genome.name = saved.name.clone();
                                        } else {
                                            *genome = saved.clone();
                                            self.mode = genome.initial_mode;
                                            self.invalidate_preview();
                                            action = GenomeAction::Loaded(saved.name.clone());
                                            self.load_popup_open = false;
                                        }
                                    }
                                    if ui.button("Delete...").clicked() {
                                        self.pending_delete = Some((index, saved.name.clone()));
                                    }
                                    if !allowed {
                                        ui.label(
                                            RichText::new("(contains locked cell types)")
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            }
                            green_divider(ui);
                        }
                        if !saving {
                        ui.label(
                            RichText::new("Starter Genomes")
                                .color(ACCENT_GREEN)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        for idx in 0..Genome::preset_count() {
                            let preset = Genome::preset(idx);
                            let allowed =
                                !in_challenge || genome_uses_only_unlocked(&preset, profile, true);
                            ui.horizontal(|ui| {
                                let btn = ui.add_enabled(
                                    allowed,
                                    egui::Button::new(&preset.name)
                                        .min_size(Vec2::new(160.0, 26.0)),
                                );
                                if btn.clicked() {
                                    *genome = preset.clone();
                                    self.mode = genome.initial_mode;
                                    self.invalidate_preview();
                                    action = GenomeAction::Loaded(preset.name);
                                    self.load_popup_open = false;
                                }
                                let summary = if allowed {
                                    Genome::preset_summary(idx)
                                } else {
                                    "Locked in Challenge mode until its cell types are unlocked."
                                };
                                ui.label(RichText::new(summary).size(11.5).color(TEXT_MUTED));
                            });
                        }
                        ui.label(RichText::new("Built-in starter genomes are read-only and cannot be deleted.").small().color(TEXT_MUTED));
                        }
                    });
                });
            if !open {
                self.load_popup_open = false;
                self.save_popup_open = false;
            }
        }
        if let Some((index, name)) = self.pending_delete.clone() {
            let mut open = true;
            egui::Window::new("Delete saved genome?")
                .open(&mut open)
                .fade_in(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Delete '{name}' from your Gene Bank?"));
                    ui.label("Living cells and the active editor genome will be kept.");
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.pending_delete = None;
                        }
                        if ui.button("Delete permanently").clicked() {
                            action = GenomeAction::DeleteFromBank(index, name.clone());
                            self.pending_delete = None;
                        }
                    });
                });
            if !open {
                self.pending_delete = None;
            }
        }

        action
    }

    fn draw_preview_pane(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, genome: &Genome) {
        let pane_rect = ui.available_rect_before_wrap();
        let controls_h = 44.0;
        let canvas_rect = egui::Rect::from_min_max(
            pane_rect.min,
            egui::pos2(pane_rect.right(), pane_rect.bottom() - controls_h),
        );
        let bar_rect = egui::Rect::from_min_max(
            egui::pos2(pane_rect.left(), pane_rect.bottom() - controls_h),
            pane_rect.max,
        );

        // Preview Canvas
        let resp = ui.allocate_rect(canvas_rect, Sense::click_and_drag());
        if resp.hovered() {
            let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01
                && let Some(pointer) = resp.hover_pos()
            {
                zoom_at(
                    &mut self.zoom,
                    &mut self.pan,
                    canvas_rect.center(),
                    pointer,
                    (scroll * 0.0025).exp(),
                    0.8..=14.0,
                );
            }
        }
        if resp.dragged() {
            self.pan += ctx.input(|i| i.pointer.delta());
        }
        if resp.double_clicked() {
            self.fit_requested = true;
        }

        let show_labels = self.show_mode_labels;
        let preview = self
            .preview
            .seek_with_physics(genome, self.timeline, self.physics_model);
        let cell_count = preview.cells.len();
        let bond_count = preview.bonds.len();
        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(canvas_rect, 0.0, BG_PREVIEW);

        let base_scale = canvas_rect.width().min(canvas_rect.height()) / 380.0;
        if self.fit_requested {
            let mut bounds = egui::Rect::NOTHING;
            for cell in &preview.cells {
                bounds = bounds.union(egui::Rect::from_center_size(
                    egui::pos2(cell.pos[0], cell.pos[1]),
                    Vec2::splat(cell.split_radius().max(cell.radius()) * 2.0 + 12.0),
                ));
            }
            if bounds.is_finite() {
                let scale = ((canvas_rect.width() - 60.0) / bounds.width().max(64.0))
                    .min((canvas_rect.height() - 80.0) / bounds.height().max(64.0));
                self.zoom = (scale / base_scale).clamp(0.8, 14.0);
                self.pan = -bounds.center().to_vec2() * (base_scale * self.zoom);
            }
            self.fit_requested = false;
        }
        let scale = base_scale * self.zoom;
        let center = canvas_rect.center() + self.pan;

        draw_world(
            &painter,
            canvas_rect,
            preview,
            center,
            scale,
            RenderOptions {
                show_guides: true,
                show_split_ring: true,
                show_mode_labels: show_labels,
                dark_preview_bg: true,
                highlight_mode: Some(self.mode),
                ..Default::default()
            },
        );
        if resp.clicked()
            && !resp.double_clicked()
            && let Some(pointer) = resp.interact_pointer_pos()
        {
            let position = (pointer - center) / scale;
            if let Some(id) = preview.pick_cell([position.x, position.y], 2.0 / scale)
                && let Some(cell) = preview.cells.iter().find(|c| c.id == id)
            {
                self.mode = cell.mode;
            }
        }

        // Subtle overlay caption on preview canvas
        painter.text(
            canvas_rect.left_top() + Vec2::new(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            format!(
                "DEVELOPMENT PREVIEW  |  {} cells  |  {} bonds",
                cell_count, bond_count
            ),
            egui::FontId::monospace(11.5),
            Color32::from_rgb(174, 188, 174),
        );
        painter.text(
            canvas_rect.left_bottom() + Vec2::new(12.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "Click: edit mode  |  Scroll: zoom  |  Drag: pan  |  Double-click: fit",
            egui::FontId::monospace(10.5),
            Color32::from_rgb(122, 136, 124),
        );

        // Bottom Timeline Bar
        let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar_rect));
        egui::Frame::new()
            .fill(BG_BAR)
            .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(&mut bar_ui, |ui| {
                ui.set_min_size(Vec2::new(
                    (bar_rect.width() - 22.0).max(120.0),
                    (bar_rect.height() - 14.0).max(24.0),
                ));
                ui.horizontal_centered(|ui| {
                    if ui
                        .button(if self.playing { "Pause" } else { "Play" })
                        .on_hover_text("Animate organism development timeline")
                        .clicked()
                    {
                        self.playing = !self.playing;
                    }
                    let slider_w = (ui.available_width() - 115.0).max(90.0);
                    ui.spacing_mut().slider_width = slider_w;
                    let sl = ui.add(
                        parameter_slider(&mut self.timeline, 0.0..=1.0)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if sl.dragged() {
                        self.playing = false;
                    }
                    ui.checkbox(&mut self.show_mode_labels, "M#")
                        .on_hover_text("Show mode numbers beneath preview cells");
                    if ui
                        .button("Fit")
                        .on_hover_text("Reset preview zoom")
                        .clicked()
                    {
                        self.fit_requested = true;
                    }
                });
            });
    }

    fn draw_controls_pane(
        &mut self,
        ui: &mut egui::Ui,
        genome: &mut Genome,
        profile: &Profile,
        in_challenge: bool,
        help_popup: &mut Option<HelpPopup>,
    ) -> GenomeAction {
        let action = GenomeAction::None;
        let reachable = reachable_modes(genome);
        self.mode = self.mode.min(genome.modes.len() - 1);

        // Top row: Save / Load / Edit Mode
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new("  Save  ").fill(BG_CARD))
                .on_hover_text("Save this genome to your Gene Bank")
                .clicked()
            {
                self.save_popup_open = true;
                self.load_popup_open = false;
            }
            if ui
                .add(egui::Button::new("  Load  ").fill(BG_CARD))
                .on_hover_text("Load a starter or Gene Bank genome")
                .clicked()
            {
                self.load_popup_open = true;
                self.save_popup_open = false;
            }
            ui.add_space(6.0);
            help_label(
                ui,
                "Edit mode:",
                "Edit mode (M1-M40)",
                "New genomes hold 40 cell modes (M1 to M40). Each mode defines a cell's type, division angles, color, and daughter modes. Older 20-mode genomes keep their size until you explicitly expand them.",
                help_popup,
            );
            egui::ComboBox::from_id_salt("edit_mode_combo")
                .width(145.0)
                .selected_text(format!(
                    "M{} ({})",
                    self.mode + 1,
                    genome.modes[self.mode].kind.name()
                ))
                .show_ui(ui, |ui| {
                    for (idx, mode) in genome.modes.iter().enumerate() {
                        let mark = if idx == genome.initial_mode {
                            "★ "
                        } else if reachable[idx] {
                            "● "
                        } else {
                            "   "
                        };
                        let label = format!("{mark}M{} - {}", idx + 1, mode.kind.name());
                        ui.selectable_value(&mut self.mode, idx, label);
                    }
                });
        });

        // Genome name line
        ui.horizontal(|ui| {
            ui.label(RichText::new("Genome:").color(TEXT_MUTED).size(12.0));
            ui.add(
                egui::TextEdit::singleline(&mut genome.name)
                    .char_limit(80)
                    .desired_width(ui.available_width() - 8.0),
            );
        });
        if genome.modes.len() < MODE_COUNT {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Legacy 20-mode genome").color(TEXT_MUTED).size(12.0));
                if ui
                    .button("Expand to 40 modes")
                    .on_hover_text("Adds unused modes to the editor genome. Existing cells are unchanged. New seeds have a larger set of possible mutation targets.")
                    .clicked()
                {
                    genome.expand_modes();
                    self.invalidate_preview();
                }
            });
        }

        green_divider(ui);

        let mode_count = genome.modes.len();
        let cur_idx = self.mode;
        let is_initial = genome.initial_mode == cur_idx;
        let m = &mut genome.modes[cur_idx];

        // Make adhesin / Prioritize | Cell type / Initial
        ui.columns(2, |cols| {
            cols[0].horizontal(|ui| {
                help_label(
                    ui,
                    "Make adhesin:",
                    "Make adhesin",
                    "When checked, dividing cells glue their daughters together. Bonds share nutrients and mechanical forces. In Calibrated physics, chemical signals travel only through bonds without a Lipocyte.",
                    help_popup,
                );
                ui.checkbox(&mut m.make_adhesin, "");
            });
            cols[0].horizontal(|ui| {
                help_label(
                    ui,
                    "Prioritize:",
                    "Prioritize when starving",
                    "Gives cells in this mode an automatic nutrient-priority boost whenever their mass drops dangerously low, helping vital organs survive scarcity without starving.",
                    help_popup,
                );
                ui.checkbox(&mut m.prioritize, "");
            });

            cols[1].horizontal(|ui| {
                help_label(
                    ui,
                    "Cell type:",
                    "Cell type",
                    "Determines the biological function and internal organelles of cells in this mode. Combine multiple specialized cell types via daughter modes to build multicellular organisms.",
                    help_popup,
                );
                egui::ComboBox::from_id_salt("cell_type_combo")
                    .width(130.0)
                    .selected_text(m.kind.name())
                    .show_ui(ui, |ui| {
                        for kind in CellKind::ALL {
                            let unlocked = profile.is_kind_unlocked(kind, in_challenge);
                            let label = if unlocked {
                                kind.name().to_string()
                            } else {
                                format!("🔒 {}", kind.name())
                            };
                            ui.add_enabled_ui(unlocked, |ui| {
                                if ui
                                    .selectable_label(m.kind == kind, label)
                                    .on_hover_text(kind.description())
                                    .clicked()
                                {
                                    m.kind = kind;
                                    m.color = kind.default_rgb();
                                }
                            });
                        }
                    });
            });
            cols[1].horizontal(|ui| {
                help_label(
                    ui,
                    "Initial:",
                    "Initial mode",
                    "Marks this mode as the starting state when you seed a new cell of this genome into the microscope dish or preview.",
                    help_popup,
                );
                if ui.radio(is_initial, "").clicked() {
                    genome.initial_mode = cur_idx;
                }
            });
        });

        ui.label(
            RichText::new(m.kind.description())
                .size(11.5)
                .color(TEXT_MUTED),
        );

        green_divider(ui);

        // Child 1 & Child 2 rows
        for child_idx in 0..2 {
            ui.label(
                RichText::new(format!("Child {}:", child_idx + 1))
                    .size(12.0)
                    .color(TEXT_MUTED)
                    .strong(),
            );
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                help_label(
                    ui,
                    "Mode:",
                    "Daughter mode",
                    "The mode that this daughter enters immediately after division. New genomes support M1-M40; older genomes retain M1-M20 until expanded.",
                    help_popup,
                );
                let target = &mut m.daughters[child_idx];
                egui::ComboBox::from_id_salt(("child_mode", child_idx))
                    .width(68.0)
                    .selected_text(format!("M{}", *target + 1))
                    .show_ui(ui, |ui| {
                        for idx in 0..mode_count {
                            ui.selectable_value(target, idx, format!("M{}", idx + 1));
                        }
                    });

                ui.add_space(6.0);
                help_label(
                    ui,
                    "Keep adhesin:",
                    "Keep adhesin",
                    "Whether this daughter retains pre-existing adhesin junctions attached to its side of the parent cell upon splitting.",
                    help_popup,
                );
                ui.checkbox(&mut m.keep_adhesin[child_idx], "");

                ui.add_space(6.0);
                help_label(
                    ui,
                    "Mirror:",
                    "Mirror handedness",
                    "Flips this daughter's handedness relative to its parent. Mirrored cells measure split and child angles in the opposite direction, making symmetric bodies easy to program with fewer modes.",
                    help_popup,
                );
                ui.checkbox(&mut m.mirror[child_idx], "");
            });
        }

        green_divider(ui);

        // Snap values checkbox
        ui.horizontal(|ui| {
            help_label(
                ui,
                "Snap values:",
                "Snap values",
                "Snaps angles to 15-degree increments, split mass to 0.1, split ratio to 0.05, and nutrient priority to 0.1.",
                help_popup,
            );
            ui.checkbox(&mut self.snap_values, "");
        });

        let snap = self.snap_values;
        let slider_w = (ui.available_width() - 225.0).max(100.0);
        ui.spacing_mut().slider_width = slider_w;

        // Sliders
        slider_row(
            ui,
            "Split mass:",
            "Split mass",
            "How much metabolic mass a cell in this mode must accumulate before dividing into Child 1 and Child 2.",
            help_popup,
            |ui| {
                if ui
                    .add(parameter_slider(&mut m.split_mass, 0.8..=4.5).fixed_decimals(2))
                    .changed()
                    && snap
                {
                    m.split_mass = snap_unit(m.split_mass, 0.1).clamp(0.8, 4.5);
                }
            },
        );

        slider_row(
            ui,
            "Split ratio:",
            "Split ratio",
            "Fraction of parent mass handed to Child 1 vs Child 2 upon division (0.50 splits evenly).",
            help_popup,
            |ui| {
                if ui
                    .add(parameter_slider(&mut m.split_ratio, 0.15..=0.85).fixed_decimals(2))
                    .changed()
                    && snap
                {
                    m.split_ratio = snap_unit(m.split_ratio, 0.05).clamp(0.15, 0.85);
                }
            },
        );

        slider_row(
            ui,
            "Nutrient priority:",
            "Nutrient priority",
            "Controls nutrient sharing across adhesin bonds. Flow moves from heavier/lower-priority cells toward higher-priority partners until mass is proportional to priority. Higher values on both sides reach equilibrium faster.",
            help_popup,
            |ui| {
                if ui
                    .add(
                        parameter_slider(&mut m.nutrient_priority, 0.1..=10.0)
                            .logarithmic(true)
                            .fixed_decimals(2),
                    )
                    .changed()
                    && snap
                {
                    m.nutrient_priority = snap_unit(m.nutrient_priority, 0.1).clamp(0.1, 10.0);
                }
            },
        );

        angle_row(
            ui,
            "Split angle:",
            "Split angle",
            "At zero, Child 1 is behind the parent and Child 2 is in front. Positive angles turn the dashed division plane counter-clockwise; mirrored parents reverse this.",
            help_popup,
            &mut m.split_angle,
            snap,
        );
        angle_row(
            ui,
            "Child 1 angle:",
            "Child 1 angle",
            "At zero, Child 1 faces Child 2. Positive angles rotate counter-clockwise, or clockwise when the parent is mirrored.",
            help_popup,
            &mut m.child_angles[0],
            snap,
        );
        angle_row(
            ui,
            "Child 2 angle:",
            "Child 2 angle",
            "At zero, Child 2 faces away from Child 1. Positive angles rotate counter-clockwise, or clockwise when the parent is mirrored.",
            help_popup,
            &mut m.child_angles[1],
            snap,
        );

        // Color sliders with live swatch
        let swatch = Color32::from_rgb(
            (m.color[0] * 255.0) as u8,
            (m.color[1] * 255.0) as u8,
            (m.color[2] * 255.0) as u8,
        );
        for (ch, label) in [(0, "Red color:"), (1, "Green color:"), (2, "Blue color:")] {
            slider_row(
                ui,
                label,
                "Cell pigment color",
                "Sets the RGB membrane color of cells in this mode so you can distinguish tissues and strains under the microscope.",
                help_popup,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.add(parameter_slider(&mut m.color[ch], 0.0..=1.0).fixed_decimals(2));
                        if ch == 0 {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(16.0, 14.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, swatch);
                        }
                    });
                },
            );
        }

        ui.add_enabled_ui(m.make_adhesin, |ui| {
            slider_row(
                ui,
                "Adhesin stiffness:",
                "Adhesin stiffness",
                "Controls angular rigidity of newly created adhesin joints. High stiffness preserves organism geometry; low stiffness lets chains flex.",
                help_popup,
                |ui| {
                    ui.add(parameter_slider(&mut m.adhesin_stiffness, 0.0..=1.0).fixed_decimals(2));
                },
            );
        });

        slider_row(
            ui,
            "Cytoskeleton:",
            "Cytoskeleton",
            "Reinforces the cell wall to resist compression under crowding pressure. Higher values require slightly more mass during division and upkeep.",
            help_popup,
            |ui| {
                ui.add(parameter_slider(&mut m.cytoskeleton, 0.1..=1.0).fixed_decimals(2));
            },
        );

        ui.add_enabled_ui(m.make_adhesin, |ui| {
            slider_row(
                ui,
                "Adhesin length:",
                "Adhesin length",
                "Adds extra spacing between newly divided daughter cells so neighboring cells and particles can pass more easily.",
                help_popup,
                |ui| {
                    ui.add(parameter_slider(&mut m.adhesin_length, 0.0..=1.0).fixed_decimals(2));
                },
            );
        });

        slider_row(
            ui,
            "Max connections:",
            "Max connections",
            "Maximum number of simultaneous adhesin bonds a cell in this mode can hold (1 to 20).",
            help_popup,
            |ui| {
                ui.add(parameter_slider(&mut m.max_connections, 1..=20));
            },
        );

        // Type-specific parameters
        let has_special = matches!(
            m.kind,
            CellKind::Flagellocyte
                | CellKind::Ciliocyte
                | CellKind::Buoyocyte
                | CellKind::Myocyte
                | CellKind::Neurocyte
                | CellKind::Senseocyte
                | CellKind::Stereocyte
                | CellKind::Secrocyte
                | CellKind::Stemocyte
        );
        if has_special {
            green_divider(ui);
            ui.label(
                RichText::new(format!("{} parameters", m.kind.name()))
                    .color(ACCENT_GOLD)
                    .size(12.5)
                    .strong(),
            );
            match m.kind {
                CellKind::Flagellocyte => {
                    slider_row(
                        ui,
                        "Swim force:",
                        "Flagellum swim force",
                        "Forward propulsion thrust generated by the flagellum. Higher thrust burns more metabolic mass.",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.swim_force, 0.0..=1.5).fixed_decimals(2),
                            );
                        },
                    );
                    channel_row(
                        ui,
                        "Steering signal:",
                        "flag_sig_in",
                        &mut m.signal_in,
                        help_popup,
                    );
                    if m.signal_in != SignalChannel::None {
                        slider_row(
                            ui,
                            "Turn sensitivity:",
                            "Steering sensitivity",
                            "How strongly the input signal steers the Flagellocyte left or right.",
                            help_popup,
                            |ui| {
                                ui.add(
                                    parameter_slider(&mut m.signal_gain, -3.0..=3.0)
                                        .fixed_decimals(2),
                                );
                            },
                        );
                    }
                }
                CellKind::Ciliocyte => {
                    slider_row(
                        ui,
                        "Cilia force:",
                        "Cilia sweep force",
                        "Strength of tangential fluid and particle sweeping around the membrane perimeter.",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.swim_force, 0.0..=1.5).fixed_decimals(2),
                            );
                        },
                    );
                }
                CellKind::Buoyocyte => {
                    slider_row(
                        ui,
                        "Vacuole density:",
                        "Buoyocyte vacuole density",
                        "Internal fluid density (0.0 = very light, floats upward under gravity; 1.0 = heavy, sinks downward).",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.buoyancy_density, 0.0..=1.0)
                                    .fixed_decimals(2),
                            );
                        },
                    );
                }
                CellKind::Myocyte => {
                    channel_row(
                        ui,
                        "Signal input:",
                        "myo_sig_in",
                        &mut m.signal_in,
                        help_popup,
                    );
                    slider_row(
                        ui,
                        "Muscle gain:",
                        "Myocyte contraction gain",
                        "Controls how strongly adhesin joints contract and flex in response to the signal channel (or autonomous rhythm if Off).",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.signal_gain, -3.0..=3.0).fixed_decimals(2),
                            );
                        },
                    );
                }
                CellKind::Neurocyte => {
                    ui.horizontal(|ui| {
                        help_label(
                            ui,
                            "Neuro function:",
                            "Neurocyte mode",
                            "Choose whether this Neurocyte emits a steady signal, generates a rhythmic sine oscillation, relays an input channel, or inverts it.",
                            help_popup,
                        );
                        egui::ComboBox::from_id_salt("neuro_mode")
                            .selected_text(m.neuro_mode.label())
                            .show_ui(ui, |ui| {
                                for nm in NeuroMode::ALL {
                                    ui.selectable_value(&mut m.neuro_mode, nm, nm.label());
                                }
                            });
                    });
                    if matches!(m.neuro_mode, NeuroMode::Amplifier | NeuroMode::Inverter) {
                        channel_row(
                            ui,
                            "Signal input:",
                            "neuro_in",
                            &mut m.signal_in,
                            help_popup,
                        );
                    }
                    channel_row(
                        ui,
                        "Signal output:",
                        "neuro_out",
                        &mut m.signal_out,
                        help_popup,
                    );
                    slider_row(
                        ui,
                        "Gain / Rate:",
                        "Neurocyte gain or rate",
                        "Amplitude for steady/relay/inverter modes, or oscillation frequency for pacemaker mode.",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.signal_gain, -3.0..=3.0).fixed_decimals(2),
                            );
                        },
                    );
                }
                CellKind::Senseocyte | CellKind::Stereocyte => {
                    ui.horizontal(|ui| {
                        help_label(
                            ui,
                            "Sense target:",
                            "Sensory target",
                            "Selects what environmental cue this cell measures (Nutrients, Other cells, Light, Dish wall, or Secreted scent).",
                            help_popup,
                        );
                        egui::ComboBox::from_id_salt("sense_target")
                            .selected_text(m.sense_target.label())
                            .show_ui(ui, |ui| {
                                for st in SenseTarget::ALL {
                                    ui.selectable_value(&mut m.sense_target, st, st.label());
                                }
                            });
                    });
                    channel_row(
                        ui,
                        "Signal output:",
                        "sense_out",
                        &mut m.signal_out,
                        help_popup,
                    );
                    slider_row(
                        ui,
                        "Sensitivity:",
                        "Sensor sensitivity",
                        "Multiplier applied to the detected concentration or left-right gradient before writing to the signal channel.",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.signal_gain, -3.0..=3.0).fixed_decimals(2),
                            );
                        },
                    );
                }
                CellKind::Secrocyte => {
                    ui.horizontal(|ui| {
                        help_label(
                            ui,
                            "Secretion:",
                            "Secrocyte secretion",
                            "Coat dissolver strips protective coats from food particles; Nutrient drop converts surplus mass into food; Scent attracts/guides sensors; Defense toxin harms rival unarmored cells.",
                            help_popup,
                        );
                        egui::ComboBox::from_id_salt("secretion_kind")
                            .selected_text(m.secretion.label())
                            .show_ui(ui, |ui| {
                                for sk in SecretionKind::ALL {
                                    ui.selectable_value(&mut m.secretion, sk, sk.label());
                                }
                            });
                    });
                }
                CellKind::Stemocyte => {
                    channel_row(
                        ui,
                        "Trigger signal:",
                        "stem_in",
                        &mut m.signal_in,
                        help_popup,
                    );
                    slider_row(
                        ui,
                        "Threshold:",
                        "Stemocyte differentiation threshold",
                        "Signal magnitude required to differentiate into Child 2 (or Child 1 on negative signal). When trigger signal is Off, sets the automatic maturation timer.",
                        help_popup,
                        |ui| {
                            ui.add(
                                parameter_slider(&mut m.stem_threshold, 0.0..=1.0)
                                    .fixed_decimals(2),
                            );
                        },
                    );
                }
                _ => {}
            }
        }

        ui.add_space(12.0);
        action
    }
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    help_title: &str,
    help_body: &str,
    popup: &mut Option<HelpPopup>,
    widget: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(132.0, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(132.0);
                help_label(ui, label, help_title, help_body, popup);
            },
        );
        parameter_controls(ui, widget);
    });
}

fn angle_row(
    ui: &mut egui::Ui,
    label: &str,
    help_title: &str,
    help_body: &str,
    popup: &mut Option<HelpPopup>,
    radians: &mut f32,
    snap: bool,
) {
    // Stored angles use screen coordinates (+y down); the editor uses counter-clockwise degrees.
    let mut deg = (-radians.to_degrees()).rem_euclid(360.0).abs();
    slider_row(ui, label, help_title, help_body, popup, |ui| {
        if ui
            .add(
                parameter_slider(&mut deg, 0.0..=360.0)
                    .suffix("°")
                    .fixed_decimals(0),
            )
            .changed()
        {
            let rad = -deg * PI / 180.0;
            *radians = if snap { snap_angle(rad) } else { rad };
        }
    });
}

fn channel_row(
    ui: &mut egui::Ui,
    label: &str,
    id: &str,
    channel: &mut SignalChannel,
    popup: &mut Option<HelpPopup>,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(132.0, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(132.0);
                help_label(
                    ui,
                    label,
                    "Signal substance channel",
                    "Four signed chemical channels (S1-S4) coordinate muscles, flagella, neurocytes, and stemocytes. Calibrated signals decay and diffuse over simulation time; Lipocytes block their passage. Legacy physics retains the earlier response.",
                    popup,
                );
            },
        );
        egui::ComboBox::from_id_salt(id)
            .width(78.0)
            .selected_text(channel.label())
            .show_ui(ui, |ui| {
                for ch in SignalChannel::ALL {
                    ui.selectable_value(channel, ch, ch.label());
                }
            });
    });
}

pub fn reachable_modes(genome: &Genome) -> [bool; MODE_COUNT] {
    let mut seen = [false; MODE_COUNT];
    let mut queue = VecDeque::new();
    let start = genome.initial_mode.min(genome.modes.len() - 1);
    seen[start] = true;
    queue.push_back(start);
    while let Some(idx) = queue.pop_front() {
        for &d in &genome.modes[idx].daughters {
            if d < genome.modes.len() && !seen[d] {
                seen[d] = true;
                queue.push_back(d);
            }
        }
    }
    seen
}

pub fn genome_uses_only_unlocked(genome: &Genome, profile: &Profile, in_challenge: bool) -> bool {
    let reach = reachable_modes(genome);
    for (i, used) in reach.iter().enumerate() {
        if *used && !profile.is_kind_unlocked(genome.modes[i].kind, in_challenge) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_genome_dialogs_require_confirmation_before_deleting_bank_entries() {
        fn render(
            ctx: &egui::Context,
            editor: &mut GenomeEditorState,
            genome: &mut Genome,
            profile: &Profile,
            events: Vec<egui::Event>,
        ) -> (egui::FullOutput, GenomeAction) {
            let mut action = GenomeAction::None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1280.0, 820.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = editor.ui(ctx, ui, genome, profile, false, &mut None);
                    });
                },
            );
            (output, action)
        }
        fn button_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing visible button: {label}"))
        }
        for saving in [false, true] {
            let ctx = egui::Context::default();
            ctx.style_mut(|style| style.animation_time = 0.0);
            let mut editor = GenomeEditorState {
                save_popup_open: saving,
                load_popup_open: !saving,
                ..Default::default()
            };
            let profile = Profile {
                gene_bank: vec![Genome::preset(2)],
                ..Default::default()
            };
            let mut genome = Genome::preset(0);
            let original = genome.clone();
            let _ = render(&ctx, &mut editor, &mut genome, &profile, Vec::new());
            let (output, _) = render(&ctx, &mut editor, &mut genome, &profile, Vec::new());
            let delete = button_center(&output, "Delete...");
            let pointer = |pos, pressed| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]
            };
            let _ = render(
                &ctx,
                &mut editor,
                &mut genome,
                &profile,
                pointer(delete, true),
            );
            let (_, action) = render(
                &ctx,
                &mut editor,
                &mut genome,
                &profile,
                pointer(delete, false),
            );
            assert!(matches!(action, GenomeAction::None));
            assert!(editor.pending_delete.is_some());
            let _ = render(&ctx, &mut editor, &mut genome, &profile, Vec::new());
            let (output, _) = render(&ctx, &mut editor, &mut genome, &profile, Vec::new());
            let confirm = button_center(&output, "Delete permanently");
            let _ = render(
                &ctx,
                &mut editor,
                &mut genome,
                &profile,
                pointer(confirm, true),
            );
            let (_, action) = render(
                &ctx,
                &mut editor,
                &mut genome,
                &profile,
                pointer(confirm, false),
            );
            assert!(
                matches!(action, GenomeAction::DeleteFromBank(0, name) if name == profile.gene_bank[0].name)
            );
            assert_eq!(genome, original);
        }
    }

    #[test]
    fn loading_a_twenty_mode_genome_after_editing_mode_forty_preserves_its_data() {
        let ctx = egui::Context::default();
        let mut editor = GenomeEditorState {
            mode: 39,
            ..GenomeEditorState::default()
        };
        let mut genome = Genome::default();
        genome.modes.truncate(20);
        genome.initial_mode = 19;
        let original = genome.clone();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(960.0, 640.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    editor.ui(ctx, ui, &mut genome, &Profile::default(), false, &mut None);
                });
            },
        );
        assert_eq!(editor.mode, 19);
        assert_eq!(genome, original);
        assert!(reachable_modes(&genome)[19]);
    }

    #[test]
    fn opening_the_editor_does_not_round_or_snap_the_genome() {
        for kind in CellKind::ALL {
            let ctx = egui::Context::default();
            crate::app::theme::apply_theme(&ctx);
            let mut editor = GenomeEditorState::default();
            let mut genome = Genome::default();
            genome.modes[0] = cell_lab_rust::sim::Mode {
                split_mass: 1.23456,
                child_angles: [0.22, -0.22],
                color: [0.0, 0.123456, 0.987654],
                swim_force: 1.4,
                signal_gain: 2.93,
                stem_threshold: 0.02,
                ..cell_lab_rust::sim::Mode::with_kind(kind)
            };
            let original = genome.clone();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(960.0, 640.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        editor.ui(ctx, ui, &mut genome, &Profile::default(), false, &mut None);
                    });
                },
            );
            assert!(
                genome == original,
                "opening the editor changed {} parameters",
                kind.name()
            );
        }
    }
}
