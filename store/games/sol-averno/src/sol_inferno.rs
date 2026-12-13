//! First shift on Port Averno. All progress is optional and local to the current run.
//! A precinct keeps one statement. Repeated visits never count as independent testimony.
use super::{
    city::{self, Point},
    island::{COURTS, OUTPOSTS},
    world::World,
};
pub const CIRCLES: [&str; 9] = [
    "I   Limbo",
    "II   Lust",
    "III   Gluttony",
    "IV   Greed",
    "V   Wrath",
    "VI   Heresy",
    "VII   Violence",
    "VIII   Fraud",
    "IX   Treachery",
];
pub const SEATS: [Point; 9] = [
    COURTS[0],
    (63200, 22600),
    COURTS[1],
    COURTS[2],
    (-48000, -78500),
    COURTS[3],
    (-99900, 76400),
    (-64500, 80200),
    COURTS[4],
];
pub const CREWS: [&str; 5] = [
    "First Precinct",
    "Lucero Watch",
    "Harbour Division",
    "Cinder Patrol",
    "Cocytus Hall",
];
pub const SIGN: [&str; 9] = [
    "First Precinct",
    "Sirocco Club",
    "Lucero Watch",
    "Harbour Division",
    "Styx Saltworks",
    "Cinder Patrol",
    "Red Quarry",
    "False Ledger",
    "Cocytus Hall",
];
pub const DISTRICTS: [&str; 9] = [
    "Port Averno",
    "Isla Lucero",
    "Isla Lucero",
    "Cayo Sur",
    "Cayo Sur",
    "Isla Cinder",
    "Isla Cinder",
    "Isla Cinder",
    "Isla Cinder",
];
pub const HOUSES: [usize; 5] = [0, 2, 3, 5, 8];
const FILES: [&str; 4] = [
    "Malakor     Your permit to arrive is pending. Bring this receipt to Cocytus.",
    "Vesper     The radar clocked your reflection. I filed the sea as a witness.",
    "Tithe     We charged you for a bridge both ways. Take the original invoice.",
    "The Clerk     That confession was signed tomorrow. Keep the carbon copy.",
];
const SUMMONS: [&str; 9] = [
    "I   /   Limbo     The queue for arrivals starts here.",
    "II   /   Lust     Sirocco Club. The wind brings everyone back.",
    "III   /   Gluttony     The watch has ordered a second coastline.",
    "IV   /   Greed     Harbour Division. All change belongs to the city.",
    "V   /   Wrath     The old salt pans still boil at night.",
    "VI   /   Heresy     Cinder Patrol. Appeals heard before arrests.",
    "VII   /   Violence     Red Quarry. The last shift never clocked out.",
    "VIII   /   Fraud     False Ledger. The village appears twice on the books.",
    "IX   /   Treachery     Cocytus Hall. The Chaos Demons are in session.",
];
#[derive(Clone, Copy)]
pub struct Docket {
    pub seals: u8,
    pub visited: u16,
    pub lessons: u8,
    pub hearing: u16,
    pub ruled: bool,
    pub stamp: u8,
    pub intro: bool,
}
impl Docket {
    pub const EMPTY: Self = Self {
        seals: 0,
        visited: 0,
        lessons: 0,
        hearing: 0,
        ruled: false,
        stamp: 0,
        intro: false,
    };
}
pub fn near(w: &World) -> Option<usize> {
    if w.contract != city::CITY || !w.street.mob.foot {
        return None;
    }
    COURTS
        .iter()
        .position(|&(x, z)| (w.player.x - x).abs() <= 410 && (w.player.s - z as i64).abs() <= 480)
}
pub fn prompt(w: &World) -> Option<(&'static str, &'static str)> {
    let i = near(w)?;
    if w.quests.active_quest != 0 || w.quests.speaker_timer > 0 || w.city.docket.hearing > 0 {
        return None;
    }
    if i < 4 && w.city.docket.seals & (1 << i) != 0 {
        return None;
    }
    Some((
        if w.pad { "B" } else { "E" },
        if i < 4 {
            "Collect statement"
        } else if w.city.docket.ruled {
            "Hear ruling"
        } else {
            "Convene council"
        },
    ))
}
pub fn talk(w: &mut World) -> bool {
    if prompt(w).is_none() {
        return false;
    }
    let Some(i) = near(w) else { return false };
    let d = &mut w.city.docket;
    if i < 4 {
        d.seals |= 1 << i;
        if i == 0 {
            d.lessons |= 8;
        }
        w.quests.say(FILES[i], 150, true);
    } else {
        d.hearing = 336;
        d.stamp = d.seals;
        w.quests.say(
            "Malakor     All rise. The Ninth Circle will now consider your parking ticket.",
            104,
            true,
        );
    }
    true
}
pub fn advance(w: &mut World) {
    let pos = (w.player.x, w.player.s as i32);
    let inside = super::buildings::inside(w);
    let here = near(w);
    let c = &mut w.city;
    let d = &mut c.docket;
    if d.hearing > 0 {
        if here != Some(4) || w.quests.active_quest != 0 {
            d.hearing = 0;
            if w.quests.active_quest == 0 {
                w.quests.say(
                    "Clerk     Hearing adjourned. The defendant has left the ice.",
                    76,
                    false,
                );
            }
        } else {
            d.hearing -= 1;
            if d.hearing == 224 {
                w.quests.say(
                    if d.stamp == 15 {
                        "Vesper     Four original statements. One bears a date from tomorrow."
                    } else {
                        "Vesper     The other precincts have yet to submit their statements."
                    },
                    105,
                    true,
                );
            }
            if d.hearing == 112 {
                if d.stamp == 15 {
                    if !d.ruled {
                        // The ruling clears the ticket. No score or mechanical bonus.
                        d.ruled = true;
                    }
                    w.quests.say(
                        "Tithe     The ticket predates the offence. Dismissed. Bill the clock.",
                        110,
                        true,
                    );
                } else {
                    w.quests.say(
                        "Tithe     Bring all four originals. Copies of the same slip count once.",
                        110,
                        false,
                    );
                }
            }
        }
        return;
    }
    let old = d.lessons;
    if c.travel >= 1100 {
        d.lessons |= 1;
    }
    if inside {
        d.lessons |= 4;
    }
    let port = super::island::island_id(pos.0, pos.1) == 0;
    if !port {
        d.intro = true;
    }
    if !d.intro && w.tick >= 18 && w.tick <= 150 && port {
        d.intro = true;
        c.banner = if w.pad {
            "Port Averno   /   First shift      Click right stick for your optional induction."
        } else {
            "Port Averno   /   First shift      Open M for your optional induction."
        };
        c.banner_timer = 128;
    }
    for (i, &(x, z)) in SEATS.iter().enumerate() {
        if d.visited & (1 << i) == 0 && (x - pos.0).abs() <= 1400 && (z - pos.1).abs() <= 1400 {
            d.visited |= 1 << i;
            if w.quests.active_quest == 0 {
                c.banner = SUMMONS[i];
                c.banner_timer = 144;
            }
        }
    }
    if d.lessons == 15 && old != 15 && port {
        c.banner = "First shift complete    /    All four islands are yours to explore.";
        c.banner_timer = 270;
    }
}
pub fn checks(w: &mut World) -> bool {
    use super::physics::step_world;
    w.start_contract(city::CITY);
    step_world(w, 0, 131072);
    step_world(w, 0, 4096);
    if !w.city.detail || w.street.mob.foot || w.tick != 0 {
        return false;
    }
    step_world(w, 0, 4096);
    if w.city.detail || w.street.mob.foot {
        return false;
    }
    step_world(w, 0, 256);
    if city::selection(w) != SEATS[0] {
        return false;
    }
    for i in 0..9 {
        if city::selection(w) != SEATS[i] || !city::clear(SEATS[i].0, SEATS[i].1, 40) {
            return false;
        }
        if i != 8 {
            step_world(w, 0, 256);
        }
    }
    step_world(w, 0, 32);
    if w.city.pin != Some(COURTS[4]) || w.tick != 0 {
        return false;
    }
    w.start_contract(city::CITY);
    for &i in &[4usize, 0, 1, 2, 3, 4, 4] {
        let (x, z) = COURTS[i];
        if city::clear(x - 410, z + 255, 33)
            || city::clear(x + 410, z + 255, 113)
            || OUTPOSTS[13 + i].label != CREWS[i]
            || city::clear(x, z + 1000, 33)
        {
            return false;
        }
        for k in 0..=12 {
            if !city::clear(x, z - 1200 + k * 100, 36) {
                return false;
            }
        }
        w.player.x = x;
        w.player.s = z as i64;
        w.street.mob.foot = false;
        if talk(w) {
            return false;
        }
        w.street.mob.foot = true;
        w.quests.speaker_timer = 0;
        if !talk(w) {
            return false;
        }
        if i == 4 {
            let before = w.score;
            let paid = w.city.docket.ruled;
            for _ in 0..336 {
                advance(w);
            }
            if w.score != before || w.city.docket.ruled != (paid || w.city.docket.seals == 15) {
                return false;
            }
        } else {
            w.quests.speaker_timer = 0;
            if talk(w) {
                return false;
            }
        }
    }
    w.city.docket.ruled && w.city.docket.seals == 15
}
