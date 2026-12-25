// Fetch CPB CEP 2026 main economic indicators table (HTML) → raw CSV/JSON.
// Usage: node scripts/nl/fetch_cpb.mjs
import fs from "node:fs";

const URL = "https://www.cpb.nl/en/figure/central-economic-plan-cep-2026-figures";
const RAW = "data/nl/raw/cpb";
fs.mkdirSync(RAW, { recursive: true });

const html = await (await fetch(URL)).text();
const tables = [...html.matchAll(/<table[^>]*class="[^"]*vierjarentabel[^"]*"[^>]*>([\s\S]*?)<\/table>/gi)].map(
  (m) => m[1],
);
if (!tables.length) throw new Error("CPB: no vierjarentabel tables found");

const strip = (s) =>
  s
    .replace(/<[^>]+>/g, " ")
    .replace(/&nbsp;/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/&#(\d+);/g, (_, d) => String.fromCharCode(Number(d)))
    .replace(/\s+/g, " ")
    .trim();

const parseRow = (tr) =>
  [...tr.matchAll(/<t[dh][^>]*>([\s\S]*?)<\/t[dh]>/gi)].map((m) => strip(m[1]));

const rows = [];
let years = null;
for (const t of tables) {
  const caption = /<caption>([\s\S]*?)<\/caption>/i.exec(t);
  const section = caption ? strip(caption[1]) : "";
  for (const tr of t.matchAll(/<tr[^>]*>([\s\S]*?)<\/tr>/gi)) {
    const cells = parseRow(tr[1]);
    if (!cells.length) continue;
    if (/^20\d\d$/.test(cells[1] || "")) {
      years = cells.slice(1);
      continue;
    }
    const vals = cells.slice(1).map((c) => {
      const m = /-?\d+(?:\.\d+)?/.exec(c);
      return m ? Number(m[0]) : null;
    });
    rows.push({ section, indicator: cells[0], values: vals, raw: cells.slice(1) });
  }
}
if (rows.length < 20) throw new Error(`CPB table parse found only ${rows.length} rows`);
if (!years) throw new Error("CPB: header years not found");

const csv = ["section,indicator,years,values,raw"]
  .concat(
    rows.map((r) =>
      [
        `"${r.section.replace(/"/g, '""')}"`,
        `"${r.indicator.replace(/"/g, '""')}"`,
        `"${years.join(" ")}"`,
        r.values.map((v) => (v === null ? "" : v)).join(" "),
        `"${r.raw.join(" / ").replace(/"/g, '""')}"`,
      ].join(","),
    ),
  )
  .join("\n");

fs.writeFileSync(`${RAW}/cep_2026_indicators.csv`, csv + "\n");
fs.writeFileSync(
  `${RAW}/cep_2026_source.json`,
  JSON.stringify({ url: URL, fetched_at: new Date().toISOString(), rows: rows.length, years }, null, 2),
);
console.log(`CPB CEP 2026: ${rows.length} indicators × ${years.length} years (${years.join(", ")})`);

// manifest entries for the CPB raw outputs
import crypto from "node:crypto";
const MANIFEST = "data/nl/manifest.jsonl";
const seen = new Set(
  (fs.existsSync(MANIFEST) ? fs.readFileSync(MANIFEST, "utf8").split("\n") : [])
    .filter(Boolean)
    .map((l) => JSON.parse(l).path),
);
const add = [];
for (const rel of ["raw/cpb/cep_2026_indicators.csv", "raw/cpb/cep_2026_source.json"]) {
  if (seen.has(rel)) continue;
  const body = fs.readFileSync(`data/nl/${rel}`);
  add.push({
    path: rel,
    sha256: crypto.createHash("sha256").update(body).digest("hex"),
    url: URL,
    table: "CPB CEP 2026",
    licence: "CPB publication (cite CPB, Centraal Economisch Plan 2026)",
    rows: rows.length,
    retrieved_at: new Date().toISOString(),
  });
}
if (add.length) fs.appendFileSync(MANIFEST, add.map((m) => JSON.stringify(m)).join("\n") + "\n");
