# Civis-NL — P6 record: integration, validation, deployment (25-12-2026)

Status: P6 partial. Checkpoints are loaded by the simulator; 365-day multi-seed runs and
an ablation pass the simulation gates except the effective-number-of-parties band (see
below). Deployed on N-1 at `http://100.91.140.74:8788`; public
`civis-nl.flugbahn.space` still needs a Cloudflare DNS record and origin certificate.

## Checkpoint integration

- `src/checkpoint.rs` (zero-dep CVNL loader): verifies each weights sha256 against its
  manifest, rebuilds layers, stores normalisation vectors; `NetBank::load_dir` loads
  economy/agenda/opinion if present. Logged at day 0 in `learning.jsonl`
  (`{"event":"pretrained","nets":[...sha256...]}`; empty list when ablated).
- CLI: `--pretrained DIR` (default `data/nl/models` when present), `--no-pretrained`
  (ablation), existing `--freeze-nets` unchanged.
- **Economy hook**: the sim keeps a 4-quarter history of the 13 EconomyNet features
  (seeded from the Nov/Q3-2026 panel constants `ECON_HIST_INIT`), rewritten each 90 days
  from the simulated state (growth, inflation, unemployment, debt, confidence); the net
  predicts the 4-quarter residual, `change = kappa*(mu - level) + alpha*residual`, and
  the sim applies a damped (0.5), clipped drift to the economy's growth, inflation and
  unemployment targets. Agenda/Opinion checkpoints are loaded/verified but not yet wired
  into the paper/party decisions.
- Verified live: `learning.jsonl` day 0 records economy `8a54e4ee…`, agenda `5ca079ab…`,
  opinion `359ecf5d…`.

## Simulation gates — 365 days, population 1000, seeds 1–5

`node scripts/nl/validate_sim.mjs --days 365 --pop 1000 --seeds 1,2,3,4,5`
(`runs/validate/sim_validation.json`):

| Gate | Target | Pretrained | Baseline (`--no-pretrained`) |
|---|---|---|---|
| Approval range | 20–65 % | 27.0–49.9 (mean last 29.4) | 27.6–49.9 (mean last 29.2) |
| Government survival | survives or falls ordinarily | 5/5 | 5/5 |
| Turnout | 75–85 % | 77.1 | 77.1 |
| Party share range | 0–40 % | max 0.20, min 0.01 | same |
| Bills | — | 11 passed / 0 failed | 11 / 0 |
| ENP | 7–9 | 9.63 | 9.63 |

**ENP note:** the 7–9 band was derived from the 2025 *election* result (8.16). The
simulation's poll baseline is the Nov-2026 Peilingwijzer average, whose ENP is **9.48**;
the sim holds 9.63 (matching its seed) rather than drifting to the 15-party uniform
ceiling (14+). Closing the gap to 7–9 would require seeding from the election result
rather than current polls — a modelling choice for Erik.

Ablation: approval trajectories differ by <1 pt; the EconomyNet drift is clipped to
±1–2 pp and damped, so the pretrained vs baseline difference is small by design.

### Calibration fixes made to pass the gates

- **Citizen positions** anchored on a party drawn from the support baseline (noise σ 7),
  with 93 % habitual party ID; this reproduces the Dutch baseline distribution
  (initial support: PRO 18.8 %, PVV 13.0 %, JA21 11.8 %, D66 10.3 %, VVD 9.0 %, …) instead
  of collapsing to near-uniform with 15 parties (softmax temperature 0.35 → 0.10).
- **Policy starts** at 0.70·agreement + 0.30·50 so the cabinet has an agenda; bills
  previously never triggered (policy equal to agreement meant zero distance).
- **Opposition support** threshold widened (chamber +4, senate +3 distance units) so a
  66-seat minority cabinet can pass legislation; 11 bills/year.
- Turnout base 0.55 → 0.58 (mean turnout 74.1 → 77.1 %).

## Deployment

- `n1` (`deluxhost-n1`, 100.91.140.74): `/opt/civis-nl/{bin,data/nl/{scenario,models,corpus}}`
  (3.5 MB), systemd `civis-nl.service` (StateDirectory `/var/lib/civis-nl`, port 8788,
  bind 100.91.140.74, day-seconds 8.571, seed 2026, limited 400M/180 % CPU).
- Verified: `curl /` → 200, 29 KB page (masthead “De Civis Gazette”, NL labels in
  `web.rs`/`press.rs`); `/api/state` → day 2, 15 parties, regions Groningen/Friesland/
  Drenthe/Flevoland, government D66–VVD–CDA, approval 49.25.
- **Public site:** `https://civis-nl.flugbahn.space` is live (verified 200, valid TLS,
  `/api/state` day 64, 15 parties, 12 provinces, D66–VVD–CDA). Setup: Cloudflare A record
  `civis-nl` → 46.34.3.206 (proxied, zone 91c6ddaa4e259a95a55b5cd13f992ce4), Cloudflare
  Origin CA cert issued via API for the exact name (expires 2041), installed as
  `/etc/caddy/certs/civis-nl.flugbahn.space.{pem,key}` (caddy:caddy 640) and a Caddy
  block on x-3 mirroring `civis.flugbahn.space` → `100.91.140.74:8788`.

## Still open from the plan

- 2025 election in-sim replay (seed 2025-08-01, run to election day, MAE ≤3 seats).
- Wire OpinionNet/AgendaNet into party/editor decisions; cohort nets; PartyFocusPrior and
  EditorPrior (need manifesto / front-page data).
- Public vhost for `civis-nl.flugbahn.space`.
