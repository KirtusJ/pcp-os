// Sol Averno Grand Archipelago organic tidal shorelines & offshore skerries.
// Control polygons. Plan-Districts.py computes 12 samples per segment in sol_growth.rs.
// Pure integer `#![no_std]`, zero floats, zero allocation, zero mutable globals.

// Port Averno: drowned volcanic caldera coast with Ria del Norte, Estuario Averno river mouth, Caldera Sound & western horseshoe harbor.
const PORT_COAST: [Point; 60] = [
    (-23500, 118500),
    (-14500, 115200),
    (-8200, 108400),
    (1800, 106600),
    (10200, 113800),
    (21500, 123500),
    (36200, 116800),
    (40800, 104200),
    (33200, 93500),
    (30400, 81500),
    (31600, 71200),
    (37600, 62200),
    (35200, 54200),
    (27800, 51400),
    (20800, 47400),
    (17800, 43800),
    (24600, 41200),
    (32600, 38600),
    (38600, 32200),
    (34600, 21500),
    (34400, 11200),
    (35400, 0),
    (34400, -11800),
    (35200, -21600),
    (38600, -29800),
    (32200, -36200),
    (22800, -37600),
    (14400, -34600),
    (6800, -35800),
    (0, -34600),
    (-7800, -35800),
    (-16800, -34400),
    (-26800, -37200),
    (-37600, -34600),
    (-45800, -29400),
    (-51600, -22800),
    (-58800, -19200),
    (-72400, -22600),
    (-85200, -18400),
    (-89400, -10600),
    (-80800, -6800),
    (-70800, -6400),
    (-62200, -2400),
    (-62800, 3800),
    (-72800, 6200),
    (-84800, 5200),
    (-95600, 12200),
    (-93200, 21400),
    (-81800, 26800),
    (-69400, 25600),
    (-56800, 30800),
    (-46400, 33800),
    (-36400, 37600),
    (-28600, 42400),
    (-29800, 51800),
    (-34400, 62400),
    (-31600, 74800),
    (-33800, 86600),
    (-31200, 99600),
    (-31600, 111200),
];

// Isla Lucero: leeward western golden zeta-bays & Alto Lucero peninsula vs windward eastern wave-cut basalt cliffs & sea chasms.
const LUCERO_COAST: [Point; 43] = [
    (50500, 0),
    (49200, 9600),
    (52600, 19400),
    (51800, 29000),
    (48800, 36600),
    (53400, 44400),
    (55800, 51800),
    (57600, 62600),
    (63200, 74800),
    (66200, 83200),
    (58900, 99000),
    (54700, 113800),
    (58600, 125400),
    (64400, 119800),
    (73900, 101100),
    (85100, 86300),
    (98400, 88100),
    (117200, 102600),
    (109400, 87200),
    (110300, 79600),
    (124800, 73400),
    (126200, 62400),
    (116200, 54400),
    (117800, 46400),
    (126400, 37400),
    (125000, 26400),
    (116600, 18400),
    (116800, 10400),
    (125400, 2400),
    (124000, -8600),
    (115200, -16600),
    (116400, -25600),
    (123400, -35600),
    (117400, -48600),
    (108400, -56400),
    (96400, -58800),
    (82400, -59600),
    (72000, -54500),
    (61800, -49600),
    (55200, -40400),
    (52800, -29400),
    (50200, -19400),
    (50800, -10400),
];

// Cayo Sur: depositional sandy barrier island with Punta Sur cuspate dunes, dual recurved spits (El Faro & Sol Reef Hooks) & calm northern lagoons.
const SUR_COAST: [Point; 54] = [
    (0, -52400),
    (10500, -52200),
    (18500, -49200),
    (27500, -52600),
    (37500, -52200),
    (48500, -49600),
    (58500, -52800),
    (69000, -56000),
    (76600, -62800),
    (84600, -71400),
    (91500, -76800),
    (98500, -85500),
    (106500, -87800),
    (108500, -78200),
    (115800, -75200),
    (122200, -84500),
    (123500, -96500),
    (115500, -108500),
    (101500, -115800),
    (84500, -119500),
    (65500, -121800),
    (50700, -124200),
    (38600, -119400),
    (35300, -108300),
    (44100, -101700),
    (41000, -92800),
    (27200, -89100),
    (9000, -90700),
    (-1700, -94200),
    (3600, -104200),
    (12100, -111800),
    (10000, -122100),
    (-14100, -125500),
    (-25700, -119100),
    (-38500, -121800),
    (-57500, -122500),
    (-76500, -118500),
    (-95500, -113200),
    (-112500, -104500),
    (-122500, -92000),
    (-122800, -77500),
    (-114800, -65500),
    (-105800, -68800),
    (-107800, -81800),
    (-98500, -87500),
    (-91500, -76800),
    (-81500, -64500),
    (-70200, -54200),
    (-59500, -51200),
    (-48500, -53200),
    (-37500, -50200),
    (-25500, -52800),
    (-13500, -52400),
    (-6800, -52600),
];

// Isla Cinder: breached volcanic caldera rim with radial basalt lava-flow fingers (Black Fang, Obsidian Spur & Caldera Horns) & angular fjords.
const CINDER_COAST: [Point; 28] = [
    (-64200, 48200),
    (-74500, 49200),
    (-86500, 45200),
    (-96500, 50600),
    (-113500, 44600),
    (-125500, 50500),
    (-124000, 61200),
    (-113800, 66500),
    (-126500, 75500),
    (-127200, 87500),
    (-119200, 96500),
    (-126200, 108500),
    (-117500, 119500),
    (-105500, 111800),
    (-97500, 124500),
    (-83500, 127200),
    (-72500, 121500),
    (-64500, 112200),
    (-52500, 122800),
    (-43800, 116500),
    (-47200, 104500),
    (-47800, 95200),
    (-44800, 84500),
    (-46800, 75500),
    (-44500, 66500),
    (-48800, 57500),
    (-52800, 48800),
    (-58500, 47200),
];

// Nine offshore skerries, eroded sea stacks, and barrier sandbars.
// SKERRY_CINDER_NW: volcanic basalt sea-stack skerry.
const SKERRY_CINDER_NW: [Point; 5] = [
    (-111500, 123500),
    (-106800, 126400),
    (-103600, 122600),
    (-106400, 119200),
    (-110800, 120200),
];
// SKERRY_CINDER_SW: volcanic basalt sea-stack skerry.
const SKERRY_CINDER_SW: [Point; 5] = [
    (-108200, 39800),
    (-102800, 41800),
    (-99800, 38600),
    (-103200, 35800),
    (-107600, 36800),
];
// SKERRY_CHANNEL_ROCK: volcanic basalt sea-stack skerry.
const SKERRY_CHANNEL_ROCK: [Point; 5] = [
    (-41200, 71800),
    (-38000, 73800),
    (-35800, 70600),
    (-37600, 67600),
    (-40800, 68400),
];
// SKERRY_NORTH_CAPE: volcanic basalt sea-stack skerry.
const SKERRY_NORTH_CAPE: [Point; 5] = [
    (50200, 115200),
    (55800, 118200),
    (58400, 113800),
    (54600, 109800),
    (49600, 111400),
];
// SKERRY_LUCERO_NE: volcanic basalt sea-stack skerry.
const SKERRY_LUCERO_NE: [Point; 5] = [
    (122800, 16200),
    (126600, 18200),
    (127800, 13800),
    (125000, 11600),
    (122200, 13200),
];
// SKERRY_LUCERO_SE: volcanic basalt sea-stack skerry.
const SKERRY_LUCERO_SE: [Point; 5] = [
    (122600, -18800),
    (126200, -17200),
    (127400, -21800),
    (124400, -24200),
    (121800, -21800),
];
// SKERRY_SOL_REEF: volcanic basalt sea-stack skerry.
const SKERRY_SOL_REEF: [Point; 5] = [
    (99400, -64600),
    (105200, -63400),
    (106800, -67800),
    (101800, -70400),
    (97800, -67800),
];
// SKERRY_SUR_SHOAL: golden barrier sandbar.
const SKERRY_SUR_SHOAL: [Point; 5] = [
    (-45200, -42400),
    (-37600, -41200),
    (-33200, -43600),
    (-37400, -45600),
    (-44400, -44800),
];
// SKERRY_SUR_BAR: golden barrier sandbar.
const SKERRY_SUR_BAR: [Point; 5] = [
    (40600, -123600),
    (49800, -124200),
    (54200, -126400),
    (46400, -127400),
    (38800, -125800),
];

fn port_sand(i: usize) -> bool {
    matches!(
        i,
        2 | 3
            | 9
            | 10
            | 13
            | 14
            | 15
            | 16
            | 19
            | 20
            | 22
            | 27
            | 28
            | 30
            | 31
            | 41
            | 42
            | 43
            | 52
            | 53
    )
}

fn lucero_sand(i: usize) -> bool {
    matches!(
        i,
        0 | 1 | 2 | 3 | 5 | 7 | 8 | 13 | 14 | 15 | 38 | 39 | 40 | 42
    )
}

fn sur_sand(i: usize) -> bool {
    !matches!(i, 0 | 9 | 47)
}

fn cinder_sand(i: usize) -> bool {
    i == 1
}

/// Fills all four organic archipelago islands and nine offshore skerries into `LAND`.
fn tidal_shores(m: &mut [u8; SIDE * SIDE]) {
    fill_island_poly(m, &PORT_SURF, |i| port_sand(i / 12));
    fill_island_poly(m, &LUCERO_SURF, |i| lucero_sand(i / 12));
    fill_island_poly(m, &SUR_SURF, |i| sur_sand(i / 12));
    fill_island_poly(m, &CINDER_SURF, |i| cinder_sand(i / 12));
    fill_island_poly(m, &SKERRY_CINDER_NW, |_| false);
    fill_island_poly(m, &SKERRY_CINDER_SW, |_| false);
    fill_island_poly(m, &SKERRY_CHANNEL_ROCK, |_| false);
    fill_island_poly(m, &SKERRY_NORTH_CAPE, |_| false);
    fill_island_poly(m, &SKERRY_LUCERO_NE, |_| false);
    fill_island_poly(m, &SKERRY_LUCERO_SE, |_| false);
    fill_island_poly(m, &SKERRY_SOL_REEF, |_| false);
    fill_island_poly(m, &SKERRY_SUR_SHOAL, |_| true);
    fill_island_poly(m, &SKERRY_SUR_BAR, |_| true);
}
