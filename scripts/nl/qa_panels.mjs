// QA report for the CBS/CPB panels → data/nl/panel/qa.json + console summary.
// Usage: node scripts/nl/qa_panels.mjs
import fs from "node:fs";

const panel = "data/nl/panel";
const readCsv = (f) =>
  fs
    .readFileSync(`${panel}/${f}`, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((l) => l.split(","));

const econ = readCsv("econ_monthly.csv");
const eHead = econ[0];
const eRows = econ.slice(1).map((r) => Object.fromEntries(eHead.map((h, i) => [h, r[i]])));

const bySeries = {};
for (const r of eRows) {
  (bySeries[r.series] ||= []).push(r);
}
const econSummary = Object.entries(bySeries)
  .map(([s, rows]) => {
    const monthly = rows.filter((r) => r.freq !== "Y").map((r) => r.date).sort();
    const all = rows.map((r) => r.date).sort();
    return {
      series: s,
      n: rows.length,
      from: all[0],
      to: all[all.length - 1],
      last_high_freq: monthly.length ? monthly[monthly.length - 1] : null,
    };
  })
  .sort((a, b) => a.series.localeCompare(b.series));

const soc = readCsv("social_province_year.csv");
const sHead = soc[0];
const sRows = soc.slice(1).map((r) => Object.fromEntries(sHead.map((h, i) => [h, r[i]])));
const years = [...new Set(sRows.map((r) => Number(r.year)))].sort((a, b) => a - b);
const inds = [...new Set(sRows.map((r) => r.indicator))].sort();

const coverage = {};
for (const ind of inds) {
  const rows = sRows.filter((r) => r.indicator === ind);
  const ys = [...new Set(rows.map((r) => Number(r.year)))].sort((a, b) => a - b);
  const last = ys[ys.length - 1];
  const lastCount = new Set(rows.filter((r) => Number(r.year) === last).map((r) => r.province_code)).size;
  const recent = new Set(rows.filter((r) => Number(r.year) >= 2012).map((r) => r.province_code)).size;
  coverage[ind] = { years: [ys[0], last], last_year: last, regions_last_year: lastCount, regions_2012plus: recent };
}

const lowLast = Object.entries(coverage).filter(([, c]) => c.regions_last_year < 13);
const qa = {
  built_at: new Date().toISOString(),
  econ: {
    rows: econ.length - 1,
    series: econSummary.length,
    series_detail: econSummary,
  },
  social: {
    rows: soc.length - 1,
    indicators: inds.length,
    year_range: [years[0], years[years.length - 1]],
    incomplete_last_year: lowLast.map(([i, c]) => ({ indicator: i, ...c })),
  },
};
fs.writeFileSync(`${panel}/qa.json`, JSON.stringify(qa, null, 2));
console.log(`econ: ${qa.econ.series} series; social: ${qa.social.indicators} indicators (${years[0]}–${years[years.length - 1]})`);
const stale = econSummary.filter((s) => s.last_high_freq && s.last_high_freq < "2026-01-01");
console.log(`econ series with high-freq data older than 2026: ${stale.map((s) => s.series).join(", ") || "none"}`);
console.log(
  `social indicators not covering all 13 regions in ${years[years.length - 1]}: ${lowLast.map(([i, c]) => `${i}(${c.regions_last_year})`).join(", ") || "none"}`,
);
