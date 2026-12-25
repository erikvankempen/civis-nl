//! The Civis Gazette: story selection, censorship and the daily edition.

use crate::rng::Rng;
use crate::world::{ISSUES, NEWSPAPER};

#[derive(Clone)]
pub struct Story {
    pub topic: usize,
    pub section: &'static str,
    pub headline: String,
    pub body: String,
    pub tone_gov: f32,
    pub target_party: Option<usize>,
    pub tone_target: f32,
    pub weight: f32,
    pub sensitive: bool,
}

#[derive(Clone)]
pub struct Edition {
    pub stories: Vec<Story>,
    pub censored: u32,
    pub blank_notice: bool,
    pub markdown: String,
    pub censored_story: Option<Story>,
}

#[derive(Clone)]
pub struct Press {
    pub subscribers: f32,
    pub trust: f32,
    pub sensationalism: f32,
    pub govt_bias: f32,
    pub total_censored: u32,
    pub editions: u32,
}

impl Press {
    pub fn new() -> Self {
        Self {
            subscribers: 60_000.0,
            trust: 0.62,
            sensationalism: 0.45,
            govt_bias: 0.0,
            total_censored: 0,
            editions: 0,
        }
    }

    /// Select stories, apply censorship and render the edition.
    #[allow(clippy::too_many_arguments)]
    pub fn make_edition(
        &mut self,
        rng: &mut Rng,
        day: u32,
        candidates: &[Story],
        approval: f32,
        democracy: f32,
        press_freedom: f32,
        no_censor: bool,
        poll_line: &str,
    ) -> Edition {
        let mut scored: Vec<usize> = (0..candidates.len()).collect();
        let score = |s: &Story, sens: f32, bias: f32| -> f32 {
            let sensation = if s.section == "Scandal" || s.tone_gov < -0.4 {
                0.35 * sens
            } else {
                0.0
            };
            s.weight + sensation + 0.12 * bias * s.tone_gov
        };
        scored.sort_by(|a, b| {
            score(&candidates[*b], self.sensationalism, self.govt_bias)
                .total_cmp(&score(&candidates[*a], self.sensationalism, self.govt_bias))
        });
        let chosen: Vec<Story> = scored
            .iter()
            .take(5)
            .map(|i| candidates[*i].clone())
            .collect();
        self.assemble_edition(
            rng,
            day,
            chosen,
            approval,
            democracy,
            press_freedom,
            no_censor,
            poll_line,
        )
    }

    /// Lay out an already-chosen set of stories: censorship, blank note, edition text, business.
    #[allow(clippy::too_many_arguments)]
    pub fn assemble_edition(
        &mut self,
        rng: &mut Rng,
        day: u32,
        mut chosen: Vec<Story>,
        approval: f32,
        democracy: f32,
        press_freedom: f32,
        no_censor: bool,
        poll_line: &str,
    ) -> Edition {
        // Government pressure: high when approval is low, democracy is already weak, or
        // the government is hostile to the press.
        let pressure = 0.02
            + ((55.0 - approval).max(0.0) / 100.0) * 0.55
            + ((75.0 - democracy).max(0.0) / 100.0) * 0.5
            + ((65.0 - press_freedom).max(0.0) / 100.0) * 0.4;
        let mut censored = 0u32;
        let mut censored_story = None;
        if !no_censor && rng.chance(pressure) {
            if let Some(pos) = chosen
                .iter()
                .position(|s| s.tone_gov < -0.25 || (s.section == "Scandal" && s.sensitive))
            {
                let s = chosen.remove(pos);
                censored_story = Some(s);
                censored += 1;
                self.total_censored += 1;
            }
        }
        let blank_notice = censored > 0 && rng.chance(0.42);
        if blank_notice {
            chosen.insert(
                chosen.len().min(1),
                Story {
                    topic: 12,
                    section: "Notice",
                    headline: "A note from the editor".to_string(),
                    body: "A column intended for this edition has been withdrawn. The Gazette's \
                           legal advisers are in correspondence with the authorities. We will \
                           publish what can be published."
                        .to_string(),
                    tone_gov: -0.35,
                    target_party: None,
                    tone_target: 0.0,
                    weight: 0.0,
                    sensitive: false,
                },
            );
        }

        let date = crate::world::date_label(day);
        let mut md = String::new();
        md.push_str(&format!("# {}\n\n## {}\n\n", NEWSPAPER, date));
        let edition_no = 1 + day;
        md.push_str(&format!(
            "No. {} · Crownburg · Price 2.50 · {} pages\n\n",
            edition_no,
            if rng.chance(0.1) { 24 } else { 16 }
        ));
        if let Some(lead) = chosen.first() {
            md.push_str(&format!(
                "### {}\n\n**{}**\n\n{}\n\n",
                lead.headline, lead.section, lead.body
            ));
        }
        md.push_str(&format!("\n> Poll watch: {}\n\n", poll_line));
        if blank_notice {
            md.push_str("\n> **[A column is blank.]**\n\n");
        }
        md.push_str("---\n\n## Inside\n\n");
        for s in chosen.iter().skip(1) {
            md.push_str(&format!(
                "### {}\n\n*{}* — {}\n\n{}\n\n",
                s.headline, s.section, ISSUES[s.topic % ISSUES.len()], s.body
            ));
        }
        md.push_str("---\n\n## Weather & notices\n\nLight rain in the west, brighter in the east. \
                     Tonight in parliament: the order paper; in the courts: a sentencing.\n\n");

        self.editions += 1;
        // Business: readers stay for relevance; trust depends on what they read.
        self.subscribers = (self.subscribers
            + 24.0 * (self.trust - 0.5)
            - 0.02 * self.sensationalism * self.subscribers * 0.01
            + rng.gauss() * 15.0)
            .max(5_000.0);
        self.trust = (self.trust + 0.001 * (0.55 - self.trust) - 0.01 * self.sensationalism
            + rng.gauss() * 0.002)
            .clamp(0.0, 1.0);

        Edition {
            stories: chosen,
            censored,
            blank_notice,
            markdown: md,
            censored_story,
        }
    }
}

fn pick<'a, T>(rng: &mut Rng, xs: &'a [T]) -> &'a T {
    &xs[rng.below(xs.len())]
}

pub fn economy_story(
    rng: &mut Rng,
    growth: f32,
    inflation: f32,
    unemployment: f32,
    approval: f32,
) -> Story {
    let bad = growth < 0.012 || inflation > 0.03 || unemployment > 0.065;
    let tone = if bad { -0.55 } else { 0.35 };
    let headline = if bad {
        format!(
            "Economy cools as growth hits {:.1}% and joblessness reaches {:.1}%",
            growth * 100.0,
            unemployment * 100.0
        )
    } else {
        format!(
            "Growth steady at {:.1}% as inflation holds near {:.1}%",
            growth * 100.0,
            inflation * 100.0
        )
    };
    let body = format!(
        "The Statistics Office reported growth of {:.1}% and inflation of {:.1}%. Ministers \
         pointed to {} while the opposition blamed the government's record. Government \
         approval stands at {:.0}%.",
        growth * 100.0,
        inflation * 100.0,
        if bad {
            "external shocks and a tough global quarter"
        } else {
            "steady investment and calm prices"
        },
        approval
    );
    Story {
        topic: if bad { 1 } else { 15 },
        section: "Economy",
        headline,
        body,
        tone_gov: tone,
        target_party: None,
        tone_target: 0.0,
        weight: if bad { 0.95 } else { 0.65 },
        sensitive: false,
    }
}

pub fn government_story(
    rng: &mut Rng,
    day: u32,
    pm_name: &str,
    approval: f32,
    passed: bool,
) -> Story {
    let tone = ((50.0 - approval) / 100.0).clamp(-0.35, 0.35);
    let headlines = [
        format!("Prime Minister {} faces questions over cabinet priorities", pm_name),
        format!("Cabinet meets as approval sits at {:.0}%", approval),
        format!("Minister defends government record in the chamber"),
    ];
    let body = format!(
        "{} The government's programme remains contested in parliament, where the opposition \
         demanded a fresh vote. A bill {} this week. Approval now stands at {:.0}%.",
        pick(rng, &headlines),
        if passed { "cleared the chamber" } else { "was delayed" },
        approval
    );
    Story {
        topic: *pick(rng, &[1usize, 3, 5, 11, 15]),
        section: "Politics",
        headline: headlines[rng.below(headlines.len())].clone(),
        body,
        tone_gov: tone,
        target_party: None,
        tone_target: 0.0,
        weight: 0.7,
        sensitive: false,
    }
}

pub fn campaign_story(
    rng: &mut Rng,
    party_name: &str,
    party_idx: usize,
    focus_issue: usize,
    tone_word: &str,
    day: u32,
) -> Story {
    let issue = ISSUES[focus_issue % ISSUES.len()];
    let headlines = [
        format!("{} puts {} at the centre of its campaign", party_name, issue.to_lowercase()),
        format!("{} warns of a choice on {}", party_name, issue.to_lowercase()),
        format!("Campaign trail: {} makes its pitch on {}", party_name, issue.to_lowercase()),
    ];
    let body = format!(
        "In a \u{201c}{}\u{201d} speech, the leader of {} made {} the day's theme, with {} days \
         left before polling day. Campaign spending by the party has reached the regulated limit \
         for the final stretch.",
        tone_word, party_name, issue.to_lowercase(), (1500u32.saturating_sub(day)) % 45
    );
    Story {
        topic: focus_issue % ISSUES.len(),
        section: "Campaign",
        headline: headlines[rng.below(headlines.len())].clone(),
        body,
        tone_gov: 0.0,
        target_party: Some(party_idx),
        tone_target: if tone_word == "hopeful" { 0.15 } else { 0.05 },
        weight: 0.55,
        sensitive: false,
    }
}

pub fn scandal_story(rng: &mut Rng, party_idx: usize, party_name: &str, minister: &str) -> Story {
    let kinds = [
        format!("Minister {} faces questions over expenses", minister),
        format!("Leaked memo embarrasses {}", party_name),
        format!("Audit office opens inquiry into {}", party_name),
    ];
    let body = format!(
        "Documents seen by this newspaper suggest that {} may have misled the chamber about \
         departmental spending. {} says the claims are \u{201c}politically motivated\u{201d}. \
         Opposition parties have called for a committee inquiry.",
        minister, party_name
    );
    Story {
        topic: 11,
        section: "Scandal",
        headline: kinds[rng.below(kinds.len())].clone(),
        body,
        tone_gov: -0.8,
        target_party: Some(party_idx),
        tone_target: -0.35,
        weight: 1.0,
        sensitive: true,
    }
}

pub fn foreign_story(rng: &mut Rng) -> Story {
    let items = [
        ("Union warns Civis over budget deficit", 1usize, "The Union's finance ministers said the deficit path was under review, stopping short of a formal procedure."),
        ("Border talks resume after a month of tension", 6usize, "Negotiators met across the frontier as humanitarian agencies warned of growing pressure."),
        ("Energy prices jump after foreign supply outage", 8usize, "Benchmark prices rose sharply, feeding into pump and heating bills before the winter."),
        ("International press-freedom index reports global slide", 12usize, "The annual report names legal pressure on newsrooms as the fastest-growing concern."),
        ("Trade talks hang over the government's autumn statement", 10usize, "Foreign partners want movement on tariffs before the next ministerial round."),
    ];
    let (h, topic, body) = items[rng.below(items.len())];
    Story {
        topic,
        section: "World",
        headline: h.to_string(),
        body: format!("{} The government said it was monitoring the situation; the opposition demanded a statement in parliament.", body),
        tone_gov: 0.0,
        target_party: None,
        tone_target: 0.0,
        weight: 0.6,
        sensitive: false,
    }
}

pub fn human_story(rng: &mut Rng) -> Story {
    let items = [
        ("Crownburg shelter reopens after renovation", "Volunteers handed out blankets as the doors opened on the new season.", 15usize),
        ("Harbour festival draws record crowds", "Organisers estimated a hundred thousand visitors over the weekend.", 15usize),
        ("Teachers warn of staff shortages", "Head teachers said vacancies were hardest to fill in the north and in the capital.", 3usize),
        ("Renters stage protests in three cities", "Tenant groups demanded a cap on annual increases.", 5usize),
        ("Local hospital opens new emergency wing", "The wing will cut waiting times, the board said, though staffed beds remain short.", 2usize),
    ];
    let (h, body, topic) = items[rng.below(items.len())];
    Story {
        topic,
        section: "Society",
        headline: h.to_string(),
        body: body.to_string(),
        tone_gov: if topic == 5 || topic == 3 { -0.15 } else { 0.1 },
        target_party: None,
        tone_target: 0.0,
        weight: 0.42,
        sensitive: false,
    }
}
