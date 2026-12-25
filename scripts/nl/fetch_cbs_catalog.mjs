// Download the full CBS StatLine table catalog once and cache it.
import fs from "node:fs";
const BASE = "https://opendata.cbs.nl/ODataCatalog/Tables";
const out = "data/nl/raw/cbs/_catalog.json";

const first = await fetch(`${BASE}?$format=json&$select=Identifier,Title,ShortTitle,Period,Modified&$top=100`).then(
  (r) => r.json(),
);
const countRes = await fetch(`${BASE}/$count`).then((r) => r.text()).catch(() => "");
let total = parseInt(countRes, 10);
if (!total || Number.isNaN(total)) total = 5000;
const rows = [...(first.value || [])];
for (let skip = 100; skip < total; skip += 1000) {
  const url = `${BASE}?$format=json&$select=Identifier,Title,ShortTitle,Period,Modified&$top=1000&$skip=${skip}`;
  const j = await fetch(url).then((r) => r.json());
  const v = j.value || [];
  if (v.length === 0) break;
  rows.push(...v);
  process.stderr.write(`fetched ${rows.length}/${total}\n`);
}
fs.mkdirSync("data/nl/raw/cbs", { recursive: true });
fs.writeFileSync(out, JSON.stringify(rows));
console.log(`wrote ${rows.length} tables to ${out}`);
