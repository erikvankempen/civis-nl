// Compact table probe: dims (with sample keys) + first N measure columns.
// node scripts/nl/probe_tables.mjs [--cols N] <TableId> ...
const args = process.argv.slice(2);
let cols = 20;
const ids = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--cols") cols = parseInt(args[++i], 10);
  else ids.push(args[i]);
}
const B = "https://opendata.cbs.nl/ODataApi/OData/";
for (const id of ids) {
  const props = await fetch(`${B}${id}/DataProperties?$format=json`).then((r) => r.json());
  const ps = props.value || [];
  const topics = ps.filter((p) => p.Type === "Topic");
  const dims = ps.filter((p) => p.Type !== "Topic" && p.Type !== "TopicGroup" && p.Type !== "TimeDimension" && p.Key !== "ID");
  console.log(`\n### ${id} — ${topics.length} topic cols, dims: ${dims.map((d) => d.Key).join(",") || "none"}`);
  for (const d of dims) {
    const j = await fetch(`${B}${id}/${d.Key}?$format=json&$top=8`).then((r) => r.json());
    console.log(
      `  dim ${d.Key} (${d.Title}): ` +
        (j.value || []).map((r) => `${r.Key}=${(r.Title || "").trim()}`).join(" | "),
    );
  }
  for (const t of topics.slice(0, cols)) {
    console.log(`  col ${t.Key} | ${t.Title} | ${t.Unit || ""}`);
  }
  if (topics.length > cols) console.log(`  ... +${topics.length - cols} more`);
}
