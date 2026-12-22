use crate::audio::{AudioEngine, SoundEntry};
use crate::brand_badges::BrandLogoCache;
use crate::cars::CarClassifier;
use crate::config::{AppSettings, CarOverride, ConfigStore, ThemeMode};
use crate::i18n::{tr, Language, Strings};
use crate::telemetry::{ConnectionState, SharedState, StatusKind, TelemetrySnapshot};
use crate::theme::{apply_theme, ThemePalette};
use eframe::egui;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Shell::ShellExecuteW;

const BLAMANT_VIDEO_URL: &str = "https://www.youtube.com/watch?v=9aLDwIj8SJg";
const BLAMANT_SHEET_URL: &str =
    "https://docs.google.com/spreadsheets/d/1pkg5TlZGw_1MsR1xso5ICXKwpSZ9RyerXNkgK9ln5lc/edit?usp=sharing";

const DEFAULT_LEAD_TIME_MS: i32 = 450;
const BEEP_FLASH_DURATION: Duration = Duration::from_millis(240);
const AUDIO_NOTICE_DURATION: Duration = Duration::from_secs(4);
const OVERLAY_VIEWPORT_ID: &str = "lmu_shift_bar_overlay";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Main,
    Cars,
}

pub enum AudioCommand {
    Play(String, f32),
    Import(PathBuf, Sender<Result<Vec<SoundEntry>, String>>),
    Delete(String, Sender<Vec<SoundEntry>>),
}

struct AudioNotice {
    text: String,
    is_error: bool,
    created_at: Instant,
}

struct PendingImport {
    target_id: Option<String>,
    rx: Receiver<Result<Vec<SoundEntry>, String>>,
}

pub struct LmuShiftBeepApp {
    store: ConfigStore,
    classifier: CarClassifier,
    shared: Arc<SharedState>,
    audio_tx: Sender<AudioCommand>,
    settings: AppSettings,
    overrides: HashMap<String, CarOverride>,
    sounds: Vec<SoundEntry>,
    active_tab: ActiveTab,
    audio_notice: Option<AudioNotice>,
    pending_import: Option<PendingImport>,
    pending_delete: Option<Receiver<Vec<SoundEntry>>>,
    last_seen_beep_seq: u64,
    last_beep_flash_at: Option<Instant>,
    applied_window_level: bool,
    overlay_preview: bool,
    last_applied_overlay_locked: Option<bool>,
    last_applied_overlay_size: Option<[f32; 2]>,
    last_saved_overlay_rect: Option<([f32; 2], [f32; 2])>,
    last_overlay_save_at: Instant,
    ui_scale: f32,
    confirm_delete_until: Option<Instant>,
    confirm_reset_all_until: Option<Instant>,
    logo_cache: BrandLogoCache,
    app_logo_tex: egui::TextureHandle,
}

impl LmuShiftBeepApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        store: ConfigStore,
        classifier: CarClassifier,
        shared: Arc<SharedState>,
        audio_tx: Sender<AudioCommand>,
        initial_sounds: Vec<SoundEntry>,
    ) -> Self {
        let settings = shared
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let overrides = shared
            .overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let initial_seq = shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_beep_seq;

        install_system_bold_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);
        apply_scaled_style(&cc.egui_ctx, 1.0);

        let logos_dir = store.base_dir.join("logos");
        let _ = std::fs::create_dir_all(&logos_dir);
        let logo_cache = BrandLogoCache::load_from_dir(&cc.egui_ctx, &logos_dir);

        let icon_bytes = include_bytes!("../assets/icon_64.rgba");
        let app_logo_img = egui::ColorImage::from_rgba_unmultiplied([64, 64], icon_bytes);
        let app_logo_tex = cc.egui_ctx.load_texture(
            "app_logo_header",
            app_logo_img,
            egui::TextureOptions::LINEAR,
        );

        Self {
            store,
            classifier,
            shared,
            audio_tx,
            settings,
            overrides,
            sounds: initial_sounds,
            active_tab: ActiveTab::Main,
            audio_notice: None,
            pending_import: None,
            pending_delete: None,
            last_seen_beep_seq: initial_seq,
            last_beep_flash_at: None,
            applied_window_level: false,
            overlay_preview: false,
            last_applied_overlay_locked: None,
            last_applied_overlay_size: None,
            last_saved_overlay_rect: None,
            last_overlay_save_at: Instant::now(),
            ui_scale: 1.0,
            confirm_delete_until: None,
            confirm_reset_all_until: None,
            logo_cache,
            app_logo_tex,
        }
    }

    fn save_settings(&self) {
        *self
            .shared
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = self.settings.clone();
        self.shared.bump_config_version();
        self.store.save_settings(&self.settings);
    }

    fn save_overrides(&self) {
        *self
            .shared
            .overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = self.overrides.clone();
        self.shared.bump_config_version();
        self.store.save_car_overrides(&self.overrides);
    }

    fn selected_sound_is_custom(&self) -> bool {
        self.sounds
            .iter()
            .find(|s| s.id == self.settings.selected_sound_id)
            .is_some_and(|s| !s.is_built_in)
    }

    fn play_test_beep(&mut self, s: Strings) {
        if self.settings.muted || self.settings.volume <= 0.001 {
            self.set_notice(s.notice_muted_test, false);
        } else {
            let _ = self.audio_tx.send(AudioCommand::Play(
                self.settings.selected_sound_id.clone(),
                self.settings.volume,
            ));
        }
        self.last_beep_flash_at = Some(Instant::now());
    }

    fn set_notice(&mut self, text: impl Into<String>, is_error: bool) {
        self.audio_notice = Some(AudioNotice {
            text: text.into(),
            is_error,
            created_at: Instant::now(),
        });
    }

    fn import_sound(&mut self, s: Strings) {
        if self.pending_import.is_some() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Audio (*.wav, *.mp3)", &["wav", "mp3"])
            .pick_file()
        else {
            return;
        };

        let target_id = path
            .file_name()
            .map(|name| format!("custom:{}", name.to_string_lossy()));

        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .audio_tx
            .send(AudioCommand::Import(path, reply_tx))
            .is_ok()
        {
            self.pending_import = Some(PendingImport {
                target_id,
                rx: reply_rx,
            });
            self.set_notice(s.notice_importing, false);
        } else {
            self.set_notice(s.notice_audio_unavail, true);
        }
    }

    fn delete_selected_custom_sound(&mut self, s: Strings) {
        if !self.selected_sound_is_custom() || self.pending_delete.is_some() {
            return;
        }
        let id = self.settings.selected_sound_id.clone();
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .audio_tx
            .send(AudioCommand::Delete(id, reply_tx))
            .is_ok()
        {
            self.pending_delete = Some(reply_rx);
        } else {
            self.set_notice(s.notice_audio_unavail, true);
        }
    }

    fn poll_audio_tasks(&mut self, s: Strings) {
        if let Some(pending) = &self.pending_import {
            match pending.rx.try_recv() {
                Ok(Ok(list)) => {
                    let target_id = pending.target_id.clone();
                    self.pending_import = None;
                    if let Some(new_id) = target_id {
                        if list.iter().any(|snd| snd.id == new_id) {
                            self.settings.selected_sound_id = new_id;
                            self.save_settings();
                        }
                    }
                    self.sounds = list;
                    self.set_notice(s.notice_added, false);
                }
                Ok(Err(err)) => {
                    self.pending_import = None;
                    self.set_notice(err, true);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending_import = None;
                    self.set_notice(s.notice_audio_unavail, true);
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if let Some(rx) = &self.pending_delete {
            match rx.try_recv() {
                Ok(list) => {
                    self.pending_delete = None;
                    self.sounds = list;
                    self.settings.selected_sound_id = "glass".into();
                    self.save_settings();
                    self.set_notice(s.notice_deleted, false);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending_delete = None;
                    self.set_notice(s.notice_audio_unavail, true);
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if let Some(notice) = &self.audio_notice {
            if notice.created_at.elapsed() >= AUDIO_NOTICE_DURATION {
                self.audio_notice = None;
            }
        }
    }

    fn is_flashing(&self) -> bool {
        self.last_beep_flash_at
            .is_some_and(|at| at.elapsed() < BEEP_FLASH_DURATION)
    }

    fn apply_window_level(&self, ctx: &egui::Context) {
        let level = if self.settings.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn render_overlay_viewport(
        &mut self,
        ctx: &egui::Context,
        snap: &TelemetrySnapshot,
        flashing: bool,
        s: Strings,
        p: ThemePalette,
    ) {
        let should_show = self.settings.overlay_enabled
            && (!self.settings.overlay_auto_hide || snap.is_player_driving || self.overlay_preview);
        if !should_show {
            self.last_applied_overlay_locked = None;
            self.last_applied_overlay_size = None;
            return;
        }

        let locked = self.settings.overlay_locked;
        let opacity = self.settings.overlay_opacity.clamp(0.2, 1.0);
        let viewport_id = egui::ViewportId::from_hash_of(OVERLAY_VIEWPORT_ID);

        let mut builder = egui::ViewportBuilder::default()
            .with_title("LMU Shift Bar")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_inner_size(self.settings.overlay_size)
            .with_min_inner_size([160.0, 16.0])
            .with_resizable(false)
            .with_mouse_passthrough(locked);

        if let Some([x, y]) = self.settings.overlay_pos {
            builder = builder.with_position([x, y]);
        }

        let preview = self.overlay_preview && !snap.is_player_driving;
        let target_size = self.settings.overlay_size;
        let send_locked = self.last_applied_overlay_locked != Some(locked);
        let send_size = self.last_applied_overlay_size.is_none_or(|prev| {
            (prev[0] - target_size[0]).abs() >= 0.5 || (prev[1] - target_size[1]).abs() >= 0.5
        });
        let mut pos_update: Option<[f32; 2]> = None;

        ctx.show_viewport_immediate(viewport_id, builder, |ov_ctx, _class| {
            if send_locked {
                ov_ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(locked));
            }
            if send_size {
                ov_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    target_size[0],
                    target_size[1],
                )));
            }

            if let Some(outer) = ov_ctx.input(|i| i.viewport().outer_rect) {
                pos_update = Some([outer.min.x, outer.min.y]);
            }

            let panel_frame = egui::Frame::NONE.fill(egui::Color32::TRANSPARENT);
            egui::CentralPanel::default()
                .frame(panel_frame)
                .show(ov_ctx, |ui| {
                    let full_rect = ui.max_rect();
                    let sense = if locked {
                        egui::Sense::hover()
                    } else {
                        egui::Sense::drag()
                    };
                    let resp = ui.allocate_rect(full_rect, sense);

                    if !locked && resp.drag_started() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }

                    let (fill_frac, trigger_frac, target_frac, above_target, above_trigger) =
                        if preview {
                            (0.89_f32, 0.86_f32, 1.0 / 1.05, false, true)
                        } else if snap.target_rpm > 0.0 {
                            let scale_max = snap.target_rpm * 1.05;
                            let fill = (snap.current_rpm / scale_max).clamp(0.0, 1.0) as f32;
                            let target = (snap.target_rpm / scale_max).clamp(0.0, 1.0) as f32;
                            let trig = if snap.trigger_rpm > 0.0 {
                                (snap.trigger_rpm / scale_max).clamp(0.0, 1.0) as f32
                            } else {
                                target
                            };
                            (
                                fill,
                                trig,
                                target,
                                snap.current_rpm >= snap.target_rpm,
                                snap.trigger_rpm > 0.0 && snap.current_rpm >= snap.trigger_rpm,
                            )
                        } else {
                            (0.0, 0.0, 0.0, false, false)
                        };

                    let painter = ui.painter();
                    let bg_alpha = ((if locked { 195.0 } else { 232.0 }) * opacity) as u8;
                    let fg_alpha = (255.0 * opacity) as u8;
                    let rounding = (full_rect.height() * 0.28).clamp(4.0, 10.0);

                    painter.rect_filled(
                        full_rect,
                        rounding,
                        egui::Color32::from_rgba_unmultiplied(
                            p.bg_well.r(),
                            p.bg_well.g(),
                            p.bg_well.b(),
                            bg_alpha,
                        ),
                    );

                    let border_color = if flashing || above_trigger {
                        egui::Color32::from_rgba_unmultiplied(
                            p.highlight_amber.r(),
                            p.highlight_amber.g(),
                            p.highlight_amber.b(),
                            fg_alpha,
                        )
                    } else if above_target {
                        egui::Color32::from_rgba_unmultiplied(
                            p.highlight_red.r(),
                            p.highlight_red.g(),
                            p.highlight_red.b(),
                            fg_alpha,
                        )
                    } else if !locked {
                        egui::Color32::from_rgba_unmultiplied(
                            p.accent.r(),
                            p.accent.g(),
                            p.accent.b(),
                            235,
                        )
                    } else {
                        egui::Color32::from_rgba_unmultiplied(
                            p.border_strong.r(),
                            p.border_strong.g(),
                            p.border_strong.b(),
                            bg_alpha,
                        )
                    };
                    painter.rect_stroke(
                        full_rect,
                        rounding,
                        egui::Stroke::new(
                            if !locked || flashing { 1.8_f32 } else { 1.2_f32 },
                            border_color,
                        ),
                        egui::StrokeKind::Inside,
                    );

                    let inner = full_rect.shrink(3.0);
                    if target_frac > 0.0 {
                        let bar_color = if flashing {
                            p.highlight_amber
                        } else if above_target {
                            p.highlight_red
                        } else if above_trigger {
                            p.highlight_amber
                        } else {
                            p.accent
                        };
                        let bar_color = egui::Color32::from_rgba_unmultiplied(
                            bar_color.r(),
                            bar_color.g(),
                            bar_color.b(),
                            fg_alpha,
                        );

                        if fill_frac > 0.0 {
                            let inner_r = (rounding - 2.0).max(2.0);
                            let fill_rect = egui::Rect::from_min_max(
                                inner.min,
                                egui::pos2(
                                    inner.left() + (inner.width() * fill_frac).max(2.0),
                                    inner.bottom(),
                                ),
                            );
                            painter.rect_filled(fill_rect, inner_r, bar_color);
                        }

                        if trigger_frac > 0.0 && trigger_frac < target_frac {
                            let tx = inner.left() + inner.width() * trigger_frac;
                            painter.line_segment(
                                [
                                    egui::pos2(tx, full_rect.top() + 1.0),
                                    egui::pos2(tx, full_rect.bottom() - 1.0),
                                ],
                                egui::Stroke::new(
                                    2.5_f32,
                                    egui::Color32::from_rgba_unmultiplied(
                                        p.highlight_amber.r(),
                                        p.highlight_amber.g(),
                                        p.highlight_amber.b(),
                                        fg_alpha,
                                    ),
                                ),
                            );
                        }

                        let ox = inner.left() + inner.width() * target_frac;
                        painter.line_segment(
                            [
                                egui::pos2(ox, full_rect.top() + 1.0),
                                egui::pos2(ox, full_rect.bottom() - 1.0),
                            ],
                            egui::Stroke::new(
                                2.0_f32,
                                egui::Color32::from_rgba_unmultiplied(
                                    p.highlight_red.r(),
                                    p.highlight_red.g(),
                                    p.highlight_red.b(),
                                    fg_alpha,
                                ),
                            ),
                        );
                    }

                    if full_rect.height() >= 22.0 {
                        let gear_str = if preview {
                            "3"
                        } else {
                            match snap.gear {
                                -1 => "R",
                                0 => "N",
                                1 => "1",
                                2 => "2",
                                3 => "3",
                                4 => "4",
                                5 => "5",
                                6 => "6",
                                _ => "",
                            }
                        };
                        if !gear_str.is_empty() {
                            let font = egui::FontId::monospace(
                                (full_rect.height() * 0.58).clamp(12.0, 26.0),
                            );
                            let gpos = egui::pos2(full_rect.left() + 10.0, full_rect.center().y);
                            let gcol = if p.is_light && fill_frac < 0.15 {
                                p.text_primary
                            } else {
                                p.active_btn_fg
                            };
                            let scol = egui::Color32::from_rgba_unmultiplied(
                                0,
                                0,
                                0,
                                (165.0 * opacity) as u8,
                            );
                            painter.text(
                                gpos + egui::vec2(1.0, 1.0),
                                egui::Align2::LEFT_CENTER,
                                gear_str,
                                font.clone(),
                                scol,
                            );
                            painter.text(
                                gpos,
                                egui::Align2::LEFT_CENTER,
                                gear_str,
                                font,
                                egui::Color32::from_rgba_unmultiplied(
                                    gcol.r(),
                                    gcol.g(),
                                    gcol.b(),
                                    fg_alpha,
                                ),
                            );
                        }
                    }

                    if !locked {
                        resp.on_hover_text(s.overlay_drag_hint);
                    }
                });
        });

        self.last_applied_overlay_locked = Some(locked);
        self.last_applied_overlay_size = Some(target_size);

        if let Some(pos) = pos_update {
            if pos[0].is_finite() && pos[1].is_finite() {
                let changed = match self.last_saved_overlay_rect {
                    None => true,
                    Some((old_pos, _)) => {
                        (old_pos[0] - pos[0]).abs() >= 1.0 || (old_pos[1] - pos[1]).abs() >= 1.0
                    }
                };
                if changed && self.last_overlay_save_at.elapsed() >= Duration::from_millis(400) {
                    self.settings.overlay_pos = Some(pos);
                    self.last_saved_overlay_rect = Some((pos, self.settings.overlay_size));
                    self.last_overlay_save_at = Instant::now();
                    self.save_settings();
                }
            }
        }
    }
}

impl eframe::App for LmuShiftBeepApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let p = ThemePalette::for_mode(self.settings.theme);
        p.bg_canvas.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.applied_window_level {
            self.apply_window_level(&ctx);
            self.applied_window_level = true;
        }

        // Keep minimum scale >= 1.0 so fonts stay >= 12 px.
        let win_rect = ctx.content_rect();
        let win_size = win_rect.size();
        if win_size.x.is_finite()
            && win_size.y.is_finite()
            && win_size.x > 100.0
            && win_size.y > 100.0
        {
            let target_scale = (win_size.x / 600.0).min(win_size.y / 740.0).clamp(1.0, 1.85);
            if (self.ui_scale - target_scale).abs() > 0.03 {
                self.ui_scale = target_scale;
                apply_scaled_style(&ctx, target_scale);
            }
        }
        let sc = self.ui_scale;
        let p = ThemePalette::for_mode(self.settings.theme);

        let s = tr(self.settings.language);
        self.poll_audio_tasks(s);
        let audio_available = self.shared.audio_available.load(Ordering::Acquire);

        let snap = self
            .shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if snap.last_beep_seq > self.last_seen_beep_seq {
            self.last_seen_beep_seq = snap.last_beep_seq;
            self.last_beep_flash_at = Some(Instant::now());
        }

        let flashing = self.is_flashing();
        let is_focused = ctx.input(|i| i.focused);
        let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let overlay_active = self.settings.overlay_enabled
            && (!self.settings.overlay_auto_hide || snap.is_player_driving || self.overlay_preview);

        // Low-CPU repaint pacing; telemetry + audio run on a separate thread.
        let repaint_ms = if is_minimized || (!is_focused && !overlay_active) {
            1000
        } else if flashing {
            40
        } else if overlay_active && snap.is_player_driving {
            25
        } else if snap.is_player_driving && is_focused {
            33
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));

        // Header
        egui::Panel::top("header")
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_header)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(egui::Margin::symmetric(
                        scaled_i8(14.0 * sc),
                        scaled_i8(10.0 * sc),
                    )),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let logo_sz = 28.0 * sc;
                    let (logo_rect, _) =
                        ui.allocate_exact_size(egui::vec2(logo_sz, logo_sz), egui::Sense::hover());
                    ui.painter().image(
                        self.app_logo_tex.id(),
                        logo_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    ui.painter().rect_stroke(
                        logo_rect,
                        6.0 * sc,
                        egui::Stroke::new(1.0_f32, p.border_strong),
                        egui::StrokeKind::Inside,
                    );
                    ui.add_space(4.0 * sc);
                    ui.heading(
                        egui::RichText::new("LMU GT3 Shift Beep")
                            .size(18.0 * sc)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (pill_bg, pill_fg) = status_colors(&snap, p);
                        egui::Frame::NONE
                            .fill(pill_bg)
                            .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                            .corner_radius(10.0 * sc)
                            .inner_margin(egui::Margin::symmetric(
                                scaled_i8(10.0 * sc),
                                scaled_i8(4.0 * sc),
                            ))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(short_status_label(&snap, s))
                                        .size(12.0 * sc)
                                        .strong()
                                        .color(pill_fg),
                                );
                            });
                    });
                });

                ui.add_space(8.0 * sc);
                ui.horizontal(|ui| {
                    tab_button(ui, &mut self.active_tab, ActiveTab::Main, s.tab_main, p, sc);
                    tab_button(ui, &mut self.active_tab, ActiveTab::Cars, s.tab_cars, p, sc);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("lang_picker")
                            .selected_text(
                                egui::RichText::new(self.settings.language.code())
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .width(52.0 * sc)
                            .show_ui(ui, |ui| {
                                for lang in Language::ALL {
                                    let label = format!("{} · {}", lang.code(), lang.native_name());
                                    if ui
                                        .selectable_value(&mut self.settings.language, lang, label)
                                        .changed()
                                    {
                                        self.save_settings();
                                    }
                                }
                            });

                        egui::ComboBox::from_id_salt("theme_picker")
                            .selected_text(
                                egui::RichText::new(ThemePalette::label(self.settings.theme))
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .width(66.0 * sc)
                            .show_ui(ui, |ui| {
                                for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::Oled] {
                                    if ui
                                        .selectable_value(
                                            &mut self.settings.theme,
                                            mode,
                                            ThemePalette::label(mode),
                                        )
                                        .changed()
                                    {
                                        apply_theme(&ctx, mode);
                                        self.save_settings();
                                    }
                                }
                            });

                        let pin_label = if self.settings.always_on_top {
                            egui::RichText::new(s.pinned)
                                .size(12.0 * sc)
                                .strong()
                                .color(p.active_btn_fg)
                        } else {
                            egui::RichText::new(s.pin_on_top)
                                .size(12.0 * sc)
                                .strong()
                                .color(p.text_primary)
                        };
                        let btn = egui::Button::new(pin_label)
                            .fill(if self.settings.always_on_top {
                                p.accent_bg
                            } else {
                                p.bg_surface
                            })
                            .stroke(egui::Stroke::new(
                                1.2_f32,
                                if self.settings.always_on_top {
                                    p.accent
                                } else {
                                    p.border_strong
                                },
                            ))
                            .corner_radius(6.0 * sc);

                        if ui.add(btn).on_hover_text(s.pin_tooltip).clicked() {
                            self.settings.always_on_top = !self.settings.always_on_top;
                            self.apply_window_level(&ctx);
                            self.save_settings();
                        }
                    });
                });
            });

        egui::Panel::bottom("footer")
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_header)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(egui::Margin::symmetric(
                        scaled_i8(14.0 * sc),
                        scaled_i8(6.0 * sc),
                    )),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0 * sc;
                    ui.label(
                        egui::RichText::new(s.credit_prefix)
                            .size(12.0 * sc)
                            .color(p.text_muted),
                    );
                    if ui
                        .link(
                            egui::RichText::new("YouTube")
                                .size(12.0 * sc)
                                .strong()
                                .color(p.accent_bright),
                        )
                        .clicked()
                    {
                        open_url(BLAMANT_VIDEO_URL);
                    }
                    ui.label(
                        egui::RichText::new("·")
                            .size(12.0 * sc)
                            .color(p.text_muted),
                    );
                    if ui
                        .link(
                            egui::RichText::new(s.spreadsheet)
                                .size(12.0 * sc)
                                .strong()
                                .color(p.accent_bright),
                        )
                        .clicked()
                    {
                        open_url(BLAMANT_SHEET_URL);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(12.0 * sc)
                                .color(p.text_muted),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_canvas)
                    .inner_margin(egui::Margin::symmetric(
                        scaled_i8(14.0 * sc),
                        scaled_i8(10.0 * sc),
                    )),
            )
            .show(ui, |ui| {
                if !matches!(self.settings.theme, ThemeMode::Oled) {
                    draw_background_gradient(ui.painter(), ui.max_rect(), p);
                }
                match self.active_tab {
                    ActiveTab::Main => {
                        self.render_main_tab(ui, &snap, audio_available, flashing, s, p)
                    }
                    ActiveTab::Cars => self.render_cars_tab(ui, &snap, s, p),
                }
            });

        self.render_overlay_viewport(&ctx, &snap, flashing, s, p);
    }
}

impl LmuShiftBeepApp {
    fn render_main_tab(
        &mut self,
        ui: &mut egui::Ui,
        snap: &TelemetrySnapshot,
        audio_available: bool,
        flashing: bool,
        s: Strings,
        p: ThemePalette,
    ) {
        let sc = self.ui_scale;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if snap.connection_state == ConnectionState::PluginMissingOrDisabled {
                egui::Frame::NONE
                    .fill(p.banner_bg)
                    .stroke(egui::Stroke::new(1.2_f32, p.banner_border))
                    .corner_radius(10.0 * sc)
                    .inner_margin(10.0 * sc)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(s.plugin_banner)
                                .size(12.0 * sc)
                                .strong()
                                .color(p.banner_fg),
                        );
                    });
                ui.add_space(8.0 * sc);
            }

            if !audio_available {
                egui::Frame::NONE
                    .fill(p.error_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.highlight_red))
                    .corner_radius(10.0 * sc)
                    .inner_margin(9.0 * sc)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(s.no_audio_device)
                                .size(12.0 * sc)
                                .strong()
                                .color(p.error_fg),
                        );
                    });
                ui.add_space(8.0 * sc);
            }

            // Live telemetry
            let card_border = if flashing {
                p.highlight_amber
            } else {
                p.accent
            };

            card_frame(p, card_border, self.settings.theme, sc).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !snap.detected_car_id.is_empty() {
                        self.logo_cache.draw(ui, &snap.detected_car_id, 36.0 * sc);
                        ui.add_space(4.0 * sc);
                    }
                    ui.vertical(|ui| {
                        let car_label = if !snap.detected_car_name.is_empty() {
                            snap.detected_car_name.as_str()
                        } else if !snap.vehicle_name.is_empty() {
                            snap.vehicle_name.as_str()
                        } else {
                            s.no_car_detected
                        };
                        ui.label(
                            egui::RichText::new(car_label)
                                .size(16.0 * sc)
                                .strong()
                                .color(p.text_primary),
                        );

                        let track_label = if snap.track_name.is_empty() {
                            s.waiting_telemetry.to_string()
                        } else {
                            format!("{}  ·  {}", snap.track_name, snap.gearing.as_str())
                        };
                        ui.label(
                            egui::RichText::new(track_label)
                                .size(12.5 * sc)
                                .color(p.text_secondary),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let gear_text = match snap.gear {
                            -1 => "R".to_string(),
                            0 => "N".to_string(),
                            g if g > 0 => g.to_string(),
                            _ => "—".to_string(),
                        };
                        let gear_color = if flashing {
                            p.highlight_amber_text
                        } else {
                            p.accent_bright
                        };
                        egui::Frame::NONE
                            .fill(p.bg_well)
                            .stroke(egui::Stroke::new(1.6_f32, card_border))
                            .corner_radius(8.0 * sc)
                            .inner_margin(egui::Margin::symmetric(
                                scaled_i8(14.0 * sc),
                                scaled_i8(4.0 * sc),
                            ))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(gear_text)
                                        .size(30.0 * sc)
                                        .strong()
                                        .color(gear_color),
                                );
                            });
                    });
                });

                ui.add_space(9.0 * sc);
                draw_shift_leds(ui, snap.current_rpm, snap.target_rpm, flashing, p, sc);
                ui.add_space(6.0 * sc);
                draw_rpm_bar(ui, snap, flashing, s.rpm_bar_tooltip, p, sc);
                ui.add_space(9.0 * sc);

                ui.columns(4, |cols| {
                    metric(&mut cols[0], "RPM", format!("{:.0}", snap.current_rpm), p, sc);
                    metric(
                        &mut cols[1],
                        "TARGET",
                        if snap.target_rpm > 0.0 {
                            format!("{:.0}", snap.target_rpm)
                        } else {
                            "—".into()
                        },
                        p,
                        sc,
                    );
                    metric(
                        &mut cols[2],
                        "dRPM/dt",
                        format!("{:.0}/s", snap.smoothed_rpm_per_sec),
                        p,
                        sc,
                    );
                    metric(
                        &mut cols[3],
                        "LEAD",
                        format!("{:.0} rpm", snap.lead_rpm),
                        p,
                        sc,
                    );
                });

                ui.add_space(9.0 * sc);
                draw_throttle_bar(
                    ui,
                    s.thr_label,
                    snap.throttle_percent as f32,
                    self.settings.throttle_threshold_percent as f32,
                    p,
                    sc,
                );

                if snap.reaction.sample_count > 0 {
                    if let (Some(last_ms), Some(avg_ms)) =
                        (snap.reaction.last_reaction_ms, snap.reaction.avg_reaction_ms)
                    {
                        ui.add_space(7.0 * sc);
                        ui.horizontal_wrapped(|ui| {
                            let delta_txt = snap
                                .reaction
                                .last_rpm_delta
                                .map(|d| format!("  ·  {d:+} rpm"))
                                .unwrap_or_default();
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}: {} ms  ·  {} {} ms (n={}){}",
                                    s.reaction_label,
                                    last_ms,
                                    s.reaction_avg,
                                    avg_ms,
                                    snap.reaction.sample_count,
                                    delta_txt
                                ))
                                .monospace()
                                .size(12.0 * sc)
                                .color(p.highlight_amber_text),
                            );
                            if !self.settings.use_static_offsets {
                                let target_lead = avg_ms.clamp(150, 750);
                                if (target_lead - self.settings.lead_time_ms).abs() > 5
                                    && ui
                                        .small_button(s.reaction_apply)
                                        .on_hover_text(s.reaction_apply_tip)
                                        .clicked()
                                {
                                    self.settings.lead_time_ms = target_lead;
                                    self.save_settings();
                                }
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text(s.reaction_clear_tip)
                                .clicked()
                            {
                                self.shared
                                    .clear_reaction_requested
                                    .store(true, Ordering::Release);
                            }
                        });
                    }
                }
            });

            ui.add_space(9.0 * sc);

            // Timing
            card_frame(p, p.border_subtle, self.settings.theme, sc).show(ui, |ui| {
                ui.horizontal(|ui| {
                    section_title(ui, s.timing_title, p.accent, p, sc);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let show_reset = if self.settings.use_static_offsets {
                            self.settings.static_timing_adjust_rpm != 0
                        } else {
                            self.settings.lead_time_ms != DEFAULT_LEAD_TIME_MS
                        };
                        if show_reset
                            && ui
                                .button(
                                    egui::RichText::new(s.default_btn)
                                        .size(12.0 * sc)
                                        .strong()
                                        .color(p.text_primary),
                                )
                                .on_hover_text(s.default_tooltip)
                                .clicked()
                        {
                            if self.settings.use_static_offsets {
                                self.settings.static_timing_adjust_rpm = 0;
                            } else {
                                self.settings.lead_time_ms = DEFAULT_LEAD_TIME_MS;
                            }
                            self.save_settings();
                        }
                    });
                });
                ui.add_space(7.0 * sc);

                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    changed |= mode_pill(
                        ui,
                        &mut self.settings.use_static_offsets,
                        false,
                        s.mode_predictive,
                        s.mode_predictive_tip,
                        p,
                        sc,
                    );
                    changed |= mode_pill(
                        ui,
                        &mut self.settings.use_static_offsets,
                        true,
                        s.mode_static,
                        s.mode_static_tip,
                        p,
                        sc,
                    );
                });

                ui.add_space(8.0 * sc);
                if self.settings.use_static_offsets {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(s.offset_adjust)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.text_primary),
                        )
                        .on_hover_text(s.offset_adjust_tip);
                        changed |= add_contrast_slider(
                            ui,
                            &mut self.settings.static_timing_adjust_rpm,
                            -250..=250,
                            " rpm",
                            p,
                        );
                    });
                    ui.add_space(2.0 * sc);
                    ui.label(
                        egui::RichText::new(s.base_offsets_hint)
                            .size(12.0 * sc)
                            .color(p.text_muted),
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(s.lead_time)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.text_primary),
                        )
                        .on_hover_text(s.lead_time_tip);
                        changed |= add_contrast_slider(
                            ui,
                            &mut self.settings.lead_time_ms,
                            150..=750,
                            " ms",
                            p,
                        );
                    });
                }

                ui.add_space(3.0 * sc);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(s.throttle_gate)
                            .size(12.5 * sc)
                            .strong()
                            .color(p.text_primary),
                    )
                    .on_hover_text(s.throttle_gate_tip);
                    changed |= add_contrast_slider(
                        ui,
                        &mut self.settings.throttle_threshold_percent,
                        40..=100,
                        " %",
                        p,
                    );
                });

                if changed {
                    self.save_settings();
                }
            });

            ui.add_space(9.0 * sc);

            // Overlay
            card_frame(p, p.border_subtle, self.settings.theme, sc).show(ui, |ui| {
                let mut changed = false;
                ui.horizontal(|ui| {
                    section_title(ui, s.overlay_title, p.highlight_amber, p, sc);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        changed |= ui
                            .checkbox(
                                &mut self.settings.overlay_enabled,
                                egui::RichText::new(s.overlay_enable)
                                    .size(12.5 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .changed();
                    });
                });

                if self.settings.overlay_enabled {
                    ui.add_space(6.0 * sc);
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .checkbox(
                                &mut self.settings.overlay_locked,
                                egui::RichText::new(s.overlay_lock)
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .on_hover_text(s.overlay_lock_tip)
                            .changed();
                        changed |= ui
                            .checkbox(
                                &mut self.settings.overlay_auto_hide,
                                egui::RichText::new(s.overlay_auto_hide)
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .changed();
                        let prev_btn = egui::Button::new(
                            egui::RichText::new(s.overlay_preview)
                                .size(12.0 * sc)
                                .strong()
                                .color(if self.overlay_preview {
                                    p.active_btn_fg
                                } else {
                                    p.text_primary
                                }),
                        )
                        .fill(if self.overlay_preview {
                            p.accent_bg
                        } else {
                            p.bg_widget
                        })
                        .stroke(egui::Stroke::new(
                            1.2_f32,
                            if self.overlay_preview {
                                p.accent
                            } else {
                                p.border_strong
                            },
                        ));
                        if ui.add(prev_btn).on_hover_text(s.overlay_preview_tip).clicked() {
                            self.overlay_preview = !self.overlay_preview;
                        }
                        if self.settings.overlay_pos.is_some()
                            && ui
                                .button(
                                    egui::RichText::new(s.reset_btn)
                                        .size(12.0 * sc)
                                        .strong()
                                        .color(p.text_primary),
                                )
                                .on_hover_text(s.overlay_reset_pos_tip)
                                .clicked()
                        {
                            self.settings.overlay_pos = None;
                            self.last_saved_overlay_rect = None;
                            changed = true;
                        }
                    });

                    ui.add_space(6.0 * sc);
                    let mut op_pct = (self.settings.overlay_opacity * 100.0).round() as i32;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(s.overlay_opacity)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.text_primary),
                        );
                        if add_contrast_slider(ui, &mut op_pct, 25..=100, " %", p) {
                            self.settings.overlay_opacity = op_pct as f32 / 100.0;
                            changed = true;
                        }
                    });
                    let mut ov_w = self.settings.overlay_size[0].round() as i32;
                    let mut ov_h = self.settings.overlay_size[1].round() as i32;
                    ui.columns(2, |cols| {
                        cols[0].horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(s.overlay_width)
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            if ui
                                .add(
                                    egui::DragValue::new(&mut ov_w)
                                        .speed(4.0)
                                        .range(160..=1000)
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                self.settings.overlay_size[0] = ov_w as f32;
                                changed = true;
                            }
                        });
                        cols[1].horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(s.overlay_height)
                                    .size(12.0 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            if ui
                                .add(
                                    egui::DragValue::new(&mut ov_h)
                                        .speed(1.0)
                                        .range(16..=100)
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                self.settings.overlay_size[1] = ov_h as f32;
                                changed = true;
                            }
                        });
                    });
                }

                if changed {
                    self.save_settings();
                }
            });

            ui.add_space(9.0 * sc);

            // Audio
            card_frame(p, p.border_subtle, self.settings.theme, sc).show(ui, |ui| {
                ui.horizontal(|ui| {
                    section_title(ui, s.audio_title, p.accent, p, sc);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .checkbox(
                                &mut self.settings.muted,
                                egui::RichText::new(s.mute)
                                    .size(12.5 * sc)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                });
                ui.add_space(7.0 * sc);

                let selected_label = self
                    .sounds
                    .iter()
                    .find(|snd| snd.id == self.settings.selected_sound_id)
                    .map(|snd| snd.display_name.clone())
                    .unwrap_or_else(|| "Studio Glass".into());

                ui.horizontal_wrapped(|ui| {
                    let combo_w = (ui.available_width() * 0.42).clamp(140.0 * sc, 220.0 * sc);
                    egui::ComboBox::from_id_salt("sound_picker")
                        .selected_text(
                            egui::RichText::new(selected_label)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.text_primary),
                        )
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            for sound in &self.sounds {
                                let label = if sound.is_built_in {
                                    sound.display_name.clone()
                                } else {
                                    format!("{} ({})", sound.display_name, s.custom_suffix)
                                };
                                if ui
                                    .selectable_value(
                                        &mut self.settings.selected_sound_id,
                                        sound.id.clone(),
                                        label,
                                    )
                                    .changed()
                                {
                                    self.save_settings();
                                }
                            }
                        });

                    if ui
                        .button(
                            egui::RichText::new(s.test_btn)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.text_primary),
                        )
                        .on_hover_text(s.test_tip)
                        .clicked()
                    {
                        self.play_test_beep(s);
                    }
                    let busy = self.pending_import.is_some() || self.pending_delete.is_some();
                    let import_label = if self.pending_import.is_some() {
                        s.notice_importing
                    } else {
                        s.add_btn
                    };
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                egui::RichText::new(import_label)
                                    .size(12.5 * sc)
                                    .strong()
                                    .color(if busy {
                                        p.text_disabled
                                    } else {
                                        p.text_primary
                                    }),
                            ),
                        )
                        .on_hover_text(s.add_tip)
                        .clicked()
                    {
                        self.import_sound(s);
                    }
                    let can_del = !busy && self.selected_sound_is_custom();
                    let del_armed = self
                        .confirm_delete_until
                        .is_some_and(|t| Instant::now() < t);
                    if !del_armed {
                        self.confirm_delete_until = None;
                    }
                    let del_btn = if del_armed {
                        egui::Button::new(
                            egui::RichText::new(s.confirm_btn)
                                .size(12.5 * sc)
                                .strong()
                                .color(p.error_fg),
                        )
                        .fill(p.error_bg)
                        .stroke(egui::Stroke::new(1.0_f32, p.highlight_red))
                    } else {
                        egui::Button::new(
                            egui::RichText::new(s.delete_btn)
                                .size(12.5 * sc)
                                .strong()
                                .color(if can_del {
                                    p.text_primary
                                } else {
                                    p.text_disabled
                                }),
                        )
                    };
                    if ui
                        .add_enabled(can_del, del_btn)
                        .on_hover_text(s.delete_tip)
                        .clicked()
                    {
                        if del_armed {
                            self.confirm_delete_until = None;
                            self.delete_selected_custom_sound(s);
                        } else {
                            self.confirm_delete_until =
                                Some(Instant::now() + Duration::from_secs(3));
                        }
                    }
                });

                ui.add_space(7.0 * sc);
                let mut vol_pct = (self.settings.volume * 100.0).round() as i32;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(s.volume)
                            .size(12.5 * sc)
                            .strong()
                            .color(p.text_primary),
                    );
                    if add_contrast_slider(ui, &mut vol_pct, 0..=100, " %", p) {
                        self.settings.volume = vol_pct as f32 / 100.0;
                        self.save_settings();
                    }
                });

                if let Some(notice) = &self.audio_notice {
                    let color = if notice.is_error {
                        p.error_fg
                    } else {
                        p.highlight_amber_text
                    };
                    ui.add_space(4.0 * sc);
                    ui.label(
                        egui::RichText::new(&notice.text)
                            .size(12.0 * sc)
                            .strong()
                            .color(color),
                    );
                }
            });
        });
    }

    fn render_cars_tab(
        &mut self,
        ui: &mut egui::Ui,
        snap: &TelemetrySnapshot,
        s: Strings,
        p: ThemePalette,
    ) {
        let sc = self.ui_scale;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(s.cars_hint)
                    .size(12.5 * sc)
                    .strong()
                    .color(p.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_overrides = !self.overrides.is_empty();
                let reset_armed = self
                    .confirm_reset_all_until
                    .is_some_and(|t| Instant::now() < t);
                if !reset_armed {
                    self.confirm_reset_all_until = None;
                }
                let reset_btn = if reset_armed {
                    egui::Button::new(
                        egui::RichText::new(s.confirm_btn)
                            .size(12.0 * sc)
                            .strong()
                            .color(p.error_fg),
                    )
                    .fill(p.error_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.highlight_red))
                } else {
                    egui::Button::new(
                        egui::RichText::new(s.reset_all)
                            .size(12.0 * sc)
                            .strong()
                            .color(if has_overrides {
                                p.text_primary
                            } else {
                                p.text_disabled
                            }),
                    )
                };
                if ui
                    .add_enabled(has_overrides, reset_btn)
                    .on_hover_text(s.reset_all_tip)
                    .clicked()
                {
                    if reset_armed {
                        self.confirm_reset_all_until = None;
                        self.overrides.clear();
                        self.save_overrides();
                    } else {
                        self.confirm_reset_all_until =
                            Some(Instant::now() + Duration::from_secs(3));
                    }
                }
            });
        });
        ui.add_space(6.0 * sc);

        let active_id = snap.detected_car_id.to_ascii_lowercase();
        let mut changed = false;
        let cars = self.classifier.cars_arc();

        card_frame(p, p.border_subtle, self.settings.theme, sc).show(ui, |ui| {
            let row_h = 30.0 * sc;
            let check_w = 26.0 * sc;
            let rpm_w = 62.0 * sc;
            let lead_w = 64.0 * sc;
            let reset_w = 54.0 * sc;
            let gap = 6.0 * sc;
            let row_pad_x = 6.0 * sc;
            let fixed_w = check_w + rpm_w * 2.0 + lead_w + reset_w + gap * 5.0 + row_pad_x * 2.0;
            let avail_w = ui.available_width();
            let car_w = (avail_w - fixed_w).max(175.0 * sc);

            egui::ScrollArea::both()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(row_pad_x);
                        ui.spacing_mut().item_spacing.x = gap;
                        header_cell(ui, check_w, s.col_on, 12.0 * sc, p);
                        header_cell(ui, car_w, s.col_car, 12.0 * sc, p);
                        header_cell(ui, rpm_w, s.col_std_rpm, 12.0 * sc, p);
                        header_cell(ui, rpm_w, s.col_lm_rpm, 12.0 * sc, p);
                        header_cell(ui, lead_w, s.col_lead, 12.0 * sc, p);
                        ui.add_sized([reset_w, 20.0 * sc], egui::Label::new(""));
                    });
                    ui.add_space(4.0 * sc);

                    for (idx, car) in cars.iter().enumerate() {
                        let key = car.id.to_ascii_lowercase();
                        let is_active = !active_id.is_empty() && key == active_id;
                        let entry = self.overrides.entry(key.clone()).or_default();
                        let is_modified = !entry.enabled
                            || entry.standard_rpm.is_some()
                            || entry.le_mans_rpm.is_some()
                            || entry.lead_time_offset_ms != 0;

                        let stripe_bg = if is_active {
                            egui::Color32::from_rgba_unmultiplied(
                                p.accent.r(),
                                p.accent.g(),
                                p.accent.b(),
                                if p.is_light { 34 } else { 52 },
                            )
                        } else if idx % 2 == 1 {
                            egui::Color32::from_rgba_unmultiplied(
                                p.bg_widget.r(),
                                p.bg_widget.g(),
                                p.bg_widget.b(),
                                if p.is_light { 135 } else { 110 },
                            )
                        } else {
                            egui::Color32::TRANSPARENT
                        };

                        let mut reset_clicked = false;
                        let row_resp = egui::Frame::NONE
                            .fill(stripe_bg)
                            .corner_radius(6.0 * sc)
                            .inner_margin(egui::Margin::symmetric(
                                scaled_i8(row_pad_x),
                                scaled_i8(3.0 * sc),
                            ))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;

                                    ui.allocate_ui_with_layout(
                                        egui::vec2(check_w, row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(check_w);
                                            changed |=
                                                ui.checkbox(&mut entry.enabled, "").changed();
                                        },
                                    );

                                    ui.allocate_ui_with_layout(
                                        egui::vec2(car_w, row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(car_w);
                                            self.logo_cache.draw(ui, &car.id, 22.0 * sc);
                                            let name_color = if is_active {
                                                p.accent_bright
                                            } else if !entry.enabled {
                                                p.text_disabled
                                            } else if is_modified {
                                                p.highlight_amber_text
                                            } else {
                                                p.text_primary
                                            };
                                            let name_resp = ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(&car.display_name)
                                                        .size(12.0 * sc)
                                                        .strong()
                                                        .color(name_color),
                                                )
                                                .truncate(),
                                            );
                                            if is_active {
                                                name_resp.on_hover_text(s.active_car_tip);
                                            }
                                        },
                                    );

                                    let mut std_rpm =
                                        entry.standard_rpm.unwrap_or(car.standard_rpm);
                                    let std_resp = ui
                                        .add_sized(
                                            [rpm_w, row_h - 6.0 * sc],
                                            egui::DragValue::new(&mut std_rpm)
                                                .speed(10.0)
                                                .range(5000..=10000),
                                        )
                                        .on_hover_text(format!(
                                            "{}: {}",
                                            s.base_std_tip, car.standard_rpm
                                        ));
                                    if std_resp.changed() {
                                        entry.standard_rpm = if std_rpm == car.standard_rpm {
                                            None
                                        } else {
                                            Some(std_rpm)
                                        };
                                        changed = true;
                                    }

                                    let mut lm_rpm = entry.le_mans_rpm.unwrap_or(car.le_mans_rpm);
                                    let lm_resp = ui
                                        .add_sized(
                                            [rpm_w, row_h - 6.0 * sc],
                                            egui::DragValue::new(&mut lm_rpm)
                                                .speed(10.0)
                                                .range(5000..=10000),
                                        )
                                        .on_hover_text(format!(
                                            "{}: {}",
                                            s.base_lm_tip, car.le_mans_rpm
                                        ));
                                    if lm_resp.changed() {
                                        entry.le_mans_rpm = if lm_rpm == car.le_mans_rpm {
                                            None
                                        } else {
                                            Some(lm_rpm)
                                        };
                                        changed = true;
                                    }

                                    if ui
                                        .add_sized(
                                            [lead_w, row_h - 6.0 * sc],
                                            egui::DragValue::new(&mut entry.lead_time_offset_ms)
                                                .speed(5.0)
                                                .range(-250..=250),
                                        )
                                        .on_hover_text(s.lead_offset_tip)
                                        .changed()
                                    {
                                        changed = true;
                                    }

                                    if ui
                                        .add_enabled_ui(is_modified, |ui| {
                                            ui.add_sized(
                                                [reset_w, row_h - 6.0 * sc],
                                                egui::Button::new(
                                                    egui::RichText::new(s.reset_btn)
                                                        .size(12.0 * sc)
                                                        .strong()
                                                        .color(if is_modified {
                                                            p.text_primary
                                                        } else {
                                                            p.text_disabled
                                                        }),
                                                ),
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        reset_clicked = true;
                                    }
                                });
                            });

                        if is_active {
                            let rr = row_resp.response.rect;
                            let bar = egui::Rect::from_min_max(
                                egui::pos2(rr.left(), rr.top() + 4.0 * sc),
                                egui::pos2(rr.left() + 3.0 * sc, rr.bottom() - 4.0 * sc),
                            );
                            ui.painter().rect_filled(bar, 1.5 * sc, p.highlight_amber);
                        }

                        if reset_clicked {
                            self.overrides.remove(&key);
                            changed = true;
                        }
                    }
                });
        });

        if changed {
            self.overrides.retain(|_, v| {
                !v.enabled
                    || v.standard_rpm.is_some()
                    || v.le_mans_rpm.is_some()
                    || v.lead_time_offset_ms != 0
            });
            self.save_overrides();
        }
    }
}

/// Subtle corner gradient drawn as a 5-vertex egui mesh.
fn draw_background_gradient(painter: &egui::Painter, rect: egui::Rect, p: ThemePalette) {
    let blend = |overlay: egui::Color32| -> egui::Color32 {
        let a = overlay.a() as f32 / 255.0;
        let inv = 1.0 - a;
        egui::Color32::from_rgb(
            (p.bg_canvas.r() as f32 * inv + overlay.r() as f32 * a).round() as u8,
            (p.bg_canvas.g() as f32 * inv + overlay.g() as f32 * a).round() as u8,
            (p.bg_canvas.b() as f32 * inv + overlay.b() as f32 * a).round() as u8,
        )
    };

    let tl = blend(p.grad_blue);
    let tr = p.bg_canvas;
    let br = blend(p.grad_orange);
    let bl = blend(egui::Color32::from_rgba_unmultiplied(
        p.grad_blue.r(),
        p.grad_blue.g(),
        p.grad_blue.b(),
        p.grad_blue.a() / 2,
    ));
    let center = p.bg_canvas;

    let mut mesh = egui::Mesh::default();
    let uv = egui::Pos2::ZERO;
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_top(),
        uv,
        color: tl,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_top(),
        uv,
        color: tr,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv,
        color: br,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv,
        color: bl,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv,
        color: center,
    });
    mesh.indices
        .extend_from_slice(&[0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4]);
    painter.add(egui::Shape::mesh(mesh));
}

/// Load Windows Segoe UI Semibold & Consolas Bold at runtime, falling back to egui defaults.
fn install_system_bold_fonts(ctx: &egui::Context) {
    let win_dir = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts_dir = win_dir.join("Fonts");

    let mut fonts = egui::FontDefinitions::default();
    let mut loaded_any = false;

    for (name, candidates, family) in [
        (
            "ui_bold",
            ["seguisb.ttf", "segoeuib.ttf"],
            egui::FontFamily::Proportional,
        ),
        (
            "mono_bold",
            ["consolab.ttf", "consola.ttf"],
            egui::FontFamily::Monospace,
        ),
    ] {
        for file in candidates {
            let path = fonts_dir.join(file);
            if let Ok(bytes) = std::fs::read(&path) {
                fonts.font_data.insert(
                    name.to_owned(),
                    Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, name.to_owned());
                loaded_any = true;
                break;
            }
        }
    }

    if loaded_any {
        ctx.set_fonts(fonts);
    }
}

/// Slider wrapper with higher track and handle contrast.
fn add_contrast_slider(
    ui: &mut egui::Ui,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    suffix: &str,
    p: ThemePalette,
) -> bool {
    ui.scope(|ui| {
        let vis = ui.visuals_mut();
        vis.slider_trailing_fill = true;
        vis.selection.bg_fill = p.accent;
        vis.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
        vis.widgets.inactive.bg_fill = p.slider_track;
        vis.widgets.inactive.weak_bg_fill = p.slider_track;
        vis.widgets.inactive.bg_stroke = egui::Stroke::new(1.2_f32, p.slider_track_border);
        vis.widgets.inactive.fg_stroke = egui::Stroke::new(1.8_f32, p.slider_handle_stroke);
        vis.widgets.hovered.bg_fill = p.bg_widget_hover;
        vis.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, p.accent);
        vis.widgets.hovered.fg_stroke = egui::Stroke::new(2.0_f32, p.accent);
        vis.widgets.active.bg_fill = p.accent;
        vis.widgets.active.bg_stroke = egui::Stroke::new(1.6_f32, p.accent);
        vis.widgets.active.fg_stroke = egui::Stroke::new(2.0_f32, p.slider_handle_fill);
        vis.override_text_color = Some(p.text_primary);

        ui.add(egui::Slider::new(value, range).suffix(suffix))
            .changed()
    })
    .inner
}

/// Toggle pill button with readable foreground color on the active accent fill.
fn mode_pill(
    ui: &mut egui::Ui,
    current: &mut bool,
    value: bool,
    label: &str,
    tooltip: &str,
    p: ThemePalette,
    sc: f32,
) -> bool {
    let selected = *current == value;
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(12.5 * sc)
            .strong()
            .color(if selected {
                p.active_btn_fg
            } else {
                p.text_primary
            }),
    )
    .fill(if selected { p.accent_bg } else { p.bg_widget })
    .stroke(egui::Stroke::new(
        1.2_f32,
        if selected { p.accent } else { p.border_strong },
    ))
    .corner_radius(6.0 * sc);

    if ui.add(btn).on_hover_text(tooltip).clicked() && !selected {
        *current = value;
        true
    } else {
        false
    }
}

fn header_cell(ui: &mut egui::Ui, width: f32, text: &str, size: f32, p: ThemePalette) {
    ui.add_sized(
        [width, 20.0],
        egui::Label::new(
            egui::RichText::new(text)
                .strong()
                .size(size)
                .color(p.text_secondary),
        ),
    );
}

fn section_title(
    ui: &mut egui::Ui,
    label: &str,
    accent: egui::Color32,
    p: ThemePalette,
    sc: f32,
) {
    let (pill_rect, _) =
        ui.allocate_exact_size(egui::vec2(4.0 * sc, 15.0 * sc), egui::Sense::hover());
    ui.painter().rect_filled(pill_rect, 2.0 * sc, accent);
    ui.label(
        egui::RichText::new(label)
            .strong()
            .size(13.5 * sc)
            .color(p.text_primary),
    );
}

fn tab_button(
    ui: &mut egui::Ui,
    active: &mut ActiveTab,
    value: ActiveTab,
    label: &str,
    p: ThemePalette,
    sc: f32,
) {
    let selected = *active == value;
    let text = egui::RichText::new(label)
        .size(12.5 * sc)
        .strong()
        .color(if selected {
            p.active_btn_fg
        } else {
            p.text_primary
        });
    let btn = egui::Button::new(text)
        .fill(if selected { p.accent_bg } else { p.bg_surface })
        .stroke(egui::Stroke::new(
            1.2_f32,
            if selected { p.accent } else { p.border_strong },
        ))
        .corner_radius(6.0 * sc);
    if ui.add(btn).clicked() {
        *active = value;
    }
}

/// 9-LED shift-light strip above the RPM bar.
fn draw_shift_leds(
    ui: &mut egui::Ui,
    current_rpm: f64,
    target_rpm: f64,
    flashing: bool,
    p: ThemePalette,
    sc: f32,
) {
    const COUNT: usize = 9;
    let width = ui.available_width();
    let height = 10.5 * sc;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();

    let gap = 5.0 * sc;
    let led_w = ((rect.width() - gap * (COUNT as f32 - 1.0)) / COUNT as f32).max(4.0);
    let rpm_ratio = if target_rpm > 0.0 {
        (current_rpm / target_rpm).clamp(0.0, 1.05) as f32
    } else {
        0.0
    };

    for i in 0..COUNT {
        let x = rect.left() + i as f32 * (led_w + gap);
        let led_rect =
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(led_w, height));
        let threshold = 0.72 + (i as f32 / (COUNT as f32 - 1.0)) * 0.28;
        let base_color = match i {
            0..=2 => p.led_blue,
            3..=4 => p.led_cyan,
            5..=7 => p.led_amber,
            _ => p.led_red,
        };
        let is_lit = flashing || (target_rpm > 0.0 && rpm_ratio >= threshold);
        let fill = if flashing {
            p.highlight_amber
        } else if is_lit {
            base_color
        } else {
            p.led_off
        };
        painter.rect_filled(led_rect, 3.0 * sc, fill);
        painter.rect_stroke(
            led_rect,
            3.0 * sc,
            egui::Stroke::new(1.0_f32, if is_lit { fill } else { p.led_off_border }),
            egui::StrokeKind::Inside,
        );
    }
}

fn draw_rpm_bar(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    flashing: bool,
    tooltip: &str,
    p: ThemePalette,
    sc: f32,
) {
    let width = ui.available_width();
    let height = 20.0 * sc;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, 6.0 * sc, p.bg_well);
    painter.rect_stroke(
        rect,
        6.0 * sc,
        egui::Stroke::new(1.2_f32, p.border_strong),
        egui::StrokeKind::Inside,
    );

    if snap.target_rpm > 0.0 {
        let scale_max = snap.target_rpm * 1.05;
        let fill_frac = (snap.current_rpm / scale_max).clamp(0.0, 1.0) as f32;
        let target_frac = (snap.target_rpm / scale_max).clamp(0.0, 1.0) as f32;
        let trigger_frac = if snap.trigger_rpm > 0.0 {
            (snap.trigger_rpm / scale_max).clamp(0.0, 1.0) as f32
        } else {
            target_frac
        };

        let bar_color = if flashing {
            p.highlight_amber
        } else if snap.current_rpm >= snap.target_rpm {
            p.highlight_red
        } else if snap.trigger_rpm > 0.0 && snap.current_rpm >= snap.trigger_rpm {
            p.highlight_amber
        } else {
            p.accent
        };

        if fill_frac > 0.0 {
            let fill_rect = egui::Rect::from_min_max(
                rect.min + egui::vec2(1.0, 1.0),
                egui::pos2(
                    rect.left() + (rect.width() * fill_frac).max(2.0) - 1.0,
                    rect.bottom() - 1.0,
                ),
            );
            painter.rect_filled(fill_rect, 5.0 * sc, bar_color);
        }

        if snap.trigger_rpm > 0.0 && snap.trigger_rpm < snap.target_rpm {
            let tx = rect.left() + rect.width() * trigger_frac;
            painter.line_segment(
                [
                    egui::pos2(tx, rect.top() - 1.0),
                    egui::pos2(tx, rect.bottom() + 1.0),
                ],
                egui::Stroke::new(2.2_f32, p.highlight_amber),
            );
        }

        let opt_x = rect.left() + rect.width() * target_frac;
        painter.line_segment(
            [
                egui::pos2(opt_x, rect.top() + 1.0),
                egui::pos2(opt_x, rect.bottom() - 1.0),
            ],
            egui::Stroke::new(1.8_f32, p.highlight_red),
        );
    }

    if flashing {
        painter.rect_filled(
            rect,
            6.0 * sc,
            egui::Color32::from_rgba_unmultiplied(
                p.highlight_amber.r(),
                p.highlight_amber.g(),
                p.highlight_amber.b(),
                76,
            ),
        );
    }

    resp.on_hover_text(tooltip);
}

fn draw_throttle_bar(
    ui: &mut egui::Ui,
    label: &str,
    throttle_pct: f32,
    gate_pct: f32,
    p: ThemePalette,
    sc: f32,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(12.0 * sc)
                .strong()
                .color(p.text_secondary),
        );

        let bar_width = (ui.available_width() - 52.0 * sc).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(bar_width, 10.0 * sc), egui::Sense::hover());
        let painter = ui.painter();

        painter.rect_filled(rect, 5.0 * sc, p.bg_well);
        painter.rect_stroke(
            rect,
            5.0 * sc,
            egui::Stroke::new(1.0_f32, p.border_strong),
            egui::StrokeKind::Inside,
        );
        let frac = (throttle_pct / 100.0).clamp(0.0, 1.0);
        let active = throttle_pct >= gate_pct;
        let fill_color = if active { p.accent } else { p.border_strong };
        if frac > 0.0 {
            let fill_rect = egui::Rect::from_min_max(
                rect.min + egui::vec2(1.0, 1.0),
                egui::pos2(
                    (rect.left() + rect.width() * frac - 1.0).max(rect.left() + 2.0),
                    rect.bottom() - 1.0,
                ),
            );
            painter.rect_filled(fill_rect, 4.0 * sc, fill_color);
        }

        let gx = rect.left() + rect.width() * (gate_pct / 100.0).clamp(0.0, 1.0);
        painter.line_segment(
            [
                egui::pos2(gx, rect.top() - 2.0),
                egui::pos2(gx, rect.bottom() + 2.0),
            ],
            egui::Stroke::new(2.0_f32, p.highlight_amber),
        );

        resp.on_hover_text(format!("{:.0}% / {:.0}%", throttle_pct, gate_pct));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:>3.0}%", throttle_pct))
                    .monospace()
                    .size(12.0 * sc)
                    .strong()
                    .color(if active {
                        p.accent_bright
                    } else {
                        p.text_secondary
                    }),
            );
        });
    });
}

fn card_frame(p: ThemePalette, border: egui::Color32, theme: ThemeMode, sc: f32) -> egui::Frame {
    let shadow = if matches!(theme, ThemeMode::Oled) {
        egui::epaint::Shadow::NONE
    } else {
        egui::epaint::Shadow {
            offset: [0, 2],
            blur: 5,
            spread: 0,
            color: p.shadow_tint,
        }
    };
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(egui::Stroke::new(1.2_f32, border))
        .corner_radius(10.0 * sc)
        .inner_margin(12.0 * sc)
        .shadow(shadow)
}

fn metric(ui: &mut egui::Ui, label: &str, value: String, p: ThemePalette, sc: f32) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(12.0 * sc)
                .strong()
                .color(p.text_muted),
        );
        ui.label(
            egui::RichText::new(value)
                .monospace()
                .size(15.0 * sc)
                .strong()
                .color(p.text_primary),
        );
    });
}

fn short_status_label(snap: &TelemetrySnapshot, s: Strings) -> String {
    match snap.connection_state {
        ConnectionState::WaitingForGame => s.status_waiting.to_string(),
        ConnectionState::PluginMissingOrDisabled => s.status_plugin_missing.to_string(),
        ConnectionState::Connected => match snap.status_kind {
            StatusKind::WaitingForGame => s.status_waiting.to_string(),
            StatusKind::PluginMissing => s.status_plugin_missing.to_string(),
            StatusKind::WaitingPlayerCar => s.status_waiting_car.to_string(),
            StatusKind::Muted => s.status_muted.to_string(),
            StatusKind::ReplayOrMenu => s.status_replay_menu.to_string(),
            StatusKind::Phase(ph) => ph.label().to_string(),
            StatusKind::InPits => s.status_in_pits.to_string(),
            StatusKind::PitLimiter => s.status_pit_limiter.to_string(),
            StatusKind::NonGt3 => s.status_non_gt3.to_string(),
            StatusKind::DisabledForCar => s.status_disabled_car.to_string(),
            StatusKind::LowThrottle => s.status_low_throttle.to_string(),
            StatusKind::Stabilizing => s.status_stabilizing.to_string(),
            StatusKind::SixthGear => s.status_gear_6.to_string(),
            StatusKind::NeutralOrReverse => s.status_neutral_reverse.to_string(),
            StatusKind::NotDriving => s.status_not_driving.to_string(),
            StatusKind::Active => s.status_active.to_string(),
            StatusKind::Connected => s.status_connected.to_string(),
        },
    }
}

fn status_colors(snap: &TelemetrySnapshot, p: ThemePalette) -> (egui::Color32, egui::Color32) {
    match snap.connection_state {
        ConnectionState::WaitingForGame => (p.bg_widget, p.text_primary),
        ConnectionState::PluginMissingOrDisabled => (p.status_warn_bg, p.status_warn_fg),
        ConnectionState::Connected if snap.is_armed => (p.status_armed_bg, p.highlight_green),
        ConnectionState::Connected => (p.accent_dim, p.accent_bright),
    }
}

fn scaled_i8(v: f32) -> i8 {
    v.round().clamp(0.0, i8::MAX as f32) as i8
}

fn apply_scaled_style(ctx: &egui::Context, sc: f32) {
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0 * sc, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.0 * sc, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.5 * sc, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.5 * sc, FontFamily::Monospace),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(18.0 * sc, FontFamily::Proportional),
        );
        style.spacing.item_spacing = egui::vec2(8.0 * sc, 5.5 * sc);
        style.spacing.button_padding = egui::vec2(8.0 * sc, 4.0 * sc);
        style.spacing.interact_size = egui::vec2(40.0 * sc, 22.0 * sc);
        style.spacing.slider_width = 165.0 * sc;
    });
}

fn open_url(url: &str) {
    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

pub fn spawn_audio_thread(
    custom_dir: PathBuf,
    cmd_rx: Receiver<AudioCommand>,
    shared: Arc<SharedState>,
) -> (Vec<SoundEntry>, bool, std::thread::JoinHandle<()>) {
    let (init_tx, init_rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let mut engine = AudioEngine::new(custom_dir, true);
        let _ = init_tx.send((engine.list_sounds(), engine.has_device()));

        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                AudioCommand::Play(id, vol) => {
                    engine.play(&id, vol);
                    shared
                        .audio_available
                        .store(engine.has_device(), Ordering::Release);
                }
                AudioCommand::Import(path, reply) => {
                    let res = engine
                        .import_custom_sound(&path)
                        .map(|_| engine.list_sounds());
                    let _ = reply.send(res);
                }
                AudioCommand::Delete(id, reply) => {
                    engine.delete_custom_sound(&id);
                    let _ = reply.send(engine.list_sounds());
                }
            }
        }
    });

    let (sounds, has_device) = init_rx.recv().unwrap_or_default();
    (sounds, has_device, handle)
}
