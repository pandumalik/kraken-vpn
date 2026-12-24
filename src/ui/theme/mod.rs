pub mod presets;
pub mod widgets;

pub use presets::{active_theme_colors, preset_colors};
pub use widgets::{
    card_frame, card_header_frame, chip_button, destructive_button, divider, glass_button,
    glass_panel_frame, modal_card_frame, page_container, page_header, pill_badge, primary_button,
    row_danger_button, row_primary_button, row_secondary_button, secondary_button, segment_button,
    styled_text_edit, table_card_frame, table_header_cell, toggle_switch, ButtonKind, ButtonSize,
    CARD_ROUNDING, CONTROL_HEIGHT,
};

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, Rect, RichText, Rounding, Stroke, Vec2,
};

use crate::models::{AppSettings, ColorPreset, CustomThemeColors, ThemeMode};
use crate::vpn::state::TunnelState;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub surface: Color32,
    pub surface_lowest: Color32,
    pub surface_low: Color32,
    pub surface_container: Color32,
    pub surface_high: Color32,
    pub surface_highest: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub divider: Color32,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub on_primary: Color32,
    pub secondary: Color32,
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub warning: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub chart_area_fill: Color32,
    pub chart_grid: Color32,
    pub backdrop: Color32,
    /// Frosted pane fill for cards and the sidebar (sits over the blob canvas).
    pub glass_fill: Color32,
    /// Near-opaque pane fill for surfaces that float over other content (modals).
    pub glass_fill_strong: Color32,
    /// Hairline edge that separates a glass pane from the canvas.
    pub glass_edge: Color32,
    /// Soft elevation shadow under glass panes.
    pub glass_shadow: Color32,
    /// Translucent tint for elements nested inside a glass pane (headers, chips).
    pub glass_inner: Color32,
    /// Stronger inner tint for the selected item in a glass list (sidebar nav).
    pub glass_selected: Color32,
    /// Interactive controls (secondary buttons, inputs, checkboxes): a translucent
    /// fill that frosts over whatever pane or canvas it sits on.
    pub control_fill: Color32,
    pub control_fill_hover: Color32,
    /// Hairline around controls; derived from the text color so it stays visible
    /// on both the canvas and inside a glass card.
    pub control_edge: Color32,
    pub control_edge_strong: Color32,
    /// Neutral translucent chip/badge background.
    pub chip_fill: Color32,
    /// Primary-tinted fill for selected chips/filters.
    pub primary_tint: Color32,
    /// Destructive controls: a frosted red tint instead of a solid block.
    pub danger_fill: Color32,
    pub danger_fill_hover: Color32,
    pub danger_edge: Color32,
    /// Canvas blob colors painted behind every pane.
    pub canvas_blobs: [Color32; 3],
    pub is_dark: bool,
}

/// Opacity of glass panes, per the frosted-glass recipe (0.72), and the
/// reduced-transparency fallback (0.95).
const GLASS_ALPHA: u8 = 184;
const GLASS_ALPHA_REDUCED: u8 = 242;
/// Controls sit a little more opaque than panes so labels stay crisp.
const CONTROL_ALPHA: u8 = 204;
const CONTROL_ALPHA_HOVER: u8 = 232;

/// Translucent color premultiplied in gamma space, so `a` reads as plain CSS-style
/// opacity. (`Color32::from_rgba_unmultiplied` premultiplies in linear space, which
/// makes low-alpha whites glow far brighter than intended.)
fn tint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let m = |v: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(m(r), m(g), m(b), a)
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    tint(c.r(), c.g(), c.b(), a)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn blend_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> Color32 {
    let mix = |x: u8, y: u8| -> u8 {
        ((x as f32) * (1.0 - t) + (y as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2]))
}

fn is_light_color(c: [u8; 3]) -> bool {
    let lum = 0.2126 * (c[0] as f32) + 0.7152 * (c[1] as f32) + 0.0722 * (c[2] as f32);
    lum > 145.0
}

impl Palette {
    pub fn from_settings(settings: &AppSettings) -> Self {
        let p = match settings.active_custom_colors() {
            Some(c) => Self::from_custom(settings.theme, &c),
            None => Self::from_preset(settings.theme, settings.color_preset),
        };
        if settings.reduce_transparency || system_prefers_reduced_transparency() {
            p.with_reduced_transparency()
        } else {
            p
        }
    }

    /// Bump every glass pane to the 0.95 fallback opacity.
    pub fn with_reduced_transparency(mut self) -> Self {
        self.glass_fill = with_alpha(self.surface_lowest, GLASS_ALPHA_REDUCED);
        self.glass_fill_strong = with_alpha(self.surface_lowest, GLASS_ALPHA_REDUCED.max(250));
        self.control_fill = with_alpha(self.surface_lowest, GLASS_ALPHA_REDUCED);
        self.control_fill_hover = with_alpha(self.surface_lowest, 255);
        self
    }

    pub fn from_preset(mode: ThemeMode, preset: ColorPreset) -> Self {
        Self::from_custom(mode, &preset_colors(mode, preset))
    }

    pub fn from_custom(mode: ThemeMode, c: &CustomThemeColors) -> Self {
        let is_dark = matches!(mode, ThemeMode::Dark);
        let dark_anchor: [u8; 3] = [0, 0, 0];
        let light_anchor: [u8; 3] = [255, 255, 255];

        let surface_low = if is_dark {
            blend_rgb(c.card, light_anchor, 0.03)
        } else {
            blend_rgb(c.surface, dark_anchor, 0.03)
        };
        let surface_container = if is_dark {
            blend_rgb(c.card, light_anchor, 0.06)
        } else {
            blend_rgb(c.surface, dark_anchor, 0.055)
        };
        let surface_high = if is_dark {
            blend_rgb(c.card, light_anchor, 0.11)
        } else {
            blend_rgb(c.surface, dark_anchor, 0.085)
        };
        let surface_highest = if is_dark {
            blend_rgb(c.card, light_anchor, 0.16)
        } else {
            blend_rgb(c.surface, dark_anchor, 0.115)
        };

        let outline = blend_rgb(c.text_muted, c.border, 0.45);
        let divider = blend_rgb(c.border, c.card, 0.35);

        let primary_hover = if is_light_color(c.primary) {
            blend_rgb(c.primary, dark_anchor, 0.10)
        } else {
            blend_rgb(c.primary, light_anchor, 0.12)
        };
        let on_primary = if is_light_color(c.primary) {
            Color32::from_rgb(16, 20, 18)
        } else {
            Color32::WHITE
        };

        let make_container = |accent: [u8; 3]| -> (Color32, Color32) {
            if is_dark {
                let bg = blend_rgb(c.card, accent, 0.22);
                let fg = blend_rgb(accent, light_anchor, 0.38);
                (bg, fg)
            } else {
                let bg = blend_rgb(c.card, accent, 0.14);
                let fg = blend_rgb(accent, dark_anchor, 0.28);
                (bg, fg)
            }
        };

        let (success_container, on_success_container) = make_container(c.success);
        let (warning_container, on_warning_container) = make_container(c.warning);
        let (error_container, on_error_container) = make_container(c.error);

        let chart_area_fill = Color32::from_rgba_unmultiplied(
            c.primary[0],
            c.primary[1],
            c.primary[2],
            if is_dark { 36 } else { 28 },
        );
        let chart_grid = Color32::from_rgba_unmultiplied(
            c.border[0],
            c.border[1],
            c.border[2],
            if is_dark { 120 } else { 115 },
        );
        let backdrop = if is_dark {
            Color32::from_rgba_unmultiplied(5, 8, 6, 165)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 18, 110)
        };

        let card = rgb(c.card);
        // Glass tints follow the real surface brightness, not the mode switch, so a
        // custom dark palette in "Light" mode still gets dark-glass edges and tints.
        let dark_glass = !is_light_color(c.card);
        let glass_fill = with_alpha(card, GLASS_ALPHA);
        // egui has no backdrop blur, so a modal over page text would show that text
        // through a 0.72 fill. Use the no-blur fallback opacity for floating panes.
        let glass_fill_strong = with_alpha(card, GLASS_ALPHA_REDUCED);
        let glass_edge = if dark_glass {
            tint(255, 255, 255, 31) // 0.12
        } else {
            tint(255, 255, 255, 128) // 0.5
        };
        let glass_shadow = if dark_glass {
            Color32::from_black_alpha(40) // 0.16
        } else {
            Color32::from_black_alpha(10) // 0.04
        };
        let glass_inner = if dark_glass {
            tint(255, 255, 255, 14)
        } else {
            tint(255, 255, 255, 110)
        };
        let glass_selected = if dark_glass {
            tint(255, 255, 255, 28)
        } else {
            tint(255, 255, 255, 190)
        };
        let text = rgb(c.text);
        let control_fill = with_alpha(card, CONTROL_ALPHA);
        let control_fill_hover = with_alpha(card, CONTROL_ALPHA_HOVER);
        let control_edge = with_alpha(text, if dark_glass { 34 } else { 30 });
        let control_edge_strong = with_alpha(text, if dark_glass { 64 } else { 56 });
        let chip_fill = with_alpha(text, if dark_glass { 22 } else { 16 });
        // Tinted controls: mix the accent into the frosted fill itself (then apply
        // the control opacity) so they read as tinted glass over any background,
        // instead of a thin color wash that turns muddy over the canvas blobs.
        let tinted = |accent: [u8; 3], t: f32, a: u8| {
            let mixed = blend_rgb(c.card, accent, t);
            with_alpha(mixed, a)
        };
        let (tint_amt, tint_hover) = if dark_glass {
            (0.22, 0.32)
        } else {
            (0.12, 0.20)
        };
        let primary_tint = tinted(c.primary, tint_amt, CONTROL_ALPHA);
        let danger_fill = tinted(c.error, tint_amt, CONTROL_ALPHA);
        let danger_fill_hover = tinted(c.error, tint_hover, CONTROL_ALPHA_HOVER);
        let danger_edge = with_alpha(rgb(c.error), if dark_glass { 110 } else { 90 });
        let blob_alpha: u8 = if dark_glass { 140 } else { 120 };
        let canvas_blobs = [
            with_alpha(rgb(c.primary), blob_alpha),
            with_alpha(rgb(c.secondary), blob_alpha),
            with_alpha(blend_rgb(c.primary, c.success, 0.5), blob_alpha),
        ];

        Self {
            surface: rgb(c.surface),
            surface_lowest: rgb(c.card),
            surface_low,
            surface_container,
            surface_high,
            surface_highest,
            on_surface: rgb(c.text),
            on_surface_variant: rgb(c.text_muted),
            outline,
            outline_variant: rgb(c.border),
            divider,
            primary: rgb(c.primary),
            primary_hover,
            on_primary,
            secondary: rgb(c.secondary),
            success: rgb(c.success),
            success_container,
            on_success_container,
            warning: rgb(c.warning),
            warning_container,
            on_warning_container,
            error: rgb(c.error),
            error_container,
            on_error_container,
            chart_area_fill,
            chart_grid,
            backdrop,
            glass_fill,
            glass_fill_strong,
            glass_edge,
            glass_shadow,
            glass_inner,
            glass_selected,
            control_fill,
            control_fill_hover,
            control_edge,
            control_edge_strong,
            chip_fill,
            primary_tint,
            danger_fill,
            danger_fill_hover,
            danger_edge,
            canvas_blobs,
            is_dark: dark_glass,
        }
    }

    pub fn light() -> Self {
        Self::from_preset(ThemeMode::Light, ColorPreset::ForestSage)
    }

    pub fn dark() -> Self {
        Self::from_preset(ThemeMode::Dark, ColorPreset::ForestSage)
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(windows)]
    {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("segoe_ui".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe_ui".to_owned());
        }
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
            fonts
                .font_data
                .insert("segoe_ui_semibold".to_owned(), FontData::from_owned(bytes));
            fonts.families.insert(
                FontFamily::Name("semibold".into()),
                vec!["segoe_ui_semibold".to_owned(), "segoe_ui".to_owned()],
            );
        }
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
            fonts
                .font_data
                .insert("consolas".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "consolas".to_owned());
        }
    }

    let fallback_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .entry(FontFamily::Name("semibold".into()))
        .or_insert(fallback_prop);

    ctx.set_fonts(fonts);
}

pub fn semibold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .family(FontFamily::Name("semibold".into()))
        .size(size)
        .color(color)
}

pub fn apply_stitch_theme(ctx: &egui::Context, settings: &AppSettings) {
    let mode = settings.theme;
    let p = Palette::from_settings(settings);
    let mut style = (*ctx.style()).clone();

    let mut visuals = match mode {
        ThemeMode::Light => egui::Visuals::light(),
        ThemeMode::Dark => egui::Visuals::dark(),
    };

    visuals.override_text_color = Some(p.on_surface);
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.glass_fill_strong;
    visuals.window_rounding = Rounding::same(16.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.glass_edge);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 28.0,
        spread: 0.0,
        color: p.glass_shadow,
    };
    visuals.popup_shadow = visuals.window_shadow;
    // Text inputs, combo boxes and color pickers draw on extreme_bg_color.
    visuals.extreme_bg_color = p.control_fill;
    visuals.faint_bg_color = p.chip_fill;
    visuals.code_bg_color = p.chip_fill;

    let rounding = Rounding::same(9.0);
    let w = &mut visuals.widgets;

    w.noninteractive.bg_fill = p.chip_fill;
    w.noninteractive.weak_bg_fill = p.chip_fill;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.control_edge);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.noninteractive.rounding = rounding;

    w.inactive.bg_fill = p.control_fill;
    w.inactive.weak_bg_fill = p.control_fill;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.control_edge);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.inactive.rounding = rounding;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p.control_fill_hover;
    w.hovered.weak_bg_fill = p.control_fill_hover;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.control_edge_strong);
    w.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.hovered.rounding = rounding;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.control_fill_hover;
    w.active.weak_bg_fill = p.control_fill_hover;
    w.active.bg_stroke = Stroke::new(1.5_f32, p.primary);
    w.active.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.active.rounding = rounding;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.control_fill_hover;
    w.open.weak_bg_fill = p.control_fill_hover;
    w.open.bg_stroke = Stroke::new(1.5_f32, p.primary);
    w.open.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.open.rounding = rounding;
    w.open.expansion = 0.0;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
        p.primary.r(),
        p.primary.g(),
        p.primary.b(),
        match mode {
            ThemeMode::Light => 42,
            ThemeMode::Dark => 56,
        },
    );
    visuals.selection.stroke = Stroke::new(1.5_f32, p.primary);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(16.0, 8.0);
    style.spacing.interact_size = Vec2::new(44.0, 34.0);
    style.spacing.text_edit_width = 240.0;
    style.interaction.selectable_labels = true;

    ctx.set_style(style);
}

/// Windows "Transparency effects" switch (Settings > Personalization > Colors).
/// Read once per session; equivalent of `prefers-reduced-transparency`.
pub fn system_prefers_reduced_transparency() -> bool {
    static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHED.get_or_init(read_system_reduced_transparency)
}

#[cfg(windows)]
fn read_system_reduced_transparency() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    let wide = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("EnableTransparency");
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    status == 0 && data == 0
}

#[cfg(not(windows))]
fn read_system_reduced_transparency() -> bool {
    false
}

/// Paint the app canvas: the base surface plus large, soft color blobs. Glass
/// panes are translucent, so without something colorful underneath they would
/// read as flat grey. Must run before any panel is shown so it lands underneath.
pub fn paint_glass_canvas(ctx: &egui::Context, p: &Palette) {
    use egui::epaint::{Mesh, Shape, Vertex, WHITE_UV};

    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(screen, Rounding::ZERO, p.surface);

    let span = screen.width().max(screen.height());
    // (center as fraction of the screen, radius as fraction of the longer side)
    let blobs = [
        (egui::vec2(0.18, 0.12), 0.55),
        (egui::vec2(0.92, 0.30), 0.50),
        (egui::vec2(0.55, 1.02), 0.60),
    ];

    for ((frac, radius_frac), color) in blobs.iter().zip(p.canvas_blobs) {
        let center = screen.min + egui::vec2(screen.width() * frac.x, screen.height() * frac.y);
        let r = span * radius_frac;
        // Center -> mid ring -> transparent outer ring approximates a gaussian falloff.
        let rings = [(0.0_f32, 1.0_f32), (0.45, 0.55), (0.75, 0.18), (1.0, 0.0)];
        let segments = 64;
        let mut mesh = Mesh::default();
        for (ri, &(rr, strength)) in rings.iter().enumerate() {
            let col = color.gamma_multiply(strength);
            if ri == 0 {
                mesh.vertices.push(Vertex {
                    pos: center,
                    uv: WHITE_UV,
                    color: col,
                });
                continue;
            }
            for i in 0..segments {
                let a = i as f32 / segments as f32 * std::f32::consts::TAU;
                let pos = center + egui::vec2(a.cos(), a.sin()) * (r * rr);
                mesh.vertices.push(Vertex {
                    pos,
                    uv: WHITE_UV,
                    color: col,
                });
            }
        }
        let ring_start = |ri: u32| 1 + (ri - 1) * segments;
        for i in 0..segments {
            let n = (i + 1) % segments;
            mesh.add_triangle(0, ring_start(1) + i, ring_start(1) + n);
        }
        for ri in 1..(rings.len() as u32 - 1) {
            let (a, b) = (ring_start(ri), ring_start(ri + 1));
            for i in 0..segments {
                let n = (i + 1) % segments;
                mesh.add_triangle(a + i, b + i, b + n);
                mesh.add_triangle(a + i, b + n, a + n);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}

pub fn short_binary_version(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Found".to_string();
    }
    let before_bracket = trimmed.split(['[', '(']).next().unwrap_or(trimmed).trim();
    let base = if before_bracket.is_empty() {
        trimmed
    } else {
        before_bracket
    };
    let max_chars = 28;
    if base.chars().count() <= max_chars {
        base.to_string()
    } else {
        let prefix: String = base.chars().take(max_chars - 1).collect();
        format!("{prefix}…")
    }
}

pub fn responsive_modal_size(screen_rect: Rect, preferred_width: f32, max_height_cap: f32) -> Vec2 {
    let margin = 48.0_f32;
    let avail_w = (screen_rect.width() - margin).max(280.0);
    let avail_h = (screen_rect.height() - margin).max(240.0);

    let width = avail_w
        .min(preferred_width)
        .min((screen_rect.width() - 16.0).max(240.0));
    let height = avail_h
        .min(max_height_cap)
        .min((screen_rect.height() - 16.0).max(220.0));
    Vec2::new(width, height)
}

pub fn tunnel_status_style(
    p: &Palette,
    state: &TunnelState,
) -> (Color32, Color32, Color32, &'static str) {
    match state {
        TunnelState::Connected { .. } => (
            p.success_container,
            p.on_success_container,
            p.success,
            "Connected",
        ),
        TunnelState::Connecting { .. } => (
            p.warning_container,
            p.on_warning_container,
            p.warning,
            "Connecting...",
        ),
        TunnelState::Disconnecting { .. } => (
            p.warning_container,
            p.on_warning_container,
            p.warning,
            "Disconnecting...",
        ),
        TunnelState::Error { .. } => (p.error_container, p.on_error_container, p.error, "Error"),
        TunnelState::Disconnected => (p.chip_fill, p.on_surface_variant, p.outline, "Disconnected"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;

    #[test]
    fn responsive_modal_fits_inside_all_window_sizes() {
        for (w, h) in [
            (1920.0, 1080.0),
            (1100.0, 740.0),
            (900.0, 600.0),
            (780.0, 540.0),
            (640.0, 480.0),
        ] {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let size = responsive_modal_size(rect, 540.0, 620.0);
            assert!(
                size.x <= w - 16.0 && size.x >= 280.0,
                "width {} out of bounds for viewport {}x{}",
                size.x,
                w,
                h
            );
            assert!(
                size.y <= h - 16.0 && size.y >= 240.0,
                "height {} out of bounds for viewport {}x{}",
                size.y,
                w,
                h
            );
        }
    }

    #[test]
    fn light_and_dark_palettes_have_distinct_surfaces() {
        let light = Palette::light();
        let dark = Palette::dark();
        assert_ne!(light.surface, dark.surface);
        assert_ne!(light.primary, dark.primary);
        assert_ne!(light.on_surface, dark.on_surface);
    }

    #[test]
    fn condenses_long_cli_version_banners_for_status_badges() {
        assert_eq!(
            short_binary_version(
                "OpenVPN 2.7.6 [git:v2.7.6/327a33de2aa21883] Windows [SSL (OpenSSL)] [LZO] built on Aug  5 2026"
            ),
            "OpenVPN 2.7.6"
        );
        assert_eq!(
            short_binary_version("OpenConnect version v9.12"),
            "OpenConnect version v9.12"
        );
        assert_eq!(short_binary_version("   "), "Found");
    }
}
