// Probe the CBS StatLine OData catalog for candidate tables by keyword.
// Usage: node scripts/nl/probe_catalog.mjs "keyword1" "keyword2" ...
const BASE = "https://opendata.cbs.nl/ODataCatalog/Tables";

async function search(q) {
  const url =
    BASE +
    "?$format=json&$select=Identifier,Title,Summary,Period" +
    "&$top=8&$filter=" +
    encodeURIComponent(`substringof('${q}',Title)`);
  const res = await fetch(url);
  if (!res.ok) return [];
  const j = await res.json();
  return j.value || [];
}

const queries = process.argv.slice(2);
for (const q of queries) {
  const rows = await search(q);
  console.log(`\n## ${q} (${rows.length})`);
  for (const r of rows) {
    const period = (r.Period || "").replace(/\s+/g, " ").trim();
    console.log(`- ${r.Identifier} | ${r.Title.trim()} | ${period}`);
  }
}
