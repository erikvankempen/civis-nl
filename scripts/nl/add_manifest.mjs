// Add raw files to data/nl/manifest.jsonl (sha256, size, source, licence).
// Usage: node scripts/nl/add_manifest.mjs <glob-dir-relative-to-data/nl> <match-prefix> <url> <table> <licence>
import fs from "node:fs";
import crypto from "node:crypto";

const [dir, prefix, url, table, licence] = process.argv.slice(2);
if (!dir || !prefix || !url) {
  console.error("usage: add_manifest.mjs <dir under data/nl> <filename prefix> <url> <table> <licence>");
  process.exit(2);
}
const MANIFEST = "data/nl/manifest.jsonl";
const seen = new Set(
  (fs.existsSync(MANIFEST) ? fs.readFileSync(MANIFEST, "utf8").split("\n") : [])
    .filter(Boolean)
    .map((l) => JSON.parse(l).path),
);
const files = fs
  .readdirSync(`data/nl/${dir}`)
  .filter((f) => f.startsWith(prefix) && !f.startsWith(".") && (f.endsWith(".zip") || f.endsWith(".csv") || f.endsWith(".RData") || f.endsWith(".json") || f.endsWith(".gz")))
  .sort();
const add = [];
for (const f of files) {
  const rel = `${dir}/${f}`;
  if (seen.has(rel)) continue;
  const body = fs.readFileSync(`data/nl/${rel}`);
  add.push({
    path: rel,
    sha256: crypto.createHash("sha256").update(body).digest("hex"),
    url,
    table,
    licence: licence || "",
    rows: "",
    retrieved_at: new Date().toISOString(),
  });
}
if (add.length) fs.appendFileSync(MANIFEST, add.map((m) => JSON.stringify(m)).join("\n") + "\n");
console.log(`${add.length} entries added for ${dir}/${prefix}*`);
