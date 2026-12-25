// Inspect CBS table structure: columns and first rows.
// node scripts/nl/inspect_table.mjs <TableId> [rows]
const id = process.argv[2];
const rows = Number(process.argv[3] || 2);
const B = "https://opendata.cbs.nl/ODataApi/OData/" + id;
const props = await fetch(`${B}/DataProperties?$format=json`).then((r) => r.json());
console.log(`\n### ${id}`);
for (const p of props.value || []) {
  console.log(`  ${p.Key} | ${p.Title} | ${p.Type} | ${p.Unit || ""}`);
}
const dims = (props.value || []).filter((p) => p.Type.startsWith("Dimension") || p.Type === "TimeDimension");
for (const d of dims) {
  const j = await fetch(`${B}/${d.Key}?$format=json&$top=5`).then((r) => r.json());
  console.log(
    `  dim ${d.Key}: ` +
      (j.value || [])
        .map((r) => `${r.Key ?? r.ID}=${r.Title ?? r.Description ?? ""}`)
        .slice(0, 5)
        .join(" ; "),
  );
}
const data = await fetch(`${B}/TypedDataSet?$format=json&$top=${rows}`).then((r) => r.json());
for (const r of data.value || []) console.log("  row:", JSON.stringify(r).slice(0, 400));
