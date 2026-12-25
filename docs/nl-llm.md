# Civis-NL — optional LLM narrator (news + bill texts)

## What it does

When enabled, the simulation calls an operator-configured **OpenAI-compatible** endpoint
to write:

- **News stories** — fresh Dutch headlines + two/three-paragraph bodies based on the day's
  actual state: cabinet and coalition, polling with party leaders, economy (growth,
  inflation, unemployment, debt), sentiment (anger, unrest, press trust, press freedom,
  democracy, turnout), active control-centre directives, today's headlines and recent bills.
  The prompt asks for varied topics and tone (not everything negative), concrete invented
  citizens/spokespeople, and real party-leader/PM names from the state. Output is a strict
  JSON array (`topic`, `tone`, `headline`, `body`).
- **Bill texts** — on each legislative day (every 10 days), a realistic Dutch law name plus
  a one-line explanation (e.g. `Wet betaalbare huur — maximumprijs voor middenhuurwoningen`)
  replaces the procedural "Cabinet Housing bill (…)" title. Appears in the bills list,
  journal, logs and the House-passed news headline.

Everything else (editor learning, citizen reading, votes, Senate review) is unchanged: LLM
stories are ordinary `Story` records, so they move trust/anger/support exactly like corpus
stories. Bill titles are cosmetic text on a real `Bill`.

## How it is wired (no Rust dependencies)

- `src/llm.rs`: settings (`<run_dir>/llm.json`, mode 0600), URL normalisation
  (`…/v1` → `…/v1/chat/completions`), a `curl`-based `complete()` (TLS/redirects handled by
  the system curl on the host), robust JSON extraction from fenced/prose replies, input
  cleaning, a tiny `test_call`.
- **Asynchronous news**: at the end of each day tick, if enabled and due
  (`day % cadence_days == 0`), a background thread requests one batch (`stories`, 1–4);
  replies are collected on the next tick. Stories go into `llm_queue`, are offered to the
  editor and get a **guaranteed slot** (second story, or lead when empty) so they actually
  print; they stay queued up to 7 days or until printed, then drop.
- **Synchronous bill titles** only on legislative days (max 15 s timeout), falling back to
  the procedural title on any error.
- Settings are reloaded every day, so saving in the Settings panel takes effect on the
  next tick without restarting the service. Reset archives outputs but leaves `llm.json`
  in place (settings survive a reset).
- If the endpoint errors, the last error is shown in Settings and the procedural newsroom
  continues untouched. With no `llm.json` / disabled, behaviour and determinism are exactly
  as before (bit-for-bit reproducible; all tests run without LLM).

## Settings panel (web UI)

New **Settings** tab: endpoint URL, model, API key (write-only password field), enable
checkbox, temperature (0–1.5), cadence ("generate news every 1/2/3/5 days"), stories per
batch (1–4), **Save settings**, **Test connection**, **Remove stored key**, plus server
status (active/configured, key stored, endpoint, model, generated count, in-flight indicator,
last error). The form is built once like the Control centre, so the 8 s refresh never wipes
selections.

Security notes:
- The API key is stored server-side in `<run_dir>/llm.json` (0600) and is never returned by
  `GET /api/llm` or embedded in `state.json` — the UI only learns `key_set`.
- A stored key is **bound to the endpoint it was saved for**: changing the endpoint without
  re-entering the key clears it, so a stranger on the public page cannot redirect the key
  to their own host. (The page itself is unauthenticated like the rest of the demo
  controls.)
- The key travels only in the `Authorization: Bearer` header to the configured URL (passed
  to curl as an argument on the local host).

## HTTP API

- `GET /api/llm` → public settings (no key).
- `POST /api/llm` → save `{endpoint, api_key, model, enabled, temperature, cadence_days, stories, clear_key}`;
  empty `api_key` keeps the stored key unless the endpoint changed.
- `POST /api/llm/test` → tests the merged draft settings (one 8-token completion) without
  saving; returns `{ok, reply, chat_url}` or `{ok:false, error}`.
- `state.json` gains `"llm": {enabled, configured, key_set, endpoint, model, temperature,
  cadence_days, stories, last_error, generated, pending, last_day}`.

## "Less deterministic, really dynamical"

- LLM mode introduces genuine non-determinism: temperature (default 0.9), a random nonce in
  every prompt, and prompts grounded in the live day (directives, polls, economy, sentiment,
  today's front page, recent bills) so stories evolve with the world instead of replaying
  the corpus. Generated headlines then enter the same sentiment loop (anger/hope/trust) and
  feed back into editor learning.
- Disabling the LLM returns to the deterministic seeded model (reset stays bit-for-bit).

## Verified (25-12-2026)

- `cargo test --release`: 37 + 5 pass (new LLM tests: settings roundtrip + key masking,
  endpoint-change drops stored key, JSON extraction from fenced replies, cleaning, unconfigured fail-soft).
- End-to-end against a local mock OpenAI server (news + bill prompts): 23 days live →
  22 stories generated, 19/23 editions carried an LLM story (guaranteed slot), bills titled
  `Wet betaalbare huur — maximumprijs voor middenhuurwoningen`, `/api/llm` never reveals the
  key, `/api/llm/test` returns `{"ok":true,"reply":"OK"}`.
- Real-browser test of the Settings tab: fill, Test → "Connection OK", Save → configured,
  form survives multiple 8 s render cycles; status shows generated count rising.
- Deployed to n1; live instance has no `llm.json` → disabled, deterministic as before.

## Notes / limits

- HTTPS is done by `curl` (installed on n1); the Rust binary stays dependency-free.
- One outstanding news request at a time; a slow endpoint just means the next batch is
  queued after the reply (no day-loop blocking).
- Multi-provider quirks: endpoint must speak `/chat/completions` with `max_tokens`; some
  reasoning models may need a larger token budget for the 1,200-token news request.

## Headline effects overview (structured, headlines only)

Every printed headline gets a structured entry in `state.json["news_effects"]` (latest 100)
and in the Gazette tab card **Headline effects — structured overview**. Each entry is
headline-only (no body) with:

- **topic** (16-issue index name), **direction** (`Worsens` / `Eases` / `Mixed`; LLM stories
  return `direction` explicitly, else inferred from tone; directive threads use the
  directive direction), **region** (province name or `National`; LLM stories return
  `region` 0–11 or −1, else a province named in the headline; directive scope otherwise),
  and **source** (`LLM` / `Directive` / `Newsroom`).
- **KPI impact**: day-over-day change for the day the headline ran — approval (pp), trust in
  government / press (pp), anger, unrest, turnout, confidence, growth, unemployment (pp),
  press freedom & democracy (points), Gazette subscribers (count), plus the three largest
  party-poll movers (pp). Association, not causation — the values are shared by the
  edition's headlines. Shown as compact chips; today's edition expanded, the previous five
  days collapsible.

LLM prompt now asks for `direction` (+1 worsens / −1 improves / 0 mixed) and `region`
(0–11 or −1) alongside `topic`, `tone`, `headline`, `body`; province indexes are listed in
the prompt. LLM failures/timeouts unchanged (fallback to procedural; reasoning-friendly
budgets: 15,000 tokens, 300 s news / 120 s bill, raised per operator request).

### Titles only + low reasoning effort (follow-up)

- News requests ask for **headlines only** (no article text): JSON array of
  `{topic, tone, direction, region, headline}`. Stored stories have an empty body; the
  Gazette prints the headline, and the structured overview shows metadata + KPI block.
- Bill requests ask for the law title only (max 12 words, no explanation).
- Every completion sends `"reasoning_effort": "low"`; if a provider rejects that field the
  request is retried once without it. Planning for 15k tokens still applies as the ceiling.

