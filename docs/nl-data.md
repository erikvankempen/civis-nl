# Civis-NL data — P1 record (CBS economic and social panels)

Status: P1 complete (25-12-2026). Everything is reproducible from
`scripts/nl/` against live CBS/CPB endpoints; raw responses and sha256 hashes are
committed under `data/nl/`.

## What was ingested

**CBS StatLine OData** (`https://opendata.cbs.nl/ODataApi/OData/<table>`), licence
CC BY 4.0 (attribution: CBS / Statistics Netherlands). Table IDs were resolved from
the cached catalog (`data/nl/raw/cbs/_catalog.json`, 6,033 tables) rather than
guessed.

### National economic panel — `data/nl/panel/econ_monthly.csv`

14,951 rows, **40 series**, 1963-01 → 2026-12 (monthly / quarterly / annual mixed;
each row carries `date,freq,series,unit,value`). Latest readings (25-12-2026):

| Series | Table | Latest |
|---|---|---|
| `cpi_yoy` | 70936ned | 3.4 % (Nov 2026) |
| `consumer_confidence` (+ 7 component series) | 83693NED | −31 (Dec 2026) |
| `producer_confidence` (+ 3 components) | 81234ned | 2.9 (Dec 2026) |
| `bankruptcies`, `companies_bankruptcies` | 82242NED | 302 / 246 (Nov 2026) |
| `labour_force_k`, `employed_k`, `unemployed_k`, `unemployment_rate`, `participation_gross_pct`, `participation_net_pct` | 80590ned | 10,249k / 9,841k / 408k / 4.0 % / 76 % / 73 % |
| `cao_wage_index`, `cao_wage_cost_index`, `cao_wage_yoy` | 85663NED | 131.0 (2020=100), 131.4, 3.6 % |
| `house_price_index`, `house_price_yoy`, `house_avg_sale_price`, `house_sales` | 85773NED | 156.3, 2.3 %, €499,072, 18,886 |
| `gas_price_m3`, `electricity_price_kwh` | 85592NED | €0.746/m³, €0.17/kWh |
| `gov_revenue`, `gov_spending`, `gov_balance`, `gov_debt_emu`, `collective_burden`, `gov_consumption` | 85968NED | €533,964m EMU debt (Q3 2026) |
| `yoy_gdp_growth`, `qoq_gdp_growth`, `yoy_final_expenditure_growth`, `qoq_final_expenditure_growth` | 85880NED | 2.2 % yoy, 0.7 % qoq (Q3 2026) |

Note on `80590ned` column mapping: derived arithmetically against known aggregates
(employed + unemployed = labour force; unemployed / labour force = unemployment rate;
× (x 1000) employment vs 15–75 population = net participation rate).

### Provincial social panel — `data/nl/panel/social_province_year.csv`

20,055 rows, **74 indicators** × 13 regions (NL01 + 12 provinces) × 1995–2026.
Sources: 70072ned *Regionale kerncijfers Nederland* (46 indicators: population,
age bands, origin, urbanisation, births/deaths, migration, households, housing stock,
new dwellings, WOZ, tenure, education, jobs by sector, household income, benefits,
livestock, nitrogen/phosphate excretion, car ownership) plus 85924NED (regional GDP,
jobs), 85036NED (WOZ check), 83648NED (crime), 86453NED (poverty), 85525NED
(education check), 86286NED (housing stock check).

`data/nl/panel/social_province_highfreq.csv`: 3,603 rows, 72 region-series — regional
consumer confidence (83978NED, quarterly 2017→2026), business confidence (85614NED,
monthly 2012→2026, seasonally adjusted, sector total).

### P2 supplement — Eurostat + household debt

`long_term_rate` (Eurostat `irt_lt_mcby_m`, monthly 1990→2026-11; Eurostat API is
reachable where ECB/DNB are not) and four CBS 85162NED series (average mortgage debt,
home value, mortgage debt/woningwaarde, mortgage debt/gross income 2006–2025) bring
the economic panel to **45 series** (see `docs/nl-elections-polls.md`).

### CPB — `data/nl/raw/cpb/cep_2026_indicators.csv`

34 main economic indicators for 2024–2027 from CPB *Central Economic Plan 2026*
(figures page, 12-03-2026), captured from the published HTML table: GDP growth
1.1 / 1.9 / 1.4 / 1.1 (2024–2027), CPI 3.3 / 3.3 / 2.3 / 2.1, unemployment
3.7 / 3.9 / 4.1 / 4.3, EMU balance −0.9 / −1.6 / −2.6 / −1.9, gross debt
43.7 / 42.6 / 45.3 / 45.3. This supplies the P5/P6 validation ranges.

## What was not obtained (recorded gaps)

- **DNB Statistics API**: requires a My DNB / eHerkenning subscription — no headless
  access. Interest rates and household debt therefore fall to P2/P4 (CBS mortgage-rate
  tables end in 2003; options: a DNB subscription, or ECB series if reachable).
- **ECB Data Portal API**: requests from N-1 time out (verified 25-12-2026); not used.
- **Pre-2017 news**: deliberately out of scope (Erik's decision 25-12-2026); news
  ingestion starts 2017 in P3.

## Reproduce

```bash
node scripts/nl/fetch_cbs_catalog.mjs        # 6,033-table catalog → raw/cbs/_catalog.json
node scripts/nl/fetch_cbs.mjs                # 21 table slices → raw/cbs/*.json + manifest
node scripts/nl/fetch_cpb.mjs                # CPB CEP 2026 → raw/cpb/* + manifest
node scripts/nl/build_panels.mjs             # tidy CSVs + summary.json (gates: ≥30 / ≥30)
node scripts/nl/qa_panels.mjs                # qa.json + coverage report
cargo run --release --bin train -- --data data/nl --check   # sha256 verify (23 entries)
```

## CBS OData quirks learned (for the next ingest)

- `$skip=0` makes CBS return HTTP 500 — omit `$skip` entirely on the first page.
- `$select` must use literal commas (`A,B`), not `%2C`-encoded ones (500).
- Long `$filter` URLs with many `or` region clauses fail (500) and can silently return
  a subset; query **one region per request**.
- Keys are space-padded (`'PV20  '`, `'A045600   '`); resolve dimension keys by
  `Title` via the dimension endpoint instead of hard-coding them.
- Some tables return the same rows repeated when a dimension is left unfiltered
  (85614NED: 13,000 rows for 2,340 unique) — always filter every dimension or dedupe.
