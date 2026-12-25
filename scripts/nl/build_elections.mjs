// Parse Kiesraad election CSVs (raw/kiesraad/<election>/) into tidy panels:
//   panel/elections.csv          election,date,level,regio_code,regio,party_code,party_name,votes,share_pct,seats
//   panel/election_turnout.csv   election,date,level,regio_code,regio,electorate,valid_votes,turnout_pct,source
//   panel/preference_votes.csv   election,date,party_code,candidate_number,candidate_name,elected,votes,quota_share_pct
//   panel/elections_check.json   gates: 150-seat reproduction (2023, 2025), preference quota, coverage
// Usage: node scripts/nl/build_elections.mjs
import fs from "node:fs";

const RAW = "data/nl/raw/kiesraad";
const OUT = "data/nl/panel";
fs.mkdirSync(OUT, { recursive: true });

const PARTY_MATCHERS = [
  [/^VVD$/i, "VVD"],
  [/^PVV/i, "PVV"],
  [/^CDA$/i, "CDA"],
  [/^D66$/i, "D66"],
  [/GROENLINKS/i, "GL"],
  [/Partij van de Arbeid/i, "PvdA"],
  [/^ChristenUnie$/i, "CU"],
  [/Partij voor de Dieren/i, "PvdD"],
  [/^50PLUS$|^50Plus$/i, "50PLUS"],
  [/^SGP$|Staatkundig Gereformeerde/i, "SGP"],
  [/^DENK$/i, "DENK"],
  [/Forum voor Democratie/i, "FvD"],
  [/^SP$|Socialistische Partij/i, "SP"],
  [/^Volt$/i, "Volt"],
  [/^JA21$/i, "JA21"],
  [/^BBB$/i, "BBB"],
  [/Nieuw Sociaal Contract|^NSC$/i, "NSC"],
  [/^BIJ1$/i, "BIJ1"],
];

function partyCode(name) {
  const n = (name || "").trim();
  for (const [re, code] of PARTY_MATCHERS) if (re.test(n)) return code;
  return n
    .toUpperCase()
    .replace(/[^A-Z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 24) || "UNKNOWN";
}

// 2023/2025: one list (GL/PvdA joint list) under the 2023+ code PRO
function partyCodeFor(election, name) {
  const c = partyCode(name);
  if ((election === "tk2023" || election === "tk2025") && (c === "GL" || c === "PvdA"))
    return "PRO";
  return c;
}

function dHondt(voteList, seats) {
  // voteList: [{code, votes}]
  const alloc = Object.fromEntries(voteList.map((v) => [v.code, 0]));
  for (let s = 0; s < seats; s++) {
    let best = null;
    let bestVal = -1;
    for (const v of voteList) {
      const q = v.votes / (alloc[v.code] + 1);
      if (q > bestVal || (q === bestVal && best && v.votes > best.votes)) {
        best = v;
        bestVal = q;
      }
    }
    if (!best || best.votes <= 0) break;
    alloc[best.code]++;
  }
  return alloc;
}

const rowsOut = [];
const turnoutOut = [];
const prefOut = [];
const checks = {};

const REGIO_NAME = {
  P20: "Groningen", P21: "Friesland", P22: "Drenthe", P23: "Overijssel", P24: "Flevoland",
  P25: "Gelderland", P26: "Utrecht", P27: "Noord-Holland", P28: "Zuid-Holland",
  P29: "Zeeland", P30: "Noord-Brabant", P31: "Limburg",
};

// ---- 2023 and 2025 official uitslag.csv (semicolon) -----------------------------
function parseUitslag(election, date, zipDir, file) {
  const text = fs.readFileSync(`${RAW}/${zipDir}/${file}`, "utf8").replace(/^\uFEFF/, "");
  const lines = text.split(/\r?\n/).filter((l) => l.trim());
  const head = lines[0].split(";");
  const i = (name) => head.indexOf(name);
  const idx = {
    regio: i("Regio"), code: i("RegioCode"), ouder: i("OuderRegioCode"),
    groot: i("GrootOuderRegioCode"), lijstNr: i("LijstNummer"), lijst: i("LijstNaam"),
    kandNr: i("KandidaatNummer"), init: i("KandidaatInitialen"), voor: i("KandidaatVoornaam"),
    tussen: i("KandidaatTussenvoegsel"), achter: i("KandidaatAchternaam"),
    veld: i("VeldType"), waarde: i("Waarde"),
  };
  const agg = { L: {}, P: {}, K: {}, G: {} };
  const meta = { L: {}, P: {}, K: {}, G: {} };
  const sets = { seats: {}, elected: new Set(), candVotes: {}, candName: {}, partyName: {} };
  const gemToProv = {};
  for (let li = 1; li < lines.length; li++) {
    const c = lines[li].split(";");
    const code = c[idx.code];
    const level = code[0];
    const vt = c[idx.veld];
    const val = Number(c[idx.waarde]);
    const regio = c[idx.regio];
    if (level === "G" && c[idx.groot]) {
      const gc = String(Number(code.replace(/^G/, "")));
      gemToProv[gc] = c[idx.groot];
    }
    if (level !== "L" && level !== "P" && level !== "K" && level !== "G") continue;
    const bucket = (agg[level][code] ||= {});
    if (vt === "LijstAantalStemmen") {
      const pc = partyCodeFor(election, c[idx.lijst]);
      bucket[pc] = (bucket[pc] || 0) + (Number.isNaN(val) ? 0 : val);
      sets.partyName[pc] ||= c[idx.lijst];
    } else if (vt === "LijstAantalZetels" && level === "L") {
      sets.seats[partyCodeFor(election, c[idx.lijst])] = val;
    } else if (vt === "Kiesgerechtigden" || vt === "Opkomst" || vt === "AantalGeldigeStemmen") {
      const m = (meta[level][code] ||= {});
      m[vt] = val;
    } else if (vt === "KandidaatAantalStemmen" && level === "L") {
      const key = `${c[idx.lijst]}|${c[idx.kandNr]}`;
      sets.candVotes[key] = val;
      const nm = [c[idx.init], c[idx.voor], c[idx.tussen], c[idx.achter]].filter(Boolean).join(" ").trim();
      sets.candName[`${c[idx.lijst]}|${c[idx.kandNr]}`] = nm;
    } else if (vt === "KandidaatGekozen" && level === "L") {
      sets.elected.add(`${c[idx.lijst]}|${c[idx.kandNr]}`);
    }
  }
  // write national, province, kieskring, municipality rows
  for (const level of ["L", "P", "K", "G"]) {
    for (const [code, parties] of Object.entries(agg[level])) {
      const total = Object.values(parties).reduce((a, b) => a + b, 0);
      if (!total) continue;
      const regio = level === "L" ? "Netherlands" : REGIO_NAME[code] || levelMetaName(regioName(level, code, sets, gemToProv));
      for (const [pc, votes] of Object.entries(parties)) {
        rowsOut.push({
          election, date,
          level: level === "L" ? "national" : level === "P" ? "province" : level === "K" ? "kieskring" : "municipality",
          regio_code: code, regio,
          party_code: pc, party_name: sets.partyName[pc] || pc,
          votes, share_pct: +((votes / total) * 100).toFixed(3),
          seats: level === "L" ? sets.seats[pc] ?? "" : "",
        });
      }
    }
  }
  // turnout rows
  for (const level of ["L", "P"]) {
    for (const [code, m] of Object.entries(meta[level])) {
      if (m.Opkomst === undefined) continue;
      const el = m.Kiesgerechtigden || 0;
      turnoutOut.push({
        election, date, level: level === "L" ? "national" : "province",
        regio_code: code, regio: level === "L" ? "Netherlands" : REGIO_NAME[code] || code,
        electorate: el, valid_votes: m.AantalGeldigeStemmen ?? "",
        turnout_pct: el ? +((m.Opkomst / el) * 100).toFixed(2) : "",
        source: "Kiesraad uitslag.csv (Opkomst/Kiesgerechtigden)",
      });
    }
  }
  // national seats check via D'Hondt
  const national = Object.entries(agg.L["L528"] || agg.L[Object.keys(agg.L)[0]]).map(([code, votes]) => ({ code, votes }));
  const totalVotes = national.reduce((a, b) => a + b.votes, 0);
  const dh = dHondt(national, 150);
  let mismatches = 0;
  for (const [pc, s] of Object.entries(sets.seats)) if ((dh[pc] || 0) !== s) mismatches++;
  const quota = totalVotes / 150;
  // preference-vote guarantee check: elected candidates with >= 25% of quota
  for (const [key, votes] of Object.entries(sets.candVotes)) {
    const [lijst, kandNr] = key.split("|");
    const pc = partyCodeFor(election, lijst);
    prefOut.push({
      election, date, party_code: pc,
      candidate_number: Number(kandNr),
      candidate_name: sets.candName[key],
      elected: sets.elected.has(key) ? 1 : 0,
      votes,
      quota_share_pct: +((votes / quota) * 100).toFixed(2),
    });
  }
  const prefElected = prefOut.filter((r) => r.election === election && r.elected);
  const upsets = prefElected
    .filter((r) => r.candidate_number > (sets.seats[r.party_code] || 0))
    .map((r) => ({ party: r.party_code, candidate: r.candidate_name, list_position: r.candidate_number, party_seats: sets.seats[r.party_code] || 0, quota_share_pct: r.quota_share_pct }));
  checks[election] = {
    preference_upsets: upsets,
    preference_upset_quota_rule_ok: upsets.every((u) => u.quota_share_pct >= 25),
    national_votes: totalVotes,
    quota,
    dhondt_total_seats: Object.values(dh).reduce((a, b) => a + b, 0),
    dhondt_matches_official: mismatches === 0,
    mismatched_parties: mismatches,
    official_seats: sets.seats,
    pref_candidates_elected: prefElected.length,
    pref_elected_min_quota_pct: Math.min(...prefElected.map((r) => r.quota_share_pct)),
    provinces: Object.keys(agg.P).length,
    municipalities: Object.keys(agg.G).length,
  };
  return gemToProv;
}

function regioName(level, code, sets, gemToProv) {
  return code;
}
function levelMetaName(s) {
  return s;
}

const map2025 = parseUitslag("tk2025", "2025-10-29", "tk2025", "TK2025_uitslag.csv");
const map2023 = parseUitslag("tk2023", "2023-11-22", "tk2023", "TK2023_uitslag.csv");

// ---- 2017 / 2021 / PS2023 per-municipality CSVs (GemeenteCode;GemeenteNaam;PartijNaam;AantalStemmen)
const MUNI_PROV = { ...map2023, ...map2025 };

function parseMuniCsv(election, date, file, opts = {}) {
  const text = fs.readFileSync(`${RAW}/${file}`, "utf8").replace(/^\uFEFF/, "");
  const lines = text.split(/\r?\n/).filter((l) => l.trim());
  const aggP = {};
  const aggL = {};
  const names = {};
  let unmatchedProv = 0;
  let matchedProv = 0;
  for (let li = 1; li < lines.length; li++) {
    const c = lines[li].split(";");
    const gCode = String(Number(c[0]));
    const prov = MUNI_PROV[gCode];
    const pc = partyCodeFor(election, c[2]);
    const votes = Number(c[3]) || 0;
    names[pc] ||= c[2];
    aggL[pc] = (aggL[pc] || 0) + votes;
    if (prov) {
      matchedProv += votes;
      (aggP[prov] ||= {})[pc] = (aggP[prov][pc] || 0) + votes;
    } else unmatchedProv += votes;
  }
  const total = Object.values(aggL).reduce((a, b) => a + b, 0);
  for (const [pc, votes] of Object.entries(aggL)) {
    rowsOut.push({
      election, date, level: "national", regio_code: "NL", regio: "Netherlands",
      party_code: pc, party_name: names[pc], votes,
      share_pct: +((votes / total) * 100).toFixed(3), seats: "",
    });
  }
  const parSel = {};
  for (const [prov, parties] of Object.entries(aggP)) {
    const ptotal = Object.values(parties).reduce((a, b) => a + b, 0);
    const seatsForProv = opts.seatsPerProvince ? opts.seatsPerProvince(prov) : 0;
    const alloc = seatsForProv
      ? dHondt(Object.entries(parties).map(([code, votes]) => ({ code, votes })), seatsForProv)
      : {};
    for (const [pc, votes] of Object.entries(parties)) {
      rowsOut.push({
        election, date, level: "province", regio_code: prov, regio: REGIO_NAME[prov] || prov,
        party_code: pc, party_name: names[pc], votes,
        share_pct: +((votes / ptotal) * 100).toFixed(3),
        seats: seatsForProv ? alloc[pc] ?? 0 : "",
      });
      if (seatsForProv) parSel[pc] = (parSel[pc] || 0) + (alloc[pc] || 0);
    }
  }
  checks[election] = {
    national_votes: total,
    parties: Object.keys(aggL).length,
    province_votes_matched_pct: +((matchedProv / (matchedProv + unmatchedProv)) * 100).toFixed(2),
    province_seats: parSel,
  };
}

parseMuniCsv("tk2021", "2021-03-17", "tk2021/TK2021_Stemmen_Per_Lijst_Per_Gemeente.csv");
// Provinciale Staten 2023: official seat counts per province (nl.wikipedia PS2023 results table), total 572
const PS_SEATS = { P20: 43, P21: 43, P22: 43, P23: 47, P24: 41, P25: 55, P26: 49, P27: 55, P28: 55, P29: 39, P30: 55, P31: 47 };
function sumPS() {
  return Object.values(PS_SEATS).reduce((a, b) => a + b, 0);
}
parseMuniCsv("ps2023", "2023-03-15", "ps2023/PS2023_Stemmen_Per_Lijst_Per_Gemeente.csv", {
  seatsPerProvince: (p) => PS_SEATS[p] || 0,
});
checks.ps2023.total_seats = sumPS();

// ---- tk2017: Kiesraad CSV export is incomplete (279 of 380 municipalities), so take
// national result from the nl.wikipedia result table (Kiesraad numbers).
async function parseWikiResult2017() {
  const html = await (await fetch("https://nl.wikipedia.org/wiki/Tweede_Kamerverkiezingen_2017")).text();
  const strip = (s) => s.replace(/<[^>]+>/g, "").replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&#(\d+);/g, (_, d) => String.fromCharCode(+d)).replace(/\s+/g, " ").trim();
  const tables = [...html.matchAll(/<table[^>]*>([\s\S]*?)<\/table>/gi)].map((m) => m[1]);
  for (const t of tables) {
    const trs = [...t.matchAll(/<tr[^>]*>([\s\S]*?)<\/tr>/gi)].map((m) => m[1]);
    const parsed = trs.map((tr) => [...tr.matchAll(/<t[dh][^>]*>([\s\S]*?)<\/t[dh]>/gi)].map((c) => strip(c[1])));
    if (!parsed.some((r) => r.length >= 10 && /^10\./.test((r[5] || "").replace(/\./g, "")) === false && /^\d/.test(r[5] || "") && /^\d+$/.test(r[7] || ""))) continue;
    const rows = parsed.filter((r) => r.length >= 10 && /^\d+$/.test(r[7] || "") && /^\d/.test(r[5] || ""));
    if (rows.length < 10) continue;
    return rows.map((r) => ({ party: r[1], votes: Number(r[5].replace(/\./g, "")), pct: Number(r[6].replace(",", ".")), seats: Number(r[7]) }));
  }
  throw new Error("2017 wiki results table not found");
}
const wiki2017 = await parseWikiResult2017();
let tot17 = wiki2017.reduce((a, b) => a + b.votes, 0);
for (const r of wiki2017) {
  const pc = partyCodeFor("tk2017", r.party);
  rowsOut.push({
    election: "tk2017", date: "2017-03-15", level: "national", regio_code: "NL", regio: "Netherlands",
    party_code: pc, party_name: r.party, votes: r.votes,
    share_pct: +((r.votes / tot17) * 100).toFixed(3), seats: r.seats,
  });
}
checks.tk2017 = { national_votes: tot17, parties: wiki2017.length, source: "nl.wikipedia result table (Kiesraad figures); Kiesraad CSV export incomplete (279/380 municipalities)" };
// 2021 data completeness note (CSV sum vs official Kiesraad valid votes 10,422,852)
const off21 = 10422852;
checks.tk2021.votes_pct_of_official = +((checks.tk2021.national_votes / off21) * 100).toFixed(3);

// turnaround: recompute d'Hondt check for tk2021 against official seats
{
  const nat = rowsOut.filter((r) => r.election === "tk2021" && r.level === "national").map((r) => ({ code: r.party_code, votes: r.votes }));
  const alloc = dHondt(nat, 150);
  const official = { VVD: 34, D66: 24, PVV: 17, CDA: 15, SP: 9, PvdA: 9, GL: 8, FvD: 8, PvdD: 6, CU: 5, SGP: 3, DENK: 3, JA21: 3, Volt: 3, "50PLUS": 1, BIJ1: 1, BBB: 1 };
  let mism = 0;
  for (const [k, v] of Object.entries(official)) if ((alloc[k] || 0) !== v) mism++;
  checks.tk2021.dhondt_matches_official = mism === 0;
  checks.tk2021.official_seats = official;
  // the per-municipality CSV has no seat column: attach the official national seats
  for (const r of rowsOut)
    if (r.election === "tk2021" && r.level === "national") r.seats = official[r.party_code] ?? 0;
}

// turnout constants (Kiesraad, national; from Wikipedia election infoboxes)
const TURNOUT = {
  tk2017: [81.57, "Kiesraad national turnout (via nl.wikipedia election infobox)"],
  tk2021: [78.71, "Kiesraad national turnout (via nl.wikipedia election infobox)"],
};
for (const [election, [pct, source]] of Object.entries(TURNOUT)) {
  const date = election === "tk2017" ? "2017-03-15" : "2021-03-17";
  turnoutOut.push({ election, date, level: "national", regio_code: "NL", regio: "Netherlands", electorate: "", valid_votes: "", turnout_pct: pct, source });
}

// ---- write files ---------------------------------------------------------------
const esc = (v) => {
  const s = String(v ?? "");
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};
rowsOut.sort((a, b) => a.election.localeCompare(b.election) || a.level.localeCompare(b.level) || a.regio_code.localeCompare(b.regio_code) || a.party_code.localeCompare(b.party_code));
fs.writeFileSync(
  `${OUT}/elections.csv`,
  "election,date,level,regio_code,regio,party_code,party_name,votes,share_pct,seats\n" +
    rowsOut.map((r) => [r.election, r.date, r.level, r.regio_code, esc(r.regio), r.party_code, esc(r.party_name), r.votes, r.share_pct, r.seats].join(",")).join("\n") + "\n",
);
fs.writeFileSync(
  `${OUT}/election_turnout.csv`,
  "election,date,level,regio_code,regio,electorate,valid_votes,turnout_pct,source\n" +
    turnoutOut.map((r) => [r.election, r.date, r.level, r.regio_code, esc(r.regio), r.electorate, r.valid_votes, r.turnout_pct, esc(r.source)].join(",")).join("\n") + "\n",
);
prefOut.sort((a, b) => a.election.localeCompare(b.election) || a.party_code.localeCompare(b.party_code) || a.candidate_number - b.candidate_number);
fs.writeFileSync(
  `${OUT}/preference_votes.csv`,
  "election,date,party_code,candidate_number,candidate_name,elected,votes,quota_share_pct\n" +
    prefOut.map((r) => [r.election, r.date, r.party_code, r.candidate_number, esc(r.candidate_name), r.elected, r.votes, r.quota_share_pct].join(",")).join("\n") + "\n",
);
fs.writeFileSync(`${OUT}/elections_check.json`, JSON.stringify(checks, null, 2));

console.log(`elections.csv rows: ${rowsOut.length}`);
console.log(`preference_votes.csv rows: ${prefOut.length}`);
for (const [k, v] of Object.entries(checks)) {
  if (v.dhondt_matches_official !== undefined)
    console.log(`${k}: votes ${v.national_votes}, d'Hondt 150 seats match official: ${v.dhondt_matches_official}, pref candidates elected ${v.pref_candidates_elected}, min quota % ${v.pref_elected_min_quota_pct}`);
  else console.log(`${k}: votes ${v.national_votes}, provinces matched ${v.province_votes_matched_pct}%${v.total_seats ? `, seats total ${v.total_seats}` : ""}`);
}
if (checks.tk2025 && !checks.tk2025.dhondt_matches_official) process.exitCode = 1;
if (checks.tk2023 && !checks.tk2023.dhondt_matches_official) process.exitCode = 1;
