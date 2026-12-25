# Civis-NL — P2 record: elections, polling and the poll-noise model

Status: P2 complete (25-12-2026). Reproduce with `node scripts/nl/build_elections.mjs`
and `node scripts/nl/build_polls.mjs`; inputs and hashes in `data/nl/manifest.jsonl`
(32 entries).

## Election results — `data/nl/panel/elections.csv`

19,092 rows; elections `tk2017`, `tk2021`, `tk2023`, `tk2025`, `ps2023`; levels
`national`, `province`, `kieskring`, `municipality`; columns
`election,date,level,regio_code,regio,party_code,party_name,votes,share_pct,seats`.

Sources and verification:

- **tk2023 / tk2025** — Kiesraad `uitslag.csv` (per-region list votes, seats,
  preference votes). Verified: D'Hondt on the national votes reproduces the **official
  150-seat allocation exactly** for both elections; national valid votes match the
  official totals (10,432,726 and 10,571,990).
- **tk2021** — Kiesraad per-municipality CSV; D'Hondt on the summed votes matches the
  official 150-seat allocation exactly; total 10,418,758 votes = 99.96% of official
  10,422,852 (a few hundred votes missing in the export — documented).
- **tk2017** — the Kiesraad CSV export is incomplete (279 of 380 municipalities,
  6.7m of 10.5m votes), so the national result is taken from the nl.wikipedia result
  table (Kiesraad figures; 10,516,041 votes, 150 seats). No provincial rows for 2017.
- **ps2023** — Kiesraad per-municipality CSV, mapped to provinces via the
  2023/2025 `uitslag.csv` gemeente→province hierarchy; **100% of votes mapped**;
  D'Hondt per province with official seats (43/43/43/47/41/55/49/55/55/39/55/47,
  total **572**) allocated.
- **tk2012** — gap: the data.overheid.nl resource returns an HTML page, not the ZIP;
  the EML archive was not parsed. Recorded, not used.

`election_turnout.csv`: turnout from Kiesraad `Opkomst/Kiesgerechtigden` for 2023/2025
and the Kiesraad national figures (via the nl.wikipedia infoboxes) for 2017 (81.57%),
2021 (78.71%); 2023 77.75%, 2025 78.30%.

`preference_votes.csv`: 2,128 candidate rows (2023, 2025) with national preference
votes, elected flag, and vote as % of the electoral quota (votes/150).
**2023: one preference-vote upset** — D.H. Danielle Hirsch (PRO, list position 27,
party won 25 seats) elected with 35.96% of the quota. **2025: none.** No elected
candidate anywhere fell below the 25% quota rule
(`preference_upset_quota_rule_ok: true`).

## Polling — `data/nl/panel/polls.csv`

12,876 rows, **925 polls**, 2012-09 → 2026-11; columns
`poll_id,date,pollster,kind,source,party,seats,pct`.

- **louwerse-peilingwijzer-rdata** (447 polls, 2012–2017, six pollsters: Peil, I&O
  Research, TNS NIPO, Barometer, De Stemming, LISS) — decoded from
  `louwerse/peilingwijzer` `sourcedata.RData` with `scripts/nl/convert_louwerse_rdata.py`
  (Python `rdata` package, one-off ETL helper).
- **nl.wikipedia-2017/2021/2023/2025** (112/92/158/93 polls) — the
  `Tweede Kamerverkiezingen <year>/Peilingen` seat tables; the parser handles
  colspan (2023 merged PvdA+GL → PRO) and rowspans.
- **peilingwijzer-source-data** (23 polls, Nov 2025 – Nov 2026, Ipsos I&O and
  Verian/1V) — parsed from the embedded reactable JSON on the source-data page.
- Pollster names are normalised (`Peil` → `Peil.nl`, `Eenvandaag` → `EenVandaag`, …);
  exact duplicate rows across sources are dropped. Result/exitpoll/prognosis rows are
  kept with `kind` ≠ `poll` and excluded from the noise model.

## Poll-noise model — `data/nl/panel/poll_errors.json`

Per election, all `poll` rows in the 21 days before polling day against the actual
national seat result:

| Election | Polls | MAE per poll (seats) | House effects (mean bias, seats) |
|---|---|---|---|
| 2017 | 45 | 2.31 | Peil +0.19, Ipsos +0.13, EenVandaag +0.14, Kantar/TNS NIPO −0.03, I&O −0.04 |
| 2021 | 14 | 1.91 | I&O 0.00, Ipsos 0.00, Peil −0.03, Kantar −0.02 |
| 2023 | 10 | 2.05 | Peil −0.06, I&O −0.06, Ipsos 0.00 |
| 2025 | 10 | 2.14 | Verian +0.02, Peil +0.05, Ipsos −0.02 |

Mean absolute seat error per party is ~2 seats and pollster bias is within ±0.2 seats:
the Gazette's weekly poll should use sampling SD ≈ 2 seats per party, small
house effects, and drift increasing toward election day. These numbers feed the
poll-noise model and the 2025/2023 backtest bands in P5.

## Alternatives tried for unreachable sources

- **DNB Statistics API** (needs My DNB / eHerkenning) → replaced with:
  - **Eurostat** (reachable): `irt_lt_mcby_m` long-term government bond yield NL,
    monthly 1990-01 → 2026-11 → `long_term_rate` (3.39% Nov 2026).
  - **CBS 85162NED** (household mortgage debt, 2006–2025): `mortgage_debt_avg_k`
    (€178.1k), `home_value_avg_k` (€527k), `ltv_ratio` (0.33), `debt_to_income` (1.3).
- **ECB Data Portal** still times out from N-1; not used further.
- Panel now holds **45 economic series** (was 40).
