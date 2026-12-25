// Build the Civis-NL seed scenario (2026-12-25) from the committed panels:
//   data/nl/panel/parties.csv
//   data/nl/panel/province_seats.csv
//   data/nl/scenario/seed_2026-12-25.json
//   data/nl/scenario/world_consts.txt  (Rust constants mirrored from the scenario, for audit)
// Usage: node scripts/nl/build_scenario.mjs
import fs from "node:fs";

const P = "data/nl/panel";
const OUT = "data/nl/scenario";
fs.mkdirSync(OUT, { recursive: true });

// ---- province metadata (order = world::REGIONS) ---------------------------------
// PS seats 2023: nl.wikipedia "Provinciale Statenverkiezingen 2023" (verified total 572).
// EK stemwaarde: nl.wikipedia "Eerste Kamerverkiezingen 2023" (stemwaarde per province).
const PROVINCES = [
  { code: "PV20", name: "Groningen", ps: 43, stem: 139 },
  { code: "PV21", name: "Friesland", ps: 43, stem: 153 },
  { code: "PV22", name: "Drenthe", ps: 43, stem: 117 },
  { code: "PV24", name: "Flevoland", ps: 41, stem: 109 },
  { code: "PV23", name: "Overijssel", ps: 47, stem: 252 },
  { code: "PV25", name: "Gelderland", ps: 55, stem: 388 },
  { code: "PV26", name: "Utrecht", ps: 49, stem: 283 },
  { code: "PV27", name: "Noord-Holland", ps: 55, stem: 537 },
  { code: "PV28", name: "Zuid-Holland", ps: 55, stem: 692 },
  { code: "PV29", name: "Zeeland", ps: 39, stem: 100 },
  { code: "PV30", name: "Noord-Brabant", ps: 55, stem: 478 },
  { code: "PV31", name: "Limburg", ps: 47, stem: 240 },
];

// Qualitative province x issue sensitivity (0.5-1.6, 1.0 = national average) used by the
// control-centre directives (P7): how strongly a development on a topic lands locally.
// Order follows PROVINCES; issue order matches world::ISSUES (16 topics).
const TOPIC_SENSITIVITY = [
  [0.9, 1.1, 1.0, 1.1, 0.9, 0.8, 1.1, 1.3, 1.6, 1.2, 0.7, 0.8, 0.9, 1.3, 1.2, 1.3], // Groningen
  [0.9, 1.0, 0.9, 1.0, 0.9, 0.8, 1.2, 1.3, 1.2, 1.5, 0.7, 0.7, 0.9, 1.4, 0.8, 1.0], // Friesland
  [0.9, 1.0, 0.9, 0.9, 0.9, 0.7, 1.6, 1.4, 1.1, 1.4, 0.7, 0.8, 0.9, 1.2, 0.8, 0.9], // Drenthe
  [0.9, 1.0, 1.0, 1.0, 0.8, 1.4, 1.2, 1.1, 1.0, 1.1, 0.8, 1.2, 0.9, 1.1, 1.0, 1.3], // Flevoland
  [0.9, 1.0, 1.0, 1.1, 0.9, 1.0, 1.0, 1.0, 1.0, 1.4, 0.8, 0.9, 0.9, 1.1, 1.0, 1.1], // Overijssel
  [1.0, 1.0, 1.1, 1.1, 1.0, 1.1, 1.0, 1.0, 1.1, 1.4, 1.2, 0.9, 0.9, 1.0, 1.1, 1.1], // Gelderland
  [1.1, 1.0, 1.1, 1.2, 0.9, 1.5, 0.8, 0.8, 1.2, 1.0, 1.0, 0.9, 1.1, 0.8, 1.2, 1.3], // Utrecht
  [1.2, 1.1, 1.1, 1.2, 0.9, 1.6, 1.2, 1.2, 1.2, 0.7, 1.0, 1.1, 1.2, 0.7, 1.3, 1.2], // Noord-Holland
  [1.1, 1.1, 1.1, 1.1, 0.9, 1.6, 1.3, 1.3, 1.1, 0.6, 1.0, 1.3, 1.1, 0.7, 1.2, 1.2], // Zuid-Holland
  [0.9, 1.0, 0.9, 0.8, 0.9, 0.8, 0.9, 0.9, 1.4, 1.3, 0.9, 0.8, 0.9, 1.0, 0.8, 1.2], // Zeeland
  [1.0, 1.0, 1.1, 1.1, 0.9, 1.1, 1.0, 1.0, 1.0, 1.3, 1.0, 1.1, 0.9, 0.9, 1.4, 1.1], // Noord-Brabant
  [1.0, 1.1, 1.2, 0.9, 1.3, 1.0, 1.1, 1.1, 1.0, 1.3, 0.9, 1.2, 0.9, 1.2, 0.9, 1.0], // Limburg
];

// ---- party metadata --------------------------------------------------------------
// order = NPARTIES order. seats_2025 from Kiesraad TK2025 (verified by elections_check.json).
// leaders: nl.wikipedia "Tweede Kamerverkiezingen 2025" lijsttrekkers.
// positions [0..100, higher = more public/progressive/open] and traits
// [charisma, competence, integrity, authoritarianism, energy] are expert-coded for this
// scenario (baseline; P5 refines with manifesto coding).
const PARTIES = [
  { abbr: "VVD", name: "Volkspartij voor Vrijheid en Democratie", leader: "Dilan Yeşilgöz", seats: 22, pos: [30, 35, 45, 50, 45, 35, 30, 35, 45, 45, 70, 65, 60, 45, 65, 55], traits: [0.55, 0.55, 0.45, 0.40, 0.60] },
  { abbr: "PVV", name: "Partij voor de Vrijheid", leader: "Geert Wilders", seats: 26, pos: [55, 65, 55, 50, 70, 60, 5, 10, 25, 55, 40, 85, 25, 50, 35, 45], traits: [0.70, 0.45, 0.40, 0.80, 0.70] },
  { abbr: "CDA", name: "Christen-Democratisch Appèl", leader: "Henri Bontenbal", seats: 18, pos: [45, 55, 60, 55, 55, 50, 40, 40, 55, 70, 65, 60, 45, 60, 45, 55], traits: [0.50, 0.58, 0.65, 0.30, 0.55] },
  { abbr: "D66", name: "Democraten 66", leader: "Rob Jetten", seats: 26, pos: [60, 60, 65, 75, 55, 65, 65, 70, 80, 50, 60, 45, 85, 40, 75, 70], traits: [0.62, 0.62, 0.62, 0.20, 0.62] },
  { abbr: "PRO", name: "Progressief Nederland (GroenLinks-PvdA)", leader: "Frans Timmermans", seats: 20, pos: [75, 75, 75, 75, 65, 75, 70, 75, 90, 55, 45, 40, 85, 45, 65, 70], traits: [0.58, 0.60, 0.62, 0.30, 0.58] },
  { abbr: "JA21", name: "Juiste Antwoord 21", leader: "Joost Eerdmans", seats: 9, pos: [40, 40, 45, 45, 45, 40, 15, 20, 30, 55, 65, 80, 40, 50, 45, 50], traits: [0.52, 0.50, 0.52, 0.70, 0.55] },
  { abbr: "FvD", name: "Forum voor Democratie", leader: "Lidewij de Vos", seats: 7, pos: [45, 45, 45, 40, 50, 45, 10, 15, 20, 65, 35, 70, 30, 75, 35, 45], traits: [0.48, 0.42, 0.40, 0.75, 0.50] },
  { abbr: "BBB", name: "BoerenBurgerBeweging", leader: "Caroline van der Plas", seats: 4, pos: [40, 50, 50, 50, 55, 45, 30, 30, 30, 90, 45, 60, 45, 85, 40, 55], traits: [0.60, 0.50, 0.55, 0.55, 0.60] },
  { abbr: "CU", name: "ChristenUnie", leader: "Mirjam Bikker", seats: 3, pos: [55, 65, 60, 60, 55, 60, 40, 50, 70, 60, 50, 55, 60, 55, 50, 60], traits: [0.48, 0.56, 0.66, 0.25, 0.50] },
  { abbr: "DENK", name: "DENK", leader: "Stephan van Baarle", seats: 3, pos: [70, 75, 70, 70, 65, 70, 65, 70, 65, 55, 40, 45, 65, 45, 55, 60], traits: [0.55, 0.50, 0.55, 0.45, 0.55] },
  { abbr: "PvdD", name: "Partij voor de Dieren", leader: "Esther Ouwehand", seats: 3, pos: [70, 70, 70, 70, 60, 70, 70, 75, 95, 75, 30, 40, 80, 50, 55, 60], traits: [0.55, 0.55, 0.65, 0.25, 0.55] },
  { abbr: "SGP", name: "Staatkundig Gereformeerde Partij", leader: "Chris Stoffer", seats: 3, pos: [40, 50, 50, 50, 55, 50, 20, 25, 45, 60, 55, 75, 30, 65, 40, 50], traits: [0.45, 0.55, 0.65, 0.50, 0.45] },
  { abbr: "SP", name: "Socialistische Partij", leader: "Jimmy Dijk", seats: 3, pos: [85, 85, 80, 75, 80, 75, 45, 55, 70, 50, 30, 50, 70, 45, 50, 65], traits: [0.50, 0.50, 0.58, 0.40, 0.55] },
  { abbr: "50PLUS", name: "50PLUS", leader: "Jan Struijs", seats: 2, pos: [45, 60, 65, 55, 95, 55, 40, 45, 50, 55, 50, 55, 55, 55, 40, 55], traits: [0.45, 0.48, 0.50, 0.35, 0.45] },
  { abbr: "Volt", name: "Volt", leader: "Laurens Dassen", seats: 1, pos: [65, 65, 70, 75, 60, 70, 75, 80, 90, 55, 55, 40, 85, 55, 75, 70], traits: [0.50, 0.55, 0.62, 0.15, 0.52] },
];

// Eerste Kamer 2023 (nl.wikipedia "Eerste Kamerverkiezingen 2023"): 75 seats.
// OPNL (1 seat, regional party) is recorded separately and not modelled as a party.
const EK2023 = { BBB: 16, VVD: 10, PRO: 14, CDA: 6, D66: 5, PVV: 4, PvdD: 3, JA21: 3, SP: 3, CU: 3, FvD: 2, Volt: 2, SGP: 2, "50PLUS": 1 };
const EK2023_OTHER = { OPNL: 1 };

const CABINET = ["D66", "VVD", "CDA"];
const PM = "D66";
const CABINET_START = "2026-02-23";

// splits after the election (per 20-12-2026, parlement.com)
const SPLITS = [
  { party: "PVV", group: "Groep-Markuszower", seats: 5 },
  { party: "BBB", group: "Groep-Keijzer", seats: 3 },
];

// ---- read panels ----------------------------------------------------------------
const readCsv = (file) => {
  const lines = fs.readFileSync(file, "utf8").split(/\r?\n/).filter(Boolean);
  const head = lines[0].split(",");
  return lines.slice(1).map((l) => {
    const out = [];
    let cur = "", q = false;
    for (let i = 0; i < l.length; i++) {
      const ch = l[i];
      if (q) {
        if (ch === '"' && l[i + 1] === '"') { cur += '"'; i++; }
        else if (ch === '"') q = false;
        else cur += ch;
      } else if (ch === '"') q = true;
      else if (ch === ",") { out.push(cur); cur = ""; }
      else cur += ch;
    }
    out.push(cur);
    return Object.fromEntries(head.map((h, i) => [h, out[i]]));
  });
};

const elections = readCsv(`${P}/elections.csv`);
const tk2025 = elections.filter((r) => r.election === "tk2025" && r.level === "national");
const seatsFromCsv = Object.fromEntries(tk2025.map((r) => [r.party_code, Number(r.seats) || 0]));
let mismatch = 0;
for (const p of PARTIES) if ((seatsFromCsv[p.abbr] || 0) !== p.seats) mismatch++;
if (mismatch) throw new Error(`2025 seat mismatch vs Kiesraad for ${mismatch} parties`);

// PS2023 seats per province from the panel (D'Hondt per province, official PS seat counts)
const psByProv = {};
for (const r of elections.filter((x) => x.election === "ps2023" && x.level === "province")) {
  const pvCode = r.regio_code.replace(/^P(\d+)$/, "PV$1");
  psByProv[pvCode] ||= {};
  if (r.seats !== "") {
    // fold GL and PvdA into PRO; keep only the 15 modelled parties for the seed councils
    const code = r.party_code === "GL" || r.party_code === "PvdA" ? "PRO" : r.party_code;
    if (["VVD", "PVV", "CDA", "D66", "PRO", "JA21", "FvD", "BBB", "CU", "DENK", "PvdD", "SGP", "SP", "50PLUS", "Volt"].includes(code))
      psByProv[pvCode][code] = (psByProv[pvCode][code] || 0) + Number(r.seats);
  }
}
for (const pv of PROVINCES) {
  const got = Object.values(psByProv[pv.code] || {}).reduce((a, b) => a + b, 0);
  if (got > pv.ps) throw new Error(`PS modelled seats ${pv.code}: ${got} > ${pv.ps}`);
  pv.local_seats = pv.ps - got; // seats held by local parties outside the 15-party model
}

// population 1 Jan 2026 by province
const soc = readCsv(`${P}/social_province_year.csv`);
const pop = {};
for (const r of soc) if (Number(r.year) === 2026 && r.indicator === "population") pop[r.province_code] = Number(r.value);
let totalPop = 0;
for (const pv of PROVINCES) {
  if (!pop[pv.code]) throw new Error(`no 2026 population for ${pv.code}`);
  pv.population = pop[pv.code];
  totalPop += pv.population;
}
for (const pv of PROVINCES) pv.pop_share = +(pv.population / totalPop).toFixed(5);

// poll baseline: average of the two latest published national seat polls (Verian 24-11, Ipsos 20-11)
const polls = readCsv(`${P}/polls.csv`).filter((r) => r.source === "peilingwijzer-source-data" && r.seats !== "");
const latestByDate = {};
for (const r of polls) {
  const k = `${r.date}|${r.pollster}`;
  latestByDate[k] ||= {};
  latestByDate[k][r.party] = Number(r.seats);
}
const latestKeys = Object.keys(latestByDate).sort().slice(-2);
const pollAvg = {};
for (const k of latestKeys) for (const [party, s] of Object.entries(latestByDate[k])) pollAvg[party] = (pollAvg[party] || 0) + s / latestKeys.length;
let pollTotal = 0;
for (const p of PARTIES) pollTotal += pollAvg[p.abbr] || 0;
const baselineShare = {};
for (const p of PARTIES) baselineShare[p.abbr] = +((pollAvg[p.abbr] || 0) / pollTotal).toFixed(4);

// economy snapshot from econ_monthly.csv (latest month / quarter)
const econ = readCsv(`${P}/econ_monthly.csv`);
function latest(series, freqs) {
  const rows = econ.filter((r) => r.series === series && freqs.includes(r.freq));
  rows.sort((a, b) => a.date.localeCompare(b.date));
  return rows.length ? { date: rows[rows.length - 1].date, value: Number(rows[rows.length - 1].value) } : null;
}
const macro = {
  cpi_yoy: latest("cpi_yoy", ["M"]),
  unemployment_rate: latest("unemployment_rate", ["M"]),
  gdp_yoy: latest("yoy_gdp_growth", ["Q"]),
  gdp_qoq: latest("qoq_gdp_growth", ["Q"]),
  gov_debt_mln: latest("gov_debt_emu", ["Q"]),
  gov_balance_mln: latest("gov_balance", ["Q"]),
  long_term_rate: latest("long_term_rate", ["M"]),
  consumer_confidence: latest("consumer_confidence", ["M"]),
  producer_confidence: latest("producer_confidence", ["M"]),
  house_price_index: latest("house_price_index", ["M"]),
  house_price_yoy: latest("house_price_yoy", ["M"]),
  labour_force_k: latest("labour_force_k", ["M"]),
  employed_k: latest("employed_k", ["M"]),
  gas_price_m3: latest("gas_price_m3", ["M"]),
  electricity_price_kwh: latest("electricity_price_kwh", ["M"]),
  mortgage_debt_avg_k: latest("mortgage_debt_avg_k", ["Y"]),
  ltv_ratio: latest("ltv_ratio", ["Y"]),
};
const gdpLevelMln = 1150000; // nominal GDP 2026 estimate (CPB CEP context), mln EUR
const debtRatio = +(macro.gov_debt_mln.value / gdpLevelMln).toFixed(3);
const confidence01 = +((macro.consumer_confidence.value + 100) / 200).toFixed(3);

// ---- outputs ----------------------------------------------------------------------
let partiesCsv =
  "order,abbr,name,leader,seats_2025,poll_avg_seats,support_share," +
  Array.from({ length: 16 }, (_, i) => `p${i}`).join(",") +
  ",charisma,competence,integrity,authority,energy\n";
PARTIES.forEach((p, i) => {
  partiesCsv +=
    [
      i, p.abbr, `"${p.name}"`, `"${p.leader}"`, p.seats, pollAvg[p.abbr] || 0, baselineShare[p.abbr],
      ...p.pos, ...p.traits,
    ].join(",") + "\n";
});
fs.writeFileSync(`${P}/parties.csv`, partiesCsv);

let provCsv = "code,name,population_2026,pop_share,ps_seats_2023,ek_stemwaarde\n";
for (const pv of PROVINCES) provCsv += [pv.code, pv.name, pv.population, pv.pop_share, pv.ps, pv.stem].join(",") + "\n";
fs.writeFileSync(`${P}/province_seats.csv`, provCsv);

const seed = {
  scenario: "civis-nl seed 2026-12-25",
  seed_date: "2026-12-25",
  country: "Netherlands",
  parliament: {
    chamber_seats: 150,
    majority: 76,
    last_election: "2025-10-29",
    next_election_due: "2029-10-29",
    election_seats_2025: Object.fromEntries(PARTIES.map((p) => [p.abbr, p.seats])),
    splits_2026_12_20: SPLITS,
    chamber_note:
      "Simulation chamber uses the 29-10-2025 election seats (sum 150, D'Hondt-verified). " +
      "The 20-12-2026 parliamentary group splits (PVV 5, BBB 3) are recorded here as metadata; " +
      "the 15-party model does not include the two splinter groups as separate actors.",
  },
  cabinet: { parties: CABINET, seats: CABINET.reduce((a, abbr) => a + PARTIES.find((p) => p.abbr === abbr).seats, 0), pm_party: PM, pm: PARTIES.find((p) => p.abbr === PM).leader, sworn_in: CABINET_START, agreement: "Aan de slag" },
  senate: { seats: 75, elected: "2023-05-30", by_party: EK2023, other: EK2023_OTHER },
  parties: PARTIES.map((p) => ({
    abbr: p.abbr, name: p.name, leader: p.leader, seats: p.seats,
    support: baselineShare[p.abbr], poll_seats_avg: pollAvg[p.abbr] || 0,
    positions: p.pos, traits: p.traits,
    in_government: CABINET.includes(p.abbr), is_pm: p.abbr === PM,
    senate_seats: EK2023[p.abbr] || 0,
  })),
  regions: PROVINCES.map((pv) => ({
    code: pv.code, name: pv.name, population: pv.population, pop_share: pv.pop_share,
    ps_seats_2023: pv.ps, ek_stemwaarde: pv.stem,
    ps2023_seats_by_party: psByProv[pv.code] || {},
  })),
  topic_sensitivity: Object.fromEntries(PROVINCES.map((p, i) => [p.name, TOPIC_SENSITIVITY[i]])),
  poll_baseline: { date: "2026-11", source: "Peilingwijzer source data (Verian 24-11 + Ipsos I&O 20-11 average)", seats: pollAvg, share: baselineShare },
  macro: {
    snapshot: macro,
    gdp_level_mln_eur: gdpLevelMln,
    debt_ratio: debtRatio,
    confidence01,
    calibration_note: "CPB CEP 2026 ranges: growth 1.4/1.1%, unemployment 4.1/4.3%, inflation 2.3/2.1%, EMU balance -2.6/-1.9% GDP, debt 45.3%.",
  },
  sources: [
    "Kiesraad TK2025 uitslag (panel/elections.csv)",
    "Peilingwijzer source data (panel/polls.csv)",
    "CBS 70072ned population 2026 (panel/social_province_year.csv)",
    "CBS/DNB/CPB macro panels (panel/econ_monthly.csv, raw/cpb)",
    "nl.wikipedia PS2023 + EK2023 (voted seats, stemwaarde)",
  ],
};
fs.writeFileSync(`${OUT}/seed_2026-12-25.json`, JSON.stringify(seed, null, 2));

// Generated Rust constants (included by src/world.rs) so the binary's static defaults
// match the seed file exactly.
const rustConsts = `// GENERATED by scripts/nl/build_scenario.mjs from data/nl/scenario/seed_2026-12-25.json.
// Do not edit by hand; edit the scenario builder and re-run it.
pub const COUNTRY: &str = "Netherlands";
pub const CAPITAL: &str = "Den Haag";
pub const NEWSPAPER: &str = "De Civis Gazette";
pub const NPARTIES: usize = ${PARTIES.length};
pub const NISSUES: usize = 16;
pub const NREGIONS: usize = ${PROVINCES.length};
pub const CHAMBER_SEATS: usize = 150;
pub const SENATE_SEATS: usize = 75;
pub const SENATE_MAJORITY: u32 = 38;
pub const MAJORITY: u32 = 76;
pub const POPULIST_ID: usize = 1;
pub const REGIONS: [&str; NREGIONS] = [${PROVINCES.map((p) => `"${p.name}"`).join(", ")}];
pub const REGION_POP: [f32; NREGIONS] = [${PROVINCES.map((p) => p.pop_share.toFixed(3)).join(", ")}];
pub const PROVINCIAL_SEATS: [u32; NREGIONS] = [${PROVINCES.map((p) => p.ps).join(", ")}];
pub const EK_STEMWAARDE: [u32; NREGIONS] = [${PROVINCES.map((p) => p.stem).join(", ")}];
pub const PARTY_NAMES: [&str; NPARTIES] = [${PARTIES.map((p) => `"${p.name.replace(/"/g, '\\"')}"`).join(", ")}];
pub const PARTY_ABBR: [&str; NPARTIES] = [${PARTIES.map((p) => `"${p.abbr}"`).join(", ")}];
pub const PARTY_LEADERS: [&str; NPARTIES] = [${PARTIES.map((p) => `"${p.leader}"`).join(", ")}];
pub const PARTY_POSITIONS: [[f32; NISSUES]; NPARTIES] = [
${PARTIES.map((p) => `    [${p.pos.map((x) => x.toFixed(1)).join(", ")}],`).join("\n")}
];
pub const PARTY_BASE: [f32; NPARTIES] = [${PARTIES.map((p) => baselineShare[p.abbr]).join(", ")}];
pub const LEADER_TRAITS: [[f32; 5]; NPARTIES] = [
${PARTIES.map((p) => `    [${p.traits.map((x) => x.toFixed(2)).join(", ")}],`).join("\n")}
];
pub const PROVINCE_TOPIC_SENSITIVITY: [[f32; NISSUES]; NREGIONS] = [
${TOPIC_SENSITIVITY.map((row) => `    [${row.map((x) => x.toFixed(1)).join(", ")}],`).join("\n")}
];
`;
fs.writeFileSync("src/world_consts.rs", rustConsts);

// Audit snippet (kept for docs)
const rs = `pub const NPARTIES: usize = ${PARTIES.length};
pub const NREGIONS: usize = ${PROVINCES.length};
pub const CHAMBER_SEATS: usize = 150;
pub const SENATE_SEATS: usize = 75;
pub const SENATE_MAJORITY: u32 = 38;
pub const MAJORITY: u32 = 76;
pub const POPULIST_ID: usize = 1;
pub const PROVINCIAL_SEATS: [u32; NREGIONS] = [${PROVINCES.map((p) => p.ps).join(", ")}];
pub const EK_STEMWAARDE: [u32; NREGIONS] = [${PROVINCES.map((p) => p.stem).join(", ")}];
pub const REGION_POP: [f32; NREGIONS] = [${PROVINCES.map((p) => p.pop_share.toFixed(3)).join(", ")}];
pub const PARTY_ABBR: [&str; NPARTIES] = [${PARTIES.map((p) => `"${p.abbr}"`).join(", ")}];
pub const PARTY_BASE: [f32; NPARTIES] = [${PARTIES.map((p) => baselineShare[p.abbr]).join(", ")}];
`;
fs.writeFileSync(`${OUT}/world_consts.txt`, rs);

const cabSeats = seed.cabinet.seats;
console.log(`parties: ${PARTIES.length}; seats sum ${PARTIES.reduce((a, p) => a + p.seats, 0)}; cabinet ${CABINET.join("+")}=${cabSeats}`);
console.log(`provinces: ${PROVINCES.length}; population ${totalPop.toLocaleString()}; PS seats ${PROVINCES.reduce((a, p) => a + p.ps, 0)}; EK by party ${Object.values(EK2023).reduce((a, b) => a + b, 0)}+${Object.values(EK2023_OTHER).reduce((a, b) => a + b, 0)}`);
console.log("baseline shares:", JSON.stringify(baselineShare));
console.log("macro:", JSON.stringify({ cpi: macro.cpi_yoy, u: macro.unemployment_rate, debtRatio, confidence01 }));
