use super::city;
struct Lens {
    x: i32,
    z: i32,
    y: i32,
    h: i32,
    f: i32,
    yaw: i32,
}
impl Lens {
    fn at(&self, x: i32, z: i32) -> [i32; 3] {
        let (a, b) = city::local(self.yaw, x - self.x, z - self.z);
        [a, -self.y, b]
    }
    fn project(&self, r: [i32; 3]) -> (i32, i32) {
        let d = r[2].max(1);
        (480 + r[0] * self.f / d, self.h - r[1] * self.f / d)
    }
    fn shadow(&self, p: &mut [u32], v: [i32; 3], width: i32, length: i32, light: u32) {
        let d = v[2];
        if d < 280 || d > 14500 || v[0].abs() > d + 400 {
            return;
        }
        let (x, y) = self.project(v);
        let a = (width * self.f / d).clamp(2, 375);
        let b = (length * self.f / d * self.y / d).clamp(1, 175);
        draw_ground_shadow_and_glow(p, x, y, a, b, light, if light != 0 { 98 } else { 0 });
    }
}
// Ground positions from ray / plane intersection. Textures stay fixed when the player turns.
fn pavement(p: &mut [u32], z: &mut [i32], l: &Lens, w: &World) {
    let (s, c) = (sin14(l.yaw), cos14(l.yaw));
    let plaza = super::island::COURTS
        .iter()
        .enumerate()
        .find(|(_, q)| (q.0 - l.x).abs().max((q.1 - l.z).abs()) < 14000);
    let drop = w.quests.has_drop_zone();
    let rel = 80 - l.yaw;
    let eclipse = if cos14(rel) > 8100 {
        480 + sin14(rel) * l.f / cos14(rel)
    } else {
        -1100
    };
    let skip = (l.h + 1) as usize * 960;
    crate::sol_tiles::rows(
        &mut p[skip..960 * 540],
        &mut z[skip..960 * 540],
        960,
        |first, p, z| {
            let base = l.h + 1 + first as i32;
            for y in base..base + (p.len() / 960) as i32 {
                let d = (l.y * l.f) / (y - l.h);
                let inv = (1 << 26) / d;
                let q = (l.f as i64) * 16384;
                // Use i64 fixed-point world stepping so coordinates up to ±131,072 cm never overflow i32!
                let sx = (c as i64 * d as i64 * 4096) / q;
                let sz = (-s as i64 * d as i64 * 4096) / q;
                let mut wx = (i64::from(l.x) + ((d as i64 * s as i64) >> 14)) * 4096 - sx * 480;
                let mut wz = (i64::from(l.z) + ((d as i64 * c as i64) >> 14)) * 4096 - sz * 480;
                let fog = ((d - 2600) / 117).clamp(0, 168);
                for i in 0..960 {
                    let k = ((y - base) * 960 + i) as usize;
                    let (x, b) = ((wx >> 12) as i32, (wz >> 12) as i32);
                    wx += sx;
                    wz += sz;
                    let (a, r) = (city::offset(x).abs(), city::offset(b).abs());
                    let u = a.min(r);
                    let v = a.max(r);
                    let shore = x.abs().max(b.abs());
                    let grain = art::wet(x >> 2, b >> 2) - 128;
                    let land = super::island::land(x, b);
                    let park = shore < 24000
                        && u > 828
                        && super::island::park(x.div_euclid(8000), b.div_euclid(8000));
                    let land = if shore > 25000 && land < 8 {
                        let jitter = art::wet(x / 14, b / 17) - 128;
                        super::island::land(x + jitter / 3, b + grain / 4)
                    } else {
                        land
                    };
                    let mut color = if shore > 24900
                        || park
                        || (shore > 22800
                            && (x.abs().min(b.abs()) > 17000 || shore > 23900 || land >= 8))
                    {
                        if land < 2 {
                            let glint = (145 - ((i - eclipse + grain / 3).abs() / 2)).max(0);
                            let wave = art::wet(x / 11, (b >> 2) + (w.tick >> 2) as i32);
                            let surface = if land == 1 {
                                if wave + grain / 2 > 182 {
                                    0x95b9ab
                                } else {
                                    0x386568
                                }
                            } else {
                                0x153348
                            };
                            lerp_color(
                                surface,
                                0xe08750,
                                (glint + wave / 4 + grain / 3 - 25).clamp(0, 210),
                            )
                        } else if land >= 8 {
                            let lateral = super::island::road_dist(land, (x, b));
                            if super::island::is_bridge_tile(land) {
                                if lateral > 735 {
                                    // Trim diagonal sea-bridge tile envelope cleanly back to open ocean at 1 cm precision!
                                    let glint =
                                        (145 - ((i - eclipse + grain / 3).abs() / 2)).max(0);
                                    let wave = art::wet(x / 11, (b >> 2) + (w.tick >> 2) as i32);
                                    lerp_color(
                                        0x153348,
                                        0xe08750,
                                        (glint + wave / 4 + grain / 3 - 25).clamp(0, 210),
                                    )
                                } else if lateral < 10 || (22..=32).contains(&lateral) {
                                    0xf0c67c
                                } else if (565..580).contains(&lateral) {
                                    0xfff2e0
                                } else if lateral <= 585 {
                                    if (x + b).rem_euclid(1200) < 20 {
                                        0x444854
                                    } else {
                                        0x262834
                                    }
                                } else if lateral < 640 {
                                    0x5a5562
                                } else if lateral < 705 {
                                    0x9a939a
                                } else {
                                    0x3a3744
                                }
                            } else if lateral < 10 {
                                0xe7bc78
                            } else if (571..585).contains(&lateral) {
                                0xffefdb
                            } else if lateral <= 605 {
                                0x282630
                            } else if lateral < 667 {
                                0x746357
                            } else {
                                0x384430
                            }
                        } else if land == 3 {
                            lerp_color(0x946749, 0xc4a97b, art::wet(x >> 5, b >> 4))
                        } else if land == 4 {
                            0x463b43
                        } else if park && (a - r).abs() < 215 {
                            0x918070
                        } else if super::island::island_id(x, b) == super::island::ISLAND_CINDER {
                            // Raw dark volcanic obsidian-moss turf on Isla Cinder
                            lerp_color(0x211d26, 0x3f3039, art::wet(x >> 6, b >> 6))
                        } else {
                            lerp_color(0x21372d, 0x725131, art::wet(x >> 6, b >> 6))
                        }
                    } else if u >= 790 {
                        if u < 801 {
                            0xa29382
                        } else if u < 826 {
                            0x4f4650
                        } else if x.rem_euclid(122) < 3 || b.rem_euclid(122) < 3 {
                            0x39323b
                        } else if u > 1140 {
                            0x342835
                        } else {
                            0x665359
                        }
                    } else {
                        let strip = if a < r { x } else { b };
                        let along = if a < r { b } else { x };
                        let lamp = (165 - (along.rem_euclid(4000) - 2000).abs() / 4).max(0);
                        let mut road =
                            lerp_color(0x201d26, 0x77503e, lamp * (u - 180).clamp(0, 600) / 780);
                        if (u - 300).abs() < 55 || (u - 522).abs() < 54 {
                            road = scale_color(road, 223);
                        }
                        if v > 1300 {
                            if (12..=23).contains(&u) {
                                road = 0xe5b575
                            }
                            if ((u - 373).abs() < 7 && along.rem_euclid(720) < 295)
                                || (u - 726).abs() < 6
                            {
                                road = 0xc4bdb2
                            }
                        } else if v > 900 && v < 1190 && u < 710 && strip.rem_euclid(91) < 50 {
                            road = 0xb4ada7
                        } else if v >= 1240 && v < 1264 && u < 710 {
                            road = 0xc9bfb0
                        }
                        road
                    };
                    if drop
                        && (w.quests.drop_s - b as i64).abs() < 450
                        && (w.quests.drop_x - x).abs() < 450
                    {
                        let t = (w.quests.drop_x - x).pow(2) + (w.quests.drop_s as i32 - b).pow(2);
                        if t < 450 * 450 {
                            color =
                                lerp_color(color, 0x6afbd4, if t > 416 * 416 { 200 } else { 48 })
                        }
                    }
                    if let Some((id, &(cx, cz))) = plaza {
                        let dx = x - cx;
                        let dz = b - cz;
                        if dx.abs() <= 1640 && (-1250..=680).contains(&dz) {
                            let r = (dx * dx + dz * dz).isqrt();
                            let joints = dx.rem_euclid(122) < 3 || dz.rem_euclid(91) < 3;
                            let ice = id == 4;
                            color = if joints {
                                0x2d3037
                            } else if ice {
                                lerp_color(0x234056, 0x477e93, art::wet(x / 13, b / 17))
                            } else {
                                0x4c4645
                            };
                            if r < 494 && (r % 54 < 4 || r < 17) {
                                color = if ice { 0x96ecff } else { 0xd1a979 };
                            } else if (dx.abs() - 520).abs() < 6 || (dx.abs() - 536).abs() < 4 {
                                color = 0xd3bc93;
                            }
                        }
                    }
                    color = scale_color(color, 256 + grain / 2);
                    p[k] = lerp_color(color, 0x524153, fog);
                    z[k] = inv;
                }
            }
        },
    );
}
// Reflection of the local streetscape fades into the asphalt with distance from its base.
fn sheen(p: &mut [u32], z: &[i32], l: &Lens) {
    let split = (l.h + 14) as usize;
    for y in l.h + 6..split as i32 {
        let delta = y - l.h;
        let expected = (1 << 26) / ((l.y * l.f) / delta);
        for x in 0..960 {
            let k = (960 * y + x) as usize;
            let inv = z[k];
            if inv == 0 {
                continue;
            }
            if inv != expected {
                continue;
            }
            let g = art::wet(x / 2, y * 3) - 128;
            let sample = l.h - (delta >> 1) + g / 10;
            if sample < 0 {
                continue;
            }
            let ix = (sample * 960 + (x + g / 16).clamp(0, 959)) as usize;
            let a = (43 + g / 3 - (delta >> 4)).clamp(0, 88);
            p[k] = lerp_color(p[k], p[ix], a);
        }
    }
    // At delta >=14 every perturbed sample lies strictly in the finished prefix.
    let (head, rest) = p.split_at_mut(split * 960);
    let source = &*head;
    crate::sol_tiles::rows(rest, &mut [], 960, |first, p, _| {
        for (j, line) in p.chunks_exact_mut(960).enumerate() {
            let y = split + first + j;
            let delta = y as i32 - l.h;
            let expected = (1 << 26) / ((l.y * l.f) / delta);
            let depth = &z[y * 960..y * 960 + 960];
            for x in 0..960 {
                if depth[x] != expected {
                    continue;
                }
                let g = art::wet(x as i32 / 2, y as i32 * 3) - 128;
                let sample = l.h - (delta >> 1) + g / 10;
                if sample < 0 {
                    continue;
                }
                let ix = (sample * 960 + (x as i32 + g / 16).clamp(0, 959)) as usize;
                let a = (43 + g / 3 - (delta >> 4)).clamp(0, 88);
                line[x] = lerp_color(line[x], source[ix], a);
            }
        }
    });
}
fn city_scene(w: &World, p: &mut [u32], depth: &mut [i32], sound: &mut super::motor::Motor) {
    let m = &w.street.mob;
    let foot = m.foot;
    let yaw = w.city.camera;
    let speed = w.player.speed.abs();
    let f = if foot { 561 } else { 584 - speed / 3 };
    let (back, height, h) = match (foot, w.high_chase) {
        (true, false) => (466, 192, 202),
        (true, true) => (558, 267, 175),
        (false, false) => (787 + speed / 2, 234, 193),
        (false, true) => (929, 349, 161),
    };
    let (dx, dz) = city::vec(yaw, back);
    let up = if super::buildings::inside(w) {
        let rel = (w.player.x - 1690).clamp(0, 440);
        (rel * (-sin14(yaw)).max(0) / 16384) / 4
    } else {
        0
    };
    let height = height + up;
    let h = h - up * 4 / 5;
    let j = w.shake_ticks;
    let l = Lens {
        x: w.player.x - dx,
        z: w.player.s as i32 - dz,
        y: height + (speed / 10),
        h: h + ((sin14(w.tick as i32 * 311) * j) >> 14),
        f,
        yaw,
    };
    let mat = mat3_yaw(-yaw);
    let at = l.at(w.player.x, w.player.s as i32);
    let indoors = super::buildings::inside(w);
    if !indoors || w.city.door > 0 {
        art::island_sky(p, yaw, f, l.h + 1);
        pavement(p, depth, &l, w);
        sound.pump();
        for a in w.traffic.iter().chain(m.cars.iter()) {
            if a.active {
                l.shadow(p, l.at(a.x, a.s as i32), 138, 250, 0);
            }
        }

        if foot {
            l.shadow(p, at, 61, 62, 0);
        } else {
            l.shadow(p, at, 146, 277, 0);
        }
        for &(x, z) in &super::island::COURTS {
            for side in [-1, 1] {
                l.shadow(p, l.at(x + 410 * side, z + 255), 140, 113, 0);
            }
        }
        for a in w.quests.contacts.iter() {
            l.shadow(p, l.at(a.x, a.s as i32), 48, 44, 0x98724a);
        }
        for a in w.street.crowd.iter() {
            l.shadow(p, l.at(a.x, a.s as i32), 40, 38, 0);
        }
        art::blocks(p, depth, l.x, l.z, l.y, yaw, f, l.h);
        sound.pump();
        sheen(p, depth, &l);
    } else {
        p.fill(0x171520);
    }
    reception(w, &l, p, depth);
    sound.pump();
    let cache = unsafe { &mut *(&raw mut CACHE) };
    let mut target = crate::raster::geometry(f);
    target.center_y = l.h * 2;
    let mut n = Counts::default();
    let fog = 0x523645;

    if indoors || w.city.door > 0 && l.x < super::buildings::LOBBY.x {
        let mut room = Target::new(p, depth, W, H, f);
        room.center_y = l.h;
        lobby_props(&l, &mut room, cache, &mut n);
    }
    if !indoors {
        landscape(&l, &mut target, cache, &mut n, back);
        for &a in &city::AXES[1..6] {
            for b in -3..3 {
                for (j, d) in [1810, 3750, 6090].into_iter().enumerate() {
                    let side = if (b + j as i32) & 1 == 0 { 1 } else { -1 };
                    for (x, z, rot) in [
                        (a + side * 839, b * 8000 + d, 0),
                        (b * 8000 + d, a + side * 839, 768),
                    ] {
                        let pos = l.at(x, z);
                        if pos[2] < 290 || pos[2] > 12400 || pos[0].abs() > pos[2] + 350 {
                            continue;
                        }
                        if pos[2] < back + 70 && pos[0].abs() < 182 {
                            continue;
                        }
                        let ps = mat3_yaw(rot - yaw + if side == 1 { 0 } else { 512 });
                        let palm = j == 1;
                        let mix = fog_for_dz(pos[2]);
                        target.draw_posed(
                            &get_mesh(if palm { 25 } else { 27 }),
                            pos,
                            ps,
                            1024,
                            &art::material(0),
                            fog,
                            mix,
                            cache,
                            &mut n,
                        );
                        target.draw_posed(
                            &get_mesh(if palm { 26 } else { 28 }),
                            pos,
                            ps,
                            1024,
                            &if palm { mat_palm() } else { art::material(6) },
                            fog,
                            mix,
                            cache,
                            &mut n,
                        );
                    }
                }
            }
        }
        for (i, a) in m.cars.iter().chain(w.traffic.iter()).enumerate() {
            if !a.active {
                continue;
            }
            let v = l.at(a.x, a.s as i32);
            if v[2] < 50 || v[2] > 15400 || v[0].abs() > v[2] + 295 {
                continue;
            }
            if v[2] < back - 95 && v[0].abs() < 151 {
                continue;
            }
            motorcar(
                &mut target,
                cache,
                &mut n,
                w,
                v,
                a.yaw_vis - yaw,
                i == 0,
                false,
                if i >= 12 && w.city.loose[i].is_none() {
                    Some(&w.city.drivers[i - 12])
                } else {
                    None
                },
                *a,
            );
        }
    }
    if foot {
        pilot(
            &mut target,
            cache,
            &mut n,
            m,
            [w.player.x - l.x, -l.y, w.player.s as i32 - l.z],
            mat3_yaw(w.city.yaw),
            mat,
            fog,
        );
    } else {
        motorcar(
            &mut target,
            cache,
            &mut n,
            w,
            at,
            w.city.yaw - yaw,
            m.slot == 0,
            true,
            Some(&w.city.car),
            m.cars[m.slot],
        );
    }
    sound.pump();
    if !indoors {
        citizens(w, &l, &mut target, cache, &mut n);
        benches(w, &l, &mut target, cache, &mut n);
    }
    crate::raster::resolve(target, p, depth);
    if !foot {
        let mut pos = at;
        pos[2] -= 207;
        pos[1] += (270 - l.h) * pos[2] / f;
        reflected(p, depth, pos, f, w.tick, 94);
    }
    for b in &w.street.fire {
        if b.life > 0 {
            let mut v = l.at(b.x, b.s as i32);
            v[1] += b.y;
            if v[2] > 175 {
                let (x, y) = l.project(v);
                if (1..959).contains(&x)
                    && (1..539).contains(&y)
                    && depth[(y * 960 + x) as usize] < (1 << 26) / v[2]
                {
                    draw_glow_dot(p, x, y, (6600 / v[2]).clamp(1, 13), 0xff8038);
                }
            }
        }
    }
    let mut cfg =
        super::cinema::CinemaConfig::sol_averno_dusk(eclipse_screen_x(w.sky_shift), l.h, 0);
    cfg.grade_strength = 115;
    super::cinema::finish_scene(p, depth, &cfg);
}
fn motorcar(
    t: &mut Target<'_>,
    cache: &mut [Cached],
    n: &mut Counts,
    w: &World,
    mut v: [i32; 3],
    yaw: i32,
    hero: bool,
    driving: bool,
    driver: Option<&super::chassis::Car>,
    a: super::world::TrafficCar,
) {
    let l = &LIVERIES[w.livery];
    let fog = 0x503749;
    let mix = fog_for_dz(v[2]);
    let p = &w.player;
    let body = mat3_object(
        yaw,
        if driving { p.nose_pitch } else { 0 },
        if driving { p.body_roll } else { 0 },
    );
    let wheels = mat3_yaw(yaw);
    if driving {
        v[1] += p.ride.vertical;
    }
    let mut draw = |id, pos, basis, material: &crate::raster::Material<'_>| {
        t.draw_posed(
            &get_mesh(id),
            pos,
            basis,
            1024,
            material,
            fog,
            mix,
            cache,
            n,
        );
    };
    if hero {
        draw(0, v, body, &art::coat(false));
        draw(1, v, body, &art::coat(true));
        for (id, m) in [
            (2, 0),
            (3, 0),
            (4, if driving && p.horn_flash > 0 { 10 } else { 6 }),
            (6, 0),
        ] {
            draw(id, v, body, &art::material(m));
        }

        if driving && p.braking {
            draw(5, v, body, &mat_plasma());
        } else {
            draw(5, v, body, &art::material(5));
        }
    } else if a.kind == VEH_ENFORCER {
        for (id, m) in [
            (18, 0),
            (19, 3),
            (11, 2),
            (20, if w.tick % 14 < 7 { 5 } else { 10 }),
            (21, if w.tick % 14 < 7 { 10 } else { 5 }),
        ] {
            draw(id, v, body, &art::material(m));
        }
    } else {
        if a.kind == VEH_SUV {
            draw(41, v, body, &art::material(0));
            draw(42, v, body, &art::material(3));
        }
        let start = if a.kind == VEH_SUV { 14 } else { 10 };
        for (i, m) in [a.mat_id as usize, 2, 6, 5].into_iter().enumerate() {
            draw(start + i, v, body, &art::material(m));
        }
    }
    if v[2] < 5400 {
        for d in [-1, 1] {
            for k in [-1, 1] {
                let off = mat3_vec(
                    wheels,
                    [
                        d * if hero {
                            if k == 1 {
                                94
                            } else {
                                96
                            }
                        } else {
                            88
                        },
                        37,
                        k * if k == 1 { 134 } else { 132 },
                    ],
                );
                let u = [
                    v[0] + off[0],
                    v[1] + off[1] - if driving { p.ride.vertical } else { 0 },
                    v[2] + off[2],
                ];
                let steer = if k == 1 {
                    driver.map_or(0, |car| car.steer[(d > 0) as usize])
                } else {
                    0
                };
                let b = mat3_mul(
                    wheels,
                    mat3_mul(
                        mat3_yaw(steer),
                        mat3_pitch(if let Some(car) = driver {
                            car.wheel[if k == 1 { 0 } else { 2 } + (d > 0) as usize]
                        } else {
                            super::motion::phase(a.lane_timer as i64)
                        }),
                    ),
                );
                draw(8, u, b, &art::material(4));
                draw(9, u, b, &art::material(if hero { l.accent_mat } else { 3 }));
            }
        }
    }
}
fn citizens(w: &World, l: &Lens, t: &mut Target<'_>, cache: &mut [Cached], n: &mut Counts) {
    for (i, a) in w.street.crowd.iter().enumerate() {
        let yaw = if i % 3 == 0 {
            a.dir * 256
        } else if a.dir == 1 {
            0
        } else {
            512
        };
        citizen(
            l,
            t,
            cache,
            n,
            l.at(a.x, a.s as i32),
            yaw,
            a.look,
            a.phase,
            if a.panic > 0 { 2 } else { 1 },
            a.down,
            w.street.falls[i],
        );
    }
    for (i, c) in w.quests.contacts.iter().enumerate() {
        let dx = w.player.x - c.x;
        let dz = (w.player.s - c.s) as i32;
        let yaw = if dx.abs() > dz.abs() {
            256 * dx.signum()
        } else if dz < 0 {
            512
        } else {
            0
        };
        citizen(
            l,
            t,
            cache,
            n,
            l.at(c.x, c.s as i32),
            yaw,
            i + 6,
            (w.tick as i32 * 6 + i as i32 * 147) & 1023,
            0,
            0,
            0,
        );
    }
}
fn citizen(
    l: &Lens,
    t: &mut Target<'_>,
    cache: &mut [Cached],
    n: &mut Counts,
    at: [i32; 3],
    yaw: i32,
    id: usize,
    phase: i32,
    pace: i32,
    down: i32,
    impact: i32,
) {
    let z = at[2];
    if z < 172 || z > 9300 || at[0].abs() > z + 114 {
        return;
    }
    let coat = [14, 15, 11, 16, 0, 9, 9, 8, 0, 14, 1, 0, 8, 2][id];
    let hair = if id % 3 == 0 { 16 } else { 4 };
    let fallen = (down * (21 + impact * 2)).min(247);
    let frame = mat3_mul(mat3_yaw(yaw - l.yaw), super::math::mat3_roll(fallen));
    let moving = pace > 0 && down == 0;
    let running = pace == 2;
    let h = super::motion::hip(phase, running, moving);
    let mut draw = |id, local: [i32; 3], basis: Mat3, m| {
        let r = mat3_vec(frame, local);
        let v = [at[0] + r[0], at[1] + r[1] + fallen / 18, at[2] + r[2]];
        t.draw_posed(
            &get_mesh(id),
            v,
            mat3_mul(frame, basis),
            256,
            &art::material(m),
            0x58374a,
            fog_for_dz(z),
            cache,
            n,
        );
    };
    let sw = if moving {
        sin14(phase) * if running { 88 } else { 43 } / 16384
    } else {
        sin14(phase) * 4 / 16384
    };
    let root = [0, h, 0];
    let torso = mat3_mul(mat3_yaw(sw / 4), mat3_pitch(if running { 21 } else { 3 }));
    draw(56, root, torso, coat);
    let head = mat3_yaw(if moving {
        sw / 7
    } else {
        sin14(phase) * 24 / 16384
    });
    let neck = [0, h + 50, if running { 8 } else { 2 }];
    if id >= 11 {
        draw(80, neck, head, if id == 12 { 3 } else { 0 });
        draw(81, neck, head, [7, 10, 6][id - 11]);
    } else {
        draw(57, neck, head, 13);
        draw(
            if matches!(id, 0 | 3 | 6 | 10) { 58 } else { 59 },
            neck,
            head,
            hair,
        );
    }
    if z < 4000 && id < 11 {
        draw(66, root, torso, 4);
        draw(67, neck, head, 2);
    }
    for d in [-1, 1] {
        let leg = super::motion::gait(phase, running, moving, d, h);
        let hip = [d * 9, h, 0];
        let knee = [hip[0], h + leg.knee[1], leg.knee[2]];
        draw(60, hip, mat3_pitch(leg.a), 14);
        draw(61, knee, mat3_pitch(leg.b), 14);
        draw(65, [d * 10, leg.y, leg.reach], mat3_yaw(d * 15), 4);
        let upper = mat3_mul(super::math::mat3_roll(-d * 12), mat3_pitch(12 + sw * d));
        let lower = mat3_pitch(
            sw * d
                - if running {
                    158
                } else if pace == 0 && d == 1 {
                    121
                } else {
                    38
                },
        );
        let v = mat3_vec(upper, [0, -28, 0]);
        let sh = [20 * d, h + 45, -sw * d / 10];
        let el = [sh[0] + v[0], sh[1] + v[1], sh[2] + v[2]];
        draw(62, sh, upper, coat);
        draw(63, el, lower, coat);
        draw(64, el, lower, 13);
    }
}
fn landscape(l: &Lens, t: &mut Target<'_>, cache: &mut [Cached], n: &mut Counts, back: i32) {
    for q in super::island::sites() {
        let v = l.at(q.x, q.z);
        let d = v[2];
        let radius = if q.kind == 22 || q.kind == 68 || q.kind == 70 {
            1020
        } else {
            200
        };
        if d < 140
            || d > match q.kind {
                70 => 76000,
                22 => 52000,
                73 => 7200,
                68 => 17500,
                _ => 13600,
            }
            || v[0].abs() > d + radius
        {
            continue;
        }
        if d < back && q.kind != 22 && v[0].abs() < radius.min(270) {
            continue;
        }
        let b = mat3_yaw(q.yaw - l.yaw);
        let fog = if q.kind == 70 || q.kind == 22 {
            ((d - 9500) / 260).clamp(0, 214) as u32
        } else {
            fog_for_dz(d)
        };
        let mut mesh = |id, scale, material: &crate::raster::Material<'_>| {
            t.draw_posed(
                &get_mesh(id),
                v,
                b,
                scale,
                material,
                0x5a4146,
                fog,
                cache,
                n,
            );
        };
        match q.kind {
            22 => {
                // Monumental 3D sea-bridge portal arch straddling the bridge roadway
                mesh(22, q.scale, &mat_obsidian_gold());
                mesh(23, q.scale, &art::material(9));
                mesh(24, q.scale, &art::material(6));
            }
            68 => mesh(68, q.scale, &art::stone(false)),
            69 => mesh(69, q.scale, &art::stone(true)),
            70 => {
                mesh(70, q.scale, &art::material(11));
                mesh(71, q.scale, &art::material(1));
                mesh(72, q.scale, &art::material(6));
            }
            73 => {
                mesh(73, q.scale, &art::material(4));
                mesh(74, q.scale, &art::material(6));
            }
            _ => {
                mesh(25, q.scale, &art::material(0));
                mesh(26, q.scale, &mat_palm());
            }
        }
    }
}

fn benches(w: &World, l: &Lens, t: &mut Target<'_>, cache: &mut [Cached], n: &mut Counts) {
    for (i, &(x, z)) in super::island::COURTS.iter().enumerate() {
        if (x - l.x).abs().max((z - l.z).abs()) > 13500 {
            continue;
        }
        let v = l.at(x, z);
        let light = if i == 4 { 10 } else { 9 };
        if v[2] > 50 {
            for (id, mat) in [(82, 2), (83, light), (84, 6)] {
                t.draw_posed(
                    &get_mesh(id),
                    v,
                    mat3_yaw(-l.yaw),
                    1024,
                    &art::material(mat),
                    0x5a4146,
                    fog_for_dz(v[2]),
                    cache,
                    n,
                );
            }
        }
        let phase = (w.tick & 1023) as i32;
        for side in [-1, 1] {
            let pedestal = l.at(x + 410 * side, z + 255);
            if pedestal[2] < 70 || pedestal[2] > 9300 || pedestal[0].abs() > pedestal[2] + 320 {
                continue;
            }
            let heading = 512 + side * 47 - l.yaw;
            let mut part = |mesh: usize, ypos: i32, swivel: i32, scale: i32, material: usize| {
                let mut pos = pedestal;
                pos[1] += ypos;
                t.draw_posed(
                    &get_mesh(mesh),
                    pos,
                    mat3_yaw(heading + swivel),
                    scale,
                    &art::material(material),
                    0x4a3643,
                    fog_for_dz(pos[2]),
                    cache,
                    n,
                );
            };
            part(85, 0, -side * 47, 1024, 2);
            part(86, 0, -side * 47, 1024, light);
            if i == 4 {
                for (mesh, mat) in [(87, 11), (88, 3), (89, 3), (90, 0), (91, 10)] {
                    part(mesh, 88, 0, 256, mat);
                }
            } else {
                let sway = sin14(phase * 4 + side * 223) >> 9;
                let attention = if w.city.docket.seals & (1 << i) == 0 {
                    0
                } else {
                    side * 34
                };
                part(92, 88, 0, 288, 1);
                for (mesh, mat) in [(93, 1), (94, 6)] {
                    part(
                        mesh,
                        88 + (sin14(phase * 6 + side * 194) >> 12),
                        sway + attention,
                        288,
                        mat,
                    );
                }
            }
        }
        let talker = if w.city.docket.hearing > 224 {
            0
        } else if w.city.docket.hearing > 112 {
            1
        } else {
            2
        };
        let phase = w.tick as i32;
        for (j, dx) in [-159i32, 0, 159].into_iter().enumerate() {
            if i != 4 && j != 1 {
                continue;
            }
            let active = w.city.docket.hearing > 0 && j == talker;
            let p = l.at(
                x + dx + if i == 4 { 0 } else { 132 },
                z + if active {
                    146
                } else if j == 1 {
                    267
                } else {
                    210
                },
            );
            if p[2] < 150 || p[2] > 6800 {
                continue;
            }
            citizen(
                l,
                t,
                cache,
                n,
                p,
                512 + dx / 2 + if i == 4 { 0 } else { 60 },
                11 + if i == 4 { j } else { i % 3 },
                (phase * if active { 14 } else { 5 } + j as i32 * 161) & 1023,
                0,
                0,
                0,
            );
        }
    }
}
