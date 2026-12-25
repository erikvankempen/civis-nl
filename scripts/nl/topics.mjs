// Dutch topic lexicon for the 16 Civis-NL issue topics + tone lexicon + party matching.
// Topic ids follow upstream civis world::ISSUES order.
// Scoring: strong keyword = 2 points, weak keyword = 1 point; a headline needs >= 2 points.
// Headlines matching sports/culture/celebrity cues without a strong political signal → -1.

export const TOPICS = [
  { id: 0, slug: "tax", name: "Tax progressivity", section: "Economy", cat: "Government", weight: 0.85, tone: -0.2,
    strong: ["belastingdienst", "inkomstenbelasting", "belastingplan", "erfbelasting", "schenkbelasting", "dividendbelasting", "vermogensbelasting", "box 3", "btw", "fiscus", "fiscaal", "belastingen", "belastingheffing", "lastenverlichting", "belastingstelsel"],
    weak: ["belasting", "heffing", "tarief", "aftrek"] },
  { id: 1, slug: "welfare", name: "Welfare generosity", section: "Politics", cat: "Government", weight: 0.85, tone: -0.3,
    strong: ["bijstand", "uitkering", "uitkeringen", "ww-uitkering", "wajong", "wia", "armoede", "bestaanszekerheid", "toeslagen", "toeslagenaffaire", "kinderbijslag", "sociale zekerheid", "minimumloon", "schuldhulp", "sociale zaken", "leefgeld", "armoedegrens"],
    weak: ["uitkering", "schuld", "schulden", "gemeentelijke", "kwijtschelding"] },
  { id: 2, slug: "healthcare", name: "Healthcare", section: "Society", cat: "Society", weight: 0.8, tone: -0.15,
    strong: ["corona", "coronavirus", "coronabesmettingen", "coronapatiënten", "zorgverzekering", "gezondheidszorg", "huisarts", "ziekenhuis", "ggz", "medicijn", "medicijnen", "wachttijd", "wachttijden", "verpleging", "zorgkosten", "zorgpersoneel", "eigen risico", "zorgakkoord", "zorgverzekeraar", "vaccinatie", "vaccin", "intensive care", "ggd", "huisartsenzorg"],
    weak: ["zorg", "dokter", "patiënt", "patiënten", "kliniek", "apotheek"] },
  { id: 3, slug: "education", name: "Education", section: "Society", cat: "Society", weight: 0.75, tone: -0.1,
    strong: ["onderwijs", "basisschool", "universiteit", "hogeschool", "docent", "leraar", "leraren", "mbo", "hbo", "studiefinanciering", "collegegeld", "studenten", "onderwijsinspectie", "kinderopvang", "schooljaar", "examen"],
    weak: ["school", "scholen", "student", "studie", "les", "lesgeven", "klas", "klassen"] },
  { id: 4, slug: "pensions", name: "Pensions", section: "Economy", cat: "Government", weight: 0.75, tone: -0.1,
    strong: ["pensioen", "pensioenen", "aow", "pensioenfonds", "pensioenfondsen", "pensioenakkoord", "pensioenleeftijd", "pensioenwet"],
    weak: ["gepensioneerden", "ouderen", "aow-leeftijd"] },
  { id: 5, slug: "housing", name: "Housing", section: "Housing", cat: "Society", weight: 0.9, tone: -0.35,
    strong: ["woningcrisis", "woningnood", "woningmarkt", "woningbouw", "woningcorporatie", "woningcorporaties", "huurwoning", "huurwoningen", "huurprijs", "huurverhoging", "hypotheek", "koopwoning", "koopwoningen", "huurders", "verhuurder", "wooncrisis", "betaalbare woningen", "woningtekort", "huurhuizen", "huurmarkt"],
    weak: ["woning", "woningen", "huur", "huren", "wonen", "verhuizen"] },
  { id: 6, slug: "immigration", name: "Immigration", section: "Politics", cat: "Society", weight: 0.9, tone: -0.4,
    strong: ["asiel", "asielzoekers", "asielzoeker", "asielzoekerscentrum", "azc", "vluchtelingen", "vluchteling", "migratie", "immigratie", "migratiepact", "spreidingswet", "ter apel", "asielprocedure", "grensmuur", "grenzen", "illegaal", "illegale migratie", "migratiecrisis", "asielcrisis", "visum", "verblijfsvergunning"],
    weak: ["vuchteling", "statushouders", "grens", "opvang"] },
  { id: 7, slug: "integration", name: "Integration", section: "Society", cat: "Society", weight: 0.75, tone: -0.25,
    strong: ["inburgering", "inburgeren", "inburgeringscursus", "integratie", "naturalisatie", "statushouders", "nieuwkomers", "inburgeraars"],
    weak: ["taalvaardigheid", "nederlandse waarden", "participatie"] },
  { id: 8, slug: "climate", name: "Climate & energy", section: "Climate", cat: "Society", weight: 0.85, tone: -0.25,
    strong: ["klimaatakkoord", "klimaatverandering", "klimaatcrisis", "klimaatpanel", "klimaatactivist", "klimaatactivisten", "ipcc", "energieprijs", "energieprijzen", "gasprijs", "gasprijzen", "energierekening", "zonnepanelen", "windmolens", "windpark", "kerncentrale", "kernenergie", "co2-uitstoot", "co2", "warmtepomp", "salderen", "netcongestie", "stroomnet", "waterstof", "klimaat", "energietransitie", "gaswinning", "gasaansluiting"],
    weak: ["energie", "elektriciteit", "duurzaam", "duurzame", "aardgas", "zonne-energie", "windenergie", "energiecoach"] },
  { id: 9, slug: "agriculture", name: "Agriculture & rural", section: "Rural", cat: "Society", weight: 0.8, tone: -0.3,
    strong: ["stikstof", "stikstofcrisis", "stikstofwet", "stikstofprobleem", "boerenprotest", "boerenprotesten", "boeren", "landbouwakkoord", "veehouder", "veehouders", "veestapel", "landbouw", "landbouwministers", "agrarisch", "agrarische", "mest", "natuurherstel", "platteland", "visserij", "tuinbouw"],
    weak: ["boer", "natuur", "vee", "landelijk gebied"] },
  { id: 10, slug: "defence", name: "Defence & foreign policy", section: "World", cat: "Foreign", weight: 0.95, tone: -0.4,
    strong: ["navo", "nato", "oekraïne", "oekraine", "defensie", "militairen", "militaire", "luchtmacht", "leger", "f-16", "f-35", "buitenlandse zaken", "rusland", "china", "verenigde staten", "trump", "biden", "poetin", "sancties", "wapenstilstand", "staakt-het-vuren", "invasie", "oorlog", "gaza", "israël", "israel", "iran", "syrië", "ambassadeur", "ambassade", "verenigde naties", "europese unie", "brussel", "bondgenoten", "wapens", "leger", "chinese", "chinees"],
    weak: ["buitenland", "vrede", "turkije", "duitsland", "belgië", "frankrijk", "italië", "spanje", "verkiezingen in", "premier"] },
  { id: 11, slug: "law", name: "Law & order", section: "Crime", cat: "Crisis", weight: 0.85, tone: -0.45,
    strong: ["politie", "misdaad", "criminaliteit", "verdachte", "verdachten", "veroordeeld", "openbaar ministerie", "gevangenis", "celstraf", "drugscriminaliteit", "ondermijning", "moord", "overval", "inbraak", "aanslag", "aivd", "mivd", "terrorisme", "steekpartij", "schietpartij", "arrestatie", "drugslab", "drugshandel", "witwassen", "rechtbank", "rechter", "misdrijf", "misdrijven", "vergismoord", "moordaanslag", "drugs", "illegaal vuurwerk", "smokkel", "smokkelen", "vechtpartij", "executie", "doodstraf", "doden"],
    weak: ["straf", "cel", "gearresteerd", "aangehouden", "geweld", "overleden", "slachtoffer"] },
  { id: 12, slug: "liberties", name: "Civil liberties", section: "Politics", cat: "Government", weight: 0.75, tone: -0.2,
    strong: ["privacy", "gegevensbescherming", "demonstratie", "demonstraties", "demonstranten", "vrijheid van meningsuiting", "censuur", "sleepwet", "rechtsstaat", "persvrijheid", "burgerrechten", "mensenrechten", "journalisten", "journalist", "protest", "protesten", "protesteerders", "betogers", "betoger"],
    weak: ["verbod", "toezicht", "autoritair", "kritiek"] },
  { id: 13, slug: "regions", name: "Regional autonomy", section: "Politics", cat: "Government", weight: 0.7, tone: -0.15,
    strong: ["provinciale staten", "provincie", "provincies", "eerste kamer", "gemeenteraad", "gemeentebestuur", "decentraal", "decentralisatie", "burgemeester", "wethouder", "waterschap", "waterschappen", "herindeling", "commissaris van de koning", "kieskring", "statenvergadering", "gemeenten"],
    weak: ["gemeente", "regio", "regionaal", "crisisnoodverordening", "avondklok", "groningen", "friesland", "fryslân", "drenthe", "flevoland", "overijssel", "gelderland", "utrecht", "noord-holland", "zuid-holland", "zeeland", "noord-brabant", "limburg", "amsterdam", "rotterdam", "den haag"] },
  { id: 14, slug: "data", name: "Data & innovation", section: "Tech", cat: "Economy", weight: 0.7, tone: -0.1,
    strong: ["kunstmatige intelligentie", "algoritme", "algoritmes", "digitalisering", "cyberaanval", "cybercriminaliteit", "cyber", "gehackt", "hackers", "hacker", "deepfake", "datacentrum", "datacentra", "halfgeleiders", "ict", "robotica", "nepnieuws", "desinformatie", "privacygegevens", "privégegevens", "datalek", "digid"],
    weak: ["technologie", "innovatie", "digitaal", "digitale", "internet", "chips", "startup", "data"] },
  { id: 15, slug: "infrastructure", name: "Infrastructure", section: "Infrastructure", cat: "Economy", weight: 0.75, tone: -0.2,
    strong: ["snelweg", "spoor", "spoorweg", "spoorwegovergang", "treinverkeer", "treinen", "prorail", "rijkswaterstaat", "openbaar vervoer", "verkeersinfarct", "tunnel", "bruggen", "vliegveld", "schiphol", "haven", "dijken", "dijk", "waterkering", "riool", "fietspad", "fietspaden", "infrastructuur", "wegennet", "treinramp", "treinongeluk", "station", "busvervoer", "metro", "ns", "watertekort", "wateroverlast", "hoogwater", "straatverlichting", "waterschappen"],
    weak: ["wegen", "verkeer", "file", "files", "brug", "trein", "bus", "ov", "spoorlijn"] },
];


export function scoreTopics(text) {
  const t = (" " + (text || "").toLowerCase() + " ").replace(/[^a-z0-9à-ÿ&' -]/g, " ");
  const out = {};
  for (const topic of COMPILED) {
    let score = 0;
    for (const kw of topic.strong) if (kw.needle ? t.includes(kw.needle) : kw.re.test(t)) score += 2;
    for (const kw of topic.weak) if (kw.needle ? t.includes(kw.needle) : kw.re.test(t)) score += 1;
    if (score) out[TOPICS.find((x) => x.id === topic.id).slug] = score;
  }
  return out;
}

const NOT_POLITICAL = /\b(voetbal|voetballer|voetballers|voetbalsters|eredivisie|feyenoord|ajax|psv|vitesse|az|tadic|champions league|ek-kwalificatie|olympische spelen|judoka|tennis|golf|golfster|wielrennen|wielrenner|schaatsen|schaatser|shorttrack|formule 1|wedstrijd|doelpunt|kampioen|bondscoach|olympisch|brons|halve finale|ek|wk|tour|zanger|zangeres|rapper|artiest|band|concert|festival|tentoonstelling|museum|muziek|acteur|actrice|presentatrice|film|serie|theater|mode|modemerk|recept|vakantie|weerbericht|storm|sneeuw|regen|hittegolf)\b/i;

// Precompile the keyword lists once (296k headlines × 16 topics × ~30 words is too slow with
// a fresh RegExp per call).
const COMPILED = TOPICS.map((topic) => ({
  id: topic.id,
  strong: topic.strong.map((kw) => (kw.includes(" ") ? { needle: " " + kw + " " } : { re: new RegExp(`\\b${kw.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`, "i") })),
  weak: topic.weak.map((kw) => (kw.includes(" ") ? { needle: " " + kw + " " } : { re: new RegExp(`\\b${kw.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`, "i") })),
}));

export function classifyTopic(text) {
  const raw = text || "";
  const t = (" " + raw.toLowerCase() + " ").replace(/[^a-z0-9à-ÿ&' -]/g, " ");
  const scores = [];
  for (const topic of COMPILED) {
    let score = 0;
    for (const kw of topic.strong) {
      if (kw.needle ? t.includes(kw.needle) : kw.re.test(t)) score += 2;
    }
    for (const kw of topic.weak) {
      if (kw.needle ? t.includes(kw.needle) : kw.re.test(t)) score += 1;
    }
    if (score > 0) scores.push({ id: topic.id, score });
  }
  // tie-break: specific domestic policy beats generic foreign/crime wording
  const PRIORITY = [10, 11, 5, 6, 2, 8, 15, 9, 14, 0, 1, 3, 4, 12, 13, 7];
  const pri = (id) => PRIORITY.indexOf(id);
  scores.sort((a, b) => b.score - a.score || pri(a.id) - pri(b.id) || a.id - b.id);
  const top = scores[0];
  if (!top || top.score < 2) return -1;
  if (NOT_POLITICAL.test(raw) && top.score < 4) return -1;
  return top.id;
}

const POS = ["akkoord", "succes", "winst", "groei", "herstel", "verbetering", "doorbraak", "toename", "steun", "belofte", "overwinning", "behaald", "kans", "kansen", "eens", "deal", "goedgekeurd", "aangenomen", "afgerond", "versterking", "uitbreiding", "teruggedrongen", "opgelost", "stijgt", "vrijspraak", "ontslag"];

const NEG = ["crisis", "probleem", "problemen", "tekort", "kritiek", "schandaal", "affaire", "faillissement", "ontslag", "conflict", "ruzie", "staking", "protest", "geweld", "aanval", "ramp", "fout", "misser", "dreiging", "waarschuwing", "alarm", "zorgen", "onrust", "verslechtering", "achteruitgang", "verlies", "schade", "chaos", "vertraging", "corruptie", "fraude", "lek", "gehackt", "dodelijk", "gewonden", "instorting", "brand", "stakingen", "krimp", "daling", "duurder", "stijging", "boos", "woede", "onvrede", "gevaar", "risico", "zwaar", "moeilijk", "vastgelopen", "geblokkeerd", "geschrapt", "uitgesteld", "dood", "overleden", "dodelijke", "gedaald", "geweigerd", "afgewezen", "verwijt", "twijfel"];

export function toneOf(text) {
  const words = (text || "").toLowerCase().split(/[^a-zà-ÿ]+/).filter(Boolean);
  let pos = 0;
  let neg = 0;
  for (const w of words) {
    if (POS.some((p) => w.startsWith(p))) pos++;
    if (NEG.some((n) => w.startsWith(n))) neg++;
  }
  return +(((pos - neg) / (pos + neg + 1)) * 0.8).toFixed(2);
}

// NL party order used in the scenario (index = target value in the corpus):
// 0 VVD, 1 PVV, 2 CDA, 3 D66, 4 PRO, 5 JA21, 6 FvD, 7 BBB, 8 CU, 9 DENK, 10 PvdD, 11 SGP, 12 SP, 13 50PLUS, 14 Volt, 15 NSC
export const PARTY_ABBRS = ["VVD", "PVV", "CDA", "D66", "PRO", "JA21", "FvD", "BBB", "CU", "DENK", "PvdD", "SGP", "SP", "50PLUS", "Volt", "NSC"];
const LEADER_TO_PARTY = {
  wilders: 1, yesilgöz: 0, jetten: 3, bontenbal: 2, klaver: 4, eerdmans: 5, baudet: 6,
  "van der plas": 7, ouwehand: 10, azarkan: 9, stoffer: 11, timmerfrans: 12,
};

export function partyTarget(text) {
  const up = text || "";
  for (let i = 0; i < PARTY_ABBRS.length; i++) {
    const a = PARTY_ABBRS[i];
    if (new RegExp(`\\b${a}\\b`).test(up)) return i;
  }
  const low = up.toLowerCase();
  for (const [name, idx] of Object.entries(LEADER_TO_PARTY)) {
    if (low.includes(name)) return idx;
  }
  return -1;
}
