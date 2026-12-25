//! The Civis world: daily loop, campaigns, elections, policy, press and learning.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::economy::Economy;
use crate::elections::{run_election, run_regional, seats_from_shares};
use crate::government::{form_government, propose_bill, vote_chamber, vote_senate, Government};
use crate::neural::{party_features, ForecastNet, PartyNets, TONES};
use crate::parties::{default_parties, update_support, Party};
use crate::people::{
    citizen_day, generate_population, mean_metric, mean_trust, regional_shares, support_shares,
    Citizen,
};
use crate::press::{
    campaign_story, economy_story, foreign_story, government_story, human_story, scandal_story,
    Edition, Press, Story,
};
use crate::rng::Rng;
use crate::world::{
    date_file, date_label, ISSUES, NPARTIES, NREGIONS, REGIONS, WEEKDAYS,
};

#[derive(Clone)]
pub struct Config {
    pub seed: u64,
    pub days: u32,
    pub population: usize,
    pub out_dir: PathBuf,
    pub quiet: bool,
    pub first_election_day: u32,
    pub no_censor: bool,
    pub freeze_nets: bool,
    pub learning_rate: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 2027,
            days: 365,
            population: 4000,
            out_dir: PathBuf::from("runs/default"),
            quiet: false,
            first_election_day: 45,
            no_censor: false,
            freeze_nets: false,
            learning_rate: 0.002,
        }
    }
}

pub struct Simulation {
    pub cfg: Config,
    pub rng: Rng,
    pub day: u32,
    pub parties: Vec<Party>,
    pub citizens: Vec<Citizen>,
    pub policy: [f32; 16],
    pub economy: Economy,
    pub press: Press,
    pub govt: Option<Government>,
    pub chamber: [u32; NPARTIES],
    pub senate: [u32; NPARTIES],
    pub regional_councils: [[u32; NPARTIES]; NREGIONS],
    pub next_election_day: u32,
    pub campaign_start: u32,
    pub next_midterm: u32,
    pub democracy: f32,
    pub press_freedom: f32,
    pub unrest: f32,
    pub party_nets: Vec<PartyNets>,
    pub forecast_nets: Vec<ForecastNet>,
    pub campaign_effect: [f32; NPARTIES],
    pub pending_stories: Vec<Story>,
    pub journal: String,
    pub events_log: Vec<String>,
    pub opinion_log: Vec<String>,
    pub politics_log: Vec<String>,
    pub elections_log: Vec<String>,
    pub learning_log: Vec<String>,
    pub total_censored: u32,
    pub elections_run: u32,
    pub bills_passed: u32,
    pub bills_failed: u32,
    pub snap_elections: u32,
    pub last_election: Option<String>,
    pub latest_edition: Option<Edition>,
    pub last_censored_today: u32,
    pub last_blank: bool,
    pub forecast_mse: f32,
}

pub fn join_f32(xs: &[f32]) -> String {
    xs.iter()
        .map(|x| format!("{:.1}", x))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Simulation {
    pub fn new(cfg: Config) -> io::Result<Self> {
        fs::create_dir_all(&cfg.out_dir)?;
        fs::create_dir_all(cfg.out_dir.join("editions"))?;
        let mut rng = Rng::new(cfg.seed);
        let mut parties = default_parties();
        let mut pop_rng = rng.derive(101);
        let mut citizens = generate_population(&mut pop_rng, cfg.population, &parties);
        let shares = support_shares(&citizens, &parties);
        update_support(&mut parties, &shares);
        let chamber = seats_from_shares(&shares, 120);
        for (p, s) in parties.iter_mut().zip(chamber) {
            p.seats = s;
        }
        // Initial Senate and regional councils.
        let (mut councils, senate) = run_regional(&citizens, &mut rng.derive(103));
        for p in 0..NPARTIES {
            parties[p].senate_seats = senate[p];
            for r in 0..NREGIONS {
                parties[p].regional_seats[r] = councils[r][p];
            }
        }
        // A caretaker-era initial government formed from the initial standings.
        let mut gov = form_government(&mut parties, 0, &mut rng.derive(102)).govt;
        if let Some(g) = gov.as_mut() {
            g.formation_days = 0;
            g.formed_day = 0;
        }
        // Start policy at the midpoint, nudged toward the first government's agreement.
        let mut policy = [50.0f32; 16];
        if let Some(g) = &gov {
            for j in 0..16 {
                policy[j] = (policy[j] + 0.35 * (g.agreement[j] - policy[j])).clamp(0.0, 100.0);
            }
        }
        let mut party_nets = Vec::new();
        let mut forecast_nets = Vec::new();
        for p in 0..NPARTIES {
            party_nets.push(PartyNets::new(&mut rng.derive(2000 + p as u64), cfg.learning_rate));
        }
        for r in 0..NREGIONS {
            forecast_nets.push(ForecastNet::new(&mut rng.derive(3000 + r as u64)));
        }
        let first_election = cfg.first_election_day.max(1);
        Ok(Self {
            next_election_day: first_election,
            campaign_start: first_election.saturating_sub(45),
            next_midterm: first_election + 730,
            cfg,
            rng,
            day: 0,
            parties,
            citizens,
            policy,
            economy: Economy::new(),
            press: Press::new(),
            govt: gov,
            chamber,
            senate,
            regional_councils: councils,
            democracy: 78.0,
            press_freedom: 80.0,
            unrest: 0.15,
            party_nets,
            forecast_nets,
            campaign_effect: [0.0; NPARTIES],
            pending_stories: Vec::new(),
            journal: String::new(),
            events_log: Vec::new(),
            opinion_log: Vec::new(),
            politics_log: Vec::new(),
            elections_log: Vec::new(),
            learning_log: Vec::new(),
            total_censored: 0,
            elections_run: 0,
            bills_passed: 0,
            bills_failed: 0,
            snap_elections: 0,
            last_election: None,
            latest_edition: None,
            last_censored_today: 0,
            last_blank: false,
            forecast_mse: 1.0,
        })
    }

    pub fn current_approval(&self) -> f32 {
        if let Some(g) = &self.govt {
            g.approval
        } else {
            42.0
        }
    }

    fn mean_trust_region(&self, region: usize) -> f32 {
        let mut num = 0.0f32;
        let mut den = 0.0f32;
        for c in &self.citizens {
            if c.region as usize == region {
                num += c.weight * c.trust_gov;
                den += c.weight;
            }
        }
        num / den.max(1e-6)
    }

    pub fn run(&mut self) -> io::Result<()> {
        self.start()?;
        for _ in 0..self.cfg.days {
            self.tick()?;
        }
        self.write_outputs()?;
        Ok(())
    }

    pub fn start(&mut self) -> io::Result<()> {
        self.write_profiles()?;
        self.journal.push_str(&format!(
            "# Civis — journal\n\nRun seed {} · scenario default-2027\n\n",
            self.cfg.seed
        ));
        Ok(())
    }

    pub fn step(&mut self) -> io::Result<()> {
        self.tick()
    }

    pub fn flush(&mut self) -> io::Result<()> {
        self.write_outputs()
    }

    fn write_profiles(&self) -> io::Result<()> {
        let mut s = String::new();
        s.push_str("# Civis — country and party profiles\n\n");
        s.push_str(&format!(
            "**Republic of Civis.** 380,000 people, six regions: {}. Capital: Crownburg. \
             A parliamentary democracy with a 120-seat Chamber, a 36-seat Senate elected by \
             regional councils, a 12-person cabinet, and King Alderic II.\n\n",
            REGIONS.join(", ")
        ));
        s.push_str(&format!("**Newspaper.** The Civis Gazette, {} initial subscribers.\n\n", self.press.subscribers as u32));
        s.push_str("## Founding parties\n\n");
        for p in &self.parties {
            s.push_str(&format!(
                "- **{} ({})** — leader {}. Initial support {:.1}%. Seats: {}. Senate: {}.\n",
                p.name,
                p.abbr,
                p.leader_name,
                p.poll * 100.0,
                p.seats,
                p.senate_seats
            ));
        }
        s.push_str("\n## Regions\n\n");
        for (r, name) in REGIONS.iter().enumerate() {
            s.push_str(&format!("- **{}** — Regional Council seats: {:?}\n", name, self.regional_councils[r]));
        }
        s.push_str("\n## Policy status quo (0–100 per issue)\n\n");
        for (j, name) in ISSUES.iter().enumerate() {
            s.push_str(&format!("- {}: {:.1}\n", name, self.policy[j]));
        }
        fs::write(self.cfg.out_dir.join("profiles.md"), s)?;
        Ok(())
    }

    fn write_outputs(&self) -> io::Result<()> {
        fs::write(self.cfg.out_dir.join("journal.md"), &self.journal)?;
        fs::write(self.cfg.out_dir.join("events.jsonl"), self.events_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("opinion.jsonl"), self.opinion_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("politics.jsonl"), self.politics_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("elections.jsonl"), self.elections_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("learning.jsonl"), self.learning_log.join("\n"))?;
        let mut a = String::new();
        a.push_str("# The State of Civis — almanac\n\n");
        a.push_str(&format!(
            "Run seed {} after {} days ({}).\n\n",
            self.cfg.seed,
            self.cfg.days,
            date_label(self.cfg.days.saturating_sub(1))
        ));
        a.push_str(&format!("- Democracy Index: {:.1}\n- Press Freedom: {:.1}\n- Government approval: {:.1}%\n", self.democracy, self.press_freedom, self.current_approval()));
        a.push_str(&format!("- Elections held: {}\n- Bills passed: {} / failed: {}\n- Censored stories: {}\n", self.elections_run, self.bills_passed, self.bills_failed, self.total_censored));
        a.push_str(&format!("- Gazette subscribers: {:.0}\n- Forecast net MSE: {:.5}\n\n", self.press.subscribers, self.forecast_mse));
        a.push_str("## Final party standings\n\n");
        for p in &self.parties {
            a.push_str(&format!(
                "- {} ({}) — {:.1}% poll, {} seats, {} senators{}\n",
                p.name,
                p.abbr,
                p.poll * 100.0,
                p.seats,
                p.senate_seats,
                if p.in_government { " · in government" } else { "" }
            ));
        }
        fs::write(self.cfg.out_dir.join("almanac.md"), a)?;
        self.write_web()?;
        Ok(())
    }

    pub fn write_web(&self) -> io::Result<()> {
        let web_dir = self.cfg.out_dir.join("web");
        fs::create_dir_all(&web_dir)?;
        fn esc(s: &str) -> String {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', " ")
                .replace('\r', " ")
        }
        let lead = self.latest_edition.as_ref().and_then(|e| e.stories.first());
        let lead_json = match lead {
            Some(s) => format!(
                "{{\"headline\":\"{}\",\"body\":\"{}\",\"section\":\"{}\"}}",
                esc(&s.headline),
                esc(&s.body),
                esc(s.section)
            ),
            None => "null".to_string(),
        };
        let mut headlines = Vec::new();
        if let Some(ed) = &self.latest_edition {
            for s in ed.stories.iter() {
                headlines.push(format!(
                    "{{\"headline\":\"{}\",\"section\":\"{}\",\"summary\":\"{}\"}}",
                    esc(&s.headline),
                    esc(s.section),
                    esc(&s.body.chars().take(150).collect::<String>())
                ));
            }
        }
        let gov_json = match &self.govt {
            Some(g) => format!(
                "{{\"coalition\":[{}],\"pm\":\"{}\",\"days\":{}}}",
                g.coalition
                    .iter()
                    .map(|p| format!("\"{}\"", self.parties[*p].abbr))
                    .collect::<Vec<_>>()
                    .join(","),
                esc(&g.pm_name),
                self.day.saturating_sub(g.formed_day)
            ),
            None => "null".to_string(),
        };
        let parties_json: Vec<String> = self
            .parties
            .iter()
            .map(|p| {
                format!(
                    "{{\"abbr\":\"{}\",\"name\":\"{}\",\"poll\":{:.4},\"seats\":{},\"senate\":{},\"in_gov\":{}}}",
                    p.abbr,
                    esc(p.name),
                    p.poll,
                    p.seats,
                    p.senate_seats,
                    p.in_government
                )
            })
            .collect();
        let state = format!(
            "{{\"day\":{},\"date\":\"{}\",\"edition_no\":{},\"edition_kicker\":\"Latest edition\",\"lead\":{},\"headlines\":[{}],\"gov\":{},\"approval\":{:.2},\"democracy\":{:.2},\"press_freedom\":{:.2},\"unrest\":{:.3},\"economy\":{{\"growth\":{:.5},\"inflation\":{:.5},\"unemployment\":{:.5},\"debt\":{:.5}}},\"parties\":[{}],\"press\":{{\"subscribers\":{:.0},\"trust\":{:.3},\"censored_total\":{},\"censored_today\":{},\"blank\":{}}},\"next_election_day\":{},\"last_election\":{}}}",
            self.day,
            crate::world::date_label(self.day.saturating_sub(1)),
            self.day,
            lead_json,
            headlines.join(","),
            gov_json,
            self.current_approval(),
            self.democracy,
            self.press_freedom,
            self.unrest,
            self.economy.growth,
            self.economy.inflation,
            self.economy.unemployment,
            self.economy.debt,
            parties_json.join(","),
            self.press.subscribers,
            self.press.trust,
            self.total_censored,
            self.last_censored_today,
            self.last_blank,
            self.next_election_day,
            match &self.last_election {
                Some(s) => format!("\"{}\"", esc(s)),
                None => "null".to_string(),
            }
        );
        fs::write(web_dir.join("state.json"), state)?;
        if let Some(ed) = &self.latest_edition {
            fs::write(web_dir.join("edition.md"), &ed.markdown)?;
            let html = format!(
                "<article>{}</article>",
                crate::web::markdown_to_html(&ed.markdown)
            );
            fs::write(web_dir.join("edition.html"), html)?;
        }
        Ok(())
    }

    pub fn summary(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "Ran {} days (seed {}). Elections: {}, bills passed/failed: {}/{}, censored stories: {}.\n",
            self.cfg.days, self.cfg.seed, self.elections_run, self.bills_passed, self.bills_failed, self.total_censored
        ));
        if let Some(g) = &self.govt {
            let names: Vec<&str> = g.coalition.iter().map(|p| self.parties[*p].abbr).collect();
            s.push_str(&format!(
                "Government: {} (PM {}), approval {:.1}%, formed day {} after {} days of talks.\n",
                names.join("–"),
                g.pm_name,
                g.approval,
                g.formed_day,
                g.formation_days
            ));
        } else {
            s.push_str("Government: caretaker / none.\n");
        }
        s.push_str(&format!(
            "Democracy {:.1}, Press Freedom {:.1}. Poll: ",
            self.democracy, self.press_freedom
        ));
        let mut order: Vec<usize> = (0..NPARTIES).collect();
        order.sort_by(|a, b| self.parties[*b].poll.total_cmp(&self.parties[*a].poll));
        for p in order.iter().take(5) {
            s.push_str(&format!(
                "{} {:.1}% ({} seats)  ",
                self.parties[*p].abbr,
                self.parties[*p].poll * 100.0,
                self.parties[*p].seats
            ));
        }
        s.push('\n');
        s
    }

    fn poll_line(&self) -> String {
        let mut order: Vec<usize> = (0..NPARTIES).collect();
        order.sort_by(|a, b| self.parties[*b].poll.total_cmp(&self.parties[*a].poll));
        order
            .iter()
            .take(4)
            .map(|p| format!("{} {:.1}%", self.parties[*p].abbr, self.parties[*p].poll * 100.0))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn make_candidates(&mut self, day: u32, campaign: bool) -> (Vec<Story>, Vec<Story>, bool) {
        let approval = self.current_approval();
        let mut cands = Vec::new();
        // Economy story.
        cands.push(economy_story(
            &mut self.rng.derive(4000 + day as u64),
            self.economy.growth,
            self.economy.inflation,
            self.economy.unemployment,
            approval,
        ));
        // Government story / pending stories.
        let pending: Vec<Story> = self.pending_stories.drain(..).collect();
        cands.extend(pending);
        if let Some(g) = &self.govt {
            let pm = g.pm_name.clone();
            cands.push(government_story(
                &mut self.rng.derive(4100 + day as u64),
                day,
                &pm,
                approval,
                self.bills_passed > 0,
            ));
        }
        // Campaign stories.
        if campaign {
            let mut n = 1 + self.rng.derive(4200 + day as u64).below(2);
            while n > 0 {
                let p = self.rng.derive(4300 + day as u64 + n as u64).below(NPARTIES);
                let focus = self.parties[p].campaign_focus % 16;
                let tone = TONES[self.parties[p].campaign_tone % 5];
                cands.push(campaign_story(
                    &mut self.rng.derive(4400 + day as u64 + n as u64),
                    self.parties[p].name,
                    p,
                    focus,
                    tone,
                    day,
                ));
                n -= 1;
            }
        }
        // Scandal.
        let mut scandal_today = false;
        if self.govt.is_some() && self.rng.derive(4500 + day as u64).chance(0.035) {
            let g = self.govt.as_ref().unwrap();
            let p = g.coalition[self.rng.derive(4501 + day as u64).below(g.coalition.len())];
            let minister = g
                .ministers
                .iter()
                .find(|m| m.party == p)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| self.parties[p].leader_name.to_string());
            cands.push(scandal_story(
                &mut self.rng.derive(4502 + day as u64),
                p,
                self.parties[p].name,
                &minister,
            ));
            scandal_today = true;
            if let Some(g) = self.govt.as_mut() {
                g.scandals += 1;
            }
        }
        // Foreign wire item every other day, collected in both the paper pool and the wire feed.
        let mut wire = Vec::new();
        if day % 2 == 0 || self.rng.derive(4600 + day as u64).chance(0.4) {
            let s = foreign_story(&mut self.rng.derive(4601 + day as u64));
            wire.push(s.clone());
            cands.push(s);
        }
        // Human interest.
        cands.push(human_story(&mut self.rng.derive(4700 + day as u64)));
        (cands, wire, scandal_today)
    }

    fn campaign_step(&mut self, day: u32) {
        let days_to_election = self.next_election_day.saturating_sub(day) as f32;
        let approval = self.current_approval();
        let shares_before = support_shares(&self.citizens, &self.parties);
        let mut foci = [0usize; NPARTIES];
        let mut tones = [0usize; NPARTIES];
        for p in 0..NPARTIES {
            let x = party_features(
                &self.parties,
                p,
                approval,
                self.economy.growth,
                self.economy.inflation,
                self.economy.unemployment,
                self.press_freedom,
                self.democracy,
                days_to_election,
                true,
                self.parties[p].senate_seats as f32 / 36.0,
            );
            let (f, t, _lp_f, _lp_t) = self.party_nets[p]
                .decide(&x, &mut self.rng.derive(7000 + day as u64 * 17 + p as u64));
            foci[p] = f;
            tones[p] = t;
            self.parties[p].campaign_focus = f;
            self.parties[p].campaign_tone = t;
            self.parties[p].campaign_spend = 12_000.0 + 0.01 * self.parties[p].funds.max(0.0);
            self.parties[p].funds = (self.parties[p].funds - 2_500.0).max(0.0);
        }
        // Campaign effects: focus issue salience and emotional tone.
        let mut traits = [0.0f32; NPARTIES];
        for p in 0..NPARTIES {
            traits[p] = self.parties[p].trait_charisma;
        }
        for c in self.citizens.iter_mut() {
            let sal_sum: f32 = c.salience.iter().sum::<f32>().max(1e-3);
            let sal_avg = sal_sum / 16.0;
            for p in 0..NPARTIES {
                let s = foci[p];
                let sal = (c.salience[s] / sal_avg.max(1e-3)).min(2.5);
                let tone_match = match tones[p] {
                    0 => 0.55 + c.hope,
                    2 => 0.45 + c.anger,
                    3 => 0.45 + c.fear,
                    1 => 0.45,
                    _ => 0.45 + 0.2 * c.openness,
                };
                let gain = 0.0026 * (0.6 + 0.4 * traits[p]) * sal * tone_match;
                c.affinity[p] = (c.affinity[p] + gain).min(1.7);
            }
        }
        let shares_after = support_shares(&self.citizens, &self.parties);
        update_support(&mut self.parties, &shares_after);
        for p in 0..NPARTIES {
            let reward = (shares_after[p] - shares_before[p]) * 10.0 - 0.04;
            if !self.cfg.freeze_nets {
                self.party_nets[p].learn(reward);
            }
            self.learning_log.push(format!(
                "{{\"day\":{},\"actor\":\"party:{}\",\"focus\":{},\"tone\":{},\"reward\":{:.5},\"baseline\":{:.5},\"updates\":{}}}",
                day,
                self.parties[p].abbr,
                foci[p],
                tones[p],
                reward,
                self.party_nets[p].baseline,
                self.party_nets[p].updates
            ));
        }
    }

    fn election_day(&mut self, day: u32) {
        let result = run_election(
            &self.citizens,
            &self.parties,
            &mut self.rng.derive(8000 + day as u64),
            &self.campaign_effect,
            day,
        );
        self.elections_run += 1;
        for p in 0..NPARTIES {
            let prev = self.parties[p].seats;
            self.parties[p].seats = result.seats[p];
            self.chamber[p] = result.seats[p];
            let delta = result.seats[p] as i32 - prev as i32;
            let reward = delta as f32 / 120.0 + if self.parties[p].in_government { -0.01 } else { 0.0 };
            if !self.cfg.freeze_nets && self.party_nets[p].updates > 0 {
                self.party_nets[p].learn(reward * 4.0);
            }
        }
        let shares = support_shares(&self.citizens, &self.parties);
        update_support(&mut self.parties, &shares);
        let f = form_government(&mut self.parties, day, &mut self.rng.derive(8100 + day as u64));
        let formation_days = f.days;
        let note = f.note.clone();
        self.govt = f.govt;
        // A fresh election defeats a caretaker and opens the next cycle.
        self.next_election_day = day + 1460;
        self.campaign_start = self.next_election_day - 45;
        if self.govt.is_none() {
            // Failed talks: fresh elections in 75 days.
            self.next_election_day = day + 75;
            self.campaign_start = day + 30;
        }
        let seats_line: Vec<String> = (0..NPARTIES)
            .map(|p| format!("{}:{} ({:.1}%)", self.parties[p].abbr, result.seats[p], result.votes[p]))
            .collect();
        let el = format!(
            "{{\"day\":{},\"turnout\":{:.3},\"seats\":[{}],\"votes\":[{}],\"preference_upsets\":{},\"top_preference_share\":{:.3},\"coalition_days\":{}}}",
            day,
            result.turnout,
            result.seats.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","),
            result.votes.iter().map(|x| format!("{:.1}", x)).collect::<Vec<_>>().join(","),
            result.preference_upsets,
            result.top_preference_share,
            formation_days
        );
        self.elections_log.push(el);
        let outcome = format!(
            "Election (day {}): {}. Turnout {:.1}%. Preference-vote threshold: {:.1}% of quota reached by the best candidate; {} candidates jumped the list. {}",
            day,
            seats_line.join(" · "),
            result.turnout * 100.0,
            result.top_preference_share * 100.0,
            result.preference_upsets,
            note
        );
        self.last_election = Some(outcome.clone());
        self.pending_stories.push(Story {
            topic: 1,
            section: "Election",
            headline: "Civis votes: full results and the road to a coalition".to_string(),
            body: outcome,
            tone_gov: 0.0,
            target_party: None,
            tone_target: 0.0,
            weight: 1.0,
            sensitive: false,
        });
        self.unrest = (self.unrest * 0.9 + 0.03).clamp(0.0, 1.0);
    }

    fn midterm_day(&mut self, day: u32) {
        let (councils, senate) = run_regional(&self.citizens, &mut self.rng.derive(8200 + day as u64));
        self.regional_councils = councils;
        self.senate = senate;
        for p in 0..NPARTIES {
            self.parties[p].senate_seats = senate[p];
            for r in 0..NREGIONS {
                self.parties[p].regional_seats[r] = councils[r][p];
            }
        }
        let sen_line: Vec<String> = (0..NPARTIES)
            .map(|p| format!("{}:{}", self.parties[p].abbr, senate[p]))
            .collect();
        self.elections_log.push(format!(
            "{{\"day\":{},\"kind\":\"regional\",\"senate\":[{}]}}",
            day,
            senate.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
        ));
        self.pending_stories.push(Story {
            topic: 13,
            section: "Election",
            headline: "Regional vote redraws the Senate".to_string(),
            body: format!(
                "Voters in the six regions elected new councils. The Senate now stands: {}. \
                 The government's ability to pass bills is now in the hands of a chamber with \
                 its own electoral clock.",
                sen_line.join(" · ")
            ),
            tone_gov: 0.0,
            target_party: None,
            tone_target: 0.0,
            weight: 0.9,
            sensitive: false,
        });
    }

    fn legislative_step(&mut self, day: u32) {
        let Some(govt) = self.govt.clone() else { return };
        if day < govt.formed_day + govt.formation_days {
            return;
        }
        let Some(bill) = propose_bill(&self.parties, &govt, &self.policy, day) else { return };
        let bill_for_log = bill.clone();
        let (passed_lower, yes_lower) = vote_chamber(&self.parties, &govt, &bill, &mut self.rng.derive(8300 + day as u64));
        let mut passed = false;
        let mut yes_senate = 0u32;
        if passed_lower {
            let (sen_ok, sy) = vote_senate(&self.parties, &govt, &bill, &mut self.rng.derive(8400 + day as u64));
            yes_senate = sy;
            passed = sen_ok;
        }
        let mut govt2 = govt.clone();
        if passed {
            self.policy[bill_for_log.issue] = bill_for_log.new_position;
            self.bills_passed += 1;
            govt2.bills_passed += 1;
        } else {
            self.bills_failed += 1;
            govt2.bills_failed += 1;
        }
        self.govt = Some(govt2);
        let topic = bill_for_log.issue;
        let headline = if passed {
            format!("Chamber backs {} bill as policy shifts", ISSUES[topic])
        } else if !passed_lower {
            format!("Government's {} bill defeated in the Chamber", ISSUES[topic])
        } else {
            format!("Senate blocks the government's {} bill", ISSUES[topic])
        };
        let body = format!(
            "The Chamber voted {} ({} in favour) on the {} bill, moving the policy dial from {:.0} to {:.0}. {}. The opposition promised to fight the next stage in the country.",
            if passed_lower { "in favour" } else { "against" },
            yes_lower,
            ISSUES[topic],
            bill_for_log.old_position,
            bill_for_log.new_position,
            if passed {
                format!("The Senate concurred with {} votes", yes_senate)
            } else if passed_lower {
                format!("The Senate refused it with {} votes in favour", yes_senate)
            } else {
                "The government will have to try again".to_string()
            }
        );
        self.pending_stories.push(Story {
            topic,
            section: "Politics",
            headline,
            body,
            tone_gov: if passed { 0.2 } else { -0.35 },
            target_party: Some(govt.pm_party),
            tone_target: if passed { 0.08 } else { -0.1 },
            weight: 0.8,
            sensitive: false,
        });
    }

    fn tick(&mut self) -> io::Result<()> {
        let day = self.day;
        let campaign = day >= self.campaign_start && day < self.next_election_day;
        let approval_before = self.current_approval();
        // Dawn: economy.
        self.economy.step(&mut self.rng.derive(100 + day as u64), &self.policy, approval_before / 100.0);
        let econ_appr = self.economy.approval_index();
        // 1. Campaign decision and effect (before the paper is made so campaigns show in it).
        if campaign && day < self.next_election_day {
            self.campaign_step(day);
        }
        // Election or regional election.
        if day == self.next_election_day {
            self.election_day(day);
        }
        if day == self.next_midterm {
            self.midterm_day(day);
            self.next_midterm += 1460;
        }
        // 2. Build candidates and the newspaper.
        let (cands, wire, scandal_today) = self.make_candidates(day, campaign);
        let poll_line = self.poll_line();
        let edition = self.press.make_edition(
            &mut self.rng.derive(5000 + day as u64),
            day,
            &cands,
            self.current_approval(),
            self.democracy,
            self.press_freedom,
            self.cfg.no_censor,
            &poll_line,
        );
        let censored_today = edition.censored;
        self.total_censored += edition.censored;
        self.last_censored_today = edition.censored;
        let blank = edition.blank_notice;
        self.last_blank = blank;
        if !self.cfg.quiet && day % 30 == 0 {
            println!(
                "day {:4} {} | approval {:.0} | {} | censored {}",
                day,
                date_label(day),
                self.current_approval(),
                edition.stories.first().map(|s| s.headline.as_str()).unwrap_or(""),
                censored_today
            );
        }
        fs::write(
            self.cfg.out_dir.join("editions").join(format!("{}.md", date_file(day))),
            &edition.markdown,
        )?;
        // 3. Citizens read and update; regional forecast nets learn.
        let before_regions: Vec<f32> = (0..NREGIONS).map(|r| self.mean_trust_region(r)).collect();
        let mean_tone = if edition.stories.is_empty() {
            0.0
        } else {
            edition.stories.iter().map(|s| s.tone_gov).sum::<f32>() / edition.stories.len() as f32
        };
        citizen_day(
            &mut self.citizens,
            &edition.stories,
            &wire,
            econ_appr,
            day,
            blank,
            &mut self.rng.derive(6000 + day as u64),
        );
        for r in 0..NREGIONS {
            let after = self.mean_trust_region(r);
            let delta = after - before_regions[r];
            let x = [
                before_regions[r],
                econ_appr,
                self.economy.growth * 10.0,
                self.economy.inflation * 10.0,
                self.economy.unemployment * 10.0,
                mean_tone,
                censored_today as f32,
                if blank { 1.0 } else { 0.0 },
                edition.stories.len() as f32 / 5.0,
                self.current_approval() / 100.0,
            ];
            let mse = if self.cfg.freeze_nets {
                0.0
            } else {
                self.forecast_nets[r].learn(&x, delta)
            };
            if mse > 0.0 {
                self.forecast_mse = 0.98 * self.forecast_mse + 0.02 * mse;
            }
        }
        // Update public standing and government approval.
        let shares = support_shares(&self.citizens, &self.parties);
        update_support(&mut self.parties, &shares);
        let trust = mean_trust(&self.citizens);
        let avg_press_trust = mean_metric(&self.citizens, |c| c.trust_press);
        if let Some(g) = self.govt.as_mut() {
            g.approval = (trust * 100.0).clamp(0.0, 100.0);
        }
        self.press.trust = (self.press.trust * 0.98 + avg_press_trust * 0.02).clamp(0.0, 1.0);
        // 4. Politics: legislation and scandal/censure.
        if day % 10 == 0 && self.govt.is_some() {
            self.legislative_step(day);
        }
        if let Some(g) = self.govt.as_ref() {
            let ppr_in = g.coalition.contains(&4);
            if ppr_in && self.rng.derive(9000 + day as u64).chance(0.004) {
                self.democracy = (self.democracy - 0.35).clamp(0.0, 100.0);
                self.press_freedom = (self.press_freedom - 0.5).clamp(0.0, 100.0);
            }
        }
        if censored_today > 0 {
            self.press_freedom = (self.press_freedom - 0.25).clamp(0.0, 100.0);
            self.democracy = (self.democracy - 0.03).clamp(0.0, 100.0);
        }
        if scandal_today {
            if let Some(g) = self.govt.as_mut() {
                g.approval = (g.approval - 1.5).clamp(0.0, 100.0);
            }
        }
        if let Some(g) = self.govt.as_mut() {
            if g.approval < 24.0 {
                g.censure_days += 1;
            } else if g.censure_days > 0 {
                g.censure_days -= 1;
            }
        }
        let collapse = self
            .govt
            .as_ref()
            .map(|g| g.censure_days >= 14)
            .unwrap_or(false);
        if collapse {
            self.govt = None;
            self.snap_elections += 1;
            self.next_election_day = day + 60;
            self.campaign_start = (day + 15).min(self.next_election_day);
            self.unrest = (self.unrest + 0.15).clamp(0.0, 1.0);
            self.pending_stories.push(Story {
                topic: 1,
                section: "Politics",
                headline: "Government falls; Civis heads back to the polls".to_string(),
                body: "After two weeks of censure motions and lost votes, the Prime Minister advised \
                       a dissolution. The King has called fresh elections in sixty days."
                    .to_string(),
                tone_gov: -0.4,
                target_party: None,
                tone_target: 0.0,
                weight: 1.0,
                sensitive: false,
            });
        }
        // 5. Press business and unrest.
        self.press.subscribers = (self.press.subscribers
            + 0.02 * self.press.subscribers * (self.press.trust - 0.5)
            - 0.2 * (censored_today as f32))
            .max(8_000.0);
        let anger = mean_metric(&self.citizens, |c| c.anger);
        self.unrest = (self.unrest * 0.98
            + 0.02 * (anger * 0.6 + (1.0 - self.current_approval() / 100.0) * 0.4))
            .clamp(0.0, 1.0);
        // Logs.
        let lead = edition.stories.first().cloned();
        self.events_log.push(format!(
            "{{\"day\":{},\"date\":\"{}\",\"lead\":\"{}\",\"tone\":{:.2},\"censored\":{},\"blank\":{},\"subscribers\":{:.0}}}",
            day,
            date_label(day),
            lead.as_ref().map(|s| s.headline.replace('"', "'")).unwrap_or_default(),
            lead.as_ref().map(|s| s.tone_gov).unwrap_or(0.0),
            censored_today,
            blank,
            self.press.subscribers
        ));
        self.opinion_log.push(format!(
            "{{\"day\":{},\"support\":[{}],\"trust_gov\":{:.4},\"trust_press\":{:.4},\"anger\":{:.4},\"cens_head\":{:.4},\"turnout\":{:.3}}}",
            day,
            self.parties.iter().map(|p| format!("{:.4}", p.poll)).collect::<Vec<_>>().join(","),
            trust,
            avg_press_trust,
            anger,
            mean_metric(&self.citizens, |c| c.censorship_awareness),
            self.citizens.iter().map(|c| c.turnout * c.weight).sum::<f32>() / 380_000.0
        ));
        self.politics_log.push(format!(
            "{{\"day\":{},\"approval\":{:.2},\"govt\":{},\"coalition\":[{}],\"bills_passed\":{},\"bills_failed\":{},\"democracy\":{:.2},\"press_freedom\":{:.2},\"unrest\":{:.3}}}",
            day,
            self.current_approval(),
            if self.govt.is_some() { 1 } else { 0 },
            self.govt.as_ref().map(|g| g.coalition.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")).unwrap_or_default(),
            self.bills_passed,
            self.bills_failed,
            self.democracy,
            self.press_freedom,
            self.unrest
        ));
        // 6. Journal.
        let wd = WEEKDAYS[(crate::world::weekday(day) as usize) % 7];
        self.journal.push_str(&format!(
            "\n## Day {} — {} ({})\n\n**Lead:** {}\n\n",
            day,
            date_label(day),
            wd,
            lead.as_ref().map(|s| s.headline.as_str()).unwrap_or("(no edition)")
        ));
        if let Some(l) = &lead {
            self.journal.push_str(&format!("{}\n\n", l.body));
        }
        match &self.govt {
            Some(g) => {
                let names: Vec<&str> = g.coalition.iter().map(|p| self.parties[*p].abbr).collect();
                self.journal.push_str(&format!(
                    "- **Government:** {} coalition, PM {}, approval {:.1}%, bills {}/{}\n",
                    names.join("–"),
                    g.pm_name,
                    g.approval,
                    g.bills_passed,
                    g.bills_failed
                ));
            }
            None => self.journal.push_str(&format!(
                "- **Government:** caretaker; next election day {}\n",
                self.next_election_day
            )),
        }
        self.journal.push_str(&format!(
            "- **Economy:** growth {:.1}%, inflation {:.1}%, unemployment {:.1}%, debt {:.0}% of GDP\n",
            self.economy.growth * 100.0,
            self.economy.inflation * 100.0,
            self.economy.unemployment * 100.0,
            self.economy.debt * 100.0
        ));
        self.journal.push_str(&format!("- **Poll:** {}\n", poll_line));
        self.journal.push_str(&format!(
            "- **Press:** trust {:.2}, subscribers {:.0}; censored today {} (total {}), blank column: {}\n",
            self.press.trust, self.press.subscribers, censored_today, self.total_censored, blank
        ));
        self.journal.push_str(&format!(
            "- **Democracy {:.1} · Press Freedom {:.1} · Unrest {:.2}**\n",
            self.democracy, self.press_freedom, self.unrest
        ));
        self.journal.push_str(&format!(
            "- **Neural:** party updates {}; forecast MSE {:.5}\n\n",
            self.party_nets.iter().map(|n| n.updates).sum::<u32>(),
            self.forecast_mse
        ));
        if campaign {
            self.journal.push_str(&format!(
                "- Campaign: {} days to the election. Focus: {}\n\n",
                self.next_election_day.saturating_sub(day),
                (0..NPARTIES)
                    .map(|p| format!("{}:{}", self.parties[p].abbr, ISSUES[self.parties[p].campaign_focus % 16]))
                    .collect::<Vec<_>>()
                    .join(" · ")
            ));
        }
        self.latest_edition = Some(edition);
        self.day += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg(seed: u64, days: u32, population: usize) -> Config {
        Config {
            seed,
            days,
            population,
            out_dir: std::env::temp_dir().join(format!("civis-test-{}-{}", seed, days)),
            quiet: true,
            ..Config::default()
        }
    }

    #[test]
    fn deterministic_run_is_byte_identical() {
        let cfg = test_cfg(42, 12, 300);
        let mut a = Simulation::new(cfg.clone()).unwrap();
        a.run().unwrap();
        let mut b = Simulation::new(cfg).unwrap();
        b.run().unwrap();
        assert_eq!(a.journal, b.journal);
        assert_eq!(a.opinion_log, b.opinion_log);
        assert_eq!(a.events_log, b.events_log);
    }

    #[test]
    fn election_and_invariants() {
        let cfg = test_cfg(7, 120, 800);
        let mut sim = Simulation::new(cfg).unwrap();
        sim.run().unwrap();
        assert_eq!(sim.chamber.iter().sum::<u32>(), 120);
        assert_eq!(sim.senate.iter().sum::<u32>(), 36);
        assert!(sim.elections_run >= 1);
        assert!(sim.govt.is_some(), "a coalition should form");
        assert!(sim.bills_passed + sim.bills_failed > 0);
        assert!(!sim.learning_log.is_empty(), "campaign nets should log updates");
        assert!(sim.democracy > 0.0 && sim.democracy <= 100.0);
        assert!(sim.press.subscribers > 0.0);
    }
}
