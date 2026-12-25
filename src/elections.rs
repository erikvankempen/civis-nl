//! Electoral mechanics: national list PR, preference votes, regional councils, Senate.

use crate::parties::Party;
use crate::people::{regional_shares, Citizen};
use crate::rng::Rng;
use crate::world::{CHAMBER_SEATS, EK_STEMWAARDE, NISSUES, NPARTIES, NREGIONS, PROVINCIAL_SEATS, SENATE_SEATS};

#[derive(Clone, Default)]
pub struct ElectionResult {
    pub votes: [f32; NPARTIES],
    pub seats: [u32; NPARTIES],
    pub turnout: f32,
    pub preference_upsets: u32,
    pub top_preference_share: f32,
    pub valid_votes: f64,
}

/// D'Hondt seat allocation.
pub fn dhondt(votes: &[f64], seats: u32) -> Vec<u32> {
    let n = votes.len();
    let mut alloc = vec![0u32; n];
    for _ in 0..seats {
        let mut best: Option<usize> = None;
        let mut best_q = -1.0f64;
        for i in 0..n {
            if votes[i] <= 0.0 {
                continue;
            }
            let q = votes[i] / (alloc[i] as f64 + 1.0);
            if q > best_q {
                best_q = q;
                best = Some(i);
            }
        }
        match best {
            Some(i) => alloc[i] += 1,
            None => break,
        }
    }
    alloc
}

pub fn seats_from_shares(shares: &[f32; NPARTIES], seats: u32) -> [u32; NPARTIES] {
    let votes: Vec<f64> = shares.iter().map(|x| (*x).max(0.0) as f64).collect();
    let alloc = dhondt(&votes, seats);
    let mut out = [0u32; NPARTIES];
    for (i, a) in alloc.into_iter().enumerate() {
        out[i] = a;
    }
    out
}

/// Run a national election over the weighted micro-population.
#[allow(clippy::too_many_arguments)]
pub fn run_election(
    citizens: &[Citizen],
    parties: &[Party],
    rng: &mut Rng,
    campaign_effect: &[f32; NPARTIES],
    _day: u32,
) -> ElectionResult {
    let mut votes = [0.0f32; NPARTIES];
    let mut electorate = 0.0f32;
    let mut voted = 0.0f32;
    // Preference votes per party, for up to 12 list candidates (0 = list leader).
    let mut prefs = vec![[0.0f64; 12]; NPARTIES];
    for c in citizens {
        electorate += c.weight;
        let p_turn = (c.turnout * (0.9 + 0.15 * campaign_effect.iter().sum::<f32>().max(0.0)))
            .clamp(0.2, 0.97);
        if !rng.chance(p_turn) {
            continue;
        }
        let probs = c.vote_probs(campaign_effect);
        let mut x = rng.f32();
        let mut chosen = NPARTIES - 1;
        for p in 0..NPARTIES {
            x -= probs[p];
            if x <= 0.0 {
                chosen = p;
                break;
            }
        }
        votes[chosen] += c.weight;
        voted += c.weight;
        // Preference vote: most voters back the list leader, some mark a local favourite.
        let mut cand = 0usize;
        if rng.chance(0.38) {
            cand = 1 + rng.below(11);
        }
        prefs[chosen][cand] += c.weight as f64;
    }
    let total: f32 = votes.iter().sum::<f32>().max(1e-6);
    let mut result = ElectionResult {
        turnout: (voted / electorate.max(1e-6)).clamp(0.0, 1.0),
        valid_votes: total as f64,
        ..Default::default()
    };
    for p in 0..NPARTIES {
        result.votes[p] = (votes[p] / total * 100.0).clamp(0.0, 100.0);
    }
    let seat_votes: Vec<f64> = votes.iter().map(|v| *v as f64).collect();
    let alloc = dhondt(&seat_votes, CHAMBER_SEATS as u32);
    // Preference quota: 25% of the electoral quota (valid votes / CHAMBER_SEATS).
    let quota = result.valid_votes / CHAMBER_SEATS as f64;
    let pref_threshold = 0.25 * quota;
    for p in 0..NPARTIES {
        result.seats[p] = alloc[p];
        let k = alloc[p] as usize;
        let mut upsets = 0u32;
        let mut top = 0.0f64;
        if quota > 0.0 {
            for (idx, v) in prefs[p].iter().enumerate() {
                let share = *v / quota;
                if share > top {
                    top = share;
                }
                if idx >= k && *v >= pref_threshold {
                    upsets += 1;
                }
            }
        }
        result.preference_upsets += upsets;
        if (top as f32) > result.top_preference_share {
            result.top_preference_share = top as f32;
        }
    }
    let _ = parties;
    result
}

/// Regional councils (45 seats per region) and the Senate (6 per region, by D'Hondt).
pub fn run_regional(population: &[Citizen], rng: &mut Rng) -> ([[u32; NPARTIES]; NREGIONS], [u32; NPARTIES]) {
    let reg_shares = regional_shares(population);
    let mut councils = [[0u32; NPARTIES]; NREGIONS];
    let mut senate = [0u32; NPARTIES];
    for r in 0..NREGIONS {
        // Small regional noise and a midterm anti-government swing happen in citizens
        // already; add a little idiosyncratic regional variation here.
        let mut shares = reg_shares[r];
        for s in shares.iter_mut() {
            *s = (*s * (1.0 + 0.04 * rng.gauss())).max(0.0);
        }
        councils[r] = seats_from_shares(&shares, PROVINCIAL_SEATS[r]);
    }
    // Eerste Kamer: one national constituency of provincial councillors, each province's
    // votes weighted by its stemwaarde (nl.wikipedia EK2023), then D'Hondt for 75 seats.
    let mut weighted = vec![0.0f64; NPARTIES];
    for r in 0..NREGIONS {
        for p in 0..NPARTIES {
            weighted[p] += councils[r][p] as f64 * EK_STEMWAARDE[r] as f64;
        }
    }
    let sen = dhondt(&weighted, SENATE_SEATS as u32);
    for p in 0..NPARTIES {
        senate[p] = sen[p];
    }
    (councils, senate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dhondt_sums() {
        let votes = [1000.0, 500.0, 250.0, 100.0];
        let seats = dhondt(&votes, CHAMBER_SEATS as u32);
        assert_eq!(seats.iter().sum::<u32>(), CHAMBER_SEATS as u32);
    }

    #[test]
    fn dhondt_ignores_zero() {
        let seats = dhondt(&[0.0, 10.0], 3);
        assert_eq!(seats, vec![0, 3]);
    }
}
