# Civis-NL — audit of every recorded series (25-12-2026)

Audit run: `--seed 5 --population 800 --days 1460`, pretrained nets, NL seed scenario
(`runs/audit`, `runs/audit5`). Series inspected: `opinion.jsonl` (trust_gov, trust_press,
anger, censorship awareness, turnout, 15 party supports), `politics.jsonl` (approval,
democracy, press_freedom, unrest, bills), `economy.jsonl` (growth, inflation,
unemployment, debt, confidence, GDP), `regions.jsonl` (12 provinces: approval, econ, press,
anger, turnout, cens), `events.jsonl` (lead tone, censored, subscribers), `elections.jsonl`,
`journal.md`, `profiles.md`, `web/state.json`, plus a source scan for one-way updates and
upstream Civis constants.

## What was broken (before → after, 1,460 days, seed 5)

| Series | Before | After |
|---|---|---|
| Anger | 0.15 → 0.97 (stuck near 1) | 0.15 → 0.16 (min 0.14, max 0.28) |
| Unrest | 0.15 → 0.86 | 0.15 → 0.34 (max 0.40) |
| Press freedom | 80 → 61, monotone | 80 → 78.9 (min 78.8) |
| Democracy | 78 → 75.6, monotone | 78 → 79.3 |
| Government debt | 46 → 125 (capped, stuck) | 46 → 48.3 |
| Gazette subscribers | 60,000 → 8,000 (floor, stuck) | 60,000 → 56,500 |
| Trust in press | 0.67 → 0.46 → 0 (long run) | 0.67 → 0.51 (settled) |
| Turnout | 77.7 % constant forever | 77.7 → 76.9 % (tracking trust/anger) |
| Election turnout (2029) | 68.3 % | 77.7 % |
| Regional econ perception | identical in all 12 provinces | 57.6–66.6 (province profile) |
| Regional population total | 0.38 million (Civis figure) | 18.13 million (CBS) |
| Profiles text | "regional councils, King Alderic II"; 380k people | Tweede/Eerste Kamer, Provinciale Staten, King Willem-Alexander |
| Party funds | drained indefinitely negative | target-linked, bounded |

## Root causes and fixes

1. **Anger ratchet → unrest saturation.** Citizens gained anger from negative stories
   (+0.010 per read) with only a weak decay (0.985) and no positive-news cooling, so with a
   negative-heavy press anger locked at ~0.97 and dragged unrest (0.6·anger + 0.4·(1−approval))
   to ~0.86. Fix in `people.rs`: negative story gain 0.005·attention, positive story cools
   −0.006·attention, decay 0.970 with a 0.003 floor restore; engagement/mood pulls rebalanced
   (negative factor `0.85+0.30·anger`, positive `0.85+0.35·hope`, neutral 0.80; mood pull
   negative `0.10+0.12·anger+0.10·neuroticism`). The editor feedback loop no longer runs away.
2. **Press freedom and democracy only moved down.** `-0.08` / `-0.01` per censored day with
   no recovery. Fix: censored day costs 0.10 press freedom / 0.015 democracy; a clean day
   recovers `0.0015·(84−pf)` and democracy reverts `0.0006·(82−d)` daily. Equilibrium with
   ~60 censored days/year is ~79 press freedom, ~79 democracy.
3. **Debt flow rule ratcheted to the 125 % ceiling.** `debt += 0.003·spending −0.002·tax`
   per day pushed debt up permanently whenever the cabinet expanded services (actually
   reached the clamp at day ~900). Fix in `economy.rs`: annual primary balance
   `0.05·spending − 0.04·tax − 0.006` plus interest-growth differential
   `(0.025 − (growth+inflation))·debt`, divided by 365, clamp [0.20, 1.25]. Long run 46 → 48 %.
4. **Press subscribers collapsed to the 8,000 floor.** `subs += 2 %·subs·(trust−0.5) − 0.2·censored`
   shrinks at any trust below 0.5, and the floor was an upstream Civis number. Fix: circulation
   tracks a trust-linked target `60,000·(0.55+0.75·trust) − 500·censored` at 0.2 %/day, clamp
   [30,000, 120,000]; the in-press trust update (also a one-way decrement at 0.001·(0.55−trust)
   −0.01·sensationalism) now reverts to 0.62 with only −0.0006·sensationalism.
5. **Turnout was frozen.** `Citizen.turnout` was set once at birth and only multiplied by
   campaign effects. Fix: daily reversion (0.4 %/day) to
   `0.69 + 0.18·trust_gov + 0.06·anger` clamped [0.55, 0.90]; `run_election` no longer
   multiplies by 0.9 → 2029 election turnout 77.7 % (was 68.3 %), matching the Dutch 2025
   result of 78.7 %.
6. **All provinces had the same economic perception.** Every citizen converged on the single
   `economy_approval` value. Fix: `REGION_ECON_BIAS[12]` (Groningen/Limburg/Zeeland negative,
   Utrecht/Noord-Holland/Noord-Brabant positive) in the regional target → 57.6–66.6 range.
7. **Population was the old Civis micro-country.** `weight = 380_000 / n` made the twelve
   provinces sum to 380,000 residents. Fix: 18,130,208 (CBS 2026) → province populations sum
   to 18.13 M in `state.json`.
8. **Party funds drained forever** (`funds += 0.0006·members − 20`, members ≈ 1 %·support·12k
   gives ≤ 1,200 → −19/day). Fix: 0.4 %/day reversion toward `250,000·support + 40,000`,
   floored at 0. (Scenario seed already sets that target.)
9. **Leftover Civis text in generated files/reports.** `profiles.md` described "regional
   councils … King Alderic II", journal/almanac titles said Civis, one wire filler said
   "Union warns Civis", and region labels said "Regional Council seats". Now Tweede Kamer /
   Eerste Kamer / Provinciale Staten / King Willem-Alexander / EU–The Hague wording.
10. **Press trust (fixed earlier the same evening)** — see `docs/nl-control.md`: personal
    baselines and reversion, credible-reporting gain, fading censorship awareness.

## Verification

- New test `long_run_metrics_do_not_ratchet` (1,000 days, 400 citizens): unrest < 0.6,
  press freedom > 60, democracy > 70, debt < 0.85, subscribers > 30,000, anger < 0.5,
  trust_press in (0.3, 0.8). `press_trust_does_not_collapse_to_zero` (730 days) also in place.
  `cargo test --release`: 32 + 5 pass.
- 365-day multi-seed gate run (seeds 1–3, pop 1000): approval 27.3–49.8, ENP 9.25–9.76,
  turnout 77.4–77.6 %, government alive, bills 23–28 passed / 7–13 rejected by the Senate.
- Long audit run 1,460 days: all series above settle in bands; 2029 election held (day 1032,
  turnout 77.7 %, 24 preference upsets), new coalition CDA–D66–PRO–JA21–CU under Timmermans.

## Observations left as-is (documented, not bugs)

- **Lead tone skews negative:** the NOS headline corpus is 57 % negative and only 3 %
  positive starts (real Dutch news tone), and the editor's learned preference keeps leads
  mostly negative (mean lead tone ≈ −0.3). If a more balanced front page is wanted, add
  positive arcs in `scripts/nl/build_news.mjs` / `topics.mjs` tone scoring rather than
  bending the citizen model.
- **BBB shrinks (2.1 % → 0.6 %)** and other small parties drift slowly; this comes from
  citizen affinity dynamics with no coverage floor, not from a clamp; the poll baseline
  reproduces the seed and model is free to move.
- **Unrest floor:** even with anger low, unrest sits ~0.33 because approval averages ~35 %
  (its input is 0.6·anger + 0.4·(1−approval)). That is the intended formula; change the
  weights if a calmer baseline is wanted.
- **Censorship happens ~60 days/year** (pressure formula in `press.rs` rises as approval
  falls); equilibrium press freedom ~79, awareness ~0.19. Reasonable for a contested
  minority government.
