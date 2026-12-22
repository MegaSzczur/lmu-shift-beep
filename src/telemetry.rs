use crate::app::AudioCommand;
use crate::cars::{CarClassifier, GearingType};
use crate::config::{AppSettings, CarOverride};
use crate::predictor::{BlockReason, ReactionStats, ShiftPredictor, ShiftPredictorOptions};
use crate::rf2_data::{
    decode_c_string, RF2Control, RF2GamePhase, RF2Scoring, RF2ScoringInfo, RF2Telemetry,
    RF2VehicleScoring, RF2VehicleTelemetry, MAX_MAPPED_VEHICLES, SCORING_MAP_NAME,
    TELEMETRY_MAP_NAME,
};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::atomic::{fence, AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
};

const STALE_VERSION_CHECK_AFTER: Duration = Duration::from_secs(3);
const PROCESS_POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    WaitingForGame,
    PluginMissingOrDisabled,
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusKind {
    #[default]
    WaitingForGame,
    PluginMissing,
    WaitingPlayerCar,
    Muted,
    ReplayOrMenu,
    Phase(RF2GamePhase),
    InPits,
    PitLimiter,
    NonGt3,
    DisabledForCar,
    LowThrottle,
    Stabilizing,
    SixthGear,
    NeutralOrReverse,
    NotDriving,
    Active,
    Connected,
}

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub connection_state: ConnectionState,
    pub status_kind: StatusKind,
    pub vehicle_name: String,
    pub detected_car_id: String,
    pub detected_car_name: String,
    pub track_name: String,
    pub gearing: GearingType,
    pub gear: i32,
    pub current_rpm: f64,
    pub target_rpm: f64,
    pub trigger_rpm: f64,
    pub smoothed_rpm_per_sec: f64,
    pub lead_rpm: f64,
    pub throttle_percent: f64,
    pub is_player_driving: bool,
    pub is_armed: bool,
    pub last_beep_seq: u64,
    pub reaction: ReactionStats,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            connection_state: ConnectionState::WaitingForGame,
            status_kind: StatusKind::WaitingForGame,
            vehicle_name: String::new(),
            detected_car_id: String::new(),
            detected_car_name: String::new(),
            track_name: String::new(),
            gearing: GearingType::Standard,
            gear: 0,
            current_rpm: 0.0,
            target_rpm: 0.0,
            trigger_rpm: 0.0,
            smoothed_rpm_per_sec: 0.0,
            lead_rpm: 0.0,
            throttle_percent: 0.0,
            is_player_driving: false,
            is_armed: false,
            last_beep_seq: 0,
            reaction: ReactionStats::default(),
        }
    }
}

pub struct RawFrame {
    pub vehicle_name: String,
    pub track_name: String,
    pub gear: i32,
    pub engine_rpm: f64,
    pub engine_max_rpm: f64,
    pub throttle: f64,
    pub is_in_pits: bool,
    pub speed_limiter_on: bool,
    pub in_realtime: bool,
    pub game_phase: RF2GamePhase,
    pub control: RF2Control,
}

impl RawFrame {
    pub fn is_player_driving(&self) -> bool {
        self.in_realtime
            && self.control == RF2Control::Player
            && self.game_phase.is_active_driving()
    }
}

struct MappedRegion {
    handle: HANDLE,
    view: *const u8,
}

unsafe impl Send for MappedRegion {}

impl MappedRegion {
    fn open(name: &str) -> Option<Self> {
        let wide: Vec<u16> = OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr());
            if handle.is_null() {
                return None;
            }
            let addr = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
            if addr.Value.is_null() {
                CloseHandle(handle);
                return None;
            }
            Some(Self {
                handle,
                view: addr.Value as *const u8,
            })
        }
    }

    #[inline]
    unsafe fn read_versions(&self) -> (u32, u32) {
        let begin = ptr::read_volatile(self.view as *const u32);
        let end = ptr::read_volatile(self.view.add(4) as *const u32);
        (begin, end)
    }

    /// Reads only `RF2ScoringInfo` and the player's `RF2VehicleScoring` record directly
    /// from shared memory without copying the full ~100 KB vehicle array onto the stack.
    unsafe fn read_player_scoring(&self) -> Option<(u32, RF2ScoringInfo, RF2VehicleScoring)> {
        let base = self.view as *const RF2Scoring;
        for _ in 0..4 {
            let (begin1, end1) = self.read_versions();
            if begin1 != end1 {
                continue;
            }
            fence(Ordering::Acquire);

            let info = ptr::read_unaligned(ptr::addr_of!((*base).mScoringInfo));
            let s_count = (info.mNumVehicles.max(0) as usize).min(MAX_MAPPED_VEHICLES);
            let vehicles_ptr = ptr::addr_of!((*base).mVehicles) as *const RF2VehicleScoring;

            let mut found = None;
            for i in 0..s_count {
                let v_ptr = vehicles_ptr.add(i);
                let is_player = ptr::read_unaligned(ptr::addr_of!((*v_ptr).mIsPlayer));
                if is_player == 1 {
                    found = Some(ptr::read_unaligned(v_ptr));
                    break;
                }
            }

            fence(Ordering::Acquire);
            let (begin2, end2) = self.read_versions();
            if begin1 == begin2 && end1 == end2 {
                return found.map(|ps| (begin2, info, ps));
            }
        }
        None
    }

    /// Reads only the matching player's `RF2VehicleTelemetry` record (~2.6 KB) directly
    /// from shared memory instead of copying the entire ~340 KB `RF2Telemetry` struct.
    unsafe fn read_player_telemetry(&self, player_id: i32) -> Option<(u32, RF2VehicleTelemetry)> {
        let base = self.view as *const RF2Telemetry;
        for _ in 0..4 {
            let (begin1, end1) = self.read_versions();
            if begin1 != end1 {
                continue;
            }
            fence(Ordering::Acquire);

            let raw_count = ptr::read_unaligned(ptr::addr_of!((*base).mNumVehicles));
            let t_count = (raw_count.max(0) as usize).min(MAX_MAPPED_VEHICLES);
            let vehicles_ptr = ptr::addr_of!((*base).mVehicles) as *const RF2VehicleTelemetry;

            let mut found = None;
            for i in 0..t_count {
                let v_ptr = vehicles_ptr.add(i);
                let m_id = ptr::read_unaligned(ptr::addr_of!((*v_ptr).mID));
                if m_id == player_id {
                    found = Some(ptr::read_unaligned(v_ptr));
                    break;
                }
            }

            fence(Ordering::Acquire);
            let (begin2, end2) = self.read_versions();
            if begin1 == begin2 && end1 == end2 {
                return found.map(|pt| (begin2, pt));
            }
        }
        None
    }
}

impl Drop for MappedRegion {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.view as *mut core::ffi::c_void,
            });
            CloseHandle(self.handle);
        }
    }
}

pub struct SmmpReader {
    telemetry: Option<MappedRegion>,
    scoring: Option<MappedRegion>,
    pub state: ConnectionState,
    last_versions: Option<(u32, u32)>,
    last_version_change: Instant,
    last_process_check: Instant,
}

impl SmmpReader {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            telemetry: None,
            scoring: None,
            state: ConnectionState::WaitingForGame,
            last_versions: None,
            last_version_change: now,
            last_process_check: now - PROCESS_POLL_INTERVAL,
        }
    }

    fn close_mappings(&mut self) {
        self.telemetry = None;
        self.scoring = None;
        self.last_versions = None;
        self.state = ConnectionState::WaitingForGame;
    }

    fn ensure_open(&mut self) -> bool {
        if self.telemetry.is_some() && self.scoring.is_some() {
            return true;
        }
        let telem = MappedRegion::open(TELEMETRY_MAP_NAME);
        let score = MappedRegion::open(SCORING_MAP_NAME);
        if let (Some(t), Some(s)) = (telem, score) {
            self.telemetry = Some(t);
            self.scoring = Some(s);
            self.last_versions = None;
            self.last_version_change = Instant::now();
            self.state = ConnectionState::Connected;
            true
        } else {
            self.telemetry = None;
            self.scoring = None;
            self.state = if is_process_running("Le Mans Ultimate.exe") {
                ConnectionState::PluginMissingOrDisabled
            } else {
                ConnectionState::WaitingForGame
            };
            false
        }
    }

    fn check_stale_game_exit(&mut self, versions: (u32, u32)) -> bool {
        let now = Instant::now();
        if self.last_versions != Some(versions) {
            self.last_versions = Some(versions);
            self.last_version_change = now;
            return false;
        }
        if now.duration_since(self.last_version_change) < STALE_VERSION_CHECK_AFTER {
            return false;
        }
        if now.duration_since(self.last_process_check) < PROCESS_POLL_INTERVAL {
            return false;
        }
        self.last_process_check = now;
        if !is_process_running("Le Mans Ultimate.exe") {
            self.close_mappings();
            return true;
        }
        false
    }

    pub fn try_read(&mut self) -> Option<RawFrame> {
        if !self.ensure_open() {
            return None;
        }

        let scoring_ref = self.scoring.as_ref()?;
        let telem_ref = self.telemetry.as_ref()?;

        let (sv, tv) = unsafe { (scoring_ref.read_versions().0, telem_ref.read_versions().0) };
        if self.check_stale_game_exit((sv, tv)) {
            return None;
        }

        let (_, info, ps) = unsafe { self.scoring.as_ref()?.read_player_scoring()? };
        let player_id = ps.mID;
        let (_, pt) = unsafe { self.telemetry.as_ref()?.read_player_telemetry(player_id)? };

        let mut vehicle_name = decode_c_string(&pt.mVehicleName);
        if vehicle_name.is_empty() {
            vehicle_name = decode_c_string(&ps.mVehicleName);
        }
        let mut track_name = decode_c_string(&pt.mTrackName);
        if track_name.is_empty() {
            track_name = decode_c_string(&info.mTrackName);
        }

        self.state = ConnectionState::Connected;
        Some(RawFrame {
            vehicle_name,
            track_name,
            gear: pt.mGear,
            engine_rpm: pt.mEngineRPM,
            engine_max_rpm: pt.mEngineMaxRPM,
            throttle: pt.mUnfilteredThrottle,
            is_in_pits: ps.mInPits != 0,
            speed_limiter_on: pt.mSpeedLimiter != 0,
            in_realtime: info.mInRealtime != 0,
            game_phase: RF2GamePhase::from_byte(info.mGamePhase),
            control: RF2Control::from_i8(ps.mControl),
        })
    }
}

fn is_process_running(target_exe: &str) -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case(target_exe) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

pub struct SharedState {
    pub settings: Mutex<AppSettings>,
    pub overrides: Mutex<HashMap<String, CarOverride>>,
    pub config_version: AtomicU64,
    pub clear_reaction_requested: AtomicBool,
    pub audio_available: AtomicBool,
    pub snapshot: Mutex<TelemetrySnapshot>,
    pub running: AtomicBool,
}

impl SharedState {
    pub fn bump_config_version(&self) {
        self.config_version.fetch_add(1, Ordering::Release);
    }
}

pub fn spawn_telemetry_thread(
    shared: Arc<SharedState>,
    classifier: CarClassifier,
    audio_tx: Sender<AudioCommand>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let start = Instant::now();
        let mut reader = SmmpReader::new();
        let mut predictor = ShiftPredictor::new();
        let mut beep_seq: u64 = 0;

        let mut cached_version = u64::MAX;
        let mut settings = shared
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let mut overrides = shared
            .overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        while shared.running.load(Ordering::Relaxed) {
            let now_sec = start.elapsed().as_secs_f64();

            let ver = shared.config_version.load(Ordering::Acquire);
            if ver != cached_version {
                settings = shared
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                overrides = shared
                    .overrides
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                cached_version = ver;
            }

            if shared
                .clear_reaction_requested
                .swap(false, Ordering::AcqRel)
            {
                predictor.clear_reaction_stats();
            }

            let (next_snapshot, sleep_ms) = match reader.try_read() {
                None => {
                    predictor.reset();
                    let status_kind = match reader.state {
                        ConnectionState::PluginMissingOrDisabled => StatusKind::PluginMissing,
                        ConnectionState::Connected => StatusKind::WaitingPlayerCar,
                        ConnectionState::WaitingForGame => StatusKind::WaitingForGame,
                    };
                    let snap = TelemetrySnapshot {
                        connection_state: reader.state,
                        status_kind,
                        last_beep_seq: beep_seq,
                        reaction: predictor.reaction_stats(),
                        ..TelemetrySnapshot::default()
                    };
                    (snap, 500)
                }
                Some(frame) => {
                    let car = classifier.resolve(
                        &frame.vehicle_name,
                        &frame.track_name,
                        frame.engine_max_rpm,
                        &overrides,
                    );
                    let opts = ShiftPredictorOptions {
                        lead_time_ms: settings.lead_time_ms,
                        throttle_threshold_percent: settings.throttle_threshold_percent,
                        use_static_offsets: settings.use_static_offsets,
                        static_timing_adjust_rpm: settings.static_timing_adjust_rpm,
                    };
                    let is_player_driving = frame.is_player_driving();
                    let eval = predictor.evaluate(
                        now_sec,
                        frame.gear,
                        frame.engine_rpm,
                        frame.throttle,
                        frame.is_in_pits,
                        frame.speed_limiter_on,
                        is_player_driving,
                        car.as_ref(),
                        opts,
                    );

                    if eval.should_beep && !settings.muted {
                        beep_seq += 1;
                        let _ = audio_tx.send(AudioCommand::Play(
                            settings.selected_sound_id.clone(),
                            settings.volume,
                        ));
                    }

                    let status_kind = if settings.muted {
                        StatusKind::Muted
                    } else if !frame.in_realtime || frame.control == RF2Control::Replay {
                        StatusKind::ReplayOrMenu
                    } else if !frame.game_phase.is_active_driving() {
                        StatusKind::Phase(frame.game_phase)
                    } else if frame.is_in_pits {
                        StatusKind::InPits
                    } else if frame.speed_limiter_on {
                        StatusKind::PitLimiter
                    } else if car.is_none() {
                        StatusKind::NonGt3
                    } else if !car.as_ref().is_some_and(|c| c.enabled) {
                        StatusKind::DisabledForCar
                    } else if eval.is_armed {
                        StatusKind::Active
                    } else {
                        match eval.block_reason {
                            BlockReason::LowThrottle => StatusKind::LowThrottle,
                            BlockReason::Stabilizing => StatusKind::Stabilizing,
                            BlockReason::SixthGear => StatusKind::SixthGear,
                            BlockReason::NeutralOrReverse => StatusKind::NeutralOrReverse,
                            BlockReason::NotDriving => StatusKind::NotDriving,
                            BlockReason::InPits => StatusKind::InPits,
                            BlockReason::PitLimiter => StatusKind::PitLimiter,
                            BlockReason::UnknownCar => StatusKind::NonGt3,
                            BlockReason::CarDisabled => StatusKind::DisabledForCar,
                            BlockReason::None | BlockReason::InvalidSample => StatusKind::Connected,
                        }
                    };

                    let car_active = is_player_driving && car.is_some();
                    let next_sleep = if car_active && !frame.is_in_pits && !frame.speed_limiter_on {
                        4
                    } else {
                        25
                    };

                    let snap = TelemetrySnapshot {
                        connection_state: ConnectionState::Connected,
                        status_kind,
                        vehicle_name: frame.vehicle_name,
                        detected_car_id: car
                            .as_ref()
                            .map(|c| c.profile.id.clone())
                            .unwrap_or_default(),
                        detected_car_name: car
                            .as_ref()
                            .map(|c| c.profile.display_name.clone())
                            .unwrap_or_default(),
                        gearing: car
                            .as_ref()
                            .map(|c| c.gearing)
                            .unwrap_or_else(|| classifier.detect_gearing(&frame.track_name)),
                        track_name: frame.track_name,
                        gear: frame.gear,
                        current_rpm: frame.engine_rpm,
                        target_rpm: eval.target_rpm,
                        trigger_rpm: eval.trigger_rpm,
                        smoothed_rpm_per_sec: eval.smoothed_rpm_per_sec,
                        lead_rpm: eval.lead_rpm,
                        throttle_percent: frame.throttle * 100.0,
                        is_player_driving,
                        is_armed: eval.is_armed && !settings.muted,
                        last_beep_seq: beep_seq,
                        reaction: eval.reaction,
                    };
                    (snap, next_sleep)
                }
            };

            *shared.snapshot.lock().unwrap_or_else(|e| e.into_inner()) = next_snapshot;
            thread::sleep(Duration::from_millis(sleep_ms));
        }
    })
}
