# Civis-NL — P5 record: pretrained neural nets

Status: P5 v1 (25-12-2026). Three nets trained offline on real Dutch panels, five seeds
each (median validation-MSE seed kept), checkpoints + manifests in `data/nl/models/`.
Reproduce: `./target/release/train --data data/nl --net all --seed 7`.

Architecture and training code: `src/bin/train_nets.rs` (zero deps, f32, deterministic
splitmix64 RNG, He init, ReLU hidden, linear output, Adam lr 1e-3 wd 1e-4, MSE loss,
batch 16/32, standardisation from train split only). Format in
`data/nl/panel/features.json`; manifest stores shapes, seeds, normalisation, input
sha256s, output sha256 and metrics.

Splits are strict in time: **train ≤ 2023-12-31, validation 2024, test ≥ 2025** (no 2025
or 2026 data touched for fitting or early stopping).

## Model definitions (v1)

**EconomyNet** — 52→128→64→12, 15,820 params. 13 quarterly Dutch series (CBS/DNB: growth
qoq/yoy, CPI, unemployment, 10y rate, consumer & producer confidence, house-price yoy,
house sales, gov balance, EMU debt, bankruptcies, employment) × 4 lags. Target: 4-quarter
change in the first 12. Rules baseline first (damped reversion `kappa*(mu - level)`, μ
and κ fitted on train), net learns the **residual**; per-series shrink α fitted on 2024
validation (ridge toward persistence). Data 2003Q1–2026Q3, n_train 78, n_val 4, n_test 8.

**AgendaNet** — 48→96→64→32, 12,992 params (32 outputs instead of the plan's 16 so
tone is predicted too). Inputs: today's 16 topic shares + 16 tones + 16 seven-day mean
shares from `news_daily.csv` (2017-01-01→2025-03-14); target: next 7-day mean salience
(16) + next 7-day mean tone (16). n_train 2,543, n_val 366, n_test 73.

**OpinionNet** — 16→64→32→15, 3,663 params. Replaces the planned 60 CohortOpinionNets
in v1 (national only). Input: previous national poll's seats for the 15 modelled parties
(/150) + bias; target: poll-to-poll seat delta (/150). Per-party shrink α on 2024 val.
Poll sequence from `polls.csv` 2012-09 onward (NSC excluded), n_train 812, n_val 40,
n_test 76 polls.

Not built in v1 (data not ingested yet): PartyFocusPrior (manifestos/Keuzes in Kaart),
EditorPrior (real front-page choices), cohort nets, CabinetPrior/CensorNet remain on
upstream priors. See `data/nl/panel/features.json`.

## Held-out results (test ≥ 2025)

**EconomyNet** — 1-year-ahead RMSE on 2024–2026 holdout, net vs persistence vs AR(1):

```
series                  net    pers   ar1    vs pers  vs ar1
qoq_gdp_growth          0.347  0.636  0.618   +45%     +44%
yoy_gdp_growth          0.930  1.628  1.706   +43%     +45%
cpi_yoy                 1.025  1.781  1.936   +42%     +47%
unemployment_rate       0.078  0.174  0.222   +55%     +65%
house_price_yoy         6.322  8.382  8.963   +25%     +29%
producer_confidence     2.397  3.025  3.011   +21%     +20%
gov_balance            2782   3142   3038    +11%     +8%
bankruptcies             93.1   96.3   96.9    +3%      +4%
long_term_rate          0.333  0.282  0.325   -18%     -3%
consumer_confidence    11.672 11.129 10.849    -5%     -8%
house_sales            3626   3217   3244    -13%    -12%
gov_debt_emu          22480  22551  21799    +0%     -3%
```
Gate (≥25% better than persistence & AR(1) for inflation, unemployment, GDP growth,
house prices): **met** — CPI +42%, unemployment +55%, GDP qoq +45% / yoy +43%, house
prices +25% (at the line). The net **fails** on the long-term rate, consumer confidence,
house sales and add-zero on debt; those series stay on the rules baseline in the sim.

**AgendaNet** — test (Jan–Mar 2025, 73 days): salience Spearman **0.786** (persistence
0.654) → gate ≥0.70 **met**; tone Pearson **0.506** (persistence 0.187) → gate ≥0.60
**not met** (short by 0.09). Next change: predict tone *change* or add a tone head with
longer training; the checkpoints are usable but tone forecasts should be damped.

**OpinionNet** — test (76 polls 2025–2026): MAE **1.33 seats** for parties ≥4 seats,
1.10 all parties; persistence baseline 1.29 / 1.07. Gate ≤2.5 seats **met**, but the
net does not beat last-poll persistence (alphas are small: the model has learned to
mostly trust the previous poll, which is the right behaviour on this data).

## Runtime

`--net all` (5 seeds × 3 nets) ≈ 8 min single-threaded release on this host; Economy
26 s, Opinion 20 s, Agenda ~4 min. Peak RSS < 100 MB. Checkpoints are tiny
(63 KB + 52 KB + 15 KB).
