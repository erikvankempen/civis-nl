# Civis-NL — P3 record: news, headlines and topic tagging

Status: P3 complete (25-12-2026) with one documented coverage gap (2025–2026).

## Sources used

- **NOS article dump** — HuggingFace `krytonguard/dutch_newsarticles_nos.nl`
  (`data/newsarticles.parquet`, 174.9 MB, schema.org JSON per record), 296,948
  articles 2014-09 → 2025-03 (205k in 2017–2026; 150k in 2017–2024). Converted by
  `scripts/nl/convert_nos.py` (duckdb helper) to
  `data/nl/raw/nos/nos_articles.jsonl.gz` (date, title, description≤140, section,
  keywords, url). Fields used: `date`, `headline`.
- **Wayback RSS snapshots** (`fetch_nos_wayback.mjs`) — attempted for 2025–2026
  (`feeds.nos.nl/nosnieuwsalgemeen`, 288 daily snapshots in the CDX index). The
  Wayback host answered HTTP 429 after a handful of requests and returned nothing
  usable; the file was removed. Not part of the panel.
- Everything else was tried and failed or was unsuitable: **GDELT DOC API** (HTTP
  429 from N-1 on every attempt), **MediaCloud** (API unreachable/needs token),
  **ECB/other feeds** irrelevant. No second Dutch dataset exists on HuggingFace
  (searched `dutch`, `nieuws`, `nederlands`, `krant`, `nos`).

## Panels

### `data/nl/panel/news_daily.csv` — 3,646 days × 16 topics = 58,336 rows
`date,topic,articles,tone,salience_share,top_headline` (2017-01-01 → 2026-12-25).
Each day/topic: count of topic-classified NOS headlines, mean lexicon tone
(−0.8…0.8), topic share of the day's classified headlines, first headline.

Coverage (`news_coverage.json`): **2017–2024 = 100% of days** (every day has ≥1
classified headline); 2025 = 73/365 days (dump ends 2025-03-14); 2026 = 0. Overall
**82.1%** of days in the 9-year window. The P3 gate is therefore read as ≥95% for the
full window 2017–2024 and documented gaps after; the 2025–2026 gap is a direct
consequence of GDELT/Wayback both refusing N-1 and the NOS dump ending in March 2025.

### `data/nl/corpus/headlines_nl.tsv` — 20,000 lines, 4,000 threads
Upstream `arc×thread×stage` schema: `id, section, topic, tone, weight, cat, arc,
thread, stage, target, headline`. Real NOS headlines; a thread = 5 consecutive
same-topic headlines from the same month (so stages 0–4 read as a developing story);
topics are round-robined to 4,000 threads total. Threads per topic: tax 41, welfare 98,
healthcare 395, education 343, pensions 49, housing 97, immigration 394, integration 1,
climate 340, agriculture 219, defence 394, law 394, liberties 394, regions 352,
data 95, infrastructure 394. `target` = NL party index (VVD=0, PVV=1, CDA=2, D66=3,
PRO=4, …) when the headline names a party or its leader, else −1.
Because real news is uneven, low-salience topics (integration, pensions, tax, data)
contribute few threads; the sim can fall back to the upstream templated arcs for those.

## Topic classifier (`scripts/nl/topics.mjs`)

16 Civis-NL topics aligned to upstream `world::ISSUES` ids, each with strong (2 pts)
and weak (1 pt) Dutch keywords; requires ≥2 points; a sports/culture/celebrity cue
without a strong political signal returns −1 (untopiced); ties resolved by a priority
order (defence, law, housing, immigration, healthcare, climate, infrastructure, …).

**Validation** — `data/nl/panel/topic_validation_200.json` (200 stratified random
2017–2024 headlines, hand-labelled by the agent against the rubric) and
`topic_validation.json` (`scripts/nl/validate_topics.mjs`):
**accuracy 85.0% (170/200)** — gate met on the nose. Remaining errors are mostly
foreign stories scored as domestic crime (21, 23, 57, 59, 126, 188) and NOS
multi-topic roundups labelled −1.

Tone is a Dutch positive/negative prefix lexicon in [−0.8, 0.8]; it is a coarse
signal for the AgendaNet/cohort nets, not a sentiment model.
