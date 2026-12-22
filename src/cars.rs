use crate::config::CarOverride;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

const EMBEDDED_CARS_JSON: &str = include_str!("../data/cars.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearingType {
    Standard,
    LeMans,
}

impl GearingType {
    pub fn as_str(self) -> &'static str {
        match self {
            GearingType::Standard => "Standard",
            GearingType::LeMans => "Le Mans",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarDatabase {
    #[serde(default)]
    pub other_class_keywords: Vec<String>,
    #[serde(default)]
    pub le_mans_track_keywords: Vec<String>,
    #[serde(default)]
    pub cars: Vec<CarProfile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarProfile {
    pub id: String,
    pub display_name: String,
    pub standard_rpm: i32,
    pub le_mans_rpm: i32,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub conditional_rules: Vec<ConditionalMatchRule>,
    #[serde(default = "default_priority")]
    pub priority: i32,
}

fn default_priority() -> i32 {
    10
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalMatchRule {
    pub keyword: String,
    pub min_max_rpm: Option<f64>,
    pub max_max_rpm_exclusive: Option<f64>,
    #[serde(default)]
    pub require_positive_max_rpm: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedCar {
    pub profile: CarProfile,
    pub base_shift_rpm: i32,
    pub lead_time_offset_ms: i32,
    pub enabled: bool,
    pub gearing: GearingType,
}

#[derive(Debug, Clone)]
struct PreparedConditionalRule {
    keyword_lower: String,
    min_max_rpm: Option<f64>,
    max_max_rpm_exclusive: Option<f64>,
    require_positive_max_rpm: bool,
}

#[derive(Debug, Clone)]
struct PreparedCar {
    profile_index: usize,
    id_lower: String,
    keywords_lower: Vec<String>,
    conditional_rules: Vec<PreparedConditionalRule>,
}

#[derive(Debug, Clone)]
pub struct CarClassifier {
    cars: Arc<[CarProfile]>,
    other_class_keywords_lower: Vec<String>,
    le_mans_track_keywords_lower: Vec<String>,
    ordered_cars: Vec<PreparedCar>,
}

impl CarClassifier {
    pub fn load_embedded() -> Self {
        let database: CarDatabase =
            serde_json::from_str(EMBEDDED_CARS_JSON).expect("embedded data/cars.json must be valid");
        Self::new(database)
    }

    pub fn new(database: CarDatabase) -> Self {
        let other_class_keywords_lower = database
            .other_class_keywords
            .into_iter()
            .filter(|kw| !kw.trim().is_empty())
            .map(|kw| kw.to_ascii_lowercase())
            .collect();
        let le_mans_track_keywords_lower = database
            .le_mans_track_keywords
            .into_iter()
            .filter(|kw| !kw.trim().is_empty())
            .map(|kw| kw.to_ascii_lowercase())
            .collect();

        let mut indexed: Vec<(usize, &CarProfile)> =
            database.cars.iter().enumerate().collect();
        indexed.sort_by(|(_, a), (_, b)| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.id.to_ascii_lowercase().cmp(&b.id.to_ascii_lowercase()))
        });

        let ordered_cars = indexed
            .into_iter()
            .map(|(profile_index, car)| PreparedCar {
                profile_index,
                id_lower: car.id.to_ascii_lowercase(),
                keywords_lower: car
                    .keywords
                    .iter()
                    .filter(|kw| !kw.trim().is_empty())
                    .map(|kw| kw.to_ascii_lowercase())
                    .collect(),
                conditional_rules: car
                    .conditional_rules
                    .iter()
                    .filter(|r| !r.keyword.trim().is_empty())
                    .map(|r| PreparedConditionalRule {
                        keyword_lower: r.keyword.to_ascii_lowercase(),
                        min_max_rpm: r.min_max_rpm,
                        max_max_rpm_exclusive: r.max_max_rpm_exclusive,
                        require_positive_max_rpm: r.require_positive_max_rpm,
                    })
                    .collect(),
            })
            .collect();

        Self {
            cars: Arc::from(database.cars),
            other_class_keywords_lower,
            le_mans_track_keywords_lower,
            ordered_cars,
        }
    }

    pub fn cars_arc(&self) -> Arc<[CarProfile]> {
        Arc::clone(&self.cars)
    }

    pub fn detect_gearing(&self, track_name: &str) -> GearingType {
        let lower = track_name.to_ascii_lowercase();
        for kw in &self.le_mans_track_keywords_lower {
            if lower.contains(kw) {
                return GearingType::LeMans;
            }
        }
        GearingType::Standard
    }

    fn classify_prepared(&self, vehicle_name: &str, engine_max_rpm: f64) -> Option<&PreparedCar> {
        let trimmed = vehicle_name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        if self
            .other_class_keywords_lower
            .iter()
            .any(|kw| lower.contains(kw))
        {
            return None;
        }

        // Pass 1: unconditional keywords in priority order (already lowercased).
        for car in &self.ordered_cars {
            if car.keywords_lower.iter().any(|kw| lower.contains(kw)) {
                return Some(car);
            }
        }

        // Pass 2: conditional rules (Proton Porsche vs Ford, Iron Lynx Mercedes vs Lambo).
        for car in &self.ordered_cars {
            for rule in &car.conditional_rules {
                if !lower.contains(&rule.keyword_lower) {
                    continue;
                }
                if rule.require_positive_max_rpm && engine_max_rpm <= 0.0 {
                    continue;
                }
                if let Some(min_rpm) = rule.min_max_rpm {
                    if engine_max_rpm < min_rpm {
                        continue;
                    }
                }
                if let Some(max_rpm) = rule.max_max_rpm_exclusive {
                    if engine_max_rpm >= max_rpm {
                        continue;
                    }
                }
                return Some(car);
            }
        }

        None
    }

    #[cfg(test)]
    pub fn classify(&self, vehicle_name: &str, engine_max_rpm: f64) -> Option<&CarProfile> {
        self.classify_prepared(vehicle_name, engine_max_rpm)
            .map(|p| &self.cars[p.profile_index])
    }

    pub fn resolve(
        &self,
        vehicle_name: &str,
        track_name: &str,
        engine_max_rpm: f64,
        overrides: &HashMap<String, CarOverride>,
    ) -> Option<ResolvedCar> {
        let prepared = self.classify_prepared(vehicle_name, engine_max_rpm)?;
        let profile = &self.cars[prepared.profile_index];
        let gearing = self.detect_gearing(track_name);
        let mut base_rpm = match gearing {
            GearingType::LeMans => profile.le_mans_rpm,
            GearingType::Standard => profile.standard_rpm,
        };
        let mut lead_offset_ms = 0;
        let mut enabled = true;

        if let Some(ov) = overrides.get(&prepared.id_lower) {
            match gearing {
                GearingType::LeMans => {
                    if let Some(rpm) = ov.le_mans_rpm {
                        if rpm > 0 {
                            base_rpm = rpm;
                        }
                    }
                }
                GearingType::Standard => {
                    if let Some(rpm) = ov.standard_rpm {
                        if rpm > 0 {
                            base_rpm = rpm;
                        }
                    }
                }
            }
            lead_offset_ms = ov.lead_time_offset_ms;
            enabled = ov.enabled;
        }

        Some(ResolvedCar {
            profile: profile.clone(),
            base_shift_rpm: base_rpm,
            lead_time_offset_ms: lead_offset_ms,
            enabled,
            gearing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_ten_cars_and_disambiguates_teams() {
        let c = CarClassifier::load_embedded();
        let cases = [
            ("AF Corse 54", 8000.0, "ferrari", 7300, 7300),
            ("Spirit Of Race 55", 8000.0, "ferrari", 7300, 7300),
            ("Kessel Racing", 8000.0, "ferrari", 7300, 7300),
            ("GR Racing", 8000.0, "ferrari", 7300, 7300),
            ("Heart of Racing 27", 7500.0, "aston", 6950, 6950),
            ("Station Aston", 7500.0, "aston", 6950, 6950),
            ("Team WRT 31", 7500.0, "bmw", 6950, 6850),
            ("United Autosports 59", 8200.0, "mclaren", 7600, 7700),
            ("Garage 59", 8200.0, "mclaren", 7600, 7700),
            ("Inception 70", 8200.0, "mclaren", 7600, 7700),
            ("Manthey PureRxcing 92", 9200.0, "porsche", 8800, 8900),
            ("Iron Dames 85", 9200.0, "porsche", 8800, 8900),
            ("High Class Racing", 9200.0, "porsche", 8800, 8900),
            ("Proton Competition 911", 9200.0, "porsche", 8800, 8900),
            ("Proton Competition 77", 8250.0, "ford", 7950, 7850),
            ("Ford Mustang GT3", 8250.0, "ford", 7950, 7850),
            ("Akkodis ASP 78", 7600.0, "lexus", 6950, 7150),
            ("Iron Lynx 60", 8600.0, "mercedes", 7000, 7100),
            ("Mercedes-AMG GT3", 7800.0, "mercedes", 7000, 7100),
            ("Iron Lynx Lamborghini 60", 8600.0, "lambo", 8200, 8100),
            ("Lambo Huracan", 8600.0, "lambo", 8200, 8100),
            ("TF Sport 81", 8100.0, "corvette", 7600, 7700),
        ];

        let ov = HashMap::new();
        for (name, max_rpm, id, std_rpm, lm_rpm) in cases {
            let std = c.resolve(name, "Spa-Francorchamps", max_rpm, &ov).unwrap();
            assert_eq!(std.profile.id, id, "std id for {name}");
            assert_eq!(std.gearing, GearingType::Standard);
            assert_eq!(std.base_shift_rpm, std_rpm, "std rpm for {name}");

            let lm = c
                .resolve(name, "Circuit de la Sarthe", max_rpm, &ov)
                .unwrap();
            assert_eq!(lm.profile.id, id, "lm id for {name}");
            assert_eq!(lm.gearing, GearingType::LeMans);
            assert_eq!(lm.base_shift_rpm, lm_rpm, "lm rpm for {name}");
        }
    }

    #[test]
    fn guards_proton_zero_max_rpm_and_other_classes() {
        let c = CarClassifier::load_embedded();
        assert!(c.classify("Proton Competition 77", 0.0).is_none());
        for excluded in [
            "Hyper_Ferrari 499P",
            "LMP2 Oreca 07",
            "LMP3 Ligier",
            "GTE_Porsche",
            "GT3_Logitech G Challenge_01",
        ] {
            assert!(
                c.classify(excluded, 9200.0).is_none(),
                "{excluded} should be excluded"
            );
        }
    }

    #[test]
    fn applies_car_overrides() {
        let c = CarClassifier::load_embedded();
        let mut ov = HashMap::new();
        ov.insert(
            "porsche".to_string(),
            CarOverride {
                standard_rpm: Some(8650),
                le_mans_rpm: Some(8750),
                lead_time_offset_ms: -40,
                enabled: false,
            },
        );
        let r_std = c.resolve("Manthey 92", "Monza", 9200.0, &ov).unwrap();
        assert_eq!(r_std.base_shift_rpm, 8650);
        assert_eq!(r_std.lead_time_offset_ms, -40);
        assert!(!r_std.enabled);

        let r_lm = c.resolve("Manthey 92", "Le Mans", 9200.0, &ov).unwrap();
        assert_eq!(r_lm.base_shift_rpm, 8750);
    }
}
