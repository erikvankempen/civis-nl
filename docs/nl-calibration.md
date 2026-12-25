# Civis-NL — P4 record: world calibration and seed scenario (2026-12-25)

Status: P4 complete (25-12-2026). Run `node scripts/nl/build_scenario.mjs` to rebuild the
scenario from the committed panels; `cargo test --release` covers the golden state.

## Seed scenario

`data/nl/scenario/seed_2026-12-25.json` (built by `scripts/nl/build_scenario.mjs`;
the generator also writes `src/world_consts.rs`, which `src/world.rs` includes, so the
compiled defaults and the seed are generated from the same values). The binary loads the
seed at startup via `src/scenario.rs` (zero-dependency JSON parser), overlays it on the
default state, and `validate()` checks the invariants — `--scenario PATH` overrides the
default `data/nl/scenario/seed_2026-12-25.json`.

Sets:
- **15 parties** in NPARTIES order: VVD, PVV, CDA, D66, PRO, JA21, FvD, BBB, CU, DENK,
  PvdD, SGP, SP, 50PLUS, Volt. Names, leaders (nl.wikipedia TK2025 lijsttrekkers) and
  the 29-10-2025 seats (cross-checked against the committed Kiesraad uitslag: D66 26,
  PVV 26, VVD 22, PRO 20, CDA 18, JA21 9, FvD 7, BBB 4, CU 3, DENK 3, PvdD 3, SGP 3,
  SP 3, 50PLUS 2, Volt 1 — sum 150). Positions 16×15 (expert-coded baseline; P5
  refines from manifestos) and leader traits 5×15.
- **Baseline support** from the two most recent Peilingwijzer polls (Verian 24-11-2026
  and Ipsos I&O 20-11-2026, average, normalised): PRO 0.190, PVV 0.133, JA21 0.117,
  D66 0.103, CDA 0.093, VVD 0.090, FvD 0.073, 50PLUS 0.040, SP 0.030, CU/PvdD/SGP 0.027,
  Volt 0.020, DENK 0.017, BBB 0.013. (Fixing the PRO column mapping in P2 polls was
  needed — the poll table calls the merged list "PRO".)
- **Cabinet**: D66+VVD+CDA = 66 seats (minority, MAJORITY 76), PM Rob Jetten
  (D66), sworn in 23-02-2026, agreement *Aan de slag*; 12 ministers by seat share;
  `form_government()` is skipped and the cabinet is installed from the seed.
- **Eerste Kamer 2023** by party: BBB 16, PRO 14 (GL 7 + PvdA 7), VVD 10, CDA 6, D66 5,
  PVV 4, PvdD 3, JA21 3, CU 3, SP 3, FvD 2, Volt 2, SGP 2, 50PLUS 1 = 74 model seats plus
  1 OPNL seat (regional party) not modelled → senate sums to 74 in the sim; the Senate
  majority threshold is fixed at 38 of 75 (`SENATE_MAJORITY`).
- **Regions** = 12 provinces (CBS 1-1-2026 population; shares in `REGION_POP`), PS seats
  2023 [43,43,43,41,47,55,49,55,55,39,55,47] = 572, EK stemwaarde
  [139,153,117,109,252,388,283,537,692,100,478,240]. Regional councils seeded from the
  ps2023 D'Hondt result per province (local parties outside the 15-party model keep the
  remainder of each province's seats); Senate after a midterm is allocated D'Hondt over
  province-weighted council seats (single national constituency) — the real EK rule.
- **Macro snapshot** (Nov/Q3 2026): CPI 3.4 % yoy, unemployment 4.0 %, GDP +2.2 % yoy
  / +0.7 % qoq, EMU debt €533,964m (0.464 of €1,150bn GDP), consumer confidence −31
  → 0.345, long-term rate 3.39 %.
- **Calendar**: Chamber due 29-10-2029 (day 1032), provincial/senate midterm 17-03-2027
  (day 75), municipal 2026 already past.

### Documented deviations from the plan text

1. **2026 group splits** (PVV 19 + Groep-Markuszower 5; BBB 3 + Groep-Keijzer 3) are
   recorded in the seed JSON (`parliament.splits_2026_12_20`) but not as separate
   actors: the 15-party model keeps the election-seat composition (150 seats) so the
   chamber invariant holds and D'Hondt from polls stays consistent. Adding splinter
   groups needs >15 party slots — a later decision.
2. **Senate 74 of 75** (OPNL seat unmodelled) and **local parties omitted from regional
   councils** — same reason (party-count fixed at 15).

## Economy calibration (`src/economy.rs`)

Structure unchanged from upstream, constants refit to Dutch data:

- trend growth `TREND_GROWTH = 0.011` (CPB CEP 2026: 1.4 % in 2026, 1.1 % in 2027),
  NAIRU 0.040, inflation target 0.020.
- Okun slope from OLS on quarterly CBS data 2017–2026 (n = 39): Δu per quarter
  = −0.002 − 0.024 × g_qoq → weak growth sensitivity, slow mean reversion
  (`0.006/u/day`, growth term `-0.025*(g-TREND)`).
- inflation: target 2 % + 0.30 × growth gap + 0.10 × (u−NAIRU), mean reversion 0.035/day.
- debt: `(g−TREND)*0.02 + 0.003*spending − 0.002*tax`, start 0.464, clamped 0.25–1.25.
- start values: gdp €1,150bn (mln), inflation 3.4 %, u 4.0 %, confidence 0.345.
- `approval_index`: 0.55 + 2.5 growth gap − 1.2 inflation gap − 2.5 u gap.

Fitted with `data/nl/panel/econ_monthly.csv` (noise coefficients left as in upstream,
slightly smaller: 0.0015 growth, 0.0010 inflation, 0.0006 u).

## Golden state test — `scenario::tests::seed_file_applies_and_validates`

Loads the real seed, applies it to an 800-citizen sim, and asserts: chamber 150 seats,
D66 26 / PVV 26 / PRO 20 / 50PLUS 2, D66 is the PM party, PM name contains "Jetten",
3-party coalition of 66 seats, Senate 74 modelled seats, PRO support 0.19 ± 0.005,
inflation 0.034, unemployment 0.040, then runs 60 days and re-checks chamber sum and
finite supports. `cargo test --release`: **21 passed** (world shape, NL spectrum order,
economy bounds, seed, assembly determinism).

## Smoke run (60 days, 4,000 citizens, corpus 20,000)

```
./target/release/civis --seed 2026 --days 60 --population 4000 --quiet \
  --out runs/smoke60 --corpus data/nl/corpus/headlines_nl.tsv
Ran 60 days (seed 2026). Elections: 0, bills passed/failed: 0/0, censored stories: 8.
Government: D66–VVD–CDA (PM Rob Jetten), approval 40.6%, formed day 0.
Democracy 77.9, Press Freedom 79.4. Corpus 20000 headlines; editor updates 300.
```
A 120-day run fires the day-75 regional/senate midterm cleanly
(`{"day":75,"kind":"regional","senate":[7,3,9,4,3,6,4,4,9,5,3,6,3,6,3]}` — sums 75) and
logs 12 regional series.
