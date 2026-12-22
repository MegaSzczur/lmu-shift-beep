#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod brand_badges;
mod cars;
mod config;
mod i18n;
mod predictor;
mod rf2_data;
mod telemetry;
mod theme;

use app::{spawn_audio_thread, LmuShiftBeepApp};
use cars::CarClassifier;
use config::ConfigStore;
use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use telemetry::{spawn_telemetry_thread, SharedState, TelemetrySnapshot};

fn main() -> eframe::Result<()> {
    let store = ConfigStore::default_store();
    let _ = store.ensure_dirs();
    let settings = store.load_settings();
    let overrides = store.load_car_overrides();
    let classifier = CarClassifier::load_embedded();

    let shared = Arc::new(SharedState {
        settings: Mutex::new(settings),
        overrides: Mutex::new(overrides),
        config_version: AtomicU64::new(0),
        clear_reaction_requested: AtomicBool::new(false),
        audio_available: AtomicBool::new(false),
        snapshot: Mutex::new(TelemetrySnapshot::default()),
        running: AtomicBool::new(true),
    });

    let (audio_tx, audio_rx) = std::sync::mpsc::channel();
    let (initial_sounds, audio_available, audio_handle) = spawn_audio_thread(
        store.custom_sounds_dir.clone(),
        audio_rx,
        Arc::clone(&shared),
    );
    shared
        .audio_available
        .store(audio_available, Ordering::Release);

    let telem_handle =
        spawn_telemetry_thread(Arc::clone(&shared), classifier.clone(), audio_tx.clone());

    let icon_rgba = include_bytes!("../assets/icon_64.rgba").to_vec();
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("LMU GT3 Optimal Shift Beep")
            .with_inner_size([600.0, 740.0])
            .with_min_inner_size([560.0, 640.0])
            .with_icon(egui::IconData {
                rgba: icon_rgba,
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };

    let shared_for_app = Arc::clone(&shared);
    let result = eframe::run_native(
        "LMU GT3 Optimal Shift Beep",
        options,
        Box::new(move |cc| {
            Ok(Box::new(LmuShiftBeepApp::new(
                cc,
                store,
                classifier,
                shared_for_app,
                audio_tx,
                initial_sounds,
            )))
        }),
    );

    shared.running.store(false, Ordering::Relaxed);
    let _ = telem_handle.join();
    let _ = audio_handle.join();
    result
}
