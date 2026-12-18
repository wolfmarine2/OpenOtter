use ab_glyph::{Font, FontRef};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Response, RichText, Stroke, TextEdit, TextStyle, Ui, Visuals, vec2,
};
use std::path::PathBuf;

pub const BLUE: Color32 = Color32::from_rgb(38, 143, 247);
pub const TINT: Color32 = Color32::from_rgb(232, 243, 255);
pub const PAPER: Color32 = Color32::from_rgb(245, 245, 245);
pub const INK: Color32 = Color32::from_rgb(30, 30, 30);
pub const MUTED: Color32 = Color32::from_rgb(107, 107, 107);
pub const LINE: Color32 = Color32::from_rgb(232, 232, 232);
pub const RED: Color32 = Color32::from_rgb(161, 49, 44);

fn chinese_font() -> Option<FontData> {
    let configured = std::env::var_os("OPENOTTER_FONT").map(PathBuf::from);
    let system = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
    ];
    for path in configured.into_iter().chain(system.map(PathBuf::from)) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let index = if path.ends_with("NotoSansCJK-Regular.ttc") {
            2
        } else {
            0
        };
        if let Ok(font) = FontRef::try_from_slice_and_index(&bytes, index)
            && font.glyph_id('助').0 != 0
        {
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            return Some(data);
        }
    }
    None
}

pub fn install(ctx: &egui::Context) -> bool {
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::light();
    style.visuals.panel_fill = Color32::WHITE;
    style.visuals.window_fill = Color32::WHITE;
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.faint_bg_color = PAPER;
    style.visuals.selection.bg_fill = TINT;
    style.visuals.selection.stroke = Stroke::new(1_f32, BLUE);
    style.visuals.hyperlink_color = BLUE;
    let widgets = &mut style.visuals.widgets;
    for (state, fill, border) in [
        (&mut widgets.noninteractive, Color32::WHITE, LINE),
        (&mut widgets.inactive, PAPER, LINE),
        (&mut widgets.hovered, TINT, BLUE),
        (&mut widgets.active, TINT, BLUE),
        (&mut widgets.open, TINT, LINE),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.bg_stroke = Stroke::new(1_f32, border);
        state.fg_stroke = Stroke::new(1.5_f32, INK);
        state.corner_radius = CornerRadius::same(7);
    }
    for (label, size) in [
        (TextStyle::Small, 13.),
        (TextStyle::Button, 15.),
        (TextStyle::Body, 16.),
        (TextStyle::Heading, 23.),
    ] {
        style.text_styles.insert(label, FontId::proportional(size));
    }
    style.spacing.item_spacing = vec2(9., 10.);
    style.spacing.button_padding = vec2(12., 7.);
    style.spacing.interact_size.y = 32.;
    ctx.set_style(style);
    let Some(font) = chinese_font() else {
        return false;
    };
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("cjk".into(), font.into());
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .push("cjk".into());
    ctx.set_fonts(fonts);
    true
}

pub fn card() -> Frame {
    Frame::new()
        .inner_margin(16)
        .corner_radius(14)
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1_f32, LINE))
}

pub fn primary(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(BLUE)
        .stroke(Stroke::NONE)
}

pub fn danger(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).color(RED))
}

pub fn hint(text: impl Into<String>) -> RichText {
    RichText::new(text).size(14.).color(MUTED)
}

pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text).size(18.).strong().color(INK)
}

pub fn timestamp(seconds: i64) -> String {
    DateTime::from_timestamp(seconds, 0)
        .map(|dt| {
            dt.with_timezone(&Local)
                .format("%Y-%m-%d  %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "时间未知".into())
}

pub fn field(ui: &mut Ui, value: &mut String, label: &str, hidden: bool) -> Response {
    ui.label(label);
    let mut field = TextEdit::singleline(value)
        .password(hidden)
        .desired_width(f32::INFINITY)
        .margin(9.)
        .show(ui);
    if hidden {
        // Do not retain a previous password in the widget's undo history.
        field.state.clear_undoer();
        field.state.store(ui.ctx(), field.response.id);
    }
    field.response
}

pub fn multiline(ui: &mut Ui, value: &mut String, label: &str, rows: usize) {
    ui.label(label);
    ui.add(
        TextEdit::multiline(value)
            .desired_width(f32::INFINITY)
            .desired_rows(rows)
            .margin(9.),
    );
}
