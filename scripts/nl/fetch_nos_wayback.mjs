// Fetch Wayback Machine snapshots of the NOS general RSS feed for 2025–2026 and
// extract headlines → data/nl/raw/nos_wayback/nos_rss_snapshots.jsonl
// (fills the period the NOS article dump does not cover).
// Usage: node scripts/nl/fetch_nos_wayback.mjs
import fs from "node:fs";

const CDX =
  "http://web.archive.org/cdx/search/cdx?url=feeds.nos.nl/nosnieuwsalgemeen" +
  "&from=20250101&to=20261231&output=json&filter=statuscode:200&collapse=timestamp:8";
const OUT_DIR = "data/nl/raw/nos_wayback";
fs.mkdirSync(OUT_DIR, { recursive: true });
const OUT = `${OUT_DIR}/nos_rss_snapshots.jsonl`;

const seenTitles = new Set();
if (fs.existsSync(OUT)) {
  for (const l of fs.readFileSync(OUT, "utf8").split("\n")) {
    if (!l.trim()) continue;
    try {
      seenTitles.add(JSON.parse(l).title);
    } catch {}
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const cdx = await (await fetch(CDX)).json();
const shots = cdx.slice(1).map((r) => r[1]);
console.error(`CDX snapshots: ${shots.length}`);

function decodeEntities(s) {
  return s
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, "$1")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#(\d+);/g, (_, d) => String.fromCharCode(+d))
    .replace(/&#x([0-9a-f]+);/gi, (_, h) => String.fromCharCode(parseInt(h, 16)))
    .replace(/\s+/g, " ")
    .trim();
}

function parseRss(xml, snapshot) {
  const items = [...xml.matchAll(/<item[\s>][\s\S]*?<\/item>/gi)].map((m) => m[0]);
  const out = [];
  for (const it of items) {
    const t = /<title>([\s\S]*?)<\/title>/i.exec(it);
    const l = /<link>([\s\S]*?)<\/link>/i.exec(it);
    const d = /<pubDate>([\s\S]*?)<\/pubDate>/i.exec(it);
    if (!t) continue;
    const title = decodeEntities(t[1]);
    if (!title) continue;
    let date = null;
    if (d) {
      const dd = new Date(d[1].trim());
      if (!Number.isNaN(dd.getTime())) date = dd.toISOString().slice(0, 10);
    }
    out.push({
      snapshot,
      date: date || `${snapshot.slice(0, 4)}-${snapshot.slice(4, 6)}-${snapshot.slice(6, 8)}`,
      title,
      link: l ? decodeEntities(l[1]) : "",
      source: "nos-rss-wayback",
    });
  }
  return out;
}

let written = 0;
let fetched = 0;
for (const snap of shots) {
  fetched++;
  const url = `http://web.archive.org/web/${snap}id_/https://feeds.nos.nl/nosnieuwsalgemeen`;
  let xml = "";
  for (let a = 0; a < 3; a++) {
    try {
      const res = await fetch(url, { headers: { "User-Agent": "civis-nl-research/0.1" } });
      if (res.ok) {
        xml = await res.text();
        break;
      }
      console.error(`HTTP ${res.status} ${snap} (${a + 1}/3)`);
    } catch (e) {
      console.error(`err ${snap}: ${e.message}`);
    }
    await sleep(2500 * (a + 1));
  }
  if (!xml) continue;
  const recs = parseRss(xml, snap);
  let batch = "";
  for (const r of recs) {
    if (seenTitles.has(r.title)) continue;
    seenTitles.add(r.title);
    batch += JSON.stringify(r) + "\n";
    written++;
  }
  if (batch) fs.appendFileSync(OUT, batch);
  if (fetched % 25 === 0) console.error(`fetched ${fetched}/${shots.length}, new headlines ${written}`);
  await sleep(1200);
}
console.log(`done: ${fetched} snapshots, ${written} new headlines → ${OUT}`);
