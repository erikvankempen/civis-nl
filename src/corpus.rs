//! The headline corpus: 10,000 lines in 40 arcs × 50 threads × 5 development stages.
//! Each thread is a coherent story: stage 0 can be followed by stages 1..4.

use std::fs;
use std::io;
use std::path::Path;

use crate::world::PARTY_ABBR;

#[derive(Clone, Debug)]
pub struct Headline {
    pub id: usize,
    pub section: String,
    pub topic: usize,
    pub tone: f32,
    pub weight: f32,
    pub cat: String,
    pub arc: String,
    pub thread: u16,
    pub stage: u8,
    pub target_party: i8,
    pub text: String,
}

struct ArcDef {
    name: &'static str,
    section: &'static str,
    topic: usize,
    tone: f32,
    weight: f32,
    cat: &'static str,
    stages: [&'static str; 5],
}

const CITIES: [&str; 8] = [
    "Crownburg", "Northolt", "Southwick", "Lindenwold", "Sandhaven", "Campine City",
    "Eastport", "Westmere",
];

const ARCS: [ArcDef; 40] = [
    ArcDef { name: "budget", section: "Politics", topic: 1, tone: -0.25, weight: 0.9, cat: "Government", stages: [
        "{party} opens budget talks with warning over {city} services",
        "Budget talks stall as {party} demands more for {city}",
        "{city} councillors warn of cuts as {party} budget rift deepens",
        "Deadline looms: {party} and partners trade blame over {city} funding",
        "Budget clears Chamber after {party} wins {city} concession",
    ]},
    ArcDef { name: "tax", section: "Economy", topic: 0, tone: -0.2, weight: 0.85, cat: "Government", stages: [
        "{party} proposes tax shift to ease burden on {city} families",
        "Tax plan divides {party} as {city} businesses push back",
        "Treasury warns {party} tax gap threatens {city} investment",
        "Tax vote hangs in balance as {party} rebels over {city}",
        "Tax bill passes after {party} agrees {city} relief package",
    ]},
    ArcDef { name: "welfare", section: "Politics", topic: 1, tone: -0.3, weight: 0.85, cat: "Government", stages: [
        "{party} pledges welfare overhaul to help {city} households",
        "Charities warn {party} welfare plan leaves {city} short",
        "Welfare row escalates as {party} faces revolt from {city} MPs",
        "Benefit deadline nears with {party} and {city} at loggerheads",
        "Welfare reform clears after {party} secures {city} top-up",
    ]},
    ArcDef { name: "health-waits", section: "Health", topic: 2, tone: -0.4, weight: 0.9, cat: "Crisis", stages: [
        "Hospital waiting lists lengthen in {city} as {party} promises review",
        "{party} demands emergency plan for {city} health services",
        "Doctors warn {city} wards under strain as {party} rows back",
        "Health chief calls crisis meeting over {city} delays as {party} looks on",
        "{party} announces {amount} package to cut {city} waiting lists",
    ]},
    ArcDef { name: "hospital-funding", section: "Health", topic: 2, tone: -0.3, weight: 0.8, cat: "Crisis", stages: [
        "{city} hospital seeks {amount} lifeline as {party} reviews funding",
        "Nurses march in {city} over {party} staffing plans",
        "Ministers split over {party} plan for {city} hospital",
        "Bed closures loom in {city} as {party} funding talks fail",
        "{party} agrees {amount} rescue deal for {city} hospital",
    ]},
    ArcDef { name: "schools", section: "Education", topic: 3, tone: -0.3, weight: 0.8, cat: "Crisis", stages: [
        "Teacher shortage hits {city} schools as {party} vows action",
        "Parents protest in {city} over {party} class sizes",
        "{party} faces backlash over {city} school repairs backlog",
        "Unions threaten walkout in {city} over {party} pay offer",
        "{party} strikes deal to fund {num} new teachers in {city}",
    ]},
    ArcDef { name: "pensions", section: "Politics", topic: 4, tone: -0.25, weight: 0.8, cat: "Government", stages: [
        "{party} eyes pension age rise despite {city} anger",
        "Pensioners rally in {city} against {party} reform",
        "Pension talks sour as {party} refuses {city} guarantee",
        "Retirement age row splits {party} as {city} warns of hardship",
        "Pension deal reached after {party} backs {city} protections",
    ]},
    ArcDef { name: "rents", section: "Housing", topic: 5, tone: -0.5, weight: 0.9, cat: "Crisis", stages: [
        "Rents climb {pct} in {city} as {party} considers cap",
        "Tenants demand rent cap in {city} as {party} hesitates",
        "Landlords warn of sell-off in {city} over {party} rent plan",
        "Rent crisis deepens in {city} as {party} bill stalls",
        "{party} backs rent cap for {city} after protests",
    ]},
    ArcDef { name: "housing-supply", section: "Housing", topic: 5, tone: -0.2, weight: 0.85, cat: "Crisis", stages: [
        "{party} unveils plan for {num} homes on {city} edge",
        "Planning row erupts over {party} {city} housing scheme",
        "Builders warn {city} targets at risk under {party} rules",
        "{city} housing target slips as {party} delays decision",
        "First {num} homes approved in {city} under {party} deal",
    ]},
    ArcDef { name: "immigration", section: "Politics", topic: 6, tone: -0.4, weight: 0.85, cat: "Society", stages: [
        "{party} demands tighter border rules after {city} report",
        "Protests divided in {city} over {party} immigration plan",
        "Mayors warn {city} services strained amid {party} row",
        "Immigration vote exposes {party} split over {city} quotas",
        "Chamber passes {party} plan with {city} reception centres",
    ]},
    ArcDef { name: "integration", section: "Society", topic: 7, tone: -0.2, weight: 0.75, cat: "Society", stages: [
        "{city} language classes expand under {party} pilot",
        "{party} defends integration funds for {city} groups",
        "Row grows over {party} plan for {city} community boards",
        "{city} integration report criticises {party} delays",
        "{party} launches {num} new programs in {city} schools",
    ]},
    ArcDef { name: "climate", section: "Climate", topic: 8, tone: -0.4, weight: 0.85, cat: "Crisis", stages: [
        "{city} braces for floods as {party} reviews climate plan",
        "Climate report damns {party} record in {city}",
        "Farmers and greens clash over {party} {city} water rules",
        "Heat warning puts {city} on alert as {party} rows back",
        "{party} pledges {amount} flood defences for {city}",
    ]},
    ArcDef { name: "energy-bills", section: "Economy", topic: 8, tone: -0.45, weight: 0.85, cat: "Economy", stages: [
        "Energy bills jump in {city} as {party} faces pressure",
        "{party} urged to act as {city} households struggle",
        "Supply warning lifts prices in {city} amid {party} silence",
        "{city} energy debts mount as {party} delays relief",
        "{party} announces {amount} energy rebate for {city}",
    ]},
    ArcDef { name: "farmers", section: "Rural", topic: 9, tone: -0.3, weight: 0.7, cat: "Society", stages: [
        "{party} faces farmer anger at {city} market rally",
        "Milk prices fall near {city} as {party} promises review",
        "Tractor protest blocks {city} road over {party} rules",
        "Farm talks break down as {party} refuses {city} aid",
        "{party} agrees {amount} package for {city} farmers",
    ]},
    ArcDef { name: "defence", section: "World", topic: 10, tone: -0.35, weight: 0.75, cat: "Foreign", stages: [
        "{party} urges higher defence spending after {city} union warning",
        "Defence review delayed as {party} questions {city} base",
        "Union allies press {party} over {city} commitments",
        "Defence row splits {party} as {city} workers warn of cuts",
        "{party} backs {amount} defence order for {city} plant",
    ]},
    ArcDef { name: "tariffs", section: "World", topic: 10, tone: -0.2, weight: 0.75, cat: "Foreign", stages: [
        "{party} weighs new tariffs after {city} exporters complain",
        "Trade talks resume in {city} with {party} under pressure",
        "{city} ports warn of delay as {party} trade rift grows",
        "Exporters in {city} demand answers from {party}",
        "{party} signs trade deal promising relief for {city}",
    ]},
    ArcDef { name: "crime", section: "Crime", topic: 11, tone: -0.4, weight: 0.85, cat: "Society", stages: [
        "Break-ins rise in {city} as {party} promises action",
        "Police chiefs warn {city} force stretched amid {party} cuts",
        "Residents demand patrols in {city} after {party} row",
        "Crime figures spark {party} row over {city} policing",
        "{party} funds {num} new officers for {city}",
    ]},
    ArcDef { name: "courts", section: "Crime", topic: 11, tone: -0.2, weight: 0.75, cat: "Society", stages: [
        "Court backlog grows in {city} as {party} reviews delays",
        "Judges criticise {party} plan for {city} case targets",
        "Trial collapses in {city} amid {party} funding row",
        "{city} lawyers warn system at breaking point as {party} stalls",
        "{party} pledges {amount} to clear {city} court backlog",
    ]},
    ArcDef { name: "civil-liberties", section: "Politics", topic: 12, tone: -0.35, weight: 0.8, cat: "Society", stages: [
        "Civil liberties groups challenge {party} powers in {city}",
        "Journalists protest in {city} against {party} media rules",
        "Court hears challenge to {party} surveillance in {city}",
        "Rights row deepens as {party} pushes {city} measures",
        "Top court strikes {party} rules affecting {city}",
    ]},
    ArcDef { name: "regional-autonomy", section: "Politics", topic: 13, tone: -0.1, weight: 0.65, cat: "Society", stages: [
        "Regional leaders in {city} demand more powers from {party}",
        "{party} dismisses {city} autonomy bid as 'premature'",
        "{city} threatens legal action against {party} over powers",
        "Union row grows over {party} response to {city} demand",
        "{party} concedes extra funding amid {city} pressure",
    ]},
    ArcDef { name: "data-ai", section: "Tech", topic: 14, tone: 0.0, weight: 0.65, cat: "Society", stages: [
        "{party} unveils digital plan for {city} services",
        "Privacy watchdog criticises {party} data trial in {city}",
        "{city} hospitals pause {party} data scheme after leak",
        "MPs demand answers on {party} {city} records contract",
        "{party} tightens rules for {city} data firms",
    ]},
    ArcDef { name: "transport", section: "Infrastructure", topic: 15, tone: -0.25, weight: 0.75, cat: "Crisis", stages: [
        "Rail delays hit {city} commuters as {party} reviews fares",
        "Bridge repairs in {city} delayed amid {party} funding gap",
        "Bus cuts loom in {city} after {party} spending review",
        "{city} transport plan thrown into doubt by {party}",
        "{party} agrees {amount} rail upgrade for {city}",
    ]},
    ArcDef { name: "scandal-expenses", section: "Scandal", topic: 11, tone: -0.75, weight: 1.0, cat: "Scandal", stages: [
        "{party} minister faces questions over {city} expenses",
        "Leaked receipts deepen {party} row over {city} travel",
        "Auditors open inquiry into {party} spending in {city}",
        "{party} suspends official as {city} expenses scandal widens",
        "{party} apologises and repays {amount} over {city} scandal",
    ]},
    ArcDef { name: "scandal-leak", section: "Scandal", topic: 11, tone: -0.7, weight: 0.95, cat: "Scandal", stages: [
        "Memo leak embarrasses {party} over {city} contract",
        "{party} denies cover-up of {city} procurement deal",
        "Second leak contradicts {party} account of {city} deal",
        "Committee summons {party} over {city} contract leak",
        "{party} official resigns after {city} leak findings",
    ]},
    ArcDef { name: "investigation", section: "Scandal", topic: 11, tone: -0.5, weight: 0.9, cat: "Scandal", stages: [
        "Watchdog opens probe into {party} {city} grants",
        "{party} refuses to release {city} grant files",
        "Court orders {party} to hand over {city} records",
        "Probe widens to {party} grants in {city}",
        "Watchdog finds {amount} misspent in {city} by {party}",
    ]},
    ArcDef { name: "campaign-launch", section: "Campaign", topic: 1, tone: -0.05, weight: 0.8, cat: "Campaign", stages: [
        "{party} launches campaign in {city} with {num} pledges",
        "{party} rallies supporters in {city} on cost of living",
        "{party} under fire over {city} record during campaign",
        "Leaders clash in {city} as {party} makes final appeal",
        "{party} claims late surge in {city} as polls close",
    ]},
    ArcDef { name: "campaign-debate", section: "Campaign", topic: 1, tone: -0.05, weight: 0.8, cat: "Campaign", stages: [
        "{party} joins leaders' debate over {city} services",
        "{party} and rivals trade blows on {city} funding",
        "Fact-checks point to gap in {party} {city} plans",
        "{party} digs in on {city} as debate narrows",
        "Debate leaves {party} hopeful in {city}, poll finds",
    ]},
    ArcDef { name: "poll", section: "Campaign", topic: 1, tone: 0.0, weight: 0.7, cat: "Campaign", stages: [
        "Poll puts {party} ahead in {city} by {pct} points",
        "{party} dip in {city} raises fears among activists",
        "Poll bounce for {party} in {city} as campaign heats up",
        "{party} warns of tight {city} race as poll narrows",
        "Final poll shows {party} holding {city} margin",
    ]},
    ArcDef { name: "growth", section: "Economy", topic: 15, tone: -0.1, weight: 0.8, cat: "Economy", stages: [
        "Growth slows in {city} as {party} defends record",
        "{party} under pressure as {city} economy weakens",
        "{city} firms cut orders as {party} talks up recovery",
        "Recession warning for {city} as {party} split on stimulus",
        "{party} announces {amount} growth fund for {city}",
    ]},
    ArcDef { name: "inflation", section: "Economy", topic: 1, tone: -0.4, weight: 0.9, cat: "Economy", stages: [
        "Inflation hits {pct} in {city} as {party} faces pressure",
        "Shoppers in {city} feel squeeze as {party} blames world",
        "Wage deals in {city} fail to keep pace as {party} under fire",
        "Prices jump in {city} shops as {party} promises help",
        "Inflation eases in {city} but {party} told to do more",
    ]},
    ArcDef { name: "jobs", section: "Economy", topic: 1, tone: -0.35, weight: 0.85, cat: "Economy", stages: [
        "Job losses hit {city} plant as {party} pledges support",
        "{party} meets unions over {city} factory closure",
        "{city} workers stage sit-in as {party} talks stall",
        "Redundancy notices go out in {city} despite {party} effort",
        "{party} secures {num} jobs for {city} with {amount} deal",
    ]},
    ArcDef { name: "trade", section: "World", topic: 10, tone: -0.15, weight: 0.75, cat: "Foreign", stages: [
        "Union trade panel warns {party} over {city} exports",
        "{city} exporters face higher tariffs as {party} protests",
        "Talks in {city} stall over {party} subsidy dispute",
        "Union threatens fine against {party} over {city} aid",
        "{party} wins delay on tariffs for {city} exporters",
    ]},
    ArcDef { name: "union", section: "World", topic: 10, tone: -0.2, weight: 0.75, cat: "Foreign", stages: [
        "Union ministers rebuke {party} over {city} deficit",
        "{party} seeks allies in {city} ahead of Brussels vote",
        "Union withholds funds from {party} projects in {city}",
        "Summit clash looms over {party} record in {city}",
        "{party} wins {amount} Union funds for {city}",
    ]},
    ArcDef { name: "protest", section: "Society", topic: 12, tone: -0.4, weight: 0.8, cat: "Crisis", stages: [
        "Protests spread in {city} over {party} service cuts",
        "Thousands rally in {city} against {party} policies",
        "Tear gas used in {city} as {party} defends police",
        "General strike threat grows in {city} against {party}",
        "{party} offers talks after protests rock {city}",
    ]},
    ArcDef { name: "strike", section: "Society", topic: 1, tone: -0.4, weight: 0.8, cat: "Crisis", stages: [
        "Strike ballot opens in {city} over {party} pay cap",
        "Unions reject {party} offer for {city} workers",
        "Strike halts services in {city} as {party} digs in",
        "Talks collapse in {city} as {party} refuses arbitration",
        "{party} meets unions and ends {city} strike",
    ]},
    ArcDef { name: "royal", section: "Society", topic: 13, tone: 0.1, weight: 0.55, cat: "Society", stages: [
        "King praises {city} volunteers as {party} looks on",
        "Royal visit to {city} draws crowds and {party} praise",
        "King's {city} speech fuels debate over {party} plans",
        "Palace tight-lipped as {party} row reaches {city}",
        "King opens {city} centre as {party} looks on",
    ]},
    ArcDef { name: "weather", section: "Society", topic: 8, tone: -0.2, weight: 0.55, cat: "Society", stages: [
        "Storm warning issued for {city} as {party} activates plan",
        "Flood alerts issued in {city} as {party} pledges aid",
        "Storm leaves {num} homes without power in {city} as {party} responds",
        "Clean-up begins in {city} as {party} faces questions",
        "{party} pledges {amount} for {city} storm recovery",
    ]},
    ArcDef { name: "local", section: "Society", topic: 15, tone: 0.0, weight: 0.5, cat: "Society", stages: [
        "{city} market reopens with {party} ministers present",
        "{city} school wins national award as {party} praised",
        "New clinic opens in {city} after {party} funding",
        "{city} library lifts hours amid {party} grant",
        "{city} celebrates festival with {party} backing",
    ]},
    ArcDef { name: "sport", section: "Culture", topic: 3, tone: 0.1, weight: 0.4, cat: "Society", stages: [
        "{party} hails {city} club's derby win before {num},000 fans",
        "{city} stadium ready for final as {party} hails event",
        "{city} coach under pressure as {party} stays quiet",
        "{city} fans celebrate cup upset as {party} sends message",
        "{city} parade marks title as {party} offers honour",
    ]},
    ArcDef { name: "cyber", section: "Tech", topic: 14, tone: -0.3, weight: 0.7, cat: "Society", stages: [
        "Cyber attack hits {city} council as {party} investigates",
        "{party} told to explain {city} data breach",
        "Second breach reported in {city} as {party} under fire",
        "Hackers leak {city} records as {party} faces questions",
        "{party} promises {amount} to secure {city} systems",
    ]},
];

const THREADS: u16 = 50;

fn fill(template: &str, city: &str, party: &str, leader: &str, pct: u32, num: u32, amount: u32) -> String {
    template
        .replace("{city}", city)
        .replace("{party}", party)
        .replace("{leader}", leader)
        .replace("{pct}", &format!("{}%", pct))
        .replace("{num}", &num.to_string())
        .replace("{amount}", &format!("€{}m", amount))
}

pub fn generate() -> Vec<Headline> {
    let mut out = Vec::with_capacity(10_000);
    let mut id = 0usize;
    for (ai, arc) in ARCS.iter().enumerate() {
        for t in 0..THREADS {
            let city = CITIES[(t as usize) % CITIES.len()];
            let p_idx = ((t as usize) / CITIES.len()) % PARTY_ABBR.len();
            let party = PARTY_ABBR[p_idx];
            let leader = crate::world::PARTY_LEADERS[p_idx];
            let pct = 3 + ((t as u32 * 7) % 12);
            let num = 12 + ((t as u32 * 13) % 90);
            let amount = if arc.cat == "Scandal" {
                1 + ((t as u32) % 9)
            } else {
                5 + ((t as u32 * 17) % 95)
            };
            for stage in 0..5usize {
                let text = fill(arc.stages[stage], city, party, leader, pct, num, amount);
                let target = if arc.cat == "Scandal" || arc.cat == "Campaign" {
                    p_idx as i8
                } else {
                    -1
                };
                out.push(Headline {
                    id,
                    section: arc.section.to_string(),
                    topic: arc.topic,
                    tone: arc.tone,
                    weight: arc.weight,
                    cat: arc.cat.to_string(),
                    arc: arc.name.to_string(),
                    thread: t,
                    stage: stage as u8,
                    target_party: target,
                    text,
                });
                id += 1;
                let _ = ai;
            }
        }
    }
    out
}

pub fn write_tsv(path: &Path, headlines: &[Headline]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut s = String::new();
    s.push_str("id\tsection\ttopic\ttone\tweight\tcat\tarc\tthread\tstage\ttarget\theadline\n");
    for h in headlines {
        s.push_str(&format!(
            "{}\t{}\t{}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            h.id, h.section, h.topic, h.tone, h.weight, h.cat, h.arc, h.thread, h.stage, h.target_party, h.text
        ));
    }
    fs::write(path, s)
}

pub fn load_tsv(path: &Path) -> io::Result<Vec<Headline>> {
    let s = fs::read_to_string(path)?;
    let mut out = Vec::new();
    for (i, line) in s.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 11 {
            continue;
        }
        out.push(Headline {
            id: parts[0].parse().unwrap_or(out.len()),
            section: parts[1].to_string(),
            topic: parts[2].parse().unwrap_or(0),
            tone: parts[3].parse().unwrap_or(0.0),
            weight: parts[4].parse().unwrap_or(0.5),
            cat: parts[5].to_string(),
            arc: parts[6].to_string(),
            thread: parts[7].parse().unwrap_or(0),
            stage: parts[8].parse().unwrap_or(0),
            target_party: parts[9].parse().unwrap_or(-1),
            text: parts[10].to_string(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_has_10000_unique_lines() {
        let hs = generate();
        assert_eq!(hs.len(), 10_000);
        let mut set = std::collections::HashSet::new();
        for h in &hs {
            assert!(!h.text.contains('{'), "unfilled placeholder: {}", h.text);
            assert!(set.insert(h.text.clone()), "duplicate: {}", h.text);
        }
        assert_eq!(set.len(), 10_000);
    }

    #[test]
    fn threads_have_five_stages() {
        let hs = generate();
        let first: Vec<_> = hs.iter().filter(|h| h.arc == "budget" && h.thread == 0).collect();
        assert_eq!(first.len(), 5);
        assert_eq!(first[0].stage, 0);
        assert_eq!(first[4].stage, 4);
    }
}
