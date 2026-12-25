// Build the Dutch news panels from NOS articles + Wayback RSS headlines:
//   data/nl/corpus/headlines_nl.tsv     real-headline corpus in the upstream arc×thread×stage schema (≥20k lines)
//   data/nl/panel/news_daily.csv        date × topic: articles, tone, salience_share, top_headline (2017-01-01 → 2026-12-25)
//   data/nl/panel/news_coverage.json    coverage and source statistics
// Usage: node scripts/nl/build_news.mjs
import fs from "node:fs";
import readline from "node:readline";
import zlib from "node:zlib";
import { TOPICS, classifyTopic, toneOf, partyTarget } from "./topics.mjs";

const OUT = "data/nl/panel";
const CORPUS = "data/nl/corpus";
fs.mkdirSync(OUT, { recursive: true });
fs.mkdirSync(CORPUS, { recursive: true });

const FROM = "2017-01-01";
const TO = "2026-12-25";

const items = []; // {date,title,topic,tone,source}
const seenTitles = new Set();
const normTitle = (t) => (t || "").toLowerCase().replace(/[^a-z0-9à-ÿ]+/g, " ").trim();

function addItem(date, title, source) {
  if (!date || date < FROM || date > TO) return false;
  const nt = normTitle(title);
  if (!nt || nt.length < 12 || seenTitles.has(nt)) return false;
  seenTitles.add(nt);
  const topic = classifyTopic(title);
  items.push({ date, title: title.trim(), topic, tone: toneOf(title), source });
  return true;
}

// 1. NOS article dump
const nosPath = "data/nl/raw/nos/nos_articles.jsonl.gz";
if (!fs.existsSync(nosPath)) throw new Error("missing " + nosPath);
{
  const rl = readline.createInterface({
    input: fs.createReadStream(nosPath).pipe(zlib.createGunzip()),
    crlfDelay: Infinity,
  });
  let n = 0;
  for await (const line of rl) {
    if (!line.trim()) continue;
    const j = JSON.parse(line);
    if (addItem(j.date, j.title, "nos-articles")) n++;
  }
  console.log(`nos articles in range: ${n}`);
}

// 2. Wayback NOS RSS snapshots
const wbPath = "data/nl/raw/nos_wayback/nos_rss_snapshots.jsonl";
let wbAdded = 0;
if (fs.existsSync(wbPath)) {
  const lines = fs.readFileSync(wbPath, "utf8").split("\n").filter(Boolean);
  for (const l of lines) {
    try {
      const j = JSON.parse(l);
      if (addItem(j.date, j.title, "nos-rss-wayback")) wbAdded++;
    } catch {}
  }
  console.log(`wayback rss new headlines: ${wbAdded} (of ${lines.length} snapshot rows)`);
}

const topicCount = Object.fromEntries(TOPICS.map((t) => [t.id, 0]));
let untopiced = 0;
for (const it of items) {
  if (it.topic < 0) untopiced++;
  else topicCount[it.topic]++;
}

// 3. Headline corpus (4,000 threads × 5 stages = 20,000 lines, topic-balanced)
function mulberry32(a) {
  return function () {
    a |= 0; a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rng = mulberry32(20261225);

function shuffle(arr) {
  for (let i = arr.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [arr[i], arr[j]] = [arr[j], arr[i]];
  }
  return arr;
}

// candidate threads: chunks of 5 consecutive same-topic headlines from the same month
function topicThreads(topicId) {
  const byMonth = new Map();
  for (const it of items) {
    if (it.topic !== topicId) continue;
    const m = `${it.date.slice(0, 7)}`;
    if (!byMonth.has(m)) byMonth.set(m, []);
    byMonth.get(m).push(it);
  }
  const threads = [];
  for (const [, arr] of [...byMonth.entries()].sort()) {
    arr.sort((a, b) => a.date.localeCompare(b.date));
    for (let i = 0; i + 5 <= arr.length; i += 5) threads.push(arr.slice(i, i + 5));
  }
  return threads;
}

const TARGET_THREADS = 4000;
const pool = new Map();
for (const t of TOPICS) pool.set(t.id, shuffle(topicThreads(t.id)));
const picked = [];
const pickedPerTopic = Object.fromEntries(TOPICS.map((t) => [t.id, 0]));
// round-robin across topics until 4,000 threads or exhausted
while (picked.length < TARGET_THREADS) {
  let progressed = false;
  for (const t of TOPICS) {
    if (picked.length >= TARGET_THREADS) break;
    const arr = pool.get(t.id);
    if (arr.length) {
      picked.push({ topic: t, lines: arr.pop() });
      pickedPerTopic[t.id]++;
      progressed = true;
    }
  }
  if (!progressed) break;
}
// sort threads by first line date for a natural archive order
picked.sort((a, b) => a.lines[0].date.localeCompare(b.lines[0].date));

const esc = (v) => String(v ?? "").replace(/\t/g, " ").replace(/\n/g, " ");
let tsv = "id\tsection\ttopic\ttone\tweight\tcat\tarc\tthread\tstage\ttarget\theadline\n";
let id = 0;
picked.forEach((th, threadIdx) => {
  th.lines.forEach((line, stage) => {
    const tone = line.tone !== 0 ? line.tone : th.topic.tone;
    tsv +=
      [
        id++,
        th.topic.section,
        th.topic.id,
        tone.toFixed(2),
        th.topic.weight.toFixed(2),
        th.topic.cat,
        th.topic.slug,
        threadIdx,
        stage,
        partyTarget(line.title),
        esc(line.title),
      ].join("\t") + "\n";
  });
});
fs.writeFileSync(`${CORPUS}/headlines_nl.tsv`, tsv);
console.log(`corpus: ${id} lines, ${picked.length} threads, per-topic threads ${JSON.stringify(pickedPerTopic)}`);

// 4. Daily topic panel (full grid: every date × 16 topics)
const byDayTopic = new Map();
for (const it of items) {
  if (it.topic < 0) continue;
  const key = `${it.date}|${it.topic}`;
  if (!byDayTopic.has(key)) byDayTopic.set(key, { n: 0, tone: 0, top: it });
  const e = byDayTopic.get(key);
  e.n++;
  e.tone += it.tone;
  if (e.top === undefined) e.top = it;
}
const days = [];
for (let d = new Date(FROM + "T00:00:00Z"); d <= new Date(TO + "T00:00:00Z"); d.setUTCDate(d.getUTCDate() + 1)) {
  days.push(d.toISOString().slice(0, 10));
}
const dayTotals = new Map();
for (const [key, e] of byDayTopic) {
  const day = key.split("|")[0];
  dayTotals.set(day, (dayTotals.get(day) || 0) + e.n);
}
let csv = "date,topic,articles,tone,salience_share,top_headline\n";
for (const day of days) {
  const total = dayTotals.get(day) || 0;
  for (const t of TOPICS) {
    const e = byDayTopic.get(`${day}|${t.id}`);
    const n = e ? e.n : 0;
    const tone = e && n ? (e.tone / n).toFixed(3) : "0";
    const share = total ? (n / total).toFixed(4) : "0";
    const top = e ? e.top.title.replace(/"/g, '""') : "";
    csv += `${day},${t.id},${n},${tone},${share},"${top}"\n`;
  }
}
fs.writeFileSync(`${OUT}/news_daily.csv`, csv);

// 5. Coverage report
const byYear = {};
const datesWithNews = new Set();
for (const day of days) {
  const n = dayTotals.get(day) || 0;
  const y = day.slice(0, 4);
  byYear[y] ||= { days: 0, days_with_news: 0, articles: 0 };
  byYear[y].days++;
  byYear[y].articles += n;
  if (n > 0) {
    byYear[y].days_with_news++;
    datesWithNews.add(day);
  }
}
const coverage = {
  built_at: new Date().toISOString(),
  window: [FROM, TO],
  total_days: days.length,
  days_with_news: datesWithNews.size,
  day_coverage_pct: +((datesWithNews.size / days.length) * 100).toFixed(1),
  articles_total: items.length,
  untopiced: untopiced,
  by_year: byYear,
  per_topic: Object.fromEntries(TOPICS.map((t) => [t.slug, topicCount[t.id]])),
  sources: {
    "nos-articles": items.filter((i) => i.source === "nos-articles").length,
    "nos-rss-wayback": items.filter((i) => i.source === "nos-rss-wayback").length,
  },
  corpus: { lines: id, threads: picked.length, per_topic_threads: pickedPerTopic },
  method: "NOS article dump (HF krytonguard/dutch_newsarticles_nos.nl) 2014-2025 + Wayback snapshots of feeds.nos.nl/nosnieuwsalgemeen (2025-2026); keyword topic classifier; lexicon tone in [-0.8,0.8]",
};
fs.writeFileSync(`${OUT}/news_coverage.json`, JSON.stringify(coverage, null, 2));
console.log(
  `news_daily.csv: ${days.length} days × ${TOPICS.length} topics; coverage ${coverage.day_coverage_pct}% of days with news; articles ${items.length}`,
);
console.log("by year:", JSON.stringify(byYear));
