//! Control centre: operator commands and active directives for the live simulation.
//!
//! The web front end appends one JSON command per line to `control.jsonl` in the run
//! directory. The simulation drains that file at the start of each day and applies the
//! commands: persistent pressure directives (a world development on a topic, nationally or
//! in selected provinces), government-decision directives (a cabinet bill on a topic), or
//! cancellation/clearing. `reset` is handled by the main loop, which rebuilds the world
//! from the seed.

use std::fs;
use std::path::Path;

use crate::scenario::parse;
use crate::world::{ISSUES, NISSUES, NREGIONS, REGIONS};

pub const CONTROL_FILE: &str = "control.jsonl";
pub const DIRECTIVES_FILE: &str = "directives.json";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Pressure,
    Decision,
}

#[derive(Clone, Debug)]
pub struct Directive {
    pub id: u32,
    pub kind: Kind,
    pub topic: usize,
    /// +1 = worsens / pushes up, -1 = eases / pushes down.
    pub dir: i32,
    pub strength: f32,
    pub days_left: u32,
    pub total_days: u32,
    /// Empty means all provinces (national scope).
    pub regions: Vec<usize>,
    pub label: String,
    pub issued_day: u32,
    /// Decision directives fire their bill on the next legislative slot; set once filed.
    pub bill_filed: bool,
}

impl Directive {
    pub fn is_national(&self) -> bool {
        self.regions.is_empty()
    }

    /// Sensitivity of this directive in a province (1.0 national average; scaled by the
    /// province x topic matrix for sub-national directives).
    pub fn sensitivity(&self, region: usize) -> f32 {
        if region >= NREGIONS {
            return 0.0;
        }
        let base = crate::world::PROVINCE_TOPIC_SENSITIVITY[region][self.topic.min(NISSUES - 1)];
        if self.is_national() {
            base
        } else if self.regions.contains(&region) {
            base
        } else {
            0.3 * base
        }
    }
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Directive {
        kind: Kind,
        topic: usize,
        dir: i32,
        strength: f32,
        days: u32,
        regions: Vec<usize>,
    },
    Cancel(u32),
    Clear,
    Reset,
}

pub fn scope_label(regions: &[usize]) -> String {
    if regions.is_empty() {
        "national".to_string()
    } else {
        regions
            .iter()
            .filter_map(|r| REGIONS.get(*r))
            .copied()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn make_label(kind: Kind, topic: usize, dir: i32, regions: &[usize]) -> String {
    let verb = match kind {
        Kind::Pressure => {
            if dir > 0 {
                "worsens"
            } else {
                "eases"
            }
        }
        Kind::Decision => {
            if dir > 0 {
                "cabinet pushes up"
            } else {
                "cabinet pushes down"
            }
        }
    };
    format!("{} {} — {}", ISSUES[topic.min(NISSUES - 1)], verb, scope_label(regions))
}

pub fn parse_cmd(line: &str) -> Result<Cmd, String> {
    let j = parse(line)?;
    let cmd = j.str("cmd").ok_or_else(|| "missing cmd".to_string())?;
    match cmd {
        "reset" => Ok(Cmd::Reset),
        "clear" => Ok(Cmd::Clear),
        "cancel" => {
            let id = j.num("id").ok_or_else(|| "missing id".to_string())? as u32;
            Ok(Cmd::Cancel(id))
        }
        "directive" => {
            let kind = match j.str("kind").unwrap_or("pressure") {
                "decision" => Kind::Decision,
                _ => Kind::Pressure,
            };
            let topic = j
                .num("topic")
                .ok_or_else(|| "missing topic".to_string())? as usize;
            if topic >= NISSUES {
                return Err(format!("topic {topic} out of range"));
            }
            let dir = if j.num("dir").unwrap_or(1.0) < 0.0 { -1 } else { 1 };
            let strength = (j.num("strength").unwrap_or(2.0) as f32).clamp(0.5, 3.0);
            let days = (j.num("days").unwrap_or(120.0) as u32).clamp(5, 730);
            let mut regions: Vec<usize> = Vec::new();
            if let Some(arr) = j.get("regions").and_then(|v| v.as_arr()) {
                for v in arr {
                    if let Some(n) = v.as_f64() {
                        let r = n as usize;
                        if r < NREGIONS && !regions.contains(&r) {
                            regions.push(r);
                        }
                    }
                }
            }
            if regions.len() == NREGIONS {
                regions.clear();
            }
            Ok(Cmd::Directive {
                kind,
                topic,
                dir,
                strength,
                days,
                regions,
            })
        }
        other => Err(format!("unknown cmd {other}")),
    }
}

/// Read and truncate the control queue. Bad lines are returned as errors in the second
/// vector so the simulation can log them instead of failing.
pub fn drain_queue(path: &Path) -> (Vec<String>, Vec<String>) {
    let Ok(text) = fs::read_to_string(path) else {
        return (Vec::new(), Vec::new());
    };
    let _ = fs::write(path, "");
    let mut good = Vec::new();
    let mut bad = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        match parse_cmd(l) {
            Ok(_) => good.push(l.to_string()),
            Err(e) => bad.push(format!("{e}: {l}")),
        }
    }
    (good, bad)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

/// Serialize the active directive list for `/api/control`.
pub fn directives_json(day: u32, active: &[Directive], last_note: &str) -> String {
    let items: Vec<String> = active
        .iter()
        .map(|d| {
            let kind = match d.kind {
                Kind::Pressure => "pressure",
                Kind::Decision => "decision",
            };
            let regions: Vec<String> = d.regions.iter().map(|r| r.to_string()).collect();
            format!(
                "{{\"id\":{},\"kind\":\"{}\",\"topic\":{},\"topic_name\":\"{}\",\"dir\":{},\"strength\":{:.2},\"days_left\":{},\"total_days\":{},\"regions\":[{}],\"scope\":\"{}\",\"label\":\"{}\",\"issued_day\":{},\"bill_filed\":{}}}",
                d.id,
                kind,
                d.topic,
                esc(ISSUES[d.topic.min(NISSUES - 1)]),
                d.dir,
                d.strength,
                d.days_left,
                d.total_days,
                regions.join(","),
                esc(&scope_label(&d.regions)),
                esc(&d.label),
                d.issued_day,
                d.bill_filed
            )
        })
        .collect();
    format!(
        "{{\"day\":{},\"active\":[{}],\"note\":\"{}\"}}",
        day,
        items.join(","),
        esc(last_note)
    )
}


/// Persist the active directives so a service restart keeps them.
pub fn save(path: &Path, day: u32, active: &[Directive], note: &str) {
    let _ = fs::write(path, directives_json(day, active, note));
}

pub fn load_persisted(path: &Path) -> Vec<Directive> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(j) = parse(&text) else {
        return Vec::new();
    };
    let Some(arr) = j.get("active").and_then(|v| v.as_arr()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for it in arr {
        let topic = it.num("topic").unwrap_or(0.0) as usize;
        if topic >= NISSUES {
            continue;
        }
        let kind = match it.str("kind").unwrap_or("pressure") {
            "decision" => Kind::Decision,
            _ => Kind::Pressure,
        };
        let mut regions: Vec<usize> = Vec::new();
        if let Some(rs) = it.get("regions").and_then(|v| v.as_arr()) {
            for v in rs {
                if let Some(n) = v.as_f64() {
                    let r = n as usize;
                    if r < NREGIONS && !regions.contains(&r) {
                        regions.push(r);
                    }
                }
            }
        }
        out.push(Directive {
            id: it.num("id").unwrap_or(0.0) as u32,
            kind,
            topic,
            dir: if it.num("dir").unwrap_or(1.0) < 0.0 { -1 } else { 1 },
            strength: it.num("strength").unwrap_or(2.0) as f32,
            days_left: it.num("days_left").unwrap_or(0.0) as u32,
            total_days: it.num("total_days").unwrap_or(120.0) as u32,
            regions,
            label: it.str("label").unwrap_or("").to_string(),
            issued_day: it.num("issued_day").unwrap_or(0.0) as u32,
            bill_filed: it.get("bill_filed").and_then(|v| v.as_bool()).unwrap_or(false),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_directive_and_scope() {
        let c = parse_cmd(r#"{"cmd":"directive","kind":"pressure","topic":6,"dir":1,"strength":2.5,"days":90,"regions":[2,7]}"#).unwrap();
        match c {
            Cmd::Directive { kind, topic, dir, strength, days, regions } => {
                assert_eq!(kind, Kind::Pressure);
                assert_eq!(topic, 6);
                assert_eq!(dir, 1);
                assert!((strength - 2.5).abs() < 1e-6);
                assert_eq!(days, 90);
                assert_eq!(regions, vec![2, 7]);
            }
            _ => panic!("wrong cmd"),
        }
        let all = parse_cmd(
            r#"{"cmd":"directive","kind":"decision","topic":5,"dir":-1,"strength":2,"days":60,"regions":[0,1,2,3,4,5,6,7,8,9,10,11]}"#,
        )
        .unwrap();
        match all {
            Cmd::Directive { kind, regions, .. } => {
                assert_eq!(kind, Kind::Decision);
                assert!(regions.is_empty());
            }
            _ => panic!("wrong cmd"),
        }
        assert!(parse_cmd(r#"{"cmd":"directive","topic":99}"#).is_err());
        assert!(matches!(parse_cmd(r#"{"cmd":"reset"}"#).unwrap(), Cmd::Reset));
    }

    #[test]
    fn scope_and_sensitivity() {
        let d = Directive {
            id: 1,
            kind: Kind::Pressure,
            topic: 6,
            dir: 1,
            strength: 2.0,
            days_left: 100,
            total_days: 120,
            regions: vec![2],
            label: String::new(),
            issued_day: 0,
            bill_filed: false,
        };
        // Drenthe (2) is the most asylum-sensitive province; Utrecht (6) gets the spillover.
        assert!(d.sensitivity(2) > d.sensitivity(6));
        assert!((d.sensitivity(6) - 0.3 * crate::world::PROVINCE_TOPIC_SENSITIVITY[6][6]).abs() < 1e-6);
        assert_eq!(scope_label(&[]), "national");
        assert_eq!(scope_label(&[2]), "Drenthe");
    }
}
