use super::plate::Temperature;
use super::theme::{ACCENT_GOLD, TEXT_MUTED};
use cell_lab_rust::sim::{PhysicsModel, Substrate};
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
