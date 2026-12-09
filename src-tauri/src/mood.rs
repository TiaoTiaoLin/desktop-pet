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
        self.happiness += (HAPPINESS_NEUTRAL - self.happiness) * dt / HAPPINESS_DRIFT_SECS;
        self.clamp();
    }

    pub fn cheer(&mut self, amount: f64) {
        self.happiness += amount;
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
            h if h < 25.0 => "a little grumpy and lonely",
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
    fn happiness_drifts_toward_neutral() {
        let mut m = Mood { energy: 50.0, happiness: 100.0 };
        for _ in 0..1000 {
            m.tick(10.0, false);
        }
        assert!((m.happiness - HAPPINESS_NEUTRAL).abs() < 5.0);
    }
}
