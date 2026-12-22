use crate::cars::ResolvedCar;

pub const MIN_DT_SECONDS: f64 = 0.005;
pub const MAX_DT_SECONDS: f64 = 0.150;
pub const RESET_DT_SECONDS: f64 = 0.250;
pub const MAX_RPM_PER_SEC: f64 = 6000.0;
pub const EMA_TAU_SECONDS: f64 = 0.090;
pub const MIN_SAMPLES_BEFORE_ARM: usize = 3;
pub const MAX_DYNAMIC_LEAD_RPM: f64 = 1200.0;
pub const LIMITER_MUTE_ABOVE_TARGET_RPM: f64 = 600.0;
pub const HYSTERESIS_RESET_BELOW_TARGET_RPM: f64 = 350.0;
pub const MIN_COOLDOWN_SECONDS: f64 = 0.300;
const REACTION_WINDOW_MIN_SEC: f64 = 0.050;
const REACTION_WINDOW_MAX_SEC: f64 = 1.500;
const REACTION_HISTORY_LEN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    None,
    NotDriving,
    UnknownCar,
    CarDisabled,
    InPits,
    PitLimiter,
    SixthGear,
    NeutralOrReverse,
    LowThrottle,
    Stabilizing,
    InvalidSample,
}

#[derive(Debug, Clone, Copy)]
pub struct ShiftPredictorOptions {
    pub lead_time_ms: i32,
    pub throttle_threshold_percent: i32,
    pub use_static_offsets: bool,
    pub static_timing_adjust_rpm: i32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ReactionStats {
    pub last_reaction_ms: Option<i32>,
    pub avg_reaction_ms: Option<i32>,
    pub last_rpm_delta: Option<i32>,
    pub sample_count: u32,
}

#[derive(Debug, Clone)]
pub struct ShiftEvaluation {
    pub should_beep: bool,
    pub smoothed_rpm_per_sec: f64,
    pub lead_rpm: f64,
    pub target_rpm: f64,
    pub trigger_rpm: f64,
    pub is_armed: bool,
    pub block_reason: BlockReason,
    pub reaction: ReactionStats,
}

pub struct ShiftPredictor {
    last_gear: Option<i32>,
    prev_timestamp: Option<f64>,
    prev_rpm: f64,
    smoothed_rpm_per_sec: f64,
    sample_count: usize,
    fired_gear: Option<i32>,
    last_beep_timestamp: f64,
    // Live beep -> upshift reaction calibration
    pending_shift_from_gear: Option<i32>,
    pending_beep_ts: f64,
    pending_target_rpm: f64,
    pending_peak_rpm: f64,
    reaction_samples_ms: [i32; REACTION_HISTORY_LEN],
    reaction_write_idx: usize,
    reaction_len: usize,
    reaction_total_count: u32,
    last_reaction_ms: Option<i32>,
    last_rpm_delta: Option<i32>,
}

impl Default for ShiftPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl ShiftPredictor {
    pub fn new() -> Self {
        Self {
            last_gear: None,
            prev_timestamp: None,
            prev_rpm: 0.0,
            smoothed_rpm_per_sec: 0.0,
            sample_count: 0,
            fired_gear: None,
            last_beep_timestamp: f64::NEG_INFINITY,
            pending_shift_from_gear: None,
            pending_beep_ts: 0.0,
            pending_target_rpm: 0.0,
            pending_peak_rpm: 0.0,
            reaction_samples_ms: [0; REACTION_HISTORY_LEN],
            reaction_write_idx: 0,
            reaction_len: 0,
            reaction_total_count: 0,
            last_reaction_ms: None,
            last_rpm_delta: None,
        }
    }

    pub fn static_gear_offset_rpm(gear: i32) -> i32 {
        match gear {
            1 => 600,
            2 => 500,
            3 => 420,
            4 => 360,
            _ => 290,
        }
    }

    pub fn reaction_stats(&self) -> ReactionStats {
        let avg_reaction_ms = if self.reaction_len > 0 {
            let sum: i64 = self.reaction_samples_ms[..self.reaction_len]
                .iter()
                .map(|&v| i64::from(v))
                .sum();
            Some((sum as f64 / self.reaction_len as f64).round() as i32)
        } else {
            None
        };
        ReactionStats {
            last_reaction_ms: self.last_reaction_ms,
            avg_reaction_ms,
            last_rpm_delta: self.last_rpm_delta,
            sample_count: self.reaction_total_count,
        }
    }

    pub fn clear_reaction_stats(&mut self) {
        self.pending_shift_from_gear = None;
        self.reaction_samples_ms = [0; REACTION_HISTORY_LEN];
        self.reaction_write_idx = 0;
        self.reaction_len = 0;
        self.reaction_total_count = 0;
        self.last_reaction_ms = None;
        self.last_rpm_delta = None;
    }

    pub fn reset(&mut self) {
        self.last_gear = None;
        self.prev_timestamp = None;
        self.prev_rpm = 0.0;
        self.smoothed_rpm_per_sec = 0.0;
        self.sample_count = 0;
        self.fired_gear = None;
        self.pending_shift_from_gear = None;
    }

    fn update_pending_reaction(&mut self, timestamp_seconds: f64, gear: i32, current_rpm: f64) {
        let Some(from_gear) = self.pending_shift_from_gear else {
            return;
        };
        let elapsed = timestamp_seconds - self.pending_beep_ts;
        if elapsed < 0.0 || elapsed > REACTION_WINDOW_MAX_SEC {
            self.pending_shift_from_gear = None;
            return;
        }
        if gear == from_gear {
            if current_rpm > self.pending_peak_rpm {
                self.pending_peak_rpm = current_rpm;
            }
            return;
        }
        if gear == from_gear + 1 && elapsed >= REACTION_WINDOW_MIN_SEC {
            let ms = (elapsed * 1000.0).round() as i32;
            let delta = (self.pending_peak_rpm - self.pending_target_rpm).round() as i32;
            self.reaction_samples_ms[self.reaction_write_idx] = ms;
            self.reaction_write_idx = (self.reaction_write_idx + 1) % REACTION_HISTORY_LEN;
            if self.reaction_len < REACTION_HISTORY_LEN {
                self.reaction_len += 1;
            }
            self.reaction_total_count = self.reaction_total_count.saturating_add(1);
            self.last_reaction_ms = Some(ms);
            self.last_rpm_delta = Some(delta);
        }
        self.pending_shift_from_gear = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        timestamp_seconds: f64,
        gear: i32,
        current_rpm: f64,
        throttle_normalized: f64,
        is_in_pits: bool,
        speed_limiter_on: bool,
        is_player_driving: bool,
        car: Option<&ResolvedCar>,
        options: ShiftPredictorOptions,
    ) -> ShiftEvaluation {
        if !current_rpm.is_finite() || !throttle_normalized.is_finite() || current_rpm < 0.0 {
            self.reset();
            return self.blocked(0.0, BlockReason::InvalidSample);
        }
        if !is_player_driving {
            self.reset();
            return self.blocked(0.0, BlockReason::NotDriving);
        }
        let Some(car) = car else {
            self.reset();
            return self.blocked(0.0, BlockReason::UnknownCar);
        };
        if !car.enabled {
            self.reset();
            return self.blocked(car.base_shift_rpm as f64, BlockReason::CarDisabled);
        }
        if is_in_pits {
            self.reset();
            return self.blocked(car.base_shift_rpm as f64, BlockReason::InPits);
        }
        if speed_limiter_on {
            self.reset();
            return self.blocked(car.base_shift_rpm as f64, BlockReason::PitLimiter);
        }

        // Measure beep -> upshift reaction before resetting on 6th gear.
        self.update_pending_reaction(timestamp_seconds, gear, current_rpm);

        if !(1..=5).contains(&gear) {
            self.reset();
            return self.blocked(
                car.base_shift_rpm as f64,
                if gear == 6 {
                    BlockReason::SixthGear
                } else {
                    BlockReason::NeutralOrReverse
                },
            );
        }

        let target_rpm = car.base_shift_rpm as f64;

        if self.last_gear != Some(gear) {
            self.last_gear = Some(gear);
            self.prev_timestamp = Some(timestamp_seconds);
            self.prev_rpm = current_rpm;
            self.smoothed_rpm_per_sec = 0.0;
            self.sample_count = 1;
            self.fired_gear = None;
        } else if let Some(prev_ts) = self.prev_timestamp {
            let dt = timestamp_seconds - prev_ts;
            if dt > RESET_DT_SECONDS || dt < 0.0 {
                self.prev_timestamp = Some(timestamp_seconds);
                self.prev_rpm = current_rpm;
                self.smoothed_rpm_per_sec = 0.0;
                self.sample_count = 1;
                self.fired_gear = None;
            } else if (MIN_DT_SECONDS..=MAX_DT_SECONDS).contains(&dt) {
                let raw_dpm = ((current_rpm - self.prev_rpm) / dt).clamp(0.0, MAX_RPM_PER_SEC);
                if self.sample_count <= 1 {
                    self.smoothed_rpm_per_sec = raw_dpm;
                } else {
                    let alpha = dt / (EMA_TAU_SECONDS + dt);
                    self.smoothed_rpm_per_sec += alpha * (raw_dpm - self.smoothed_rpm_per_sec);
                }
                self.prev_timestamp = Some(timestamp_seconds);
                self.prev_rpm = current_rpm;
                self.sample_count += 1;
            } else if dt > MAX_DT_SECONDS {
                // Refresh baseline on dropped frame in (0.150s, 0.250s]
                self.prev_timestamp = Some(timestamp_seconds);
                self.prev_rpm = current_rpm;
            }
        } else {
            self.prev_timestamp = Some(timestamp_seconds);
            self.prev_rpm = current_rpm;
            self.sample_count = 1;
        }

        if self.fired_gear == Some(gear)
            && current_rpm < target_rpm - HYSTERESIS_RESET_BELOW_TARGET_RPM
        {
            self.fired_gear = None;
        }

        if throttle_normalized * 100.0 < options.throttle_threshold_percent as f64 {
            return ShiftEvaluation {
                should_beep: false,
                smoothed_rpm_per_sec: self.smoothed_rpm_per_sec,
                lead_rpm: 0.0,
                target_rpm,
                trigger_rpm: target_rpm,
                is_armed: false,
                block_reason: BlockReason::LowThrottle,
                reaction: self.reaction_stats(),
            };
        }

        let (lead_rpm, trigger_rpm, is_armed) = if options.use_static_offsets {
            let lead =
                (Self::static_gear_offset_rpm(gear) + options.static_timing_adjust_rpm).max(0) as f64;
            (lead, target_rpm - lead, true)
        } else {
            let effective_lead_ms = (options.lead_time_ms + car.lead_time_offset_ms).max(0) as f64;
            let lead = (self.smoothed_rpm_per_sec * (effective_lead_ms / 1000.0))
                .clamp(0.0, MAX_DYNAMIC_LEAD_RPM);
            (
                lead,
                target_rpm - lead,
                self.sample_count >= MIN_SAMPLES_BEFORE_ARM,
            )
        };

        let within_window = if options.use_static_offsets {
            current_rpm >= trigger_rpm && current_rpm < target_rpm + LIMITER_MUTE_ABOVE_TARGET_RPM
        } else {
            current_rpm + lead_rpm >= target_rpm
                && current_rpm >= target_rpm - MAX_DYNAMIC_LEAD_RPM
                && current_rpm < target_rpm + LIMITER_MUTE_ABOVE_TARGET_RPM
        };

        let cooldown_ok = (timestamp_seconds - self.last_beep_timestamp) >= MIN_COOLDOWN_SECONDS;
        let should_beep = is_armed && within_window && self.fired_gear != Some(gear) && cooldown_ok;

        if should_beep {
            self.fired_gear = Some(gear);
            self.last_beep_timestamp = timestamp_seconds;
            self.pending_shift_from_gear = Some(gear);
            self.pending_beep_ts = timestamp_seconds;
            self.pending_target_rpm = target_rpm;
            self.pending_peak_rpm = current_rpm;
        }

        ShiftEvaluation {
            should_beep,
            smoothed_rpm_per_sec: self.smoothed_rpm_per_sec,
            lead_rpm,
            target_rpm,
            trigger_rpm,
            is_armed,
            block_reason: if is_armed {
                BlockReason::None
            } else {
                BlockReason::Stabilizing
            },
            reaction: self.reaction_stats(),
        }
    }

    fn blocked(&self, target_rpm: f64, reason: BlockReason) -> ShiftEvaluation {
        ShiftEvaluation {
            should_beep: false,
            smoothed_rpm_per_sec: 0.0,
            lead_rpm: 0.0,
            target_rpm,
            trigger_rpm: target_rpm,
            is_armed: false,
            block_reason: reason,
            reaction: self.reaction_stats(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::{CarProfile, GearingType};

    fn ferrari() -> ResolvedCar {
        ResolvedCar {
            profile: CarProfile {
                id: "ferrari".into(),
                display_name: "Ferrari 296 LMGT3".into(),
                standard_rpm: 7300,
                le_mans_rpm: 7300,
                keywords: vec![],
                conditional_rules: vec![],
                priority: 10,
            },
            base_shift_rpm: 7300,
            lead_time_offset_ms: 0,
            enabled: true,
            gearing: GearingType::Standard,
        }
    }

    #[test]
    fn arms_after_three_samples_and_latches_per_gear() {
        let mut p = ShiftPredictor::new();
        let car = ferrari();
        let opts = ShiftPredictorOptions {
            lead_time_ms: 450,
            throttle_threshold_percent: 80,
            use_static_offsets: false,
            static_timing_adjust_rpm: 0,
        };

        assert!(
            !p.evaluate(0.00, 2, 6500.0, 1.0, false, false, true, Some(&car), opts)
                .is_armed
        );
        assert!(
            !p.evaluate(0.02, 2, 6530.0, 1.0, false, false, true, Some(&car), opts)
                .is_armed
        );
        let e3 = p.evaluate(0.04, 2, 6560.0, 1.0, false, false, true, Some(&car), opts);
        assert!(e3.is_armed);
        assert!(!e3.should_beep);
        assert!(
            p.evaluate(0.06, 2, 6650.0, 1.0, false, false, true, Some(&car), opts)
                .should_beep
        );
        assert!(
            !p.evaluate(0.08, 2, 6800.0, 1.0, false, false, true, Some(&car), opts)
                .should_beep
        );

        // Shift to gear 3 after cooldown (450 ms reaction)
        let e_shift = p.evaluate(0.51, 3, 6000.0, 1.0, false, false, true, Some(&car), opts);
        assert_eq!(e_shift.reaction.sample_count, 1);
        assert_eq!(e_shift.reaction.last_reaction_ms, Some(450));
        assert_eq!(e_shift.reaction.avg_reaction_ms, Some(450));
        assert_eq!(e_shift.reaction.last_rpm_delta, Some(6800 - 7300));

        p.evaluate(0.53, 3, 6025.0, 1.0, false, false, true, Some(&car), opts);
        assert!(
            p.evaluate(0.55, 3, 6800.0, 1.0, false, false, true, Some(&car), opts)
                .should_beep
        );
    }

    #[test]
    fn clamps_wheelspin_and_mutes_limiter() {
        let mut p = ShiftPredictor::new();
        let car = ferrari();
        let opts = ShiftPredictorOptions {
            lead_time_ms: 500,
            throttle_threshold_percent: 80,
            use_static_offsets: false,
            static_timing_adjust_rpm: 0,
        };

        p.evaluate(0.00, 1, 5000.0, 1.0, false, false, true, Some(&car), opts);
        p.evaluate(0.02, 1, 6000.0, 1.0, false, false, true, Some(&car), opts);
        let e3 = p.evaluate(0.04, 1, 6050.0, 1.0, false, false, true, Some(&car), opts);
        assert!(e3.smoothed_rpm_per_sec <= MAX_RPM_PER_SEC);
        assert!(e3.lead_rpm <= MAX_DYNAMIC_LEAD_RPM);
        assert!(!e3.should_beep);

        p.reset();
        p.evaluate(1.00, 3, 7950.0, 1.0, false, false, true, Some(&car), opts);
        p.evaluate(1.02, 3, 7960.0, 1.0, false, false, true, Some(&car), opts);
        assert!(
            !p.evaluate(1.04, 3, 7970.0, 1.0, false, false, true, Some(&car), opts)
                .should_beep
        );
    }

    #[test]
    fn guards_and_hysteresis_and_dropped_frame() {
        let mut p = ShiftPredictor::new();
        let car = ferrari();
        let static_opts = ShiftPredictorOptions {
            lead_time_ms: 450,
            throttle_threshold_percent: 80,
            use_static_offsets: true,
            static_timing_adjust_rpm: 0,
        };

        for (gear, thr, pits, lim, drv) in [
            (6, 1.0, false, false, true),
            (0, 1.0, false, false, true),
            (-1, 1.0, false, false, true),
            (3, 0.5, false, false, true),
            (3, 1.0, true, false, true),
            (3, 1.0, false, true, true),
            (3, 1.0, false, false, false),
        ] {
            assert!(
                !p.evaluate(0.5, gear, 7250.0, thr, pits, lim, drv, Some(&car), static_opts)
                    .should_beep
            );
        }

        // NaN / inf / negative RPM guard
        let bad = p.evaluate(0.6, 3, f64::NAN, 1.0, false, false, true, Some(&car), static_opts);
        assert!(!bad.should_beep);
        assert_eq!(bad.block_reason, BlockReason::InvalidSample);

        // Hysteresis
        assert!(
            p.evaluate(1.00, 3, 6900.0, 1.0, false, false, true, Some(&car), static_opts)
                .should_beep
        );
        assert!(
            !p.evaluate(1.10, 3, 7000.0, 1.0, false, false, true, Some(&car), static_opts)
                .should_beep
        );
        assert!(
            !p.evaluate(1.20, 3, 6800.0, 0.5, false, false, true, Some(&car), static_opts)
                .should_beep
        );
        assert!(
            p.evaluate(1.40, 3, 6900.0, 1.0, false, false, true, Some(&car), static_opts)
                .should_beep
        );

        // Dropped frame baseline refresh in (0.150, 0.250]
        p.reset();
        let pred_opts = ShiftPredictorOptions {
            use_static_offsets: false,
            ..static_opts
        };
        p.evaluate(2.00, 2, 6000.0, 1.0, false, false, true, Some(&car), pred_opts);
        p.evaluate(2.02, 2, 6020.0, 1.0, false, false, true, Some(&car), pred_opts);
        assert!(
            p.evaluate(2.04, 2, 6040.0, 1.0, false, false, true, Some(&car), pred_opts)
                .is_armed
        );
        assert!(
            p.evaluate(2.24, 2, 6240.0, 1.0, false, false, true, Some(&car), pred_opts)
                .is_armed
        );
        let after = p.evaluate(2.26, 2, 6260.0, 1.0, false, false, true, Some(&car), pred_opts);
        assert!((after.smoothed_rpm_per_sec - 1000.0).abs() < 150.0);
    }

    #[test]
    fn records_rolling_reaction_and_sixth_gear_upshift() {
        let mut p = ShiftPredictor::new();
        let car = ferrari();
        let static_opts = ShiftPredictorOptions {
            lead_time_ms: 450,
            throttle_threshold_percent: 80,
            use_static_offsets: true,
            static_timing_adjust_rpm: 0,
        };

        assert!(
            p.evaluate(1.00, 5, 7050.0, 1.0, false, false, true, Some(&car), static_opts)
                .should_beep
        );
        p.evaluate(1.25, 5, 7320.0, 1.0, false, false, true, Some(&car), static_opts);
        let e6 = p.evaluate(1.48, 6, 6100.0, 1.0, false, false, true, Some(&car), static_opts);
        assert_eq!(e6.block_reason, BlockReason::SixthGear);
        assert_eq!(e6.reaction.sample_count, 1);
        assert_eq!(e6.reaction.last_reaction_ms, Some(480));
        assert_eq!(e6.reaction.last_rpm_delta, Some(20));

        p.clear_reaction_stats();
        assert_eq!(p.reaction_stats().sample_count, 0);
        assert_eq!(p.reaction_stats().avg_reaction_ms, None);
    }
}
