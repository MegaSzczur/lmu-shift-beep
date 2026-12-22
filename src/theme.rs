use crate::config::ThemeMode;
use eframe::egui::{self, Color32};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_light: bool,
    pub bg_well: Color32,
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_header: Color32,
    pub bg_widget: Color32,
    pub bg_widget_hover: Color32,
    pub bg_widget_active: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub slider_track: Color32,
    pub slider_track_border: Color32,
    pub slider_handle_fill: Color32,
    pub slider_handle_stroke: Color32,
    pub active_btn_fg: Color32,
    pub text_muted: Color32,
    pub text_secondary: Color32,
    pub text_primary: Color32,
    pub text_disabled: Color32,
    pub accent_dim: Color32,
    pub accent_bg: Color32,
    pub accent: Color32,
    pub accent_bright: Color32,
    pub highlight_amber: Color32,
    pub highlight_amber_text: Color32,
    pub highlight_red: Color32,
    pub highlight_green: Color32,
    pub shadow_tint: Color32,
    pub status_armed_bg: Color32,
    pub status_warn_bg: Color32,
    pub status_warn_fg: Color32,
    pub banner_bg: Color32,
    pub banner_border: Color32,
    pub banner_fg: Color32,
    pub error_bg: Color32,
    pub error_fg: Color32,
    pub led_off: Color32,
    pub led_off_border: Color32,
    pub led_blue: Color32,
    pub led_cyan: Color32,
    pub led_amber: Color32,
    pub led_red: Color32,
    // Corner gradient tints
    pub grad_blue: Color32,
    pub grad_orange: Color32,
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
            ThemeMode::Oled => Self::oled(),
        }
    }

    pub fn label(mode: ThemeMode) -> &'static str {
        match mode {
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
            ThemeMode::Oled => "OLED",
        }
    }

    /// Dark palette: #21232E / #105BFF / #FE8500 (60/30/10).
    pub fn dark() -> Self {
        Self {
            is_light: false,
            bg_well: Color32::from_rgb(20, 22, 30),         // #14161E
            bg_canvas: Color32::from_rgb(33, 35, 46),       // #21232E (60%)
            bg_surface: Color32::from_rgb(42, 45, 59),      // #2A2D3B
            bg_header: Color32::from_rgb(27, 29, 39),       // #1B1D27
            bg_widget: Color32::from_rgb(56, 61, 80),       // #383D50
            bg_widget_hover: Color32::from_rgb(68, 76, 102),
            bg_widget_active: Color32::from_rgb(80, 90, 120),
            border_subtle: Color32::from_rgb(70, 77, 102),
            border_strong: Color32::from_rgb(98, 114, 158),
            slider_track: Color32::from_rgb(58, 64, 84),
            slider_track_border: Color32::from_rgb(102, 116, 156),
            slider_handle_fill: Color32::from_rgb(244, 246, 252),
            slider_handle_stroke: Color32::from_rgb(16, 91, 255),
            active_btn_fg: Color32::from_rgb(248, 250, 255),
            text_muted: Color32::from_rgb(184, 192, 214),
            text_secondary: Color32::from_rgb(214, 221, 238),
            text_primary: Color32::from_rgb(246, 248, 255),
            text_disabled: Color32::from_rgb(138, 146, 170),
            accent_dim: Color32::from_rgb(22, 48, 108),
            accent_bg: Color32::from_rgb(16, 91, 255),      // #105BFF (30%)
            accent: Color32::from_rgb(16, 91, 255),         // #105BFF (30%)
            accent_bright: Color32::from_rgb(122, 168, 255),
            highlight_amber: Color32::from_rgb(254, 133, 0), // #FE8500 (10%)
            highlight_amber_text: Color32::from_rgb(255, 168, 72),
            highlight_red: Color32::from_rgb(255, 84, 78),
            highlight_green: Color32::from_rgb(64, 226, 156),
            shadow_tint: Color32::from_rgba_premultiplied(8, 10, 16, 150),
            status_armed_bg: Color32::from_rgb(18, 70, 50),
            status_warn_bg: Color32::from_rgb(86, 48, 16),
            status_warn_fg: Color32::from_rgb(255, 196, 120),
            banner_bg: Color32::from_rgb(60, 34, 16),
            banner_border: Color32::from_rgb(254, 133, 0),
            banner_fg: Color32::from_rgb(255, 220, 174),
            error_bg: Color32::from_rgb(76, 24, 30),
            error_fg: Color32::from_rgb(255, 184, 178),
            led_off: Color32::from_rgb(48, 53, 70),
            led_off_border: Color32::from_rgb(72, 80, 106),
            led_blue: Color32::from_rgb(16, 91, 255),
            led_cyan: Color32::from_rgb(72, 136, 255),
            led_amber: Color32::from_rgb(254, 133, 0),
            led_red: Color32::from_rgb(255, 76, 62),
            grad_blue: Color32::from_rgba_unmultiplied(16, 91, 255, 58),
            grad_orange: Color32::from_rgba_unmultiplied(254, 133, 0, 30),
        }
    }

    /// Warm off-white light palette with #105BFF and #FE8500 (60/30/10).
    pub fn light() -> Self {
        Self {
            is_light: true,
            bg_well: Color32::from_rgb(230, 223, 210),      // #E6DFD2
            bg_canvas: Color32::from_rgb(243, 238, 229),    // #F3EEE5 (60%)
            bg_surface: Color32::from_rgb(255, 253, 249),   // #FFFDF9
            bg_header: Color32::from_rgb(236, 230, 219),    // #ECE6DB
            bg_widget: Color32::from_rgb(228, 220, 206),
            bg_widget_hover: Color32::from_rgb(212, 204, 188),
            bg_widget_active: Color32::from_rgb(196, 186, 168),
            border_subtle: Color32::from_rgb(198, 190, 174),
            border_strong: Color32::from_rgb(134, 126, 114),
            slider_track: Color32::from_rgb(200, 190, 172),
            slider_track_border: Color32::from_rgb(128, 120, 106),
            slider_handle_fill: Color32::from_rgb(255, 255, 255),
            slider_handle_stroke: Color32::from_rgb(16, 91, 255),
            active_btn_fg: Color32::WHITE,
            text_muted: Color32::from_rgb(76, 78, 94),
            text_secondary: Color32::from_rgb(48, 52, 68),
            text_primary: Color32::from_rgb(26, 28, 38),
            text_disabled: Color32::from_rgb(116, 110, 100),
            accent_dim: Color32::from_rgb(216, 229, 255),
            accent_bg: Color32::from_rgb(16, 91, 255),      // #105BFF (30%)
            accent: Color32::from_rgb(16, 91, 255),         // #105BFF (30%)
            accent_bright: Color32::from_rgb(9, 62, 192),
            highlight_amber: Color32::from_rgb(254, 133, 0), // #FE8500 (10%)
            highlight_amber_text: Color32::from_rgb(184, 82, 0),
            highlight_red: Color32::from_rgb(212, 42, 38),
            highlight_green: Color32::from_rgb(16, 124, 76),
            shadow_tint: Color32::from_rgba_premultiplied(33, 35, 46, 26),
            status_armed_bg: Color32::from_rgb(206, 240, 220),
            status_warn_bg: Color32::from_rgb(255, 229, 198),
            status_warn_fg: Color32::from_rgb(142, 62, 0),
            banner_bg: Color32::from_rgb(255, 236, 212),
            banner_border: Color32::from_rgb(230, 118, 0),
            banner_fg: Color32::from_rgb(120, 52, 0),
            error_bg: Color32::from_rgb(254, 220, 218),
            error_fg: Color32::from_rgb(148, 22, 22),
            led_off: Color32::from_rgb(214, 206, 192),
            led_off_border: Color32::from_rgb(164, 154, 136),
            led_blue: Color32::from_rgb(16, 91, 255),
            led_cyan: Color32::from_rgb(60, 124, 255),
            led_amber: Color32::from_rgb(254, 133, 0),
            led_red: Color32::from_rgb(220, 48, 40),
            grad_blue: Color32::from_rgba_unmultiplied(16, 91, 255, 44),
            grad_orange: Color32::from_rgba_unmultiplied(254, 133, 0, 28),
        }
    }

    /// OLED palette: pure #000000 background with softer warm off-white text.
    pub fn oled() -> Self {
        Self {
            is_light: false,
            bg_well: Color32::from_rgb(0, 0, 0),
            bg_canvas: Color32::from_rgb(0, 0, 0),            // 60%+ pure off pixels
            bg_surface: Color32::from_rgb(12, 13, 17),
            bg_header: Color32::from_rgb(0, 0, 0),
            bg_widget: Color32::from_rgb(24, 27, 36),
            bg_widget_hover: Color32::from_rgb(34, 40, 56),
            bg_widget_active: Color32::from_rgb(46, 54, 74),
            border_subtle: Color32::from_rgb(52, 56, 70),
            border_strong: Color32::from_rgb(84, 96, 130),
            slider_track: Color32::from_rgb(34, 38, 52),
            slider_track_border: Color32::from_rgb(82, 92, 124),
            slider_handle_fill: Color32::from_rgb(212, 201, 186), // warm muted white
            slider_handle_stroke: Color32::from_rgb(16, 91, 255),
            active_btn_fg: Color32::from_rgb(239, 231, 220),      // warm soft white on #105BFF
            text_muted: Color32::from_rgb(146, 137, 126),         // softer warm gray
            text_secondary: Color32::from_rgb(181, 172, 160),     // warm sand gray
            text_primary: Color32::from_rgb(212, 201, 186),       // #D4C9BA warm soft white
            text_disabled: Color32::from_rgb(112, 104, 94),
            accent_dim: Color32::from_rgb(14, 34, 82),
            accent_bg: Color32::from_rgb(16, 91, 255),            // #105BFF (30%)
            accent: Color32::from_rgb(16, 91, 255),
            accent_bright: Color32::from_rgb(108, 156, 255),      // gentler cobalt glow
            highlight_amber: Color32::from_rgb(254, 133, 0),      // #FE8500 (10%)
            highlight_amber_text: Color32::from_rgb(238, 152, 58),
            highlight_red: Color32::from_rgb(236, 86, 78),
            highlight_green: Color32::from_rgb(66, 212, 148),
            shadow_tint: Color32::from_rgba_premultiplied(0, 0, 0, 220),
            status_armed_bg: Color32::from_rgb(12, 54, 38),
            status_warn_bg: Color32::from_rgb(70, 36, 12),
            status_warn_fg: Color32::from_rgb(238, 180, 110),
            banner_bg: Color32::from_rgb(44, 24, 10),
            banner_border: Color32::from_rgb(232, 124, 16),
            banner_fg: Color32::from_rgb(232, 196, 152),
            error_bg: Color32::from_rgb(54, 16, 20),
            error_fg: Color32::from_rgb(234, 166, 162),
            led_off: Color32::from_rgb(22, 24, 32),
            led_off_border: Color32::from_rgb(52, 56, 72),
            led_blue: Color32::from_rgb(16, 91, 255),
            led_cyan: Color32::from_rgb(72, 136, 255),
            led_amber: Color32::from_rgb(238, 128, 10),
            led_red: Color32::from_rgb(236, 72, 64),
            grad_blue: Color32::TRANSPARENT,
            grad_orange: Color32::TRANSPARENT,
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = ThemePalette::for_mode(mode);
    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.bg_canvas;
    visuals.extreme_bg_color = p.bg_well;
    visuals.faint_bg_color = p.bg_surface;
    visuals.override_text_color = Some(p.text_primary);
    visuals.hyperlink_color = p.accent_bright;

    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    visuals.selection.bg_fill = p.accent_bg;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.active_btn_fg);

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text_secondary);

    visuals.widgets.inactive.bg_fill = p.slider_track;
    visuals.widgets.inactive.weak_bg_fill = p.bg_widget;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.2_f32, p.slider_track_border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.6_f32, p.text_primary);

    visuals.widgets.hovered.bg_fill = p.bg_widget_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_widget_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.6_f32, p.text_primary);

    visuals.widgets.active.bg_fill = p.accent_bg;
    visuals.widgets.active.weak_bg_fill = p.accent_bg;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, p.slider_handle_stroke);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.6_f32, p.active_btn_fg);

    visuals.widgets.open.bg_fill = p.bg_widget_active;
    visuals.widgets.open.weak_bg_fill = p.bg_widget_active;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.5_f32, p.accent);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.5_f32, p.text_primary);

    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 3],
        blur: 10,
        spread: 0,
        color: p.shadow_tint,
    };
    ctx.set_visuals(visuals);
}
