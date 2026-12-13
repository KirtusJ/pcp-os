//! Track definitions, coastal spline curvature & elevation, traffic/HOA Enforcer state,
//! stunt ramps, checkpoint gates, liveries, and satirical Sol Averno radio whispers.

use super::math::{clamp_i32, hash32, sin14, Rng};

pub const ROAD_HALF_W: i32 = 680; // 13.6 m wide 4-lane luxury coastal boulevard
pub const CURB_W: i32 = 76;
pub const SEG_LEN: i64 = 320; // 3.2 m per track segment
pub const GATE_SPACING: i64 = 36_000; // 360 m per checkpoint gate (~5.5-7s at speed)
pub const RAMP_SPACING: i64 = 24_000; // Stunt launch ramp every ~240 m

pub const MAX_TRAFFIC: usize = 12;
pub const MAX_PARTICLES: usize = 44;

pub const MODE_TITLE: i32 = 0;
pub const MODE_DRIVING: i32 = 1;
pub const MODE_PAUSED: i32 = 2;
pub const MODE_WIN: i32 = 3;
pub const MODE_FAIL: i32 = 4;

pub const VEH_COUPE: u8 = 0;
pub const VEH_SUV: u8 = 1;
pub const VEH_ENFORCER: u8 = 2;

#[derive(Clone, Copy)]
pub struct ContractSpec {
    pub title: &'static str,
    pub district: &'static str,
    pub tagline: &'static str,
    pub gates: i32,       // 0 = endless cruise
    pub start_ticks: i32, // 30 Hz ticks
    pub gate_bonus: i32,  // ticks added per gate
    pub traffic_count: usize,
    pub enforcers: usize,
    pub curve_scale: i32, // Q8 multiplier on curvature
    pub hill_scale: i32,  // Q8 multiplier on elevation
    pub fog_color: u32,   // 0x00RRGGBB dusk haze color
    pub water_tint: u32,  // 0x00RRGGBB ocean bay reflection tint
    pub opening_line: &'static str,
}

pub const CONTRACTS: [ContractSpec; 5] = [
    ContractSpec {
        title: "Valet of the Damned",
        district: "Paseo Central",
        tagline: "Ten timing points through the old town to the south quay.",
        gates: 10,
        start_ticks: 780, // 26.0 s
        gate_bonus: 225,  // +7.5 s
        traffic_count: 8,
        enforcers: 0,
        curve_scale: 220,
        hill_scale: 200,
        fog_color: 0x2c1626,
        water_tint: 0x162438,
        opening_line: "TRIXIE: THE YACHT LEAVES SOON AND MY ESPRESSO IS COOLING. FLOOR IT.",
    },
    ContractSpec {
        title: "HOA Impound Evasion",
        district: "Lucero Causeway",
        tagline: "Cross the eastern strait to the ridge above Lucero.",
        gates: 12,
        start_ticks: 720, // 24.0 s
        gate_bonus: 204,  // +6.8 s
        traffic_count: 10,
        enforcers: 1,
        curve_scale: 265,
        hill_scale: 256,
        fog_color: 0x26142e,
        water_tint: 0x141d36,
        opening_line: "MALAKOR: UNLICENSED DRIFTING IN A GATED PURGATORY ZONE. PULL OVER.",
    },
    ContractSpec {
        title: "The 666 APR Finale",
        district: "Cayo Sur Quay",
        tagline: "Run south from the Spire to the outer beaches.",
        gates: 14,
        start_ticks: 660, // 22.0 s
        gate_bonus: 189,  // +6.3 s
        traffic_count: 11,
        enforcers: 2,
        curve_scale: 300,
        hill_scale: 295,
        fog_color: 0x331420,
        water_tint: 0x1e182e,
        opening_line: "BARNABY: 666 PERCENT APR BALLOON PAYMENT DUE AT MIDNIGHT. GODSPEED.",
    },
    ContractSpec {
        title: "Coastal cruise",
        district: "Cayo Sur",
        tagline: "Open roads along the bay. Stop at the Swap Quay.",
        gates: 0,
        start_ticks: 900, // 30.0 s
        gate_bonus: 210,  // +7.0 s
        traffic_count: 10,
        enforcers: 1,
        curve_scale: 256,
        hill_scale: 240,
        fog_color: 0x2a182b,
        water_tint: 0x16263a,
        opening_line: "MILO: NO CLIENT, NO LEASE OFFICER. JUST WET ASPHALT AND BAD DECISIONS.",
    },
    ContractSpec {
        title: "Explore the city",
        district: "Port Averno",
        tagline: "Port Averno   /   Optional tutorial, four islands, open roads.",
        gates: 0,
        start_ticks: 0,
        gate_bonus: 0,
        traffic_count: 0,
        enforcers: 0,
        curve_scale: 0,
        hill_scale: 0,
        fog_color: 0x452a35,
        water_tint: 0x15303e,
        opening_line: "",
    },
];

pub struct Livery {
    pub name: &'static str,
    pub body_mat: usize,
    pub accent_mat: usize,
    pub underglow: u32,
}

pub const LIVERIES: [Livery; 5] = [
    Livery {
        name: "Brimstone Rosso",
        body_mat: 1,   // Fiery red metallic
        accent_mat: 3, // Pale gold champagne
        underglow: 0xff2818,
    },
    Livery {
        name: "Obsidian Nocturne",
        body_mat: 0,   // Dark graphite
        accent_mat: 3, // Pale gold
        underglow: 0xff5a14,
    },
    Livery {
        name: "Abyssal Violet",
        body_mat: 8,   // Dark purple metallic
        accent_mat: 3, // Bright warm titanium
        underglow: 0x9c38ff,
    },
    Livery {
        name: "Gilded Champagne",
        body_mat: 9,   // Pale gold champagne
        accent_mat: 0, // Dark graphite
        underglow: 0xffb830,
    },
    Livery {
        name: "Molten Forge",
        body_mat: 7,   // Orange molten
        accent_mat: 3, // Titanium
        underglow: 0xff6e10,
    },
];

pub const LANE_X: [i32; 4] = [-495, -165, 165, 495];

#[derive(Clone, Copy)]
pub struct TrafficCar {
    pub active: bool,
    pub kind: u8,
    pub mat_id: u8,
    pub s: i64,
    pub x: i32,
    pub target_x: i32,
    pub speed: i32,   // world units per 30 Hz tick
    pub yaw_vis: i32, // visual yaw relative to road
    pub near_missed: bool,
    pub lane_timer: i32,
    pub startle_timer: i32,
}

impl TrafficCar {
    pub const EMPTY: Self = Self {
        active: false,
        kind: VEH_COUPE,
        mat_id: 8,
        s: 0,
        x: 0,
        target_x: 0,
        speed: 90,
        yaw_vis: 0,
        near_missed: false,
        lane_timer: 0,
        startle_timer: 0,
    };
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub active: bool,
    pub kind: u8, // 0=spark, 1=ember/exhaust, 2=drift smoke
    pub s: i64,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub vs: i32,
    pub life: i32,
    pub max_life: i32,
    pub color: u32,
}

impl Particle {
    pub const EMPTY: Self = Self {
        active: false,
        kind: 0,
        s: 0,
        x: 0,
        y: 0,
        vx: 0,
        vy: 0,
        vs: 0,
        life: 0,
        max_life: 1,
        color: 0xff8020,
    };
}

#[derive(Clone, Copy)]
pub struct Player {
    pub s: i64,           // longitudinal distance along boulevard (100 = 1m)
    pub x: i32,           // lateral offset from centerline (-ROAD_HALF_W..+ROAD_HALF_W)
    pub y: i32,           // height above road surface (0 = grounded)
    pub vy: i32,          // vertical velocity (units/tick)
    pub vx: i32,          // lateral velocity (units/tick)
    pub speed: i32,       // forward velocity (units/tick; ~250 km/h = 231)
    pub steer: i32,       // smoothed steering input (-256..+256)
    pub drift_angle: i32, // visual/physical slip yaw (-128..+128 in 1024-circle units)
    pub drifting: bool,
    pub ride: super::motion::Ride,
    pub body_roll: i32,  // visual chassis roll (-48..+48)
    pub nose_pitch: i32, // visual chassis pitch (-48..+72)
    pub wheel_spin: i32, // accumulated wheel rotation (0..1023)
    pub boost: i32,      // 0..=1000 (1000 = full Hellfire tank)
    pub boosting: bool,
    pub hull: i32, // 0..=1000 integrity
    pub hit_cooldown: i32,
    pub horn_cooldown: i32,
    pub horn_flash: i32,
    pub air_ticks: i32,
    pub drift_ticks: i32,
    pub braking: bool,
}

impl Player {
    pub const fn new() -> Self {
        Self {
            s: 1200,
            x: 165,
            y: 0,
            vy: 0,
            vx: 0,
            speed: 0,
            steer: 0,
            drift_angle: 0,
            drifting: false,
            ride: super::motion::Ride::NEW,
            body_roll: 0,
            nose_pitch: 0,
            wheel_spin: 0,
            boost: 450,
            boosting: false,
            hull: 1000,
            hit_cooldown: 0,
            horn_cooldown: 0,
            horn_flash: 0,
            air_ticks: 0,
            drift_ticks: 0,
            braking: false,
        }
    }

    /// Converts internal `units/tick` at 30 Hz into `km/h` (`100 units = 1 m`).
    /// `km/h = units_per_tick * 30 / 100 * 3.6 = units_per_tick * 27 / 25`.
    #[inline]
    pub fn speed_kmh(&self) -> i32 {
        (self.speed.abs() * 27) / 25
    }
}

pub struct World {
    pub reviews: [super::demons::Review; MAX_TRAFFIC],
    pub city: super::city::City,
    pub street: super::street::Street,
    pub quests: super::quests::QuestState,
    pub mode: i32,
    pub contract: usize,
    pub livery: usize,
    pub tick: u32,
    pub title_angle: i32,
    pub player: Player,
    pub settings: bool,
    pub pad: bool,
    pub high_chase: bool,
    pub cam_x: i32,
    pub cam_y_extra: i32,
    pub cam_pitch: i32, // downward camera pitch (1024-circle units, ~14..24)
    pub cam_roll: i32,  // dynamic camera bank
    pub cam_focal: i32, // dynamic FOV focal length (540..640)
    pub sky_shift: i32, // accumulated horizontal skyline parallax in pixels
    pub shake_ticks: i32,
    pub time_left: i32, // remaining ticks (30 Hz)
    pub gates_cleared: i32,
    pub next_gate_s: i64,
    pub score: i32,
    pub combo: i32,
    pub combo_timer: i32,
    pub collisions: i32,
    pub near_misses: i32,
    pub best_scores: [i32; 5],
    pub stunt_label: &'static str,
    pub stunt_value: i32,
    pub stunt_timer: i32,
    pub radio_line: &'static str,
    pub radio_timer: i32,
    pub fail_reason: &'static str,
    pub traffic: [TrafficCar; MAX_TRAFFIC],
    pub particles: [Particle; MAX_PARTICLES],
    pub rng: Rng,
}

impl World {
    pub const fn new() -> Self {
        Self {
            mode: MODE_TITLE,
            reviews: [super::demons::Review::EMPTY; MAX_TRAFFIC],
            street: super::street::Street::new(),
            quests: super::quests::QuestState::new(),
            contract: super::city::CITY,
            city: super::city::City::NEW,
            livery: 0,
            tick: 0,
            title_angle: 332,
            player: Player::new(),
            settings: false,
            pad: false,
            high_chase: false,
            cam_x: 165,
            cam_y_extra: 0,
            cam_pitch: 16,
            cam_roll: 0,
            cam_focal: 620,
            sky_shift: -64,
            shake_ticks: 0,
            time_left: 780,
            gates_cleared: 0,
            next_gate_s: GATE_SPACING,
            score: 0,
            combo: 1,
            combo_timer: 0,
            collisions: 0,
            near_misses: 0,
            best_scores: [0; 5],
            stunt_label: "",
            stunt_value: 0,
            stunt_timer: 0,
            radio_line: "",
            radio_timer: 0,
            fail_reason: "",
            traffic: [TrafficCar::EMPTY; MAX_TRAFFIC],
            particles: [Particle::EMPTY; MAX_PARTICLES],
            rng: Rng::new(0xD00A_0666),
        }
    }

    pub fn spec(&self) -> &'static ContractSpec {
        &CONTRACTS[self.contract % CONTRACTS.len()]
    }

    pub fn push_stunt(&mut self, label: &'static str, points: i32) {
        let award = points * self.combo.clamp(1, 8);
        self.score = self.score.saturating_add(award);
        self.stunt_label = label;
        self.stunt_value = award;
        self.stunt_timer = 54;
        self.combo = (self.combo + 1).min(8);
        self.combo_timer = 135; // 4.5s window to chain styles
    }

    pub fn say(&mut self, line: &'static str, ticks: i32) {
        self.radio_line = line;
        self.radio_timer = ticks;
    }

    pub fn spawn_particle(
        &mut self,
        kind: u8,
        s: i64,
        x: i32,
        y: i32,
        vx: i32,
        vy: i32,
        vs: i32,
        life: i32,
        color: u32,
    ) {
        for p in self.particles.iter_mut() {
            if !p.active {
                *p = Particle {
                    active: true,
                    kind,
                    s,
                    x,
                    y,
                    vx,
                    vy,
                    vs,
                    life,
                    max_life: life.max(1),
                    color,
                };
                return;
            }
        }
        // Overwrite deterministic slot if full
        let slot = (self.tick as usize) % MAX_PARTICLES;
        self.particles[slot] = Particle {
            active: true,
            kind,
            s,
            x,
            y,
            vx,
            vy,
            vs,
            life,
            max_life: life.max(1),
            color,
        };
    }

    pub fn start_contract(&mut self, contract_idx: usize) {
        self.contract = contract_idx % CONTRACTS.len();
        let spec = CONTRACTS[self.contract];
        self.mode = MODE_DRIVING;
        self.tick = 0;
        self.player = Player::new();
        self.street.reset();
        self.quests.reset(self.contract);
        self.reviews.fill(super::demons::Review::EMPTY);
        self.cam_x = self.player.x;
        self.cam_y_extra = 0;
        self.cam_pitch = 16;
        self.cam_roll = 0;
        self.cam_focal = 620;
        self.sky_shift = [45, 327, 120, 0, 0][self.contract];
        self.shake_ticks = 0;
        self.time_left = spec.start_ticks;
        self.gates_cleared = 0;
        self.next_gate_s = GATE_SPACING;
        self.score = 0;
        self.combo = 1;
        self.combo_timer = 0;
        self.collisions = 0;
        self.near_misses = 0;
        self.stunt_label = "";
        self.stunt_value = 0;
        self.stunt_timer = 0;
        self.fail_reason = "";
        self.say(spec.opening_line, 150);
        self.rng = Rng::new(0xA7E0_0001u32.wrapping_add((self.contract as u32) * 9973));

        for p in self.particles.iter_mut() {
            *p = Particle::EMPTY;
        }
        for t in self.traffic.iter_mut() {
            *t = TrafficCar::EMPTY;
        }

        if self.contract == super::city::CITY {
            super::city::reset(self);
            return;
        }
        // Seed initial traffic nicely ahead of player (safe clear runway on start!)
        let total = spec.traffic_count.min(MAX_TRAFFIC);
        let enforcers = spec.enforcers.min(total);
        for i in 0..total {
            let is_cop = i < enforcers;
            let lane = ((i + 1) * 3 + self.contract) & 3;
            let s_pos = if is_cop {
                self.player.s + 3_600 + (i as i64) * 5_500
            } else {
                self.player.s + 4_500 + (i as i64) * 2_250
            };
            let kind = if is_cop {
                VEH_ENFORCER
            } else if i % 3 == 0 {
                VEH_SUV
            } else {
                VEH_COUPE
            };
            let mat_id = match kind {
                VEH_ENFORCER => 0,
                VEH_SUV => [0, 3, 8, 9][(i + self.contract) & 3],
                _ => [8, 9, 1, 3, 0][(i * 2 + self.contract) % 5],
            };
            let speed = match kind {
                VEH_ENFORCER => 165,
                VEH_SUV => 92 + ((i as i32 * 9) % 28),
                _ => 112 + ((i as i32 * 13) % 36),
            };
            self.traffic[i] = TrafficCar {
                active: true,
                kind,
                mat_id,
                s: s_pos,
                x: LANE_X[lane],
                target_x: LANE_X[lane],
                speed,
                yaw_vis: 0,
                near_missed: false,
                lane_timer: 60 + (i as i32) * 23,
                startle_timer: 0,
            };
        }
    }

    pub fn grade(&self) -> &'static str {
        if self.mode == MODE_FAIL {
            return "C  IMPOUNDED";
        }
        let s = self.score;
        if s >= 38_000 {
            "S+ INFERNAL"
        } else if s >= 26_000 {
            "S  APEX"
        } else if s >= 16_000 {
            "A  STYLISH"
        } else if s >= 9_000 {
            "B  INSURED"
        } else {
            "C  LATE VALET"
        }
    }
}

/// Deterministic road horizontal curvature at track segment `seg` (smooth sweeping curves + straights).
/// Returns small signed curvature value roughly in `-36..=+36`.
pub fn road_curve(contract: usize, seg: i64) -> i32 {
    let spec = &CONTRACTS[contract % CONTRACTS.len()];
    // Keep opening 14 segments straight so launch feels crisp and cinematic
    if seg < 14 {
        return 0;
    }
    let u = (seg as i32).wrapping_add((contract as i32) * 137);
    // Compose multi-frequency sweeping coastal turns + occasional straights
    let w1 = sin14(u * 5);
    let w2 = sin14(u * 11 + 190);
    let env = sin14(u * 3 + 70);
    // Deadzone envelope creates genuine high-speed straights between sweeping bends!
    if env.abs() < 4200 {
        return 0;
    }
    let raw = (w1 * 18 + w2 * 12) >> 14;
    ((raw * spec.curve_scale) >> 8).clamp(-42, 42)
}

/// Deterministic smooth vertical road height `y` (in world units, 100 = 1m) at longitudinal position `s`.
pub fn road_height(contract: usize, s: i64) -> i32 {
    let spec = &CONTRACTS[contract % CONTRACTS.len()];
    if s < 2400 {
        return 0;
    }
    let fade = clamp_i32(((s - 2400) / 24) as i32, 0, 256);
    let phase1 = (((s >> 6) as i32) + (contract as i32) * 180) & 1023;
    let phase2 = ((((s * 3) >> 7) as i32) + (contract as i32) * 95) & 1023;
    let h = ((sin14(phase1) * 320 + sin14(phase2) * 150) >> 14) * spec.hill_scale >> 8;
    (h * fade) >> 8
}

/// Road vertical slope `(dy / ds)` scaled by 1024 for car/camera pitch alignment.
pub fn road_slope_q10(contract: usize, s: i64) -> i32 {
    let h0 = road_height(contract, s);
    let h1 = road_height(contract, s + 256);
    (h1 - h0) * 4
}

/// Returns `Some((ramp_s, ramp_x))` if a stunt ramp exists near `seg_index`.
pub fn ramp_at_slot(contract: usize, slot: i64) -> Option<(i64, i32)> {
    if slot <= 0 {
        return None;
    }
    let s = slot * RAMP_SPACING + 9_600;
    // Avoid colliding directly with a checkpoint gate
    let rem = s % GATE_SPACING;
    if rem < 3_500 || rem > GATE_SPACING - 3_500 {
        return None;
    }
    let h = hash32((slot as u32).wrapping_mul(31) ^ (contract as u32).wrapping_mul(197));
    let lane = (h as usize) & 3;
    Some((s, LANE_X[lane]))
}

pub const RADIO_NEAR_MISS: [&str; 4] = [
    "MILO: PAINT STILL DRY. MOSTLY.",
    "BARNABY: THAT SUV BELONGS TO A DEMON VENTURE CAPITALIST.",
    "TRIXIE: CHIC MANEUVER, DARLING. DONT SPILL THE FOAM.",
    "MILO: CLOSE ENOUGH TO READ THEIR VANITY PLATE.",
];

pub const RADIO_AIRTIME: [&str; 3] = [
    "MILO: COASTAL TOLL EVASION VIA LOW EARTH ORBIT.",
    "MALAKOR: UNAUTHORIZED ALTITUDE DETECTED. ISSUING CITATION.",
    "TRIXIE: FABULOUS HANGTIME. MY INSTAGRAM IS EXPLODING.",
];

pub const RADIO_HORN: [&str; 4] = [
    "MILO: OUT OF THE WAY, MY APR IS COMPOUNDING.",
    "MILO: VALET COMING THROUGH. TIP INCLUDED.",
    "MILO: MOVE IT, BRIMSTONE EXPRESS.",
    "MILO: HONK IF YOU LEASED YOUR SOUL.",
];

pub const RADIO_GATE: [&str; 4] = [
    "TRIXIE: CHECKPOINT CLEARED. TIME EXTENDED.",
    "BARNABY: BEAUTIFUL SPLIT. THE LEASE OFFICERS ARE SWEATING.",
    "MALAKOR: STOP DRIFTING THROUGH MUNICIPAL ARCHWAYS.",
    "MILO: NEXT GATE IN SIGHT. LET IT EAT.",
];
