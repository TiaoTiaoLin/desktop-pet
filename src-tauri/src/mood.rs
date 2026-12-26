//! Mochi's mood: energy drains while awake and refills during naps; happiness
//! rises with attention and slowly drifts back to neutral when ignored.

use std::sync::{Arc, Mutex};

pub type SharedMood = Arc<Mutex<Mood>>;

const ENERGY_DRAIN_SECS: f64 = 45.0 * 60.0; // full to empty while awake
const ENERGY_REFILL_SECS: f64 = 5.0 * 60.0; // empty to full while asleep
const HAPPINESS_NEUTRAL: f64 = 40.0;
const HAPPINESS_DRIFT_SECS: f64 = 30.0 * 60.0;

#[derive(Clone, Copy, Debug)]
pub struct Mood {
    pub energy: f64,
    pub happiness: f64,
}

impl Default for Mood {
    fn default() -> Self {
        Mood { energy: 70.0, happiness: 65.0 }
    }
}

impl Mood {
    pub fn tick(&mut self, dt: f64, asleep: bool) {
        if asleep {
            self.energy += dt * 100.0 / ENERGY_REFILL_SECS;
        } else {
            self.energy -= dt * 100.0 / ENERGY_DRAIN_SECS;
        }
        // Exponential drift: correct for a 16 ms tick and for a whole day away alike.
        self.happiness = HAPPINESS_NEUTRAL + (self.happiness - HAPPINESS_NEUTRAL) * (-dt / HAPPINESS_DRIFT_SECS).exp();
        self.clamp();
    }

    pub fn to_json(&self) -> String {
        serde_json::json!({ "energy": self.energy, "happiness": self.happiness, "saved_at": crate::db::now() })
            .to_string()
    }

    /// Loads the saved mood. Time the app was closed counts as a nap.
    pub fn restore(saved: Option<&str>) -> Mood {
        let Some(v) = saved.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) else {
            return Mood::default();
        };
        let defaults = Mood::default();
        let mut mood = Mood {
            energy: v["energy"].as_f64().unwrap_or(defaults.energy),
            happiness: v["happiness"].as_f64().unwrap_or(defaults.happiness),
        };
        let now = crate::db::now();
        let away = (now - v["saved_at"].as_i64().unwrap_or(now)).clamp(0, 86_400);
        mood.tick(away as f64, true);
        mood
    }

    /// A snack: some energy back, and a little happier.
    pub fn feed(&mut self, energy: f64) {
        self.energy += energy;
        self.happiness += energy / 3.0;
        self.clamp();
    }

    /// A slice of cake, baked together: a good meal and a happy one.
    pub fn cake(&mut self) {
        self.energy += 25.0;
        self.happiness += 20.0;
        self.clamp();
    }

    pub fn cheer(&mut self, amount: f64) {
        self.happiness += amount;
        self.clamp();
    }

    /// A round of Catch me!: happier from playing, a little winded from bouncing.
    pub fn played(&mut self, score: u32) {
        let gain = (6.0 + score as f64 * 0.5).min(18.0);
        let drain = (5.0 + score as f64 * 0.25).min(12.0);
        self.happiness += gain;
        self.energy -= drain;
        self.clamp();
    }

    fn clamp(&mut self) {
        self.energy = self.energy.clamp(0.0, 100.0);
        self.happiness = self.happiness.clamp(0.0, 100.0);
    }

    /// A short description for the model's system prompt.
    pub fn describe(&self) -> String {
        let energy = match self.energy {
            e if e < 25.0 => "very sleepy, struggling to keep your eyes open",
            e if e < 60.0 => "a bit drowsy",
            _ => "awake and fairly lively (for you)",
        };
        let happiness = match self.happiness {
            h if h < 30.0 => "a little grumpy and lonely",
            h if h < 60.0 => "calm and content",
            _ => "very happy",
        };
        format!("{energy}, and {happiness}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_restores_energy() {
        let mut m = Mood { energy: 10.0, happiness: 50.0 };
        m.tick(ENERGY_REFILL_SECS, true);
        assert_eq!(m.energy, 100.0);
    }

    #[test]
    fn restore_round_trips_and_naps_while_closed() {
        let m = Mood { energy: 20.0, happiness: 90.0 };
        let restored = Mood::restore(Some(&m.to_json()));
        assert!((restored.energy - 20.0).abs() < 1.0);
        let old = r#"{"energy": 20.0, "happiness": 90.0, "saved_at": 0}"#;
        let after_a_day = Mood::restore(Some(old));
        assert_eq!(after_a_day.energy, 100.0);
        assert!((after_a_day.happiness - HAPPINESS_NEUTRAL).abs() < 1.0, "drifts to neutral, not past it");
        assert_eq!(Mood::restore(Some("not json")).energy, Mood::default().energy);
    }

    #[test]
    fn happiness_drifts_toward_neutral() {
        let mut m = Mood { energy: 50.0, happiness: 100.0 };
        for _ in 0..1000 {
            m.tick(10.0, false);
        }
        assert!((m.happiness - HAPPINESS_NEUTRAL).abs() < 5.0);
    }
}
