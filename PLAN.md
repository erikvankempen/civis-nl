# Civis — design plan

Working title: **Civis**. A small fictional democracy simulated one day at a time, in Rust,
running on N-1. One national newspaper is the window through which the population — and the
observer — sees politics, and the government can try to close that window.

**Author:** Bartholomeus van Eynthoven
**Status:** proposal, 2026-12-25. No code written yet.

---

## 1. Premise and goals

**The country.** The Republic of Civis: 380,000 inhabitants, six regions, 30 municipalities.
A parliamentary democracy with a bicameral legislature, a prime minister and a 12-person
cabinet, and a symbolic king (King Alderic II, House of Aldermere, reign since 2004).

- **Chamber of Deputies** — 120 seats, directly elected every 4 years in a
  single nationwide constituency by proportional representation from party lists:
  one national list per party, no threshold, D'Hondt, and a preference vote
  — the voter picks one list and may mark one candidate on it. A candidate with at least
  25% of the national quota (electoral quota = valid votes / 120) is guaranteed a seat, and
  preference votes reorder each list's seats. Every MP is an individual with a home region,
  a local profile and a loyalty score.
- **Senate of the Regions** — 36 seats, 6 per region, chosen by regional
  electors. Each region elects a 45-member Regional Council by PR every 4 years, two years
  after the Chamber election (a midterm regional vote); each Regional Council then elects
  its region's 6 senators by PR (D'Hondt) to serve 4 years. The Senate therefore has its own
  electoral clock and reflects regional rather than only national sentiment. It can amend
  and delay ordinary bills (suspensive veto overridable by an absolute majority of the
  Chamber after 30 days), and has an absolute veto on constitutional and regional matters.
- **Government** — prime minister plus 12 ministers (Finance; Interior & Kingdom;
  Foreign Affairs; Defence; Justice & Security; Health; Education & Science; Housing &
  Spatial Planning; Climate & Energy; Agriculture & Nature; Social Affairs & Employment;
  Infrastructure & Media). The government needs a majority of 61 in the Chamber to take
  office and to pass a budget; it can also be a minority government with a confidence-and-
  supply pact.
- **Monarchy** — the King appoints the informateur and formateur, assents to laws, opens
  parliament and gives a Christmas speech. He has reserve powers (refusing assent,
  dissolving the Chamber) that are almost never used; using one costs "crown legitimacy"
  and can trigger a constitutional crisis. A symbolic actor with real weight only if others
  break the rules.
- **The newspaper** — *The Civis Gazette*, an independent daily with a trust as owner, ~60k
  paying subscribers and ~190k weekly reach. It is the only systematic source of political
  news. The government has a toolkit to pressure, censor or capture it; the population only
  learns what the Gazette prints, plus what it hears from neighbours and what it lives
  through.

**Starting state (1 January 2027, configurable).** A free democracy: Democracy Index ~78,
Press Freedom ~80, seven parties with 2026-ish support, a CDU–FL minority coalition or a
caretaker government depending on the chosen scenario. Everything after that is emergent.

**Goals**

1. Make the whole political system — opinion, parties, elections, coalition formation,
   legislation, policy outcomes, the press, censorship, and democratic backsliding — interact
   in one day-by-day, reproducible simulation.
2. Every important actor learns: parties, cabinet, newspaper editor and censor directorate
   each own a genuinely larger neural network than Tithe's (two hidden layers, tens of
   thousands of parameters, full backprop + policy-gradient learning), and a bank of
   population-forecast nets learns how the public responds. 4,000 explicit citizens are
   simulated by fast transparent rules so the system stays within N-1's RAM.
3. The product is readable: each simulated day produces a newspaper edition in which the
   simulation is visible, plus a journal and data files for the operator.
4. It runs unattended on N-1 (2 vCPU, 929 MB RAM, ~13 GB free disk) as a live newspaper
   service, and fast enough for multi-seed experiments.

**Non-goals.** No geographical arena; no real-country replica; no LLM generation (all text is
templated Rust); no research-grade econometrics (a plausible, transparent model is enough);
no external dependencies if avoidable.

**What success looks like.** A reader can follow a story over months: a minister's scandal,
the Gazette's decision to publish, a censorship order, a blank column, anger in Southmark, the
Senate blocking a bill, a coalition collapse, an early election, a party learning to campaign
on fear, and a Democracy Index that starts at 78 and may not stay there.

---

## 2. Time and the daily loop

- **Tick = one day.** Calendar with weekdays, months, seasons, a 4-year electoral cycle,
  annual budget in October, weekly polling, weekly cabinet meeting, Tue–Thu parliamentary
  sittings, Mon–Sat newspaper editions.
- **Pace.** Live service default: 1 in-world day = 120 real seconds (an electoral term in
  about two real days). Experiment mode: up to 30–60 days/sec (`--rate`); `--fast` skips the
  live pause and the dashboard.
- **Seed discipline.** One run seed; every subsystem and entity gets its own RNG stream
  derived from `(seed, subsystem_id, entity_id, day)`, so runs replay identically and
  subsystems don't interfere through RNG order.

Each day runs in six stages:

1. **Dawn.** Resolve scheduled events (bills on the order paper, court cases, data releases,
   debates, budget deadlines, election day). Advance the economy one step. Apply shocks.
   Update scandals, investigations, petitions and protests. File the day's foreign events
   to the wire and foreign channels.
2. **The newspaper is made.** Events are turned into story candidates. The editor network
   selects the front page and inside pages, framing, tone and omissions. The press office /
   Communications Directorate can demand changes (pre-publication) or issue takedown notices
   (post-publication). The edition is written to disk and becomes the citizens' input.
3. **Citizens read.** Each of 4,000 citizens reads a self-selected handful of stories
   according to media diet, attention and taste; updates salience, beliefs, leader/party
   affinities, mood and media trust; talks with two sampled social ties; compares coverage
   with lived experience and with what peers say; notices (sometimes) what is missing.
4. **Politics happens.** Parliament votes; committees meet; ministers implement; cabinet
   meets (Tuesdays); party leaders and the strategy nets act; opposition motions; the King
   does his weekly audience; the censor directorate chooses its posture.
5. **Evening.** Weekly poll (Mondays) or election count; newspaper site traffic and finances;
   update indices; check triggers: no-confidence, coalition withdrawal, budget failure,
   censure, resignation, dissolution, scandal rupture, protest escalation.
6. **Night.** Score the day for each neural actor; store experience; at a set cadence run
   PPO updates (parties, cabinet, editor, censor) and supervised updates (cohort forecast
   nets); write the day's journal and JSONL; snapshot at intervals.

The newspaper is both the citizens' input and the human-facing output. The truth desk is for
the operator only.

---

## 3. Population and political sentiment

**Representation.** 4,000 explicit micro-citizens with sampling weights summing to ~380,000
(weight ≈ 95), stratified by region, age, education and income. Every statistic the political
system reacts to is the weighted aggregate; election results are the weighted micro-
population tally plus a small national sampling error, with regional breakdowns used for
reporting and for regional council elections. 4,000 is small enough for milliseconds per
day in Rust and large enough for a 3% poll to be noisy in the right way.

**What a citizen is**

- Demographics: age band, sex, education (4), income decile, sector (11), employment status,
  union membership, housing tenure (rent/owner/social), parents, region, municipality,
  religion, migration background.
- Media habit: paper subscriber, occasional reader, online-only, social-first, TV-only,
  attention level; trust in the Gazette (0–100); access to foreign radio and the foreign
  internet (unless jammed or blocked).
- Personality and predispositions: five traits (openness, conscientiousness, extraversion,
  agreeableness, neuroticism), authority orientation, risk tolerance, altruism; 8 political
  predisposition axes.
- Political state: 16 issue salience weights; party affinity for each party; leader warmth;
  7 ideological positions; party identification strength; habit vote; mood vector (joy,
  hope, fear, anger, sadness, trust, disgust, contempt, optimism, loneliness); trust in
  government, parliament, press, King, courts; satisfaction with democracy; pocketbook
  perception; national economic perception; knowledge of issues; censorship-awareness.
- Memory: the last ~40 stories seen with tone/frame/credibility and decay; a small set of
  long-term beliefs; rumour exposure.
- Social network: 8 ties (family, work, community, online), built with homophily and some
  weak ties. Each day two ties are sampled for conversation.

**Daily sentiment update**

1. *Selection.* Each citizen sees the edition's articles and picks k = 1–7 by attention ×
   topic interest (salience + personality) × position on the page × headline style. Sub-
   scribers see more; social-first citizens see the paper's social posts plus peer-forwarded
   stories.
2. *Processing.* Each story carries topics, tone, frame (economic, rights, security, moral,
   competence, human interest, conflict), credibility and actors. Exposure updates salience
   of its topics, evaluations of the actors it mentions, mood (calibrated to trait and
   prior mood), and (for competence/economy stories) national and pocketbook expectations.
   Effects shrink with repetition; hostile-media correction makes people discount sources
   they already distrust; a surprising, corroborated story breaks through regardless.
3. *Experience.* Household income, rent, job security, waiting lists, school quality,
   crime, pollution and the local economy update lived reality with lag. Lived reality is
   the anchor against which news is judged.
4. *Conversation.* Each sampled tie can pass on a salient story or mood; the listener
   weights it by trust in the speaker and similarity. Suppressed stories spread as rumour
   along these edges, weaker and less accurate.
5. *Appraisal.* Mood drifts toward personality baseline with a persistence term; shocks
   from news and life are added. Trust in institutions moves slowly; anger and fear spike
   and decay. Satisfaction with democracy combines trust, perceived responsiveness and
   regret.
6. *Notice.* If an issue the citizen experiences is absent from coverage, or a peer knows
   something the paper doesn't, or the paper has visible blanks, or a foreign/online channel
   reports what was missing, the citizen updates suspicion: media trust falls, and if the
   discrepancy is repeated, government trust falls and "hidden truth" belief rises. The
   probability of noticing is higher for the educated, the well-connected, people hurt by
   the suppressed issue, and members of affected groups.
7. *Vote formation* is continuous: party affinities are a soft function of ideological
   proximity (weighted by salience), leader warmth, pocketbook, incumbency, habit, campaign
   contact and local roots. On election day, affinities become a softmax choice with a
   turnout cost/benefit model (duty, anger, close race, salience, lowering-cost policies).
   Strategic voting is weak under PR; a small bandwagon follows published polls.

**Outputs of the population layer.** Weighted party support and issue salience, mood
aggregates, trust indices, protest propensity by region, consumer confidence, and the vote.
Weekly Gazette poll: 1,000 weighted respondents, ±3%, plus a house effect; parties' private
polls are noisier and depend on money.

---

## 4. Parties, campaigns and elections

**Founding parties.** Seven, each with a base, a home region, a vector on 16 issues, internal
factions, a leader (with latent charisma, competence, integrity, authoritarianism,
energy), members, activists, money, and a party machine score by region.

- **Christian Democratic Union (CDU)** — Christian-democratic centre-right; farmers, small
  business, churchgoing, Northmark and Campine; pro-Union.
- **Social Democratic Party (SDP)** — social-democratic; unions, public sector, urban
  workers; strong in Crownburg and Southmark.
- **Free Liberals (FL)** — classical/market liberal; educated urban professionals;
  free trade, civil liberties.
- **Green Alternative (GA)** — green-left; students, urban professionals, Sandcoast and
  Crownburg; climate and minorities.
- **People's Party for Renewal (PPR)** — national-populist, anti-immigration, anti-elite,
  plebiscitary; peri-urban Southmark and Campine; the party with the shortest road to
  backsliding.
- **Regional Alliance (RA)** — regionalist, centre-right; Lindenwold first; seeks more
  autonomy, federal reform.
- **Workers' Front (WF)** — left-socialist; low-income tenants, precarious workers; strong
  redistribution and anti-austerity.

**Party dynamics**

- **Platforms** move slowly between elections and faster during campaigns, pulled by polls,
  activists, factions and coalition experience; large moves carry a credibility cost
  ("flip-flop") that the newspaper can expose and opponents can attack.
- **Leaders** are chosen by MPs and members; survive by results, poll standing and internal
  dissent; can be challenged after a bad election, a scandal or a long slump. Each leader
  has traits that campaigns and debates train/erode (competence perception, trust).
- **Factions** (2–4 per party, e.g. CDU Christian-social vs agrarian; SDP union vs
  professionals; PPR moderates vs radical wing) hold positions and can split if pushed far
  enough; a split founds a new party with a share of MPs, members and money. New parties can
  also emerge from sustained grievance (populist entrepreneurs) when a mass of voters is
  unrepresented for long enough.
- **Members and money** matter: dues, state subsidy per seat and vote, donations (with
  limits and conflict-of-interest risk), campaign spending, ad buys, staff, ground game.

**Party birth, splits and mergers (a living party system)**

- **Splits.** Each faction has strength, ideological distance from the leader, candidate-list
  grievances and personal ambitions. A split is triggered when a faction's utility of staying
  drops below its utility of leaving for several weeks: e.g. the leader seats a rival above
  its people, a coalition agreement betrays a core issue, a scandal, a regional list
  grievance, or a leadership defeat. Two or more MPs declare a new party; they take their
  seats (floor-crossing is legal here), a share of members, activists, regional machine and
  donors proportionate to their faction strength, and found a new brand. The parent keeps its
  name, organisation and remaining MPs. The new party's strategy net is a warm-start copy of
  the parent's with small noise (or fresh if the split is anti-strategy), then learns. A split
  can also happen without a new party (a faction simply revolts or a leader is deposed).
- **New parties from outside.** Founders appear when a grievance or cleavage is unrepresented
  for long enough: a charismatic local notable, a union, a church movement, a housing or
  pension movement, a single-issue campaign, a digital-liberties group, a regional movement.
  Each founder needs a platform (16 axes), a leader, 1,000 voter signatures for ballot access
  (the ballot-access rule is separate from the seat threshold; no seat threshold), and some
  money, members or media attention. They start with a fresh strategy net. With no threshold,
  a well-covered new party enters the Chamber on roughly 0.7% of the vote; the hard part is
  signatures, coverage (the editor decides whether to cover it), money and internal survival.
  The newspaper can make or ignore a new party.
- **Mergers and alliances.** Parties with near-identical platforms and poor poll standing can
  merge (one brand, shared lists, the smaller party's net retired) or conclude a list
  combination — pooling remainder votes at an election without merging — and later fall out.
  Coalition partners can become allies and eventually merge; a merged party inherits the
  members, debts and factions.
- **Death.** A party with no seats, no money and no members can be dissolved; a leadership
  takeover or rebranding can kill the old brand (e.g. a PPR anti-strategy rebellion or a CDU
  split of its agrarian wing). Old names can be revived by founders.
- **What it costs the rest of the system.** New actors appear in the party array, the editor's
  coverage choices, the coalition search, the ballot and the poll; their MPs need seat
  allocation and a fresh MP record; the cohort forecast nets see them as a new party (an
  unseen label) and need a few weeks of data before their support predictions are meaningful.
  Faction and split bookkeeping lives in `parties.rs`; the Electoral Commission registers
  founders and signatures.
- **Candidate lists**: one national list per party, compiled from regional clusters of
  candidates with local roots, faction balance, sitting MPs, popular local figures and
  diversity of profile. The list order is the leadership's choice; individuals can run a
  preference campaign for their own spot; a candidate who gathers 25% of the national quota
  in preference votes is guaranteed a seat and jumps the queue.

**Campaigns.** A 45-day regulated period before election day, fought nationally. Daily the
party strategy net chooses: two or three focus issues (what its MPs and ads talk about), tone
(hope/fear/competence/anger), target (which rival to attack), coalition openness (a message
and a post-election posture), ad spend and where, regional visits and rallies, and debate
strategy. Three televised debates update perceived competence and warmth with noise; rallies
and spending move regional salience and candidate preference; the Gazette decides how much
to cover each party and how. A campaign can matter: late swings, polling error (including
shy-PPR bias), and turnout differentials. The same machine runs the smaller regional
campaigns (regional parties, local lists, national parties' regional slates), where regional
issues and local notables carry more weight.

**Chamber election mechanics (national list PR).** One nationwide count of the
weighted citizen votes. Every voter picks a party list and may mark one candidate on that
list (a preference vote); a part of voters simply backs the list leader. Seats: there is no
threshold — every list competes, and D'Hondt divides the 120 seats directly (a single seat
costs roughly 0.6–0.8% of the vote). Optional list combinations (alliances that pool
remainders) are a party decision with a cost in coalition signalling. Within each list, seats
go in list order, except that candidates with preference votes ≥ 25% of the electoral quota are
seated first in order of their preference votes, pushing the rest down. Preference-vote
totals are driven by local roots, regional fame, incumbency, faction and preference
campaigns. Election night: national seat table, swings, turnout and results by region
(reported, not apportioned), preference-vote upsets, leaders' fortunes, the full 120 MPs and
immediate leadership challenges.

**Regional elections and the Senate.** Two years after a Chamber election (on a fixed
midterm date that survives snap elections), voters in each of the six regions elect a
45-member Regional Council by PR from regional lists — national parties' regional slates
plus the Regional Alliance and local lists; no threshold, the same as the Chamber. Regional
elections are second-order: the national government's midterm standing and regional mood
matter, while regional identity, local services and local notables count for more than in a
national vote. Those midterm results are the Senate's electorate: within 60 days each
Regional Council elects its region's 6 senators by D'Hondt from candidate lists (sitting
senators may be re-nominated; council members may stand). The 36 senators serve 4 years or
until the next regional election; a midterm swing can cost the government its Senate
majority. Election night produces the council composition per region, the 36 new senators,
and the Senate's new balance — often the first time a government discovers it cannot pass
its programme.

---

## 5. Government formation and government

**Formation (up to ~150 days, minted in real time and in the newspaper)**

1. The King appoints an **informateur** — normally the leader of the largest party, but a
   neutral senator or a smaller party's leader if the largest is blocked (scripted with a
   small preference for dispatch).
2. Informateur's search: enumerate plausible coalitions with ≥ 61 seats (minimum-winning
   and some surplus candidates, plus minority government with a confidence-and-supply pact).
   For each, compute a compromise platform (salience-weighted bargaining positions for the 16
   issues), ministry allocation by seat share, PM from the largest party, and each party's
   utility: policy win, office, coalition chemistry (past conflicts and affinity between
   leaders), electoral risk (party net forecasts), red lines. Each party's strategy net sets
   its opening demand and openness; the informateur proposes; parties accept or walk.
3. Under a deadline (14 days per informateur, 3 attempts) a cabinet forms — or the King
   dissolves and calls new elections; or, rarely, a technocratic caretaker is appointed as
   a constitutional bridge.
4. **Coalition agreement**: written at day 0 with the 16 issue compromise, budget lines,
   top 15 priorities and coalition discipline expectations. It is a real document, stored
   and published (partly or in full depending on the actors' transparency).
5. **Investiture vote** in the Chamber; the PM reads the programme; majority holds.
6. **Cabinet** of 12. Portfolios are allocated by coalition arithmetic; each party picks from
   its MPs and allies. Each minister has competence, integrity, ambitions, a faction and a
   local base (pork opportunities). Party leaders who don't take a ministry stay party boss.

**Governing**

- Weekly cabinet meeting: agenda from the cabinet/PM net (priorities, concessions, budget
  tilt, coercive temptations). Collective responsibility; leaks to the Gazette; coalition
  conflict tracked per issue and overall.
- Legislation: ministers and civil service draft bills (16 policy axes and budget); committee
  stage with amendments; Chamber vote with party whips (free votes on moral issues; rebels
  cost party unity); Senate; royal assent; implementation with capacity lag.
- Budget each October: Finance Ministry draft, coalition negotiation, lower-house vote
  (confidence-carrying), Senate amendments/rejection, fall-back continuing resolution and
  shutdown costs if it fails.
- Scrutiny: questions, motions, committees (reduced to real votes when they bite), censure,
  judicial review, audit reports and press investigations.
- Fall: coalition party withdrawal, lost confidence vote, budget defeat, PM resignation,
  death of a key figure (rare), or early election called for advantage. King's dissolution.
  Caretaker government can only act routinely until a new cabinet or election.
- Coalition management: each day, coalition tensions accumulate from policy concessions,
  press attacks, scandals and regional issues; a partner whose leader net decides the cost
  of staying exceeds the cost of leaving pulls out, or uses the threat to extract deals.

**The King.** Scripted and ceremonial: appoints the informateur/formateur on advice, signs
bills, reads the Throne Speech (scripted priorities; small salience effect), holds weekly
audiences, receives ministers, makes state visits, and gives a Christmas speech (calibrated
to a calm, unifying tone; the newspaper covers it). Reserve powers — refuse assent or refuse
dissolution — are only considered when government acts unconstitutionally; using them costs
crown legitimacy and feeds a crisis. The King never owns a neural net.

---

## 6. Parliament, policy, economy, and backsliding

**Parliament.** 120 MPs and 36 senators. Each MP: party, home region, local profile, faction,
loyalty, popularity, attendance, committee posts, ambition, integrity, wealth/side income.
Whips vote the line on most bills; free votes on designated moral/regional issues; individual
rebels with local pressure; floor-crossing possible after a platform split. Senators are
chosen by the Regional Councils and answer to them; they carry their region's interests more
openly than MPs do, are less bound by the national party whip on regional matters, and can
use a suspensive veto to send a bill back to the Chamber or exact a price for it.

**Policy space.** 16 axes, each 0–100 (0 = one pole, 100 = the other):

1 income tax progressivity · 2 welfare generosity · 3 healthcare · 4 education ·
5 pensions & elderly · 6 housing & rents · 7 immigration openness · 8 integration/culture ·
9 climate & energy · 10 agriculture & rural · 11 defence & foreign alignment ·
12 law-and-order toughness · 13 civil liberties & privacy · 14 regional autonomy ·
15 data & innovation policy · 16 infrastructure & transport

The 2027 status quo is a starting vector. The actual government policy is a weighted moving
target: laws move it, implementation dilutes it by civil-service capacity, and courts can
strike parts down. The budget has 12 spending lines (matching the ministries, with Health,
Education, Defence, Infrastructure etc. scaled) and six revenue levers (income tax brackets,
VAT, corporate tax, excise/carbon, property tax, social contributions).

**Economy.** A small open economy with quarterly releases, daily expectations. State: GDP and
potential, output gap, unemployment, employment by sector, inflation and expectations,
real disposable income by quintile, interest rate (independent Central Bank, Taylor rule,
can be pressured), exchange rate and sovereign yield, debt/GDP, public deficit, foreign
demand, trade balance, confidence. Policy shocks propagate with 3–24 month lags and
distributional incidence (who gains/loses by income, sector, age, region). Each citizen's
lived experience is drawn from their group's incidence plus local public services, housing
costs and commuting. Calibrated to plausible ranges; exact equations live in
`docs/model.md` and are tested for sign and magnitude.

**Lived effects.** Health waits, schooling, housing stress, benefits, wages, taxes, crime,
pollution, transport, pensions and immigration numbers all feed citizens' lived state and
the issue salience machinery. The newspaper's coverage may make people see or miss these.

**Constitutional layer and backsliding.** A Constitutional Court (7 judges, 12-year terms,
appointed by the coalition on rotation), a Central Bank, Civil Service, Electoral Commission,
Audit Office and Statistics Office. A government can propose and pass laws that pressure,
pack or circumvent these institutions. A ladder of illiberal actions: attack the press,
weaken public broadcasting, tamper with election law (introducing a threshold, list rules, the
electoral commission, regional council boundaries), pack the courts,
pressure the civil service or statistics, restrict assembly/association, change term limits
or presidential-style powers. Each step has veto players (Senate, courts, public opinion,
protests, King, Union/international), and each step is visible to the newspaper and hence
to citizens in proportion to its coverage. A **Democracy Index** (0–100) tracks five
components — free elections, press freedom, judicial independence, checks & balances, civil
liberties & participation; labels: ≥70 free democracy, 50–69 hazy democracy, 30–49 hybrid,
<30 authoritarian. It starts at 78 and can move both ways. **Press Freedom** is its own index
(0–100) driven by censorship tools, self-censorship, ownership and lawsuits. External costs:
foreign confidence, trade, international verdicts, capital flight.

**Civil society.** Unions (membership, wage bargaining days, strikes), employers' federation,
churches, environmental and civil-rights NGOs, student groups. They can mobilise supporters,
give the Gazette stories and leaks, lobby parliament and protest. **Protests** are a
threshold cascade over the social network (anger × salience × injustice × triggering event,
amplified by number of early joiners, damped by repression and fear), with marches, strikes,
riots and counter-protests. Petitions: 15,000 signatures forces a debate. A government can
call a consultative referendum (risky), or a citizens' initiative can trigger one.

**Scandals and investigations.** Ministers' and parties' side dealings, conflicts of
interest, procurement, subsidies and donations create hidden "dirt" (seriousness, source).
Journalists investigate; leaks appear from opponents, civil servants, whistleblowers or
victims. The paper's editor decides whether to run the story, as it shuts down or
exaggerates; suppressing it risks a peer leak or foreign publication. A cover-up attempt
becomes its own scandal. Lawsuits may or may not hold.

---

## 7. The newspaper: production, business, censorship

**The Gazeteer pipeline.**

- **Story candidates**: each event emits a structured event record (what happened, who,
  topics, truth severity, spin, tone, frame options, newsworthiness, source, political
  sensitivity, verification). Four to eight routine items, one to three major, occasional
  scoop or foreign item. Human-interest storylets (births, local heroes, weather disasters,
  football) are drawn from the micro-population and colour the page.
- **Editorial judgement**: candidates are scored and placed: 1 lead, 4–6 front-page teasers,
  12–20 inside stories, opinion page, letters (drawn from citizen reactions), obituaries,
  cartoon. The editor network samples framing (economic/rights/security/moral/competence/
  conflict), tone, headline style and prominence. It can spike stories, bury them on page 14,
  or shout them on page 1.
- **Format**: each day's edition written as Markdown and HTML: masthead, date, edition
  number, price, headline, dek, lede, body prose from phrase banks with slots (no LLM),
  facts drawn from event records, quotes from actors' statements, boxes (poll, markets,
  weather, "Today in parliament"). Letters and obituaries make it feel inhabited. All text
  is deterministic from event data + style.
- **Business**: subscriptions (price, churn depends on relevance, trust, exclusivity and
  free alternatives); ad revenue (rate × circulation × advertiser confidence, which falls
  under government pressure); costs (printing, paper, staff, distribution); state press
  subsidies (a policy lever). The paper can lose money, cut staff, sell to an owner or close;
  a closure can spawn an online outlet if press freedom allows (Phase 6+).
- **Investigations and editorials**: the paper chooses a standing "watch" (corruption,
  housing, environment) and can publish editorials and election endorsements, moving
  specific salience and leader views slightly.
- **Trust and credibility**: each newspaper has a trust score per citizen; errors and
  corrections, bias and crudity affect it; censorship lowers trust only when noticed.

**Where the news comes from: reporting, the wire and the outside world**

Citizens learn recent events and world news through the Gazette first, and through a thin
second layer of lived experience, word of mouth, and whatever foreign signal is not blocked.
Nothing is beamed into people's heads because it happened.

- **Domestic reporting.** The newsroom has beats (politics, economics, crime and courts,
  health, education, housing, climate, culture, sport) and local correspondents. Items reach
  the desk as press releases from ministries, parties and the courts; parliamentary papers
  and votes; police and fire logs; Statistics Office releases; readers' tips; documents
  obtained under public-records law (or refused, which is itself a story); leaks from
  bureaucrats, parties and whistleblowers; and reporters' own attendance at protests, court
  hearings and party events. An event with no reporter, no document, no tip and no
  witness never reaches the page and therefore, for practical purposes, never happened.
- **World news.** An outside-world module generates the ambient international reality and
  its events: the Union's decisions and warnings, foreign elections and wars, trade and
  energy shocks, migration flows, climate disasters, market moves, treaties, and the annual
  international press-freedom and democracy reports. These reach Civis through:
  - a **wire service** (shared with the government, parties and other newsrooms) that files
    candidate items each day with newsworthiness, urgency, sourcing and sensitivity flags —
    the Gazette's foreign desk has only a few slots and its editor decides what runs and
    how prominently;
  - **foreign correspondents** (two or three, budget-dependent) who file their own stories,
    sometimes better than the wire and sometimes silenced by a revoked visa;
  - **official channels** — government statements, diplomatic notes, foreign ministries;
  - **direct foreign channels** — a cross-border radio station and foreign websites, usable
    by citizens with the right equipment or connection unless the government jams the
    frequency or blocks the sites (a rung on the censorship ladder); diaspora and traveller
    word of mouth; unions' and churches' international links.
- **The editor chooses the world.** The foreign desk — and above it the editor net — decides
  whether a foreign event is news for Civis at all: a European treaty or a distant war can be
  page one or absent. World events that do run move domestic opinion (trade and energy
  prices, migration, war, "what does the world think of us") and supply the most reliable
  way for citizens to notice that domestic stories are missing. The censor directorate can
  suppress foreign items, block a correspondent or jam the foreign station; each move is more
  visible and more costly than the last.
- **Rumour when the wire is cut.** A foreign event that never reaches the Gazette reaches
  only those with foreign radio, internet, diaspora or traveller contacts; it then travels as
  rumour along social ties, weaker and less accurate, and is hard to verify. If nobody with a
  foreign channel exists in a citizen's network, the event simply does not exist for them.
  This is the domestic censorship mechanic extended to the world.

**Censorship — the machinery**

- **Actors**: the Ministry of Infrastructure & Media (legal tools), the Communications
  Directorate (a separate agency with its own neural "press posture" net, which can drift
  beyond the cabinet's appetite in good bureaucratic style), and the Cabinet/PM (posture and
  budget).
- **Tools ladder** (increasing severity): friendly call to the editor; changed headline
  requests; legal-review warning ("D-notice"); suspension order justified by national
  security; court injunction (requires a friendly judge or a real legal case); prosecution of
  a journalist; search/seizure of the newsroom; publication licence/paper supply/tax
  pressure; ad boycotts by state firms; disinformation counter-campaign; replacement of the
  board/owner; outright shutdown and arrest. Each has a legality test in the courts and a
  visibility cost if noticed.
- **How it reaches the page**: pre-publication soft pressure (editor may comply, soften,
  comply on page 14); legal orders (must comply or break the law); post-publication takedown
  and apology; self-censorship as the cheapest path. The edition records what citizens
  receive: stories vanish, shrink or get rewritten; sometimes a blank column or "this
  article has been removed" appears (a deliberate editorial protest or a visible state rule).
- **How citizens find out**: lived experience; a peer who heard the suppressed version;
  visible blanks; foreign radio and the internet where available; the paper's own hints;
  leaked documents; an opposition politician naming it; an international index report. Once
  enough citizens notice, anger and "hidden truth" rise and government trust falls. If no
  one notices, censorship works. That is the core tension.
- **Escape channels**: samizdat (copies circulating along social ties), foreign
  correspondents and offshore mirror sites (if the government lets the internet have them),
  whistleblowers giving documents to the paper, a rival online outlet. At the far end is a
  captured press and a one-source country.

**What the observer sees.** The same front page the citizens get. A separate "Truth Desk"
mode (operator password/flag) shows actual state, what was censored, who gets what, and the
model traces.

---

## 8. The neural layer

Tithe taught the pattern: small online-learning nets, deterministic seeds, explicit learning
logs, and capacity measured by experiment. Civis scales the **institutions** to genuinely
larger nets (2 hidden layers, 96–192 wide, 20k–60k parameters each, full backprop, Adam,
PPO with GAE) and uses a set of 64 supervised **cohort opinion nets**. The 4,000 citizens
remain rule-based explicit agents: 4,000 individual nets of this size would cost ~1.2 GB
and overwhelm N-1; 64 cohorts plus 10 institutional nets give the "larger brain" where it
matters, and keep every vote traceable to a person.

All implementation is pure Rust, f32, deterministic, with gradient checking and golden
outputs.

**Networks**

- **Party strategy nets (7, one per party; new parties inherit a fresh net)**: input ~96
  (poll shares 8, party and leader state ~20, public mood aggregates 10, economy and
  public services ~16, parliamentary/coalition position ~16, recent shocks and poll
  momentum ~14, campaign context 12); 96→192→128; heads: focus-issue multinomial (16),
  tone (5), target (8), coalition stance (8), list diversity/regional strategy (5),
  norm-breaking appetite (4). Acts weekly and daily during campaigns. Trained PPO; reward
  = poll movement, membership, unity, election result (seat share delta, office bonus,
  survival, platform goals) with shaping; discount per day. Exploration temperature is a
  per-net parameter (Tithe's lesson: cold, slow learners do better).
- **Cabinet/PM net (1)**: input ~112; 112→192→128; heads: agenda priority (16), concession
  package (16), budget tilt (12), confidence/dissolution (4), press posture (5), and a
  coercive-action check (8: courts, rules, opposition, elections, police…). Weekly and
  event-driven. Reward: approval, coalition survival, budget pass, economy, re-election,
  legacy; penalty for detected norm-breaking until the numbers say otherwise.
- **Editor net (1)**: input ~80 (newsroom capacity, candidates' features, finances,
  subscriber churn, editor's trust, government posture and censor signals, owner pressure);
  80→128→96; heads: for each of the top ~20 candidates, a placement score sampled as a
  softmax allocation for 1 lead + 5 front-page slots + inside prominence; framing/tone per
  selected story (categorical); editorial stance (5). Reward daily: ad + subscription
  changes, audience attention, influence (how much coverage moves opinion), minus legal
  risk, minus integrity drift (a fixed professional-identity term), minus owner penalty.
  Learns what sells, when to obey, when to fight.
- **Censor directorate net (1)**: input ~64 (cabinet posture, scandal risk, protest
  forecasts, press freedom index, international cost, court composition, directorate
  resources, its own history); 64→128→64; heads: per candidate story, suppress/soften/allow
  (3), tool rung (6), timing pre/post (2), cover story style (4). Reward: stability (protest
  risk ↓), approval, survival; minus detection, court losses, international cost, and
  cabinet annoyance. It is an agent with its own mission, not just a policy switch.
- **Cohort opinion nets (64)**: cohorts from region × age/education × media diet clustering
  (fixed after start, migration allowed occasionally). Input ~96 (exposure to the day's
  article mix by topic/tone/frame, policy changes, data releases, leader traits, campaign
  activity, peer diffusion level); 96→128→64; outputs 16: next-day changes in party support
  (8), turnout propensity, trust in government, trust in press, anger, hope, plus two
  controls. Supervised MSE trained on actual weighted outcomes next day (replay buffer,
  Adam, small lr). Used by parties and the newsroom as their forecast (with noise and
  competence discounts), never as the citizens' own decisions — no self-fulfilling loop.
  They learn the "physics of opinion" in this world and become the experiment's measuring
  instrument.

**Learning protocol**

- PPO: GAE(λ=0.95), clip 0.2, entropy bonus small, Adam lr 3e-4 (editor/censor 1e-3),
  gradient clip 0.5, 30-day episode segments, update on a nightly cadence (or every 7 days
  in fast mode) from a replay buffer of 2,000–5,000 decisions; 4–8 minibatches.
- Supervised cohort nets: daily, batch of 8–16 recent days, MSE; validate on a held-out
  tail.
- Every action is logged: actor, day, state id, chosen action, probability, value, reward,
  weight L1 delta, parameter hash. `learning.jsonl` mirrors Tithe's trace; the dashboard
  shows the learning curve per actor.
- Ablations: `--freeze-nets all|parties|cabinet|editor|censor|cohort`, `--random-nets`,
  seeds; each net's seed derived from run seed + actor id so two runs differ only where
  asked.
- Cost: ~10 institutional nets × ~50k params + 64 × ~21k ≈ 1.8M params. f32 weights +
  Adam moments + gradients + buffers ~30–50 MB. Forward+backward for all institutional
  nets on decision days and cohort updates are tens of millions of FLOPs per day; at
  30 days/sec that is ~1–3 GFLOP/s, comfortably inside 2 vCPU. A benchmark gate in Phase 5
  requires 30 days/sec at < 400 MB RSS and a 10-year fast run in < 15 minutes.
- Guardrails: networks choose only among declared legal action templates; invalid or
  budget-breaking choices are rejected and the heuristic fallback is used while still
  rewarding/penalising; NaN checks; nets can be warm-started from a checkpoint for
  counterfactual runs.

---

## 9. Rust implementation

**Repository** (new, `/root/tools/civis`, single crate, no external crates):

```
civis/
  PLAN.md  README.md  Cargo.toml
  src/
    main.rs            CLI: run, replay, stats, verify
    rng.rs             seeded SplitMix/Xoshiro streams per (subsystem, entity, day)
    calendar.rs        dates, weekdays, electoral/budget clock
    config.rs          scenario, constants, CLI flags; budgets and party seeds
    world.rs           country constants, regions, municipalities, offices
    people.rs          Citizen, demographics, trait sampling, networks, survey weights
    opinion.rs         reading, memory, talk, appraisal, censorship notice, polls
    parties.rs         Party, factions, leaders, lists, platform update, splits, mergers,
                       founding, ballot registration, dissolution
    campaigns.rs       debates, ads, rallies, coverage requests
    elections.rs       national list PR, D'Hondt, preference seats, regional councils,
                       Senate election by regional councils
    formation.rs       informateur rounds, coalition search, investiture, cabinet
    parliament.rs      MPs, Senate, bills, committees, votes, whips, motions, censure
    government.rs      cabinet, coalition management, budget, agenda
    policy.rs          16 axes, law templates, implementation, judicial review
    economy.rs         macro state, sectors, incidence, central bank, external sector
    society.rs         unions, NGOs, churches, protests, petitions, scandals, investigations
    external.rs        outside world, foreign events and shocks, wire service items,
                       foreign radio and web access
    democracy.rs       illiberal ladder, veto players, Democracy/Press Freedom indices
    press/
      events.rs        Event -> StoryCandidate
      newsroom.rs      editor net, placement, framing, edition assembly
      narrative.rs     templated headlines, ledes, body, letters, obituaries, corrections
      business.rs      subscribers, ads, costs, owners, closure
      censorship.rs    directorate, tools, legality, detection, post-publication actions
    neural/
      matrix.rs        dense layers, activations, init, serialization
      optim.rs         Adam, clipping, gradient checks
      ppo.rs           buffers, GAE, clipped updates, categorical sampling
      features.rs      named feature builders per actor, normalisation
      nets.rs          party/cabinet/editor/censor/cohort nets, heads, masks
    metrics.rs         indices, tables, aggregates
    journal.rs         daily journal.md, edition files, JSONL writers
    snapshot.rs        binary checkpoint, magic/version/checksum, restore
    report.rs          almanac, dossiers, election night report, stats subcommand
    web.rs             std TcpListener dashboard + JSON endpoints (vanilla JS/HTML)
  scripts/             run.sh, civis.service, caddy snippet, backup hook
  docs/               model.md, formats.md, experiments/, deployment.md
  scenarios/          default-2027, crisis-2027, censorship-2027, custom examples
  tests/              golden traces, invariants, neural gradient checks
```

**CLI sketch**

- `civis run --seed 2026 --scenario default-2027 --days 1500 --rate 30` (fast experiment)
- `civis run --seed 2026 --live --rate 1:120` (service: 1 day per 120 s, dashboard on
  tailnet)
- `civis run --resume runs/<id>/snapshots/day-0730.civis`
- `civis replay runs/<id> --day 412` (re-render editions / verify determinism)
- `civis stats runs/ --table` (multi-seed summary: elections, formation times, durability,
  indices, learning curves)
- Flags:  `--freeze-nets`, `--no-censor`, `--no-neural`, `--senate off|weak|full`,
  `--population 4000`, `--quiet`, `--gui`.

**Engineering rules**

- No dependencies; `serde`-free hand-written JSON lines and binary snapshots (magic,
  version, little-endian, f32, length-prefixed, CRC32-like checksum); Tithe already
  established the patterns.
- Determinism: fixed iteration order, per-entity RNG streams, f32 only, no HashMap
  iteration order in behavioural code (use BTreeMap or sorted arrays). Golden trace: first
  60 days of seed 2026 hash the journal and RNG state; tests fail on unintended drift.
- Tests: unit tests per module; invariant tests on random seeds (seat sums, budget balance,
  vote tallies, no NaN, probability simplexes, no negative populations, monotonic age);
  neural finite-difference gradient checks; a 60-year soak at fast pace; memory gate.
- Performance: single tick thread; optional two-thread scoped population update preserving
  determinism by per-citizen RNG; HTTP server is a separate thread reading an immutable
  snapshot (ArcSwap-like via RwLock); release profile `opt-level=3, lto="thin",
  codegen-units=1`.

---

## 10. N-1 deployment

**Host (probed 2026-12-25):** Debian 13 trixie, 2 vCPU, 929 MB RAM total (~500 MB
available), 20 GB disk with 13 GB free, load 0.02, idle. `n1` = 100.91.140.74.

**Budget**

- Process: steady RSS ≤ 150 MB, peak ≤ 350 MB; `MemoryMax=400M`, `CPUQuota=180%`.
- Live pace: < 5% of one core; experiments use what they need up to 2 cores.
- Disk: ~100–200 MB per in-world year of full logs + editions + snapshots. Twelve years
  ≈ 2 GB. Keep everything for 15 in-world years, then compact to yearly almanac + summary
  JSONL (13 GB has room for a long run).
- No database: files under `/var/lib/civis/` (StateDirectory) and code under `/opt/civis`.
  Std-only HTTP dashboard on 127.0.0.1:8787 behind Caddy; either tailnet-only or
  `civis.bartholomeus.work` behind the existing Caddy on N-1 (operator decides public vs
  tailnet). No outbound network needed at runtime.

**Service:** `civis-sim.service` (systemd system unit, not --user, so it survives sessions):
`ExecStart=/opt/civis/bin/civis run --live --seed <seed> --scenario default-2027`, restart
on failure, `StateDirectory=civis`, journald logs, `NoNewPrivileges`, `PrivateTmp`,
`ProtectSystem=strict`, `ProtectHome=true`, `ReadWritePaths=/var/lib/civis`, memory cap
above. Caddy vhost serves the live dashboard and static editions (read-only). Nightly tar
of the run directory to the standard backup target, with the fleet backup path; rename
under a date stamp.

**Live operation:** the simulation runs continuously, publishing a new edition every two
real minutes; the dashboard shows the current front page, latest journal, charts (party
support, polls vs results, trust, Democracy/Press Freedom index, learning curves) and an
operator-only truth panel. Restart resumes the latest snapshot. A `civis-new-run.timer`
(cron) can start a fresh seed every few weeks, keeping old runs archived.

---

## 11. Outputs and observation

A run folder `runs/<timestamp>-seed<seed>/`:

- `journal.md` — daily human-readable digest (like Tithe's journal): date, top story,
  parliament/cabinet, sentiment movers, economy, newspaper status, learning updates,
  periodic maps of party standings.
- `editions/YYYY-MM-DD.md` (and `.html`) — the newspaper as citizens see it; includes
  visible censorship gaps and corrections.
- `truth/YYYY-MM-DD.json` — actual policy state, censored stories, hidden scandals, true
  economy and opinion; operator view.
- `events.jsonl`, `opinion.jsonl`, `politics.jsonl`, `elections.jsonl`, `press.jsonl`,
  `censorship.jsonl`, `learning.jsonl`, `elections/<n>.md` (election night special).
- `profiles.md` — dossiers for the country, parties, leaders, King, newspaper, regions,
  notable citizens, and the cohorts.
- `almanac.md` — quarterly "The State of Civis": polls, economy, indices, legislative
  record, who governs.
- `snapshots/day-NNNN.civis` every 30 days; `state.civis` latest.

The live dashboard mirrors the front page + almanac, with a truth toggle gated by a local
token.

---

## 12. Validation and experiments

**Acceptance criteria**

- Determinism: same seed/scenario gives byte-identical journals for the first 90 days
  (golden hash); resume reproduces the same day boundary.
- Invariants across 100 seeds: 120 seats, budget arithmetic exact to the unit, votes sum,
  coalitions have majority at investiture, no NaN, all indices in range.
- Realism: effective number of parties 4.0–6.0 (no threshold lets splinter lists in); turnout
  70–85%; government formation median
  20–90 days with ≥ 85% success within 3 attempts; median cabinet duration 2–4 years;
  incumbency re-election around 50–65%; polls within ±4% of results on average; rates of
  minority government 5–20%; preference-vote upsets in most elections; midterm regional
  elections swing 3–8 points against governing parties, and the Senate majority diverges from
  the Chamber's in a noticeable share of terms; in a 20-year run, splits or new parties enter
  the Chamber in most seeds (at least one new/ split party winning seats in ≥ 70% of seeds).
- Censorship has teeth: with active censorship, citizens' perceived severity diverges from
  truth, government approval can gain in the short term but incurs detection risk and
  slower trust loss; with no censorship, truth and perception converge. Democracy Index
  falls only with repeated, visible norm violations and recovers slowly.
- Newspaper: subscriptions respond to relevance and trust; a captured paper loses
  subscribers and credibility; a funding crisis can close it; a closure changes politics
  measurably.
- Neural: each net beats its frozen/random baseline on its own reward over 5 in-world
  years in a majority of seeds; PPO rewards increase then plateau; gradient checks pass;
  no NaN in 10-year runs.
- Load: N-1 live run uses < 150 MB RSS and < 5% CPU; fast 10-year run < 15 min, RSS < 350 MB.

**Experiments (multi-seed table via `civis stats`)**

- Neural on vs frozen vs random (parties, cabinet, editor, censor).
- Censorship off / cabinet-controlled / autonomous directorate.
- Press ownership: trust vs profit-maximising vs state-captured.
- Bicameralism: no Senate / suspensive / absolute veto.
- Electoral system: no threshold fixed; preference threshold 25% vs 10% vs abolishing
  preference votes; list combinations on vs off; midterm regional swing and how often the
  Senate blocks a government.
- Party system: splits and new parties enabled vs frozen roster; how fragmentation and
  cabinet formation times respond; how many new parties win seats in a 20-year run.
- Economic shocks: recession, inflation, housing crisis; incumbency penalty.
- Learning-rate and temperature sweeps per net (repeat Tithe's aptitude lesson: cold and
  slow wins; expose as knobs).
- Democracy backsliding: does a PPR-led coalition use the press ladder, and what stops it?

---

## 13. Phases

- **P0 Foundations** — repo, CLI, RNG streams, calendar, config, journal/JSONL, snapshot,
  golden test harness. Exit: `civis run --seed 1 --days 10` produces deterministic files;
  tests pass.
- **P1 Electorate and elections** — citizens, parties, campaigns minimal, national list
  election (no threshold, D'Hondt, preference votes with the 25% quota rule), regional
  councils at their midterm date, Senate election by the councils, King ceremony. Exit: an
  election night report with 120 MPs, 45-member councils per region, and 36 senators,
  reproducible; polls track; preference upsets occur.
- **P2 Government formation** — informateur strategy, coalition search, agreement,
  investiture, cabinet, portfolio allocation, dissolution. Exit: from election to cabinet
  in < 150 days on ≥ 85% of 100 seeds; minority and failure paths work.
- **P3 Policy and economy** — 16 axes, law pipeline, budget, parliament votes, macro model,
  incidence, lived experience. Exit: bills pass both houses; budget failure creates a crisis;
  policy moves indicators in the intended direction with lags.
- **P4 A living press and opinion** — events → stories, editor heuristics (pre-net), edition
  prose, reading/talk/appraisal, polls, newspaper business, censorship tools and detection,
  protest and scandal loops. Exit: 4 years in fast mode; a reader can follow a scandal and a
  censorship order; 4,000 citizens update in < 5 ms.
- **P5 Neural layer** — MLP/Adam/PPO with gradient checks; party, cabinet, editor, censor
  nets; 64 cohort forecast nets; learning JSONL and dashboard curves; freeze/random flags.
  Exit: learning beats frozen baselines in 4 of 5 seeds; memory/compute gates pass.
- **P6 Deeper polity** — Senate full powers, Constitutional Court, backsliding ladder,
  Democracy Index, media pluralism (possible rival online outlet), party splits/founding/
  mergers tested, civil society, external Union and shocks, special editions, almanac. Exit:
  a seeded backsliding scenario runs for 10 in-world years and produces measurable erosion
  with costs; a party split and a new party win seats in a 20-year run.
- **P7 Tune, deploy, document** — calibration sweeps, dashboard, systemd/Caddy on N-1,
  backups, runbook, final PLAN/README, experiments folder. Exit: live service on N-1
  survives restart, backup verified, 10-year fast run within budget.

---

## 14. Defaults and open decisions

Calls I have made (change any):

1. Name **Civis**; country 380k; capital Crownburg; six named regions; newspaper *The Civis
   Gazette*; all names English (no Dutch names anywhere).
2. 120-seat Chamber elected by national list PR with preference votes; 36-seat Senate
   elected by 6 regional councils at the midterm; 12 ministries; 7 founding parties.
3. 4,000 weighted micro-citizens as the population; 64 cohort forecast nets; 10
   institutional neural nets; no nets per citizen.
4. Single crate, zero external dependencies, f32, deterministic, std-only HTTP.
5. Tick = day; live rate one day per two minutes; experiments up to 30–60 days/sec.
6. Files on disk rather than a database.
7. Tailnet-first deployment on N-1; public Caddy vhost only if you want it.
8. All prose templated in Rust; no LLM in the loop.

Open questions for Erik:

- Is **Civis** the name, and is a fully English-named fictional country the right flavour?
- Should the starting point be a functioning government (2026-style CDU–FL coalition), a
  fresh election, or a caretaker? (I lean fresh election in January 2027, so the first
  thing the reader watches is a formation.)
- Should the live run be publicly reachable via Caddy, or tailnet-only?
- Is the party lineup right, or do you want a different spread (e.g. an explicit green and
  an explicit far-right plus a regionalist)?
- How much should the simulation be a "living newspaper" (default) versus an
  experiment-first simulator with the newspaper as one module?
