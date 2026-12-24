use eframe::egui::{
    self, Color32, FontFamily, Margin, Pos2, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2,
};

use super::{semibold, Palette};

pub const CONTROL_HEIGHT: f32 = 36.0;
pub const BUTTON_HEIGHT: f32 = 40.0;
pub const CARD_ROUNDING: f32 = 16.0;
const BUTTON_ROUNDING: f32 = 10.0;

fn glass_shadow(p: &Palette) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 24.0,
        spread: 0.0,
        color: p.glass_shadow,
    }
}

/// Frosted pane: translucent fill + soft shadow. No outline: on dark themes the
/// hairline read as a misaligned second edge against the shadow.
pub fn glass_panel_frame(p: &Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(p.glass_fill)
        .rounding(Rounding::same(CARD_ROUNDING))
        .shadow(glass_shadow(p))
}

pub fn card_frame(p: &Palette) -> egui::Frame {
    glass_panel_frame(p).inner_margin(Margin::same(22.0))
}

pub fn table_card_frame(p: &Palette) -> egui::Frame {
    glass_panel_frame(p).inner_margin(Margin::same(0.0))
}

pub fn card_header_frame(p: &Palette, margin: Margin) -> egui::Frame {
    egui::Frame::none()
        .fill(p.glass_inner)
        .rounding(Rounding {
            nw: CARD_ROUNDING - 1.0,
            ne: CARD_ROUNDING - 1.0,
            sw: 0.0,
            se: 0.0,
        })
        .inner_margin(margin)
}

pub fn modal_card_frame(p: &Palette, margin: Margin) -> egui::Frame {
    egui::Frame::none()
        .fill(p.glass_fill_strong)
        .rounding(Rounding::same(CARD_ROUNDING))
        .stroke(Stroke::new(1.0_f32, p.glass_edge))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 16.0),
            blur: 48.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if p.is_dark { 120 } else { 40 }),
        })
        .inner_margin(margin)
}

pub fn page_header(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(semibold(title, 23.0, p.on_surface));
        ui.label(
            RichText::new(subtitle)
                .size(13.5)
                .color(p.on_surface_variant),
        );
    });
}

pub fn table_header_cell(ui: &mut Ui, p: &Palette, text: &str, width: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 18.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(semibold(text, 11.5, p.on_surface_variant));
        },
    );
}

pub fn divider(ui: &mut Ui, p: &Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, p.divider),
    );
}

/// Visual role of a button. Every button in the app goes through [`glass_button`],
/// so all of them share one set of frosted-glass rules:
/// - `Primary`: the one solid accent action in a group.
/// - `Secondary`: translucent control fill + hairline edge (frosts over pane or canvas).
/// - `Danger`: translucent red tint + red hairline; never a solid block.
/// - `DangerOutline`: secondary fill with red text/edge (e.g. Disconnect).
/// - `Selected`: primary-tinted fill + primary edge (active filter chip).
/// - `Quiet`: like Secondary but with muted text (inactive chips/segments).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
    DangerOutline,
    Selected,
    Quiet,
}

/// Button size tiers: `Large` for page/modal actions, `Medium` for table rows and
/// form controls, `Small` for compact chips and toolbar toggles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Large,
    Medium,
    Small,
}

impl ButtonSize {
    fn metrics(self) -> (f32, f32, f32, f32) {
        // (height, font size, corner radius, horizontal padding)
        match self {
            ButtonSize::Large => (BUTTON_HEIGHT, 14.0, BUTTON_ROUNDING, 18.0),
            ButtonSize::Medium => (CONTROL_HEIGHT, 13.0, 9.0, 14.0),
            ButtonSize::Small => (30.0, 12.5, 8.0, 12.0),
        }
    }
}

struct ButtonLook {
    fill: Color32,
    hover_fill: Color32,
    edge: Color32,
    hover_edge: Color32,
    fg: Color32,
}

fn button_look(p: &Palette, kind: ButtonKind) -> ButtonLook {
    match kind {
        ButtonKind::Primary => ButtonLook {
            fill: p.primary,
            hover_fill: p.primary_hover,
            edge: Color32::TRANSPARENT,
            hover_edge: Color32::TRANSPARENT,
            fg: p.on_primary,
        },
        ButtonKind::Secondary => ButtonLook {
            fill: p.control_fill,
            hover_fill: p.control_fill_hover,
            edge: p.control_edge,
            hover_edge: p.control_edge_strong,
            fg: p.on_surface,
        },
        ButtonKind::Quiet => ButtonLook {
            fill: p.control_fill,
            hover_fill: p.control_fill_hover,
            edge: p.control_edge,
            hover_edge: p.control_edge_strong,
            fg: p.on_surface_variant,
        },
        ButtonKind::Danger => ButtonLook {
            fill: p.danger_fill,
            hover_fill: p.danger_fill_hover,
            edge: p.danger_edge,
            hover_edge: p.error,
            fg: p.on_error_container,
        },
        ButtonKind::DangerOutline => ButtonLook {
            fill: p.control_fill,
            hover_fill: p.danger_fill,
            edge: p.danger_edge,
            hover_edge: p.error,
            fg: p.error,
        },
        ButtonKind::Selected => ButtonLook {
            fill: p.primary_tint,
            hover_fill: p.primary_tint,
            edge: p.primary,
            hover_edge: p.primary,
            fg: p.primary,
        },
    }
}

/// The single button builder. Hover feedback comes from swapping the widget
/// visuals in a local scope (fill + edge only; no size jump, no animated blur).
pub fn glass_button(
    ui: &mut Ui,
    p: &Palette,
    text: impl Into<String>,
    kind: ButtonKind,
    size: ButtonSize,
    min_width: f32,
    enabled: bool,
) -> Response {
    let (height, font, radius, pad_x) = size.metrics();
    // A disabled primary would read as an active accent; show it as a quiet control.
    let kind = if !enabled && kind == ButtonKind::Primary {
        ButtonKind::Quiet
    } else {
        kind
    };
    let look = button_look(p, kind);
    // egui aligns a button's label with the *parent* layout (top-aligned rows would
    // pin it to the top edge), so center it explicitly via vertical padding.
    let row_h = ui.fonts(|f| {
        f.row_height(&egui::FontId::new(
            font,
            FontFamily::Name("semibold".into()),
        ))
    });
    let pad_y = ((height - row_h) * 0.5).max(0.0);
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(pad_x, pad_y);
        let w = &mut ui.style_mut().visuals.widgets;
        for (v, fill, edge) in [
            (&mut w.inactive, look.fill, look.edge),
            (&mut w.hovered, look.hover_fill, look.hover_edge),
            (&mut w.active, look.hover_fill, look.hover_edge),
            (&mut w.noninteractive, look.fill, look.edge),
        ] {
            v.bg_fill = fill;
            v.weak_bg_fill = fill;
            v.bg_stroke = Stroke::new(1.0_f32, edge);
            v.rounding = Rounding::same(radius);
            v.expansion = 0.0;
        }
        let btn =
            egui::Button::new(semibold(text, font, look.fg)).min_size(Vec2::new(min_width, height));
        ui.add_enabled(enabled, btn)
    })
    .inner
}

/// Two-state toggle in a segmented group: solid accent when active.
pub fn segment_button(
    ui: &mut Ui,
    p: &Palette,
    text: impl Into<String>,
    active: bool,
    size: ButtonSize,
    min_width: f32,
) -> Response {
    let kind = if active {
        ButtonKind::Primary
    } else {
        ButtonKind::Quiet
    };
    glass_button(ui, p, text, kind, size, min_width, true)
}

/// Filter chip: primary-tinted glass when active.
pub fn chip_button(ui: &mut Ui, p: &Palette, text: impl Into<String>, active: bool) -> Response {
    let kind = if active {
        ButtonKind::Selected
    } else {
        ButtonKind::Quiet
    };
    glass_button(ui, p, text, kind, ButtonSize::Small, 0.0, true)
}

pub fn primary_button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Primary,
        ButtonSize::Large,
        96.0,
        true,
    )
}

pub fn secondary_button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Secondary,
        ButtonSize::Large,
        96.0,
        true,
    )
}

pub fn destructive_button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Danger,
        ButtonSize::Large,
        96.0,
        true,
    )
}

pub fn styled_text_edit(text: &mut String, width: f32) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .desired_width(width)
        .min_size(Vec2::new(width, CONTROL_HEIGHT))
        .margin(Margin::symmetric(12.0, 8.0))
        .vertical_align(egui::Align::Center)
}

pub fn row_primary_button(ui: &mut Ui, p: &Palette, text: &str, enabled: bool) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Primary,
        ButtonSize::Medium,
        88.0,
        enabled,
    )
}

pub fn row_secondary_button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Secondary,
        ButtonSize::Medium,
        0.0,
        true,
    )
}

pub fn row_danger_button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    glass_button(
        ui,
        p,
        text,
        ButtonKind::Danger,
        ButtonSize::Medium,
        0.0,
        true,
    )
}

pub fn pill_badge(ui: &mut Ui, bg: Color32, fg: Color32, dot: Option<Color32>, text: &str) {
    let font = egui::FontId::new(11.0, FontFamily::Name("semibold".into()));
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let text_size = galley.size();

    let pad_x = 9.0_f32;
    let pad_y = 4.0_f32;
    let dot_diameter = 6.0_f32;
    let dot_gap = 5.0_f32;
    let dot_w = if dot.is_some() {
        dot_diameter + dot_gap
    } else {
        0.0
    };

    let size = Vec2::new(
        (pad_x * 2.0 + dot_w + text_size.x).ceil(),
        (text_size.y + pad_y * 2.0).max(22.0).ceil(),
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(7.0), bg);

        let mut x = rect.left() + pad_x;
        let cy = rect.center().y;
        if let Some(dot_color) = dot {
            painter.circle_filled(Pos2::new(x + dot_diameter * 0.5, cy), 2.8, dot_color);
            x += dot_w;
        }
        let text_pos = Pos2::new(x, cy - text_size.y * 0.5);
        painter.galley(text_pos, galley, fg);
    }
}

pub fn toggle_switch(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired_size = Vec2::new(44.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, ""));

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let radius = 0.5 * rect.height();
        let track_color = if *on { p.primary } else { p.chip_fill };
        let border_color = if *on {
            p.primary
        } else {
            p.control_edge_strong
        };
        ui.painter().rect(
            rect,
            Rounding::same(radius),
            track_color,
            Stroke::new(1.0_f32, border_color),
        );

        let knob_radius = radius - 3.0;
        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = Pos2::new(circle_x, rect.center().y);
        let knob_color = if *on { p.on_primary } else { Color32::WHITE };
        ui.painter().circle_filled(center, knob_radius, knob_color);
    }
    response
}

pub fn page_container(ui: &mut Ui, max_width: f32, add_contents: impl FnOnce(&mut Ui)) {
    let avail = (ui.available_width() - 6.0).max(260.0);
    let target_w = avail.min(max_width).max(260.0);
    let side_pad = ((avail - target_w) * 0.5).max(0.0);
    // Not `ui.horizontal`: that caps the child's height to one row, so pages that
    // want to fill the window (e.g. the Logs terminal) would see no available height.
    ui.allocate_ui_with_layout(
        ui.available_size(),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            if side_pad > 0.5 {
                ui.add_space(side_pad);
            }
            ui.vertical(|ui| {
                ui.set_min_width(target_w);
                ui.set_max_width(target_w);
                add_contents(ui);
            });
        },
    );
}
