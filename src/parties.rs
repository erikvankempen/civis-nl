//! Political parties and their state.

use crate::world::{LEADER_TRAITS, NPARTIES, NISSUES, PARTY_ABBR, PARTY_BASE, PARTY_LEADERS, PARTY_NAMES, PARTY_POSITIONS};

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
    pub regional_seats: [u32; 6],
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
            regional_seats: [0; 6],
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

pub fn update_support(parties: &mut [Party], shares: &[f32; NPARTIES]) {
    let total: f32 = shares.iter().map(|s| s.max(0.0)).sum::<f32>().max(1e-6);
    for (p, s) in parties.iter_mut().zip(shares.iter()) {
        p.last_poll = p.poll;
        p.support = (*s / total).max(0.0);
        p.poll = p.support;
        p.members = (p.members * 0.995 + p.support * 12_000.0 * 0.005).max(120.0);
        p.funds += 0.0006 * p.members - 20.0;
    }
}
