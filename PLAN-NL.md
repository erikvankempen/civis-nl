# Civis-NL — a real-data-grounded fork of Civis

**Author:** Bartholomeus van Eynthoven
**Status:** plan, v0.2 — approved 25-12-2026, no code written yet
**Upstream:** `erikvankempen/civis` (commit 1b578d3, 2026-12-25)

Civis-NL is a fork of Civis in which the country is the Netherlands as it actually
stands on 25 December 2026 — its 12 provinces, 150-seat Tweede Kamer, 15 parliamentary
parties, the D66–VVD–CDA minority cabinet of prime minister Jetten, real polling, real
economic and social indicators, real news. Before the first simulated day runs, the
neural layer is pre-trained on measured Dutch data instead of starting from random
weights.

This document is the plan for: (1) gathering that data, (2) defining the models and
neural nets, (3) pre-training them, (4) integrating them into the daily loop and
(5) proving — with held-out data — that the fork reproduces Dutch politics rather than
just wearing Dutch names.

---

## 1. What is copied, what is calibrated, what stays fictional

**Copied from upstream (unchanged behaviour unless stated):** the daily loop (Dawn,
newspaper production, citizen reading, Politics, Evening, Night), rule-based 4,000
weighted micro-citizens, elections (one national constituency, open lists, D'Hondt,
preference quota 25% of the electoral quota, no seat threshold), cabinet formation,
parliament/law pipeline, economy subsystem, newspaper + censorship ladder, the neural
layer and its online-learning cadence, web front end (Gazette / Dashboard / Regions),
systemd unit and Caddy config.

**Real in civis-nl (calibration data, not fiction):**

- 12 provinces as regions; real population weights (CBS, 1 Jan 2026); real seats per
  province for the Eerste Kamer; 20 electoral districts only as the preference-vote
  geography (the Chamber still has a single national constituency).
- 15 parties that won seats on 29 October 2025: D66, PVV, VVD, PRO (Progressief
  Nederland, former GroenLinks–PvdA), CDA, JA21, FvD, BBB, CU, DENK, PvdD, SGP, SP,
  50PLUS, Volt. Party leaders, positions, memberships, media profiles from real data.
- The current Chamber composition including the 2026 splits (PVV 26 → 19 +
  Groep-Markuszower 5; BBB 4 → 3 + Groep-Keijzer 3; seat counts per 20-12-2026), the
  Eerste Kamer from the 2023 Provinciale Staten elections, the minority cabinet
  D66+VVD+CDA (66 of 150 seats, sworn in 23-02-2026), and the coalition agreement
  *Aan de slag*.
- Issue space, salience and the news: 16 issues mapped to the Dutch debates
  (housing, cost of living, migration/asylum, climate & energy, agriculture/nitrogen,
  health care, education, crime, economy & taxes, EU & defence, social security,
  infrastructure, government integrity, technology/data, labour, geopolitics).
- The macro economy: Dutch KPI levels and dynamics calibrated to CBS/DNB/CPB.
- Polling: the real poll history (2012–2026) as the training signal for opinion nets
  and as the noise model for the Gazette's weekly poll.
- Headlines: a Dutch headline corpus and a daily topic+tone panel built from real news
  archives (2017–2026).

**Still simulated:** individual candidates below the top of each list, ordinary
citizens, the newsroom's and cabinet's daily choices, future events after the seed
date. Citizens remain the 4,000 weighted micro-citizens (upstream design), with
weights drawn to match CBS distributions; 60 cohorts (12 provinces × 5 strata) carry
the opinion nets.

---

## 2. Seed state (25 December 2026)

| Item | Value (from data) |
|---|---|
| Lower house | Tweede Kamer, 150 seats, elected 29-10-2025 |
| Election result | D66 26, PVV 26, VVD 22, PRO 20, CDA 18, JA21 9, FvD 7, BBB 4, CU 3, DENK 3, PvdD 3, SGP 3, SP 3, 50PLUS 2, Volt 1 |
| Current composition | PVV 19 + Groep-Markuszower 5; BBB 3 + Groep-Keijzer 3 (per 20-12-2026) |
| Cabinet | D66–VVD–CDA minority, 66 seats; PM Jetten; sworn in 23-02-2026; agreement *Aan de slag* |
| Upper house | Eerste Kamer 75, from 2023 Provinciale Staten (from Kiesraad/parlement.com at ingest) |
| Poll baseline | Peilingwijzer aggregate on 25-12-2026; latest raw polls: Verian 24-11 (D66 15, PVV 21, VVD 14, PRO 29, CDA 14, JA21 16, FvD 11, BBB 2, DENK 2, SGP 4, PvdD 4, CU 4, SP 4, 50PLUS 7, Volt 3), Ipsos I&O 20-11 |
| Regions | 12 provinces: Groningen, Friesland, Drenthe, Flevoland, Overijssel, Gelderland, Utrecht, Noord-Holland, Zuid-Holland, Zeeland, Noord-Brabant, Limburg |
| Election cycle | Chamber every 4 years (last 2025 → next due 2029); Provincial States & Eerste Kamer midterm (last 2023 → 2027); municipal 2026 |
| Live site | `civis-nl.flugbahn.space` (target), same host N-1 as Civis |

The seed state is a generated file (`data/nl/scenario/seed_2026-12-25.json`) built
from the manifest-tracked sources below; the binary loads it, it is not hand-typed
into `world.rs`.

---

## 3. Approaches considered

**A. Pure calibration (rules, no pre-training).** Fit constants in `world.rs` and
`economy.rs` to Dutch numbers; keep the current random-initialised online nets. Cheap
and fast, keeps the sim self-consistent — but it does not do what was asked (nets
trained on actual data) and learns nothing about real Dutch opinion dynamics.

**B. Pretrained nets replace the rules.** Load real-data-trained nets as the economy,
opinion, and news engines outright, with the sim as a thin shell. Strong data fidelity
on paper, but a net trained on 11 years of polls will hallucinate outside the observed
regime, will not respect simulated prices/budgets, and creates self-fulfilling loops
(poll net drives citizens who drive the poll net). Rejected.

**C. Hybrid: calibrated structure + pretrained nets + online refinement (chosen).**
The structural rules stay (weights, elections, law, budgets); the constants and
behavioural equations are fitted to Dutch data; the neural nets that have real
training labels — macro economy residuals, cohort opinion dynamics, news agenda/tone,
party campaign priorities — are pre-trained offline on real series and loaded as
checkpoints; unlabeled decisions (cabinet, censor, editor online RL) only get priors.
In-sim online learning continues from those checkpoints, and every net has a
freeze/random ablation.

Why C: it is the only option where a held-out Dutch election can serve as a genuine
out-of-sample test of the whole stack, and it keeps the sim runnable on the 2 vCPU /
1 GB N-1 host.

---

## 4. Data gathering plan

### 4.1 Sources and what each feeds

| Domain | Source | Dataset | Coverage | Feeds |
|---|---|---|---|---|
| Economic KPIs | CBS StatLine OData (`opendata.cbs.nl/ODataCatalog/Tables` → table IDs resolved at ingest; `ODataApi/OData/<Table>` returns JSON) | CPI/HICP inflation, GDP volume & growth (quarterly), unemployment (ILO + registered), labour participation, vacancies, wage index (CAO), median/mean household income, consumer confidence, producer confidence, bankruptcies, retail turnover, industrial output, building permits/housing stock, WOZ value, energy price (CBS/StatLine), government debt/balance (EMU) | 1996–2026, monthly/quarterly; province splits where published | `econ_monthly.csv`, `social_province_year.csv`, calibration of `economy.rs`, EconomyNet targets & inputs |
| Economic policy/forecasts | CPB: CEP, MEV/MLT, *Keuzes in Kaart* 2025 (party-programme doorrekeningen), coalition-agreement analysis | kerncijfers: growth, unemployment, inflation, EMU balance/debt, purchasing power; policy elasticities | 1996–2026 + projections to 2030 | priors for policy→macro elasticities, policy lever set, CoalitionNet prior, validation ranges |
| Monetary/household | DNB statistics API (key from DNB; fall back to published tables) | policy rate, mortgage rates, household debt, house price index, current account, bank balance sheets | 1996–2026 monthly/quarterly | EconomyNet inputs, interest/housing equations |
| Social KPIs | CBS StatLine | population by province/age/education/origin/income; income distribution (Gini/OCID); social cohesion & trust tables; crime; health; life satisfaction; volunteering; housing tenure | 2012–2026 annual (some quarterly) | population weights, 60-cohort composition, base levels for social KPIs |
| Social & political trust | SCP *Burgerperspectieven* (quarterly, 2008→), *De Sociale Staat van Nederland*, *Sociaal en Cultureel Rapport*; Eurobarometer NL subsample (2×/yr); ESS NL waves (2010–2024, region/education/party/trust); LISS panel where publicly documented | trust in government/parliament/press, satisfaction, optimism, issue salience | 2010–2026 | trust baselines, issue salience priors, cohort net targets/features |
| Elections | Kiesraad / `verkiezingsuitslagen.nl` + data.overheid.nl datasets (CSV/EML) | TK 2012, 2017, 2021, 2023, 2025 (per municipality → province; candidate & preference votes; turnout); PS 2015/2019/2023; municipal 2018/2022/2026; EP 2019/2024 | 2012–2025 | seat baselines, provincial swings, turnout model, preference-vote data, Eerste Kamer seed |
| Polls | Peilingwijzer source-data page (Ipsos I&O, Verian/EenVandaag; seat shares per party, fieldwork dates, links); Peil.nl / De Hond summaries where available | all published national seat/vote polls | 2012–2026 | poll history panel, poll-noise model, cohort opinion targets, backtests |
| Headlines / news | GDELT 2.0 DOC + events API (`sourcelang:dutch`, theme/tone/volume, 2017→); MediaCloud NL collections (headline + text search, API token); NOS/NU.nl/RTL RSS/archive for recent years; Wikipedia NL/Wikinews as 2012–2017 backfill | daily article counts, topic tags, tone; top headlines per topic | 2017–2026 (gap 2012–2017 mitigated) | `news_daily.csv`, Dutch headline corpus (arc×thread×stage), AgendaNet, editor prior, party focus labels |
| Policies / institutions | Tweede Kamer & Eerste Kamer open data (Kamerstukken via KOOP/officielebekendmakingen, stemmingen, moties; OpenParldata/parlamento API); Rijksoverheid Miljoenennota & begroting; 2025 manifesto texts; coalition agreement 2026; ECLI court data; RSF press-freedom index; Kieswet/Grondwet | laws, motions, votes, policy decisions, budgets, court cases, press-freedom events | 2012–2026 | policy lever catalogue, cabinet prior, backsliding baselines, historical event ledger |
| Media market | NOM print reach, NOBO online reach, FD/NRC/AD/Volkskrant subscription & ad data where public, Eurobarometer press trust | outlet reach and trust | recent snapshot | Gazette reach/subscriber scale, ad-market equations |

No paywalled scraping: full-text only where licensed (MediaCloud, Delpher's public
domain portion), otherwise headline/RSS metadata. No personal data beyond public
candidate and election records; citizens are synthetic.

### 4.2 Storage layout

```
data/nl/
  raw/<source>/<dataset>_<retrieved>.json|csv|xml   # untouched downloads
  manifest.jsonl                                     # url, retrieved_at, sha256, licence, rows, coverage
  panel/
    econ_monthly.csv            # 1996-01→2026-12, 52 features, national + 12 provinces where available
    social_province_year.csv    # 2012→2026, 12 provinces × ~40 indicators
    elections.csv               # contest, date, level, unit, party, list, candidate, votes, seats, turnout
    polls_seats.csv             # pollster, published, fieldwork_{start,end}, party, seats, n, link
    news_daily.csv              # date, topic(16), articles, tone, salience_share, top_headline
    policy_events.jsonl         # date, actor, instrument, issue, description, source
    parties.csv                 # party, seats, leader, membership, positions(16), salience, traits
    province_seats.csv          # province, population, EK seats, PS seats (2023)
  scenario/seed_2026-12-25.json
  corpus/headlines_nl.tsv       # ≥20,000 Dutch lines in the upstream arc×thread×stage schema
  models/<name>.v1.bin + <name>.v1.json   # weights (f32) + manifest: shapes, seed, hash, splits, metrics
```

Provenance: `manifest.jsonl` is written by the ETL and checked by a test; the trainer
refuses to run if any input's sha256 is missing. Raw downloads are kept so a rebuild is
reproducible; panel files are small (<50 MB total); raw up to ~1.5 GB (fits N-1's
13 GB free).

### 4.3 ETL design

- Fetch/transform scripts in Node (`scripts/nl/fetch_*.mjs`, `build_*.mjs`) — built-in
  `fetch`, no deps; the trainer is a zero-dependency Rust binary `civis-nl-train`
  (`src/bin/train.rs`) matching the crate's conventions (f32, deterministic, no crates).
- Every fetch is idempotent and cached under `data/nl/raw/`; `--offline` rebuilds panels
  from raw only.
- CBS catalog search: `GET https://opendata.cbs.nl/ODataCatalog/Tables?$filter=substringof('...',Title)&$format=json`,
  then `GET https://opendata.cbs.nl/ODataApi/OData/<TableId>?$format=json`. Verified
  working from N-1 for individual tables (200 OK) and the catalog endpoint.
- GDELT returned HTTP 429 from N-1 during reconnaissance. Plan assumes a throttled
  client (1 request/5 s, retry with backoff, daily windowing) **and** a fallback chain
  (MediaCloud → RSS/archive → Wikipedia/Wikinews); if GDELT stays blocked, news volume
  and tone come from MediaCloud plus a hand-built monthly topic index from archived
  front pages of NOS/RTL/NU.nl/Volkskrant/AD/Trouw/FD/Telegraaf/De Limburger/DVHN/Reformatorisch Dagblad.
  **Decided 25-12-2026:** do not chase pre-2017 backfill; the news panel starts at
  2017 and backtests start with 2023 (2025 is the primary test).
- Topic tagging: 16-issue keyword lexicon + Dutch sentiment lexicon, hand-validated on
  200 headlines per topic (report precision/recall; require ≥0.85 agreement on the
  validation set before panels are frozen).
- Refresh: quarterly rerun for economic/social/poll data; a seed-state rebuild is a
  versioned scenario file, not an edit.

---

## 5. Models and neural nets

### 5.1 Statistical calibration (no neural net, fitted from data)

These turn real data into parameters of the existing rules — they are part of "models"
and must be documented as equations in `docs/nl-calibration.md`.

1. **Seat allocation and preference quota** — unchanged D'Hondt, 150 seats, quota =
   votes/150, 25% quota preference threshold; validated against the 2025 real result
   (reproduce all 150 seats exactly from the published vote totals).
2. **Poll noise model** — per-party house effects (Ipsos I&O vs Verian vs Peil),
   sampling SD ≈ 2–3 seats, between-poll drift; election-day error distribution
   estimated from 2012–2025 poll-election residuals (mean absolute seat error per
   party; late-campaign drift). This model generates the Gazette's weekly poll (exact
   upstream hookup: noisy published poll vs deterministic true support).
3. **Turnout model** — logistic on region demographics + campaign + closeness; fitted
   to 2012–2025 turnout (national 75–82%, provincial variation).
4. **Party positions and salience** — 16 issues × 15 parties from party manifesto
   coding (word counts) + StemWijzer/Kieskompas party answers + CHES 2024 expert scores
   (left–right, immigration, environment, EU) mapped to the issue scale; party leader
   traits from expert/media data, held constant except for scripted events.
5. **Coalition arithmetic prior** — observed Dutch formation durations (2010–2026:
   including the 117-day 2025 formation and the 33-day 2026 minority deal), minority
   cabinet frequency, portfolio allocation (weighted by seats) → priors for the
   formation bargaining rules.
6. **Macro elasticities** — CPB *Keuzes in Kaart* policy effects (e.g. per €1bn
   spending/tax change: growth, employment, debt), CPB CEP coefficients, DNB
   interest/housing relationships → structural equations of `economy.rs` (12 KPIs).
7. **Government approval baseline** — SCP/Eurobarometer cabinet satisfaction range;
   the Gazette poll house effect; approval starting value at seed date.

### 5.2 Pre-trained neural nets (loaded as frozen checkpoints at t=0)

Sizes are f32; parameter counts below are weights+bias. All nets use the crate's MLP
with Adam, ReLU hidden, linear/sigmoid heads as appropriate, deterministic seeds
derived from a fixed prefix so the checkpoint is rebuildable bit-for-bit.

| Net | Shape | Params | Training data | Target / loss | Use in sim |
|---|---|---|---|---|---|
| **EconomyNet** (supervised residual) | 52 → 128 → 64 → 12 | 15,820 | `econ_monthly.csv` 1996–2023, quarterly/monthly, national (+ optional EU panel augment) | 1-quarter-ahead changes in 12 KPIs: GDP growth, inflation, unemployment, wage growth, policy rate, gov debt/GDP, balance, house price index, housing starts, energy price, consumer confidence, real disposable income. Huber loss, weight decay | replaces/refines residual terms in `economy.rs`; rules produce baseline path, net adds error correction from state + policy levers; clipped to ±3σ of training range |
| **AgendaNet** (supervised) | 48 → 96 → 64 → 16 | 11,952 | `news_daily.csv` 2017–2024 (topic volume, tone, salience, past salience, events flags, macro, season) | next-7-day salience vector (16) + next-7-day tone; MSE + softmax-normalised salience. Evaluated by rank correlation | sets the topic salience/tone priors that drive the Gazette's story mix and the "what the public is worried about" channel |
| **CohortOpinionNets** ×60 (supervised) | 96 → 128 → 64 → 16 each | 21,712 each; 1.303 M total | polls panel (2012–2025, all pollsters, weekly-interpolated) + macro + news tone/salience + approval + campaign flags; province-level targets from 5 elections + provincial polls with hierarchical prior (national net + province fixed effects) | next-poll changes: party support for top 8 parties + other-left + other-right (10), turnout, trust government, trust press, anger, hope, 2 controls. MSE on weighted outcomes; validation split by poll | the cohorts' opinion dynamics; parties/newspaper use their forecasts with noise and competence discounts (not the citizens' decisions); province-level breakdown from net + fixed effects |
| **PartyFocusPrior** (supervised imitation, per party ×15) | 48 → 96 → 64 → heads 16/5/8/8 | ~10.5k each; 158 k total | party manifesto coding (2021/2023/2025), CPB *Keuzes in Kaart* 2025, news coverage of each party by topic during 2025 campaign, parliamentary Q&A topics 2023–2026 | cross-entropy on observed focus topic + tone + campaign emphasis; masked by legal action set | initial head weights of the existing PartyNets (96→192→128) and the party prior; online PPO then adapts with per-party absolute advantage |
| **EditorPrior** (supervised imitation) | 80 → 128 → 64 → 20 scores | 20,000 | real front-page/lead-story choices 2021–2026 (MediaCloud/article ranks + GDELT counts), topic mix, outlet reach | score the real chosen lead above unchosen candidates (pairwise logistic); plus topic-mix MSE | initial weights for the existing EditorNet; online RL (engagement/legal/integrity penalties) continues |
| **CabinetPrior** (weak) | 112 → 192 → 128 → heads | existing (~54k) | coalition agreement 2026 + historical cabinet decisions coded as (state→action) from 2012–2026 policy events (small, noisy) | cross-entropy with strong regularisation toward the rule-based heuristic; can be left near-uniform | warm start for the existing CabinetNet; RL continues |
| **CensorNet** | 64 → 128 → 64 (existing) | ~18k | no real training (no labelled censorship). Calibrated against RSF press-freedom rank, ECLI court rulings, press-freedom events | none; frozen at heuristic prior in v1; online RL only within declared tool ladder | unchanged |

Total checkpoint weights ≈ 2.1 M params ≈ 8.5 MB f32; inference state with Adam
moments still well under 60 MB. Net adds **no new dependency**: all layers are the
crate's `Mlp`.

### 5.3 In-sim online learning (unchanged cadence, changed starting point)

- At day 0 the sim loads checkpoints; `--no-pretrained` / `--random-nets` /
  `--freeze-nets <actor>` remain as ablations, and `learning.jsonl` records whether a
  net was pretrained.
- PartyNets: warm-started; reward fixed per upstream lesson (absolute per-party
  advantage against its own baseline, not poll-share delta).
- EditorNet: warm-started; reward absolute engagement × salience fit minus position
  bias, legal/integrity penalties, scandal-start gating.
- CohortOpinionNets are **not** retrained inside the sim by default (they are the
  measuring instrument and the opinion physics are already learned); they can be
  fine-tuned with a `--retrain-cohorts` flag for experiments, and the sim always compares
  their prediction to the realised weighted citizen change (calibration monitor).
- Guardrail: every net action is clipped to declared legal actions, NaN-checked, and
  falls back to the rule heuristic if invalid.
- Self-fulfilment guard: the citizens' opinions are generated by the rule-based
  citizen model; nets only forecast (and inform party/newspaper choices with noise and
  competence discounts). The poll noise model uses the *published* noisy poll, not the
  latent support, as upstream requires.

### 5.4 Training pipeline

- Binary: `cargo run --release --bin train -- --config nl --net <name|all> --seed 7`.
- Data loaders: CSV reader (std only), fixed feature ordering from
  `data/nl/panel/features/*.json` schema docs; normalisation statistics stored in
  checkpoint manifest (not refitted at inference).
- Splits (strict, no leakage): **train** ≤ 2023-12-31; **validation** 2024; **test**:
  2025 (including the 29-10-2025 election) and 2026 (all 2026 polls); final freeze after
  test; a 2026-only holdout is used once for the acceptance gates.
- Hyperparameters (initial): Adam lr 1e-3 (policy priors 3e-4), batch 32, 200 epochs
  Economy/Agenda, early stopping on validation MSE, L2 1e-4, dropout 0 (tiny data) or
  input-noise 2%; 5 seeds per net, report mean±sd and keep the seed closest to median.
- Metrics logged per net: MAE/RMSE, rank correlation, Brier/log-loss for categorical,
  calibration of 90% intervals; comparison against persistence, AR(1), and (for
  elections) poll-only baselines.
- Artifacts: `<name>.v1.bin` (f32 little-endian, shape header) + JSON manifest with
  sha256 of inputs, seed, splits, metrics, git commit. A `tests/nl_manifest.rs` test
  checks shapes and hashes and that `--offline` training reproduces the hash.

---

## 6. Acceptance gates (numbers)

**Data gates**

- CBS panels: ≥30 economic series and ≥30 social indicators, ≥2012 coverage where
  published, zero non-null-rate below 90% after documented interpolation; manifest
  complete for every file.
- Elections: seat allocation reproduced exactly for TK 2025 and 2023 from raw votes;
  per-province turnout error 0.
- News: 200-headline validation ≥85% topic agreement; `news_daily.csv` covers ≥95% of
  days 2017–2026 (or the MediaCloud fallback period); `headlines_nl.tsv` ≥20,000 lines
  covering all 16 topics.
- Polls: every published national poll 2012–2026 captured or explicitly marked missing
  (<5% missing); number of polls ≥ 120.

**Model gates (held-out)**

- EconomyNet: 1-year-ahead RMSE over 2024–2026 better than persistence and AR(1) by
  ≥25% for inflation, unemployment, GDP growth, house prices (each reported).
- AgendaNet: next-7-day salience rank correlation ≥0.70 and tone correlation ≥0.60 on
  2025–2026.
- CohortOpinionNets: held-out poll MAE ≤ 2.5 seats for parties polling ≥4 seats
  (baseline: last-poll persistence), and 90% intervals cover 80–95% of held-out polls.
- 2025 election backtest (whole stack): seed at 2025-08-01 with real polls/news to
  that date; run to election day with no future data; each party's final seats within
  **MAE ≤ 3 seats**, top-3 set matches, and D66+VVD+CDA=66 majority question answered
  correctly (no majority). Same backtest for 2023 with a looser MAE ≤ 4 (weaker news
  coverage).
- PartyFocusPrior: top-3 focus issues per party overlap the held-out 2025 campaign
  coverage ≥ 2/3 on average.

**Simulation gates (from 2026-12-25 seed, 365-day runs, ≥5 seeds)**

- No collapse: cabinet survives or falls through ordinary politics; no NaN; no
  runaway; government approval stays in 20–65%; effective number of parties 7–9
  (seat-weighted ENP of the 2025 result is 8.16); turnout 75–85%; no party below 0 or
  above 40%.
- KPI paths stay within CPB MLT ranges (growth −1…4%, unemployment 3–7%, inflation
  0–6%, EMV debt 55–80%) absent a shock experiment; `--shock` runs move them in the
  expected direction.
- The published weekly poll differs from prior week (no zero deltas); its error vs
  true support matches the real 2012–2025 distribution.
- Runtime: not slower than 1.25× upstream per simulated day; RSS < 400 MB; live pace
  one week per minute; 10-year fast run < 15 min on N-1 (2 vCPU, 929 MB).

---

## 7. Fork, integration and deployment

- Local fork: `/root/tools/civis-nl` (branch `nl`), upstream remote kept. GitHub repo
  `erikvankempen/civis-nl` created and pushed with both `master` and `nl`.
- **Scenario-driven, not hard-coded.** Replace `world.rs` constants with a loader for
  `data/nl/scenario/seed_<date>.json` (provinces, parties, leaders, positions, seats,
  calendar, issue list) and keep English fiction as the default scenario so upstream
  merges stay cherry-pickable. New modules: `src/scenario.rs`, `src/bin/train.rs`,
  `src/nl_data.rs`; `economy.rs` gains a residual hook; `editor.rs`/`neural.rs` gain
  checkpoint loading and `--no-pretrained`; `web.rs` relabels provinces/parties from
  scenario data (no Dutch in code constants; UI copy stays English, Gazette headlines
  Dutch).
- Host: N-1 (`100.91.140.74`), 2 vCPU, 929 MB RAM, 13 GB free. Pretraining is offline
  batch (peak < 300 MB, < 10 min for all nets); service runs on the same port layout
  as Civis; new Caddy vhost `civis-nl.flugbahn.space`; data under `/opt/civis-nl/data`
  (raw excluded from the deployed copy — only panel + scenario + checkpoints + corpus,
  <200 MB).
- Backups: nightly `data/nl/panel` + checkpoints + run logs to the existing backup path.

---

## 8. Phases

| Phase | Work | Exit criterion | Est. |
|---|---|---|---|
| **P0 Fork & scaffold** | fork, `nl` branch, scenario/data dirs, manifest schema, train binary skeleton, first test | `cargo test` green; civis golden trace unchanged with default scenario | 0.5 d |
| **P1 Economic & social data** | CBS catalog + table ingest, DNB, CPB kerncijfers; build `econ_monthly.csv`, `social_province_year.csv`; QA report | ≥30 economic + ≥30 social series, manifest complete, QA plots/statistics recorded | 1.5 d |
| **P2 Elections & polls** | Kiesraad (TK/PS/EP), Peilingwijzer poll scrape, preference votes, turnout, seat repro; noise model fit | 150/150 seats reproduced for 2025 & 2023; ≥120 polls; noise model documented | 1 d |
| **P3 News & headlines** | GDELT (throttled) + MediaCloud + RSS; topic tagging + validation; `news_daily.csv`; Dutch corpus ≥20k | news coverage ≥95% of days (or fallback), 200-headline validation ≥85%, corpus passes corpus tests | 2 d |
| **P4 World calibration** | scenario seed 2026-12-25 (parties, seats, cabinet, provinces, positions); population weights; economic rules refit; golden state test | 60-day smoke run on seed passes invariants; seed values match sources | 1 d |
| **P5 Pretraining** | train EconomyNet, AgendaNet, CohortOpinionNets, PartyFocusPrior, EditorPrior; manifests; backtests 2023/2025; iterate until gates | all model gates met on 2025/2026 holdout; checkpoints + report committed | 3 d |
| **P6 Integration & validation** | load checkpoints in sim; residual economy hook; ablations; 365-day multi-seed runs; 2025 election in-sim replay; dashboard/province relabel; deploy `civis-nl.flugbahn.space` | simulation gates met; live site shows NL seed; ablation table in report | 2 d |
| **P7 Control centre + two chambers** | reset to seed; directive queue (`POST /api/control`): topic × direction × province scope × duration; government-decision bills; province-specific topic sensitivity; forward-generated headlines/threads rewritten to the directives; control-centre UI tab; distinct Tweede Kamer and Eerste Kamer (separate state blocks, roles, delayed Senate review, novelle path, two clocks) | reset reproduces day-0 state bit-for-bit; a provincial migration or recession directive visibly moves salience, news mix and regional KPIs within 30 days while national invariants hold; House 150 / Senate 75 shown separately with the Senate able to reject a House-passed bill; 365-day runs still pass gates | 2 d |
| **P8 Docs & refresh** | README-NL, `docs/nl-calibration.md`, licence table, quarterly refresh script + cron doc | docs complete; refresh dry-run passes | 0.5 d |

Total ≈ 11–12 working days / ~2–3 weeks at Erik's pace. First review point after P1
(data in hand, calibration numbers visible); second after P5 (model gates).

---

## 9. Risks and mitigations

- **GDELT 429 / rate limits** (observed from N-1) → throttled client, cached raw,
  MediaCloud + RSS + Wikipedia fallback; news gates defined on the fallback result.
- **Small training sets** (≈140 national polls, ≈120 quarterly macro points) → small
  nets, strong regularisation, rolling-origin CV, keep persistence/AR(1) baselines in
  every report, no claims beyond the 2025–2026 holdout; never fine-tune on test.
- **Regional identifiability**: polls are national; province-level opinion comes from
  elections + fixed effects. Document as a limitation; calibrate province weights from
  the 5 election swings; test province-level predictions only against 2025
  province results.
- **Self-fulfilling opinion loops** → nets forecast, citizens decide; noise models use
  published polls; audit monitor logs net prediction vs realised delta.
- **Appearance of real people**: real party leaders and PM in a simulation can be
  sensitive. Default: real party names, leaders, and public officeholders as starting
  state; all other characters fictional; the site carries a clear simulation
  disclaimer. This is an open call below.
- **Copyright on real headlines**: training/corpus use local copies; the live Gazette
  emits generated Dutch headlines; real headline text is not republished on the public
  site. Open call: tailnet-only vs public.
- **Upstream drift** → scenario files + thin hooks, merge upstream monthly; the
  upstream golden trace is a test in the fork.
- **Zero-sum reward trap** (inherited) → fix PartyNets reward before any learning
  claims; report per-party advantage early vs late.

---

## 10. Defaults and open decisions

**Defaults I chose**

1. Fork at `/root/tools/civis-nl`, branch `nl`, scenario-driven so upstream stays
   mergeable; GitHub repo not created yet.
2. ETL in Node, trainer in zero-dep Rust; all artifacts under `data/nl/` with sha256
   manifests; no new crate dependencies.
3. Seed date 25-12-2026: minority cabinet D66–VVD–CDA (66 seats), PM Jetten, Chamber
   as of 20-12-2026 with the two PVV and two BBB splits, latest Peilingwijzer as
   baseline; 15 parties; 12 provinces; 4,000 weighted citizens; 60 cohorts.
4. Hybrid modelling: structure + pretrained nets + online learning; nets with real
   labels are pretrained (EconomyNet, AgendaNet, CohortOpinionNets, PartyFocusPrior,
   EditorPrior); cabinet/censor get priors only.
5. Strict temporal split: train ≤2023, validate 2024, test 2025–2026; 2025 and 2023
   election replays are the headline acceptance tests.
6. Dutch headlines in the Gazette, English UI labels; real headlines are training data
   only, not republished live.
7. Pretraining runs offline on N-1; peak <300 MB, <10 min, datasets <50 MB panel,
   raw <1.5 GB.
8. Backtest gate: 2025 election MAE ≤3 seats per party, top-3 set correct; poll model
   held-out MAE ≤2.5 seats.

**Decisions (answered 25-12-2026 — all confirmed)**

1. **Seed date**: 2026-12-25, with the Jetten D66–VVD–CDA minority cabinet and the
   current Chamber composition.
2. **Real names**: real party names, leaders and public officeholders as the starting
   state; all other candidates and citizens fictional; visible simulation disclaimer.
3. **Public site**: public `civis-nl.flugbahn.space` with disclaimer; real headline
   text stays off the public site (training data only).
4. **News backfill**: do not chase pre-2017; news panel from 2017, backtests from 2023
   with 2025 as the primary election test.
5. **Scale**: keep 4,000 weighted micro-citizens and 60 cohorts.
6. **Language**: Dutch headlines in the Gazette, English UI labels.
7. **GitHub**: `erikvankempen/civis-nl` created and pushed (this plan included).

**Calls I made — correct any**: fork path and branch, Node-ETL/Rust-trainer split,
seed state (2026-12-25, Jetten minority cabinet, 15 parties, 12 provinces, current
splits), hybrid pretraining roster and net sizes, temporal split and acceptance
numbers, real-headlines-for-training-only, offline pretraining budget on N-1.

---

## 11. P7 — Control centre: reset, directives, forward news

Premise: the live world should be steerable from the page instead of only replaying the
2017–2025 NOS headline corpus. Erik's steer (25-12): a control centre; political topics have
very different local weight across the twelve provinces, so directives carry a province scope.

### 11.1 Reset

- `POST /api/control {"cmd":"reset"}`: the main loop replaces `Simulation` with a fresh
  `Simulation::new(cfg)` from the same seed/scenario and the trained checkpoints (day 0,
  initial polls, cabinet, economy snapshot, editor/policy nets at their pretrained state).
  Existing output files move to `<out_dir>/archive/<timestamp>/` (kept for inspection) and
  the control state clears. Determinism test: initial `web/state.json` hash equals a fresh
  start; a second reset repeats it.

### 11.2 Control channel

- Extend `web.rs` with `POST /api/control` (JSON, ≤4 KB body) appending to
  `run_dir/control.jsonl`, and `GET /api/control` returning the active directive list and
  the option catalogue. The sim thread drains the queue at the start of each day
  (`drain_control()`); active directives live in `Simulation.directives` and persist to
  `run_dir/directives.json` so a service restart keeps them.
- Two directive kinds:
  - **Pressure** (`kind:"pressure"`): topic 0–15, direction ±1, strength 1–3, duration days
    (30/120/365), province scope `all | [province indices]`. A world development — migration
    pressure, housing shortage, recession, energy price shock, crime wave, health crisis,
    drought/nitrogen dispute.
  - **Decision** (`kind:"decision"`): cabinet action on a topic; enters the normal
    legislative pipeline as a bill toward `direction` of 10–25 policy points on the next
    legislative slot; Chamber and Senate vote with existing rules; passed → policy moves,
    fiscal impulse to the economy, story; failed → story and approval ding. Province scope
    optional for regional spending variants.
- UI: a **Control** tab on the page: Reset button (with confirm), preset buttons
  (Migration worsens / eases, Housing crisis, Recession, Energy shock, Health crisis,
  Crime wave) each a bundle of directives, a per-topic table with Worsens / Eases and a
  province multi-select (default all), strength and duration, government-decision buttons,
  and a live list of active directives with day countdowns and cancel.

### 11.3 Province-specific influence

- `PROVINCE_TOPIC_SENSITIVITY[12][16]` (generated from `build_scenario.mjs` into the seed
  JSON and `world_consts.rs`), calibrated qualitatively from Dutch geography: asylum
  reception/crime higher in Drenthe, Groningen, Friesland, Zuid-Holland; housing in
  Noord-Holland, Utrecht, Zuid-Holland; agriculture/nitrogen in Drenthe, Overijssel,
  Friesland, Gelderland; energy in Groningen, Zeeland; defence lowest local; etc.
- Pressure scales per province by sensitivity: daily salience bump applied only to that
  province's citizens, generated local headlines weight by it, and the regional tab shows
  the affected provinces diverging (approval, top concern, anger). The editor sees
  province-tagged candidates; citizens outside the province still read national coverage
  with a weaker spillover (0.3×).
- Regional real effects: pressure can also move the province's economic perception/unrest
  and (for economy/energy topics) feed the national economy weakly.

### 11.4 Forward news generation (no corpus regurgitation, rewritten to fit the directives)

Every edition is composed from the **current world state and the active directives**, not
replayed from the old corpus when a directive touches that world:

- **Regenerated, not remixed**: once a directive starts (or the world state drifts beyond a
  band), the topic's news supply is rebuilt from the generator — headline, lede and body are
  written from topic × direction (worse/ease) × severity × stage × province × current actors
  and live numbers. A "migration worsens" directive makes migration the top story arc and
  late-stage copy refers to observable consequences (asylum backlog, reception-centre
  crowding, mayors' letters, cabinet rows), never to the old corpus's "migration falls"
  lines. When a directive ends the generator writes a settlement/resolution thread and the
  topic returns to the corpus texture only if state matches the corpus line's premise.
- **Consistency filter**: corpus candidates whose premise contradicts the live direction
  (e.g. a corpus "asylum numbers down" line while pressure is up, or an old scandal about a
  minister who is no longer in office) are withdrawn or re-staged; the editor net scores
  the regenerated candidates like any others, so attention still drives what leads the
  paper.
- **Numbers in copy come from state**: bodies cite the live approval, unemployment, GDP,
  asylum backlog, housing queue, energy price and provincial figures derived from the same
  day's simulation, so follow-up stories move in the direction the numbers move.
- **Threads**: a directive opens a `GeneratedThread` that advances onset → escalation →
  resolution, with daily new candidates (not a single canned line) and local variants for
  each targeted province; government decisions spawn their own coverage (bill filed, vote,
  outcome, reaction from the affected province and party leaders).


- `src/newsgen.rs`: for each topic and direction, multi-stage template banks
  (onset → escalation → resolution) with live slots (minister, party leader, province,
  city, numbers from current state: approval, economy, unemployment, asylum backlog,
  housing queue). A directive opens a `GeneratedThread` with severity from strength;
  stages advance every few days while the directive runs, and a resolution story closes it.
- Generated stories enter `make_candidates` alongside corpus stories (same editor scoring;
  feature `special`/stage set from the generated thread) with weight scaled by pressure ×
  sensitivity; when no directive touches a topic the corpus continues as today. Test:
  during a migration directive ≥40 % of migration candidates are generated and no
  generated headline duplicates a corpus line.
- Province-local variants use the province name/cities and local angle; national stories
  use the national template. All generation is deterministic from `rng.derive(day, slot)`.

### 11.5 Tests and gates

- Reset determinism; directive lifecycle (start, decay, end, cancel, persist across new());
  province scope touches only that province's salience (unit test with two regions);
  generated-thread continuity and no corpus duplicates; decision directive enters
  `politics.jsonl` and moves `policy[issue]` on pass; 365-day × 3-seed run with a
  120-day migration directive passes the existing simulation gates and shows regional
  divergence; endpoint tests for `POST /api/control` (accept/405/400); UI click-through in a
  real browser for reset + preset + cancel.

### 11.6 Open decisions (defaults chosen)

1. Reset = full world + nets to day-0 seed state (default). Alternative: a lighter reset of
   online learning only — can be a second button if wanted.
2. Government decisions take the real parliamentary route (default, may fail in the
   minority cabinet); immediate decree variant is not included.
3. Province scope defaults to all provinces; per-topic sensitivity matrix is qualitative
   (hand-curated, documented) not fitted to data.
4. Pressure strength/duration: strength 1–3 (default 2), duration default 120 d; clicking
   again extends.


### 11.7 Two chambers — Tweede Kamer and Eerste Kamer kept distinct

The Dutch parliament is bicameral and the two chambers are politically different; the sim
and the page must show and use them as separate institutions, not one "parliament" number.

- **State contract and UI**: `/api/state` carries separate blocks — `chamber` (Tweede Kamer:
  150 seats, majority 76, elected directly at the last House election, term 4 years) and
  `senate` (Eerste Kamer: 75 seats, majority 38, composed from the twelve Provinciale Staten
  after the provincial midterms, staggered/sticky). A dashboard panel shows two seat bars
  with party colours and the cabinet's support in each (e.g. "House 66/150 — Senate 27/75");
  the Regions tab keeps the provincial councils and shows the stemwaarde chain that elects
  senators. The Gazette masthead line names which chamber is sitting.
- **Distinct roles**: the House initiates and amends every bill, passes the budget, questions
  ministers and alone carries censure/confidence (the existing `censure_days` path).
  The Senate cannot initiate or amend: it receives a bill only after the House has passed it,
  debates it (public committee report, minister's hearing) and approves or rejects it as a
  whole (suspensive veto). Senators follow their provincial parties and regional constituencies
  more loosely than MPs and are not bound by the coalition agreement — already modelled by the
  lower whip and noise in `vote_senate`; the plan makes that explicit and adds a scheduled
  Senate review step (bill enters a review queue for 10–14 days before the Senate vote, with
  Senate committee and public hearing stories) so the two votes are visibly separate events.
- **Political consequences**: bills have a `House result` and a `Senate result`; a Senate
  rejection produces a "novelle" path — the cabinet may file an amended bill or drop the
  proposal (logged, with approval and press effects), distinct from a House defeat. Both
  outcomes have their own story templates (House vote story and Senate veto story) and the
  control-centre government decisions pass through the same pipeline, so the user sees the
  Senate block a House-approved bill. The Senate's composition only changes at provincial
  midterms (existing `midterm_day`), so a House election can change the government while the
  Senate remains the old one — the classic Dutch deadlock — and the page shows both clocks
  (next House election, next provincial/Senate election).
- **Tests**: state.json asserts chamber seats sum 150 and senate 75 with separate arrays and
  majorities; a bill can be House-approved and Senate-rejected and logs both separately;
  midterms change senate seats and not chamber seats; UI test for the two chamber bars.


---

## Appendix A — 2025 Tweede Kamer seed data (to be re-ingested from Kiesraad)

Seats 29-10-2025: D66 26, PVV 26, VVD 22, PRO 20, CDA 18, JA21 9, FvD 7, BBB 4, CU 3,
DENK 3, PvdD 3, SGP 3, SP 3, 50PLUS 2, Volt 1 (total 150).
Cabinet: D66–VVD–CDA = 66 seats (minority, 76 needed), PM Jetten, sworn in 23-02-2026.
Latest polls (raw, Nov 2026): Verian 24-11 — D66 15, PVV 21, VVD 14, PRO 29, CDA 14,
JA21 16, FvD 11, BBB 2, DENK 2, SGP 4, PvdD 4, CU 4, SP 4, 50PLUS 7, Volt 3; Ipsos I&O
20-11 — D66 16, PVV 19, VVD 13, PRO 28, CDA 14, JA21 19, FvD 11, BBB 2, DENK 3, SGP 4,
PvdD 4, CU 4, SP 5, 50PLUS 5, Volt 3. All numbers to be verified against the Kiesraad
and Peilingwijzer sources before being written into the scenario file.

## Appendix B — Verification performed while writing this plan

- CBS StatLine: catalog endpoint `https://opendata.cbs.nl/ODataCatalog/Tables` → 200;
  table fetch `https://opendata.cbs.nl/ODataApi/OData/83765NED?$top=1` → 200.
- GDELT DOC API from N-1 → HTTP 429 (rate-limited), so the throttled client and
  MediaCloud/RSS fallbacks are part of the plan, not an afterthought.
- N-1 host: 2 vCPU, 929 MB RAM (454 MB used), 13 GB free on `/`; Civis service active,
  `/opt/civis` 1.9 MB.
- Seed facts verified from parlement.com (seat distribution per 20-12-2026), the 2025
  election result summaries, and Peilingwijzer source data (Nov 2026 polls).

## 12. P8 — Optional LLM narrator (news + bills)

Add a Settings tab with an OpenAI-compatible endpoint, API key, model, temperature, cadence
and stories-per-batch. When enabled, a background thread (via system curl, no Rust deps)
writes fresh Dutch news stories grounded in the live state (cabinet, polls, economy,
sentiment, directives, today's headlines, recent bills) and realistic Dutch bill titles +
one-line explanations on legislative days. Stories enter the normal sentiment loop and get
a guaranteed slot; bills fall back to procedural titles on error. Disabled/absent settings
keep the simulation deterministic and bit-for-bit reproducible. Key stored 0600 in
`<run_dir>/llm.json`, never exposed by the API, bound to the endpoint it was saved for.
Details: `docs/nl-llm.md`.
