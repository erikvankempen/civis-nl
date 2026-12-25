// Build tidy panels from data/nl/raw/cbs/*.json:
//   panel/econ_monthly.csv            national economic series: date,freq,series,value
//   panel/social_province_year.csv    annual provincial indicators: year,province_code,province,indicator,value
//   panel/social_province_highfreq.csv monthly/quarterly provincial indicators: date,freq,province_code,province,indicator,value
// Usage: node scripts/nl/build_panels.mjs
import fs from "node:fs";
import path from "node:path";
import { ECON, REGIONAL, REGIONAL_EXTRA, PROVINCES } from "./cbs_config.mjs";

const RAW = "data/nl/raw/cbs";
const OUT = "data/nl/panel";
fs.mkdirSync(OUT, { recursive: true });

const REGION_NAME = Object.fromEntries(PROVINCES);

function parsePeriod(p) {
  let m = /^(\d{4})JJ00$/.exec(p);
  if (m) return { date: `${m[1]}-01-01`, freq: "Y", year: Number(m[1]) };
  m = /^(\d{4})KW0?(\d)$/.exec(p);
  if (m) {
    const q = Number(m[2]);
    const month = String((q - 1) * 3 + 1).padStart(2, "0");
    return { date: `${m[1]}-${month}-01`, freq: "Q", year: Number(m[1]) };
  }
  m = /^(\d{4})MM(\d{2})$/.exec(p);
  if (m) return { date: `${m[1]}-${m[2]}-01`, freq: "M", year: Number(m[1]) };
  return null;
}

function csvEscape(v) {
  const s = String(v ?? "");
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

// unit metadata per table
function unitsFor(table) {
  const metaPath = `${RAW}/meta/${table}.json`;
  if (!fs.existsSync(metaPath)) return {};
  const meta = JSON.parse(fs.readFileSync(metaPath, "utf8"));
  const u = {};
  for (const p of meta.properties || []) if (p.Type === "Topic") u[p.Key] = (p.Unit || "").trim();
  return u;
}

// ---- economic panel -------------------------------------------------------------
const econ = [];
const econSeries = new Set();
let skippedPeriods = 0;

function addEconRows(rows, columns, units) {
  for (const r of rows) {
    const per = parsePeriod(r.Perioden);
    if (!per) {
      skippedPeriods++;
      continue;
    }
    for (const [col, series] of Object.entries(columns)) {
      const v = r[col];
      if (v === null || v === undefined) continue;
      econ.push({ date: per.date, freq: per.freq, series, value: v, unit: units[col] || "" });
      econSeries.add(series);
    }
  }
}

for (const entry of ECON) {
  const units = unitsFor(entry.table);
  const files = fs
    .readdirSync(RAW)
    .filter((f) => f.startsWith(`${entry.table}__${entry.name}__`) && f.endsWith(".json"));
  if (!files.length) throw new Error(`missing raw slice for ${entry.table}/${entry.name}`);
  for (const f of files.sort()) {
    const slice = JSON.parse(fs.readFileSync(path.join(RAW, f), "utf8"));
    addEconRows(slice.rows, slice.columns, units);
  }
}

// Eurostat series (raw/eurostat/*.json)
if (fs.existsSync("data/nl/raw/eurostat")) {
  for (const f of fs.readdirSync("data/nl/raw/eurostat").filter((x) => x.endsWith(".json"))) {
    const j = JSON.parse(fs.readFileSync(path.join("data/nl/raw/eurostat", f), "utf8"));
    for (const r of j.rows) {
      const date = r.period.length === 7 ? `${r.period}-01` : r.period;
      econ.push({ date, freq: j.dataset.freq, series: j.dataset.series, value: r.value, unit: "percent" });
      econSeries.add(j.dataset.series);
    }
  }
}

// dedupe on (series, date), preferring non-zero-frequency duplicates deterministically
const econKey = new Map();
for (const row of econ) econKey.set(`${row.series}|${row.date}|${row.freq}`, row);
const econRows = [...econKey.values()].sort(
  (a, b) => a.series.localeCompare(b.series) || a.date.localeCompare(b.date),
);
fs.writeFileSync(
  `${OUT}/econ_monthly.csv`,
  "date,freq,series,unit,value\n" +
    econRows
      .map((r) => [r.date, r.freq, csvEscape(r.series), csvEscape(r.unit), r.value].join(","))
      .join("\n") +
    "\n",
);

// ---- provincial panels ----------------------------------------------------------
const yearRows = [];
const highRows = [];
const socialIndicators = new Set();

function addRegionalSlice(slice) {
  const units = unitsFor(slice.table);
  const cols = slice.columns;
  const seen = new Set();
  for (const r of slice.rows) {
    const code = (r.RegioS || "").trim();
    const prov = REGION_NAME[code];
    if (!prov) continue;
    const per = parsePeriod(r.Perioden);
    if (!per) {
      skippedPeriods++;
      continue;
    }
    for (const [col, indicator] of Object.entries(cols)) {
      const v = r[col];
      if (v === null || v === undefined) continue;
      const key = `${per.freq}|${per.date}|${code}|${indicator}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const unit = units[col] || "";
      socialIndicators.add(indicator);
      if (per.freq === "Y") {
        yearRows.push({ year: per.year, code, prov, indicator, value: v, unit });
      } else {
        highRows.push({ date: per.date, freq: per.freq, code, prov, indicator, value: v, unit });
      }
    }
  }
}

addRegionalSlice(JSON.parse(fs.readFileSync(`${RAW}/${REGIONAL.table}__regional_core.json`, "utf8")));
for (const extra of REGIONAL_EXTRA) {
  const f = `${RAW}/${extra.table}__${extra.name}.json`;
  if (!fs.existsSync(f)) throw new Error(`missing regional raw slice ${f}`);
  addRegionalSlice(JSON.parse(fs.readFileSync(f, "utf8")));
}

yearRows.sort(
  (a, b) =>
    a.year - b.year || a.code.localeCompare(b.code) || a.indicator.localeCompare(b.indicator),
);
highRows.sort(
  (a, b) =>
    a.date.localeCompare(b.date) ||
    a.code.localeCompare(b.code) ||
    a.indicator.localeCompare(b.indicator),
);

fs.writeFileSync(
  `${OUT}/social_province_year.csv`,
  "year,province_code,province,indicator,unit,value\n" +
    yearRows
      .map((r) => [r.year, r.code, csvEscape(r.prov), r.indicator, csvEscape(r.unit), r.value].join(","))
      .join("\n") +
    "\n",
);
fs.writeFileSync(
  `${OUT}/social_province_highfreq.csv`,
  "date,freq,province_code,province,indicator,unit,value\n" +
    highRows
      .map((r) =>
        [r.date, r.freq, r.code, csvEscape(r.prov), r.indicator, csvEscape(r.unit), r.value].join(","),
      )
      .join("\n") +
    "\n",
);

// ---- summary & gate checks ------------------------------------------------------
const econDates = econRows.map((r) => r.date).sort();
const summary = {
  built_at: new Date().toISOString(),
  econ: {
    rows: econRows.length,
    series: econSeries.size,
    from: econDates[0],
    to: econDates[econDates.length - 1],
    series_list: [...econSeries].sort(),
  },
  social_year: {
    rows: yearRows.length,
    indicators: socialIndicators.size,
    years: [Math.min(...yearRows.map((r) => r.year)), Math.max(...yearRows.map((r) => r.year))],
    indicator_list: [...socialIndicators].sort(),
  },
  social_highfreq: {
    rows: highRows.length,
    series: new Set(highRows.map((r) => `${r.indicator}|${r.code}`)).size,
  },
  skipped_periods: skippedPeriods,
};
fs.writeFileSync(`${OUT}/summary.json`, JSON.stringify(summary, null, 2));

console.log(
  `econ_monthly.csv: ${summary.econ.rows} rows, ${summary.econ.series} series, ` +
    `${summary.econ.from} → ${summary.econ.to}`,
);
console.log(
  `social_province_year.csv: ${summary.social_year.rows} rows, ${summary.social_year.indicators} indicators, ` +
    `${summary.social_year.years[0]}–${summary.social_year.years[1]}`,
);
console.log(`social_province_highfreq.csv: ${summary.social_highfreq.rows} rows, ${summary.social_highfreq.series} region-series`);
if (skippedPeriods) console.log(`skipped unparseable periods: ${skippedPeriods}`);
if (summary.econ.series < 30) throw new Error(`econ gate failed: ${summary.econ.series} series (<30)`);
if (summary.social_year.indicators < 30)
  throw new Error(`social gate failed: ${summary.social_year.indicators} indicators (<30)`);
