//! The Civis world: daily loop, campaigns, elections, policy, press and learning.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::corpus::{self, Headline};
use crate::economy::Economy;
use crate::editor::{EditorNet, EDITOR_FEATURES};
use crate::elections::{run_election, run_regional, seats_from_shares};
use crate::control::{self, Cmd, Directive, Kind};
use crate::llm;
use crate::newsgen;
use crate::government::{form_government, propose_bill, vote_chamber, vote_senate, Bill, Government};
use crate::neural::{party_features, ForecastNet, PartyNets, TONES};
use crate::parties::{default_parties, spectrum, update_support, Party};
use crate::people::{
    citizen_day, generate_population, mean_metric, mean_trust, region_aggregates, region_trusts,
    support_shares, Citizen, RegionAggregate,
};
use crate::press::{Edition, Press, Story};
use crate::rng::Rng;
use crate::world::{
    date_file, date_label, ISSUES, NPARTIES, NREGIONS, POPULIST_ID, REGIONS, CHAMBER_SEATS, SENATE_SEATS, SENATE_MAJORITY, WEEKDAYS,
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
    pub corpus: Option<PathBuf>,
    pub scenario: Option<PathBuf>,
    pub pretrained: Option<PathBuf>,
    pub no_pretrained: bool,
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
            corpus: None,
            scenario: None,
            pretrained: None,
            no_pretrained: false,
        }
    }
}

#[derive(Clone)]
pub struct ActiveThread {
    pub arc: String,
    pub thread: u16,
    pub stage: u8,
    pub last_day: u32,
}

pub struct CandidateMeta {
    pub story: Story,
    pub headline_idx: Option<usize>,
    pub feat: [f32; EDITOR_FEATURES],
}

#[derive(Clone, Debug)]
pub struct PendingBill {
    pub bill: Bill,
    pub house_day: u32,
    pub review_day: u32,
    pub yes_lower: u32,
}

#[derive(Clone, Debug)]
pub struct BillRecord {
    pub day: u32,
    pub issue: usize,
    pub title: String,
    pub stage: &'static str,
    pub passed: bool,
    pub yes: u32,
    pub new_position: f32,
}

#[derive(Clone, Debug)]
pub struct LlmMeta {
    pub region: Option<usize>,
    pub dir: i32,
}

#[derive(Clone, Debug)]
pub struct NewsEffect {
    pub day: u32,
    pub date: String,
    pub headline: String,
    pub source: &'static str,
    pub topic: String,
    pub direction: &'static str,
    pub region: String,
    pub tone: f32,
    pub approval: f32,
    pub trust_gov: f32,
    pub trust_press: f32,
    pub anger: f32,
    pub unrest: f32,
    pub turnout: f32,
    pub press_freedom: f32,
    pub democracy: f32,
    pub subscribers: f32,
    pub confidence: f32,
    pub growth: f32,
    pub unemployment: f32,
    pub movers: Vec<(String, f32)>,
}

#[derive(Clone, Copy)]
struct KpiSnap {
    approval: f32,
    trust_gov: f32,
    trust_press: f32,
    anger: f32,
    unrest: f32,
    turnout: f32,
    press_freedom: f32,
    democracy: f32,
    subscribers: f32,
    confidence: f32,
    growth: f32,
    unemployment: f32,
    support: [f32; NPARTIES],
}

#[derive(Clone, Debug)]
pub struct GenThread {
    pub directive_id: u32,
    pub topic: usize,
    pub dir: i32,
    pub region: Option<usize>,
    pub strength: f32,
    pub stage: u8,
    pub born_day: u32,
    pub last_day: u32,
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
    pub corpus: Vec<Headline>,
    pub headline_index: HashMap<(String, u16, u8), usize>,
    pub starts_by_arc: HashMap<String, Vec<usize>>,
    pub arc_order: Vec<String>,
    pub editor: EditorNet,
    pub active_threads: Vec<ActiveThread>,
    pub coverage: [f32; 16],
    pub editor_learning: Vec<String>,
    pub economy_log: Vec<String>,
    pub regions_log: Vec<String>,
    pub election_shares: [f32; NPARTIES],
    /// Pretrained checkpoints (P5); None when --no-pretrained or no dir.
    pub nets: Option<crate::checkpoint::NetBank>,
    /// Quarterly history of the 13 EconomyNet features (oldest first, last = current).
    pub econ_hist: Vec<[f32; 13]>,
    pub econ_alpha: [f32; 12],
    pub econ_mu: [f32; 12],
    pub econ_kappa: [f32; 12],
    /// Control centre: active directives (pressure / decision).
    pub directives: Vec<Directive>,
    pub next_directive_id: u32,
    /// Forward-generated news threads tied to directives.
    pub gen_threads: Vec<GenThread>,
    /// Bills waiting for their scheduled Senate review.
    pub pending_senate: Vec<PendingBill>,
    /// Amended bills (novelle) after a Senate rejection, to be re-filed in the House.
    pub renovelle: Vec<Bill>,
    pub last_senate_day: u32,
    pub last_house_day: u32,
    pub bills_recent: Vec<BillRecord>,
    pub control_note: String,
    /// Optional LLM narrator: settings, one outstanding request, bookkeeping.
    pub llm: llm::Settings,
    pub llm_inflight: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub llm_last_error: String,
    pub llm_generated: u32,
    pub llm_last_day: Option<u32>,
    /// LLM stories waiting to be published (story, born_day, meta); kept until printed or stale.
    pub llm_queue: Vec<(Story, u32, LlmMeta)>,
    /// Measured day-over-day KPI changes for printed headlines (latest 60).
    pub news_effects: Vec<NewsEffect>,
}

/// Seed-time values (Nov 2026 / Q3 2026 panel) for the 13 EconomyNet features:
/// qoq_gdp_growth, yoy_gdp_growth, cpi_yoy, unemployment_rate, long_term_rate,
/// consumer_confidence, producer_confidence, house_price_yoy, house_sales,
/// gov_balance, gov_debt_emu, bankruptcies, employed_k.
/// CBS 2026 population of the Netherlands (matches the scenario seed sum).
pub const NL_POP: u64 = 18_130_208;

pub const ECON_HIST_INIT: [f32; 13] = [
    0.7, 2.2, 3.4, 4.0, 3.392, -31.0, 2.9, 2.3, 18886.0, -6972.0, 533964.0, 302.0, 9841.0,
];

fn section_static(s: &str) -> &'static str {
    match s {
        "Politics" => "Politics",
        "Economy" => "Economy",
        "Health" => "Health",
        "Education" => "Education",
        "Housing" => "Housing",
        "Climate" => "Climate",
        "Rural" => "Rural",
        "World" => "World",
        "Crime" => "Crime",
        "Tech" => "Tech",
        "Infrastructure" => "Infrastructure",
        "Scandal" => "Scandal",
        "Campaign" => "Campaign",
        "Culture" => "Culture",
        _ => "Society",
    }
}

pub fn join_f32(xs: &[f32]) -> String {
    xs.iter()
        .map(|x| format!("{:.1}", x))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Simulation {
    pub fn new(cfg: Config) -> io::Result<Self> {
        let out_dir_for_llm = cfg.out_dir.clone();
        fs::create_dir_all(&cfg.out_dir)?;
        fs::create_dir_all(cfg.out_dir.join("editions"))?;
        let mut rng = Rng::new(cfg.seed);
        let mut parties = default_parties();
        let mut pop_rng = rng.derive(101);
        let mut citizens = generate_population(&mut pop_rng, cfg.population, &parties);
        let shares = support_shares(&citizens, &parties);
        update_support(&mut parties, &shares);
        let chamber = seats_from_shares(&shares, CHAMBER_SEATS as u32);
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
        let corpus = match &cfg.corpus {
            Some(p) => corpus::load_tsv(p)?,
            None => {
                let default_path = Path::new("data/headlines.tsv");
                if default_path.exists() {
                    corpus::load_tsv(default_path)?
                } else {
                    corpus::generate()
                }
            }
        };
        let mut headline_index: HashMap<(String, u16, u8), usize> = HashMap::new();
        let mut starts_by_arc: HashMap<String, Vec<usize>> = HashMap::new();
        let mut arc_order: Vec<String> = Vec::new();
        for (idx, h) in corpus.iter().enumerate() {
            headline_index.insert((h.arc.clone(), h.thread, h.stage), idx);
            if h.stage == 0 {
                if !starts_by_arc.contains_key(&h.arc) {
                    arc_order.push(h.arc.clone());
                }
                starts_by_arc.entry(h.arc.clone()).or_default().push(idx);
            }
        }
        let editor = EditorNet::new(&mut rng.derive(555));
        let scenario_path = cfg.scenario.clone();
        let cfg_seed = cfg.seed;
        let pt_dir_cfg = cfg.pretrained.clone();
        let no_pretrained = cfg.no_pretrained;
        let mut sim = Self {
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
            corpus,
            headline_index,
            starts_by_arc,
            arc_order,
            editor,
            active_threads: Vec::new(),
            coverage: [0.0; 16],
            editor_learning: Vec::new(),
            economy_log: Vec::new(),
            regions_log: Vec::new(),
            election_shares: {
                let mut e = [0.0f32; NPARTIES];
                for p in 0..NPARTIES {
                    e[p] = shares[p] * 100.0;
                }
                e
            },
            nets: None,
            econ_hist: vec![ECON_HIST_INIT; 4],
            econ_alpha: [0.0f32; 12],
            econ_mu: [0.0f32; 12],
            econ_kappa: [0.0f32; 12],
            directives: Vec::new(),
            next_directive_id: 1,
            gen_threads: Vec::new(),
            pending_senate: Vec::new(),
            renovelle: Vec::new(),
            last_senate_day: 0,
            last_house_day: 0,
            bills_recent: Vec::new(),
            control_note: String::new(),
            llm: llm::Settings::load(&out_dir_for_llm),
            llm_inflight: None,
            llm_last_error: String::new(),
            llm_generated: 0,
            llm_last_day: None,
            llm_queue: Vec::new(),
            news_effects: Vec::new(),
        };
        // Seed scenario (civis-nl): default to data/nl/scenario/seed_2026-12-25.json when present.
        let seed_path = scenario_path.or_else(|| {
            let p = PathBuf::from(crate::scenario::DEFAULT_SEED);
            if p.exists() { Some(p) } else { None }
        });
        if let Some(sp) = seed_path {
            let seed = crate::scenario::load(&sp)?;
            let mut srng = Rng::new(cfg_seed ^ 0x5eed_2026);
            crate::scenario::apply(&mut sim, &seed, &mut srng)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            crate::scenario::validate(&seed, &sim)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        }
        // Restore active control-centre directives across a service restart.
        let persisted = control::load_persisted(&sim.cfg.out_dir.join(control::DIRECTIVES_FILE));
        if !persisted.is_empty() {
            sim.next_directive_id = persisted.iter().map(|d| d.id).max().unwrap_or(0) + 1;
            sim.directives = persisted;
        }
        // Load pretrained checkpoints (P5) unless ablated. Default: data/nl/models.
        let pt_dir = if no_pretrained {
            None
        } else {
            pt_dir_cfg.clone().or_else(|| {
                let p = PathBuf::from("data/nl/models");
                if p.join("economy.v1.bin").exists() { Some(p) } else { None }
            })
        };
        if let Some(dir) = pt_dir {
            let bank = crate::checkpoint::NetBank::load_dir(&dir);
            if !bank.is_empty() {
                if let Some(e) = &bank.economy {
                    if let Some((a, mu, k)) = crate::checkpoint::economy_extras(e) {
                        for j in 0..12 {
                            sim.econ_alpha[j] = a[j];
                            sim.econ_mu[j] = mu[j];
                            sim.econ_kappa[j] = k[j];
                        }
                    }
                }
                let hs: Vec<String> = bank
                    .hashes()
                    .iter()
                    .map(|(n, h)| format!("{{\"net\":\"{}\",\"sha256\":\"{}\"}}", n, h))
                    .collect();
                sim.learning_log.push(format!(
                    "{{\"day\":0,\"event\":\"pretrained\",\"dir\":\"{}\",\"nets\":[{}]}}",
                    dir.display(),
                    hs.join(", ")
                ));
                sim.nets = Some(bank);
            }
        } else {
            sim.learning_log.push("{\"day\":0,\"event\":\"pretrained\",\"nets\":[],\"note\":\"disabled or missing\"}".to_string());
        }
        Ok(sim)
    }

    /// Update the EconomyNet feature history and quarterly drift correction.
    /// Called once per simulated day from `tick`; work happens every 90 days.
    fn econ_net_hook(&mut self, day: u32) {
        if day == 0 || day % 90 != 0 {
            return;
        }
        let e = &self.economy;
        let last = *self.econ_hist.last().unwrap_or(&ECON_HIST_INIT);
        let mut row = last;
        row[0] = e.growth * 100.0 / 4.0; // qoq growth (pp)
        row[1] = e.growth * 100.0; // yoy growth (pp)
        row[2] = e.inflation * 100.0;
        row[3] = e.unemployment * 100.0;
        row[5] = e.confidence * 200.0 - 100.0;
        row[10] = e.debt * 1_150_000.0;
        self.econ_hist.push(row);
        if self.econ_hist.len() > 4 {
            let drop = self.econ_hist.len() - 4;
            self.econ_hist.drain(0..drop);
        }
        let Some(nets) = &self.nets else { return };
        let Some(net) = &nets.economy else { return };
        if self.econ_hist.len() < 4 {
            return;
        }
        // x = lag0..3, each 13 series (lag0 = most recent).
        let mut x = vec![0.0f32; 52];
        for lag in 0..4 {
            let rowv = &self.econ_hist[3 - lag];
            for s in 0..13 {
                x[lag * 13 + s] = rowv[s];
            }
        }
        let pred = net.predict(&x);
        if pred.iter().any(|v| !v.is_finite()) {
            return;
        }
        // total 4-quarter change = damped reversion baseline + shrink*net residual
        let mut ch = [0.0f32; 12];
        for j in 0..12 {
            let level = x[j];
            ch[j] = self.econ_kappa[j] * (self.econ_mu[j] - level) + self.econ_alpha[j] * pred[j];
        }
        // Convert to per-quarter drift targets (damped 0.5, clipped).
        self.economy.drift_growth = (0.5 * ch[0] * 4.0 / 100.0).clamp(-0.01, 0.01);
        self.economy.drift_inflation = (0.5 * ch[2] / 100.0).clamp(-0.02, 0.02);
        self.economy.drift_unemployment = (0.5 * ch[3] / 100.0).clamp(-0.015, 0.015);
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
            "# Civis-NL — journal\n\nRun seed {} · Netherlands scenario 2026-12-25\n\n",
            self.cfg.seed
        ));
        Ok(())
    }

    pub fn step(&mut self) -> io::Result<()> {
        self.tick()
    }

    fn directives_path(&self) -> PathBuf {
        self.cfg.out_dir.join(control::DIRECTIVES_FILE)
    }

    pub fn sync_directives_file(&mut self) {
        control::save(&self.directives_path(), self.day, &self.directives, &self.control_note);
    }

    /// Drain `control.jsonl` (operator commands from the web page). Returns true when a
    /// reset was requested; the main loop then rebuilds the simulation from the seed.
    pub fn poll_control(&mut self) -> io::Result<bool> {
        let qpath = self.cfg.out_dir.join(control::CONTROL_FILE);
        let (lines, bad) = control::drain_queue(&qpath);
        let mut reset = false;
        let mut changed = false;
        for b in bad {
            let detail = b.replace('\\', "/").replace('"', "'");
            self.events_log.push(format!(
                "{{\"day\":{},\"event\":\"control_error\",\"detail\":\"{}\"}}",
                self.day, detail
            ));
        }
        for line in lines {
            match control::parse_cmd(&line) {
                Ok(Cmd::Reset) => {
                    reset = true;
                }
                Ok(Cmd::Clear) => {
                    self.directives.clear();
                    self.gen_threads.clear();
                    self.control_note = "directives cleared".to_string();
                    self.events_log.push(format!(
                        "{{\"day\":{},\"event\":\"directive_clear\"}}",
                        self.day
                    ));
                    changed = true;
                }
                Ok(Cmd::Cancel(id)) => {
                    let before = self.directives.len();
                    self.directives.retain(|d| d.id != id);
                    if self.directives.len() != before {
                        self.gen_threads.retain(|t| t.directive_id != id);
                        self.control_note = format!("directive {id} cancelled");
                        self.events_log.push(format!(
                            "{{\"day\":{},\"event\":\"directive_cancel\",\"id\":{}}}",
                            self.day, id
                        ));
                        changed = true;
                    }
                }
                Ok(Cmd::Directive {
                    kind,
                    topic,
                    dir,
                    strength,
                    days,
                    regions,
                }) => {
                    let label = control::make_label(kind, topic, dir, &regions);
                    let id = self.next_directive_id;
                    self.next_directive_id += 1;
                    let d = Directive {
                        id,
                        kind,
                        topic,
                        dir,
                        strength,
                        days_left: days,
                        total_days: days,
                        regions,
                        label: label.clone(),
                        issued_day: self.day,
                        bill_filed: false,
                    };
                    let kind_s = match kind {
                        Kind::Pressure => "pressure",
                        Kind::Decision => "decision",
                    };
                    self.events_log.push(format!(
                        "{{\"day\":{},\"event\":\"directive_start\",\"id\":{},\"kind\":\"{}\",\"topic\":{},\"dir\":{},\"strength\":{:.2},\"days\":{},\"label\":\"{}\"}}",
                        self.day, id, kind_s, topic, dir, strength, days,
                        label.replace('"', "'")
                    ));
                    self.directives.push(d);
                    self.control_note = format!("started: {label}");
                    changed = true;
                }
                Err(e) => {
                    let detail = e.replace('\\', "/").replace('"', "'");
                    self.events_log.push(format!(
                        "{{\"day\":{},\"event\":\"control_error\",\"detail\":\"{}\"}}",
                        self.day, detail
                    ));
                }
            }
        }
        if changed {
            self.sync_directives_file();
        }
        Ok(reset)
    }

    fn news_ctx(&self, topic: usize) -> newsgen::Ctx<'_> {
        let ministry = [0usize, 10, 5, 6, 10, 7, 4, 10, 8, 9, 3, 4, 1, 1, 8, 11][topic.min(15)];
        let minister = self
            .govt
            .as_ref()
            .and_then(|g| g.ministers.get(ministry))
            .map(|m| m.name.clone())
            .or_else(|| self.govt.as_ref().map(|g| g.pm_name.clone()))
            .unwrap_or_else(|| "the minister".to_string());
        let govt_abbr = self
            .govt
            .as_ref()
            .map(|g| {
                g.coalition
                    .iter()
                    .map(|p| self.parties[*p].abbr)
                    .collect::<Vec<_>>()
                    .join("–")
            })
            .unwrap_or_default();
        let leader = self
            .parties
            .iter()
            .filter(|p| !p.in_government)
            .max_by(|a, b| a.poll.total_cmp(&b.poll))
            .map(|p| p.leader_name)
            .unwrap_or("the opposition leader");
        newsgen::Ctx {
            day: self.day,
            approval: self.current_approval(),
            unemployment: self.economy.unemployment,
            growth: self.economy.growth,
            inflation: self.economy.inflation,
            minister,
            leader,
            govt_abbr,
            party_abbrs: self.parties.iter().map(|p| p.abbr.to_string()).collect(),
            party_leaders: self.parties.iter().map(|p| p.leader_name.to_string()).collect(),
        }
    }

    /// Apply a day of active directives: local salience bumps, new generated threads,
    /// countdown, expiry and resolution stories. Called at dawn before the economy.
    fn apply_directives(&mut self, day: u32) {
        if self.directives.is_empty() && self.gen_threads.is_empty() {
            return;
        }
        // 1. Salience (province-weighted) and a small unrest effect for worsening pressure.
        let mut unrest_add = 0.0f32;
        for d in &self.directives {
            if d.kind != Kind::Pressure {
                continue;
            }
            let t = d.topic.min(15);
            let signed = if d.dir > 0 { 1.0 } else { -1.0 };
            for c in self.citizens.iter_mut() {
                let sens = d.sensitivity(c.region as usize);
                let amt = 0.0035 * d.strength * sens * signed;
                c.salience[t] = (c.salience[t] + amt).clamp(0.0, 3.0);
            }
            if d.dir > 0 {
                unrest_add += 0.0005 * d.strength;
            }
        }
        if unrest_add > 0.0 {
            self.unrest = (self.unrest + unrest_add).clamp(0.0, 1.0);
        }
        // 2. New pressure directives open generated threads (national + most sensitive
        // province, or each targeted province up to four).
        let existing: Vec<u32> = self.gen_threads.iter().map(|t| t.directive_id).collect();
        let fresh: Vec<(u32, usize, i32, f32, Vec<usize>)> = self
            .directives
            .iter()
            .filter(|d| d.kind == Kind::Pressure && !existing.contains(&d.id))
            .map(|d| (d.id, d.topic, d.dir, d.strength, d.regions.clone()))
            .collect();
        for (id, topic, dir, strength, regions) in fresh {
            if regions.is_empty() {
                self.gen_threads.push(GenThread {
                    directive_id: id,
                    topic,
                    dir,
                    region: None,
                    strength,
                    stage: 0,
                    born_day: day,
                    last_day: day,
                });
                let hot = (0..NREGIONS)
                    .max_by(|a, b| {
                        crate::world::PROVINCE_TOPIC_SENSITIVITY[*a][topic.min(15)]
                            .total_cmp(&crate::world::PROVINCE_TOPIC_SENSITIVITY[*b][topic.min(15)])
                    })
                    .unwrap_or(6);
                self.gen_threads.push(GenThread {
                    directive_id: id,
                    topic,
                    dir,
                    region: Some(hot),
                    strength,
                    stage: 0,
                    born_day: day,
                    last_day: day,
                });
            } else {
                for r in regions.iter().take(4) {
                    self.gen_threads.push(GenThread {
                        directive_id: id,
                        topic,
                        dir,
                        region: Some(*r),
                        strength,
                        stage: 0,
                        born_day: day,
                        last_day: day,
                    });
                }
            }
        }
        // 3. Countdowns.
        for d in self.directives.iter_mut() {
            d.days_left = d.days_left.saturating_sub(1);
        }
        // 4. Expiry: log, close threads with a resolution story.
        let ended: Vec<(u32, usize, i32, Vec<usize>)> = self
            .directives
            .iter()
            .filter(|d| {
                d.days_left == 0
                    || (d.kind == Kind::Decision
                        && d.bill_filed
                        && d.total_days.saturating_sub(d.days_left) >= 4)
            })
            .map(|d| (d.id, d.topic, d.dir, d.regions.clone()))
            .collect();
        if !ended.is_empty() {
            for (id, topic, dir, _regions) in &ended {
                let label = self
                    .directives
                    .iter()
                    .find(|d| d.id == *id)
                    .map(|d| d.label.clone())
                    .unwrap_or_default();
                self.events_log.push(format!(
                    "{{\"day\":{},\"event\":\"directive_end\",\"id\":{},\"label\":\"{}\"}}",
                    day,
                    id,
                    label.replace('"', "'")
                ));
            }
            let ended_ids: Vec<u32> = ended.iter().map(|e| e.0).collect();
            self.directives.retain(|d| !ended_ids.contains(&d.id));
            let closing: Vec<GenThread> = self
                .gen_threads
                .iter()
                .filter(|t| ended_ids.contains(&t.directive_id))
                .cloned()
                .collect();
            self.gen_threads.retain(|t| !ended_ids.contains(&t.directive_id));
            for t in closing {
                let ctx = self.news_ctx(t.topic);
                let mut grng = self.rng.derive(5600 + day as u64 + t.topic as u64);
                let gs = newsgen::story(t.topic, t.dir, 2, t.region, t.strength, &ctx, &mut grng);
                self.pending_stories.push(Story {
                    topic: t.topic,
                    section: "Politics",
                    headline: gs.headline,
                    body: gs.body,
                    tone_gov: gs.tone * 0.6,
                    target_party: None,
                    tone_target: 0.0,
                    weight: gs.weight,
                    sensitive: gs.sensitive,
                });
            }
            self.control_note = "directive ended".to_string();
            self.sync_directives_file();
        }
    }

    pub fn flush(&mut self) -> io::Result<()> {
        self.write_outputs()
    }

    fn write_profiles(&self) -> io::Result<()> {
        let mut s = String::new();
        s.push_str("# Civis-NL — country and party profiles\n\n");
        s.push_str(&format!(
            "**The Netherlands.** 18.1 million people, twelve provinces: {}. Capital: Den Haag. \
             A parliamentary democracy with a 150-seat Tweede Kamer (directly elected), a \
             75-seat Eerste Kamer elected by the twelve Provinciale Staten, and a 12-person \
             cabinet under King Willem-Alexander.\n\n",
            REGIONS.join(", ")
        ));
        s.push_str(&format!("**Newspaper.** De Civis Gazette, {} initial subscribers.\n\n", self.press.subscribers as u32));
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
            s.push_str(&format!("- **{}** — Provinciale Staten seats: {:?}\n", name, self.regional_councils[r]));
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
        fs::write(self.cfg.out_dir.join("economy.jsonl"), self.economy_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("regions.jsonl"), self.regions_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("elections.jsonl"), self.elections_log.join("\n"))?;
        fs::write(self.cfg.out_dir.join("learning.jsonl"), self.learning_log.join("\n"))?;
        fs::write(
            self.cfg.out_dir.join("editor_learning.jsonl"),
            self.editor_learning.join("\n"),
        )?;
        let mut a = String::new();
        a.push_str("# The State of the Netherlands — almanac\n\n");
        a.push_str(&format!(
            "Run seed {} after {} days ({}).\n\n",
            self.cfg.seed,
            self.cfg.days,
            date_label(self.cfg.days.saturating_sub(1))
        ));
        a.push_str(&format!("- Democracy Index: {:.1}\n- Press Freedom: {:.1}\n- Government approval: {:.1}%\n", self.democracy, self.press_freedom, self.current_approval()));
        a.push_str(&format!("- Elections held: {}\n- Bills passed: {} / failed: {}\n- Censored stories: {}\n", self.elections_run, self.bills_passed, self.bills_failed, self.total_censored));
        a.push_str(&format!("- Gazette subscribers: {:.0}\n- Forecast net MSE: {:.5}\n", self.press.subscribers, self.forecast_mse));
        a.push_str(&format!(
            "- Headline corpus: {} lines; editor updates: {}; active threads: {}; editor total reward: {:.2}\n\n",
            self.corpus.len(),
            self.editor.updates,
            self.active_threads.len(),
            self.editor.total_reward
        ));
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
                let (x, y) = spectrum(p);
                format!(
                    "{{\"abbr\":\"{}\",\"name\":\"{}\",\"leader\":\"{}\",\"poll\":{:.4},\"last_poll\":{:.4},\"election_share\":{:.2},\"seats\":{},\"senate\":{},\"in_gov\":{},\"spectrum\":{{\"econ\":{:.3},\"social\":{:.3}}}}}",
                    p.abbr,
                    esc(p.name),
                    esc(p.leader_name),
                    p.poll,
                    p.last_poll,
                    self.election_shares[p.id],
                    p.seats,
                    p.senate_seats,
                    p.in_government,
                    x,
                    y
                )
            })
            .collect();
        let reg_aggs = region_aggregates(&self.citizens);
        let regions_json: Vec<String> = (0..NREGIONS)
            .map(|r| {
                let ra = &reg_aggs[r];
                format!(
                    "{{\"name\":\"{}\",\"population\":{:.0},\"approval\":{:.1},\"econ\":{:.1},\"press\":{:.1},\"anger\":{:.1},\"turnout\":{:.1},\"cens\":{:.1},\"top_issue\":\"{}\",\"top_issue_score\":{:.2},\"council\":[{}]}}",
                    REGIONS[r],
                    ra.population,
                    ra.approval * 100.0,
                    ra.econ_perception * 100.0,
                    ra.press_trust * 100.0,
                    ra.anger * 100.0,
                    ra.turnout * 100.0,
                    ra.censorship_awareness * 100.0,
                    ISSUES[ra.top_issue.min(15)],
                    ra.top_issue_score,
                    self.regional_councils[r]
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect();
        let seats_arr = |v: &[u32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
        let chamber_json = format!(
            "{{\"name\":\"Tweede Kamer\",\"seats\":[{}],\"total\":{},\"majority\":{},\"govt_seats\":{},\"last_election_day\":{},\"next_election_day\":{}}}",
            seats_arr(&self.chamber),
            CHAMBER_SEATS,
            crate::world::MAJORITY,
            self.govt.as_ref().map(|g| g.coalition.iter().map(|p| self.chamber[*p]).sum::<u32>()).unwrap_or(0),
            self.last_house_day,
            self.next_election_day
        );
        let senate_json = format!(
            "{{\"name\":\"Eerste Kamer\",\"seats\":[{}],\"total\":{},\"majority\":{},\"govt_seats\":{},\"last_election_day\":{},\"next_election_day\":{}}}",
            seats_arr(&self.senate),
            SENATE_SEATS,
            SENATE_MAJORITY,
            self.govt.as_ref().map(|g| g.coalition.iter().map(|p| self.senate[*p]).sum::<u32>()).unwrap_or(0),
            self.last_senate_day,
            self.next_midterm
        );
        let bills_json: Vec<String> = self
            .bills_recent
            .iter()
            .rev()
            .take(8)
            .map(|b| {
                format!(
                    "{{\"day\":{},\"issue\":{},\"issue_name\":\"{}\",\"title\":\"{}\",\"stage\":\"{}\",\"passed\":{},\"yes\":{}}}",
                    b.day,
                    b.issue,
                    esc(ISSUES[b.issue.min(15)]),
                    esc(&b.title),
                    b.stage,
                    b.passed,
                    b.yes
                )
            })
            .collect();
        let state = format!(
            "{{\"day\":{},\"date\":\"{}\",\"edition_no\":{},\"edition_kicker\":\"Latest edition\",\"lead\":{},\"headlines\":[{}],\"gov\":{},\"approval\":{:.2},\"democracy\":{:.2},\"press_freedom\":{:.2},\"unrest\":{:.3},\"economy\":{{\"growth\":{:.5},\"inflation\":{:.5},\"unemployment\":{:.5},\"debt\":{:.5},\"confidence\":{:.5},\"gdp_pc\":{:.0}}},\"parties\":[{}],\"regions\":[{}],\"press\":{{\"subscribers\":{:.0},\"trust\":{:.3},\"censored_total\":{},\"censored_today\":{},\"blank\":{}}},\"next_election_day\":{},\"last_election\":{},\"chamber\":{},\"senate\":{},\"bills\":[{}],\"directives_active\":{},\"llm\":{},\"news_effects\":[{}]}}",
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
            self.economy.confidence,
            self.economy.gdp * 1_000_000.0 / NL_POP as f32,
            parties_json.join(","),
            regions_json.join(","),
            self.press.subscribers,
            self.press.trust,
            self.total_censored,
            self.last_censored_today,
            self.last_blank,
            self.next_election_day,
            match &self.last_election {
                Some(s) => format!("\"{}\"", esc(s)),
                None => "null".to_string(),
            },
            chamber_json,
            senate_json,
            bills_json.join(","),
            self.directives.len(),
            self.llm_status_json(),
            self.news_effects_json()
        );
        fs::write(web_dir.join("state.json"), state)?;
        // Truth Desk: the operator's unfiltered view — true state, what was censored, story
        // internals, directives and model traces. No password; public demo instance.
        let snap = self.kpi_snapshot();
        let wsum: f32 = self.citizens.iter().map(|c| c.weight).sum::<f32>().max(1e-6);
        let mean = |f: &dyn Fn(&crate::people::Citizen) -> f32| -> f32 {
            self.citizens.iter().map(|c| f(c) * c.weight).sum::<f32>() / wsum
        };
        let hope = mean(&|c| c.hope);
        let fear = mean(&|c| c.fear);
        let cens_aware = mean(&|c| c.censorship_awareness);
        let policy_arr = self
            .policy
            .iter()
            .map(|v| format!("{:.1}", v))
            .collect::<Vec<_>>()
            .join(",");
        let hidden = match self
            .latest_edition
            .as_ref()
            .and_then(|ed| ed.censored_story.clone())
        {
            Some(h) => format!(
                "{{\"headline\":\"{}\",\"body\":\"{}\",\"section\":\"{}\",\"topic\":{},\"tone_gov\":{:.2},\"weight\":{:.2},\"sensitive\":{}}}",
                esc(&h.headline),
                esc(&h.body),
                esc(h.section),
                h.topic.min(15),
                h.tone_gov,
                h.weight,
                h.sensitive
            ),
            None => "null".to_string(),
        };
        let ed_json = match &self.latest_edition {
            Some(ed) => ed
                .stories
                .iter()
                .map(|st| {
                    format!(
                        "{{\"headline\":\"{}\",\"section\":\"{}\",\"topic\":{},\"topic_name\":\"{}\",\"tone_gov\":{:.2},\"tone_target\":{:.2},\"weight\":{:.2},\"sensitive\":{},\"target_party\":{}}}",
                        esc(&st.headline),
                        esc(st.section),
                        st.topic.min(15),
                        esc(ISSUES[st.topic.min(15)]),
                        st.tone_gov,
                        st.tone_target,
                        st.weight,
                        st.sensitive,
                        match st.target_party {
                            Some(p) => format!("\"{}\"", self.parties[p].abbr),
                            None => "null".to_string(),
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(","),
            None => String::new(),
        };
        let dir_json = self
            .directives
            .iter()
            .map(|d| {
                format!(
                    "{{\"id\":{},\"kind\":\"{}\",\"topic\":{},\"topic_name\":\"{}\",\"dir\":{},\"strength\":{:.2},\"days_left\":{},\"total_days\":{},\"regions\":[{}],\"bill_filed\":{},\"label\":\"{}\"}}",
                    d.id,
                    match d.kind {
                        Kind::Pressure => "pressure",
                        Kind::Decision => "decision",
                    },
                    d.topic,
                    esc(ISSUES[d.topic.min(15)]),
                    d.dir,
                    d.strength,
                    d.days_left,
                    d.total_days,
                    d.regions.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(","),
                    d.bill_filed,
                    esc(&d.label)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let tail = |v: &[String], n: usize| -> String {
            v.iter()
                .rev()
                .take(n)
                .rev()
                .map(|l| format!("\"{}\"", esc(l)))
                .collect::<Vec<_>>()
                .join(",")
        };
        let party_updates: u32 = self.party_nets.iter().map(|n| n.updates).sum();
        let truth = format!(
            "{{\"day\":{},\"date\":\"{}\",\"seed\":{},\"population\":{},\"citizens\":{},\"true\":{{\"approval\":{:.2},\"trust_gov\":{:.4},\"trust_press\":{:.4},\"anger\":{:.4},\"hope\":{:.4},\"fear\":{:.4},\"unrest\":{:.4},\"turnout\":{:.4},\"press_freedom\":{:.2},\"democracy\":{:.2},\"subscribers\":{:.0},\"confidence\":{:.4},\"growth\":{:.4},\"inflation\":{:.4},\"unemployment\":{:.4},\"debt\":{:.4},\"gdp_pc\":{:.0},\"policy\":[{}]}},\"censorship\":{{\"censored_today\":{},\"blank\":{},\"total\":{},\"awareness\":{:.4},\"hidden_story\":{}}},\"edition\":[{}],\"directives\":[{}],\"models\":{{\"editor_updates\":{},\"editor_reward\":{:.3},\"forecast_mse\":{:.5},\"party_updates\":{},\"corpus\":{},\"active_threads\":{},\"llm_generated\":{},\"llm_last_error\":\"{}\",\"learning_tail\":[{}],\"editor_learning_tail\":[{}],\"events_tail\":[{}]}}}}",
            self.day,
            date_label(self.day.saturating_sub(1)),
            self.cfg.seed,
            self.cfg.population,
            self.citizens.len(),
            snap.approval,
            snap.trust_gov,
            snap.trust_press,
            snap.anger,
            hope,
            fear,
            snap.unrest,
            snap.turnout,
            snap.press_freedom,
            snap.democracy,
            snap.subscribers,
            snap.confidence,
            snap.growth,
            self.economy.inflation,
            snap.unemployment,
            self.economy.debt,
            self.economy.gdp * 1_000_000.0 / NL_POP as f32,
            policy_arr,
            self.last_censored_today,
            self.last_blank,
            self.total_censored,
            cens_aware,
            hidden,
            ed_json,
            dir_json,
            self.editor.updates,
            self.editor.total_reward,
            self.forecast_mse,
            party_updates,
            self.corpus.len(),
            self.active_threads.len(),
            self.llm_generated,
            esc(&self.llm_last_error),
            tail(&self.learning_log, 3),
            tail(&self.editor_learning, 3),
            tail(&self.events_log, 8)
        );
        fs::write(web_dir.join("truth.json"), truth)?;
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
            "Democracy {:.1}, Press Freedom {:.1}. Corpus {} headlines; editor updates {}. Poll: ",
            self.democracy, self.press_freedom, self.corpus.len(), self.editor.updates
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

    fn topic_appetite(&self) -> [f32; 16] {
        let mut out = [0.0f32; 16];
        let mut den = 0.0f32;
        // A 1-in-4 sample is plenty for an editorial salience average.
        for c in self.citizens.iter().step_by(4) {
            let w = c.weight;
            den += w;
            for t in 0..16 {
                out[t] += w * c.salience[t];
            }
        }
        for x in out.iter_mut() {
            *x /= den.max(1e-6);
        }
        let avg = out.iter().sum::<f32>() / 16.0;
        for x in out.iter_mut() {
            *x = (*x / avg.max(1e-6)).clamp(0.2, 2.5);
        }
        out
    }

    fn cat_boost(&self, cat: &str, campaign: bool) -> f32 {
        let approval = self.current_approval();
        match cat {
            "Campaign" => {
                if campaign {
                    2.2
                } else {
                    0.05
                }
            }
            "Government" => {
                if self.govt.is_some() {
                    0.9 + (100.0 - approval) / 100.0
                } else {
                    0.4
                }
            }
            "Scandal" => {
                if self.govt.is_some() {
                    0.35 + ((45.0 - approval).max(0.0) / 100.0)
                        + ((70.0 - self.press_freedom).max(0.0) / 100.0)
                } else {
                    0.02
                }
            }
            "Economy" => {
                0.8 + ((self.economy.unemployment - 0.05).max(0.0) * 8.0)
                    + ((self.economy.inflation - 0.025).max(0.0) * 8.0)
                    + ((0.018 - self.economy.growth).max(0.0) * 30.0)
            }
            "Foreign" => 0.9,
            "Crisis" => 0.9 + self.unrest * 0.8,
            _ => 0.9,
        }
    }

    fn headline_feature(
        &self,
        h: &Headline,
        appetite: &[f32; 16],
        campaign: bool,
        special: bool,
    ) -> [f32; EDITOR_FEATURES] {
        let topic = h.topic.min(15);
        let app = appetite[topic];
        let boost = if special { 1.5 } else { self.cat_boost(&h.cat, campaign) };
        let cont = if h.stage > 0 { 1.0 } else { 0.0 };
        let novelty = 1.0 / (1.0 + self.coverage[topic]);
        let sens = if h.section == "Scandal" || h.tone < -0.4 { 1.0 } else { 0.0 };
        let reader = (app * 0.5 + 0.25 + if h.section == "Campaign" { 0.1 } else { 0.0 }).clamp(0.0, 1.5);
        [
            app,
            h.tone,
            h.weight,
            cont,
            novelty,
            boost.min(3.0),
            sens,
            h.stage as f32 / 4.0,
            if special { 1.0 } else { 0.0 },
            reader,
        ]
    }

    fn body_for_headline(&self, h: &Headline, _day: u32, rng: &mut Rng) -> String {
        let approval = self.current_approval();
        let econ_fact = format!(
            "Official figures put growth at {:.1}%, inflation at {:.1}% and unemployment at {:.1}%.",
            self.economy.growth * 100.0,
            self.economy.inflation * 100.0,
            self.economy.unemployment * 100.0
        );
        let mut bank: Vec<String> = Vec::new();
        match h.section.as_str() {
            "Economy" => {
                bank.push(econ_fact.clone());
                bank.push(format!(
                    "The Statistics Office briefed ministers this morning: growth is running at {:.1}% while prices are rising at {:.1}%.",
                    self.economy.growth * 100.0,
                    self.economy.inflation * 100.0
                ));
                bank.push(format!(
                    "For an average household, the figures mean tighter budgets: unemployment stands at {:.1}% and real wages are lagging prices.",
                    self.economy.unemployment * 100.0
                ));
            }
            "Health" => {
                bank.push("Health officials say waiting lists remain above the level ministers inherited, with staff shortages worst outside the capital.".to_string());
                bank.push("Clinicians warn that emergency departments are treating patients in corridors during peak hours, while planned operations slip.".to_string());
                bank.push("The health ministry says extra capacity is coming, but hospital boards say the shortages are in staff, not beds.".to_string());
            }
            "Housing" => {
                bank.push("Housing groups say the squeeze is sharpest in the rental market, where asking rents are rising faster than wages.".to_string());
                bank.push("Estate agents report bidding wars in the cities, while builders blame planning delays and the cost of materials.".to_string());
                bank.push("Councils say temporary accommodation is full, and charities warn that eviction notices are on the rise.".to_string());
            }
            "Education" => {
                bank.push("Head teachers say vacancies and repairs backlogs come up at every staff meeting.".to_string());
                bank.push("Unions say class sizes are climbing fastest in schools serving the poorest districts.".to_string());
                bank.push("Parents have collected a petition, arguing that the repairs cannot wait for the next budget.".to_string());
            }
            "Climate" => {
                bank.push("Scientists warn that extreme weather is arriving earlier each year, putting flood defences and emergency plans under strain.".to_string());
                bank.push("Local authorities say drainage and sea defences need investment now, not after the next storm.".to_string());
                bank.push("Farmers and residents disagree about the cause, but both say the weather has become harder to predict.".to_string());
            }
            "Scandal" => {
                bank.push("Documents seen by this newspaper raise fresh questions about who signed off the spending and who was told what.".to_string());
                bank.push("The official account has shifted twice since the first receipts surfaced, and committee members want the papers released.".to_string());
                bank.push("Opposition parties say the public has a right to know whether ministerial rules were followed.".to_string());
            }
            "Campaign" => {
                bank.push("With the campaign in its final stretch, strategists on all sides are fighting for the same small group of undecided voters.".to_string());
                bank.push("Party workers were out in force, and internal polling seen by this newspaper suggests the race is tighter than the public polls.".to_string());
                bank.push("The issue has become a test of character as much as policy, with both camps claiming the momentum.".to_string());
            }
            "World" => {
                bank.push("Diplomats in The Hague say the government is watching the talks closely, aware that small open economies feel foreign shocks first.".to_string());
                bank.push("The Union's briefing note warns member states to expect pressure on trade and energy prices.".to_string());
                bank.push("Foreign ministry officials said they were in contact with allies, though details of the talks remain confidential.".to_string());
            }
            "Crime" => {
                bank.push("Police figures and court lists point to mounting pressure on the justice system, with cases taking longer to clear.".to_string());
                bank.push("Local residents say the visible presence on the street has fallen, even as recorded offences rise.".to_string());
                bank.push("Magistrates warn that delays push defendants and witnesses out of the process before trials finish.".to_string());
            }
            "Tech" => {
                bank.push("Security experts say public bodies are still catching up with threats that move faster than procurement rules.".to_string());
                bank.push("The data protection office has asked for a full account of what was held and who had access.".to_string());
                bank.push("Contractors say the systems are being patched, but admit that older records are harder to secure.".to_string());
            }
            "Infrastructure" => {
                bank.push("Engineers warn that deferring maintenance now tends to raise the final bill later.".to_string());
                bank.push("Commuters reported longer journeys again this morning, with the operator blaming staff shortages and aging rolling stock.".to_string());
                bank.push("Local businesses say repeated disruption is costing them customers and staff.".to_string());
            }
            "Rural" => {
                bank.push("Farmers say input costs and the weather leave little room for error this season.".to_string());
                bank.push("Agricultural cooperatives warn that smaller holdings are being squeezed first.".to_string());
                bank.push("Rural councillors say the village services that hold these communities together are thinning out.".to_string());
            }
            "Culture" => {
                bank.push("For a small country, the result drew attention far beyond the stadium.".to_string());
                bank.push("Supporters packed the streets, and the club said the win would help fund its youth academy.".to_string());
                bank.push("Even rival fans admitted the occasion was special.".to_string());
            }
            _ => {
                bank.push("The issue has moved to the centre of the political argument, with the government defending its record and opponents demanding a new plan.".to_string());
                bank.push("Community groups say the practical effects are being felt long before the political argument is settled.".to_string());
                bank.push("Officials insist the process is on track, though they decline to set a date for the next decision.".to_string());
            }
        }
        let detail = &bank[rng.below(bank.len())];
        // Tie the quote to a party named in the headline where possible.
        let mut p = rng.below(NPARTIES);
        for (i, abbr) in crate::world::PARTY_ABBR.iter().enumerate() {
            if h.text.contains(abbr) {
                p = i;
                break;
            }
        }
        let leader = self.parties[p].leader_name;
        let party = self.parties[p].abbr;
        let quotes = [
            format!(
                "{} said ministers had \"lost control of the facts\" and called for a statement in the Chamber.",
                leader
            ),
            format!(
                "{} said the government was \"listening\" but insisted the plan was on track.",
                leader
            ),
            format!(
                "A spokesperson for {} said voters would not forgive delay, while ministers pointed to the wider picture.",
                party
            ),
            format!(
                "{} accused the government of \"governing by press release\" and promised to put the issue to a vote.",
                leader
            ),
        ];
        let quote = &quotes[rng.below(quotes.len())];
        let consequences = [
            "Officials said a further announcement is expected within days.",
            "The next test will come at the weekly cabinet meeting.",
            "Opposition parties are preparing amendments and a committee request.",
            "Both sides privately concede the issue will dominate the next week of politics.",
        ];
        let consequence = consequences[rng.below(consequences.len())];
        format!(
            "{} {} {} Government approval stands at {:.0}%.",
            detail, quote, consequence, approval
        )
    }

    /// Headline metadata without the article body; the body is generated only for the
    /// five stories the editor actually selects.
    fn corpus_story_bare(&self, h: &Headline) -> Story {
        // A corpus row may name a party slot that no longer exists (the corpus is
        // generated from a wider party set). Treat it as unattributed rather than
        // storing an out-of-range index that panics later in serialization/effects.
        let target = usize::try_from(h.target_party)
            .ok()
            .filter(|&p| p < self.parties.len());
        Story {
            topic: h.topic.min(15),
            section: section_static(&h.section),
            headline: h.text.clone(),
            body: String::new(),
            tone_gov: h.tone,
            target_party: target,
            tone_target: if target.is_some() { h.tone * 0.3 } else { 0.0 },
            weight: h.weight,
            sensitive: h.cat == "Scandal" || h.tone < -0.5,
        }
    }

    fn make_candidates(&mut self, day: u32, campaign: bool) -> (Vec<CandidateMeta>, Vec<Story>) {
        let appetite = self.topic_appetite();
        let mut cands: Vec<CandidateMeta> = Vec::new();
        // Topics under an active pressure directive get their news supply regenerated
        // from the directive/state (newsgen) instead of the historical corpus.
        let directed_topics: Vec<usize> = self
            .directives
            .iter()
            .filter(|d| d.kind == Kind::Pressure)
            .map(|d| d.topic.min(15))
            .collect();
        let rng = self.rng.derive(4700 + day as u64);
        let mut rng = rng.clone();

        // 1. Continuations of active threads.
        let active = self.active_threads.clone();
        let mut keep_active = Vec::new();
        for a in active {
            if a.stage < 4 && day.saturating_sub(a.last_day) <= 12 {
                if let Some(&idx) = self
                    .headline_index
                    .get(&(a.arc.clone(), a.thread, a.stage + 1))
                {
                    let h = self.corpus[idx].clone();
                    if !directed_topics.contains(&h.topic.min(15)) {
                        let feat = self.headline_feature(&h, &appetite, campaign, false);
                        let story = self.corpus_story_bare(&h);
                        cands.push(CandidateMeta {
                            story,
                            headline_idx: Some(idx),
                            feat,
                        });
                    }
                }
                keep_active.push(a);
            }
        }
        self.active_threads = keep_active;

        // 2. New starts: at most one per topic per day; scandals are occasional,
        // campaign stories only run during a campaign.
        let arc_order = self.arc_order.clone();
        let mut used_topics = [false; 16];
        for arc in &arc_order {
            let Some(starts) = self.starts_by_arc.get(arc) else { continue };
            if starts.is_empty() {
                continue;
            }
            let sample = self.corpus[starts[0]].clone();
            if sample.cat == "Campaign" && !campaign {
                continue;
            }
            if sample.cat == "Scandal" {
                let p = if self.current_approval() < 40.0 { 0.5 } else { 0.3 };
                if !rng.chance(p) {
                    continue;
                }
            }
            let topic = sample.topic.min(15);
            if used_topics[topic] {
                continue;
            }
            let n = 1;
            let _ = n;
            let idx = starts[rng.below(starts.len())];
            if cands.iter().any(|c| c.headline_idx == Some(idx)) {
                continue;
            }
            used_topics[topic] = true;
            if directed_topics.contains(&topic) {
                continue;
            }
            let h = self.corpus[idx].clone();
            let feat = self.headline_feature(&h, &appetite, campaign, false);
            let story = self.corpus_story_bare(&h);
            cands.push(CandidateMeta {
                story,
                headline_idx: Some(idx),
                feat,
            });
        }

        // 2b. Forward-generated threads for active pressure directives: the story is
        // rewritten from topic x direction x stage x province and the live numbers.
        let mut gen_updates: Vec<(usize, u8)> = Vec::new();
        let mut gen_jobs: Vec<(usize, u8)> = Vec::new();
        for (ti, t) in self.gen_threads.iter().enumerate() {
            let elapsed = day.saturating_sub(t.born_day);
            let st = (elapsed / 4).min(2) as u8;
            if st != t.stage {
                gen_updates.push((ti, st));
            }
            gen_jobs.push((ti, st));
        }
        for (ti, st) in gen_jobs {
            let t = self.gen_threads[ti].clone();
            let mut grng = self.rng.derive(5400 + day as u64 + ti as u64 * 17);
            let ctx = self.news_ctx(t.topic);
            let gs = newsgen::story(t.topic, t.dir, st, t.region, t.strength, &ctx, &mut grng);
            let story = Story {
                topic: t.topic.min(15),
                section: "Politics",
                headline: gs.headline,
                body: gs.body,
                tone_gov: gs.tone,
                target_party: None,
                tone_target: 0.0,
                weight: gs.weight,
                sensitive: gs.sensitive,
            };
            let app = appetite[t.topic.min(15)];
            let feat = [
                app,
                gs.tone,
                gs.weight,
                0.85,
                1.0 / (1.0 + self.coverage[t.topic.min(15)]),
                1.5,
                if gs.sensitive { 1.0 } else { 0.0 },
                st as f32 / 4.0,
                1.0,
                (app * 0.5 + 0.25).clamp(0.0, 1.5),
            ];
            cands.push(CandidateMeta {
                story,
                headline_idx: None,
                feat,
            });
        }
        for (ti, st) in gen_updates {
            if let Some(t) = self.gen_threads.get_mut(ti) {
                t.stage = st;
                t.last_day = day;
            }
        }

        // 2c. LLM-written stories: kept in a short queue so they get printed rather than
        // discarded after a single day, and expire after a week.
        let llm_now: Vec<Story> = self
            .llm_queue
            .iter()
            .filter(|(_, born, _)| day.saturating_sub(*born) <= 6)
            .take(4)
            .map(|(st, _, _)| st.clone())
            .collect();
        for story in llm_now {
            let app = appetite[story.topic.min(15)];
            let tone = story.tone_gov;
            let weight = story.weight;
            let sens = if story.sensitive || tone < -0.5 { 1.0 } else { 0.0 };
            let feat = [
                app,
                tone,
                weight,
                0.15,
                1.0,
                2.0,
                sens,
                0.15,
                1.0,
                (app * 0.5 + 0.35).clamp(0.0, 1.5),
            ];
            cands.push(CandidateMeta {
                story,
                headline_idx: None,
                feat,
            });
        }

        // 3. Special happened-events from the world (bills, elections, midterms).
        let pending: Vec<Story> = self.pending_stories.drain(..).collect();
        for story in pending {
            let tone = story.tone_gov;
            let weight = story.weight;
            let sens = if story.section == "Scandal" || story.tone_gov < -0.4 { 1.0 } else { 0.0 };
            let feat = [
                0.8,
                tone,
                weight,
                0.0,
                1.0,
                1.8,
                sens,
                0.0,
                1.0,
                0.9,
            ];
            cands.push(CandidateMeta {
                story,
                headline_idx: None,
                feat,
            });
        }

        // 4. Foreign wire: a handful of world items available to foreign-media citizens.
        let mut wire = Vec::new();
        let mut tries = 0;
        while wire.len() < 3 && tries < 60 {
            tries += 1;
            let idx = rng.below(self.corpus.len());
            let h = &self.corpus[idx];
            if h.section == "World" || h.cat == "Foreign" {
                let story = self.corpus_story_bare(h);
                wire.push(story);
            }
        }
        (cands, wire)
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
                self.parties[p].senate_seats as f32 / SENATE_SEATS as f32,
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
        // Dissolution: bills still in the pipeline die with the old chamber.
        self.pending_senate.clear();
        self.renovelle.clear();
        let result = run_election(
            &self.citizens,
            &self.parties,
            &mut self.rng.derive(8000 + day as u64),
            &self.campaign_effect,
            day,
        );
        self.elections_run += 1;
        self.last_house_day = day;
        self.election_shares = result.votes;
        for p in 0..NPARTIES {
            let prev = self.parties[p].seats;
            self.parties[p].seats = result.seats[p];
            self.chamber[p] = result.seats[p];
            let delta = result.seats[p] as i32 - prev as i32;
            let reward = delta as f32 / CHAMBER_SEATS as f32 + if self.parties[p].in_government { -0.01 } else { 0.0 };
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
        self.last_senate_day = day;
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
            headline: "Provincial vote redraws the Eerste Kamer".to_string(),
            body: format!(
                "Voters in the twelve provinces elected new Provinciale Staten, which in turn choose the 75 senators. The Senate now stands: {}. \
                 The government's ability to pass bills is now in the hands of a chamber with \
                 its own electoral clock: the Tweede Kamer is not up for election.",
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
        // A control-centre decision directive files its bill first; then novelles; else the
        // cabinet's own agenda (largest distance between policy and agreement).
        let mut bill_opt: Option<Bill> = None;
        for d in self.directives.iter_mut() {
            if d.kind == Kind::Decision && !d.bill_filed {
                let old = self.policy[d.topic];
                let step = (d.strength * 8.0).clamp(8.0, 24.0) * if d.dir > 0 { 1.0 } else { -1.0 };
                let newp = (old + step).clamp(0.0, 100.0);
                d.bill_filed = true;
                bill_opt = Some(Bill {
                    issue: d.topic,
                    new_position: newp,
                    old_position: old,
                    sponsor: govt.pm_party,
                    title: format!("Cabinet {} bill ({})", ISSUES[d.topic], d.label),
                });
                break;
            }
        }
        if bill_opt.is_none() {
            bill_opt = self.renovelle.pop();
        }
        let mut bill = match bill_opt {
            Some(b) => b,
            None => match propose_bill(&self.parties, &govt, &self.policy, day) {
                Some(b) => b,
                None => return,
            },
        };
        // Optional LLM narrator: a realistic Dutch bill title and one-line explanation.
        let dir_label = self
            .directives
            .iter()
            .find(|d| d.kind == Kind::Decision && d.bill_filed && d.topic == bill.issue)
            .map(|d| d.label.clone());
        if let Some(title) = self.llm_bill_title(&bill, day, dir_label.as_deref()) {
            bill.title = title;
        }
        let bill_for_log = bill.clone();
        let (passed_lower, yes_lower) = vote_chamber(&self.parties, &govt, &bill, &mut self.rng.derive(8300 + day as u64));
        let topic = bill_for_log.issue;
        self.bills_recent.push(BillRecord {
            day,
            issue: topic,
            title: bill_for_log.title.clone(),
            stage: "house",
            passed: passed_lower,
            yes: yes_lower,
            new_position: bill_for_log.new_position,
        });
        if passed_lower {
            let review_day = day + 10 + self.rng.derive(8350 + day as u64).below(5) as u32;
            self.pending_senate.push(PendingBill {
                bill: bill_for_log.clone(),
                house_day: day,
                review_day,
                yes_lower,
            });
            let short_title = bill_for_log
                .title
                .split(" — ")
                .next()
                .unwrap_or(&bill_for_log.title)
                .to_string();
            let headline = format!("Tweede Kamer backs {}; Senate to review", short_title);
            let body = format!(
                "The Tweede Kamer voted in favour ({} seats) of {} ({}), moving the policy dial from {:.0} toward {:.0}. The Eerste Kamer will scrutinise the text from {} before its final vote; senators cannot amend it and the cabinet has no automatic majority there.",
                yes_lower, bill_for_log.title, ISSUES[topic], bill_for_log.old_position, bill_for_log.new_position, date_label(review_day)
            );
            self.pending_stories.push(Story {
                topic,
                section: "Politics",
                headline,
                body,
                tone_gov: 0.15,
                target_party: Some(govt.pm_party),
                tone_target: 0.05,
                weight: 0.8,
                sensitive: false,
            });
        } else {
            self.bills_failed += 1;
            let mut g2 = govt.clone();
            g2.bills_failed += 1;
            self.govt = Some(g2);
            let headline = format!("Government's {} bill defeated in the Tweede Kamer", ISSUES[topic]);
            let body = format!(
                "The Chamber voted against the {} bill ({} seats in favour). The proposal never reaches the Senate; the government will have to try again. Policy stays at {:.0}.",
                ISSUES[topic], yes_lower, bill_for_log.old_position
            );
            self.pending_stories.push(Story {
                topic,
                section: "Politics",
                headline,
                body,
                tone_gov: -0.35,
                target_party: Some(govt.pm_party),
                tone_target: -0.1,
                weight: 0.8,
                sensitive: false,
            });
        }
        self.trim_bill_records();
    }

    fn trim_bill_records(&mut self) {
        if self.bills_recent.len() > 12 {
            let drop = self.bills_recent.len() - 12;
            self.bills_recent.drain(0..drop);
        }
    }

    /// Senate review: bills whose scheduled review day has arrived are approved or rejected
    /// as a whole. A rejection is final and opens the novelle path.
    fn senate_review_step(&mut self, day: u32) {
        if self.pending_senate.is_empty() {
            return;
        }
        let Some(govt) = self.govt.clone() else {
            return;
        };
        let mut due: Vec<PendingBill> = Vec::new();
        let mut keep: Vec<PendingBill> = Vec::new();
        for p in self.pending_senate.drain(..) {
            if p.review_day <= day {
                due.push(p);
            } else {
                keep.push(p);
            }
        }
        self.pending_senate = keep;
        for (i, p) in due.into_iter().enumerate() {
            let bill = p.bill.clone();
            let topic = bill.issue;
            let (sen_ok, yes_senate) = vote_senate(
                &self.parties,
                &govt,
                &bill,
                &mut self.rng.derive(8400 + day as u64 + i as u64 * 7),
            );
            self.bills_recent.push(BillRecord {
                day,
                issue: topic,
                title: bill.title.clone(),
                stage: "senate",
                passed: sen_ok,
                yes: yes_senate,
                new_position: bill.new_position,
            });
            if sen_ok {
                self.policy[topic] = bill.new_position;
                self.bills_passed += 1;
                let mut g2 = govt.clone();
                g2.bills_passed += 1;
                self.govt = Some(g2);
                let headline = format!("Eerste Kamer approves {} bill; policy shifts", ISSUES[topic]);
                let body = format!(
                    "The Senate concurred with {} votes, so the {} bill takes effect and the policy dial moves from {:.0} to {:.0}. Senators voted on the text as a whole: no amendments were possible and the chamber does not depend on the cabinet's confidence.",
                    yes_senate, ISSUES[topic], bill.old_position, bill.new_position
                );
                self.pending_stories.push(Story {
                    topic,
                    section: "Politics",
                    headline,
                    body,
                    tone_gov: 0.2,
                    target_party: Some(govt.pm_party),
                    tone_target: 0.08,
                    weight: 0.8,
                    sensitive: false,
                });
            } else {
                self.bills_failed += 1;
                let mut g2 = govt.clone();
                g2.bills_failed += 1;
                self.govt = Some(g2);
                let novelle = self.rng.derive(8450 + day as u64).chance(0.55);
                if novelle {
                    let mid = (bill.old_position + bill.new_position) / 2.0;
                    self.renovelle.push(Bill {
                        issue: topic,
                        old_position: bill.old_position,
                        new_position: mid,
                        sponsor: govt.pm_party,
                        title: format!("Novelle: amended {} bill", ISSUES[topic]),
                    });
                }
                let headline = format!(
                    "Eerste Kamer blocks {} bill{}",
                    ISSUES[topic],
                    if novelle { "; cabinet prepares novelle" } else { "" }
                );
                let body = format!(
                    "The Senate refused the {} bill with only {} votes in favour ({} needed), although the Tweede Kamer had approved it with {} seats. {}. A rejection is final; the cabinet can only return with a new or amended proposal.",
                    ISSUES[topic], yes_senate, SENATE_MAJORITY, p.yes_lower,
                    if novelle {
                        "The government announced an amended bill (novelle) to meet the senators' objections"
                    } else {
                        "Ministers said the proposal is withdrawn"
                    }
                );
                self.pending_stories.push(Story {
                    topic,
                    section: "Politics",
                    headline,
                    body,
                    tone_gov: -0.35,
                    target_party: Some(govt.pm_party),
                    tone_target: -0.1,
                    weight: 0.85,
                    sensitive: false,
                });
            }
        }
        self.trim_bill_records();
    }

    pub(crate) fn tick(&mut self) -> io::Result<()> {
        let day = self.day;
        let kpi_before = self.kpi_snapshot();
        self.apply_directives(day);
        let campaign = day >= self.campaign_start && day < self.next_election_day;
        for c in self.coverage.iter_mut() {
            *c *= 0.82;
        }
        let approval_before = self.current_approval();
        // Dawn: economy.
        self.economy.step(&mut self.rng.derive(100 + day as u64), &self.policy, approval_before / 100.0);
        self.econ_net_hook(day);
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
        // 2. Build candidates; the small editor model chooses the edition.
        let (cands, wire) = self.make_candidates(day, campaign);
        let feats: Vec<[f32; EDITOR_FEATURES]> = cands.iter().map(|c| c.feat).collect();
        let (picked, sels) = self.editor.select(
            &feats,
            5,
            &mut self.rng.derive(5100 + day as u64),
        );
        let mut chosen: Vec<Story> = Vec::new();
        let mut chosen_meta: Vec<(Option<usize>, String)> = Vec::new();
        let mut body_rng = self.rng.derive(5150 + day as u64);
        for &gi in &picked {
            if gi < cands.len() {
                let mut st = cands[gi].story.clone();
                if let Some(hi) = cands[gi].headline_idx {
                    st.body = self.body_for_headline(&self.corpus[hi], day, &mut body_rng);
                }
                chosen_meta.push((cands[gi].headline_idx, st.headline.clone()));
                chosen.push(st);
            }
        }
        // LLM-written stories get a guaranteed slot (second story, or the lead when the
        // page is otherwise empty) so the narrator actually reaches the printed paper.
        if let Some((st, _, _)) = self
            .llm_queue
            .iter()
            .find(|(_, born, _)| day.saturating_sub(*born) <= 6)
            .cloned()
        {
            if !chosen.iter().any(|c| c.headline == st.headline) {
                let pos = if chosen.is_empty() { 0 } else { 1.min(chosen.len()) };
                chosen.insert(pos, st);
                if chosen.len() > 5 {
                    chosen.pop();
                }
            }
        }
        // Update active story threads and topic coverage for what was chosen.
        for (hi, _) in &chosen_meta {
            if let Some(idx) = hi {
                let h = self.corpus[*idx].clone();
                if h.stage == 0 {
                    self.active_threads.push(ActiveThread {
                        arc: h.arc.clone(),
                        thread: h.thread,
                        stage: 0,
                        last_day: day,
                    });
                } else if let Some(a) = self
                    .active_threads
                    .iter_mut()
                    .find(|a| a.arc == h.arc && a.thread == h.thread)
                {
                    a.stage = h.stage;
                    a.last_day = day;
                }
                self.coverage[h.topic.min(15)] += 1.0;
            }
        }
        self.active_threads.retain(|a| a.stage < 4);
        let poll_line = self.poll_line();
        let edition = self.press.assemble_edition(
            &mut self.rng.derive(5000 + day as u64),
            day,
            chosen,
            self.current_approval(),
            self.democracy,
            self.press_freedom,
            self.cfg.no_censor,
            &poll_line,
        );
        let scandal_today = edition.stories.iter().any(|s| s.section == "Scandal");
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
        // 3. Citizens read and update; regional forecast nets learn every third day.
        let train_forecast = !self.cfg.freeze_nets && day % 3 == 0;
        let before_regions = if train_forecast {
            region_trusts(&self.citizens)
        } else {
            [0.0f32; NREGIONS]
        };
        let mean_tone = if edition.stories.is_empty() {
            0.0
        } else {
            edition.stories.iter().map(|s| s.tone_gov).sum::<f32>() / edition.stories.len() as f32
        };
        let reading = citizen_day(
            &mut self.citizens,
            &edition.stories,
            &wire,
            econ_appr,
            day,
            blank,
            &mut self.rng.derive(6000 + day as u64),
        );
        // The editor model learns from reader engagement with each pick.
        let aud = reading.audience.max(1.0);
        let eng_mean = reading.engagement.iter().sum::<f32>() / edition.stories.len().max(1) as f32;
        if !self.cfg.freeze_nets && !reading.engagement.is_empty() {
            let _ = eng_mean;
        }
        let mut slot_rewards = vec![0.0f32; sels.len()];
        for (slot, (_, headline)) in chosen_meta.iter().enumerate() {
            let reward = if let Some(pos) = edition.stories.iter().position(|s| s.headline == *headline) {
                (reading.engagement[pos] / aud - 1.0).clamp(-1.0, 2.0)
            } else {
                -0.2
            };
            if slot < slot_rewards.len() {
                slot_rewards[slot] = reward;
            }
        }
        if !self.cfg.freeze_nets {
            self.editor.reinforce_batch(&sels, &slot_rewards);
        }
        for (slot, _) in chosen_meta.iter().enumerate() {
            if slot < sels.len() {
                self.editor_learning.push(format!(
                    "{{\"day\":{},\"actor\":\"editor\",\"slot\":{},\"chosen\":{},\"reward\":{:.4},\"baseline\":{:.4},\"updates\":{}}}",
                    day, slot, sels[slot].chosen_global, slot_rewards[slot], self.editor.baseline, self.editor.updates
                ));
            }
        }
        let reg_aggs: [RegionAggregate; NREGIONS] = region_aggregates(&self.citizens);
        let after_regions = if train_forecast {
            let mut a = [0.0f32; NREGIONS];
            for r in 0..NREGIONS {
                a[r] = reg_aggs[r].approval;
            }
            a
        } else {
            [0.0f32; NREGIONS]
        };
        // Roll the regional aggregates up to national averages.
        let mut sum_trust = 0.0f32;
        let mut sum_press = 0.0f32;
        let mut sum_anger = 0.0f32;
        let mut sum_cens = 0.0f32;
        let mut sum_turn = 0.0f32;
        let mut sum_weight = 0.0f32;
        for r in 0..NREGIONS {
            let w = reg_aggs[r].population;
            sum_weight += w;
            sum_trust += w * reg_aggs[r].approval;
            sum_press += w * reg_aggs[r].press_trust;
            sum_anger += w * reg_aggs[r].anger;
            sum_cens += w * reg_aggs[r].censorship_awareness;
            sum_turn += w * reg_aggs[r].turnout;
        }
        let denom = sum_weight.max(1e-6);
        let trust = sum_trust / denom;
        let avg_press_trust = sum_press / denom;
        let anger = sum_anger / denom;
        let cens_awareness = sum_cens / denom;
        let turnout_mean = sum_turn / denom;
        if train_forecast {
            for r in 0..NREGIONS {
                let after = after_regions[r];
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
                let mse = self.forecast_nets[r].learn(&x, delta);
                if mse > 0.0 {
                    self.forecast_mse = 0.98 * self.forecast_mse + 0.02 * mse;
                }
            }
        }
        // Update public standing and government approval. Party polling is weekly
        // (campaign days update daily in campaign_step; election day updates on the night).
        if !campaign && day % 7 == 0 {
            let shares = support_shares(&self.citizens, &self.parties);
            // Published polls carry a little sampling/house-effect noise around the true
            // standing, as real polls do (the support model itself is unchanged).
            let mut noisy = shares;
            let mut poll_rng = self.rng.derive(7000 + day as u64);
            let mut sum = 0.0f32;
            for p in 0..NPARTIES {
                noisy[p] = (noisy[p] + 0.0065 * poll_rng.gauss()).max(0.004);
                sum += noisy[p];
            }
            for x in noisy.iter_mut() {
                *x /= sum.max(1e-6);
            }
            update_support(&mut self.parties, &noisy);
        }
        if let Some(g) = self.govt.as_mut() {
            g.approval = (trust * 100.0).clamp(0.0, 100.0);
        }
        self.press.trust = (self.press.trust * 0.98 + avg_press_trust * 0.02).clamp(0.0, 1.0);
        // 4. Politics: legislation and scandal/censure.
        if day % 10 == 0 && self.govt.is_some() {
            self.legislative_step(day);
        }
        self.senate_review_step(day);
        if let Some(g) = self.govt.as_ref() {
            let ppr_in = g.coalition.contains(&POPULIST_ID);
            if ppr_in && self.rng.derive(9000 + day as u64).chance(0.004) {
                self.democracy = (self.democracy - 0.35).clamp(0.0, 100.0);
                self.press_freedom = (self.press_freedom - 0.5).clamp(0.0, 100.0);
            }
        }
        if censored_today > 0 {
            self.press_freedom = (self.press_freedom - 0.10).clamp(0.0, 100.0);
            self.democracy = (self.democracy - 0.015).clamp(0.0, 100.0);
        } else {
            // A free press recovers when the government stops interfering; institutions
            // do not slide forever on their own.
            self.press_freedom = (self.press_freedom + 0.0015 * (84.0 - self.press_freedom))
                .clamp(0.0, 100.0);
        }
        self.democracy = (self.democracy + 0.0006 * (82.0 - self.democracy)).clamp(0.0, 100.0);
        if scandal_today {
            if let Some(g) = self.govt.as_mut() {
                g.approval = (g.approval - 1.5).clamp(0.0, 100.0);
            }
        }
        if let Some(g) = self.govt.as_mut() {
            if g.approval < 22.0 {
                g.censure_days += 1;
            } else if g.censure_days > 0 {
                g.censure_days -= 1;
            }
        }
        let collapse = self
            .govt
            .as_ref()
            .map(|g| g.censure_days >= 21)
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
        // 5. Press business and unrest. Circulation moves toward a trust-linked target
        // (60k subscribers at seed; trust 0.45 keeps ~54k, trust 0.7 grows toward ~67k);
        // censorship costs readers on the day. No hard cliff at 8k.
        let sub_target = 60_000.0 * (0.55 + 0.75 * self.press.trust)
            - 500.0 * censored_today as f32;
        self.press.subscribers = (self.press.subscribers
            + 0.002 * (sub_target - self.press.subscribers))
            .clamp(30_000.0, 120_000.0);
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
            cens_awareness,
            turnout_mean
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
        self.economy_log.push(format!(
            "{{\"day\":{},\"growth\":{:.4},\"inflation\":{:.4},\"unemployment\":{:.4},\"debt\":{:.4},\"confidence\":{:.4},\"gdp\":{:.1},\"gdp_pc\":{:.0}}}",
            day,
            self.economy.growth * 100.0,
            self.economy.inflation * 100.0,
            self.economy.unemployment * 100.0,
            self.economy.debt * 100.0,
            self.economy.confidence * 100.0,
            self.economy.gdp,
            self.economy.gdp * 1_000_000.0 / NL_POP as f32
        ));
        let arr = |vals: [f32; NREGIONS]| {
            vals.iter().map(|v| format!("{:.2}", v)).collect::<Vec<_>>().join(",")
        };
        let mut ap = [0.0f32; NREGIONS];
        let mut ec = [0.0f32; NREGIONS];
        let mut pr = [0.0f32; NREGIONS];
        let mut ang = [0.0f32; NREGIONS];
        let mut tu = [0.0f32; NREGIONS];
        let mut ce = [0.0f32; NREGIONS];
        for r in 0..NREGIONS {
            ap[r] = reg_aggs[r].approval * 100.0;
            ec[r] = reg_aggs[r].econ_perception * 100.0;
            pr[r] = reg_aggs[r].press_trust * 100.0;
            ang[r] = reg_aggs[r].anger * 100.0;
            tu[r] = reg_aggs[r].turnout * 100.0;
            ce[r] = reg_aggs[r].censorship_awareness * 100.0;
        }
        let top_issue_arr = reg_aggs.iter().map(|a| a.top_issue.to_string()).collect::<Vec<_>>().join(",");
        self.regions_log.push(format!(
            "{{\"day\":{},\"approval\":[{}],\"econ\":[{}],\"press\":[{}],\"anger\":[{}],\"turnout\":[{}],\"cens\":[{}],\"top_issue\":[{}]}}",
            day,
            arr(ap),
            arr(ec),
            arr(pr),
            arr(ang),
            arr(tu),
            arr(ce),
            top_issue_arr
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
        let kpi_after = self.kpi_snapshot();
        self.record_story_effects(day, &edition, kpi_before, kpi_after);
        self.latest_edition = Some(edition);
        self.llm_tick(day);
        self.day += 1;
        Ok(())
    }

    // ---- Optional LLM narrator (news + bill texts) -------------------------------------

    fn llm_status_json(&self) -> String {
        let base = self.llm.public_json();
        let extra = format!(
            ",\"last_error\":\"{}\",\"generated\":{},\"pending\":{},\"last_day\":{},\"queue\":{},\"queued\":\"{}\"",
            llm::clean(&self.llm_last_error, 200),
            self.llm_generated,
            if self.llm_inflight.is_some() { 1 } else { 0 },
            self.llm_last_day.map(|d| d.to_string()).unwrap_or_else(|| "null".to_string()),
            self.llm_queue.len(),
            llm::clean(self.llm_queue.first().map(|(s, _, _)| s.headline.as_str()).unwrap_or(""), 100)
        );
        format!("{}{}}}", base.trim_end_matches('}'), extra)
    }

    fn topic_section(topic: usize) -> &'static str {
        match topic {
            0 | 4 => "Economy",
            1 | 2 | 3 | 7 => "Society",
            5 => "Housing",
            6 | 12 | 13 => "Politics",
            8 => "Climate",
            9 => "Rural",
            10 => "World",
            11 => "Crime",
            14 => "Tech",
            15 => "Infrastructure",
            _ => "Society",
        }
    }

    fn llm_context_block(&self, day: u32) -> String {
        let mut u = String::new();
        u.push_str(&format!("Dag {} ({}).\n", day + 1, crate::world::date_label(day)));
        if let Some(g) = &self.govt {
            let names: Vec<String> = g
                .coalition
                .iter()
                .map(|p| format!("{} ({})", self.parties[*p].name, self.parties[*p].abbr))
                .collect();
            u.push_str(&format!(
                "Regering: coalitie {}; premier {} ({}). Goedkeuring regering: {:.0}%.\n",
                names.join(", "),
                g.pm_name,
                self.parties[g.pm_party].abbr,
                g.approval
            ));
        } else {
            u.push_str("Regering: demissionair; er komen verkiezingen aan.\n");
        }
        let mut ranked: Vec<usize> = (0..NPARTIES).collect();
        ranked.sort_by(|a, b| self.parties[*b].poll.total_cmp(&self.parties[*a].poll));
        u.push_str("Peilingen: ");
        u.push_str(
            &ranked
                .iter()
                .take(6)
                .map(|p| {
                    format!(
                        "{} {} {:.1}%",
                        self.parties[*p].abbr, self.parties[*p].leader_name, self.parties[*p].poll * 100.0
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
        );
        u.push_str(&format!(
            ".\nEconomie: groei {:.1}%, inflatie {:.1}%, werkloosheid {:.1}%, staatsschuld {:.0}% bbp.\n",
            self.economy.growth * 100.0,
            self.economy.inflation * 100.0,
            self.economy.unemployment * 100.0,
            self.economy.debt * 100.0
        ));
        let anger = self.citizens.iter().map(|c| c.anger * c.weight).sum::<f32>()
            / self.citizens.iter().map(|c| c.weight).sum::<f32>().max(1e-6);
        let turnout = self.citizens.iter().map(|c| c.turnout * c.weight).sum::<f32>()
            / self.citizens.iter().map(|c| c.weight).sum::<f32>().max(1e-6);
        u.push_str(&format!(
            "Samenleving: woede {:.2}, onrust {:.2}, vertrouwen in de krant {:.2}, persvrijheid {:.0}/100, democratie {:.0}/100, opkomst {:.0}%.\n",
            anger, self.unrest, self.press.trust, self.press_freedom, self.democracy, turnout * 100.0
        ));
        if !self.directives.is_empty() {
            u.push_str("Actieve ontwikkelingen:\n");
            for d in &self.directives {
                u.push_str(&format!(
                    "- {} (kracht {:.1}, nog {} dagen)\n",
                    d.label, d.strength, d.days_left
                ));
            }
        }
        if let Some(ed) = &self.latest_edition {
            let lines: Vec<String> = ed
                .stories
                .iter()
                .take(5)
                .map(|st| format!("{} ({})", st.headline, ISSUES[st.topic.min(15)]))
                .collect();
            if !lines.is_empty() {
                u.push_str("Koppen in de krant van vandaag:\n");
                for l in lines {
                    u.push_str(&format!("- {}\n", l));
                }
            }
        }
        if !self.bills_recent.is_empty() {
            u.push_str("Recente wetsvoorstellen:\n");
            for b in self.bills_recent.iter().rev().take(4) {
                u.push_str(&format!(
                    "- {} [{}] op {} ({} stemming {})\n",
                    b.title,
                    ISSUES[b.issue.min(15)],
                    b.day,
                    b.stage,
                    if b.passed { "aangenomen" } else { "verworpen" }
                ));
            }
        }
        u
    }

    fn llm_news_prompt(&self, day: u32) -> (String, String) {
        let system = "Je bent de chef nieuwsredactie van De Civis Gazette, een Nederlandse kwaliteitskrant die de politieke werkelijkheid van een gesimuleerd Nederland (Civis-NL) verslaat. Schrijf uitsluitend in vloeiend Nederlands. Je krijgt de toestand van vandaag: regering, peilingen, economie, sentiment en actieve ontwikkelingen. Bedenk korte, concrete krantenkoppen die daarop aansluiten en verzin geen cijfers of uitslagen die er niet staan. Gebruik de echte namen van partijleiders en de premier uit de toestand; verzin burgers of Kamerleden met nieuwe Nederlandse namen. Geen echte buitenlandse politici. Varieer onderwerp, invalshoek en toon: niet elke kop is negatief; een enkele keer is er oprecht goed nieuws of een menselijk verhaal. De koppen moeten nieuw zijn en niet lijken op de krant van gisteren. Geef ALLEEN geldige JSON terug: een array met precies het gevraagde aantal objecten, elk met de sleutels \"topic\" (getal), \"tone\" (getal -0.8 tot 0.6), \"direction\" (+1 = verslechtert, -1 = verbetert, 0 = gemengd), \"region\" (provincie-index 0-11 of -1 voor landelijk) en \"headline\" (korte krantenkop zonder aanhalingstekens, maximaal 12 woorden). Geen artikeltekst, alleen koppen.";
        let mut u = String::new();
        u.push_str(&format!(
            "Toestand:\n{}\n",
            self.llm_context_block(day)
        ));
        u.push_str("Onderwerpen (index: naam): 0 belastingen, 1 uitkeringen en sociale zekerheid, 2 zorg, 3 onderwijs, 4 pensioenen, 5 wonen, 6 migratie en asiel, 7 integratie, 8 klimaat en energie, 9 landbouw en platteland, 10 defensie en buitenland, 11 veiligheid en criminaliteit, 12 burgerlijke vrijheden, 13 bestuur en regio, 14 digitalisering en data, 15 infrastructuur.\nProvincies (index: naam): 0 Groningen, 1 Friesland, 2 Drenthe, 3 Flevoland, 4 Overijssel, 5 Gelderland, 6 Utrecht, 7 Noord-Holland, 8 Zuid-Holland, 9 Zeeland, 10 Noord-Brabant, 11 Limburg.\n");
        u.push_str(&format!(
            "Geef {} nieuwe koppen voor de krant van morgen (alleen koppen, geen tekst eronder). Wissel onderwerpen af, ook als er actieve ontwikkelingen zijn; geef die wel ruim aandacht. Variatie-nonce: {}. Lever alleen de JSON-array.\n",
            self.llm.stories, llm::nonce()
        ));
        (system.to_string(), u)
    }

    fn kpi_snapshot(&self) -> KpiSnap {
        let wsum: f32 = self.citizens.iter().map(|c| c.weight).sum::<f32>().max(1e-6);
        let mean = |f: &dyn Fn(&crate::people::Citizen) -> f32| -> f32 {
            self.citizens.iter().map(|c| f(c) * c.weight).sum::<f32>() / wsum
        };
        let mut support = [0.0f32; NPARTIES];
        for p in &self.parties {
            support[p.id] = p.poll;
        }
        KpiSnap {
            approval: self.current_approval(),
            trust_gov: mean(&|c| c.trust_gov),
            trust_press: mean(&|c| c.trust_press),
            anger: mean(&|c| c.anger),
            unrest: self.unrest,
            turnout: mean(&|c| c.turnout),
            press_freedom: self.press_freedom,
            democracy: self.democracy,
            subscribers: self.press.subscribers,
            confidence: self.economy.confidence,
            growth: self.economy.growth,
            unemployment: self.economy.unemployment,
            support,
        }
    }

    fn record_story_effects(&mut self, day: u32, edition: &Edition, before: KpiSnap, after: KpiSnap) {
        let date = date_label(day);
        for st in &edition.stories {
            if st.section == "Notice" {
                continue;
            }
            let topic = st.topic.min(15);
            let mut source = "Newsroom";
            let mut region: Option<usize> = None;
            let mut dir: i32 = if st.tone_gov < -0.2 {
                1
            } else if st.tone_gov > 0.2 {
                -1
            } else {
                0
            };
            if let Some((_, _, meta)) = self
                .llm_queue
                .iter()
                .find(|(s2, _, _)| s2.headline == st.headline)
            {
                source = "LLM";
                region = meta.region;
                dir = meta.dir;
            } else if let Some(d) = self
                .directives
                .iter()
                .find(|d| d.kind == Kind::Pressure && d.topic == topic)
            {
                source = "Directive";
                dir = d.dir;
                if d.regions.len() == 1 {
                    region = Some(d.regions[0]);
                }
            }
            if region.is_none() && source != "LLM" {
                if let Some(r) = REGIONS.iter().position(|name| {
                    let low_h = st.headline.to_lowercase();
                    low_h.contains(&name.to_lowercase())
                }) {
                    region = Some(r);
                }
            }
            let direction = match dir {
                1 => "Worsens",
                -1 => "Eases",
                _ => "Mixed",
            };
            let region_label = region
                .and_then(|r| REGIONS.get(r))
                .map(|r| r.to_string())
                .unwrap_or_else(|| "National".to_string());
            let mut movers: Vec<(String, f32)> = self
                .parties
                .iter()
                .map(|p| (p.abbr.to_string(), (after.support[p.id] - before.support[p.id]) * 100.0))
                .filter(|(_, d)| d.abs() > 0.005)
                .collect();
            movers.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            movers.truncate(3);
            self.news_effects.push(NewsEffect {
                day,
                date: date.clone(),
                headline: st.headline.clone(),
                source,
                topic: ISSUES[topic].to_string(),
                direction,
                region: region_label,
                tone: st.tone_gov,
                approval: after.approval - before.approval,
                trust_gov: (after.trust_gov - before.trust_gov) * 100.0,
                trust_press: (after.trust_press - before.trust_press) * 100.0,
                anger: (after.anger - before.anger) * 100.0,
                unrest: (after.unrest - before.unrest) * 100.0,
                turnout: (after.turnout - before.turnout) * 100.0,
                press_freedom: after.press_freedom - before.press_freedom,
                democracy: after.democracy - before.democracy,
                subscribers: after.subscribers - before.subscribers,
                confidence: (after.confidence - before.confidence) * 100.0,
                growth: (after.growth - before.growth) * 100.0,
                unemployment: (after.unemployment - before.unemployment) * 100.0,
                movers,
            });
        }
        if self.news_effects.len() > 100 {
            let drop = self.news_effects.len() - 100;
            self.news_effects.drain(..drop);
        }
        // LLM queue cleanup happens after effects are annotated (source lookup needs it).
        let printed: Vec<String> = edition.stories.iter().map(|s| s.headline.clone()).collect();
        self.llm_queue
            .retain(|(st, born, _)| !printed.contains(&st.headline) && day.saturating_sub(*born) <= 6);
    }

    fn news_effects_json(&self) -> String {
        let esc = |s: &str| s.replace('\\', "/").replace('"', "'");
        self.news_effects
            .iter()
            .map(|e| {
                let movers = e
                    .movers
                    .iter()
                    .map(|(p, d)| format!("{{\"party\":\"{}\",\"delta_pp\":{:.2}}}", p, d))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"day\":{},\"date\":\"{}\",\"headline\":\"{}\",\"source\":\"{}\",\"topic\":\"{}\",\"direction\":\"{}\",\"region\":\"{}\",\"tone\":{:.2},\"kpi\":{{\"approval_pp\":{:.2},\"trust_gov_pp\":{:.2},\"trust_press_pp\":{:.2},\"anger_pp\":{:.2},\"unrest_pp\":{:.2},\"turnout_pp\":{:.2},\"press_freedom\":{:.3},\"democracy\":{:.3},\"subscribers\":{:.0},\"confidence_pp\":{:.2},\"growth_pp\":{:.2},\"unemployment_pp\":{:.2}}},\"movers\":[{}]}}",
                    e.day,
                    e.date,
                    esc(&e.headline),
                    e.source,
                    esc(&e.topic),
                    e.direction,
                    e.region,
                    e.tone,
                    e.approval,
                    e.trust_gov,
                    e.trust_press,
                    e.anger,
                    e.unrest,
                    e.turnout,
                    e.press_freedom,
                    e.democracy,
                    e.subscribers,
                    e.confidence,
                    e.growth,
                    e.unemployment,
                    movers
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    fn llm_tick(&mut self, day: u32) {
        // Reload settings every day so the web Settings panel takes effect without a restart.
        let fresh = llm::Settings::load(&self.cfg.out_dir);
        let changed = fresh.enabled != self.llm.enabled
            || fresh.endpoint != self.llm.endpoint
            || fresh.model != self.llm.model
            || fresh.api_key != self.llm.api_key
            || fresh.stories != self.llm.stories
            || fresh.cadence_days != self.llm.cadence_days
            || (fresh.temperature - self.llm.temperature).abs() > 1e-4;
        if changed {
            self.llm = fresh;
            if !self.llm.configured() {
                self.llm_inflight = None;
            }
        }
        // Collect an outstanding reply.
        if let Some(rx) = &self.llm_inflight {
            match rx.try_recv() {
                Ok(Ok(text)) => {
                    self.llm_inflight = None;
                    let added = self.ingest_llm_news(&text, day);
                    self.llm_generated += added;
                    self.llm_last_day = Some(day);
                    self.llm_last_error.clear();
                }
                Ok(Err(e)) => {
                    self.llm_inflight = None;
                    self.llm_last_error = llm::clean(&e, 220);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.llm_inflight = None;
                }
            }
        }
        if !self.llm.configured() || self.llm_inflight.is_some() {
            return;
        }
        let cadence = self.llm.cadence_days.max(1);
        if day % cadence != 0 {
            return;
        }
        let (system, user) = self.llm_news_prompt(day);
        let settings = self.llm.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = settings.complete(&system, &user, 15000, 300);
            let _ = tx.send(res);
        });
        self.llm_inflight = Some(rx);
    }

    fn ingest_llm_news(&mut self, text: &str, day: u32) -> u32 {
        let Some(j) = llm::extract_json(text) else {
            self.llm_last_error = "model reply contained no JSON".to_string();
            return 0;
        };
        let items: Vec<&crate::scenario::Json> = match &j {
            crate::scenario::Json::Arr(a) => a.iter().collect(),
            crate::scenario::Json::Obj(_) => vec![&j],
            _ => Vec::new(),
        };
        let mut added = 0u32;
        let mut seen: Vec<String> = self
            .latest_edition
            .iter()
            .flat_map(|e| e.stories.iter().map(|s| s.headline.to_lowercase()))
            .collect();
        for it in items {
            if added >= self.llm.stories {
                break;
            }
            let topic = it.num("topic").unwrap_or(0.0).round() as i64;
            let topic = topic.clamp(0, 15) as usize;
            let headline = llm::clean(it.str("headline").unwrap_or(""), 120);
            let body = llm::clean(it.str("body").unwrap_or(""), 1600);
            if headline.len() < 12 {
                continue;
            }
            let hl_key = headline.to_lowercase();
            if seen.iter().any(|h| *h == hl_key) {
                continue;
            }
            seen.push(hl_key);
            let tone = it.num("tone").unwrap_or(0.0) as f32;
            let tone = if tone.is_finite() { tone.clamp(-0.8, 0.6) } else { 0.0 };
            let region = it
                .num("region")
                .map(|r| r.round() as i64)
                .filter(|r| *r >= 0 && (*r as usize) < NREGIONS)
                .map(|r| r as usize)
                .or_else(|| {
                    let low = format!("{} {}", headline, body).to_lowercase();
                    REGIONS.iter().position(|name| low.contains(&name.to_lowercase()))
                });
            let dir_raw = it.num("direction").unwrap_or(0.0) as i32;
            let dir = if dir_raw > 0 {
                1
            } else if dir_raw < 0 {
                -1
            } else if tone < -0.2 {
                1
            } else if tone > 0.2 {
                -1
            } else {
                0
            };
            self.events_log.push(format!(
                "{{\"day\":{},\"event\":\"llm_story\",\"headline\":\"{}\"}}",
                day,
                llm::clean(&headline, 140)
            ));
            self.llm_queue.push((
                Story {
                    topic,
                    section: Self::topic_section(topic),
                    headline,
                    body,
                    tone_gov: tone,
                    target_party: None,
                    tone_target: 0.0,
                    weight: 1.35,
                    sensitive: matches!(topic, 6 | 7 | 12) && tone < -0.35,
                },
                day,
                LlmMeta { region, dir },
            ));
            added += 1;
        }
        let _ = day;
        if added == 0 && self.llm_last_error.is_empty() {
            self.llm_last_error = "model reply had no usable stories".to_string();
        }
        added
    }

    /// Ask the LLM for a realistic Dutch bill title + one-line explanation. Synchronous and
    /// only used on legislative days (once every ten days); falls back to the procedural
    /// title on any failure.
    fn llm_bill_title(&mut self, bill: &Bill, day: u32, directive_label: Option<&str>) -> Option<String> {
        if !self.llm.configured() {
            return None;
        }
        let system = "Je bent een Nederlandse wetgevingsjurist bij het ministerie van Justitie en Veiligheid. Bedenk een geloofwaardige Nederlandse wetsnaam voor een wetsvoorstel, in de stijl van 'Wet betaalbare huur' of 'Wijziging van de Wet op de zorgtoeslag', maximaal 12 woorden. Geen toelichting, geen aanhalingstekens. Geef ALLEEN geldige JSON: {\"title\": \"Wet ...\"}.";
        let mut u = format!(
            "Onderwerp van het wetsvoorstel: {}. Huidige beleidswaarde {:.0}, beoogde waarde {:.0} op een schaal van 0-100 ({}).\n",
            ISSUES[bill.issue.min(15)],
            bill.old_position,
            bill.new_position,
            if bill.new_position >= bill.old_position { "aanscherping/uitbreiding" } else { "verruiming/afbouw" }
        );
        if let Some(l) = directive_label {
            u.push_str(&format!("Politieke opdracht: {}.\n", l));
        }
        if let Some(g) = &self.govt {
            let names: Vec<&str> = g.coalition.iter().map(|p| self.parties[*p].abbr).collect();
            u.push_str(&format!("Kabinet: {} onder premier {}.\n", names.join("-"), g.pm_name));
        }
        u.push_str(&format!("{}", self.llm_context_block(day)));
        u.push_str(&format!("Variatie-nonce: {}.", llm::nonce()));
        match self.llm.complete(&system, &u, 15000, 120) {
            Ok(text) => {
                let raw = llm::extract_json(&text)
                    .and_then(|j| j.str("title").map(|s| s.to_string()))
                    .unwrap_or_else(|| text.clone());
                let title = llm::clean(&raw, 150);
                if title.len() >= 8 {
                    self.llm_last_error.clear();
                    Some(title)
                } else {
                    self.llm_last_error = "bill title reply too short".to_string();
                    None
                }
            }
            Err(e) => {
                self.llm_last_error = llm::clean(&e, 220);
                None
            }
        }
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
        // the seed puts the next Chamber election in 2029; bring it forward for the test
        sim.next_election_day = 45;
        sim.campaign_start = 0;
        sim.run().unwrap();
        assert_eq!(sim.chamber.iter().sum::<u32>(), crate::world::CHAMBER_SEATS as u32);
        assert!(sim.senate.iter().sum::<u32>() <= crate::world::SENATE_SEATS as u32);
        assert!(sim.elections_run >= 1);
        assert!(sim.govt.is_some(), "a coalition should form");
        assert!(sim.bills_passed + sim.bills_failed > 0);
        assert!(!sim.learning_log.is_empty(), "campaign nets should log updates");
        assert!(sim.democracy > 0.0 && sim.democracy <= 100.0);
        assert!(sim.press.subscribers > 0.0);
    }

    #[test]
    fn directive_generates_local_news_and_salience() {
        let mut cfg = test_cfg(2026, 5, 400);
        cfg.out_dir = std::env::temp_dir().join("civis-test-control-news");
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut sim = Simulation::new(cfg).unwrap();
        fs::write(
            sim.cfg.out_dir.join(control::CONTROL_FILE),
            "{\"cmd\":\"directive\",\"kind\":\"pressure\",\"topic\":6,\"dir\":1,\"strength\":2.5,\"days\":60,\"regions\":[2]}\n",
        )
        .unwrap();
        assert!(!sim.poll_control().unwrap());
        assert_eq!(sim.directives.len(), 1);
        let mean = |sim: &Simulation, r: u8| -> f32 {
            let cs: Vec<_> = sim.citizens.iter().filter(|c| c.region == r).collect();
            cs.iter().map(|c| c.salience[6] * c.weight).sum::<f32>()
                / cs.iter().map(|c| c.weight).sum::<f32>().max(1e-6)
        };
        let before_d = mean(&sim, 2);
        let before_u = mean(&sim, 6);
        sim.apply_directives(0);
        assert!(mean(&sim, 2) - before_d > mean(&sim, 6) - before_u + 0.004);
        // Generated candidates for the directed topic on day 0, naming Drenthe; no corpus
        // headlines on that topic while the directive runs.
        let (cands, _) = sim.make_candidates(0, false);
        let gen: Vec<_> = cands
            .iter()
            .filter(|c| c.headline_idx.is_none() && c.story.topic == 6)
            .collect();
        assert!(!gen.is_empty(), "no generated candidates");
        assert!(
            gen.iter().any(|c| c.story.headline.contains("Drenthe")),
            "{:?}",
            gen.iter().map(|c| &c.story.headline).collect::<Vec<_>>()
        );
        assert!(cands
            .iter()
            .filter(|c| c.headline_idx.is_some())
            .all(|c| c.story.topic != 6));
    }

    #[test]
    fn senate_review_can_block_a_house_bill() {
        let mut cfg = test_cfg(11, 30, 400);
        cfg.out_dir = std::env::temp_dir().join("civis-test-senate");
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut sim = Simulation::new(cfg).unwrap();
        let govt = sim.govt.clone().expect("seed cabinet");
        let before = sim.policy[6];
        let bill = Bill {
            issue: 6,
            old_position: before,
            new_position: 98.0,
            sponsor: govt.pm_party,
            title: "Test bill".to_string(),
        };
        sim.pending_senate.push(PendingBill {
            bill,
            house_day: 0,
            review_day: 0,
            yes_lower: 80,
        });
        sim.senate_review_step(0);
        let rec = sim.bills_recent.last().expect("senate record");
        assert_eq!(rec.stage, "senate");
        assert!(!rec.passed, "an extreme bill should be rejected by the Senate");
        assert_eq!(sim.policy[6], before, "a rejected bill must not move policy");
        assert_eq!(sim.bills_failed, 1);
        assert_eq!(sim.senate.iter().sum::<u32>(), crate::world::SENATE_SEATS as u32 - 1);
    }

    #[test]
    fn fresh_start_is_reproducible_for_reset() {
        let mut cfg = test_cfg(99, 3, 300);
        cfg.out_dir = std::env::temp_dir().join("civis-test-reset");
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut a = Simulation::new(cfg.clone()).unwrap();
        a.start().unwrap();
        a.flush().unwrap();
        let sa = fs::read_to_string(cfg.out_dir.join("web/state.json")).unwrap();
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut b = Simulation::new(cfg.clone()).unwrap();
        b.start().unwrap();
        b.flush().unwrap();
        let sb = fs::read_to_string(cfg.out_dir.join("web/state.json")).unwrap();
        assert_eq!(sa, sb, "day-0 state must be identical for a reset");
    }

    #[test]
    fn press_trust_does_not_collapse_to_zero() {
        let mut cfg = test_cfg(21, 730, 400);
        cfg.out_dir = std::env::temp_dir().join("civis-test-presstrust");
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut sim = Simulation::new(cfg).unwrap();
        sim.run().unwrap();
        let vals: Vec<f32> = sim
            .opinion_log
            .iter()
            .filter_map(|l| l.split("\"trust_press\":").nth(1))
            .filter_map(|v| v.split([',', '}']).next())
            .filter_map(|v| v.parse::<f32>().ok())
            .collect();
        assert!(vals.len() > 700);
        let min = vals.iter().cloned().fold(f32::INFINITY, f32::min);
        let last = *vals.last().unwrap();
        assert!(min > 0.15, "press trust fell to {min}");
        assert!(last > 0.25, "press trust collapsed to {last}");
        assert!(last < 0.85, "press trust implausibly high: {last}");
    }

    #[test]
    fn long_run_metrics_do_not_ratchet() {
        let mut cfg = test_cfg(31, 1000, 400);
        cfg.out_dir = std::env::temp_dir().join("civis-test-ratchet");
        let _ = fs::remove_dir_all(&cfg.out_dir);
        let mut sim = Simulation::new(cfg).unwrap();
        sim.run().unwrap();
        // No one-way ratchets: emotions, press, treasury and courts settle in bands.
        assert!(sim.unrest < 0.6, "unrest {}", sim.unrest);
        assert!(sim.press_freedom > 60.0, "press freedom {}", sim.press_freedom);
        assert!(sim.democracy > 70.0, "democracy {}", sim.democracy);
        assert!(sim.economy.debt < 0.85, "debt {}", sim.economy.debt);
        assert!(sim.press.subscribers > 30_000.0, "subscribers {}", sim.press.subscribers);
        let last: Vec<f32> = sim
            .opinion_log
            .last()
            .unwrap()
            .split("\"anger\":")
            .nth(1)
            .and_then(|v| v.split([',', '}']).next())
            .and_then(|v| v.parse().ok())
            .into_iter()
            .collect();
        assert!(last.first().copied().unwrap_or(0.0) < 0.5, "anger {:?}", last);
        let tp: f32 = sim
            .opinion_log
            .last()
            .unwrap()
            .split("\"trust_press\":")
            .nth(1)
            .and_then(|v| v.split([',', '}']).next())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        assert!(tp > 0.3 && tp < 0.8, "trust press {}", tp);
    }
}
