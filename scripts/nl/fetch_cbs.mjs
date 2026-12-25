// Fetch the CBS StatLine slices defined in cbs_config.mjs into data/nl/raw/cbs/
// and append sha256-manifest entries.
// Usage: node scripts/nl/fetch_cbs.mjs [--only <table>]
import fs from "node:fs";
import crypto from "node:crypto";
import {
  ECON,
  REGIONAL,
  REGIONAL_EXTRA,
  PROVINCES,
} from "./cbs_config.mjs";

const BASE = "https://opendata.cbs.nl/ODataApi/OData/";
const RAW = "data/nl/raw/cbs";
const MANIFEST = "data/nl/manifest.jsonl";
const LICENCE = "CC-BY-4.0 (CBS StatLine open data)";

const only = (() => {
  const i = process.argv.indexOf("--only");
  return i >= 0 ? process.argv[i + 1] : null;
})();

fs.mkdirSync(`${RAW}/meta`, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function getJson(url, tries = 4) {
  for (let a = 0; a < tries; a++) {
    try {
      const res = await fetch(url);
      if (res.ok) return res.json();
      if (res.status === 404) throw new Error(`404 ${url}`);
      process.stderr.write(`HTTP ${res.status} (${a + 1}/${tries}) ${url}\n`);
    } catch (e) {
      if (a === tries - 1) throw e;
      process.stderr.write(`retry: ${e.message}\n`);
    }
    await sleep(1500 * (a + 1));
  }
  throw new Error(`failed ${url}`);
}

async function dimensionKey(table, dim, title) {
  const url =
    `${BASE}${table}/${dim}?$format=json&$filter=` +
    encodeURIComponent(`Title eq '${title.replace(/'/g, "''")}'`);
  const j = await getJson(url);
  const v = j.value || [];
  if (!v.length) throw new Error(`dimension ${table}.${dim}: no value titled '${title}'`);
  return v[0].Key;
}

async function tableMeta(table) {
  const path = `${RAW}/meta/${table}.json`;
  if (fs.existsSync(path)) return JSON.parse(fs.readFileSync(path, "utf8"));
  const props = await getJson(`${BASE}${table}/DataProperties?$format=json`);
  const info = await getJson(`${BASE}${table}/TableInfos?$format=json`);
  const meta = {
    table,
    url: `https://opendata.cbs.nl/ODataApi/OData/${table}`,
    fetched_at: new Date().toISOString(),
    title: info.value?.[0]?.Title?.trim(),
    period: info.value?.[0]?.Period?.trim(),
    properties: props.value,
  };
  fs.writeFileSync(path, JSON.stringify(meta, null, 1));
  return meta;
}

async function fetchAll(table, { select, filter, filterCols }) {
  const rows = [];
  const page = 1000;
  for (let skip = 0; ; skip += page) {
    const selectList = ["Perioden", ...(filterCols || []), ...select]
      .map((c) => encodeURIComponent(c))
      .join(",");
    let url = `${BASE}${table}/TypedDataSet?$format=json&$top=${page}&$select=${selectList}`;
    if (skip > 0) url += `&$skip=${skip}`;
    if (filter) url += `&$filter=${encodeURIComponent(filter)}`;
    let j;
    try {
      j = await getJson(url);
    } catch (e) {
      if (skip > 0) break; // CBS returns 500 past the end of a filtered result set
      throw e;
    }
    const v = j.value || [];
    rows.push(...v);
    if (v.length < page) break;
    await sleep(80);
  }
  return rows;
}

const manifestSeen = new Set();
if (fs.existsSync(MANIFEST)) {
  for (const line of fs.readFileSync(MANIFEST, "utf8").split("\n")) {
    if (!line.trim()) continue;
    try {
      manifestSeen.add(JSON.parse(line).path);
    } catch {}
  }
}
const manifest = [];

function writeSlice(file, obj) {
  const body = JSON.stringify(obj);
  fs.writeFileSync(file, body);
  const rel = file.replace(/^data\/nl\//, "");
  const sha256 = crypto.createHash("sha256").update(body).digest("hex");
  if (!manifestSeen.has(rel)) {
    manifest.push({
      path: rel,
      sha256,
      url: obj.url,
      table: obj.table,
      licence: LICENCE,
      rows: obj.rows.length,
      retrieved_at: new Date().toISOString(),
    });
    manifestSeen.add(rel);
  } else {
    // keep existing manifest entry; still rewrite file (contents stable if data unchanged)
  }
}

// ---- national economic slices -------------------------------------------------
for (const entry of ECON) {
  if (only && entry.table !== only) continue;
  const meta = await tableMeta(entry.table);
  const slices = entry.slices || [{ dims: entry.dims || {}, prefix: "" }];
  let si = 0;
  for (const slice of slices) {
    const filterParts = [];
    const dimKeys = {};
    for (const [dim, title] of Object.entries(slice.dims || {})) {
      const key = await dimensionKey(entry.table, dim, title);
      dimKeys[dim] = key;
      filterParts.push(`${dim} eq '${key.replace(/'/g, "''")}'`);
    }
    const cols = Object.keys(entry.columns).filter((c) => !slice.only || slice.only.includes(c));
    const rows = await fetchAll(entry.table, {
      select: cols,
      filter: filterParts.join(" and "),
      filterCols: Object.keys(slice.dims || {}),
    });
    const file = `${RAW}/${entry.table}__${entry.name}__${si}.json`;
    writeSlice(file, {
      table: entry.table,
      name: entry.name,
      title: meta.title,
      url: meta.url + " (slice " + si + ")",
      slice,
      columns: Object.fromEntries(cols.map((c) => [c, (slice.prefix || "") + entry.columns[c]])),
      rows,
    });
    process.stderr.write(`${file}: ${rows.length} rows\n`);
    si++;
    await sleep(80);
  }
}

// ---- regional panels ----------------------------------------------------------
async function regionalKeys(table) {
  const keys = [];
  for (const [code] of PROVINCES) {
    const j = await getJson(
      `${BASE}${table}/RegioS?$format=json&$filter=${encodeURIComponent(`Key eq '${code}'`)}`,
    );
    let k = j.value?.[0]?.Key;
    if (!k) {
      // padded keys: list and match trimmed
      const all = await getJson(`${BASE}${table}/RegioS?$format=json`);
      const hit = (all.value || []).find((r) => (r.Key || "").trim() === code);
      if (!hit) throw new Error(`${table}: region ${code} not found`);
      k = hit.Key;
    }
    keys.push(k);
  }
  return keys;
}

async function fetchRegional(table, name, columns, dims = {}) {
  if (only && table !== only) return;
  const meta = await tableMeta(table);
  const rk = await regionalKeys(table);
  const extraFilter = [];
  for (const [dim, title] of Object.entries(dims)) {
    const key = await dimensionKey(table, dim, title);
    extraFilter.push(`${dim} eq '${key.replace(/'/g, "''")}'`);
  }
  const rows = [];
  // One region per request: CBS ignores $skip on some filtered regional queries and
  // multiple "or" region filters silently return a subset.
  for (const k of rk) {
    const filter = [`RegioS eq '${k.replace(/'/g, "''")}'`, ...extraFilter].join(" and ");
    const got = await fetchAll(table, {
      select: Object.keys(columns),
      filter,
      filterCols: ["RegioS", ...Object.keys(dims)],
    });
    rows.push(...got);
  }
  const file = `${RAW}/${table}__${name}.json`;
  writeSlice(file, {
    table,
    name,
    title: meta.title,
    url: meta.url,
    columns,
    regional: true,
    rows,
  });
  process.stderr.write(`${file}: ${rows.length} rows\n`);
  await sleep(80);
}

await fetchRegional(REGIONAL.table, "regional_core", REGIONAL.indicators);
for (const extra of REGIONAL_EXTRA) {
  await fetchRegional(extra.table, extra.name, extra.columns, extra.dims || {});
}

if (manifest.length) {
  fs.appendFileSync(
    MANIFEST,
    manifest.map((m) => JSON.stringify(m)).join("\n") + "\n",
  );
}
console.log(`done: ${manifest.length} new manifest entries`);
