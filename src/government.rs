//! Government formation, cabinet composition and legislative voting.

use crate::parties::{party_distance, Party};
use crate::rng::Rng;
use crate::world::{MAJORITY, MINISTRIES, NISSUES, NPARTIES, POPULIST_ID, SENATE_SEATS};

#[derive(Clone)]
pub struct Minister {
    pub party: usize,
    pub portfolio: &'static str,
    pub name: String,
    pub competence: f32,
}

#[derive(Clone)]
pub struct Government {
    pub coalition: Vec<usize>,
    pub pm_party: usize,
    pub pm_name: String,
    pub ministers: Vec<Minister>,
    pub agreement: [f32; NISSUES],
    pub formed_day: u32,
    pub approval: f32,
    pub bills_passed: u32,
    pub bills_failed: u32,
    pub censure_days: u32,
    pub scandals: u32,
    pub formation_days: u32,
}

pub struct Formation {
    pub govt: Option<Government>,
    pub days: u32,
    pub note: String,
}

/// Find a minimal-winning or surplus coalition and form a cabinet.
pub fn form_government(parties: &mut [Party], day: u32, rng: &mut Rng) -> Formation {
    let mut best: Option<(Vec<usize>, f32)> = None;
    let n = NPARTIES;
    for mask in 1u32..(1 << n) {
        let members: Vec<usize> = (0..n).filter(|p| mask & (1 << p) != 0).collect();
        if members.iter().any(|p| parties[*p].seats == 0) {
            continue;
        }
        let seats: u32 = members.iter().map(|p| parties[*p].seats).sum();
        if seats < MAJORITY {
            continue;
        }
        // Prefer minimal winning coalitions; keep surplus ones only if needed.
        let minimal = members.iter().all(|skip| {
            let s: u32 = members
                .iter()
                .filter(|p| *p != skip)
                .map(|p| parties[*p].seats)
                .sum();
            s < MAJORITY
        });
        let mut spread = 0.0f32;
        for a in 0..members.len() {
            for b in (a + 1)..members.len() {
                spread += party_distance(&parties[members[a]].positions, &parties[members[b]].positions);
            }
        }
        let pairs = (members.len() * members.len().saturating_sub(1) / 2).max(1) as f32;
        let mut score = spread / pairs + 2.5 * members.len() as f32 + 0.18 * (seats - MAJORITY) as f32;
        if !minimal {
            score += 12.0;
        }
        if members.contains(&POPULIST_ID) {
            // Mainstream parties extract a price for governing with the populists.
            score += 5.0;
        }
        if best.as_ref().map(|(_, s)| score < *s).unwrap_or(true) {
            best = Some((members, score));
        }
    }
    let Some((coalition, _score)) = best else {
        return Formation {
            govt: None,
            days: 30 + rng.below(60) as u32,
            note: "No majority could be found; fresh elections follow.".to_string(),
        };
    };
    for p in parties.iter_mut() {
        p.in_government = false;
        p.is_pm = false;
    }
    let seats: u32 = coalition.iter().map(|p| parties[*p].seats).sum();
    let largest = *coalition
        .iter()
        .max_by_key(|p| parties[**p].seats)
        .unwrap_or(&coalition[0]);
    // Policy agreement: seat-weighted average of coalition party positions.
    let mut agreement = [0.0f32; NISSUES];
    for j in 0..NISSUES {
        let mut num = 0.0;
        for p in &coalition {
            num += parties[*p].positions[j] * parties[*p].seats as f32;
        }
        agreement[j] = num / seats.max(1) as f32;
    }
    let formation_days = 14 + rng.below(60) as u32;
    let mut ministers = Vec::new();
    // Allocate 12 portfolios by coalition seat share, largest remainder.
    let mut quota = vec![0.0f32; coalition.len()];
    let mut base = vec![0usize; coalition.len()];
    let mut rema = vec![0.0f32; coalition.len()];
    for (i, p) in coalition.iter().enumerate() {
        let q = 12.0 * parties[*p].seats as f32 / seats.max(1) as f32;
        quota[i] = q;
        base[i] = q.floor() as usize;
        rema[i] = q - q.floor();
    }
    let mut total = base.iter().sum::<usize>();
    while total < 12 {
        let i = rema
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
        base[i] += 1;
        rema[i] = -1.0;
        total += 1;
    }
    let mut port = 0usize;
    for (i, p) in coalition.iter().enumerate() {
        for _ in 0..base[i] {
            if port >= MINISTRIES.len() {
                break;
            }
            ministers.push(Minister {
                party: *p,
                portfolio: MINISTRIES[port],
                name: crate::world::random_name(rng),
                competence: rng.range_f32(0.35, 0.9),
            });
            port += 1;
        }
    }
    for p in &coalition {
        parties[*p].in_government = true;
    }
    parties[largest].is_pm = true;
    let govt = Government {
        coalition: coalition.clone(),
        pm_party: largest,
        pm_name: parties[largest].leader_name.to_string(),
        ministers,
        agreement,
        formed_day: day,
        approval: 52.0,
        bills_passed: 0,
        bills_failed: 0,
        censure_days: 0,
        scandals: 0,
        formation_days,
    };
    let names: Vec<&str> = coalition.iter().map(|p| parties[*p].abbr).collect();
    let note = format!(
        "Coalition formed after {} days: {} ({} seats). {} is Prime Minister.",
        formation_days,
        names.join("–"),
        seats,
        govt.pm_name
    );
    Formation {
        govt: Some(govt),
        days: formation_days,
        note,
    }
}

/// A bill moves one issue toward the coalition agreement.
#[derive(Clone, Debug)]
pub struct Bill {
    pub issue: usize,
    pub new_position: f32,
    pub old_position: f32,
    pub sponsor: usize, // party id
    pub title: String,
}

pub fn propose_bill(parties: &[Party], govt: &Government, policy: &[f32; NISSUES], day: u32) -> Option<Bill> {
    // Pick the issue with the largest distance between policy and agreement.
    let (issue, diff) = (0..NISSUES)
        .map(|j| (j, govt.agreement[j] - policy[j]))
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    if diff.abs() < 1.0 {
        return None;
    }
    let step = diff.abs().min(12.0) * diff.signum();
    Some(Bill {
        issue,
        new_position: (policy[issue] + step).clamp(0.0, 100.0),
        old_position: policy[issue],
        sponsor: govt.pm_party,
        title: format!("{} reform bill ({} of {})", crate::world::ISSUES[issue], day + 1, 12),
    })
}

/// Chamber vote. Returns (passed, yes_seats).
pub fn vote_chamber(parties: &[Party], govt: &Government, bill: &Bill, rng: &mut Rng) -> (bool, u32) {
    let mut yes = 0.0f32;
    let mut total = 0.0f32;
    for p in parties {
        if p.seats == 0 {
            continue;
        }
        total += p.seats as f32;
        let mut pos = p.positions;
        pos[bill.issue] = bill.new_position;
        let mut sq = p.positions;
        sq[bill.issue] = bill.old_position;
        let dist_new = party_distance(&pos, &p.positions);
        let dist_old = party_distance(&sq, &p.positions);
        let mut favour = dist_new < dist_old + 4.0;
        if govt.coalition.contains(&p.id) && bill.sponsor == govt.pm_party {
            favour = true; // coalition discipline
        }
        if p.id == POPULIST_ID && !govt.coalition.contains(&POPULIST_ID) {
            favour = favour && rng.chance(0.45);
        }
        let base = if favour { 0.94 } else { 0.04 };
        let party_yes = p.seats as f32 * (base + rng.range_f32(-0.03, 0.03)).clamp(0.0, 1.0);
        yes += party_yes;
    }
    let passed = yes >= MAJORITY as f32 && yes > total * 0.5 - 1.0;
    (passed, yes.round() as u32)
}

/// Senate vote. Returns (passed, yes_seats).
pub fn vote_senate(parties: &[Party], govt: &Government, bill: &Bill, rng: &mut Rng) -> (bool, u32) {
    let mut yes = 0.0f32;
    for p in parties {
        if p.senate_seats == 0 {
            continue;
        }
        let mut pos = p.positions;
        pos[bill.issue] = bill.new_position;
        let mut sq = p.positions;
        sq[bill.issue] = bill.old_position;
        // Senators test the text as a whole and are not bound by confidence: a bill must
        // strictly improve a party's fit, and even coalition senators can defect.
        let mut favour = party_distance(&pos, &p.positions) < party_distance(&sq, &p.positions) + 1.0;
        let coalition = govt.coalition.contains(&p.id);
        if coalition {
            favour = true;
        }
        // Senators are regional and less whipped; add noise.
        let base = if favour {
            if coalition { 0.84 } else { 0.78 }
        } else {
            0.05
        };
        let fy = p.senate_seats as f32 * (base + rng.range_f32(-0.10, 0.10)).clamp(0.0, 1.0);
        yes += fy;
    }
    (yes >= (SENATE_SEATS / 2 + 1) as f32, yes.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formation_yields_majority() {
        let mut parties = crate::parties::default_parties();
        // Synthetic seats.
        let seats = [26u32, 24, 20, 18, 16, 10, 8, 6, 5, 4, 4, 3, 3, 2, 1];
        for (p, s) in parties.iter_mut().zip(seats) {
            p.seats = s;
        }
        let mut rng = Rng::new(11);
        let f = form_government(&mut parties, 10, &mut rng);
        let g = f.govt.expect("a coalition should form");
        let total: u32 = g.coalition.iter().map(|p| parties[*p].seats).sum();
        assert!(total >= MAJORITY);
        assert_eq!(g.ministers.len(), 12);
    }
}
