// Local search over the cached CBS catalog: node scripts/nl/search_catalog.mjs "regex" [--top N]
import fs from "node:fs";
const cat = JSON.parse(fs.readFileSync("data/nl/raw/cbs/_catalog.json", "utf8"));
const args = process.argv.slice(2);
let top = 12;
const q = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--top") top = parseInt(args[++i], 10);
  else q.push(args[i]);
}
for (const pat of q) {
  const re = new RegExp(pat, "i");
  const hits = cat.filter((t) => re.test(t.Title || ""));
  hits.sort((a, b) => (b.Modified || "").localeCompare(a.Modified || ""));
  console.log(`\n## /${pat}/ — ${hits.length} hits (showing ${Math.min(top, hits.length)} newest)`);
  for (const h of hits.slice(0, top)) {
    console.log(`- ${h.Identifier} | ${(h.Title || "").trim()} | ${(h.Period || "").replace(/\s+/g, " ").trim()}`);
  }
}
