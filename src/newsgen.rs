//! Forward news generation for control-centre directives.
//!
//! When a directive is active on a topic, the Gazette's supply for that topic is written
//! from the directive (topic x direction x severity x stage x province) and the live state
//! — not taken from the historical NOS corpus. Headlines are Dutch (as the corpus is),
//! bodies English (as the simulator's bodies are). Every slot and number comes from the
//! simulation, so follow-ups move in the direction the world moves.

use crate::rng::Rng;
use crate::world::{NREGIONS, REGIONS};

pub struct Ctx<'a> {
    pub day: u32,
    pub approval: f32,
    pub unemployment: f32,
    pub growth: f32,
    pub inflation: f32,
    /// Minister responsible for the topic (name), or the PM.
    pub minister: String,
    pub leader: &'a str,
    pub govt_abbr: String,
    pub party_abbrs: Vec<String>,
    pub party_leaders: Vec<String>,
}

pub struct GenStory {
    pub headline: String,
    pub body: String,
    pub tone: f32,
    pub weight: f32,
    pub sensitive: bool,
    pub stage: u8,
}

struct Tpl {
    worse: [&'static str; 3],
    better: [&'static str; 3],
    detail_worse: &'static str,
    detail_better: &'static str,
}

/// Order matches world::ISSUES (16 topics).
const TPL: [Tpl; 16] = [
    // 0 Tax progressivity
    Tpl {
        worse: [
            "Belastingdruk op middeninkomens loopt op: {p} klaagt over lastenverzwaring",
            "Coalitie verdeeld over lastenverlichting; {min} onder vuur in de Kamer",
            "Kamer eist einde aan belastingonzekerheid voor werkenden",
        ],
        better: [
            "Lastenverlichting voor werkenden in zicht, zegt {min}",
            "Belastinghervorming dichterbij na akkoord in Den Haag",
            "Minder belastingdruk: {p} tevreden over nieuwe plannen",
        ],
        detail_worse: "Adviesbureaus rekenen voor dat een modaal huishouden honderden euro's per jaar meer kwijt is; werkgevers waarschuwen voor koopkrachtverlies.",
        detail_better: "Volgens het ministerie gaat een meerderheid van de werkenden er in de komende jaren op vooruit.",
    },
    // 1 Welfare generosity
    Tpl {
        worse: [
            "Sociale zekerheid onder druk: uitkeringen verder uitgehold",
            "Armoede groeit in {p}; {min} erkent problemen",
            "Bestaanszekerheid wordt inzet van het politieke debat",
        ],
        better: [
            "Hogere uitkeringen in zicht na akkoord in Den Haag",
            "Bestaanszekerheid versterkt: {p} positief over nieuwe regels",
            "Doorbraak over minimumuitkering; {min} spreekt van mijlpaal",
        ],
        detail_worse: "Steeds meer huishoudens kloppen aan bij de voedselbank; gemeenten zeggen de stijgende vraag niet langer aan te kunnen.",
        detail_better: "Gemeenten melden dat minder mensen een beroep hoeven te doen op noodhulp.",
    },
    // 2 Healthcare
    Tpl {
        worse: [
            "Zorg wachtlijsten lopen verder op: patienten wachten maanden langer",
            "Ziekenhuizen in {p} slaan alarm; {min} onder zware druk",
            "Personeelstekort in de zorg bereikt nieuw dieptepunt",
        ],
        better: [
            "Extra geld voor de zorg: wachtlijsten moeten gaan dalen",
            "Zorgakkoord bereikt: {p} ziet eerste verbeteringen",
            "Meer handen aan het bed na nieuw plan van {min}",
        ],
        detail_worse: "Ziekenhuizen schalen electieve ingrepen af nu het verzuim onder verpleegkundigen stijgt.",
        detail_better: "De eerste extra teams zijn aan het werk; wachttijden voor planbare ingrepen dalen licht.",
    },
    // 3 Education
    Tpl {
        worse: [
            "Lerarentekort groeit: scholen in {p} slaan alarm",
            "Onderwijs onder druk; {min} belooft actie maar geen geld",
            "Klassen steeds voller: noodplan gevraagd door schoolbesturen",
        ],
        better: [
            "Extra leraren aangenomen: onderwijs ademt op",
            "Onderwijsakkoord: {p} tevreden met nieuwe afspraken",
            "Minder klassen zonder vaste leraar, meldt {min}",
        ],
        detail_worse: "Schoolleiders melden dat lessen worden samengevoegd en dat zij wekelijks noodgedwongen klassen naar huis sturen.",
        detail_better: "Scholen kregen extra middelen voor zijinstromers; de eerste groep staat voor de klas.",
    },
    // 4 Pensions
    Tpl {
        worse: [
            "Pensioenen onder druk: korting dreigt voor miljoenen",
            "Gepensioneerden in {p} woedend over pensioenplan van {min}",
            "Pensioendossier loopt opnieuw vast in Den Haag",
        ],
        better: [
            "Pensioenen gaan erop vooruit na nieuw akkoord",
            "Pensioenakkoord bereikt: {p} opgelucht over zekerheid",
            "Geen korting: pensioenfondsen weer op koers",
        ],
        detail_worse: "Fondsen worstelen met tegenvallende rendementen; vakbonden spreken van een aanval op de oudedagsvoorziening.",
        detail_better: "De dekkingsgraden zijn hersteld boven de wettelijke grens, meldt toezichthouder DNB.",
    },
    // 5 Housing
    Tpl {
        worse: [
            "Huizenprijzen stijgen opnieuw; starters in {p} buiten spel",
            "Woningnood neemt toe: wachtlijsten in {p} lopen verder op",
            "Huurders slaan alarm over stijgende huren; {min} onder vuur",
        ],
        better: [
            "Meer betaalbare woningen: bouw trekt aan in {p}",
            "Woningmarkt koelt af: prijzen dalen licht voor starters",
            "Huurbevriezing verlengd; starters halen adem",
        ],
        detail_worse: "Een gemiddeld startershuis kost inmiddels vele malen een modaal jaarinkomen; makelaars melden biedingen ver boven de vraagprijs.",
        detail_better: "In {p} zijn honderden nieuwe woningen opgeleverd; de wachttijd voor sociale huur krimpt voor het eerst in jaren.",
    },
    // 6 Immigration
    Tpl {
        worse: [
            "Asielinstroom stijgt opnieuw: opvang in {p} loopt vol",
            "Asielcrisis verscherpt: {min} onder vuur in de Kamer",
            "Gemeenten slaan alarm over toenemende asielinstroom",
        ],
        better: [
            "Asielinstroom daalt: opvang in {p} krijgt lucht",
            "Migratieakkoord dichterbij: instroom onder controle, zegt {min}",
            "Minder asielaanvragen, meer grip voor het kabinet",
        ],
        detail_worse: "Crisisnoodopvang in {p} zit vol; burgemeesters eisen spoedoverleg met het Rijk over de aanhoudende druk.",
        detail_better: "Het aanmeldcentrum meldt een daling van het aantal nieuwe aanvragen; de wachttijd voor een eerste gesprek krimpt.",
    },
    // 7 Integration
    Tpl {
        worse: [
            "Inburgering blijft achter: integratie in {p} onder druk",
            "Taallessen en werk: kansenongelijkheid groeit, waarschuwt {min}",
            "Integratiedebat laait op na nieuwe verontrustende cijfers",
        ],
        better: [
            "Inburgering verbetert: meer nieuwkomers aan het werk",
            "Integratieakkoord: {min} ziet vooruitgang in {p}",
            "Taalcursussen uitgebreid; positieve resultaten in {p}",
        ],
        detail_worse: "Uit cijfers blijkt dat een groeiende groep de taaltoets niet haalt en dat wachtlijsten voor cursussen oplopen.",
        detail_better: "Steeds meer nieuwkomers stromen door naar betaald werk; gemeenten melden kortere wachttijden voor taalcursussen.",
    },
    // 8 Climate & energy
    Tpl {
        worse: [
            "Energierekening stijgt weer; zorgen in {p} nemen toe",
            "Klimaatbeleid onder vuur: {min} verdedigt plannen in de Kamer",
            "Netcongestie neemt toe: bedrijven in {p} wachten op stroom",
        ],
        better: [
            "Energieprijzen dalen: verlichting voor huishoudens",
            "Klimaatakkoord versneld: meer wind en zon in {p}",
            "Duurzame plannen leveren eerste resultaten op",
        ],
        detail_worse: "Netbeheerders melden lange wachtrijen voor nieuwe aansluitingen; huishoudens zien hun energierekening opnieuw stijgen.",
        detail_better: "Nieuwe wind- en zonneprojecten zijn aangesloten; huishoudens merken dat de prijzen licht dalen.",
    },
    // 9 Agriculture & rural
    Tpl {
        worse: [
            "Boeren in {p} in het nauw door nieuwe stikstofregels",
            "Stikstofcrisis laait op: {min} zoekt wanhopig naar uitweg",
            "Platteland onder druk: protesten nemen toe in {p}",
        ],
        better: [
            "Boerenakkoord bereikt: perspectief voor {p}",
            "Stikstofimpuls: vergunningen gaan weer open voor boeren",
            "Landbouwakkoord dichterbij na gesprekken op het ministerie",
        ],
        detail_worse: "Tientallen bedrijven in {p} zitten zonder natuurvergunning; boerenorganisaties kondigen nieuwe acties aan.",
        detail_better: "Het ministerie verstrekt weer vergunningen na afspraken over schonere stallen en meer landschapsbeheer.",
    },
    // 10 Defence & foreign policy
    Tpl {
        worse: [
            "Defensie onder druk: dreiging neemt toe, middelen tekort",
            "Kabinet verdeeld over buitenlands beleid; {min} waarschuwt",
            "Internationale spanningen lopen op: Kamer diep bezorgd",
        ],
        better: [
            "Defensie-investeringen goedgekeurd: bondgenoten tevreden",
            "Buitenlandakkoord bereikt: {min} spreekt van doorbraak",
            "Meer middelen voor defensie na debat in Den Haag",
        ],
        detail_worse: "Militaire planners luiden de noodklok over munitievoorraden en uitgestelde aankopen; de oppositie eist opheldering.",
        detail_better: "De eerste extra eenheden zijn opgeleid en uitgerust; bondgenoten reageren positief op de Nederlandse bijdrage.",
    },
    // 11 Law & order
    Tpl {
        worse: [
            "Criminaliteit neemt toe in {p}: burgemeesters slaan alarm",
            "Politiecapaciteit schiet tekort; {min} belooft actie",
            "Veiligheidsgevoel in {p} daalt hard na reeks incidenten",
        ],
        better: [
            "Politie zichtbaarder in {p}: overlast daalt",
            "Veiligheidsakkoord: meer agenten en camera's in {p}",
            "Minder criminaliteit: {p} tevreden over aanpak",
        ],
        detail_worse: "Inbraken en straatroven in {p} liggen nu ruim boven het langjarig gemiddelde; de politie vraagt om versterking.",
        detail_better: "Extra wijkagenten en buurtpreventie werpen vruchten af: het aantal aangiftes daalt in {p}.",
    },
    // 12 Civil liberties
    Tpl {
        worse: [
            "Privacywaakhond waarschuwt: burgers in {p} onder verscherpt toezicht",
            "Kritiek groeit op nieuwe bevoegdheden voor {min}",
            "Grondrechten onder druk, waarschuwen juristen en rechters",
        ],
        better: [
            "Rechter fluit kabinet terug: meer waarborgen voor burgers",
            "Privacyakkoord: nieuwe regels beschermen burgers beter",
            "Hervorming justitie: meer rechtszekerheid en toezicht",
        ],
        detail_worse: "De Autoriteit Persoonsgegevens noemt de uitbreiding van bevoegdheden buitenproportioneel en dreigt met handhaving.",
        detail_better: "De Tweede Kamer schrapt omstreden bevoegdheden en versterkt de onafhankelijke toetsing.",
    },
    // 13 Regional autonomy
    Tpl {
        worse: [
            "Regio's eisen meer zeggenschap: {p} start eigen initiatief",
            "Spanning tussen Den Haag en provincies loopt op",
            "Bestuursakkoord onder druk: regio's voelen zich genegeerd",
        ],
        better: [
            "Akkoord over decentralisatie: {p} krijgt meer ruimte",
            "Regio en Rijk vinden elkaar: bestuursakkoord getekend",
            "Meer autonomie voor provincies: Kamer stemt in",
        ],
        detail_worse: "Provinciale bestuurders klagen dat besluiten over wonen, natuur en vervoer worden doorgedrukt zonder overleg.",
        detail_better: "Provincies krijgen eigen budgetten en beslissingsbevoegdheid voor regionale projecten.",
    },
    // 14 Data & innovation
    Tpl {
        worse: [
            "Datalek treft overheden: zorgen groeien in {p}",
            "Innovatiebeleid onder vuur; {min} erkent achterstand",
            "Digitale infrastructuur kwetsbaar: experts waarschuwen",
        ],
        better: [
            "Investeringen in innovatie trekken aan: {p} profiteert",
            "Digitaal akkoord: betere bescherming en sneller netwerk",
            "Techbedrijven kiezen voor {p}: banen erbij",
        ],
        detail_worse: "Meerdere gemeenten melden inbreuken op systemen; burgers krijgen advies hun gegevens extra te beschermen.",
        detail_better: "Nieuwe datacenters en onderzoeksinstituten kondigen uitbreiding aan; de werkgelegenheid in de technologiesector groeit.",
    },
    // 15 Infrastructure
    Tpl {
        worse: [
            "Werkzaamheden lopen vast: files in {p} nemen toe",
            "Onderhoud bruggen en tunnels flink duurder; {min} onder druk",
            "Spoorstoringen rijgen zich aaneen: reizigers woedend",
        ],
        better: [
            "Infrastructuurimpuls: investeringen in wegen en spoor",
            "Sneller herstel na storingen; {p} ziet verbetering",
            "Onderhoudsakkoord getekend: minder overlast voor reizigers",
        ],
        detail_worse: "Rijkswaterstaat meldt dat achterstallig onderhoud oploopt; vervoerders klagen over vertragingen en extra kosten.",
        detail_better: "De eerste projecten zijn afgerond; reizigers in {p} merken minder vertraging op het spoor.",
    },
];

/// Substitute `{p}`, `{min}`, `{n}`, `{pct}` in a template.
fn fill(tpl: &str, province: &str, minister: &str, n: u32, pct: i32) -> String {
    tpl.replace("{p}", province)
        .replace("{min}", minister)
        .replace("{n}", &n.to_string())
        .replace("{pct}", &pct.to_string())
}

fn metric(topic: usize, dir: i32, ctx: &Ctx<'_>, rng: &mut Rng) -> String {
    let up = 4 + rng.below(9) as u32;
    let weeks = 8 + rng.below(18) as u32;
    let pct = 2 + rng.below(6) as i32;
    match (topic, dir > 0) {
        (6, true) => format!(
            "Aanvragen liggen {}% hoger dan vorig jaar; de wachttijd voor een eerste gesprek is opgelopen tot {} weken.",
            up, weeks
        ),
        (6, false) => format!(
            "Het aantal nieuwe aanvragen daalt met {}%; de opvangcapaciteit komt daarmee weer binnen de afspraken.",
            pct
        ),
        (5, true) => format!(
            "De gemiddelde wachttijd voor een sociale huurwoning is nu {} jaar; de gemiddelde koopprijs steeg met {}%.",
            (1 + rng.below(4)), up
        ),
        (5, false) => format!(
            "Er zijn {}honderd woningen bijgekomen; de prijsstijging zwakt af tot {}%.",
            up, pct
        ),
        (8, true) => format!(
            "De kale stroomprijs steeg met {}%; het aantal bedrijven op de wachtlijst voor een aansluiting groeide met {}%.",
            pct, up
        ),
        (8, false) => format!(
            "De stroomprijs daalt met {}% en {}duizend huishoudens zijn aangesloten op nieuwe capaciteit.",
            pct, up
        ),
        (9, true) => format!(
            "{} bedrijven in de provincie wachten op een natuurvergunning. Boerenorganisaties kondigen protesten aan.",
            up * 3
        ),
        (9, false) => format!(
            "{} bedrijven kregen in de afgelopen weken weer een vergunning.",
            up * 4
        ),
        (11, true) => format!(
            "Het aantal aangiftes steeg met {}%; de politie heeft {} vacatures openstaan.",
            pct, up * 20
        ),
        (11, false) => format!(
            "Het aantal aangiftes daalde met {}%; er kwamen {} wijkagenten bij.",
            pct, up * 3
        ),
        (2, true) => format!(
            "De gemiddelde wachttijd voor een planbare ingreep loopt op tot {} weken; het personeelstekort bedraagt {} procent.",
            weeks, up * 2
        ),
        (2, false) => format!(
            "De wachttijd daalde naar {} weken en het tekort werd met {} procent verkleind.",
            weeks.saturating_sub(3), pct
        ),
        (10, true) => format!(
            "De operationele gereedheid daalde met {}%; uitstel van aankopen kost {}", pct, up * 100
        ),
        (10, false) => format!(
            "De gereedheid steeg met {}%;extra materiaal ter waarde van {} miljoen euro is besteld.",
            pct, up * 50
        ),
        _ => format!(
            "De druk op de sector is met {}% toegenomen en {} van de betrokken instellingen melden problemen; de werkloosheid staat landelijk op {:.1}%.",
            pct, up * 5, ctx.unemployment * 100.0
        ),
    }
}

pub fn story(
    topic: usize,
    dir: i32,
    stage: u8,
    region: Option<usize>,
    strength: f32,
    ctx: &Ctx<'_>,
    rng: &mut Rng,
) -> GenStory {
    let t = topic.min(15);
    let tp = &TPL[t];
    let province = match region {
        Some(r) if r < NREGIONS => REGIONS[r],
        _ => "Den Haag",
    };
    let arr = if dir > 0 { &tp.worse } else { &tp.better };
    // A province-targeted directive must name its province: templates carrying {p} use
    // the slot, others get the province as a dateline prefix. Variety comes from the day's
    // rng plus the stage so repeat days are not copies of one line.
    let local = region.is_some();
    let base = if local {
        let idx = (stage as usize + rng.below(3)) % 3;
        arr[idx]
    } else {
        let bank = match stage {
            0 => [arr[0], arr[1]],
            1 => [arr[1], arr[2]],
            _ => [arr[2], arr[0]],
        };
        bank[rng.below(bank.len())]
    };
    let prefix = if local {
        match stage {
            0 => "",
            1 => "Opvolging: ",
            _ => "Na weken van druk: ",
        }
    } else {
        match stage {
            0 => "",
            1 => "UPDATE: ",
            _ => "NA WEKEN VAN DRUK: ",
        }
    };
    let dateline = if local && !base.contains("{p}") {
        format!("{province}: ")
    } else {
        String::new()
    };
    let headline = format!("{prefix}{dateline}{}", fill(base, province, &ctx.minister, 0, 0));
    let detail = fill(
        if dir > 0 { tp.detail_worse } else { tp.detail_better },
        province,
        &ctx.minister,
        0,
        0,
    );
    let metric_line = metric(t, dir, ctx, rng);
    let leader = ctx.leader;
    let gov = &ctx.govt_abbr;
    let quote = if dir > 0 {
        let qs = [
            format!("Leader of the opposition {leader} demanded a vote in the Chamber."),
            format!("MPs from {gov} insisted the cabinet still has the situation under control."),
            format!("{leader} said the government \"has lost its grip\" on the dossier."),
        ];
        qs[rng.below(3)].clone()
    } else {
        let qs = [
            format!("{leader} welcomed the progress but said the House will keep watching the figures."),
            format!("Ministers from {gov} called it proof that the chosen course is working."),
            format!("{leader} said the numbers must now hold for more than one week."),
        ];
        qs[rng.below(3)].clone()
    };
    let stage_word = match stage {
        0 => "The first reports of the shift came this morning.",
        1 => "The development is now dominating the political week.",
        _ => "Officials suggest the worst of the pressure is behind the province.",
    };
    let body = format!(
        "{detail} {metric_line} {stage_word} {quote} Government approval stands at {:.0}%.",
        ctx.approval
    );
    let sev = strength.clamp(0.5, 3.0);
    let tone = if dir > 0 {
        (-0.28 - 0.15 * sev - 0.08 * stage as f32).clamp(-0.85, 0.0)
    } else {
        (0.22 + 0.12 * sev + 0.05 * stage as f32).clamp(0.0, 0.7)
    };
    let weight = (0.55 + 0.18 * sev + 0.10 * stage as f32).clamp(0.3, 1.3);
    GenStory {
        headline,
        body,
        tone,
        weight,
        sensitive: tone < -0.5,
        stage,
    }
}

/// True when `text` looks like a corpus headline that would contradict a directive on the
/// same topic (a falls/down line while pressure is worsening, or a reversed direction).
pub fn contradicts(text: &str, dir: i32) -> bool {
    let t = text.to_lowercase();
    let up_words = ["instroom daalt", "minder asiel", "prijzen dalen", "wachtlijsten dalen", "afgenomen", "verbetering", "hersteld", "tevreden", "akkoord bereikt"];
    let down_words = ["stijg", "loopt op", "slaat alarm", "instroom neemt toe", "crisis", "tekort", "woedend", "protest"];
    if dir > 0 {
        up_words.iter().any(|w| t.contains(w))
    } else {
        down_words.iter().any(|w| t.contains(w)) && !up_words.iter().any(|w| t.contains(w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(leader: &'a str) -> Ctx<'a> {
        Ctx {
            day: 10,
            approval: 37.5,
            unemployment: 0.041,
            growth: 0.012,
            inflation: 0.023,
            minister: "Jan Jansen".to_string(),
            leader,
            govt_abbr: "D66–VVD–CDA".to_string(),
            party_abbrs: vec!["D66".into(), "PVV".into()],
            party_leaders: vec!["Rob Jetten".into(), "Geert Wilders".into()],
        }
    }

    #[test]
    fn generates_topic_specific_headlines() {
        let c = ctx("Geert Wilders");
        let mut rng = Rng::new(7);
        let s = story(6, 1, 0, Some(2), 2.0, &c, &mut rng);
        assert!(s.headline.contains("Asiel") || s.headline.contains("asiel"), "{}", s.headline);
        assert!(s.headline.contains("Drenthe"), "{}", s.headline);
        assert!(s.tone < -0.3);
        assert!(s.body.contains("Government approval stands at 38%"), "{}", s.body);
        let b = story(5, -1, 1, None, 1.5, &c, &mut rng);
        assert!(b.tone > 0.0);
        assert!(b.headline.starts_with("UPDATE: "), "{}", b.headline);
    }

    #[test]
    fn contradiction_filter_flags_reversed_lines() {
        assert!(contradicts("Asielinstroom daalt: opvang krijgt lucht", 1));
        assert!(!contradicts("Asielinstroom daalt: opvang krijgt lucht", -1));
        assert!(contradicts("Huizenprijzen stijgen opnieuw", -1));
    }
}
