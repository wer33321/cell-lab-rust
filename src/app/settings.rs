use super::plate::Temperature;
use super::theme::{ACCENT_GOLD, TEXT_MUTED};
use cell_lab_rust::sim::{CellKind, CellTuning, MAX_CELL_TUNING, PhysicsModel, Substrate};
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct AppSettings {
    pub display_fps: u32,
    pub ui_scale: f32,
    pub custom_speed: f64,
    pub show_guides: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            display_fps: 60,
            ui_scale: 1.0,
            custom_speed: 1.0,
            show_guides: false,
        }
    }
}

impl AppSettings {
    pub fn is_valid(&self) -> bool {
        self.display_fps > 0
            && self.ui_scale.is_finite()
            && (0.5..=3.0).contains(&self.ui_scale)
            && self.custom_speed.is_finite()
            && self.custom_speed > 0.0
    }
    pub fn frame_interval(&self) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(self.display_fps))
    }
}

pub(super) fn load_settings(path: &Path) -> Result<AppSettings, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(AppSettings::default());
        }
        Err(error) => return Err(format!("Cannot read settings: {error}")),
    };
    let settings: AppSettings =
        serde_json::from_str(&text).map_err(|e| format!("Invalid settings: {e}"))?;
    if !settings.is_valid() {
        return Err("Settings contain invalid FPS, UI scale, or speed values.".into());
    }
    Ok(settings)
}

pub(super) fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if !settings.is_valid() {
        return Err("Settings require positive FPS/speed and a UI scale from 0.5 to 3.".into());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create settings folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Cannot encode settings: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Cannot save settings: {e}"))
}

pub(super) fn draw_display_settings(ui: &mut egui::Ui, settings: &mut AppSettings) {
    ui.horizontal(|ui| {
        ui.label("Display FPS:");
        ui.add(
            egui::DragValue::new(&mut settings.display_fps)
                .range(1..=u32::MAX)
                .speed(1.0),
        );
    });
    ui.label(RichText::new("1 FPS displays once per second. Simulation speed is independent; input still redraws immediately.").small().color(TEXT_MUTED));
    ui.horizontal(|ui| {
        ui.label("UI scale:");
        ui.add(
            egui::DragValue::new(&mut settings.ui_scale)
                .range(0.5..=3.0)
                .speed(0.01),
        );
    });
    ui.checkbox(&mut settings.show_guides, "Show guides by default");
}

pub(super) fn draw_speed_settings(
    ui: &mut egui::Ui,
    temp: &mut Temperature,
    settings: &mut AppSettings,
) -> bool {
    egui::ComboBox::from_id_salt("live_speed")
        .selected_text(temp.label())
        .show_ui(ui, |ui| {
            for value in Temperature::ALL {
                ui.selectable_value(temp, value, value.label());
            }
        });
    ui.horizontal(|ui| {
        ui.label("Custom multiplier:");
        if ui
            .add(
                egui::DragValue::new(&mut settings.custom_speed)
                    .range(f64::MIN_POSITIVE..=f64::MAX)
                    .speed(0.1),
            )
            .changed()
        {
            *temp = Temperature::Custom;
        }
    });
    ui.label(RichText::new("Superspeed runs without a speed cap on a background CPU thread. Large populations remain hardware/memory limited.").small().color(TEXT_MUTED));
    *temp == Temperature::Freeze && ui.button("Advance one step").clicked()
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut f32, positive: bool) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .range(if positive {
                    f32::MIN_POSITIVE..=f32::MAX
                } else {
                    0.0..=f32::MAX
                })
                .speed(0.05),
        );
    });
}

fn fraction(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).range(0.0..=1.0).speed(0.01));
    });
}

fn multiplier(ui: &mut egui::Ui, label: &str, value: &mut f32) -> bool {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .range(0.0..=MAX_CELL_TUNING)
                .speed(0.01)
                .suffix("x"),
        )
        .changed()
    })
    .inner
}

pub(super) fn draw_cell_tuning(ui: &mut egui::Ui, substrate: &mut Substrate) {
    let tuning = &mut substrate.cell_tuning;
    ui.label(RichText::new(
        "Plate-wide multipliers: 1x is the default, 0x disables that effect. Applies to existing and new cells; saved with the plate.",
    ).small().color(TEXT_MUTED));
    ui.label(
        RichText::new("Values are limited to 0-1000x for numerical safety. Genome previews use default settings.")
            .small()
            .color(TEXT_MUTED),
    );
    if ui.button("Reset cell settings to defaults").clicked() {
        *tuning = CellTuning::default();
    }
    egui::CollapsingHeader::new("Division & growth").show(ui, |ui| {
        ui.add_enabled_ui(!substrate.physics_model.is_legacy(), |ui| {
            multiplier(ui, "Daughter separation force:", &mut tuning.division_force);
            multiplier(
                ui,
                "Division maturation time:",
                &mut tuning.division_min_age,
            );
        });
        if substrate.physics_model.is_legacy() {
            ui.label(
                RichText::new(
                    "Separation force and maturation time apply in Calibrated physics only.",
                )
                .small()
                .color(TEXT_MUTED),
            );
        }
        multiplier(ui, "Division mass cost:", &mut tuning.division_cost);
        multiplier(
            ui,
            "Division nitrate cost:",
            &mut tuning.division_nitrate_cost,
        );
        multiplier(
            ui,
            "Cytoskeleton upkeep penalty:",
            &mut tuning.cytoskeleton_upkeep,
        );
        multiplier(ui, "Max energy storage:", &mut tuning.mass_storage);
        multiplier(ui, "Lipocyte extra storage:", &mut tuning.lipocyte_storage);
        multiplier(ui, "Starvation threshold:", &mut tuning.starvation_mass);
        multiplier(ui, "Thermal drift (Brownian):", &mut tuning.brownian_motion);
    });
    egui::CollapsingHeader::new("Energy upkeep by cell type").show(ui, |ui| {
        ui.label(
            RichText::new("Scales basal and movement upkeep, not toxins or secretion costs.")
                .small()
                .color(TEXT_MUTED),
        );
        multiplier(ui, "All cells (global):", &mut tuning.global_upkeep);
        for kind in CellKind::ALL {
            let mut value = tuning.upkeep_for(kind);
            if multiplier(ui, kind.name(), &mut value) {
                if value == 1.0 {
                    tuning.upkeep.remove(&kind);
                } else {
                    tuning.upkeep.insert(kind, value);
                }
            }
        }
    });
    egui::CollapsingHeader::new("Movement & buoyancy").show(ui, |ui| {
        multiplier(ui, "Flagellocyte thrust:", &mut tuning.flagellum_thrust);
        multiplier(
            ui,
            "Flagellocyte signal steering:",
            &mut tuning.flagellum_steering,
        );
        multiplier(
            ui,
            "Flagellocyte swimming energy:",
            &mut tuning.flagellum_swim_upkeep,
        );
        multiplier(ui, "Ciliocyte sweep force:", &mut tuning.cilia_strength);
        multiplier(ui, "Ciliocyte reaction thrust:", &mut tuning.cilia_thrust);
        multiplier(ui, "Ciliocyte sweep reach:", &mut tuning.cilia_reach);
        multiplier(
            ui,
            "Buoyancy & gravity force:",
            &mut tuning.buoyancy_strength,
        );
    });
    egui::CollapsingHeader::new("Energy, feeding & predation").show(ui, |ui| {
        multiplier(ui, "Photocyte light energy:", &mut tuning.photosynthesis);
        multiplier(
            ui,
            "Photocyte neighbor shade:",
            &mut tuning.photocyte_shading,
        );
        multiplier(ui, "Phagocyte food yield:", &mut tuning.digestion);
        multiplier(ui, "Phagocyte eating reach:", &mut tuning.phagocyte_reach);
        multiplier(ui, "Devorocyte attack rate:", &mut tuning.predation);
        multiplier(
            ui,
            "Devorocyte energy absorption:",
            &mut tuning.predation_efficiency,
        );
        multiplier(
            ui,
            "Keratinocyte armor strength:",
            &mut tuning.keratin_protection,
        );
        multiplier(
            ui,
            "Nitrocyte nitrate production:",
            &mut tuning.nitrate_fixation,
        );
        multiplier(ui, "Nitrocyte energy:", &mut tuning.nitrocyte_energy);
    });
    egui::CollapsingHeader::new("Adhesin, muscles & glue").show(ui, |ui| {
        multiplier(ui, "Adhesin spring stiffness:", &mut tuning.bond_stiffness);
        multiplier(ui, "Adhesin break stretch:", &mut tuning.bond_break_stretch);
        multiplier(ui, "Bond nutrient sharing:", &mut tuning.nutrient_transfer);
        multiplier(ui, "Lipocyte sharing bonus:", &mut tuning.lipocyte_transfer);
        multiplier(ui, "Myocyte contraction:", &mut tuning.muscle_strength);
        multiplier(ui, "Myocyte rhythm speed:", &mut tuning.muscle_frequency);
        multiplier(ui, "Glueocyte bond stiffness:", &mut tuning.glue_stiffness);
    });
    egui::CollapsingHeader::new("Signals, virus & secretions").show(ui, |ui| {
        multiplier(ui, "Senseocyte/Stereocyte gain:", &mut tuning.sensing);
        multiplier(
            ui,
            "Senseocyte/Stereocyte range:",
            &mut tuning.sensing_range,
        );
        ui.add_enabled_ui(!substrate.physics_model.is_legacy(), |ui| {
            multiplier(ui, "Signal decay rate:", &mut tuning.signal_decay);
            multiplier(ui, "Signal bond diffusion:", &mut tuning.signal_diffusion);
        });
        multiplier(
            ui,
            "Virocyte infection chance:",
            &mut tuning.infection_chance,
        );
        multiplier(ui, "Virocyte infection cost:", &mut tuning.infection_cost);
        multiplier(ui, "Virocyte light energy:", &mut tuning.virocyte_energy);
        multiplier(ui, "Secrocyte toxin damage:", &mut tuning.toxin_damage);
        multiplier(
            ui,
            "Secrocyte lipase strength:",
            &mut tuning.lipase_strength,
        );
        multiplier(ui, "Secrocyte secretion cost:", &mut tuning.secretion_cost);
        multiplier(ui, "Secrocyte plume radius:", &mut tuning.plume_radius);
        multiplier(ui, "Secrocyte plume lifetime:", &mut tuning.plume_lifetime);
        multiplier(ui, "Stemocyte light energy:", &mut tuning.stemocyte_energy);
        multiplier(ui, "Stemocyte timer duration:", &mut tuning.stemocyte_timer);
        ui.label(
            RichText::new("Infection probability cannot exceed 100%.")
                .small()
                .color(TEXT_MUTED),
        );
    });
}

pub(super) fn draw_plate_bounds(ui: &mut egui::Ui, substrate: &mut Substrate) {
    ui.horizontal(|ui| {
        ui.label("Maximum cells:");
        ui.add(
            egui::DragValue::new(&mut substrate.cell_limit)
                .range(0..=usize::MAX)
                .speed(1.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Maximum food particles:");
        ui.add(
            egui::DragValue::new(&mut substrate.food_limit)
                .range(0..=usize::MAX)
                .speed(1.0),
        );
    });
    ui.label(
        RichText::new(
            "0 = unlimited. Lower limits stop new additions, without deleting existing contents.",
        )
        .small()
        .color(TEXT_MUTED),
    );
    number(
        ui,
        "Petri dish diameter:",
        &mut substrate.dish_diameter,
        true,
    );
    ui.label(
        RichText::new(
            "Resizing confines existing contents to the new rim, without resizing cells.",
        )
        .small()
        .color(TEXT_MUTED),
    );
}

pub(super) fn limit_label(limit: usize) -> String {
    if limit == 0 {
        "unlimited".into()
    } else {
        limit.to_string()
    }
}

pub(super) fn draw_substrate_groups(ui: &mut egui::Ui, substrate: &mut Substrate) {
    egui::CollapsingHeader::new("Dish rules")
        .default_open(true)
        .show(ui, |ui| {
            if substrate.physics_model.is_legacy() {
                ui.colored_label(ACCENT_GOLD, "Legacy preserves v0.3 food motion and division. Select Calibrated for the immobile-food and split-force fixes.");
            }
            egui::ComboBox::from_id_salt("live_physics")
                .selected_text(substrate.physics_model.label())
                .show_ui(ui, |ui| {
                    for model in PhysicsModel::ALL {
                        ui.selectable_value(&mut substrate.physics_model, model, model.label());
                    }
                });
            ui.checkbox(&mut substrate.mobile_food, "Mobile food");
            ui.checkbox(&mut substrate.kill_at_edge, "Kill at edge");
            ui.checkbox(&mut substrate.contamination, "Contamination");
            ui.checkbox(&mut substrate.cell_aging, "Cell aging");
            ui.checkbox(&mut substrate.point_mutations_only, "Point mutations only");
            ui.checkbox(&mut substrate.nitrates_enabled, "Nitrates cycle");
            number(ui, "Maximum age (h):", &mut substrate.max_age_hours, true);
            number(
                ui,
                "Initial/reset nitrates:",
                &mut substrate.initial_nitrates,
                false,
            );
        });
    egui::CollapsingHeader::new("Illumination").show(ui, |ui| {
        number(ui, "Light amount:", &mut substrate.light_amount, false);
        fraction(ui, "Light range:", &mut substrate.light_range);
        ui.add_enabled_ui(!substrate.physics_model.is_legacy(), |ui| {
            ui.horizontal(|ui| {
                ui.label("Rotation (rad/s):");
                ui.add(egui::DragValue::new(&mut substrate.light_rotation).speed(0.01));
            });
        });
    });
    egui::CollapsingHeader::new("Nutrients").show(ui, |ui| {
        number(ui, "Supply rate:", &mut substrate.nutrient_rate, false);
        number(ui, "Chunk size:", &mut substrate.nutrient_chunk_size, true);
        fraction(ui, "Lumpiness:", &mut substrate.nutrient_lumpiness);
        ui.horizontal(|ui| {
            ui.label("Lump size:");
            ui.add(
                egui::DragValue::new(&mut substrate.nutrient_lump_size)
                    .range(1..=usize::MAX)
                    .speed(1.0),
            );
        });
        fraction(ui, "Coating:", &mut substrate.nutrient_coating);
    });
    egui::CollapsingHeader::new("Forces and fluid").show(ui, |ui| {
        number(ui, "Gravity:", &mut substrate.gravity, false);
        number(ui, "Density:", &mut substrate.density, false);
        number(
            ui,
            "Density gradient:",
            &mut substrate.density_gradient,
            false,
        );
        number(ui, "Viscosity:", &mut substrate.viscosity, false);
        number(
            ui,
            "Dynamic friction:",
            &mut substrate.dynamic_friction,
            false,
        );
        number(
            ui,
            "Static friction:",
            &mut substrate.static_friction,
            false,
        );
        fraction(ui, "Salinity:", &mut substrate.salinity);
        fraction(ui, "Radiation:", &mut substrate.radiation);
    });
    ui.label(RichText::new("Numeric inputs have no gameplay upper caps. Finite/physical validity and normalized 0-1 fractions still apply.").small().color(ACCENT_GOLD));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_tuning_controls_edit_reset_and_respect_challenge_lock() {
        fn render(
            ctx: &egui::Context,
            substrate: &mut Substrate,
            enabled: bool,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(960.0, 1200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.add_enabled_ui(enabled, |ui| draw_cell_tuning(ui, substrate));
                    });
                },
            )
        }
        fn text_pos(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing control: {label}"))
        }
        fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        }
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.0);
        let mut substrate = Substrate::default();
        let original = substrate.clone();
        let output = render(&ctx, &mut substrate, true, Vec::new());
        assert_eq!(substrate, original);
        let heading = text_pos(&output, "Energy upkeep by cell type");
        for pressed in [true, false] {
            let _ = render(&ctx, &mut substrate, true, pointer(heading, pressed));
        }
        let output = render(&ctx, &mut substrate, true, Vec::new());
        let flag = text_pos(&output, "Flagellocyte");
        let value = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.text().ends_with('x') && (text.pos.y - flag.y).abs() < 15.0 =>
                {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                _ => None,
            })
            .expect("Flagellocyte upkeep input is visible");
        let _ = render(&ctx, &mut substrate, true, pointer(value, true));
        let moved = value + egui::vec2(40.0, 0.0);
        let _ = render(
            &ctx,
            &mut substrate,
            true,
            vec![egui::Event::PointerMoved(moved)],
        );
        let _ = render(&ctx, &mut substrate, true, pointer(moved, false));
        assert_ne!(
            substrate.cell_tuning.upkeep_for(CellKind::Flagellocyte),
            1.0
        );
        let output = render(&ctx, &mut substrate, true, Vec::new());
        let reset = text_pos(&output, "Reset cell settings to defaults");
        let changed = substrate.clone();
        for pressed in [true, false] {
            let _ = render(&ctx, &mut substrate, false, pointer(reset, pressed));
        }
        assert_eq!(substrate, changed);
        let _ = render(&ctx, &mut substrate, true, Vec::new());
        for pressed in [true, false] {
            let _ = render(&ctx, &mut substrate, true, pointer(reset, pressed));
        }
        assert_eq!(substrate.cell_tuning, CellTuning::default());
    }

    #[test]
    fn settings_round_trip_and_invalid_input_are_reported() {
        let path = std::env::temp_dir().join(format!(
            "cell-lab-settings-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut settings = AppSettings {
            display_fps: 1,
            ui_scale: 1.25,
            custom_speed: 500.0,
            show_guides: true,
        };
        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).unwrap(), settings);
        assert_eq!(settings.frame_interval(), Duration::from_secs(1));
        settings.display_fps = 0;
        assert!(save_settings(&path, &settings).is_err());
        std::fs::write(&path, "{} broken").unwrap();
        assert!(load_settings(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
