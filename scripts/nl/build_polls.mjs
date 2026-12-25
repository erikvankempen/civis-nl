// Assemble Dutch poll history into data/nl/panel/polls.csv and poll_errors.json.
// Sources: (1) louwerse/peilingwijzer sourcedata.RData → raw CSV (2012–2017, six pollsters);
//          (2) nl.wikipedia "Tweede Kamerverkiezingen <year>/Peilingen" seat tables (2017–2025);
//          (3) peilingwijzer.tomlouwerse.nl source_data page today (Ipsos I&O, Verian; 2025–2026).
// Usage: node scripts/nl/build_polls.mjs
import fs from "node:fs";

const OUT = "data/nl/panel";
const rows = []; // {poll_id,date,pollster,kind,source,party,seats,pct}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const PARTY_MAP = {
  VVD: "VVD", PVV: "PVV", CDA: "CDA", D66: "D66", SP: "SP", CU: "CU", PvdA: "PvdA", GL: "GL",
  PvdD: "PvdD", SGP: "SGP", DENK: "DENK", Denk: "DENK", FvD: "FvD", FVD: "FvD", Volt: "Volt",
  JA21: "JA21", BBB: "BBB", NSC: "NSC", "50+": "50PLUS", "50PLUS": "50PLUS", VNL: "VNL",
  PPNL: "PPNL", BIJ1: "BIJ1", "GL-PvdA": "PRO", "GL/PvdA": "PRO", "GroenLinks-PvdA": "PRO", PRO: "PRO", "Progressief Nederland": "PRO",
  "PvdA/GL": "PRO", "PvdA-GL": "PRO",
};
const normParty = (t) => PARTY_MAP[(t || "").replace(/\[.*?\]/g, "").trim()] || null;

const MONTHS = { jan: 1, feb: 2, mrt: 3, maa: 3, mar: 3, apr: 4, mei: 5, jun: 6, jul: 7, aug: 8, sep: 9, okt: 10, nov: 11, dec: 12 };
function parseDutchDate(s) {
  if (!s) return null;
  const t = s.replace(/\[.*?\]/g, "").trim().toLowerCase();
  let m = /(\d{1,2})?\s*(?:-|–)?\s*(\d{1,2})?\s+([a-z]+)\.?\s+(\d{4})/.exec(t);
  if (!m) {
    m = /(\d{4})-(\d{2})-(\d{2})/.exec(t);
    if (m) return `${m[1]}-${m[2]}-${m[3]}`;
    return null;
  }
  const day = Number(m[2] || m[1]);
  const mon = MONTHS[m[3].slice(0, 3)];
  if (!day || !mon) return null;
  return `${m[4]}-${String(mon).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

// ---- 1. Louwerse historical polls (2012–2017) -----------------------------------
{
  const text = fs.readFileSync("data/nl/raw/louwerse/polls_history_2012_2017.csv", "utf8");
  const lines = text.split(/\r?\n/).filter(Boolean);
  const head = lines[0].split(",");
  const idx = Object.fromEntries(head.map((h, i) => [h, i]));
  const byPoll = new Map();
  for (let i = 1; i < lines.length; i++) {
    const c = lines[i].split(",");
    const party = normParty(c[idx.party]);
    if (!party) continue;
    const date = c[idx.date];
    const pollster = c[idx.pollster];
    const key = `${date}|${pollster}`;
    if (!byPoll.has(key)) byPoll.set(key, { date, pollster, parties: [] });
    const seats = Number(c[idx.seats]);
    const pct = Number(c[idx.percentage]);
    byPoll.get(key).parties.push({ party, seats: Number.isFinite(seats) ? seats : "", pct: Number.isFinite(pct) ? pct : "" });
  }
  let n = 0;
  for (const [key, p] of [...byPoll.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    const id = `louwerse-${n++}`;
    for (const x of p.parties) {
      rows.push({ poll_id: id, date: p.date, pollster: p.pollster, kind: "poll", source: "louwerse-peilingwijzer-rdata", party: x.party, seats: x.seats, pct: x.pct });
    }
  }
  console.log(`louwerse: ${n} polls`);
}

// ---- 2. Wikipedia Peilingen pages -----------------------------------------------
function parseHtmlTables(html) {
  const tables = [...html.matchAll(/<table[^>]*>([\s\S]*?)<\/table>/gi)].map((m) => m[1]);
  return tables.map((t) => {
    const trs = [...t.matchAll(/<tr[^>]*>([\s\S]*?)<\/tr>/gi)].map((m) => m[1]);
    const grid = [];
    const carries = new Map(); // col -> {text, remaining}
    for (const tr of trs) {
      const cells = [...tr.matchAll(/<t[dh]([^>]*)>([\s\S]*?)<\/t[dh]>/gi)].map((m) => {
        const attrs = m[1];
        const cs = /colspan="?(\d+)/i.exec(attrs);
        const rs = /rowspan="?(\d+)/i.exec(attrs);
        const text = m[2]
          .replace(/<sup[\s\S]*?<\/sup>/gi, "")
          .replace(/<[^>]+>/g, "")
          .replace(/&nbsp;/g, " ")
          .replace(/&amp;/g, "&")
          .replace(/&#(\d+);/g, (_, d) => String.fromCharCode(+d))
          .replace(/\s+/g, " ")
          .trim();
        return { text, colspan: cs ? Number(cs[1]) : 1, rowspan: rs ? Number(rs[1]) : 1 };
      });
      const row = [];
      const spans = []; // indices covered by colspan>1 in this row
      let col = 0;
      const putCarry = () => {
        while (carries.has(col)) {
          const c = carries.get(col);
          row[col] = c.text;
          if (c.remaining <= 1) carries.delete(col);
          else c.remaining--;
          col++;
        }
      };
      for (const cell of cells) {
        while (row[col] !== undefined || carries.has(col)) {
          if (carries.has(col)) putCarry();
          else col++;
        }
        for (let k = 0; k < cell.colspan; k++) {
          row[col + k] = cell.text;
          if (cell.colspan > 1) spans.push(col + k);
          if (cell.rowspan > 1) carries.set(col + k, { text: cell.text, remaining: cell.rowspan });
        }
        col += cell.colspan;
      }
      grid.push({ cells: row, spans });
    }
    return grid;
  });
}

async function wikiPolls(year) {
  const url = `https://nl.wikipedia.org/wiki/Tweede_Kamerverkiezingen_${year}/Peilingen`;
  const html = await (await fetch(url)).text();
  const tables = parseHtmlTables(html);
  let count = 0;
  let tIdx = 0;
  for (const grid of tables) {
    // find header row containing a date column
    const hIdx = grid.findIndex((r) => r.cells.some((c) => /^(datum|peiling.?s?organisatie|peilingorganisatie)$/i.test(c || "")));
    if (hIdx < 0) continue;
    const hdr = grid[hIdx].cells;
    const dateCol = hdr.findIndex((c) => /^datum$/i.test(c || ""));
    const pollCol = hdr.findIndex((c) => /organisatie/i.test(c || ""));
    const partyCols = hdr.map((c, i) => ({ i, code: normParty(c) })).filter((p) => p.code && p.i !== dateCol && p.i !== pollCol);
    if (partyCols.length < 5 || dateCol < 0) continue;
    tIdx++;
    for (let r = hIdx + 1; r < grid.length; r++) {
      const { cells, spans } = grid[r];
      const date = parseDutchDate(cells[dateCol]);
      if (!date) continue;
      const pollsterRaw = pollCol >= 0 ? (cells[pollCol] || "").replace(/\[.*?\]/g, "").trim() : "Peil.nl (weekly)";
      const pollster = pollsterRaw || "Peil.nl (weekly)";
      let kind = "poll";
      if (/uitslag|kiesraad|verkiezingen|resultaat/i.test(pollster)) kind = "result";
      else if (/exitpoll/i.test(pollster)) kind = "exitpoll";
      else if (/prognose|tweede prognose/i.test(pollster)) kind = "prognosis";
      let pollId = `wiki${year}-${count}`;
      const entries = [];
      for (const pc of partyCols) {
        const v = cells[pc.i];
        if (v === undefined || v === "" || v === "-" || v === "–") continue;
        const num = Number(String(v).replace(",", "."));
        if (!Number.isFinite(num)) continue;
        entries.push({ party: pc.code, val: num, spanned: spans.includes(pc.i) });
      }
      // merge a colspan=2 cell across PvdA+GL into PRO
      const merged = entries.filter((e) => e.spanned && (e.party === "PvdA" || e.party === "GL"));
      const mergedVal = merged.length ? merged[0].val : null;
      const kept = entries.filter((e) => !(merged.length && (e.party === "PvdA" || e.party === "GL")));
      if (mergedVal !== null) kept.push({ party: "PRO", val: mergedVal });
      if (kept.length < 3) continue;
      for (const e of kept) {
        rows.push({ poll_id: pollId, date, pollster, kind, source: `nl.wikipedia-${year}`, party: e.party, seats: e.val, pct: "" });
      }
      count++;
    }
  }
  console.log(`wiki ${year}: ${count} polls (${tIdx} tables)`);
}

for (const y of [2017, 2021, 2023, 2025]) {
  await wikiPolls(y);
  await sleep(500);
}

// ---- 3. Peilingwijzer current source data (Ipsos I&O, Verian) ----------------------
{
  const html = await (await fetch("https://peilingwijzer.tomlouwerse.nl/en/source_data.html")).text();
  const blocks = [...html.matchAll(/<script type="application\/json"[^>]*>(\{[\s\S]*?\})<\/script>/g)].map((m) => JSON.parse(m[1]));
  const zetels = blocks.find((b) => JSON.stringify(b).includes('"Bureau"'));
  const data = zetels?.x?.tag?.attribs?.data;
  if (!data) throw new Error("peilingwijzer: reactable data not found");
  const n = data.Bureau.length;
  const partyCols = Object.keys(data).filter(
    (k) => !["Bureau", "Publicatiedatum", "Start veldwerk", "Eind veldwerk", "Link", "Opmerking"].includes(k),
  );
  let c = 0;
  for (let i = 0; i < n; i++) {
    const date = parseDutchDate(String(data.Publicatiedatum[i]));
    if (!date) continue;
    const id = `pw-${c++}`;
    for (const pc of partyCols) {
      const code = normParty(pc);
      if (!code) continue;
      const v = Number(String(data[pc][i]).replace(",", "."));
      if (!Number.isFinite(v)) continue;
      rows.push({
        poll_id: id, date, pollster: String(data.Bureau[i]), kind: "poll",
        source: "peilingwijzer-source-data", party: code, seats: v, pct: "",
      });
    }
  }
  console.log(`peilingwijzer current: ${c} polls`);
}

// ---- pollster normalisation + dedupe across overlapping sources --------------------
const POLLSTER_ALIAS = [
  [/^peil(\.nl)?$/i, "Peil.nl"],
  [/^eenvandaag$/i, "EenVandaag"],
  [/^kantar public \/ tns nipo$/i, "Kantar Public / TNS NIPO"],
  [/^tns nipo$/i, "TNS NIPO"],
  [/^ipsos( i&o)?$/i, "Ipsos"],
  [/^i&o research$/i, "I&O Research"],
  [/^verian\/1v$/i, "Verian"],
  [/^de stemming$/i, "De Stemming"],
  [/^barometer$/i, "Barometer"],
  [/^liss$/i, "LISS"],
];
function normPollster(p) {
  for (const [re, name] of POLLSTER_ALIAS) if (re.test(p)) return name;
  return p;
}
{
  const seen = new Set();
  for (let i = rows.length - 1; i >= 0; i--) {
    const r = rows[i];
    r.pollster = normPollster(r.pollster);
    if (r.kind !== "poll") continue;
    const key = `${r.date}|${r.pollster}|${r.party}|${r.seats}`;
    if (seen.has(key)) rows.splice(i, 1);
    else seen.add(key);
  }
}

// ---- write polls.csv --------------------------------------------------------------
const esc = (v) => {
  const s = String(v ?? "");
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};
rows.sort((a, b) => a.date.localeCompare(b.date) || a.poll_id.localeCompare(b.poll_id) || a.party.localeCompare(b.party));
fs.writeFileSync(
  `${OUT}/polls.csv`,
  "poll_id,date,pollster,kind,source,party,seats,pct\n" +
    rows.map((r) => [r.poll_id, r.date, esc(r.pollster), r.kind, r.source, r.party, r.seats, r.pct].join(",")).join("\n") + "\n",
);

// ---- poll error model -------------------------------------------------------------
const elections = [
  { id: "tk2017", date: "2017-03-15" },
  { id: "tk2021", date: "2021-03-17" },
  { id: "tk2023", date: "2023-11-22" },
  { id: "tk2025", date: "2025-10-29" },
];
const results = {};
{
  const text = fs.readFileSync(`${OUT}/elections.csv`, "utf8");
  const lines = text.split("\n");
  const head = lines[0].split(",");
  const ri = Object.fromEntries(head.map((h, i) => [h, i]));
  const parseCsvLine = (l) => {
    const out = [];
    let cur = "";
    let q = false;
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
    return out;
  };
  for (let i = 1; i < lines.length; i++) {
    if (!lines[i].trim()) continue;
    const c = parseCsvLine(lines[i]);
    if (c[ri.level] !== "national") continue;
    const e = c[ri.election];
    results[e] ||= {};
    const seats = Number(c[ri.seats]);
    const votes = Number(c[ri.votes]);
    results[e][c[ri.party_code]] = { seats: Number.isFinite(seats) ? seats : null, votes };
  }
}

const polls = new Map();
for (const r of rows) {
  if (!polls.has(r.poll_id)) polls.set(r.poll_id, { id: r.poll_id, date: r.date, pollster: r.pollster, kind: r.kind, source: r.source, parties: {} });
  const p = polls.get(r.poll_id);
  if (r.seats !== "") p.parties[r.party] = Number(r.seats);
}

const pollErrors = { generated_at: new Date().toISOString(), elections: {} };
for (const el of elections) {
  const res = results[el.id] || {};
  const cutoff = new Date(Date.parse(el.date) - 21 * 86400000).toISOString().slice(0, 10);
  const recent = [...polls.values()].filter((p) => p.kind === "poll" && p.date <= el.date && p.date >= cutoff && p.source !== "louwerse-peilingwijzer-rdata");
  const perPoll = [];
  const house = {};
  for (const p of recent) {
    const errs = [];
    for (const [party, seats] of Object.entries(p.parties)) {
      const actual = res[party]?.seats;
      if (actual === null || actual === undefined) continue;
      const err = seats - actual;
      errs.push(err);
      (house[p.pollster] ||= []).push(err);
    }
    if (errs.length >= 3) perPoll.push({ date: p.date, pollster: p.pollster, mae: +(errs.reduce((a, b) => a + Math.abs(b), 0) / errs.length).toFixed(2), n: errs.length });
  }
  const mae = perPoll.length ? +(perPoll.reduce((a, b) => a + b.mae, 0) / perPoll.length).toFixed(2) : null;
  const houseEffects = Object.fromEntries(
    Object.entries(house).map(([k, v]) => [k, { mean_bias: +(v.reduce((a, b) => a + b, 0) / v.length).toFixed(2), mae: +(v.reduce((a, b) => a + Math.abs(b), 0) / v.length).toFixed(2), n: v.length }]),
  );
  pollErrors.elections[el.id] = { date: el.date, window_days: 21, polls: perPoll.length, mae_by_poll: mae, house_effects: houseEffects, per_poll: perPoll.slice(-8) };
}

const totalPolls = [...polls.values()].filter((p) => p.kind === "poll").length;
pollErrors.total_polls = totalPolls;
pollErrors.polls_by_source = {};
for (const p of polls.values()) if (p.kind === "poll") pollErrors.polls_by_source[p.source] = (pollErrors.polls_by_source[p.source] || 0) + 1;
fs.writeFileSync(`${OUT}/poll_errors.json`, JSON.stringify(pollErrors, null, 2));
console.log(`polls.csv: ${rows.length} rows, ${totalPolls} polls`);
for (const [k, v] of Object.entries(pollErrors.elections))
  console.log(`${k}: polls in 21d window ${v.polls}, MAE ${v.mae_by_poll}, pollsters ${Object.keys(v.house_effects).join(", ") || "–"}`);
if (totalPolls < 120) throw new Error(`poll gate failed: ${totalPolls} polls (<120)`);
