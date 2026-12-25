//! A small open economy, deliberately simple and deterministic under a seed.

use crate::rng::Rng;
use crate::world::NISSUES;

#[derive(Clone)]
pub struct Economy {
    pub gdp: f32,
    pub growth: f32,
    pub inflation: f32,
    pub unemployment: f32,
    pub debt: f32,
    pub confidence: f32,
    pub previous_growth: f32,
}

impl Economy {
    pub fn new() -> Self {
        Self {
            gdp: 19_400.0, // millions of guilders
            growth: 0.016,
            inflation: 0.022,
            unemployment: 0.054,
            debt: 0.58,
            confidence: 0.52,
            previous_growth: 0.016,
        }
    }

    pub fn step(&mut self, rng: &mut Rng, policy: &[f32; NISSUES], approval: f32) {
        self.previous_growth = self.growth;
        // Public spending on welfare, health, education and infrastructure supports demand.
        let spending = (policy[1] + policy[2] + policy[3] + policy[15] - 200.0) / 100.0;
        let tax = (policy[0] - 50.0) / 100.0;
        let fiscal = 0.35 * spending - 0.18 * tax;
        let target = 0.015 + 0.006 * fiscal;
        self.growth += 0.015 * (target - self.growth) + 0.0018 * rng.gauss();
        self.growth = self.growth.clamp(-0.055, 0.065);

        let demand = (self.growth - 0.015) * 0.5;
        let target_inflation = 0.020 + demand + 0.002 * (self.unemployment - 0.055);
        self.inflation += 0.06 * (target_inflation - self.inflation) + 0.0012 * rng.gauss();
        self.inflation = self.inflation.clamp(-0.015, 0.12);

        // Okun's law: growth above trend lowers unemployment.
        self.unemployment += 0.012 * (0.055 - self.unemployment)
            - 0.18 * (self.growth - 0.015)
            + 0.0009 * rng.gauss();
        self.unemployment = self.unemployment.clamp(0.022, 0.16);

        self.debt += (self.growth - 0.015) * 0.02 + 0.005 * spending - 0.004 * tax;
        self.debt = self.debt.clamp(0.25, 1.25);

        let target_conf = (0.45 + 0.35 * (self.growth - 0.015) * 12.0
            - 0.9 * (self.inflation - 0.02)
            - 1.2 * (self.unemployment - 0.055)
            + 0.25 * (approval - 0.5))
            .clamp(0.05, 0.95);
        self.confidence += 0.02 * (target_conf - self.confidence) + 0.002 * rng.gauss();
        self.gdp = (self.gdp * (1.0 + self.growth / 365.0)).max(1.0);
    }

    /// A 0..1 index of how well the economy feels to an average citizen.
    pub fn approval_index(&self) -> f32 {
        (0.55 + 4.0 * (self.growth - 0.015) - 2.5 * (self.inflation - 0.02)
            - 3.0 * (self.unemployment - 0.055))
            .clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn economy_stays_bounded() {
        let mut e = Economy::new();
        let mut r = Rng::new(1);
        let policy = [50.0f32; NISSUES];
        for _ in 0..2000 {
            e.step(&mut r, &policy, 0.5);
        }
        assert!(e.growth > -0.06 && e.growth < 0.07);
        assert!(e.unemployment > 0.02 && e.unemployment < 0.17);
        assert!(e.inflation > -0.02 && e.inflation < 0.13);
        assert!(e.gdp > 1.0);
    }
}
