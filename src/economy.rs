//! A small open economy, calibrated to Dutch data (see docs/nl-calibration.md).
//! Level/style from upstream Civis; constants refit to CBS/DNB/CPB 2017-2026:
//! trend growth 1.1%/yr (CPB CEP 2026-27), NAIRU 4.0%, inflation target 2%,
//! Okun slope ≈ -0.025pp unemployment per quarter per 1pp quarterly growth
//! (OLS on 2017-2026 quarterly CBS data, n=39).

use crate::rng::Rng;
use crate::world::NISSUES;

pub const TREND_GROWTH: f32 = 0.011;
pub const NAIRU: f32 = 0.040;
pub const TARGET_INFLATION: f32 = 0.020;

#[derive(Clone)]
pub struct Economy {
    pub gdp: f32,
    pub growth: f32,
    pub inflation: f32,
    pub unemployment: f32,
    pub debt: f32,
    pub confidence: f32,
    pub previous_growth: f32,
    /// Quarterly drift targets from the pretrained EconomyNet (residual correction).
    pub drift_growth: f32,
    pub drift_inflation: f32,
    pub drift_unemployment: f32,
}

impl Economy {
    pub fn new() -> Self {
        Self {
            gdp: 1_150_000.0, // millions of euros, nominal GDP 2026 (CPB context)
            growth: TREND_GROWTH,
            inflation: 0.034, // CBS CPI yoy Nov 2026
            unemployment: 0.040, // CBS Nov 2026
            debt: 0.464, // EMU debt Q3 2026 / nominal GDP
            confidence: 0.345, // CBS consumer confidence -31 mapped to 0..1
            previous_growth: TREND_GROWTH,
            drift_growth: 0.0,
            drift_inflation: 0.0,
            drift_unemployment: 0.0,
        }
    }

    pub fn step(&mut self, rng: &mut Rng, policy: &[f32; NISSUES], approval: f32) {
        self.previous_growth = self.growth;
        // Public spending on welfare, health, education and infrastructure supports demand.
        let spending = (policy[1] + policy[2] + policy[3] + policy[15] - 200.0) / 100.0;
        let tax = (policy[0] - 50.0) / 100.0;
        let fiscal = 0.25 * spending - 0.12 * tax;
        let target = TREND_GROWTH + 0.006 * fiscal + self.drift_growth;
        self.growth += 0.010 * (target - self.growth) + 0.0015 * rng.gauss();
        self.growth = self.growth.clamp(-0.04, 0.05);

        let demand = 0.30 * (self.growth - TREND_GROWTH);
        let target_inflation = TARGET_INFLATION
            + demand
            + 0.10 * (self.unemployment - NAIRU)
            + self.drift_inflation;
        self.inflation += 0.035 * (target_inflation - self.inflation) + 0.0010 * rng.gauss();
        self.inflation = self.inflation.clamp(-0.01, 0.10);

        // Okun's law (refit): slow mean reversion to NAIRU, weak growth sensitivity.
        self.unemployment += 0.006 * (NAIRU + self.drift_unemployment - self.unemployment)
            - 0.025 * (self.growth - TREND_GROWTH)
            + 0.0006 * rng.gauss();
        self.unemployment = self.unemployment.clamp(0.025, 0.12);

        // Debt ratio dynamics: interest-growth differential plus the primary balance.
        // (The old flow rule let debt ratchet to the 125% ceiling within a few years.)
        let primary = (0.05 * spending - 0.04 * tax - 0.006) / 365.0;
        let interest_growth = (0.025 - (self.growth + self.inflation)) * self.debt / 365.0;
        self.debt = (self.debt + primary + interest_growth).clamp(0.20, 1.25);

        let target_conf = (0.45 + 5.0 * (self.growth - TREND_GROWTH)
            - 0.8 * (self.inflation - TARGET_INFLATION)
            - 1.2 * (self.unemployment - NAIRU)
            + 0.20 * (approval - 0.5))
            .clamp(0.05, 0.95);
        self.confidence += 0.02 * (target_conf - self.confidence) + 0.002 * rng.gauss();
        self.gdp = (self.gdp * (1.0 + self.growth / 365.0)).max(1.0);
    }

    /// A 0..1 index of how well the economy feels to an average citizen.
    pub fn approval_index(&self) -> f32 {
        (0.55 + 2.5 * (self.growth - TREND_GROWTH)
            - 1.2 * (self.inflation - TARGET_INFLATION)
            - 2.5 * (self.unemployment - NAIRU))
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
        assert!(e.growth > -0.05 && e.growth < 0.06);
        assert!(e.unemployment > 0.02 && e.unemployment < 0.13);
        assert!(e.inflation > -0.02 && e.inflation < 0.11);
        assert!(e.gdp > 1.0);
    }

    #[test]
    fn nl_start_values_sit_near_observed() {
        let e = Economy::new();
        assert!((e.inflation - 0.034).abs() < 1e-6);
        assert!((e.unemployment - 0.040).abs() < 1e-6);
        assert!((e.debt - 0.464).abs() < 1e-6);
        // 2000 no-shock days: unemployment stays near NAIRU, inflation near 2%.
        let mut e = Economy::new();
        let mut r = Rng::new(7);
        for _ in 0..2000 {
            e.step(&mut r, &[50.0; NISSUES], 0.5);
        }
        assert!((e.unemployment - NAIRU).abs() < 0.02, "u={}", e.unemployment);
        assert!((e.inflation - TARGET_INFLATION).abs() < 0.015, "pi={}", e.inflation);
    }
}
