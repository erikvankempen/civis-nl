//! Political parties and their state.

use crate::world::{LEADER_TRAITS, NPARTIES, NISSUES, NREGIONS, PARTY_ABBR, PARTY_BASE, PARTY_LEADERS, PARTY_NAMES, PARTY_POSITIONS};

#[derive(Clone, Debug)]
pub struct Party {
    pub id: usize,
    pub name: &'static str,
    pub abbr: &'static str,
    pub leader_name: &'static str,
    pub positions: [f32; NISSUES],
    pub base_support: f32,
    pub support: f32,
    pub poll: f32,
    pub last_poll: f32,
    pub seats: u32,
    pub regional_seats: [u32; NREGIONS],
    pub senate_seats: u32,
    pub members: f32,
    pub funds: f32,
    pub in_government: bool,
    pub is_pm: bool,
    pub campaign_focus: usize,
    pub campaign_tone: usize,
    pub campaign_spend: f32,
    pub campaigns_run: u32,
    pub trait_charisma: f32,
    pub trait_competence: f32,
    pub trait_integrity: f32,
    pub trait_authority: f32,
    pub trait_energy: f32,
}

pub fn default_parties() -> Vec<Party> {
    (0..NPARTIES)
        .map(|i| Party {
            id: i,
            name: PARTY_NAMES[i],
            abbr: PARTY_ABBR[i],
            leader_name: PARTY_LEADERS[i],
            positions: PARTY_POSITIONS[i],
            base_support: PARTY_BASE[i],
            support: PARTY_BASE[i],
            poll: PARTY_BASE[i],
            last_poll: PARTY_BASE[i],
            seats: 0,
            regional_seats: [0; NREGIONS],
            senate_seats: 0,
            members: 4000.0 * PARTY_BASE[i] * 3.0,
            funds: 250_000.0 * PARTY_BASE[i] + 40_000.0,
            in_government: false,
            is_pm: false,
            campaign_focus: i,
            campaign_tone: 0,
            campaign_spend: 0.0,
            campaigns_run: 0,
            trait_charisma: LEADER_TRAITS[i][0],
            trait_competence: LEADER_TRAITS[i][1],
            trait_integrity: LEADER_TRAITS[i][2],
            trait_authority: LEADER_TRAITS[i][3],
            trait_energy: LEADER_TRAITS[i][4],
        })
        .collect()
}

pub fn party_distance(a: &[f32; NISSUES], b: &[f32; NISSUES]) -> f32 {
    let mut sum = 0.0;
    for i in 0..NISSUES {
        let d = a[i] - b[i];
        sum += d * d;
    }
    (sum / NISSUES as f32).sqrt()
}

/// Two-axis political spectrum position for a party, each in -1..1.
/// x: economic axis, -1 left .. +1 right (derived from tax, welfare, health,
/// education, pensions, housing and infrastructure positions).
/// y: social axis, -1 traditional/authoritarian .. +1 progressive/liberal
/// (immigration, integration and civil liberties against law-and-order).
pub fn spectrum(p: &Party) -> (f32, f32) {
    let econ_issues = [0usize, 1, 2, 3, 4, 5, 15];
    let econ_avg = econ_issues.iter().map(|i| p.positions[*i]).sum::<f32>() / econ_issues.len() as f32;
    let x = -((econ_avg - 50.0) / 50.0);
    let prog = (p.positions[6] + p.positions[7] + p.positions[12]) / 3.0;
    let raw = (prog - (p.positions[11] - 50.0)).clamp(0.0, 100.0);
    let y = (raw - 50.0) / 50.0;
    (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
}

pub fn update_support(parties: &mut [Party], shares: &[f32; NPARTIES]) {
    let total: f32 = shares.iter().map(|s| s.max(0.0)).sum::<f32>().max(1e-6);
    for (p, s) in parties.iter_mut().zip(shares.iter()) {
        p.last_poll = p.poll;
        p.support = (*s / total).max(0.0);
        p.poll = p.support;
        p.members = (p.members * 0.995 + p.support * 12_000.0 * 0.005).max(120.0);
        // Party finances: members and support drive a target war chest; spending pulls
        // it down but it does not drain to negative infinity (the old flow rule did).
        let target_funds = 250_000.0 * p.support + 40_000.0;
        p.funds = (p.funds + 0.004 * (target_funds - p.funds)).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_matches_expected_party_order() {
        let ps = default_parties();
        let sp: Vec<(f32, f32)> = ps.iter().map(spectrum).collect();
        // Economic left to right: SP (12) < PRO (4) < D66 (3) < VVD (0).
        assert!(sp[12].0 < sp[4].0 && sp[4].0 < sp[3].0 && sp[3].0 < sp[0].0);
        // PVV (1) is the most socially traditional; D66 and Volt are the most progressive.
        assert!(sp[1].1 < sp[0].1 && sp[0].1 < sp[3].1);
        assert!(sp[1].1 <= -0.9);
        assert!(sp[14].1 >= sp[3].1 - 0.25);
        for (x, y) in sp {
            assert!((-1.0..=1.0).contains(&x) && (-1.0..=1.0).contains(&y));
        }
    }
}
