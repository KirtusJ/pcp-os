//! Sol Averno named street contacts, short satirical stories, and emergent urban quests.
//!
//! Contacts live persistently along the coastal promenade in the same road-relative coordinate
//! frame as traffic and pedestrians (`s` in cm, `x` in cm). Interacting shares the existing
//! `E` (keyboard) / `B` (XInput) action when slow curbside or on foot, never hijacking high-speed
//! horn usage and never adding an exit-car prompt. Zero floats, zero alloc, deterministic.

use super::world::{World, MAX_TRAFFIC, VEH_ENFORCER};

pub const CONTACT_COUNT: usize = 5;
pub const TALK_SPEED_MAX: i32 = 22; // Curbside crawl or on foot
pub const TALK_DIST_S: i64 = 520;
pub const TALK_DIST_X: i32 = 560;
pub const DROP_DIST_S: i64 = 480;
pub const DROP_DIST_X: i32 = 540;

pub const QUEST_NONE: u8 = 0;
pub const QUEST_ESPRESSO: u8 = 1; // Vespera: fast no-hit delivery to curbside valet dock
pub const QUEST_STUNT: u8 = 2; // Barnaby: 1 ramp airtime OR 3 near-misses notarized
pub const QUEST_AUDIT: u8 = 3; // Vex-Null: force 2 real Chaos Demon ACR reversals
pub const QUEST_SWAP: u8 = 4; // Rocco: step out, switch vehicles, drive 180 m cleanly
pub const QUEST_DRIFT: u8 = 5; // Sable: hold 45 ticks (1.5 s) of clean drift for cover shot

#[derive(Clone, Copy)]
pub struct Contact {
    pub s: i64,
    pub x: i32,
    pub quest: u8,
    pub done_count: u8,
    pub cooldown: i32,
}

impl Contact {
    pub const EMPTY: Self = Self {
        s: 0,
        x: 950,
        quest: QUEST_ESPRESSO,
        done_count: 0,
        cooldown: 0,
    };
}

pub struct ContactMeta {
    pub name: &'static str,
    pub role: &'static str,
    pub quest_title: &'static str,
    pub pitch: &'static str,
    pub win_line: &'static str,
    pub fail_line: &'static str,
    pub coat_rgb: u32,
    pub accent_rgb: u32,
    pub skin_rgb: u32,
    pub has_horns: bool,
    pub prop_kind: u8, // 0=espresso cup, 1=brass ledger, 2=audit slate, 3=broker keys, 4=camera
}

pub const CONTACTS: [ContactMeta; CONTACT_COUNT] = [
    ContactMeta {
        name: "Vespera",
        role: "Palazzo Concierge",
        quest_title: "Scalding Pour",
        pitch: "Vespera: Triple ristretto to Valet Dock ahead. Keep it quick and scratch-free.",
        win_line: "Vespera: Still blistering. Five stars, zero tip, eternal gratitude.",
        fail_line: "Vespera: The foam collapsed on impact. The yacht broker is inconsolable.",
        coat_rgb: 0xd6b47c,
        accent_rgb: 0x261d24,
        skin_rgb: 0xc28466,
        has_horns: false,
        prop_kind: 0,
    },
    ContactMeta {
        name: "Barnaby",
        role: "Crypto-Notary",
        quest_title: "Witnessed Flair",
        pitch: "Barnaby: Nail one ramp jump or three close shaves so I can notarize your aura.",
        win_line: "Barnaby: Witnessed and sealed in brimstone. Counts as a tax write-off.",
        fail_line: "Barnaby: Audit window closed. Your aura remains legally mundane.",
        coat_rgb: 0x562b4e,
        accent_rgb: 0xe6b85c,
        skin_rgb: 0x9c654b,
        has_horns: false,
        prop_kind: 1,
    },
    ContactMeta {
        name: "Vex-Null",
        role: "Off-Duty Chaos Demon",
        quest_title: "Adversarial Audit",
        pitch: "Vex-Null: Outfox a Chaos Demon patrol twice - force two ACR lane retractions.",
        win_line: "Vex-Null: Two formal retractions! Malakor's claim is UNRESOLVED. Fine waived.",
        fail_line: "Vex-Null: Patrol lost interest before a second counterexample. Try harder.",
        coat_rgb: 0x1e1926,
        accent_rgb: 0xd93832,
        skin_rgb: 0x8f3f3a,
        has_horns: true,
        prop_kind: 2,
    },
    ContactMeta {
        name: "Rocco",
        role: "Marina Broker",
        quest_title: "Curbside Swap",
        pitch: "Rocco: Step out, borrow any other ride on the strip, and roll it 180 meters.",
        win_line: "Rocco: Clean lease reassignment. Tell the Demons it was a test drive.",
        fail_line: "Rocco: Deal fell through. My buyer leased an armored golf cart.",
        coat_rgb: 0x245c66,
        accent_rgb: 0xe4be72,
        skin_rgb: 0xb87a58,
        has_horns: false,
        prop_kind: 3,
    },
    ContactMeta {
        name: "Sable",
        role: "Riviera Photographer",
        quest_title: "Apex Silhouette",
        pitch: "Sable: Eclipse light fades fast. Give me 1.5 seconds of clean sideways drift.",
        win_line: "Sable: Wet asphalt reflection nailed. You look terrifyingly expensive.",
        fail_line: "Sable: Scraped the shot. My editor refuses to retouch guardrails.",
        coat_rgb: 0xb64a36,
        accent_rgb: 0x24202b,
        skin_rgb: 0x7c4a36,
        has_horns: false,
        prop_kind: 4,
    },
];

pub struct QuestState {
    pub contacts: [Contact; CONTACT_COUNT],
    pub active_quest: u8,
    pub active_contact: usize,
    pub timer: i32,
    pub drop_s: i64,
    pub drop_x: i32,
    pub progress: i32,
    pub goal: i32,
    pub start_collisions: i32,
    pub swapped_slot: usize,
    pub start_near_misses: i32,
    pub start_reversals: u32,
    pub start_slot: usize,
    pub swap_start_s: i64,
    pub swapped: bool,
    pub completed: u32,
    pub speaker_line: &'static str,
    pub speaker_timer: i32,
    pub outcome_positive: bool,
}

impl QuestState {
    pub const fn new() -> Self {
        Self {
            contacts: [Contact::EMPTY; CONTACT_COUNT],
            active_quest: QUEST_NONE,
            active_contact: 0,
            timer: 0,
            drop_s: 0,
            drop_x: 920,
            progress: 0,
            goal: 1,
            start_collisions: 0,
            swapped_slot: 0,
            start_near_misses: 0,
            start_reversals: 0,
            start_slot: 0,
            swap_start_s: 0,
            swapped: false,
            completed: 0,
            speaker_line: "",
            speaker_timer: 0,
            outcome_positive: true,
        }
    }

    pub fn reset(&mut self, contract: usize) {
        *self = Self::new();
        // In Sol Averno Cruise (contract 3), place Vespera close ahead (~26 m) for immediate discovery.
        let first_s: i64 = if contract == 3 { 3_800 } else { 6_400 };
        let spacing: i64 = if contract == 3 { 7_400 } else { 8_200 };
        let sides = [940i32, -940, 940, -940, 940];
        let quests = [
            QUEST_ESPRESSO,
            QUEST_STUNT,
            QUEST_AUDIT,
            QUEST_SWAP,
            QUEST_DRIFT,
        ];
        for i in 0..CONTACT_COUNT {
            self.contacts[i] = Contact {
                s: first_s + (i as i64) * spacing,
                x: sides[i],
                quest: quests[i],
                done_count: 0,
                cooldown: 0,
            };
        }
    }

    pub fn say(&mut self, line: &'static str, ticks: i32, positive: bool) {
        self.speaker_line = line;
        self.speaker_timer = ticks;
        self.outcome_positive = positive;
    }

    pub fn has_drop_zone(&self) -> bool {
        self.active_quest == QUEST_ESPRESSO
    }

    pub fn active_meta(&self) -> Option<&'static ContactMeta> {
        if self.active_quest == QUEST_NONE {
            None
        } else {
            Some(&CONTACTS[self.active_contact % CONTACT_COUNT])
        }
    }
}

/// Finds the nearest contact eligible for interaction (`E` / `B`) when on foot or slow curbside.
pub fn nearby_contact(w: &World) -> Option<usize> {
    if w.contract == super::city::CITY && super::buildings::inside(w) {
        return None;
    }
    if !w.street.mob.foot && w.player.speed.abs() > TALK_SPEED_MAX {
        return None;
    }
    let ps = w.player.s;
    let px = w.player.x;
    let mut best: Option<(usize, i64)> = None;
    for (i, c) in w.quests.contacts.iter().enumerate() {
        if c.cooldown > 0 {
            continue;
        }
        let ds = (c.s - ps).abs();
        let dx = (c.x - px).abs();
        if ds <= TALK_DIST_S && dx <= TALK_DIST_X {
            let d = ds + i64::from(dx);
            if best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
    }
    best.map(|(i, _)| i)
}

/// Restrained contextual interaction prompt for HUD (shares keyboard `E` / controller `B`).
pub fn contact_prompt(w: &World) -> Option<(&'static str, &'static str)> {
    if let Some(a) = super::inferno::prompt(w) {
        return Some(a);
    }
    let idx = nearby_contact(w)?;
    // Avoid an immediate repeat prompt over the line the player just triggered.
    if w.quests.speaker_timer > 0
        && w.quests.active_quest != QUEST_NONE
        && idx == w.quests.active_contact
    {
        return None;
    }
    let meta = &CONTACTS[idx];
    let action = if w.quests.active_quest == QUEST_NONE {
        if w.pad {
            "B   Talk"
        } else {
            "E   Talk"
        }
    } else if w.quests.active_contact == idx {
        if w.pad {
            "B   Check in"
        } else {
            "E   Check in"
        }
    } else if w.pad {
        "B   Switch job"
    } else {
        "E   Switch job"
    };
    Some((action, meta.name))
}

/// Attempts to talk to a nearby contact when `E`/`B` is pressed.
/// Returns `true` if handled (suppressing horn so curbside talk feels intentional).
pub fn try_interact(w: &mut World) -> bool {
    if super::inferno::talk(w) {
        return true;
    }
    let Some(idx) = nearby_contact(w) else {
        return false;
    };
    let c = w.quests.contacts[idx];
    let meta = &CONTACTS[idx];

    if w.quests.active_quest != QUEST_NONE && w.quests.active_contact == idx {
        // Re-reading active contact's brief politely
        w.quests.say(meta.pitch, 135, true);
        return true;
    }

    start_quest(w, idx, c.quest);
    true
}

fn total_reversals(w: &World) -> u32 {
    let mut sum = 0u32;
    for r in &w.reviews {
        sum = sum.wrapping_add(r.reversals);
    }
    sum
}

fn start_quest(w: &mut World, contact_idx: usize, quest: u8) {
    let meta = &CONTACTS[contact_idx];
    let ps = w.player.s;
    let rev0 = total_reversals(w);
    let slot0 = w.street.mob.slot;
    let col0 = w.collisions + w.street.struck;
    let nm0 = w.near_misses;

    {
        let q = &mut w.quests;
        q.active_quest = quest;
        q.active_contact = contact_idx;
        q.progress = 0;
        q.start_collisions = col0;
        q.start_near_misses = nm0;
        q.start_reversals = rev0;
        q.start_slot = slot0;
        q.swap_start_s = ps;
        q.swapped = false;
        q.say(meta.pitch, 165, true);

        match quest {
            QUEST_ESPRESSO => {
                q.timer = 780; // 26 s
                q.drop_s = ps + 42_000; // 420 m down the boulevard
                q.drop_x = 840;
                q.goal = 420;
            }
            QUEST_STUNT => {
                q.timer = 1_050; // 35 s
                q.goal = 3;
            }
            QUEST_AUDIT => {
                q.timer = 1_140; // 38 s
                q.goal = 2;
            }
            QUEST_SWAP => {
                q.timer = 1_200; // 40 s
                q.goal = 180;
            }
            QUEST_DRIFT => {
                q.timer = 960; // 32 s
                q.goal = 45;
            }
            _ => {
                q.active_quest = QUEST_NONE;
            }
        }
    }

    if w.contract == super::city::CITY {
        match quest {
            QUEST_ESPRESSO => {
                w.quests.drop_x = 12100;
                w.quests.drop_s = 7300;
                w.quests.goal = 155;
                w.quests.timer = 1350;
                w.quests.say(
                    "Vespera: Valet Dock, east on Via Sol. Follow the teal marker. No scratches.",
                    165,
                    true,
                );
            }
            QUEST_SWAP => {
                w.quests.swap_start_s = w.city.travel;
                w.quests.timer = 1800;
                w.quests.say(
                    "Rocco: Pick any ride on Cayo Sur Swap Quay and roll it 180 meters clean.",
                    165,
                    true,
                );
            }
            QUEST_STUNT => {
                w.quests.timer = 1500;
                w.quests.say(
                    "Barnaby: I need three close shaves with traffic. Make them count.",
                    165,
                    true,
                );
            }
            QUEST_AUDIT => {
                w.street.alert = 1800;
                w.quests.timer = 1800;
                w.quests.say(
                    "Vex-Null: Outfox the Isla Cinder Chaos Demon cruiser - force two ACR flips.",
                    165,
                    true,
                );
            }
            QUEST_DRIFT => {
                w.quests.timer = 1350;
                w.quests.say(
                    "Sable: Isla Lucero's cliff bend is pure gold. Hold 1.5 s of clean drift.",
                    165,
                    true,
                );
            }
            _ => {}
        }
        return;
    }
    // For Vex-Null's Adversarial Audit, ensure a Chaos Demon Interceptor is actively patrolling!
    if quest == QUEST_AUDIT {
        let has_demon = w.traffic.iter().any(|t| t.active && t.kind == VEH_ENFORCER);
        if !has_demon {
            let slot = MAX_TRAFFIC - 1;
            w.traffic[slot] = super::world::TrafficCar {
                active: true,
                kind: VEH_ENFORCER,
                s: w.player.s - 1_450,
                x: -240,
                target_x: w.player.x,
                speed: 175,
                ..super::world::TrafficCar::EMPTY
            };
            w.reviews[slot] = super::demons::Review::EMPTY;
        }
        w.street.alert = w.street.alert.max(1_140);
    }

    // For Rocco's Curbside Swap, guarantee a nearby parked luxury car if none is close ahead
    if quest == QUEST_SWAP {
        let near_parked = w
            .street
            .mob
            .cars
            .iter()
            .any(|c| c.active && (c.s - ps).abs() < 3_500);
        if !near_parked {
            if let Some(free) =
                (1..12).find(|&k| !w.street.mob.cars[k].active && k != w.street.mob.slot)
            {
                w.street.mob.cars[free] = super::world::TrafficCar {
                    active: true,
                    kind: super::world::VEH_SUV,
                    s: ps + 950,
                    x: -690,
                    speed: 0,
                    mat_id: 9,
                    ..super::world::TrafficCar::EMPTY
                };
                w.street.mob.mine[free] = false;
                w.street.mob.hull[free] = 1000;
            }
        }
    }
}

fn complete_quest(w: &mut World) {
    let idx = w.quests.active_contact % CONTACT_COUNT;
    let quest = w.quests.active_quest;
    let meta = &CONTACTS[idx];

    w.quests.active_quest = QUEST_NONE;
    w.quests.timer = 0;
    w.quests.completed = w.quests.completed.saturating_add(1);
    w.quests.contacts[idx].done_count = w.quests.contacts[idx].done_count.saturating_add(1);
    w.quests.contacts[idx].cooldown = 210;
    w.quests.say(meta.win_line, 165, true);
    // Completing a favor changes the story. Mechanical damage persists.
    if quest == QUEST_AUDIT || quest == QUEST_STUNT {
        // Clear HOA alert as part of the legal/notary reward
        w.street.alert = 0;
    }
}

fn fail_quest(w: &mut World) {
    let idx = w.quests.active_contact % CONTACT_COUNT;
    let meta = &CONTACTS[idx];
    w.quests.active_quest = QUEST_NONE;
    w.quests.timer = 0;
    w.quests.contacts[idx].cooldown = 150;
    w.quests.say(meta.fail_line, 150, false);
}

/// Steps contacts (recycling smoothly ahead as the player journeys down the Riviera)
/// and updates active quest progress, timers, and completion/failure rules.
pub fn advance(w: &mut World) {
    if w.quests.speaker_timer > 0 {
        w.quests.speaker_timer -= 1;
    }

    let ps = w.player.s;
    let px = w.player.x;

    // Recycle contacts far behind the player cleanly down the coastal boulevard
    let mut farthest = ps + 14_000;
    for c in &w.quests.contacts {
        if c.s > farthest {
            farthest = c.s;
        }
    }
    for i in 0..CONTACT_COUNT {
        if w.quests.contacts[i].cooldown > 0 {
            w.quests.contacts[i].cooldown -= 1;
        }
        if w.contract != super::city::CITY && w.quests.contacts[i].s < ps - 4_200 {
            farthest += 8_600;
            w.quests.contacts[i].s = farthest;
        }
    }

    let quest = w.quests.active_quest;
    if quest == QUEST_NONE {
        return;
    }

    // Tick active quest timer
    w.quests.timer -= 1;
    if w.quests.timer <= 0 {
        fail_quest(w);
        return;
    }

    match quest {
        QUEST_ESPRESSO => {
            // Scratching any car spills the cursed espresso foam!
            if w.collisions + w.street.struck > w.quests.start_collisions {
                fail_quest(w);
                return;
            }
            let rem = (w.quests.drop_s - ps).max(0);
            if w.contract == super::city::CITY {
                w.quests.progress = (w.quests.goal
                    - ((w.quests.drop_x - px).abs() + (w.quests.drop_s - ps).abs() as i32) / 100)
                    .max(0);
            } else {
                w.quests.progress = ((42_000 - rem).max(0) / 100) as i32;
            }
            // Complete when reaching the valet drop-off zone (driving near right curb or walking in!)
            if (ps - w.quests.drop_s).abs() <= DROP_DIST_S
                && (px - w.quests.drop_x).abs() <= DROP_DIST_X
            {
                complete_quest(w);
            } else if w.contract != super::city::CITY && ps > w.quests.drop_s + 1_600 {
                // Blew right past the valet dock!
                fail_quest(w);
            }
        }
        QUEST_STUNT => {
            let shaves = (w.near_misses - w.quests.start_near_misses).max(0);
            w.quests.progress = shaves.min(w.quests.goal);
            if shaves >= w.quests.goal || w.player.air_ticks >= 10 {
                complete_quest(w);
            }
        }
        QUEST_AUDIT => {
            let rev = total_reversals(w).wrapping_sub(w.quests.start_reversals) as i32;
            w.quests.progress = rev.clamp(0, w.quests.goal);
            if rev >= w.quests.goal {
                complete_quest(w);
            }
        }
        QUEST_SWAP => {
            if !w.quests.swapped {
                if !w.street.mob.foot && w.street.mob.slot != w.quests.start_slot {
                    w.quests.swapped = true;
                    w.quests.swapped_slot = w.street.mob.slot;
                    w.quests.start_collisions = w.collisions + w.street.struck;
                    w.quests.swap_start_s = if w.contract == super::city::CITY {
                        w.city.travel
                    } else {
                        ps
                    };
                    w.quests.say(
                        "Rocco: Nice wheels! Roll it 180 meters clean to seal the swap.",
                        110,
                        true,
                    );
                }
            } else if w.street.mob.foot || w.street.mob.slot != w.quests.swapped_slot {
                w.quests.swapped = false;
                w.quests.progress = 0;
            } else if w.collisions + w.street.struck > w.quests.start_collisions {
                fail_quest(w);
            } else {
                let rolled = (((if w.contract == super::city::CITY {
                    w.city.travel
                } else {
                    ps
                }) - w.quests.swap_start_s)
                    .max(0)
                    / 100) as i32;
                w.quests.progress = rolled.min(w.quests.goal);
                if rolled >= w.quests.goal {
                    complete_quest(w);
                }
            }
        }
        QUEST_DRIFT => {
            if w.collisions + w.street.struck > w.quests.start_collisions {
                fail_quest(w);
                return;
            }
            if w.player.drifting && !w.street.mob.foot {
                w.quests.progress += 1;
            } else {
                w.quests.progress = 0;
            }
            if w.quests.progress >= w.quests.goal {
                complete_quest(w);
            }
        }
        _ => {}
    }
}

/// Deterministic fault-oriented self-test suite for Sol Averno contacts & quests.
/// Returns `0` on pass, or `1..=20` identifying the failing invariant.
pub fn check(w: &mut World) -> i32 {
    // 1. Reset populates 5 distinct contacts in Free Roam, with Vespera near spawn.
    w.start_contract(3);
    if w.quests.active_quest != QUEST_NONE || w.quests.contacts[0].s != 3_800 {
        return 1;
    }

    // 2. Negative control: high-speed flyby near Vespera MUST NOT trigger talk (preserves horn!).
    w.player.s = w.quests.contacts[0].s;
    w.player.x = 600;
    w.player.speed = 200;
    if nearby_contact(w).is_some() || try_interact(w) {
        return 2;
    }

    // 3. Positive control: slow curbside pull-up prompts & starts Vespera's "Scalding Pour".
    w.player.speed = 20;
    if nearby_contact(w) != Some(0) || contact_prompt(w).is_none() || !try_interact(w) {
        return 3;
    }
    if w.quests.active_quest != QUEST_ESPRESSO || !w.quests.has_drop_zone() {
        return 3;
    }

    // 4. Adverse control: collision mid-delivery spills the espresso and fails cleanly.
    w.collisions += 1;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.outcome_positive {
        return 4;
    }

    // 5. Clean curbside delivery completes "Scalding Pour" and increments completions with no score.
    w.quests.contacts[0].cooldown = 0;
    w.player.s = w.quests.contacts[0].s;
    w.player.x = 600;
    w.player.speed = 0;
    if !try_interact(w) {
        return 5;
    }
    let score0 = w.score;
    w.player.s = w.quests.drop_s;
    w.player.x = w.quests.drop_x - 200;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 1 || w.score != score0 {
        return 5;
    }

    // 6. Vex-Null's "Adversarial Audit" ties directly to real Chaos Demon ACR reversals.
    w.player.s = w.quests.contacts[2].s;
    w.player.x = 600;
    w.player.speed = 0;
    if !try_interact(w) || w.quests.active_quest != QUEST_AUDIT {
        return 6;
    }
    if !w.traffic.iter().any(|t| t.active && t.kind == VEH_ENFORCER) {
        return 6;
    }
    w.reviews[0].reversals += 2;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 2 {
        return 6;
    }

    // 7. Rocco's "Curbside Swap" requires switching vehicle slot & rolling 180 m.
    w.player.s = w.quests.contacts[3].s;
    w.player.x = -600;
    w.player.speed = 0;
    if !try_interact(w) || w.quests.active_quest != QUEST_SWAP {
        return 7;
    }
    w.street.mob.slot = 1;
    advance(w);
    if !w.quests.swapped {
        return 7;
    }
    w.player.s += 19_000;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 3 {
        return 7;
    }

    // 8. Sable's "Apex Silhouette" completes on 45 clean drift ticks; Barnaby completes on airtime; reset clears cleanly.
    w.player.s = w.quests.contacts[4].s;
    w.player.x = 600;
    w.player.speed = 0;
    if !try_interact(w) || w.quests.active_quest != QUEST_DRIFT {
        return 8;
    }
    w.player.drifting = true;
    for _ in 0..22 {
        advance(w);
    }
    w.player.drifting = false;
    advance(w);
    if w.quests.progress != 0 {
        return 11;
    }
    w.player.drifting = true;
    for _ in 0..46 {
        advance(w);
    }
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 4 {
        return 8;
    }

    w.player.drifting = false;
    w.player.s = w.quests.contacts[1].s;
    w.player.x = -600;
    w.player.speed = 0;
    if !try_interact(w) || w.quests.active_quest != QUEST_STUNT {
        return 9;
    }
    w.player.air_ticks = 12;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 5 {
        return 9;
    }

    w.start_contract(0);
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 0 {
        return 10;
    }
    // Reach Vespera on foot using the actual actions from Cruise spawn.
    w.start_contract(3);
    use super::physics::regression_step as tick;
    tick(w, 0, 4096);
    for _ in 0..78 {
        tick(w, 260, 0);
    }
    for _ in 0..26 {
        tick(w, 262, 0);
    }
    for _ in 0..22 {
        tick(w, 260, 0);
    }
    if nearby_contact(w) != Some(0) || !w.street.mob.foot {
        return 12;
    }
    tick(w, 0, 512);
    if w.quests.active_quest != QUEST_ESPRESSO || w.player.horn_flash != 0 {
        return 13;
    }
    if contact_prompt(w).is_some() {
        return 20;
    }
    let rem = w.quests.timer;
    tick(w, 0, 128);
    for _ in 0..20 {
        tick(w, 0, 0);
    }
    if w.quests.timer != rem {
        return 14;
    }
    tick(w, 0, 128);
    for _ in 0..rem {
        tick(w, 0, 0);
    }
    if w.quests.active_quest != QUEST_NONE || w.quests.completed != 0 || w.quests.outcome_positive {
        return 15;
    }
    // An impact must fail a clean delivery even on the tick entering the goal.
    w.start_contract(3);
    w.player.x = 580;
    w.player.s = w.quests.contacts[0].s;
    tick(w, 0, 512);
    if w.quests.active_quest != QUEST_ESPRESSO {
        return 16;
    }
    w.player.speed = 130;
    w.player.s = w.quests.drop_s - 530;
    w.traffic[0] = super::world::TrafficCar {
        active: true,
        s: w.player.s + 140,
        x: 580,
        target_x: 580,
        ..super::world::TrafficCar::EMPTY
    };
    tick(w, 4, 0);
    if w.quests.active_quest != QUEST_NONE
        || w.quests.outcome_positive
        || w.quests.completed != 0
        || w.collisions != 1
    {
        return 17;
    }
    w.start_contract(3);
    w.player.s = w.quests.contacts[3].s;
    w.player.x = -600;
    if !try_interact(w) {
        return 18;
    }
    w.street.mob.slot = 1;
    advance(w);
    w.street.struck += 1;
    advance(w);
    if w.quests.active_quest != QUEST_NONE || w.quests.outcome_positive {
        return 19;
    }
    w.start_contract(0);
    0
}
