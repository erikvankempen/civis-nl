//! Static world facts: names, regions, issues, calendar.

pub const COUNTRY: &str = "Republic of Civis";
pub const CAPITAL: &str = "Crownburg";
pub const NEWSPAPER: &str = "The Civis Gazette";
pub const NPARTIES: usize = 7;
pub const NISSUES: usize = 16;
pub const NREGIONS: usize = 6;
pub const CHAMBER_SEATS: usize = 120;
pub const SENATE_SEATS: usize = 36;
pub const REGIONAL_COUNCIL_SEATS: u32 = 45;
pub const MAJORITY: u32 = 61;

pub const REGIONS: [&str; NREGIONS] = [
    "Crownburg",
    "Northmark",
    "Southmark",
    "Lindenwold",
    "Sandcoast",
    "Campine",
];
pub const REGION_POP: [f32; NREGIONS] = [0.24, 0.17, 0.19, 0.13, 0.15, 0.12];

pub const ISSUES: [&str; NISSUES] = [
    "Tax progressivity",
    "Welfare generosity",
    "Healthcare",
    "Education",
    "Pensions",
    "Housing",
    "Immigration",
    "Integration",
    "Climate & energy",
    "Agriculture & rural",
    "Defence & foreign policy",
    "Law & order",
    "Civil liberties",
    "Regional autonomy",
    "Data & innovation",
    "Infrastructure",
];

pub const MINISTRIES: [&str; 12] = [
    "Finance",
    "Interior & Kingdom",
    "Foreign Affairs",
    "Defence",
    "Justice & Security",
    "Health",
    "Education & Science",
    "Housing & Spatial Planning",
    "Climate & Energy",
    "Agriculture & Nature",
    "Social Affairs & Employment",
    "Infrastructure & Media",
];

pub const PARTY_NAMES: [&str; NPARTIES] = [
    "Christian Democratic Union",
    "Social Democratic Party",
    "Free Liberals",
    "Green Alternative",
    "People's Party for Renewal",
    "Regional Alliance",
    "Workers' Front",
];
pub const PARTY_ABBR: [&str; NPARTIES] = ["CDU", "SDP", "FL", "GA", "PPR", "RA", "WF"];
pub const PARTY_LEADERS: [&str; NPARTIES] = [
    "Margaret Ellery",
    "Daniel Oakes",
    "Clara Winslow",
    "Tessa Linden",
    "Victor Hale",
    "Owen Craddock",
    "Mira Dunmore",
];
/// 0..100 per issue; higher = more public / progressive / open (see PLAN.md).
pub const PARTY_POSITIONS: [[f32; NISSUES]; NPARTIES] = [
    [45., 55., 60., 55., 55., 45., 40., 40., 45., 60., 55., 55., 45., 40., 45., 55.],
    [70., 75., 70., 70., 65., 60., 55., 55., 65., 45., 45., 45., 60., 40., 55., 65.],
    [30., 35., 40., 50., 40., 55., 65., 55., 45., 35., 55., 45., 70., 30., 70., 50.],
    [65., 65., 70., 70., 55., 65., 70., 75., 90., 60., 35., 35., 85., 35., 65., 65.],
    [35., 40., 50., 45., 60., 35., 15., 20., 25., 65., 75., 85., 30., 55., 40., 45.],
    [50., 55., 55., 55., 50., 50., 50., 50., 50., 75., 45., 50., 55., 90., 45., 50.],
    [85., 85., 80., 80., 75., 70., 60., 65., 70., 40., 30., 35., 75., 35., 50., 70.],
];
pub const PARTY_BASE: [f32; NPARTIES] = [0.24, 0.22, 0.14, 0.11, 0.13, 0.08, 0.08];
/// Latent traits: charisma, competence, integrity, authoritarianism, energy.
pub const LEADER_TRAITS: [[f32; 5]; NPARTIES] = [
    [0.55, 0.62, 0.66, 0.25, 0.55],
    [0.60, 0.60, 0.62, 0.20, 0.62],
    [0.55, 0.58, 0.60, 0.18, 0.55],
    [0.58, 0.54, 0.70, 0.15, 0.55],
    [0.72, 0.42, 0.32, 0.78, 0.70],
    [0.48, 0.55, 0.58, 0.22, 0.50],
    [0.52, 0.50, 0.64, 0.30, 0.52],
];

pub const FIRST_NAMES: [&str; 36] = [
    "Ada", "Alan", "Alice", "Arthur", "Beatrice", "Ben", "Cara", "Charles", "Clare",
    "David", "Edith", "Edward", "Eleanor", "Felix", "Fiona", "George", "Grace", "Hannah",
    "Henry", "Iris", "Jack", "Jane", "Julian", "Kate", "Liam", "Lucy", "Miles", "Nora",
    "Oscar", "Rose", "Ruth", "Sam", "Sylvia", "Thomas", "Violet", "William",
];
pub const LAST_NAMES: [&str; 36] = [
    "Abbott", "Ashby", "Barlow", "Bennett", "Caldwell", "Carter", "Dalton", "Ellery",
    "Fairfax", "Fletcher", "Grant", "Hale", "Harlow", "Ingram", "Keaton", "Langford",
    "Mercer", "Milton", "North", "Orton", "Pryce", "Quill", "Redfern", "Shaw",
    "Sloane", "Thorne", "Trent", "Vale", "Ward", "West", "Whitlock", "Winslow", "York",
    "Ames", "Dunmore", "Craddock",
];

pub fn random_name(rng: &mut crate::rng::Rng) -> String {
    format!(
        "{} {}",
        FIRST_NAMES[rng.below(FIRST_NAMES.len())],
        LAST_NAMES[rng.below(LAST_NAMES.len())]
    )
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

/// Day 0 = 1 January 2027.
pub fn date_label(day: u32) -> String {
    let mut year = 2027u32;
    let mut remaining = day;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let len = if leap { 366 } else { 365 };
        if remaining < len {
            break;
        }
        remaining -= len;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let mut lens = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if leap {
        lens[1] = 29;
    }
    let mut month = 0usize;
    while remaining >= lens[month] {
        remaining -= lens[month];
        month += 1;
    }
    format!("{} {} {}", remaining + 1, MONTHS[month], year)
}

/// ISO-ish date file label.
pub fn date_file(day: u32) -> String {
    let mut year = 2027u32;
    let mut remaining = day;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let len = if leap { 366 } else { 365 };
        if remaining < len {
            break;
        }
        remaining -= len;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let mut lens = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if leap {
        lens[1] = 29;
    }
    let mut month = 0usize;
    while remaining >= lens[month] {
        remaining -= lens[month];
        month += 1;
    }
    format!("{:04}-{:02}-{:02}", year, month + 1, remaining + 1)
}

pub const WEEKDAYS: [&str; 7] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];

pub fn weekday(day: u32) -> u8 {
    // 1 Jan 2027 is a Friday (4 if Mon=0).
    ((4 + day) % 7) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_labels() {
        assert_eq!(date_label(0), "1 January 2027");
        assert_eq!(date_label(364), "31 December 2027");
        assert_eq!(date_label(365), "1 January 2028");
        assert_eq!(date_file(31), "2027-02-01");
    }
}
