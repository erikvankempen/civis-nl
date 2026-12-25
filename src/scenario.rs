//! Scenario loader: zero-dependency JSON reader and applier for
//! `data/nl/scenario/seed_2026-12-25.json`.
//!
//! The seed file is built by `scripts/nl/build_scenario.mjs` from the manifest-tracked
//! panels. `Simulation::new` constructs the compiled defaults (world_consts.rs), then
//! overlays the seed so runtime state is data-driven; `validate` checks that the two
//! agree on the facts both carry (golden state test).

use std::fs;
use std::io;
use std::path::Path;

use crate::government::{Government, Minister};
use crate::rng::Rng;
use crate::simulation::Simulation;
use crate::world::{NISSUES, NPARTIES, NREGIONS};

#[derive(Clone, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn idx(&self, i: usize) -> Option<&Json> {
        match self {
            Json::Arr(a) => a.get(i),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(|v| v.as_f64())
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(|v| v.as_str())
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at byte {}", c as char, self.i))
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            other => Err(format!("unexpected token {:?} at byte {}", other.map(|c| c as char), self.i)),
        }
    }
    fn literal(&mut self, lit: &str, j: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            Ok(j)
        } else {
            Err(format!("expected {} at byte {}", lit, self.i))
        }
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        while self.i < self.b.len()
            && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|e| e.to_string())?;
        s.parse::<f64>().map(Json::Num).map_err(|e| format!("bad number '{}': {}", s, e))
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = self.peek().ok_or("eof in escape")?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = std::str::from_utf8(&self.b[self.i..self.i + 4])
                                .map_err(|e| e.to_string())?;
                            self.i += 4;
                            let cp = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                            out.push(char::from_u32(cp).unwrap_or('?'));
                        }
                        other => out.push(other as char),
                    }
                }
                _ => {
                    // collect UTF-8 sequences verbatim
                    let start = self.i - 1;
                    while let Some(n) = self.peek() {
                        if n == b'"' || n == b'\\' {
                            break;
                        }
                        self.i += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.b[start..self.i]).map_err(|e| e.to_string())?);
                }
            }
        }
        Err("unterminated string".to_string())
    }
    fn array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        let mut out = Vec::new();
        loop {
            self.ws();
            if self.peek() == Some(b']') {
                self.i += 1;
                return Ok(Json::Arr(out));
            }
            out.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.i)),
            }
        }
    }
    fn object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        let mut out = Vec::new();
        loop {
            self.ws();
            if self.peek() == Some(b'}') {
                self.i += 1;
                return Ok(Json::Obj(out));
            }
            let k = self.string()?;
            self.ws();
            self.expect(b':')?;
            let v = self.value()?;
            out.push((k, v));
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Json::Obj(out));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.i)),
            }
        }
    }
}

pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = Parser { b: text.as_bytes(), i: 0 };
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("trailing bytes after JSON at {}", p.i));
    }
    Ok(v)
}

pub fn load(path: &Path) -> io::Result<Json> {
    let text = fs::read_to_string(path)?;
    parse(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Default seed location for the NL scenario.
pub const DEFAULT_SEED: &str = "data/nl/scenario/seed_2026-12-25.json";

/// Overlay the scenario on a freshly constructed Simulation (compiled defaults).
pub fn apply(sim: &mut Simulation, seed: &Json, rng: &mut Rng) -> Result<(), String> {
    let parties = seed.get("parties").and_then(|v| v.as_arr()).ok_or("seed: parties[] missing")?;
    if parties.len() != NPARTIES {
        return Err(format!("seed has {} parties, binary has {}", parties.len(), NPARTIES));
    }
    for (i, pj) in parties.iter().enumerate() {
        let abbr = pj.str("abbr").ok_or("party abbr missing")?;
        if sim.parties[i].abbr != abbr {
            return Err(format!("party order mismatch at {}: seed {} vs binary {}", i, abbr, sim.parties[i].abbr));
        }
        let pos = pj.get("positions").and_then(|v| v.as_arr()).ok_or("positions missing")?;
        if pos.len() != NISSUES {
            return Err(format!("{}: {} positions", abbr, pos.len()));
        }
        for (j, v) in pos.iter().enumerate() {
            sim.parties[i].positions[j] = v.as_f64().ok_or("position not numeric")? as f32;
        }
        let traits = pj.get("traits").and_then(|v| v.as_arr()).ok_or("traits missing")?;
        if traits.len() == 5 {
            sim.parties[i].trait_charisma = traits[0].as_f64().unwrap_or(0.5) as f32;
            sim.parties[i].trait_competence = traits[1].as_f64().unwrap_or(0.5) as f32;
            sim.parties[i].trait_integrity = traits[2].as_f64().unwrap_or(0.5) as f32;
            sim.parties[i].trait_authority = traits[3].as_f64().unwrap_or(0.3) as f32;
            sim.parties[i].trait_energy = traits[4].as_f64().unwrap_or(0.5) as f32;
        }
        let seats = pj.num("seats").ok_or("seats missing")? as u32;
        let support = pj.num("support").ok_or("support missing")? as f32;
        let senate = pj.num("senate_seats").unwrap_or(0.0) as u32;
        let party = &mut sim.parties[i];
        party.seats = seats;
        party.senate_seats = senate;
        party.base_support = support;
        party.support = support;
        party.poll = support;
        party.last_poll = support;
        party.in_government = pj.get("in_government").and_then(|v| v.as_bool()).unwrap_or(false);
        party.is_pm = pj.get("is_pm").and_then(|v| v.as_bool()).unwrap_or(false);
        party.members = (12000.0 * support * 3.0).max(120.0);
        party.funds = 250_000.0 * support + 40_000.0;
        sim.chamber[i] = seats;
        sim.senate[i] = senate;
        sim.election_shares[i] = support * 100.0;
    }

    // Regional councils from PS2023 seats per province (modelled parties only).
    if let Some(regions) = seed.get("regions").and_then(|v| v.as_arr()) {
        for (r, rj) in regions.iter().enumerate() {
            if r >= NREGIONS {
                break;
            }
            if let Some(map) = rj.get("ps2023_seats_by_party").and_then(|v| v.as_obj()) {
                for (abbr, seats) in map {
                    if let Some(pi) = (0..NPARTIES).find(|p| sim.parties[*p].abbr == abbr.as_str()) {
                        let s = seats.as_f64().unwrap_or(0.0) as u32;
                        sim.regional_councils[r][pi] = s;
                        sim.parties[pi].regional_seats[r] = s;
                    }
                }
            }
        }
    }

    // Cabinet from the seed (D66-VVD-CDA, 66 seats, PM Jetten).
    let cabinet = seed.get("cabinet").ok_or("seed: cabinet missing")?;
    let coal_abbrs = cabinet.get("parties").and_then(|v| v.as_arr()).ok_or("cabinet.parties missing")?;
    let mut coalition = Vec::new();
    for a in coal_abbrs {
        let abbr = a.as_str().ok_or("cabinet party not string")?;
        let pi = (0..NPARTIES).find(|p| sim.parties[*p].abbr == abbr).ok_or(format!("unknown cabinet party {}", abbr))?;
        coalition.push(pi);
    }
    let pm_abbr = cabinet.str("pm_party").unwrap_or("D66");
    let pm_party = (0..NPARTIES).find(|p| sim.parties[*p].abbr == pm_abbr).ok_or("unknown pm party")?;
    for p in sim.parties.iter_mut() {
        p.in_government = coalition.contains(&p.id);
        p.is_pm = p.id == pm_party;
    }
    let total_seats: u32 = coalition.iter().map(|p| sim.parties[*p].seats).sum();
    let mut agreement = [0.0f32; NISSUES];
    for j in 0..NISSUES {
        let mut num = 0.0;
        for p in &coalition {
            num += sim.parties[*p].positions[j] * sim.parties[*p].seats as f32;
        }
        agreement[j] = num / total_seats.max(1) as f32;
    }
    // 12 portfolios by seat share, largest remainder.
    let mut quota = vec![0.0f32; coalition.len()];
    let mut base: Vec<usize> = Vec::new();
    let mut rema: Vec<f32> = Vec::new();
    for p in &coalition {
        let q = 12.0 * sim.parties[*p].seats as f32 / total_seats.max(1) as f32;
        quota.push(q);
        base.push(q.floor() as usize);
        rema.push(q - q.floor());
    }
    let mut total_m = base.iter().sum::<usize>();
    while total_m < 12 {
        let i = rema
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
        base[i] += 1;
        rema[i] = -1.0;
        total_m += 1;
    }
    let mut ministers = Vec::new();
    let mut port = 0usize;
    let ministries = crate::world::MINISTRIES;
    for (i, p) in coalition.iter().enumerate() {
        for _ in 0..base[i] {
            if port >= ministries.len() {
                break;
            }
            ministers.push(Minister {
                party: *p,
                portfolio: ministries[port],
                name: crate::world::random_name(rng),
                competence: rng.range_f32(0.35, 0.9),
            });
            port += 1;
        }
    }
    let govt = Government {
        coalition,
        pm_party,
        pm_name: sim.parties[pm_party].leader_name.to_string(),
        ministers,
        agreement,
        formed_day: 0,
        approval: 45.0,
        bills_passed: 0,
        bills_failed: 0,
        censure_days: 0,
        scandals: 0,
        formation_days: 0,
    };
    // Start policy away from the agreement (blend with the midpoint) so the first
    // government has a legislative agenda to pass; bills move policy toward agreement.
    let mut policy0 = [50.0f32; NISSUES];
    for j in 0..NISSUES {
        policy0[j] = 0.70 * agreement[j] + 0.30 * 50.0;
    }
    sim.policy = policy0;
    sim.govt = Some(govt);

    // Macro snapshot.
    if let Some(macro_j) = seed.get("macro") {
        if let Some(snap) = macro_j.get("snapshot") {
            let gdp_cpi = snap.get("cpi_yoy").and_then(|v| v.num("value")).unwrap_or(3.4);
            let gdp_u = snap.get("unemployment_rate").and_then(|v| v.num("value")).unwrap_or(4.0);
            sim.economy.inflation = (gdp_cpi / 100.0) as f32;
            sim.economy.unemployment = (gdp_u / 100.0) as f32;
        }
        if let Some(d) = macro_j.num("debt_ratio") {
            sim.economy.debt = d as f32;
        }
        if let Some(c) = macro_j.num("confidence01") {
            sim.economy.confidence = c as f32;
        }
        if let Some(g) = macro_j.num("gdp_level_mln_eur") {
            sim.economy.gdp = g as f32;
        }
    }

    // Election calendar: Chamber due 29-10-2029 (day 1032 from 1 Jan 2027);
    // provincial/Dutch Senate midterm 17-03-2027 (day 75).
    sim.next_election_day = 1032;
    sim.campaign_start = 1032 - 45;
    sim.next_midterm = 75;
    Ok(())
}

/// Golden-state check: the seed's own invariants must hold.
pub fn validate(seed: &Json, sim: &Simulation) -> Result<(), String> {
    let seats_sum: u32 = sim.chamber.iter().sum();
    if seats_sum != crate::world::CHAMBER_SEATS as u32 {
        return Err(format!("chamber seats sum {} != {}", seats_sum, crate::world::CHAMBER_SEATS));
    }
    let cabinet = seed.get("cabinet").ok_or("no cabinet")?;
    let cab_seats: u32 = sim
        .govt
        .as_ref()
        .map(|g| g.coalition.iter().map(|p| sim.parties[*p].seats).sum())
        .unwrap_or(0);
    let expect = cabinet.num("seats").unwrap_or(-1.0) as u32;
    if cab_seats != expect {
        return Err(format!("cabinet seats {} != seed {}", cab_seats, expect));
    }
    if cab_seats >= crate::world::MAJORITY {
        return Err(format!("seed cabinet is not a minority cabinet ({} seats)", cab_seats));
    }
    let sen_sum: u32 = sim.senate.iter().sum();
    if sen_sum > crate::world::SENATE_SEATS as u32 {
        return Err(format!("senate seats {} exceed {}", sen_sum, crate::world::SENATE_SEATS));
    }
    let support_sum: f32 = sim.parties.iter().map(|p| p.support).sum();
    if (support_sum - 1.0).abs() > 0.05 {
        return Err(format!("party support sums to {}", support_sum));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalars_and_structures() {
        let j = parse(r#"{"a": 1.5, "b": [true, null, "x\"y"], "c": {"d": -2}}"#).unwrap();
        assert_eq!(j.num("a"), Some(1.5));
        assert_eq!(j.get("b").and_then(|v| v.idx(2)).and_then(|v| v.as_str()), Some("x\"y"));
        assert_eq!(j.get("c").and_then(|v| v.num("d")), Some(-2.0));
        assert!(parse("{bad").is_err());
    }

    #[test]
    fn seed_file_applies_and_validates() -> Result<(), String> {
        let path = Path::new(DEFAULT_SEED);
        if !path.exists() {
            return Ok(()); // seed not built in this checkout
        }
        let seed = load(path).map_err(|e| e.to_string())?;
        let mut cfg = crate::simulation::Config::default();
        cfg.population = 800;
        cfg.days = 60;
        cfg.quiet = true;
        cfg.out_dir = std::env::temp_dir().join("civis-nl-seed-test");
        let mut sim = Simulation::new(cfg).map_err(|e| e.to_string())?;
        let mut rng = Rng::new(99);
        apply(&mut sim, &seed, &mut rng)?;
        validate(&seed, &sim)?;
        // golden facts from the seed (Kiesraad 2025 result, Peilingwijzer baseline, cabinet)
        let abbr = |a: &str| (0..NPARTIES).find(|p| sim.parties[*p].abbr == a).unwrap();
        assert_eq!(sim.parties[abbr("D66")].seats, 26);
        assert_eq!(sim.parties[abbr("PVV")].seats, 26);
        assert_eq!(sim.parties[abbr("PRO")].seats, 20);
        assert_eq!(sim.parties[abbr("50PLUS")].seats, 2);
        assert!(sim.parties[abbr("D66")].is_pm);
        assert!(sim.govt.as_ref().unwrap().pm_name.contains("Jetten"));
        assert_eq!(sim.govt.as_ref().unwrap().coalition.len(), 3);
        assert_eq!(sim.senate.iter().sum::<u32>(), 74); // + OPNL 1 seat not modelled
        assert!((sim.parties[abbr("PRO")].support - 0.19).abs() < 0.005);
        assert!((sim.economy.unemployment - 0.040).abs() < 1e-3);
        assert!((sim.economy.inflation - 0.034).abs() < 1e-3);
        // 60-day smoke run keeps invariants
        for _ in 0..60 {
            sim.tick().map_err(|e| e.to_string())?;
        }
        assert_eq!(sim.chamber.iter().sum::<u32>(), crate::world::CHAMBER_SEATS as u32);
        assert!(sim.parties.iter().all(|p| p.support.is_finite() && p.support >= 0.0));
        Ok(())
    }
}
