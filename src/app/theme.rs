use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};

pub const BG_BAR: Color32 = Color32::from_rgb(20, 23, 21);
pub const BG_PANEL: Color32 = Color32::from_rgb(26, 30, 27);
pub const BG_CARD: Color32 = Color32::from_rgb(34, 39, 35);
pub const BG_PREVIEW: Color32 = Color32::from_rgb(30, 32, 30);
pub const BORDER_GREEN: Color32 = Color32::from_rgb(56, 98, 48);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(104, 184, 68);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(236, 170, 38);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(228, 234, 226);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(156, 168, 158);
pub const ERROR_RED: Color32 = Color32::from_rgb(242, 114, 114);

#[derive(Clone, Debug)]
pub struct HelpPopup {
    pub title: String,
    pub body: String,
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG_PANEL;
    style.visuals.window_fill = BG_CARD;
    style.visuals.faint_bg_color = Color32::from_rgb(30, 35, 31);
    style.visuals.extreme_bg_color = Color32::from_rgb(18, 21, 19);
    style.visuals.override_text_color = Some(TEXT_PRIMARY);
    style.visuals.selection.bg_fill = Color32::from_rgb(66, 116, 48);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_GOLD);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 44, 39);
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_GREEN);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 58, 48);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_GREEN);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(62, 92, 46);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_GOLD);
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER_GREEN);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.slider_width = 180.0;
    ctx.set_style(style);
}

pub fn tab_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let text_color = if active { TEXT_PRIMARY } else { TEXT_MUTED };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(13.5),
        text_color,
    );
    let desired = Vec2::new(galley.size().x + 22.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() && !active {
        ui.painter()
            .rect_filled(rect, 3.0, Color32::from_rgb(36, 42, 37));
    }
    let pos = rect.center() - galley.size() * 0.5;
    ui.painter().galley(pos, galley, text_color);
    if active {
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 3.0, rect.bottom() - 3.0),
            egui::pos2(rect.right() - 3.0, rect.bottom()),
        );
        ui.painter().rect_filled(bar, 1.0, ACCENT_GOLD);
    }
    resp
}

pub fn help_label(
    ui: &mut egui::Ui,
    label: &str,
    help_title: &str,
    help_body: &str,
    popup: &mut Option<HelpPopup>,
) -> egui::Response {
    let resp = ui
        .add(
            egui::Label::new(RichText::new(label).color(ACCENT_GREEN).size(12.5))
                .sense(Sense::click()),
        )
        .on_hover_cursor(egui::CursorIcon::Help)
        .on_hover_text(format!("{help_body}\n(Click for details)"));
    if resp.clicked() {
        *popup = Some(HelpPopup {
            title: help_title.into(),
            body: help_body.into(),
        });
    }
    resp
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_GREEN))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(10))
}

pub fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).size(11.0).strong());
        });
}

pub fn show_help_popup(ctx: &egui::Context, popup: &mut Option<HelpPopup>) {
    let mut open = popup.is_some();
    if let Some(info) = popup.clone() {
        egui::Window::new(RichText::new(&info.title).color(ACCENT_GOLD).strong())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(&info.body).size(13.5));
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("  OK  ").clicked() {
                        *popup = None;
                    }
                });
            });
        if !open {
            *popup = None;
        }
    }
}

pub fn green_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, BORDER_GREEN),
    );
}
