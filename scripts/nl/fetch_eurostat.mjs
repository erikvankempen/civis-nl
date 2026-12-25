// Fetch Eurostat series (alternative to the unreachable ECB/DNB APIs):
//   irt_lt_mcby_m — EMU convergence criterion: long-term government bond yield, NL, monthly
// Writes data/nl/raw/eurostat/<dataset>.json and a tidy CSV, appends manifest entry.
// Usage: node scripts/nl/fetch_eurostat.mjs
import fs from "node:fs";
import crypto from "node:crypto";

const RAW = "data/nl/raw/eurostat";
const MANIFEST = "data/nl/manifest.jsonl";
fs.mkdirSync(RAW, { recursive: true });

const DATASETS = [
  {
    id: "irt_lt_mcby_m",
    series: "long_term_rate",
    label: "Long-term government bond yield (EMU convergence criterion), NL, monthly",
    params: "geo=NL&sinceTimePeriod=1990-01",
    freq: "M",
  },
];

const seen = new Set(
  (fs.existsSync(MANIFEST) ? fs.readFileSync(MANIFEST, "utf8").split("\n") : [])
    .filter(Boolean)
    .map((l) => JSON.parse(l).path),
);
const add = [];

for (const ds of DATASETS) {
  const url =
    `https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/${ds.id}` +
    `?format=JSON&lang=EN&${ds.params}`;
  const j = await (await fetch(url)).json();
  const timeDim = j.dimension.time.category.index; // {"2024-01":0,...}
  const timeKeys = Object.entries(timeDim).sort((a, b) => a[1] - b[1]).map((e) => e[0]);
  const rows = [];
  for (const [idxStr, val] of Object.entries(j.value || {})) {
    const idx = Number(idxStr);
    const t = timeKeys[idx % timeKeys.length];
    if (val === null || val === undefined) continue;
    rows.push({ period: t, value: val });
  }
  rows.sort((a, b) => a.period.localeCompare(b.period));
  const rawPath = `raw/eurostat/${ds.id}.json`;
  const rawBody = JSON.stringify({ dataset: ds, url, fetched_at: new Date().toISOString(), rows });
  fs.writeFileSync(`data/nl/${rawPath}`, rawBody);
  if (!seen.has(rawPath)) {
    add.push({
      path: rawPath,
      sha256: crypto.createHash("sha256").update(rawBody).digest("hex"),
      url: "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/" + ds.id,
      table: "Eurostat " + ds.id,
      licence: "Eurostat open data (CC BY 4.0)",
      rows: rows.length,
      retrieved_at: new Date().toISOString(),
    });
  }
  fs.writeFileSync(
    `${RAW}/${ds.id}.csv`,
    "date,series,value\n" +
      rows.map((r) => `${r.period.length === 7 ? r.period + "-01" : r.period},${ds.series},${r.value}`).join("\n") + "\n",
  );
  console.log(`${ds.id}: ${rows.length} rows (${rows[0]?.period} → ${rows[rows.length - 1]?.period})`);
}

if (add.length) fs.appendFileSync(MANIFEST, add.map((m) => JSON.stringify(m)).join("\n") + "\n");
