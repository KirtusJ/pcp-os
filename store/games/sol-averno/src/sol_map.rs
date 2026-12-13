use super::city::{self, Point};
const TEAL: u32 = 0x68f1da;
const GOLD: u32 = 0xf7c67b;
const INK: u32 = 0x0f1721;
const MAP_SCALE: i32 = 535; // centimetres per atlas pixel at overview scale
struct Chart {
    scale: i32,
    full: bool,
    origin: Point,
    yaw: i32,
}
impl Chart {
    fn xy(&self, v: Point) -> Point {
        let (x, z) = city::local(self.yaw, v.0 - self.origin.0, v.1 - self.origin.1);
        if self.full {
            (272 + x / self.scale, 270 - z / self.scale)
        } else {
            (98 + x / 189, 439 - z / 189)
        }
    }
    fn dot(&self, p: &mut [u32], (x, y): Point, r: i32, col: u32) {
        for j in -r..=r {
            for i in -r..=r {
                let t = i * i + j * j;
                if t <= r * r && (self.full || (x + i - 98).pow(2) + (y + j - 439).pow(2) < 65 * 65)
                {
                    put_px(p, x + i, y + j, col);
                }
            }
        }
    }
    fn line(&self, p: &mut [u32], a: Point, b: Point, r: i32, col: u32) {
        let (x, y) = self.xy(a);
        let (u, v) = self.xy(b);
        // Reject only lines entirely outside the minimap, allowing for the brush width.
        if !self.full
            && (x.max(u) < 33 - r || x.min(u) > 163 + r || y.max(v) < 374 - r || y.min(v) > 504 + r)
        {
            return;
        }
        let n = (u - x).abs().max((v - y).abs()).max(1);
        for k in 0..=n {
            self.dot(p, (x + (u - x) * k / n, y + (v - y) * k / n), r, col);
        }
    }
    fn draw(&self, w: &World, p: &mut [u32]) {
        if !self.full {
            for y in -67i32..=67 {
                for x in -67i32..=67 {
                    let r = x * x + y * y;
                    if r < 67 * 67 {
                        let (u, v) = city::local(-self.yaw, x * 189, -y * 189);
                        let sea = !super::island::traversable(self.origin.0 + u, self.origin.1 + v);
                        blend_px(
                            p,
                            98 + x,
                            439 + y,
                            if r > 65 * 65 {
                                0xa4b1b4
                            } else if sea {
                                0x164253
                            } else {
                                0x111a25
                            },
                            if r > 65 * 65 { 130 } else { 224 },
                        );
                    }
                }
            }
        }
        for (i, (a, b)) in super::island::edges()
            .enumerate()
            .skip(super::island::GRID_EDGES)
        {
            if super::island::is_bridge_edge(i) {
                self.line(p, a, b, if self.full { 2 } else { 3 }, INK);
                self.line(p, a, b, if self.full { 1 } else { 2 }, 0xf4e2be);
            } else {
                self.line(p, a, b, if self.full { 1 } else { 2 }, 0xa0aaa0);
            }
        }
        let limit = *city::AXES.last().unwrap();
        for &a in &city::AXES[1..6] {
            let r = if self.full {
                if a == 0 || a == 8000 {
                    2
                } else {
                    1
                }
            } else {
                2
            };
            let col = if a == 0 || a == 8000 {
                0x879298
            } else {
                0x5b6976
            };
            self.line(p, (-limit, a), (limit, a), r, col);
            self.line(p, (a, -limit), (a, limit), r, col);
        }
        let council = w.city.focus >= 7;
        let portal = super::buildings::LOBBY;
        let pos = self.xy((portal.x, portal.z));
        self.dot(p, pos, if self.full { 4 } else { 3 }, 0xb495fa);
        for q in super::island::LIGHTS {
            self.dot(p, self.xy(q), if self.full { 3 } else { 2 }, 0xfffbdb);
        }
        if self.full {
            for lm in &super::island::LANDMARKS {
                if lm.bit == 0 {
                    continue;
                }
                let pt = self.xy((lm.x, lm.z));
                let found = (w.city.discovered & (1u8 << lm.bit)) != 0;
                self.dot(p, pt, 3, INK);
                self.dot(p, pt, 2, if found { TEAL } else { 0xa4b8c0 });
            }
        }
        let here = (w.player.x, w.player.s as i32);
        let goal = if self.full {
            Some(city::selection(w))
        } else {
            city::goal(w)
        };
        if let Some(v) = goal {
            for a in city::route(here, v).windows(2) {
                self.line(p, a[0], a[1], if self.full { 2 } else { 1 }, TEAL);
            }
        }
        if council || !self.full {
            for (i, &v) in super::inferno::SEATS.iter().enumerate() {
                let pos = self.xy(v);
                let hq = super::inferno::HOUSES.contains(&i);
                let col = if i == 8 {
                    0x9decff
                } else if hq {
                    0xed976a
                } else {
                    0xcedbd8
                };
                self.dot(p, pos, if self.full { 7 } else { 4 }, INK);
                self.dot(p, pos, if self.full { 6 } else { 3 }, col);
                if self.full && pos.0 > 5 && pos.0 < 543 && pos.1 > 4 && pos.1 < 533 {
                    art::text(
                        p,
                        pos.0 - 3,
                        pos.1 - 5,
                        10,
                        INK,
                        ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i],
                    );
                } else if hq {
                    self.dot(p, pos, 1, INK);
                }
            }
        }
        for (i, c) in w.quests.contacts.iter().enumerate() {
            if self.full && council {
                break;
            }
            if c.cooldown > 0 {
                continue;
            }
            let mut a = self.xy((c.x, c.s as i32));
            if self.full && self.scale > 200 && i == 0 {
                a.1 -= 9;
                a.0 -= 5;
            }
            self.dot(p, a, if self.full { 8 } else { 4 }, INK);
            self.dot(p, a, if self.full { 7 } else { 2 }, GOLD);
            if self.full && a.0 > 5 && a.0 < 543 && a.1 > 4 && a.1 < 533 {
                let s = ["1", "2", "3", "4", "5"][i];
                art::text(p, a.0 - 3, a.1 - 5, 10, INK, s);
            }
        }
        if w.quests.has_drop_zone() {
            let q = self.xy((w.quests.drop_x, w.quests.drop_s as i32));
            self.dot(p, q, 6, INK);
            self.dot(p, q, 4, TEAL);
        }
        if let Some(v) = goal {
            let mut pos = self.xy(v);
            if self.full && self.scale > 200 && w.city.focus == 0 {
                pos.1 -= 9;
                pos.0 -= 5;
            }
            if self.full {
                for (x, y) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    for i in 11..=17 {
                        self.dot(p, (pos.0 + x * i, pos.1 + y * i), 1, TEAL);
                    }
                }
                if w.city.focus == 5 || w.city.focus == 6 {
                    self.dot(p, pos, 5, INK);
                    self.dot(p, pos, 3, TEAL);
                }
            } else {
                self.dot(p, pos, 4, INK);
                self.dot(p, pos, 3, TEAL);
            }
        }
        for (i, t) in w.street.mob.cars.iter().enumerate() {
            if t.active && w.street.mob.mine[i] {
                let a = self.xy((t.x, t.s as i32));
                self.dot(p, a, 3, 0x8db9fc);
            }
        }
        let a = self.xy(here);
        let dir = w.city.yaw - self.yaw;
        for v in -4..=6 {
            let r = (7 - v) / 2;
            for u in -r..=r {
                let (dx, dz) = city::local(-dir, u, v);
                self.dot(
                    p,
                    (a.0 + dx, a.1 - dz),
                    0,
                    if u.abs() == r || v == -4 {
                        INK
                    } else {
                        0xffffff
                    },
                );
            }
        }
    }
}
pub fn atlas(w: &World, p: &mut [u32]) {
    p.fill(0x101722);
    let focus = w.city.detail;
    let scale = if focus { 138 } else { MAP_SCALE };
    let (ox, oz) = if focus { w.city.cursor } else { (0, 0) };
    put_rect(p, 0, 0, 550, 540, 0x14303d);
    for y in 0..540 {
        for x in 0..550 {
            let a = (x - 272) * scale + ox;
            let b = (270 - y) * scale + oz;
            let k = super::island::land(a, b);
            let col = match k {
                0 => {
                    let mut near = 0;
                    for &(dx, dz) in &[(3100, 0), (0, 3100), (-3100, 0), (0, -3100)] {
                        let k = super::island::land(a + dx, b + dz);
                        near += i32::from((2..8).contains(&k));
                    }
                    [0x0f2535, 0x122e3d, 0x153746, 0x153b48, 0x153b48][near as usize]
                }
                1 => 0x255467,
                2 => {
                    let hue = [0x38554f, 0x405c4b, 0x586152, 0x423f4a]
                        [super::island::island_id(a, b) as usize];
                    let grain = (art::wet(a >> 10, b >> 10) + art::wet(a >> 8, b >> 8) - 256) / 6;
                    super::math::scale_color(hue, 256 + grain)
                }
                3 => 0xa59171,
                4 => 0x546360,
                _ => {
                    if super::island::is_bridge_tile(k) && super::island::road_dist(k, (a, b)) > 735
                    {
                        0x122a39
                    } else {
                        0x405452
                    }
                }
            };
            p[(y * 960 + x) as usize] = col;
        }
    }

    // Tint only occupied parcels. Streets and settlements use the same world data.
    let mut parcel = |[a, b, c, d]: [i32; 4], col: u32| {
        let x = 272 + (a - ox) / scale;
        let y = 270 - (d - oz) / scale;
        let u = (b - a) / scale;
        let v = (d - c) / scale;
        put_rect(p, x - 2, y - 2, u + 4, v + 4, 0x344046);
        put_rect(p, x, y, u.max(2), v.max(2), col);
        if focus {
            put_rect(p, x + 1, y + 1, (u - 3).max(1), (v - 3).max(1), 0x354658);
            put_rect(p, x + 1, y + 1, (u - 3).max(1), 1, 0x556575);
        }
    };
    for q in super::buildings::LOTS.iter().flatten() {
        parcel(q.footprint, 0x23313e);
    }
    for o in &super::island::OUTPOSTS {
        parcel(o.footprint, 0x1f2d3c);
    }
    let chart = Chart {
        full: true,
        origin: (ox, oz),
        yaw: 0,
        scale,
    };
    chart.draw(w, p);
    put_rect(p, 550, 0, 410, 540, 0x101722);
    if !focus {
        for (x, y, label) in [
            (16, 190, "ISLA CINDER"),
            (20, 240, "PORT"),
            (20, 254, "AVERNO"),
            (407, 34, "ISLA LUCERO"),
            (438, 496, "CAYO SUR"),
        ] {
            draw_text_clean(p, x, y, 11, 0xc4d6d8, label);
        }
    }
    draw_text_clean(
        p,
        21,
        12,
        11,
        0xcbd9e2,
        if focus {
            "N    /    LOCAL STREETS"
        } else {
            "N    /    SOL AVERNO"
        },
    );
    draw_text_clean(
        p,
        24,
        498,
        11,
        0xc3d3dd,
        if focus { "100 m" } else { "250 m" },
    );
    put_rect(p, 24, 517, if focus { 72 } else { 47 }, 2, 0xd6e2ed);
    draw_text_clean(
        p,
        296,
        514,
        11,
        0xc1d5e1,
        "White   You    Blue   Parked car",
    );
    art::text(
        p,
        588,
        39,
        12,
        TEAL,
        if w.city.focus >= 7 {
            "NINE CIRCLES    /    CHAOS POLICE"
        } else if induction(w) {
            "PORT AVERNO    /    OPTIONAL TUTORIAL"
        } else {
            "ISLANDS    /    SELECT A DESTINATION"
        },
    );
    let goal = city::selection(w);
    if w.city.focus == 5 {
        let pt = chart.xy(w.city.cursor);
        chart.dot(p, pt, 4, INK);
        chart.dot(p, pt, 2, 0xffffff);
        if city::distance(goal, w.city.cursor) > 2000 {
            chart.line(p, w.city.cursor, goal, 0, 0x8393a3);
        }
    }
    art::text(
        p,
        588,
        66,
        25,
        0xf6f4ed,
        if w.city.focus >= 7 {
            super::inferno::SIGN[w.city.focus - 7]
        } else if w.city.focus == 6 {
            "Eclipse Spire"
        } else {
            city::street_name(goal)
        },
    );
    let mut distance = FmtBuf::new();
    let r = city::route((w.player.x, w.player.s as i32), goal);
    distance.push_i32(
        r.windows(2)
            .map(|a| super::island::norm(a[0], a[1]))
            .sum::<i32>()
            / 100,
    );
    distance.push_str(" m   /   ");
    let found = w.city.discovered.count_ones() as i32;
    distance.push_i32(found);
    distance.push_str(" of 8 vistas");
    art::text(p, 590, 112, 13, 0xc3ced8, distance.as_str());
    if w.city.focus >= 7 {
        use super::inferno::{CIRCLES, DISTRICTS, HOUSES};
        for i in 0..9 {
            let y = 143 + 24 * i as i32;
            let sel = w.city.focus == 7 + i;
            if sel {
                put_rect(p, 579, y - 5, 351, 23, 0x233c43);
                put_rect(p, 579, y - 5, 2, 23, TEAL);
            }
            let col = if sel { TEAL } else { 0xe7ecec };
            art::text(p, 590, y, 12, col, CIRCLES[i]);
            art::text(p, 725, y, 11, 0xabbcca, DISTRICTS[i]);
            if let Some(k) = HOUSES.iter().position(|a| *a == i) {
                let text = if k == 4 {
                    if w.city.docket.ruled {
                        "Closed"
                    } else {
                        "Main HQ"
                    }
                } else if w.city.docket.seals & (1 << k) != 0 {
                    "Filed"
                } else {
                    "Police HQ"
                };
                art::text(p, 850, y, 11, if k == 4 { 0xa7ecfd } else { GOLD }, text);
            }
        }
        art::text(
            p,
            590,
            358,
            11,
            0xb4c3cd,
            "Bring all four statements to Cocytus Hall.",
        );
    } else if induction(w) {
        art::text(p, 589, 153, 17, 0xffe1ba, "First shift");
        for (i, (msg, sub)) in [
            (
                "Drive a little way up Paseo Central.",
                if w.pad {
                    "RT to drive. LT to slow down."
                } else {
                    "W to drive. S to slow down."
                },
            ),
            (
                "Pin the Spire on your map.",
                if w.pad {
                    "LB to find it. A to set a route."
                } else {
                    "Space to find it. Enter to set a route."
                },
            ),
            (
                "Walk through the brass doors.",
                if w.pad {
                    "Stop by Vespera. Y to exit. Turn right."
                } else {
                    "Stop by Vespera. G to exit. Turn right."
                },
            ),
            (
                "Visit the First Precinct on foot.",
                if w.pad {
                    "RB selects I. B to speak to the clerk."
                } else {
                    "Shift selects I. E to speak to the clerk."
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let done = w.city.docket.lessons & (1 << i) != 0;
            let y = 188 + i as i32 * 42;
            art::text(
                p,
                590,
                y,
                12,
                if done { TEAL } else { GOLD },
                if done { "OK" } else { ["1", "2", "3", "4"][i] },
            );
            art::text(p, 620, y, 13, 0xf6f4ed, msg);
            art::text(p, 620, y + 16, 11, 0xaebdcb, sub);
        }
        art::text(
            p,
            589,
            358,
            11,
            TEAL,
            "All bridges open. Leave whenever you like.",
        );
    } else {
        for (i, c) in super::quests::CONTACTS.iter().enumerate() {
            let y = 164 + i as i32 * 40;
            let sel = w.city.focus == i;
            if sel {
                put_rect(p, 577, y - 9, 345, 34, 0x203840);
                put_rect(p, 577, y - 9, 3, 34, TEAL);
            }
            art::text(p, 590, y, 13, GOLD, ["1", "2", "3", "4", "5"][i]);
            art::text(p, 616, y, 13, 0xfff6ea, c.name);
            art::text(
                p,
                715,
                y,
                12,
                0xb5c3cd,
                if w.quests.contacts[i].cooldown > 0 {
                    "Off duty"
                } else {
                    c.quest_title
                },
            );
        }
    }
    put_rect(p, 589, 378, 330, 1, 0x39434d);
    for (i, (kb, pad)) in [
        (
            "WASD    Move      E    Cycle contacts",
            "Stick    Move        B    Contacts",
        ),
        (
            "Enter    Set waypoint      R    Clear",
            "A    Set waypoint      D-pad down    Clear",
        ),
        (
            "Space    Spire        Shift    Next circle",
            "LB    Spire        RB    Next circle",
        ),
        (
            "M    Return        G    Toggle zoom",
            "Stick click    Return     Y    Zoom",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        art::text(
            p,
            589,
            398 + i as i32 * 32,
            13,
            if i == 1 { TEAL } else { 0xd4dde4 },
            if w.pad { pad } else { kb },
        );
    }
}
fn induction(w: &World) -> bool {
    w.city.focus == 5
        && w.city.docket.lessons != 15
        && super::island::island_id(w.player.x, w.player.s as i32) == 0
        && w.city.cursor == w.city.pin.unwrap_or((w.player.x, w.player.s as i32))
}
fn city_hud(w: &World, p: &mut [u32]) {
    let start = (w.player.x, w.player.s as i32);
    if super::buildings::inside(w) {
        soft_scrim_ellipse(p, 140, 476, 150, 50, 110);
        draw_text_clean(p, 38, 457, 12, 0xffce81, "PASEO CENTRAL    /    LOBBY");
        draw_text_clean(
            p,
            38,
            479,
            19,
            0xfff5e8,
            super::buildings::LOTS[21].unwrap().label,
        );
        return;
    }
    if w.quests.active_quest == 0 && super::buildings::at_door(start.0, start.1) {
        draw_text_clean(p, 181, 442, 12, 0xffd596, "Eclipse Spire   /   Lobby");
    }
    Chart {
        full: false,
        scale: 189,
        origin: start,
        yaw: w.city.camera,
    }
    .draw(w, p);
    soft_scrim_ellipse(p, 250, 472, 145, 56, 155);
    draw_text_clean(p, 181, 472, 15, 0xfff4e4, city::street_name(start));
    if let Some(v) = city::goal(w) {
        let r = city::route(start, v);
        let mut b = FmtBuf::new();
        b.push_i32(
            r.windows(2)
                .map(|a| super::island::norm(a[0], a[1]))
                .sum::<i32>()
                / 100,
        );
        b.push_str(" m    ");
        b.push_str(if v == (1115, 4776) {
            "Eclipse Spire"
        } else if let Some(i) = super::inferno::SEATS.iter().position(|pt| *pt == v) {
            super::inferno::SIGN[i]
        } else if w.city.pin.is_some() {
            "Waypoint"
        } else if city::split(w) == Some(v) {
            "Timing point"
        } else {
            "Valet Dock"
        });
        draw_text_clean(p, 181, 493, 12, TEAL, b.as_str());
    }
    if city::split(w).is_some() && w.quests.active_quest == 0 {
        let mut split = FmtBuf::new();
        split.push_str("Split  ");
        split.push_i32(w.gates_cleared + 1);
        split.push_str(" / ");
        split.push_i32(city::ROUTES[w.city.tour].len() as i32);
        split.push_str("     ");
        split.push_tenths(w.tick as i32 / 3);
        split.push_str(" s");
        draw_text_clean(p, 181, 445, 13, GOLD, split.as_str());
    }
    if let Some(q) = w.quests.active_meta() {
        let mut s = FmtBuf::new();
        s.push_str(q.quest_title);
        s.push_str("   /   ");
        s.push_i32((w.quests.timer + 29) / 30);
        s.push_str(" s");
        if w.quests.active_quest != QUEST_ESPRESSO {
            s.push_str("     ");
            s.push_i32(w.quests.progress);
            s.push_str("/");
            s.push_i32(w.quests.goal);
        }
        draw_text_clean(p, 181, 445, 13, GOLD, s.as_str());
    }
    if w.city.banner_timer > 0 && w.quests.speaker_timer == 0 && !w.city.banner.is_empty() {
        let tw = art::width(w.city.banner, 12);
        let scrim_rx = (tw / 2 + 44).clamp(140, 440);
        soft_scrim_ellipse(p, W / 2, 523, scrim_rx, 18, 132);
        draw_text_clean(p, W / 2 - tw / 2, 517, 12, TEAL, w.city.banner);
    }
}
