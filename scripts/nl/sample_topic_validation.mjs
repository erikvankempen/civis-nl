// Deterministic 200-headline sample of the NOS 2017–2024 corpus for topic-lexicon validation.
// Output: data/nl/panel/topic_validation_200.json  (labels to be filled in by hand: label_topic, -1 = none)
// Usage: node scripts/nl/sample_topic_validation.mjs
import fs from "node:fs";
import readline from "node:readline";
import zlib from "node:zlib";
import { classifyTopic } from "./topics.mjs";

const rl = readline.createInterface({
  input: fs.createReadStream("data/nl/raw/nos/nos_articles.jsonl.gz").pipe(zlib.createGunzip()),
  crlfDelay: Infinity,
});
const pool = [];
for await (const line of rl) {
  if (!line.trim()) continue;
  const j = JSON.parse(line);
  if (j.date < "2017-01-01" || j.date > "2024-12-31") continue;
  const pred = classifyTopic(j.title);
  if (pred < 0) continue;
  pool.push({ date: j.date, title: j.title, predicted_topic: pred });
}
pool.sort((a, b) => (a.date + a.title).localeCompare(b.date + b.title));

function mulberry32(a) {
  return function () {
    a |= 0; a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rng = mulberry32(200);
const idx = [...Array(pool.length).keys()];
for (let i = idx.length - 1; i > 0; i--) {
  const j = Math.floor(rng() * (i + 1));
  [idx[i], idx[j]] = [idx[j], idx[i]];
}
const sample = idx.slice(0, 200).map((i, k) => ({ id: k, ...pool[i], label_topic: null }));
fs.writeFileSync("data/nl/panel/topic_validation_200.json", JSON.stringify(sample, null, 1));
console.log(`sampled ${sample.length} of ${pool.length} classified headlines`);
