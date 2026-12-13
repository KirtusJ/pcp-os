//! The built environment. Stable plot keys survive view culling and changes to neighbouring sites.
//! Edit one record to change its plan, tower storeys, façade or tenant without reseeding a district.
use super::{city, world::World};
pub const SPIRE: u8 = 21;
#[derive(Copy, Clone)]
pub struct Model {
    pub key: u8,
    pub label: &'static str,
    pub zone: u8,
    pub footprint: [i32; 4],
    pub mass: u8,
    pub floors: i32,
    pub cladding: usize,
    pub door: Option<Door>,
}
#[derive(Copy, Clone)]
pub struct Door {
    pub x: i32,
    pub z: i32,
    pub half: i32,
    pub depth: i32,
    pub span: i32,
}
pub const LOBBY: Door = Door {
    x: 1200,
    z: 4776,
    half: 151,
    depth: 1630,
    span: 850,
};
const fn model(
    key: u8,
    label: &'static str,
    zone: u8,
    mass: u8,
    floors: i32,
    cladding: usize,
) -> Model {
    let x = (key as i32 % 6 - 3) * 8000 + 1200;
    let z = (key as i32 / 6 - 3) * 8000 + 1200;
    Model {
        key,
        label,
        zone,
        footprint: [x, x + 5600, z, z + 5600],
        mass,
        floors,
        cladding,
        door: if key == SPIRE { Some(LOBBY) } else { None },
    }
}
// 0 stepped, 1 twins, 2 courtyard, 3 terraces, 4 spire. None is a public garden.
const fn b(k: u8, name: &'static str, d: u8, m: u8, n: i32, a: usize) -> Option<Model> {
    Some(model(k, name, d, m, n, a))
}
pub const LOTS: [Option<Model>; 36] = [
    b(0, "Lido", 2, 3, 9, 2),
    b(1, "South Customs", 2, 1, 11, 0),
    None,
    b(3, "Exchange", 4, 2, 14, 5),
    b(4, "Rum House", 4, 3, 9, 0),
    b(5, "Terra", 4, 0, 13, 5),
    b(6, "Marea", 2, 1, 12, 0),
    b(7, "Stella", 2, 3, 11, 2),
    b(8, "The Foundry", 4, 2, 16, 3),
    b(9, "Caldera House", 4, 0, 13, 1),
    None,
    b(11, "Velvet", 4, 2, 11, 3),
    b(12, "Riviera", 2, 3, 14, 2),
    b(13, "Azzurro", 2, 1, 13, 0),
    b(14, "Treasury", 0, 0, 26, 1),
    b(15, "Aurora", 0, 2, 23, 4),
    b(16, "Vela", 3, 1, 15, 4),
    b(17, "Cobalt", 3, 2, 11, 5),
    None,
    b(19, "Windward", 2, 1, 11, 2),
    b(20, "Solaris", 0, 3, 17, 4),
    b(21, "Eclipse Spire", 0, 4, 41, 1),
    b(22, "Lucero", 3, 2, 16, 3),
    b(23, "Luna", 3, 0, 14, 4),
    None,
    b(25, "Dock Offices", 2, 3, 12, 0),
    b(26, "Grand Averno", 1, 1, 21, 0),
    None,
    b(28, "Valet Dock", 1, 2, 14, 0),
    b(29, "Atelier", 3, 3, 11, 5),
    b(30, "Seaside", 2, 1, 12, 2),
    b(31, "Brisa", 2, 3, 10, 2),
    b(32, "Palazzo", 1, 2, 14, 0),
    b(33, "Meridian", 1, 1, 18, 3),
    b(34, "Sol Club", 1, 3, 13, 0),
    b(35, "Alto", 3, 2, 12, 5),
];
pub fn lot(i: i32, j: i32) -> Option<Model> {
    if !(-3..3).contains(&i) || !(-3..3).contains(&j) {
        None
    } else {
        LOTS[((j + 3) * 6 + i + 3) as usize]
    }
}
pub fn inside(w: &World) -> bool {
    let d = LOBBY;
    w.street.mob.foot
        && (d.x..=d.x + d.depth).contains(&w.player.x)
        && (w.player.s as i32 - d.z).abs() <= d.span
}
pub fn at_door(x: i32, z: i32) -> bool {
    (x - LOBBY.x).abs() < 490 && (z - LOBBY.z).abs() <= 290
}
pub fn fit(x: i32, z: i32, open: i32) -> bool {
    let d = LOBBY;
    let (u, v) = (x - d.x, (z - d.z).abs());
    if u <= -34 || v > d.span || u > d.depth + 34 {
        return city::clear(x, z, 33);
    }
    if u <= 34 {
        return v + 33 <= open;
    }
    if u > d.depth - 35 || v > d.span - 35 {
        return false;
    }
    // Reception island, back alcoves, banquettes and fluted posts.
    !((900..=1195).contains(&u) && v < 430
        || (450..=940).contains(&u) && v >= 640
        || (u - 350).abs() < 78 && (v - 545).abs() < 78
        || u > 1320 && v > 580)
}
pub fn checks(w: &mut World) -> bool {
    let mut count = 0;
    let mut doors = 0;
    for (i, site) in LOTS.iter().enumerate() {
        if let Some(b) = site {
            count += 1;
            let [x, xx, z, zz] = b.footprint;
            if i != b.key as usize
                || city::clear((x + xx) / 2, (z + zz) / 2, 38)
                || !city::clear(x - 50, z + 90, 30)
            {
                return false;
            }
            if let Some(d) = b.door {
                doors += 1;
                if d.x != x || d.z < z + d.span || d.z > zz - d.span {
                    return false;
                }
            }
        }
    }
    if !fit(8000, LOBBY.z, 0)
        || count != 31
        || doors != 1
        || fit(1200, 4776, 0)
        || fit(1200, 4950, 151)
        || fit(2200, 4776, 151)
        || !fit(1200, 4776, 151)
    {
        return false;
    }
    city::witness(w, false, 108);
    for _ in 0..14 {
        super::physics::step_world(w, 2, 0);
    }
    for _ in 0..82 {
        super::physics::step_world(w, 260, 0);
    }
    if !inside(w) || w.player.x <= 1900 || w.city.door != 0 {
        return false;
    }
    for _ in 0..82 {
        super::physics::step_world(w, 264, 0);
    }
    !inside(w) && w.player.x < 650 && w.street.mob.foot && w.street.mob.cars[0].active
}
