# Civis

Civis is a small fictional democracy simulated one day at a time in Rust. A population of
380,000 is represented by 4,000 weighted micro-citizens; seven parties compete in national
list elections; a prime minister and cabinet are formed by coalition bargaining; parliament
passes laws and changes policy; a single newspaper, *The Civis Gazette*, decides what the
population sees; and a government can pressure, censor or capture it. The plan is in
[`PLAN.md`](PLAN.md).

This repository is the first implementation (v0.1): a complete, runnable daily loop with
deterministic rules and online-learning neural networks, no external crates.

## Build and run

```bash
cargo build --release
cargo run --release -- --days 365 --seed 2027
```

Outputs land in `runs/seed2027/` (or `--out DIR`):

- `journal.md` — daily human-readable digest
- `editions/YYYY-MM-DD.md` — the Gazette as citizens receive it
- `profiles.md` — country, parties, regions, initial policy
- `almanac.md` — end-of-run summary
- `events.jsonl`, `opinion.jsonl`, `politics.jsonl`, `elections.jsonl`, `learning.jsonl`
- `editions/` includes blank-column notices when censorship is visible

Useful flags:

```
--seed N                  RNG seed (default 2027)
--days N                  simulated days (default 365)
--population N            micro-citizens (default 4000)
--out DIR                 output directory
--first-election-day N    first national election day (default 45)
--lr F                    neural learning rate (default 0.002)
--no-censor               switch off censorship (ablation)
--freeze-nets             freeze all neural learning (ablation)
--quiet                   no progress lines
```

## What the first version implements

- **Population:** 4,000 weighted citizens with region, age, income, media diet, personality,
  16 issue saliences and party affinities. Daily reading, lived experience, peer talk, mood,
  censorship detection and election voting.
- **Elections:** single nationwide constituency, national party lists, D'Hondt, no threshold,
  preference votes with a 25% electoral-quota rule, and regional councils (45 seats per
  region) every four years at the midterm, which then elect the 36-member Senate by D'Hondt.
- **Government:** 120-seat Chamber, coalition search over minimal-winning and surplus
  coalitions, a 12-portfolio cabinet, a policy agreement, approval, censure and snap
  elections.
- **Legislation:** the cabinet proposes bills that move one of 16 policy axes toward its
  agreement; Chamber and Senate votes; passed bills move the policy state.
- **Economy:** growth, inflation, unemployment, debt and confidence responding to policy and
  approval, with feedback into citizens' trust.
- **Headline corpus:** 10,000 headline lines in `data/headlines.tsv` (generate with
  `civis gen-corpus`): 40 story arcs × 50 parallel "threads" × 5 development stages. Each
  thread is coherent — a stage-0 story can be followed by stages 1–4 in later editions, so
  news builds over time (e.g. a leak becomes a cover-up row, then an inquiry, then a
  resignation). The corpus is state-independent and loaded at startup (`--corpus PATH`, or
  the built-in generator as fallback).
- **Self-trained editor model:** a small neural scorer (10 features → 32 → 16 → 1, trained
  online with policy-gradient updates from reader engagement) picks five stories per day
  from candidates drawn by topic salience, state fit, novelty and active threads. It learns
  which topics, tones and continuations people actually read; updates are logged to
  `editor_learning.jsonl`.
- **Newspaper and censorship:** editor-selected editions with fuller article bodies, foreign
  wire for foreign-media citizens, government suppression with visible blank columns,
  press-freedom and democracy indices.
- **Neural layer:** per-party focus-issue and tone policy networks (24→96→64→16/5, Adam,
  policy-gradient REINFORCE), the editor model and six regional supervised forecast nets.
  All updates are logged; every network is seeded from the run seed.
- **Determinism:** all random streams are derived from `(seed, subsystem, day)`; a replay of
  the same seed produces byte-identical journals (tested).

## Web front end

```bash
# Serve an existing run directory
cargo run --release -- serve --out runs/seed2027 --port 8787 --bind 127.0.0.1

# Or run the world live, one simulated day every 60 seconds, with the site updating
cargo run --release -- live --out runs/live --port 8787 --bind 127.0.0.1 --day-seconds 60
```

The web app is a newspaper front page plus data sections (vanilla HTML/CSS/JS served by a
std-only HTTP server), with hash-routed tabs:
- **Gazette:** the current edition, lead story, latest headlines, approval trend, party
  poll bars with info icons that open a political-compass dialog, coalition, economy,
  democracy and press indicators, and a recent-wire feed.
- **Dashboard:** government approval with history chart, six economic KPI cards with
  sparklines (growth, inflation, unemployment, debt, confidence, GDP per capita), polling
  results compared with the previous poll and the last election result, and recent front pages.
- **Regions:** regional comparison bars and six regional cards (population, approval,
  economic confidence, press trust, anger, turnout intent, censorship awareness, top
  concern, approval/confidence trends and regional council composition).

New endpoints: `/api/economy` (daily economy log: `economy.jsonl`) and
`/api/regions-history` (daily regional series: `regions.jsonl`). It refreshes every 8
seconds and has no external dependencies.

Live deployment: `civis.service` on N-1 (`/opt/civis/bin/civis live --out /var/lib/civis/run
--bind 100.91.140.74 --port 8787 --day-seconds 8.571428571` — one simulated week per minute),
reverse-proxied by Caddy on `bartholomeus-www` for https://civis.flugbahn.space (Cloudflare
Origin certificate, strict TLS). The systemd unit is in
[`scripts/civis.service`](scripts/civis.service).

## Tests

```bash
cargo test
```

Covers deterministic replay, D'Hondt allocation, coalition majority and cabinet size, economy
bounds, MLP finite-difference gradient checks, supervised learning, policy-gradient direction
and a 120-day integration run with invariants.

## Roadmap (from PLAN.md)

The plan describes more than this first cut: the full editor and censor-directorate policy
nets, party splits and new-party founding, regional election campaigns, scandals and
investigations, constitutional court and backsliding ladder, a live dashboard, live pacing
(1 in-world day per 2 minutes), systemd deployment on N-1 and large multi-seed experiments.
