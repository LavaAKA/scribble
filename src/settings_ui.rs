//! The Settings window: theme cards, accent swatches and switch rows.

use std::path::PathBuf;

use eframe::egui::{self, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui};

use crate::{keys, settings::{Settings, Theme}, Cmd};

/// Ready-made accents; the first theme-default swatch is drawn separately.
const ACCENTS: [(&str, [u8; 3]); 8] = [
    ("Bamboo", [142, 196, 90]), ("Mint", [78, 224, 138]), ("Sky", [80, 180, 240]), ("Violet", [176, 140, 250]),
    ("Sakura", [240, 140, 180]), ("Tangerine", [245, 145, 66]), ("Honey", [238, 196, 72]), ("Cherry", [236, 92, 100]),
];

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(text).size(12.0).strong().color(ui.visuals().hyperlink_color));
    ui.add_space(2.0);
}

/// A label on the left and a sliding on/off switch on the right; the whole row is clickable.
fn switch(ui: &mut Ui, on: &mut bool, label: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, label));
    let v = ui.visuals();
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 14.0, v.widgets.hovered.weak_bg_fill.gamma_multiply(0.5));
    }
    ui.painter().text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(14.0), v.text_color());
    let t = ui.ctx().animate_bool(resp.id, *on);
    let track = Rect::from_center_size(egui::pos2(rect.right() - 28.0, rect.center().y), vec2(36.0, 20.0));
    let fill = v.widgets.inactive.bg_fill.lerp_to_gamma(v.hyperlink_color, t);
    ui.painter().rect_filled(track, 10.0, fill);
    ui.painter().circle_filled(egui::pos2(egui::lerp(track.left() + 10.0..=track.right() - 10.0, t), track.center().y), 7.0, Color32::WHITE);
}

/// A miniature window drawn in the theme's own colors.
fn theme_card(ui: &mut Ui, theme: Theme, selected: bool, accent: Option<[u8; 3]>) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(108.0, 82.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, theme.name()));
    let p = theme.preview();
    let mark = rgb(accent.unwrap_or(p[3]));
    let art = Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(rect.width() - 6.0, 56.0));
    let painter = ui.painter();
    painter.rect_filled(art, 14.0, rgb(p[0]));
    painter.rect_filled(Rect::from_min_size(art.min, vec2(28.0, art.height())), egui::CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }, rgb(p[1]));
    for (i, w) in [44.0, 56.0, 34.0].into_iter().enumerate() {
        let y = art.top() + 14.0 + i as f32 * 12.0;
        let color = if i == 0 { mark } else { rgb(p[2]).gamma_multiply(0.6) };
        painter.rect_filled(Rect::from_min_size(egui::pos2(art.left() + 36.0, y), vec2(w, 4.0)), 2.0, color);
        painter.rect_filled(Rect::from_min_size(egui::pos2(art.left() + 7.0, y), vec2(14.0, 4.0)), 2.0, rgb(p[2]).gamma_multiply(0.35));
    }
    let v = ui.visuals();
    let edge = if selected { Stroke::new(2.0, v.hyperlink_color) } else if resp.hovered() || resp.has_focus() { Stroke::new(1.0, v.text_color()) } else { Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color) };
    painter.rect_stroke(art, 14.0, edge, StrokeKind::Outside);
    let name_col = if selected { v.hyperlink_color } else { v.text_color() };
    painter.text(egui::pos2(rect.center().x, rect.bottom() - 9.0), Align2::CENTER_CENTER, theme.name(), FontId::proportional(12.0), name_col);
    resp.clicked()
}

fn swatch(ui: &mut Ui, color: Option<[u8; 3]>, selected: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let text = ui.visuals().text_color();
    match color {
        Some(c) => {
            ui.painter().circle_filled(r.center(), 10.0, rgb(c));
        }
        None => {
            ui.painter().circle_stroke(r.center(), 9.5, Stroke::new(1.5, text));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "A", FontId::proportional(11.0), text);
        }
    }
    if selected || resp.hovered() || resp.has_focus() {
        ui.painter().circle_stroke(r.center(), 13.0, Stroke::new(1.5, if selected { text } else { text.gamma_multiply(0.5) }));
    }
    resp.on_hover_text(tip).clicked()
}

fn appearance(ui: &mut Ui, s: &mut Settings, fonts: &[(String, PathBuf)]) {
    heading(ui, "THEME");
    egui::Grid::new("themes").spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, t) in Theme::ALL.into_iter().enumerate() {
            if theme_card(ui, t, s.theme == t, s.accent) {
                s.theme = t;
            }
            if i % 4 == 3 {
                ui.end_row();
            }
        }
    });
    heading(ui, "ACCENT COLOR");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if swatch(ui, None, s.accent.is_none(), "Theme's own") {
            s.accent = None;
        }
        for (name, c) in ACCENTS {
            if swatch(ui, Some(c), s.accent == Some(c), name) {
                s.accent = Some(c);
            }
        }
        let mut custom = s.accent.unwrap_or(s.theme.preview()[3]);
        if ui.color_edit_button_srgb(&mut custom).on_hover_text("Custom accent").changed() {
            s.accent = Some(custom);
        }
    });
    ui.add_space(6.0);
    switch(ui, &mut s.bamboo, "Bamboo in the editor");
    if s.text_color.is_some() && ui.button("Use the theme's text color").clicked() {
        s.text_color = None;
    }
    heading(ui, "TEXT");
    egui::Grid::new("text").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
        ui.label("Font");
        egui::ComboBox::from_id_salt("font").width(220.0).selected_text(s.font.clone()).show_ui(ui, |ui| {
            for name in ["Monospace", "Proportional"].into_iter().map(String::from).chain(fonts.iter().map(|f| f.0.clone())) {
                ui.selectable_value(&mut s.font, name.clone(), name);
            }
        });
        ui.end_row();
        ui.label("Font size");
        ui.add(egui::Slider::new(&mut s.font_size, 8.0..=48.0));
        ui.end_row();
        ui.label("Line spacing");
        ui.add(egui::Slider::new(&mut s.line_spacing, 1.0..=2.5));
        ui.end_row();
    });
}

fn editing(ui: &mut Ui, s: &mut Settings) {
    heading(ui, "VIEW");
    switch(ui, &mut s.wrap, "Word wrap");
    switch(ui, &mut s.line_numbers, "Line numbers");
    switch(ui, &mut s.whitespace, "Show whitespace");
    switch(ui, &mut s.current_line, "Highlight current line");
    switch(ui, &mut s.typewriter, "Typewriter mode (keep caret centered)");
    heading(ui, "TYPING");
    switch(ui, &mut s.auto_indent, "Auto-indent on Enter");
    switch(ui, &mut s.auto_close, "Auto-close brackets and quotes");
    switch(ui, &mut s.autocomplete, "Word suggestions (Tab accepts)");
    switch(ui, &mut s.spell, "Spell check (plain text and Markdown)");
    ui.add_space(6.0);
    egui::Grid::new("typing").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
        ui.label("Tab width");
        ui.add(egui::Slider::new(&mut s.tab_width, 2..=8));
        ui.end_row();
        ui.label("Word goal (0 = off)");
        ui.add(egui::DragValue::new(&mut s.goal).speed(10));
        ui.end_row();
    });
}

fn shortcuts(ui: &mut Ui, s: &mut Settings, recording: &mut Option<Cmd>) {
    let id = ui.scope_id().with("filter");
    let mut filter = ui.ctx().data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.add_space(6.0);
    ui.add(egui::TextEdit::singleline(&mut filter).hint_text("filter commands").desired_width(f32::INFINITY));
    ui.weak("Click a shortcut, then press the new keys. Backspace removes it, Esc cancels.");
    ui.weak("Also always on: Ctrl+1 to 9 pick a tab, Ctrl+PageUp/Down switch tabs.");
    let needle = filter.to_lowercase();
    ui.ctx().data_mut(|d| d.insert_temp(id, filter));
    // the overrides must be current before rows are drawn, so a change shows at once
    keys::set_overrides(&s.keys);
    egui::Grid::new("keys").num_columns(3).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
        for cmd in Cmd::all().into_iter().filter(|c| !matches!(c, Cmd::SetTheme(_))) {
            let title = cmd.title();
            if !title.to_lowercase().contains(&needle) {
                continue;
            }
            ui.add_sized([240.0, 24.0], egui::Label::new(title).halign(egui::Align::Min));
            let waiting = *recording == Some(cmd);
            let shown = if waiting { "press keys…".to_string() } else { cmd.shortcut().map_or("—".into(), |sc| ui.ctx().format_shortcut(&sc)) };
            if ui.add(egui::Button::selectable(waiting, shown).min_size(vec2(150.0, 24.0))).clicked() {
                *recording = (!waiting).then_some(cmd);
            }
            if s.keys.contains_key(&cmd.id()) {
                if ui.small_button("Reset").clicked() {
                    s.keys.remove(&cmd.id());
                }
            } else {
                ui.label("");
            }
            ui.end_row();
        }
    });
    if !s.keys.is_empty() {
        ui.add_space(6.0);
        if ui.button("Reset all shortcuts").clicked() {
            s.keys.clear();
        }
    }
}

pub fn show(ui: &mut Ui, s: &mut Settings, fonts: &[(String, PathBuf)], recording: &mut Option<Cmd>) {
    ui.set_width(464.0);
    ui.spacing_mut().slider_width = 180.0;
    let id = ui.scope_id().with("tab");
    let mut tab = ui.ctx().data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
    ui.horizontal(|ui| {
        let (face, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        crate::panda::paint(ui.painter(), face.center(), 15.0);
        for (i, name) in ["Appearance", "Editor", "Shortcuts"].into_iter().enumerate() {
            if ui.add(egui::Button::selectable(tab == i, name).min_size(vec2(100.0, 28.0))).clicked() {
                tab = i;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, tab));
    if tab != 2 {
        *recording = None;
    }
    ui.separator();
    egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 190.0).max(160.0)).show(ui, |ui| {
        match tab {
            0 => appearance(ui, s, fonts),
            1 => editing(ui, s),
            _ => shortcuts(ui, s, recording),
        }
    });
    ui.separator();
    ui.hyperlink_to("Icons: Flaticon UIcons (flaticon.com/uicons)", "https://www.flaticon.com/uicons");
}
