//! The micro-population: 4,000 weighted citizens with sentiment rules.

use crate::parties::Party;
use crate::press::Story;
use crate::rng::Rng;
use crate::world::{NISSUES, NPARTIES, NREGIONS, REGIONS, REGION_POP};

/// Relative economic mood per province (national average = 0). Order = REGIONS.
const REGION_ECON_BIAS: [f32; NREGIONS] = [
    -0.04, // Groningen (gasquake legacy, lower income)
    -0.03, // Friesland
    -0.02, // Drenthe
     0.02, // Flevoland
    -0.005, // Overijssel
     0.015, // Gelderland
     0.05, // Utrecht
     0.05, // Noord-Holland
     0.025, // Zuid-Holland
    -0.03, // Zeeland
     0.025, // Noord-Brabant
    -0.02, // Limburg
];

#[derive(Clone)]
pub struct Citizen {
    pub id: u32,
    pub weight: f32,
    pub age: u16,
    pub region: u8,
    pub education: u8,
    pub income_decile: u8,
    pub sector: u8,
    pub union_member: bool,
    pub renter: bool,
    pub openness: f32,
    pub conscientiousness: f32,
    pub extraversion: f32,
    pub agreeableness: f32,
    pub neuroticism: f32,
    pub media: u8, // 0 paper subscriber, 1 online, 2 social-first, 3 tv, 4 foreign
    pub salience: [f32; NISSUES],
    pub position: [f32; NISSUES],
    pub affinity: [f32; NPARTIES],
    pub leader_warmth: [f32; NPARTIES],
    pub trust_gov: f32,
    pub trust_press: f32,
    pub satisfaction: f32,
    pub anger: f32,
    pub hope: f32,
    pub fear: f32,
    pub turnout: f32,
    pub habit_party: i8,
    pub econ_perception: f32,
    pub censorship_awareness: f32,
}

impl Citizen {
    /// Probability of voting for each party, from affinities, leader warmth and a campaign shift.
    pub fn vote_probs(&self, campaign_effect: &[f32; NPARTIES]) -> [f32; NPARTIES] {
        let mut utility = [0.0f32; NPARTIES];
        let mut max = f32::NEG_INFINITY;
        for p in 0..NPARTIES {
            let mut u = self.affinity[p] + 0.28 * self.leader_warmth[p] + campaign_effect[p];
            if self.habit_party == p as i8 {
                u += 0.55;
            }
            if self.neuroticism > 0.1 && self.fear > 0.5 {
                u += 0.10 * (self.trust_gov - 0.5);
            }
            utility[p] = u;
            if u > max {
                max = u;
            }
        }
        let mut probs = [0.0f32; NPARTIES];
        let mut sum = 0.0;
        for p in 0..NPARTIES {
            let e = ((utility[p] - max) / 0.10).exp();
            probs[p] = e;
            sum += e;
        }
        for x in probs.iter_mut() {
            *x /= sum.max(1e-9);
        }
        probs
    }

    fn apply_story(&mut self, s: &Story, rng: &mut Rng) {
        let attention = 0.55 + 0.25 * self.openness + 0.15 * self.salience[s.topic];
        let scale = (0.04 * attention).clamp(0.005, 0.12);
        // Salience of the covered topic rises.
        self.salience[s.topic] = (self.salience[s.topic] + scale).min(3.0);
        // Government evaluation moves with the tone of the story.
        self.trust_gov = (self.trust_gov + 0.005 * s.tone_gov * attention).clamp(0.0, 1.0);
        if s.tone_gov < -0.3 {
            self.anger = (self.anger + 0.005 * attention).clamp(0.0, 1.0);
        }
        if s.tone_gov > 0.3 {
            self.hope = (self.hope + 0.008 * attention).clamp(0.0, 1.0);
            // Good news cools anger as well as lifting hope.
            self.anger = (self.anger - 0.006 * attention).clamp(0.0, 1.0);
        }
        if let Some(p) = s.target_party {
            if p < NPARTIES {
                let cred = 0.5 + 0.5 * self.trust_press;
                self.affinity[p] = (self.affinity[p] + 0.030 * s.tone_target * attention * cred)
                    .clamp(0.0, 1.6);
                self.leader_warmth[p] =
                    (self.leader_warmth[p] + 0.020 * s.tone_target * attention).clamp(0.0, 1.5);
            }
        }
        // A documented scandal dents trust in the press; it does not destroy it.
        if s.section == "Scandal" && rng.chance(0.04 * attention) {
            self.trust_press = (self.trust_press - 0.006).clamp(0.05, 0.98);
        }
        // Credible, non-sensational reporting slowly rebuilds confidence in the press.
        if s.tone_gov.abs() < 0.35 && rng.chance(0.08 * attention) {
            self.trust_press = (self.trust_press + 0.002).clamp(0.05, 0.98);
        }
    }
}

pub fn generate_population(rng: &mut Rng, n: usize, parties: &[Party]) -> Vec<Citizen> {
    // CBS 2026 population of the Netherlands (18,130,208) divided over the micro-citizens.
    let weight = 18_130_208.0 / n as f32;
    let mut out = Vec::with_capacity(n);
    for id in 0..n {
        let region = rng.weighted(&REGION_POP) as u8;
        let age = 18 + rng.below(73) as u16;
        let education = match rng.below(100) {
            0..=34 => 0,
            35..=69 => 1,
            70..=89 => 2,
            _ => 3,
        };
        let income_decile = (rng.below(10) as u8).min(9);
        let sector = rng.below(11) as u8;
        let union_member = rng.chance(if matches!(sector, 2 | 4 | 8 | 9) { 0.4 } else { 0.15 });
        let renter = rng.chance(if age < 35 { 0.65 } else { 0.35 });
        let openness = rng.range_f32(0.1, 0.95);
        let conscientiousness = rng.range_f32(0.1, 0.95);
        let extraversion = rng.range_f32(0.1, 0.95);
        let agreeableness = rng.range_f32(0.1, 0.95);
        let neuroticism = rng.range_f32(0.1, 0.95);
        let media = match rng.below(100) {
            0..=14 => 0,
            15..=44 => 1,
            45..=74 => 2,
            75..=89 => 3,
            _ => 4,
        };
        let mut salience = [0.0f32; NISSUES];
        for s in salience.iter_mut() {
            *s = 0.35 + rng.f32() * 0.8;
        }
        // Issue positions: draw an anchor party by its support share and scatter the
        // citizen around that party's platform, so the electorate's initial party
        // support reproduces the Dutch baseline distribution (ENP ~8) instead of
        // collapsing to near-uniform with 15 parties.
        let mut anchor = 0usize;
        let pick = rng.f32() * parties.iter().map(|p| p.base_support.max(1e-4)).sum::<f32>();
        let mut acc = 0.0f32;
        for (pi, p) in parties.iter().enumerate() {
            acc += p.base_support.max(1e-4);
            if pick <= acc {
                anchor = pi;
                break;
            }
        }
        let mut position = [50.0f32; NISSUES];
        for j in 0..NISSUES {
            // Higher position = more public/progressive on most axes.
            position[j] = (parties[anchor].positions[j] + rng.gauss() * 7.0).clamp(0.0, 100.0);
        }
        let mut affinity = [0.0f32; NPARTIES];
        for (p, party) in parties.iter().enumerate() {
            let mut dist2 = 0.0;
            for j in 0..NISSUES {
                let d = position[j] - party.positions[j];
                dist2 += d * d * (0.5 + salience[j] * 0.5);
            }
            let dist = (dist2 / NISSUES as f32).sqrt();
            affinity[p] = ((1.0 - dist / 30.0).clamp(0.02, 1.0)).powf(3.0)
                * (0.85 + rng.f32() * 0.3);
        }
        // Party identification: most citizens start with a habitual party drawn from the
        // support baseline (the anchored party), the rest are floating voters.
        let habit_party = if rng.chance(0.93) {
            anchor as i8
        } else {
            -1
        };
        let mut leader_warmth = [0.0f32; NPARTIES];
        for p in 0..NPARTIES {
            leader_warmth[p] = affinity[p] * 0.8 + 0.08;
        }
        let trust_press = 0.48 + 0.25 * (1.0 - neuroticism * 0.4) + rng.gauss() * 0.08;
        let turnout = (0.58 + 0.25 * education as f32 * 0.33 + 0.2 * conscientiousness
            - 0.1 * (1.0 - age as f32 / 90.0) * 0.0)
            .clamp(0.35, 0.95);
        out.push(Citizen {
            id: id as u32,
            weight,
            age,
            region,
            education,
            income_decile,
            sector,
            union_member,
            renter,
            openness: openness.clamp(0.0, 1.0),
            conscientiousness: conscientiousness.clamp(0.0, 1.0),
            extraversion: extraversion.clamp(0.0, 1.0),
            agreeableness: agreeableness.clamp(0.0, 1.0),
            neuroticism: neuroticism.clamp(0.0, 1.0),
            media,
            salience,
            position,
            affinity,
            leader_warmth,
            trust_gov: (0.50 + rng.gauss() * 0.08).clamp(0.0, 1.0),
            trust_press: trust_press.clamp(0.0, 1.0),
            satisfaction: (0.50 + rng.gauss() * 0.08).clamp(0.0, 1.0),
            anger: rng.range_f32(0.05, 0.25),
            hope: rng.range_f32(0.3, 0.7),
            fear: rng.range_f32(0.1, 0.35),
            turnout,
            habit_party,
            econ_perception: 0.5,
            censorship_awareness: rng.range_f32(0.0, 0.2),
        });
    }
    out
}

/// Weighted poll share for each party (soft probability across all citizens).
pub fn support_shares(citizens: &[Citizen], parties: &[Party]) -> [f32; NPARTIES] {
    let campaign = [0.0f32; NPARTIES];
    let mut shares = [0.0f32; NPARTIES];
    let mut total = 0.0f32;
    for c in citizens {
        let probs = c.vote_probs(&campaign);
        let weight = c.weight * c.turnout;
        for p in 0..NPARTIES {
            shares[p] += weight * probs[p];
        }
        total += weight;
    }
    for s in shares.iter_mut() {
        *s /= total.max(1e-9);
    }
    // Blend a little of the party's own baseline less; the model is citizens.
    let _ = parties;
    shares
}

pub fn regional_shares(citizens: &[Citizen]) -> [[f32; NPARTIES]; NREGIONS] {
    let mut out = [[0.0f32; NPARTIES]; NREGIONS];
    let mut totals = [0.0f32; NREGIONS];
    let campaign = [0.0f32; NPARTIES];
    for c in citizens {
        let r = c.region as usize;
        let probs = c.vote_probs(&campaign);
        let w = c.weight * c.turnout;
        for p in 0..NPARTIES {
            out[r][p] += w * probs[p];
        }
        totals[r] += w;
    }
    for r in 0..NREGIONS {
        for p in 0..NPARTIES {
            out[r][p] /= totals[r].max(1e-9);
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct RegionAggregate {
    pub population: f32,
    pub approval: f32,
    pub econ_perception: f32,
    pub press_trust: f32,
    pub anger: f32,
    pub censorship_awareness: f32,
    pub turnout: f32,
    pub top_issue: usize,
    pub top_issue_score: f32,
}

/// Regional KPI aggregates from the weighted citizens, one pass.
pub fn region_aggregates(citizens: &[Citizen]) -> [RegionAggregate; NREGIONS] {
    let mut weight = [0.0f32; NREGIONS];
    let mut trust = [0.0f32; NREGIONS];
    let mut econ = [0.0f32; NREGIONS];
    let mut press = [0.0f32; NREGIONS];
    let mut anger = [0.0f32; NREGIONS];
    let mut cens = [0.0f32; NREGIONS];
    let mut turnout = [0.0f32; NREGIONS];
    let mut sal = [[0.0f32; NISSUES]; NREGIONS];
    for c in citizens {
        let r = c.region as usize;
        let w = c.weight;
        weight[r] += w;
        trust[r] += w * c.trust_gov;
        econ[r] += w * c.econ_perception;
        press[r] += w * c.trust_press;
        anger[r] += w * c.anger;
        cens[r] += w * c.censorship_awareness;
        turnout[r] += w * c.turnout;
        for t in 0..NISSUES {
            sal[r][t] += w * c.salience[t];
        }
    }
    let mut out = [RegionAggregate {
        population: 0.0,
        approval: 0.0,
        econ_perception: 0.0,
        press_trust: 0.0,
        anger: 0.0,
        censorship_awareness: 0.0,
        turnout: 0.0,
        top_issue: 0,
        top_issue_score: 0.0,
    }; NREGIONS];
    for r in 0..NREGIONS {
        let w = weight[r].max(1e-6);
        let mut top = 0usize;
        let mut top_score = f32::NEG_INFINITY;
        for t in 0..NISSUES {
            let s = sal[r][t] / w;
            if s > top_score {
                top_score = s;
                top = t;
            }
        }
        out[r] = RegionAggregate {
            population: weight[r],
            approval: trust[r] / w,
            econ_perception: econ[r] / w,
            press_trust: press[r] / w,
            anger: anger[r] / w,
            censorship_awareness: cens[r] / w,
            turnout: turnout[r] / w,
            top_issue: top,
            top_issue_score: top_score,
        };
    }
    out
}

/// Mean government trust per region in one pass.
pub fn region_trusts(citizens: &[Citizen]) -> [f32; NREGIONS] {
    let mut num = [0.0f32; NREGIONS];
    let mut den = [0.0f32; NREGIONS];
    for c in citizens {
        let r = c.region as usize;
        num[r] += c.weight * c.trust_gov;
        den[r] += c.weight;
    }
    let mut out = [0.0f32; NREGIONS];
    for r in 0..NREGIONS {
        out[r] = num[r] / den[r].max(1e-6);
    }
    out
}

pub fn mean_trust(citizens: &[Citizen]) -> f32 {
    let mut num = 0.0;
    let mut den = 0.0;
    for c in citizens {
        num += c.weight * c.trust_gov;
        den += c.weight;
    }
    num / den.max(1e-9)
}

pub fn mean_metric(citizens: &[Citizen], f: impl Fn(&Citizen) -> f32) -> f32 {
    let mut num = 0.0;
    let mut den = 0.0;
    for c in citizens {
        num += c.weight * f(c);
        den += c.weight;
    }
    num / den.max(1e-9)
}

#[derive(Clone)]
pub struct ReadingOutcome {
    pub reads: Vec<f32>,
    pub engagement: Vec<f32>,
    pub audience: f32,
}

/// One day of reading, lived experience, conversation and appraisal.
#[allow(clippy::too_many_arguments)]
pub fn citizen_day(
    citizens: &mut [Citizen],
    stories: &[Story],
    extra: &[Story],
    economy_approval: f32,
    day: u32,
    blank_notice: bool,
    rng: &mut Rng,
) -> ReadingOutcome {
    let mut reads = vec![0.0f32; stories.len()];
    let mut engagement = vec![0.0f32; stories.len()];
    let mut audience = 0.0f32;
    let n = citizens.len().max(1);
    for i in 0..citizens.len() {
        let talk = rng.chance(0.35);
        audience += citizens[i].weight;
        let j = if talk && n > 1 { rng.below(n) } else { i };
        let other: Option<(f32, u8)> = if talk && j != i {
            Some((citizens[j].trust_gov, citizens[j].media))
        } else {
            None
        };
        let c = &mut citizens[i];
        // Copy the campaign-free probabilities; reading is by media diet.
        let read_n = match c.media {
            0 => 4,
            1 => 3,
            2 => 2,
            3 => 1,
            _ => 1,
        };
        let pool_is_stories = c.media != 4 || extra.is_empty();
        let pool: &[Story] = if pool_is_stories { stories } else { extra };
        if !pool.is_empty() {
            let plen = pool.len().min(12);
            // Base appeal of each story for this citizen; position and picking are applied
            // cheaply on top of this once per read.
            let mut base = [0.0f32; 12];
            for idx in 0..plen {
                let s = &pool[idx];
                let pos_boost = if idx == 0 {
                    1.35
                } else if idx < 3 {
                    1.1
                } else {
                    0.95
                };
                let interest = 0.35 + c.salience[s.topic % NISSUES];
                let mood_pull = if s.tone_gov < -0.3 {
                    0.10 + 0.12 * c.anger + 0.10 * c.neuroticism
                } else if s.tone_gov > 0.2 {
                    0.15 + 0.3 * c.hope
                } else {
                    0.1
                };
                let world_pull = if s.section == "World" {
                    0.35 * c.openness
                } else {
                    0.0
                };
                base[idx] = pos_boost * interest * (0.75 + mood_pull + world_pull);
            }
            let mut picked = [0usize; 8];
            let mut np = 0usize;
            for _ in 0..read_n.min(plen) {
                let mut weights = base;
                for idx in picked[..np].iter() {
                    weights[*idx] = 0.0;
                }
                let total: f32 = weights[..plen].iter().sum();
                if total <= 1e-6 {
                    break;
                }
                let mut x = rng.f32() * total;
                let mut idx = plen - 1;
                for k in 0..plen {
                    x -= weights[k];
                    if x <= 0.0 {
                        idx = k;
                        break;
                    }
                }
                picked[np] = idx;
                np += 1;
                c.apply_story(&pool[idx], rng);
                if pool_is_stories && idx < reads.len() {
                    reads[idx] += c.weight;
                    // Reader engagement: how well the story fits the citizen's interests
                    // and mood. The editor model is trained on this signal.
                    let s = &pool[idx];
                    let tone_fit = if s.tone_gov < -0.3 {
                        0.85 + 0.30 * c.anger
                    } else if s.tone_gov > 0.2 {
                        0.85 + 0.35 * c.hope
                    } else {
                        0.80
                    };
                    let fit = (0.35 + c.salience[s.topic % NISSUES])
                        * tone_fit
                        * (0.8 + 0.2 * c.openness);
                    engagement[idx] += c.weight * fit;
                }
            }
        }
        // Lived experience anchors opinion to the economy, with reversion to a baseline.
        let lived = economy_approval - 0.5;
        let baseline_trust = 0.38 + 0.20 * economy_approval;
        c.trust_gov = (c.trust_gov + 0.03 * (baseline_trust - c.trust_gov)
            + 0.002 * lived)
            .clamp(0.0, 1.0);
        // Trust in the press has a personal baseline: it falls on scandals and censorship
        // (seen or suspected) but is not a one-way ratchet — the young, educated and
        // foreign-media readers settle a little higher, the suspicious a little lower.
        let press_base = (0.52
            + 0.030 * c.education as f32
            - 0.090 * c.neuroticism
            + 0.050 * ((c.media == 4) as i32 as f32))
            .clamp(0.30, 0.70);
        c.trust_press = (c.trust_press + 0.015 * (press_base - c.trust_press)).clamp(0.05, 0.98);
        // Censorship awareness fades slowly unless renewed by a fresh blank window.
        c.censorship_awareness = (c.censorship_awareness * 0.994).clamp(0.0, 1.0);
        // Regional economies differ around the national mood (Randstad and Brainport above
        // average, peripheral provinces below it).
        let regional_econ =
            (economy_approval + REGION_ECON_BIAS[(c.region as usize) % NREGIONS]).clamp(0.0, 1.0);
        c.econ_perception = (c.econ_perception + 0.02 * (regional_econ - c.econ_perception))
            .clamp(0.0, 1.0);
        // Turnout is not fixed: distrust depresses it, anger and a close race lift it.
        let turnout_target = (0.69 + 0.18 * c.trust_gov + 0.06 * c.anger).clamp(0.55, 0.90);
        c.turnout = (c.turnout + 0.004 * (turnout_target - c.turnout)).clamp(0.40, 0.96);
        c.satisfaction = (c.satisfaction + 0.004 * lived).clamp(0.0, 1.0);
        c.anger = (c.anger * 0.970 + 0.003).clamp(0.0, 1.0);
        c.hope = (c.hope * 0.99 + 0.005).clamp(0.0, 1.0);
        c.fear = (c.fear * 0.99 + 0.002).clamp(0.0, 1.0);
        if c.anger > 0.55 && rng.chance(0.01) {
            c.trust_gov = (c.trust_gov - 0.02).clamp(0.0, 1.0);
        }
        // Word of mouth with a random fellow citizen.
        if let Some((other_trust, other_media)) = other {
            c.trust_gov = (c.trust_gov + 0.03 * (other_trust - c.trust_gov)).clamp(0.0, 1.0);
            let other_topic = (rng.below(NISSUES)) as usize;
            c.salience[other_topic] =
                (c.salience[other_topic] + 0.015 * (0.5 + c.agreeableness)).min(3.0);
            let _ = other_media;
        }
        // Censorship is noticed mainly by the connected, educated and suspicious.
        if blank_notice {
            let p = 0.12 + 0.12 * c.education as f32 + 0.18 * ((c.media == 4) as i32 as f32);
            if rng.chance(p) {
                c.censorship_awareness = (c.censorship_awareness + 0.10).clamp(0.0, 1.0);
                c.trust_press = (c.trust_press - 0.025).clamp(0.05, 0.98);
                c.trust_gov = (c.trust_gov - 0.025).clamp(0.0, 1.0);
                c.anger = (c.anger + 0.04).clamp(0.0, 1.0);
            }
        }
        // Slight normalisation of salience so it stays bounded (weekly is enough).
        if day % 7 == 0 {
            let sum: f32 = c.salience.iter().sum();
            if sum > 20.0 {
                for s in c.salience.iter_mut() {
                    *s *= 20.0 / sum;
                }
            }
        }
    }
    ReadingOutcome {
        reads,
        engagement,
        audience,
    }
}

pub fn region_name(r: u8) -> &'static str {
    REGIONS[r as usize % NREGIONS]
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::parties::default_parties;
    use crate::rng::Rng;

    #[test]
    fn initial_support_tracks_baseline() {
        let parties = default_parties();
        let mut rng = Rng::new(42);
        let pop = generate_population(&mut rng, 2000, &parties);
        let shares = support_shares(&pop, &parties);
        let enp = 1.0 / shares.iter().map(|s| s * s).sum::<f32>();
        let mut habits = 0;
        for c in &pop {
            if c.habit_party >= 0 {
                habits += 1;
            }
        }
        assert!(habits > 1700 / 2);
        assert!(shares.iter().all(|x| x.is_finite()));
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 0.01);
        // PRO (index 4) is the largest party at the seed; ENP stays close to the
        // Peilingwijzer baseline (9.5) and well below the 15-party uniform ceiling.
        let top = shares.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(top, 4);
        assert!(enp > 8.0 && enp < 11.0, "enp {enp}");
    }
}
