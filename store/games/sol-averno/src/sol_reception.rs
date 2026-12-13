// Eclipse Spire. A ground-floor shell in world coordinates. The exterior and the
// cutaway share one portal, pose and clock. Conduct a depth test on every column.
fn reception(w: &World, l: &Lens, p: &mut [u32], depth: &mut [i32]) {
    use super::buildings::{inside, LOBBY as door};
    let interior = inside(w);
    let (x, z) = (l.x - door.x, l.z - door.z);
    if !interior && (x >= 0 || x < -8900 || z.abs() > 8900) {
        return;
    }
    let (sin, cos) = (sin14(l.yaw), cos14(l.yaw));
    crate::sol_tiles::rows(p, depth, 960, |first, p, depth| {
        for i in 0..960 {
            let rx = sin + cos * (i - 480) / l.f;
            let rz = cos - sin * (i - 480) / l.f;
            let far = |dv: i32, lo: i32, hi: i32| {
                if dv == 0 {
                    100000
                } else if dv < 0 {
                    lo * 16384 / dv
                } else {
                    hi * 16384 / dv
                }
            };
            let ex = far(rx, -x, door.depth - x);
            let ez = far(rz, -door.span - z, door.span - z);
            let dist = ex.min(ez);
            let by_x = ex <= ez;
            let far_wall = by_x && rx > 0;
            let exit = by_x && rx < 0;
            let edge = if by_x {
                z + ((dist as i64 * rz as i64 >> 14) as i32)
            } else {
                x + ((dist as i64 * rx as i64 >> 14) as i32) - door.depth / 2
            };
            let portal = if rx > 0 { (-x * 16384 / rx).max(0) } else { 0 };
            let du = if !interior {
                (z + ((portal as i64 * rz as i64) >> 14) as i32).abs()
            } else {
                0
            };
            if !interior && (rx <= 0 || portal < 15 || portal > 9200 || du > 294) {
                continue;
            }
            let top = if interior {
                0
            } else {
                (l.h - (401 - l.y) * l.f / portal).clamp(0, 540)
            };
            let bot = if interior {
                540
            } else {
                (l.h + l.y * l.f / portal).clamp(0, 540)
            };
            if top >= bot {
                continue;
            }
            for j in top.max(first as i32)..bot.min((first + p.len() / 960) as i32) {
                let k = ((j - first as i32) * 960 + i) as usize;
                if !interior && depth[k] > (1 << 26) / (portal - 10).max(1) {
                    continue;
                }
                let y_ext = l.y + (l.h - j) * portal / l.f;
                if !interior && (du >= w.city.door || y_ext >= 301) {
                    let glass = du <= door.half && y_ext < 301;
                    let gold = du < 166
                        || du > 278
                        || y_ext > 390
                        || ((299..318).contains(&y_ext) && du < 255);
                    let accent = du < door.half + 10 || du >= 289 || y_ext >= 396;
                    let trim = if accent { 0xffdc94 } else { 0xae6e3b };
                    let color = if glass {
                        if (du - w.city.door).abs() < 5 || (y_ext - 98).abs() <= 3 || du >= 143 {
                            0xe3b473
                        } else if (127..=172).contains(&y_ext) && (du - w.city.door - 14).abs() < 4
                        {
                            0xffe1a0
                        } else {
                            lerp_color(
                                0x0e2333,
                                0x90726a,
                                ((y_ext / 2 + du / 3) % 187).clamp(0, 165),
                            )
                        }
                    } else if y_ext > 316 {
                        let r = du * du + (y_ext - 354).pow(2);
                        if (19 * 19..=23 * 23).contains(&r) || (du < 3 && (y_ext - 354).abs() < 28)
                        {
                            0xffdf93
                        } else if y_ext > 390 {
                            trim
                        } else {
                            0x1c1923
                        }
                    } else if gold {
                        trim
                    } else if (du - 223).abs() < 4 && (85..266).contains(&y_ext) {
                        0xffedbe
                    } else {
                        scale_color(0x473435, 180 + du.rem_euclid(15) * 9)
                    };
                    p[k] = color;
                    depth[k] = (1 << 26) / portal.max(1);
                    continue;
                }
                if dist <= 4 {
                    continue;
                }
                let wall_y = l.y + (l.h - j) * dist / l.f;
                if wall_y > 0 && wall_y < 445 {
                    if exit && edge.abs() < w.city.door && wall_y < 301 {
                        continue;
                    }
                    let u = edge.abs();
                    let c = if wall_y < 18 || wall_y >= 427 {
                        0x19131c
                    } else if wall_y < 22 || wall_y > 418 {
                        0xffcd78
                    } else if exit && u <= 158 && wall_y < 306 {
                        if u > 148 || u - w.city.door < 7 || (wall_y - 95).abs() < 4 {
                            0xffcf8c
                        } else {
                            0x1c3641
                        }
                    } else if far_wall && u < 389 {
                        let r = (u * u + (wall_y - 237).pow(2)).isqrt();
                        if (90..100).contains(&r) {
                            0xffda82
                        } else if r < 90 {
                            scale_color(0x161922, 165 + wall_y / 4)
                        } else if u > 381 {
                            0xbc8659
                        } else {
                            let veins = art::wet(u >> 1, wall_y + u / 2);
                            let c = scale_color(0x263544, 178 + veins / 2);
                            add_color(c, scale_color(0xff9a35, (20000 / (r - 60)).min(225)))
                        }
                    } else if !by_x && u < 235 && (75..365).contains(&wall_y) {
                        if u > 219 || wall_y < 83 || wall_y > 357 {
                            0xd0a569
                        } else {
                            let band = wall_y - 140 - sin14(edge * 2) / 360;
                            if band.abs() < 8 {
                                0xd8a257
                            } else if band < 0 {
                                0x141b29
                            } else {
                                lerp_color(0x2b4860, 0xdc6b42, (wall_y - 73) * 2 / 3)
                            }
                        }
                    } else {
                        let v = art::wet(edge, wall_y / 6);
                        let key = 220 - (u % 280 - 140).abs();
                        if (u % 280 - 140).abs() < 4 && (115..330).contains(&wall_y) {
                            0xffe5ac
                        } else if u % 15 < 3 {
                            0x41252a
                        } else {
                            scale_color(0x815039, (key + v / 2 + wall_y / 7).min(327))
                        }
                    };
                    depth[k] = (1 << 26) / dist;
                    p[k] = c;
                } else if j != l.h {
                    let d = if j > l.h {
                        l.y * l.f / (j - l.h)
                    } else {
                        (445 - l.y) * l.f / (l.h - j)
                    };
                    if d < 4 {
                        continue;
                    }
                    let u = x + (d * rx >> 14);
                    let v = z + (d * rz >> 14);
                    let c = if j < l.h {
                        let band = (v.abs() - 410).abs();
                        if band < 8 || ((u - 1240).abs() < 7 && v.abs() < 410) {
                            0xffefc3
                        } else if band < 36 {
                            0x98643a
                        } else if v.abs() < 410 && u < 1240 {
                            if u % 22 < 3 {
                                0x281a21
                            } else {
                                0x4f3030
                            }
                        } else {
                            0x262027
                        }
                    } else {
                        let grain = art::wet(u / 2, v / 2 + u / 5);
                        let light = (200 - (v.abs() - 414).abs()).max(0);
                        let c = if v.abs() < 196 && u < 930 {
                            if (v.abs() - 180).abs() < 5 || u.rem_euclid(165) < 3 {
                                0xc4925a
                            } else {
                                scale_color(0x742d2a, 207 + grain / 3)
                            }
                        } else if u.rem_euclid(112) < 2 || v.rem_euclid(112) < 2 {
                            0x251924
                        } else {
                            scale_color(0x4b4042, 160 + grain / 2)
                        };
                        let sx = u - (w.player.x - door.x);
                        let sz = v - (w.player.s as i32 - door.z);
                        let shadow = if interior && sx.abs() < 80 && sz.abs() < 80 {
                            (180 - (sx * sx + sz * sz) / 28).max(0)
                        } else {
                            0
                        };
                        scale_color(add_color(c, scale_color(0xffc98a, light / 3)), 256 - shadow)
                    };
                    depth[k] = (1 << 26) / d;
                    p[k] = c;
                }
            }
        }
    });
}
fn lobby_props(l: &Lens, t: &mut Target<'_>, cache: &mut [Cached], n: &mut Counts) {
    use super::buildings::LOBBY as a;
    let pose = mat3_yaw(-l.yaw);
    for (id, m) in [(75, 4), (76, 3), (77, 6), (78, 1), (79, 11)] {
        let root = l.at(a.x + 814, a.z);
        t.draw_posed(
            &get_mesh(id),
            root,
            pose,
            1024,
            &art::material(m),
            0,
            0,
            cache,
            n,
        );
    }
}
