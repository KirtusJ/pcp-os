//! Sol Averno Grand Archipelago (~2.6 km x 2.6 km playable world).
//! Single source of truth for four large distinct islands, wide navigable sea straits,
//! seven sea bridges, branching secondary roads, procedural infill and landmarks,
//! eight discoverable vistas, unified Dijkstra road routing, coastline, and props.
//! North is +Z. Coordinates are signed centimetres (`[-131,072 .. +131,072]`).
use super::city::Point;

// -----------------------------------------------------------------------------
// FOUR DISTINCT LARGE ISLANDS & EIGHT DISCOVERABLE LANDMARKS (2 PER ISLAND)
// -----------------------------------------------------------------------------

pub const ISLAND_PORT: u8 = 0; // Port Averno: downtown caldera grid, Cinder Heights & Marina Bend
pub const ISLAND_LUCERO: u8 = 1; // Isla Lucero: east coastal drift sanctuary, ridge hairpins & cape
pub const ISLAND_SUR: u8 = 2; // Cayo Sur: southern golden barrier island, drag strip & Swap Quay
pub const ISLAND_CINDER: u8 = 3; // Isla Cinder: northwest volcanic crag & Chaos Demon bastion

pub const ISLAND_NAMES: [&str; 4] = ["Port Averno", "Isla Lucero", "Cayo Sur", "Isla Cinder"];

#[derive(Copy, Clone)]
pub struct Landmark {
    pub bit: u8,
    pub island: u8,
    pub x: i32,
    pub z: i32,
    pub radius: i32,
    pub title: &'static str,
    pub banner: &'static str,
}

pub const LANDMARKS: [Landmark; 8] = [
    Landmark {
        bit: 0,
        island: ISLAND_PORT,
        x: 1115,
        z: 4776,
        radius: 2200,
        title: "Eclipse Spire",
        banner: "DISCOVERED: PORT AVERNO - ECLIPSE SPIRE PLAZA",
    },
    Landmark {
        bit: 1,
        island: ISLAND_PORT,
        x: 4500,
        z: 82000,
        radius: 5200,
        title: "Cinder Heights",
        banner: "DISCOVERED: CINDER HEIGHTS - CALDERA OBSERVATORY",
    },
    Landmark {
        bit: 2,
        island: ISLAND_LUCERO,
        x: 103000,
        z: 56000,
        radius: 5600,
        title: "Cape Lucero",
        banner: "DISCOVERED: ISLA LUCERO - CAPE LUCERO LIGHTHOUSE",
    },
    Landmark {
        bit: 3,
        island: ISLAND_LUCERO,
        x: 64500,
        z: 12000,
        radius: 5200,
        title: "Lucero Beach Club",
        banner: "DISCOVERED: ISLA LUCERO - COASTAL DRIFT BAY",
    },
    Landmark {
        bit: 4,
        island: ISLAND_SUR,
        x: -10000,
        z: -60200,
        radius: 5400,
        title: "Playa Sur Quay",
        banner: "DISCOVERED: CAYO SUR - PLAYA SUR SWAP QUAY",
    },
    Landmark {
        bit: 5,
        island: ISLAND_SUR,
        x: -68000,
        z: -94000,
        radius: 5800,
        title: "El Faro Dunes",
        banner: "DISCOVERED: CAYO SUR - EL FARO WEST DUNES",
    },
    Landmark {
        bit: 6,
        island: ISLAND_CINDER,
        x: -76000,
        z: 83200,
        radius: 5400,
        title: "Caldera Bastion",
        banner: "DISCOVERED: ISLA CINDER - CHAOS DEMON BASTION",
    },
    Landmark {
        bit: 7,
        island: ISLAND_CINDER,
        x: -108000,
        z: 90000,
        radius: 5800,
        title: "Obsidian Crag",
        banner: "DISCOVERED: ISLA CINDER - OBSIDIAN CRAG LIGHT",
    },
];

#[derive(Copy, Clone)]
pub struct Outpost {
    pub label: &'static str,
    pub island: u8,
    pub footprint: [i32; 4], // [x0, x1, z0, z1] — bay multiples of 700 cm
    pub floors: i32,
    pub arch: usize,
    pub store_arch: usize,
    pub crown_col: u32,
    pub has_tower: bool,
}

/// Thirteen outer-island architectural landmarks shared across 3D rendering (`sol_blocks.rs`),
/// collision (`sol_city.rs`), prop placement (`sol_island.rs`), and atlas (`sol_map.rs`).
pub const LANDMARK_MODELS: [Outpost; 13] = [
    // Port Averno outer highlands & harbor peninsula (2)
    Outpost {
        label: "North Observatory",
        island: ISLAND_PORT,
        footprint: [2000, 6900, 79500, 83700],
        floors: 5,
        arch: 1,
        store_arch: 1,
        crown_col: 0xb2e4f4,
        has_tower: true,
    },
    Outpost {
        label: "Marina Yacht Basin",
        island: ISLAND_PORT,
        footprint: [-49000, -44800, 1000, 5200],
        floors: 3,
        arch: 0,
        store_arch: 0,
        crown_col: 0xf4cc82,
        has_tower: false,
    },
    // Isla Lucero (4) — coastal resorts, drift pavilion & ocean villas
    Outpost {
        label: "Lucero Beach Club",
        island: ISLAND_LUCERO,
        footprint: [62500, 67400, 10000, 14200],
        floors: 4,
        arch: 2,
        store_arch: 2,
        crown_col: 0xffe4bc,
        has_tower: true,
    },
    Outpost {
        label: "Palma Drift Pavilion",
        island: ISLAND_LUCERO,
        footprint: [87000, 91900, 26000, 30200],
        floors: 5,
        arch: 4,
        store_arch: 0,
        crown_col: 0xffd688,
        has_tower: true,
    },
    Outpost {
        label: "Mirador Villa",
        island: ISLAND_LUCERO,
        footprint: [93000, 97200, -21900, -17700],
        floors: 3,
        arch: 0,
        store_arch: 0,
        crown_col: 0xf4cc82,
        has_tower: false,
    },
    Outpost {
        label: "Sol Reef Clubhouse",
        island: ISLAND_LUCERO,
        footprint: [75700, 79900, -45000, -41500],
        floors: 3,
        arch: 2,
        store_arch: 2,
        crown_col: 0xffe0a4,
        has_tower: false,
    },
    // Cayo Sur (4) — yacht club, swap yard, sunset hotel & surf bar
    Outpost {
        label: "Playa Sur Yacht Club",
        island: ISLAND_SUR,
        footprint: [7000, 12600, -72000, -68500],
        floors: 4,
        arch: 0,
        store_arch: 0,
        crown_col: 0xf4cc82,
        has_tower: true,
    },
    Outpost {
        label: "Rocco Swap Garage",
        island: ISLAND_SUR,
        footprint: [-21000, -16100, -72000, -68500],
        floors: 3,
        arch: 5,
        store_arch: 0,
        crown_col: 0xffd886,
        has_tower: false,
    },
    Outpost {
        label: "El Faro Resort",
        island: ISLAND_SUR,
        footprint: [-56000, -51100, -98000, -94500],
        floors: 4,
        arch: 2,
        store_arch: 2,
        crown_col: 0xffe4bc,
        has_tower: true,
    },
    Outpost {
        label: "East Spit Surf Club",
        island: ISLAND_SUR,
        footprint: [58700, 63600, -97900, -94400],
        floors: 3,
        arch: 0,
        store_arch: 2,
        crown_col: 0xf4cc82,
        has_tower: false,
    },
    // Isla Cinder (3) — dark fluted-basalt Demon Bastion, relay tower & gatehouse
    Outpost {
        label: "Caldera Bastion",
        island: ISLAND_CINDER,
        footprint: [-87000, -82100, 86000, 90200],
        floors: 8,
        arch: 3,
        store_arch: 3,
        crown_col: 0xf46842,
        has_tower: true,
    },
    Outpost {
        label: "Obsidian Relay",
        island: ISLAND_CINDER,
        footprint: [-107000, -103500, 71000, 74500],
        floors: 5,
        arch: 3,
        store_arch: 3,
        crown_col: 0xe85a3c,
        has_tower: false,
    },
    Outpost {
        label: "Cinder Gatehouse",
        island: ISLAND_CINDER,
        footprint: [-67000, -63500, 61000, 64500],
        floors: 4,
        arch: 5,
        store_arch: 3,
        crown_col: 0xdca87c,
        has_tower: false,
    },
];

// -----------------------------------------------------------------------------
// Seed graph. Plan-Districts.py splits and extends this into sol_growth.rs.
// -----------------------------------------------------------------------------

// Island 0: Port Averno outer ring (26 nodes, indices 49..75) + 4 interior highland/harbor nodes (75..79).
const PORT_LOOP: [Point; 26] = [
    (0, 38000),       // 49: North downtown gateway
    (12000, 44000),   // 50
    (25000, 58000),   // 51: North Lucero Span west abutment
    (26000, 82000),   // 52: NE Cinder Heights ridge
    (12000, 102000),  // 53: North summit overlook
    (-10000, 102000), // 54
    (-24000, 88000),  // 55: Caldera High Bridge east abutment
    (-26000, 62000),  // 56: NW Cinder Heights ridge
    (-22000, 38000),  // 57: North bay bend
    (-35300, 32000),  // 58
    (-52000, 26000),  // 59: Cinder Viaduct south abutment
    (-58000, 8000),   // 60: West Marina Peninsula cape
    (-56000, -10000), // 61
    (-48000, -18000), // 62: Marina Span north abutment
    (-34000, -28000), // 63: SW harbor quay
    (-18000, -30500), // 64
    (0, -31000),      // 65: Playa Sur Bridge north abutment
    (16000, -30500),  // 66
    (28000, -28000),  // 67: SE harbor quay
    (31000, -14000),  // 68: East harbor seawall
    (31000, 0),       // 69: Lucero Causeway west abutment
    (31000, 14000),   // 70
    (30000, 26000),   // 71
    (24000, 36000),   // 72
    (14000, 38000),   // 73
    (6000, 38000),    // 74
];
// Secondary interior nodes on Port Averno (Cinder Heights ridge road & Marina Bend inner cut)
const PORT_INNER: [Point; 4] = [
    (-10000, 66000), // 75: Cinder Village west junction
    (14000, 68000),  // 76: Cinder Village east junction
    (-35300, 9100),  // 77: Marina Bend classic road (Plate 9!)
    (-34000, -8000), // 78: Marina south avenue
];

// Island 1: Isla Lucero outer drift loop (14 nodes, indices 79..93) + 4 interior ridge/spine nodes (93..97).
const LUCERO_LOOP: [Point; 14] = [
    (54000, 0),       // 79: Lucero Causeway east abutment
    (56000, 24000),   // 80: West drift cove
    (60000, 48000),   // 81: North Lucero Span east abutment
    (74000, 74000),   // 82: North cape sweep
    (96000, 82000),   // 83: High north bluff
    (110000, 64000),  // 84: Cape Lucero Lighthouse overlook (Sable)
    (114000, 34000),  // 85: East cliff fast bend
    (112000, 4000),   // 86: East spine terminus
    (110000, -22000), // 87: SE cliff sweep
    (102000, -46000), // 88: South headland
    (82000, -56000),  // 89: Sol Reef Skyway north abutment
    (64000, -46000),  // 90: South cove
    (56000, -24000),  // 91: Inner strait curve
    (54000, -10000),  // 92
];
const LUCERO_INNER: [Point; 4] = [
    (80000, 2000),   // 93: Lucero Central Crossroads
    (82000, 44000),  // 94: Northern Hairpin Ridge apex
    (82000, -26000), // 95: Southern Cove Cut-Through hub
    (98000, 4000),   // 96: East village junction
];

// Island 2: Cayo Sur outer beach loop (14 nodes, indices 97..111) + 5 interior strip/lagoon nodes (111..116).
const SUR_LOOP: [Point; 14] = [
    (0, -56000),       // 97: Playa Sur Bridge south abutment
    (34000, -56000),   // 98: North bay east promenade
    (68000, -60000),   // 99
    (84000, -76000),   // 100: Sol Reef Skyway south abutment
    (88000, -96000),   // 101: East surf spit
    (66000, -110000),  // 102: South ocean boardwalk
    (45300, -115000),  // 103: East salt spit
    (-7000, -112000),  // 104: Playa Sur central surf
    (-36000, -112000), // 105
    (-72000, -106000), // 106: El Faro West Dunes
    (-86000, -84000),  // 107: West cape
    (-66000, -58000),  // 108: Marina Span south abutment
    (-36000, -56000),  // 109: Swap Quay bayfront west
    (-14000, -56000),  // 110: Swap Quay bayfront (Rocco)
];
const SUR_INNER: [Point; 5] = [
    (-60000, -84000), // 111: West Strip entrance
    (-36000, -84000), // 112: West Lagoon crossroad
    (0, -84000),      // 113: Playa Sur Central Drag Strip hub
    (34000, -84000),  // 114: East Lagoon crossroad
    (64000, -84000),  // 115: East Strip terminus
];

// Island 3: Isla Cinder volcanic cliff ring (10 nodes, indices 116..126) + 3 inner caldera nodes (126..129).
const CINDER_LOOP: [Point; 10] = [
    (-64000, 52000),   // 116: Cinder Viaduct north abutment
    (-88000, 54000),   // 117: South basalt cliff
    (-110000, 64000),  // 118: SW obsidian crag
    (-116000, 88000),  // 119: Obsidian Crag Lighthouse bluff
    (-104000, 108000), // 120: North volcanic rim
    (-80000, 114000),  // 121: High summit
    (-56000, 106000),  // 122: NE ridge
    (-52000, 94000),   // 123: Caldera High Bridge west abutment
    (-50000, 74000),   // 124: East channel bluff
    (-54000, 58000),   // 125
];
const CINDER_INNER: [Point; 3] = [
    (-92000, 68000), // 126: Inner Caldera west switchback
    (-76000, 81000), // 127: Caldera Bastion plaza (Vex-Null)
    (-62000, 92000), // 128: Inner Caldera east ridge
];

// Dedicated coastline polygons for all four islands — leaving wide 180-240 m open sea channels!
include!("sol_tidal.rs");

pub const GRID_EDGES: usize = 60;
const SECONDARY_LINKS: [(usize, usize); 28] = [
    // Downtown 7x7 grid spokes onto Port Averno's expanded perimeter
    (45, 49), // North Meridian -> Cinder Heights gateway
    (27, 69), // East Civic Way -> Lucero Causeway abutment
    (3, 65),  // South Paseo Central -> Playa Sur Bridge abutment
    (21, 77), // West Civic Way -> Marina Bend classic road (Plate 9)
    // Port Averno Cinder Heights interior ridge & Marina Bend secondary routes
    (49, 75), // Cinder gateway -> Cinder Village west
    (75, 76), // Cinder Village ridge cross-road
    (76, 51), // Cinder Village -> NE headland
    (75, 56), // Cinder Village -> NW headland
    (76, 53), // Cinder Village -> North summit observatory road
    (77, 60), // Marina Bend -> West peninsula cape
    (77, 58), // Marina Bend -> North bay road
    (77, 78), // Marina Bend -> South marina avenue
    (78, 62), // South marina -> Marina Span abutment
    // Isla Lucero secondary interior drift & ridge roads
    (79, 93), // Lucero Causeway -> Central Crossroads
    (93, 96), // Central Crossroads -> East village
    (96, 86), // East village -> East cliff road
    (93, 94), // Central Crossroads -> Northern Hairpin Ridge
    (81, 94), // North Lucero Span -> Northern Hairpin Ridge
    (94, 84), // Northern Hairpin Ridge -> Cape Lucero Lighthouse
    (93, 95), // Central Crossroads -> Southern Cove Cut-Through
    (95, 89), // Southern Cove Cut-Through -> Sol Reef Skyway
    (95, 87), // Southern Cove Cut-Through -> SE cliff sweep
    // Cayo Sur central palm drag strip & cross-lagoon roads
    (107, 111), // West cape -> West Strip entrance
    (111, 112), // West Strip -> West Lagoon crossroad
    (112, 113), // Playa Sur Central Drag Strip (west half)
    (113, 114), // Playa Sur Central Drag Strip (east half)
    (114, 115), // East Strip
    (115, 100), // East Strip -> Sol Reef Skyway south abutment
];

// Extra cross-lagoon & Isla Cinder inner volcanic switchback secondary links (10 links)
const EXTRA_SECONDARY: [(usize, usize); 9] = [
    // Cayo Sur north-south cross-lagoon connectors
    (109, 112), // Swap Quay west -> West Lagoon
    (112, 105), // West Lagoon -> South surf boardwalk
    (97, 113),  // Playa Sur Bridge -> Central Drag Strip
    (113, 104), // Central Drag Strip -> Playa Sur beach
    (98, 114),  // North bay east -> East Lagoon
    // The former southern road has given way to the mouth of the bay.
    // Isla Cinder interior volcanic caldera switchback
    (117, 126), // South cliff -> Inner Caldera west
    (126, 127), // Inner Caldera -> Caldera Bastion plaza (Vex-Null)
    (127, 128), // Caldera Bastion -> Inner Caldera east
    (128, 123), // Inner Caldera east -> Caldera High Bridge abutment
];

// Seven monumental sea bridges connecting all 4 islands into a true grand touring archipelago!
const BRIDGES: [(usize, usize, &'static str); 7] = [
    (69, 79, "Lucero Causeway"), // Port Averno East <-> Isla Lucero West (230 m)
    (51, 81, "North Lucero Span"), // Cinder Heights NE <-> Isla Lucero North (364 m)
    (65, 97, "Playa Sur Bridge"), // Port Averno South <-> Cayo Sur Center (250 m)
    (62, 108, "Marina Span"),    // Marina Bend SW <-> Cayo Sur West (438 m)
    (59, 116, "Cinder Viaduct"), // Marina Bend NW <-> Isla Cinder South (286 m)
    (55, 123, "Caldera High Span"), // Cinder Heights NW <-> Isla Cinder East (286 m)
    (89, 100, "Sol Reef Skyway"), // Isla Lucero South <-> Cayo Sur East (201 m)
];

include!("sol_growth.rs");
pub const N: usize = JUNCTIONS.len();
pub const E: usize = STREETS.len();
pub const BRIDGE_E0: usize = E - BRIDGES.len();
const SEC1_E0: usize = GRID_EDGES + 63;
pub fn node(i: usize) -> Point {
    JUNCTIONS[i]
}
pub fn link(i: usize) -> (usize, usize) {
    STREETS[i]
}
pub fn is_bridge_edge(edge_idx: usize) -> bool {
    edge_idx >= BRIDGE_E0 && edge_idx < E
}

#[inline]
pub fn is_bridge_tile(tile_code: u8) -> bool {
    tile_code >= 8 && is_bridge_edge(GRID_EDGES + (tile_code - 8) as usize)
}

pub fn bridge_name(tile_code: u8) -> Option<&'static str> {
    if !is_bridge_tile(tile_code) {
        return None;
    }
    let idx = GRID_EDGES + (tile_code - 8) as usize - BRIDGE_E0;
    Some(BRIDGES[idx].2)
}

#[inline]
pub fn island_id(x: i32, z: i32) -> u8 {
    if x > 42_000 && z > -43_000 - 2 * (x - 52_000).clamp(0, 30_000) / 3 {
        ISLAND_LUCERO
    } else if z < -43_000 {
        ISLAND_SUR
    } else if x < -41_000 && z > 41_000 {
        ISLAND_CINDER
    } else {
        ISLAND_PORT
    }
}

pub fn outpost_clear(x: i32, z: i32, r: i32) -> bool {
    let r2 = i64::from(r) * i64::from(r);
    for o in &OUTPOSTS {
        let [x0, x1, z0, z1] = o.footprint;
        let dx = i64::from((x - x.clamp(x0, x1)).abs());
        let dz = i64::from((z - z.clamp(z0, z1)).abs());
        if dx * dx + dz * dz < r2 {
            return false;
        }
    }
    true
}

/// Exact 1-cm-accurate traversability test over `LAND` (trims diagonal bridge decks cleanly
/// to exact `735 cm` half-width so guardrails & road edges never stair-step on 128 cm tiles!).
#[inline]
pub fn traversable(x: i32, z: i32) -> bool {
    let k = land(x, z);
    if k < 2 {
        return false;
    }
    if is_bridge_tile(k) {
        return road_dist(k, (x, z)) <= 735;
    }
    true
}

pub fn edges() -> impl Iterator<Item = (Point, Point)> {
    (0..E).map(|i| {
        let (a, b) = link(i);
        (node(a), node(b))
    })
}

pub fn park(i: i32, j: i32) -> bool {
    (-3..3).contains(&i) && (-3..3).contains(&j) && super::buildings::lot(i, j).is_none()
}

pub fn norm(a: Point, b: Point) -> i32 {
    let (x, z) = ((a.0 - b.0) as i64, (a.1 - b.1) as i64);
    (x * x + z * z).isqrt() as i32
}

pub fn project(p: Point, a: Point, b: Point) -> Point {
    let (dx, dz) = ((b.0 - a.0) as i64, (b.1 - a.1) as i64);
    let q = (dx * dx + dz * dz).max(1);
    let u = ((p.0 - a.0) as i64 * dx + (p.1 - a.1) as i64 * dz).clamp(0, q);
    (a.0 + (dx * u / q) as i32, a.1 + (dz * u / q) as i32)
}

pub fn nearest(p: Point) -> (usize, Point) {
    let mut cost = i64::MAX;
    let mut best = (0, p);
    for (i, (a, b)) in edges().enumerate() {
        let v = project(p, a, b);
        let dx = v.0 as i64 - p.0 as i64;
        let dz = v.1 as i64 - p.1 as i64;
        let s = dx * dx + dz * dz;
        if s < cost {
            cost = s;
            best = (i, v);
        }
    }
    best
}

pub struct Path {
    points: [Point; N + 4],
    len: usize,
}
impl core::ops::Deref for Path {
    type Target = [Point];
    fn deref(&self) -> &[Point] {
        &self.points[..self.len]
    }
}

pub fn route(start: Point, end: Point) -> Path {
    let (u, a) = nearest(start);
    let (v, b) = nearest(end);
    let mut p = Path {
        points: [start; N + 4],
        len: 2,
    };
    p.points[1] = a;
    if u != v {
        let mut d = [i32::MAX; N];
        let mut prev = [N; N];
        let mut visited = [false; N];
        let (l, r) = link(u);
        d[l] = norm(a, node(l));
        d[r] = norm(a, node(r));
        for _ in 0..N {
            let mut k = N;
            let mut min = i32::MAX;
            for i in 0..N {
                if !visited[i] && d[i] < min {
                    k = i;
                    min = d[i];
                }
            }
            if k == N {
                break;
            }
            visited[k] = true;
            for i in 0..E {
                let (s, t) = link(i);
                let j = if s == k {
                    t
                } else if t == k {
                    s
                } else {
                    continue;
                };
                let via = min.saturating_add(norm(node(k), node(j)));
                if via < d[j] {
                    d[j] = via;
                    prev[j] = k;
                }
            }
        }
        let (x, z) = link(v);
        let mut k = if d[x].saturating_add(norm(node(x), b)) < d[z].saturating_add(norm(node(z), b))
        {
            x
        } else {
            z
        };
        while k != N && p.len < N + 2 {
            p.points[p.len] = node(k);
            p.len += 1;
            k = prev[k];
        }
        p.points[2..p.len].reverse();
    }
    p.points[p.len] = b;
    p.points[p.len + 1] = end;
    p.len += 2;
    p
}

// 2048 x 2048 cached 128 cm terrain tiles (`±131,072 cm` = 2.62 km x 2.62 km, 4.00 MB).
// Exact power-of-2 row stride (`<< 11`) for fast scanout; road/bridge segments use 1-cm `road_dist`.
const SIDE: usize = 2048;
static mut LAND: [u8; SIDE * SIDE] = [0; SIDE * SIDE];

#[inline(always)]
fn tile(x: i32) -> i32 {
    (x >> 7) + 1024
}

#[inline]
pub fn land(x: i32, z: i32) -> u8 {
    let u = tile(x);
    let v = tile(z);
    if u < 0 || v < 0 || (u as usize) >= SIDE || (v as usize) >= SIDE {
        0
    } else {
        unsafe { LAND[((v as usize) << 11) | (u as usize)] }
    }
}

fn fill_island_poly(m: &mut [u8; SIDE * SIDE], poly: &[Point], sand_edges: fn(usize) -> bool) {
    let n = poly.len();
    for j in 0..SIDE {
        let z = (j as i32 - 1024) * 128 + 64;
        let mut limits = [0i32; 96];
        let mut count = 0usize;
        for i in 0..n {
            let (a, b) = poly[i];
            let (c, d) = poly[(i + 1) % n];
            if (b > z) != (d > z) {
                limits[count] = a + ((c - a) as i64 * (z - b) as i64 / (d - b) as i64) as i32;
                count += 1;
            }
        }
        limits[..count].sort_unstable();
        for pair in limits[..count].chunks_exact(2) {
            let a = tile(pair[0]).clamp(0, SIDE as i32) as usize;
            let b = tile(pair[1]).clamp(0, SIDE as i32) as usize;
            if a < b {
                m[(j << 11) + a..(j << 11) + b].fill(2);
            }
        }
    }
    // Paint pale turquoise shallows (`1`) offshore and golden sand (`3`) or volcanic rock (`4`) ashore.
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let j0 = tile(a.1.min(b.1) - 2048).clamp(0, SIDE as i32 - 1);
        let j1 = tile(a.1.max(b.1) + 2048).clamp(0, SIDE as i32 - 1);
        let k0 = tile(a.0.min(b.0) - 2048).clamp(0, SIDE as i32 - 1);
        let k1 = tile(a.0.max(b.0) + 2048).clamp(0, SIDE as i32 - 1);
        let is_sand = sand_edges(i);
        for j in j0..=j1 {
            for k in k0..=k1 {
                let v = ((k - 1024) * 128 + 64, (j - 1024) * 128 + 64);
                let d = norm(v, project(v, a, b));
                let ix = ((j as usize) << 11) | (k as usize);
                if m[ix] == 0 && d < 920 {
                    m[ix] = 1;
                } else if m[ix] == 2 && d < 1420 + (super::math::sin14(k * 5 + j * 4) >> 5) {
                    m[ix] = if is_sand { 3 } else { 4 };
                }
            }
        }
    }
}

pub fn cook() {
    let m = unsafe { &mut *(&raw mut LAND) };
    m.fill(0);

    // 1. Cook all four expansive islands separated by wide 180-240 m sea channels.
    tidal_shores(m);
    // 2. Paint all outer coastal roads, secondary island roads, and 7 sea bridges.
    // Bridges use a generous tile envelope (`885 cm`) trimmed to exact 1-cm `735 cm` at render/collision.
    for (i, (a, b)) in edges().enumerate().skip(GRID_EDGES) {
        let is_br = is_bridge_edge(i);
        let paint_hw = if is_br { 885 } else { 855 };
        let pad = paint_hw + 160;
        let j0 = tile(a.1.min(b.1) - pad).clamp(0, SIDE as i32 - 1);
        let j1 = tile(a.1.max(b.1) + pad).clamp(0, SIDE as i32 - 1);
        let k0 = tile(a.0.min(b.0) - pad).clamp(0, SIDE as i32 - 1);
        let k1 = tile(a.0.max(b.0) + pad).clamp(0, SIDE as i32 - 1);
        for j in j0..=j1 {
            for k in k0..=k1 {
                let v = ((k - 1024) * 128 + 64, (j - 1024) * 128 + 64);
                let d = norm(v, project(v, a, b));
                let ix = ((j as usize) << 11) | (k as usize);
                if d <= paint_hw && (m[ix] < 8 || d < road_dist(m[ix], v)) {
                    m[ix] = 8 + (i - GRID_EDGES) as u8;
                }
            }
        }
    }
    dress();
}

#[inline]
pub fn road_dist(k: u8, v: Point) -> i32 {
    let (a, b) = link(GRID_EDGES + (k - 8) as usize);
    norm(v, project(v, node(a), node(b)))
}

// Four island lighthouses act as horizon navigation beacons across the 2.6 km archipelago:
// Cape Lucero (Isla Lucero), El Faro West (Cayo Sur), Obsidian Crag (Isla Cinder), Marina West (Port Averno).
pub const LIGHTS: [Point; 4] = [
    (112000, 68000),
    (-84000, -92000),
    (-114000, 94000),
    (-61000, 10000),
];

#[derive(Copy, Clone)]
pub struct Site {
    pub x: i32,
    pub z: i32,
    pub kind: usize,
    pub scale: i32,
    pub yaw: i32,
    pub radius: i32,
}

const MAX_SITES: usize = 2600;
static mut PLANTS: [Site; MAX_SITES] = [Site {
    x: 0,
    z: 0,
    kind: 0,
    scale: 0,
    yaw: 0,
    radius: 0,
}; MAX_SITES];
static mut NS: usize = 0;

pub fn sites() -> &'static [Site] {
    unsafe { &(&*(&raw const PLANTS))[..NS] }
}

pub fn heading_1024(dx: i32, dz: i32) -> i32 {
    let mut best = 0i32;
    let mut best_dot = i64::MIN;
    let (dx64, dz64) = (i64::from(dx), i64::from(dz));
    let mut a = 0i32;
    while a < 1024 {
        let dot = i64::from(super::math::sin14(a)) * dx64 + i64::from(super::math::cos14(a)) * dz64;
        if dot > best_dot {
            best_dot = dot;
            best = a;
        }
        a += 16;
    }
    let center = best;
    for off in -15..=15 {
        let cand = (center + off) & 1023;
        let dot =
            i64::from(super::math::sin14(cand)) * dx64 + i64::from(super::math::cos14(cand)) * dz64;
        if dot > best_dot {
            best_dot = dot;
            best = cand;
        }
    }
    best
}

fn dress() {
    unsafe {
        NS = 0;
    }
    let put = |x: i32, z: i32, kind: usize, scale: i32, yaw: i32, radius: i32| {
        if !traversable(x, z) {
            return;
        }
        let r = radius * scale / 1024;
        if COURTS
            .iter()
            .any(|&(cx, cz)| (x - cx).abs() < 2200 && (z - cz).abs() < 3200)
        {
            return;
        }
        if r > 0 && norm((x, z), nearest((x, z)).1) < r + 715 {
            return;
        }
        if r > 0 && !outpost_clear(x, z, r + 110) {
            return;
        }
        if radius > 0
            && sites().iter().any(|s| {
                s.radius > 0
                    && (s.x - x).abs() < s.radius + r + 35
                    && (s.z - z).abs() < s.radius + r + 35
            })
        {
            return;
        }
        unsafe {
            if NS < MAX_SITES {
                PLANTS[NS] = Site {
                    x,
                    z,
                    kind,
                    scale,
                    yaw,
                    radius: r,
                };
                NS += 1;
            }
        }
    };

    // 1. Place all four maritime lighthouses.
    for (x, z) in LIGHTS {
        put(x, z, 70, 1620, 0, 319);
    }

    // 2. Monumental 3D Bridge Portal Arches & glowing guardrail bollards across ALL 7 sea bridges!
    for idx in BRIDGE_E0..E {
        let (na, nb) = link(idx);
        let (a, b) = (node(na), node(nb));
        let length = norm(a, b).max(1);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let yaw = heading_1024(dx, dz);
        let place = |t: i32, r: i32| {
            (
                a.0 + ((i64::from(t) * i64::from(dx) + i64::from(r) * i64::from(dz))
                    / i64::from(length)) as i32,
                a.1 + ((i64::from(t) * i64::from(dz) - i64::from(r) * i64::from(dx))
                    / i64::from(length)) as i32,
            )
        };
        let arch_fracs: &[i32] = if length > 30_000 {
            &[16, 40, 60, 84]
        } else if length > 18_000 {
            &[18, 50, 82]
        } else {
            &[22, 78]
        };
        for &pct in arch_fracs {
            let (ax, az) = place((length * pct) / 100, 0);
            put(ax, az, 22, 880, yaw, 0);
        }
        let posts = (length / 2600).clamp(6, 16);
        for k in 1..posts {
            let t = (length * k) / posts;
            for side in [-675, 675] {
                let (px, pz) = place(t, side);
                put(px, pz, 73, 1280, yaw, 0);
            }
        }
    }

    // 3. Island-specific flora, basalt cliffs, palms, cypress, and coastal road markers.
    let mut rng = super::math::Rng::new(51417);
    for (i, (a, b)) in edges().enumerate().skip(GRID_EDGES) {
        if is_bridge_edge(i) {
            continue;
        }
        let is_outer = i < SEC1_E0;
        let length = norm(a, b).max(1);
        let step_cm = if is_outer { 2200 } else { 3200 };
        let span = (length / step_cm).clamp(2, 16);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        for k in 0..span {
            let t = length * (2 * k + 1) / (2 * span);
            let place = |r: i32| {
                (
                    a.0 + ((i64::from(t) * i64::from(dx) + i64::from(r) * i64::from(dz))
                        / i64::from(length)) as i32,
                    a.1 + ((i64::from(t) * i64::from(dz) - i64::from(r) * i64::from(dx))
                        / i64::from(length)) as i32,
                )
            };

            if is_outer {
                let (bx, bz) = place(-742);
                let lb = land(bx, bz);
                if lb >= 8 && bx.abs().max(bz.abs()) > 26000 && road_dist(lb, (bx, bz)) > 680 {
                    put(bx, bz, 73, 1250, 0, 0);
                }
            }

            // Seaward volcanic basalt crags on Isla Cinder, Cinder Heights & Lucero east cliffs
            if is_outer {
                let (rx, rz) = place(-rng.range(1350, 2600));
                let isl = island_id(rx, rz);
                let lr = land(rx, rz);
                if lr >= 2
                    && lr < 8
                    && (isl == ISLAND_CINDER
                        || (isl == ISLAND_PORT && (rz > 32000 || rx < -38000))
                        || (isl == ISLAND_LUCERO && rx > 100000))
                {
                    put(rx, rz, 68, rng.range(850, 2450), rng.range(0, 1023), 155);
                }
            }

            // Inland island-specific vegetation & volcanic formations
            let passes = if is_outer { 2 } else { 1 };
            for j in 0..passes {
                let side_r = if is_outer {
                    1300 + j * 2100 + rng.range(0, 1300)
                } else {
                    if (k & 1) == 0 {
                        rng.range(1400, 2800)
                    } else {
                        -rng.range(1400, 2800)
                    }
                };
                let (px, pz) = place(side_r);
                let lp = land(px, pz);
                if px.abs().max(pz.abs()) < 26000 || lp < 2 || lp >= 8 {
                    continue;
                }
                let p_isl = island_id(px, pz);
                let kind = match p_isl {
                    ISLAND_SUR => 25, // Cayo Sur: lush golden-beach palm groves
                    ISLAND_LUCERO => {
                        if j == 0 && pz < 46000 {
                            25
                        } else {
                            69
                        }
                    }
                    ISLAND_CINDER => {
                        if (k + j) % 2 == 0 {
                            68 // Isla Cinder: stark basalt crags & gnarled cypress
                        } else {
                            69
                        }
                    }
                    _ => {
                        if pz > 42000 && j == 1 {
                            68
                        } else if px < -38000 && pz < 18000 {
                            25
                        } else {
                            69
                        }
                    }
                };
                put(
                    px,
                    pz,
                    kind,
                    if kind == 68 {
                        rng.range(1600, 3700)
                    } else {
                        rng.range(760, 1460)
                    },
                    rng.range(0, 1023),
                    if kind == 68 { 170 } else { 17 },
                );
            }
        }
    }

    // 4. Downtown Port Averno public garden parks (unchanged).
    for (i, j) in [(0, 1), (-3, 0), (-3, 1), (1, -2), (-1, -3)] {
        for k in 0..26 {
            let (a, b) = (rng.range(1450, 6550), rng.range(1450, 6550));
            if ((a - 4000).abs() - (b - 4000).abs()).abs() < 480 {
                continue;
            }
            put(
                i * 8000 + a,
                j * 8000 + b,
                if k % 4 == 0 { 25 } else { 69 },
                rng.range(670, 1410),
                rng.range(0, 1023),
                19,
            );
        }
    }
}

pub fn unoccupied(x: i32, z: i32, r: i32) -> bool {
    if !outpost_clear(x, z, r) {
        return false;
    }
    for q in sites() {
        let k = i64::from(q.radius + r);
        let dx = i64::from(x) - i64::from(q.x);
        let dz = i64::from(z) - i64::from(q.z);
        if q.radius == 0 || dx.abs() >= k || dz.abs() >= k {
            continue;
        }
        if dx * dx + dz * dz < k * k {
            return false;
        }
    }
    true
}
