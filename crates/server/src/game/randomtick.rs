//! Random ticks: every tick each loaded, non-empty 16³ section gets `random_tick_speed` random
//! block positions; crops grow, grass spreads (and dies under solid blocks), leaves far from logs
//! decay, sugar cane / cactus grow up to 3 high, farmland dries or gets wet, saplings grow into a
//! small oak (birch / approximate spruce too), melon / pumpkin stems set fruit, berry bushes, cocoa and the
//! torchflower crop grow, ice and snow layers melt beside light. Outcomes checked against vanilla 26.2 with scenario m6_random_ticks
//! (random_tick_speed raised briefly) and m6_random_ticks_plants.
use super::Game;
use basalt_data::BlockState;
use basalt_world::props;
use rand::Rng;

fn name(st: u32) -> &'static str {
    BlockState(st).name()
}
fn age(st: u32) -> i32 {
    BlockState(st)
        .get("age")
        .and_then(|a| a.parse().ok())
        .unwrap_or(0)
}
fn with(st: u32, prop: &str, v: impl ToString) -> u32 {
    BlockState(st)
        .with(prop, &v.to_string())
        .map(|s| s.0)
        .unwrap_or(st)
}
fn st(n: &str) -> u32 {
    BlockState::from_name(n).map(|s| s.0).unwrap_or(0)
}

impl Game {
    pub(super) fn tick_random(&mut self) {
        let speed = self.random_tick_speed;
        if speed <= 0 {
            return;
        }
        let mut picks: Vec<[i32; 3]> = Vec::new();
        // like vanilla: chunks a player has loaded, within the simulation distance (in-memory worlds
        // keep every chunk they ever loaded)
        let sim = (self.sh.cfg.view_distance as i32).min(10);
        let centres: Vec<(i32, i32)> = self
            .players
            .values()
            .filter(|p| !p.dead)
            .map(|p| {
                (
                    (p.pos[0].floor() as i32) >> 4,
                    (p.pos[2].floor() as i32) >> 4,
                )
            })
            .collect();
        let watched: std::collections::HashSet<(i32, i32)> = self
            .players
            .values()
            .flat_map(|p| p.loaded.iter().copied())
            .collect();
        for (cx, cz) in self
            .world
            .loaded_chunks()
            .into_iter()
            .filter(|c| watched.contains(c))
        {
            if !centres
                .iter()
                .any(|(px, pz)| (cx - px).abs() <= sim && (cz - pz).abs() <= sim)
            {
                continue;
            }
            let Some(c) = self.world.chunk(cx, cz) else {
                continue;
            };
            for (si, sec) in c.sections.iter().enumerate() {
                if sec.non_air == 0 {
                    continue;
                }
                for _ in 0..speed {
                    let (x, y, z) = (
                        self.rng.gen_range(0..16),
                        self.rng.gen_range(0..16),
                        self.rng.gen_range(0..16),
                    );
                    picks.push([
                        cx * 16 + x,
                        basalt_world::MIN_Y + si as i32 * 16 + y,
                        cz * 16 + z,
                    ]);
                }
            }
        }
        for b in picks {
            self.random_tick_block(b);
        }
    }

    fn sky_or_block_light(&self, b: [i32; 3]) -> u8 {
        let (s, bl) = self.world.light(b[0], b[1], b[2]);
        s.max(bl)
    }

    fn random_tick_block(&mut self, b: [i32; 3]) {
        let s = self.world.get_block(b[0], b[1], b[2]);
        if s == 0 {
            return;
        }
        let n = name(s);
        let up = [b[0], b[1] + 1, b[2]];
        match n {
            "wheat" | "carrots" | "potatoes" | "beetroots" => {
                let max = if n == "beetroots" { 3 } else { 7 };
                let a = age(s);
                if a >= max || self.sky_or_block_light(up) < 9 {
                    return;
                }
                if n == "beetroots" && self.rng.gen_range(0..3) != 0 {
                    return;
                }
                let f = self.growth_speed(b, n);
                if self.rng.gen_range(0..((25.0 / f) as i32 + 1)) == 0 {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                }
            }
            "melon_stem" | "pumpkin_stem" => {
                if self.sky_or_block_light(up) < 9 {
                    return;
                }
                let f = self.growth_speed(b, n);
                if self.rng.gen_range(0..((25.0 / f) as i32 + 1)) != 0 {
                    return;
                }
                let a = age(s);
                if a < 7 {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                    return;
                }
                // ripe: a fruit on a random horizontal side with air there and soil below
                // (measured: the only free side gets the fruit, the stem turns into attached_*_stem facing it)
                let (dir, d) = [
                    ("north", [0, -1]),
                    ("south", [0, 1]),
                    ("west", [-1, 0]),
                    ("east", [1, 0]),
                ][self.rng.gen_range(0..4)];
                let t = [b[0] + d[0], b[1], b[2] + d[1]];
                if self.world.get_block(t[0], t[1], t[2]) != 0 {
                    return;
                }
                let below = name(self.world.get_block(t[0], t[1] - 1, t[2]));
                if !matches!(
                    below,
                    "farmland"
                        | "dirt"
                        | "coarse_dirt"
                        | "rooted_dirt"
                        | "grass_block"
                        | "podzol"
                        | "mycelium"
                        | "moss_block"
                        | "mud"
                        | "muddy_mangrove_roots"
                ) {
                    return;
                }
                let (fruit, attached) = if n == "melon_stem" {
                    ("melon", "attached_melon_stem")
                } else {
                    ("pumpkin", "attached_pumpkin_stem")
                };
                self.set_block(t[0], t[1], t[2], st(fruit));
                if let Some(a) = BlockState::from_name(attached).and_then(|a| a.with("facing", dir))
                {
                    self.set_block(b[0], b[1], b[2], a.0);
                }
                if below == "grass_block" || below == "mycelium" || below == "podzol" {
                    self.set_block(t[0], t[1] - 1, t[2], st("dirt"));
                }
            }
            "torchflower_crop" => {
                if self.sky_or_block_light(up) < 9 {
                    return;
                }
                let f = self.growth_speed(b, n);
                if self.rng.gen_range(0..((25.0 / f) as i32 + 1)) == 0 {
                    if age(s) >= 1 {
                        self.set_block(b[0], b[1], b[2], st("torchflower"));
                    } else {
                        self.set_block(b[0], b[1], b[2], with(s, "age", 1));
                    }
                }
            }
            // kelp tops grow into a water source above: 14 % per random tick below age 25 (wiki rate; measured outcome)
            "kelp" => {
                let a = age(s);
                let above = BlockState(self.world.get_block(up[0], up[1], up[2]));
                if a < 25
                    && above.name() == "water"
                    && above.get("level") == Some("0")
                    && self.rng.gen_range(0..100) < 14
                {
                    self.set_block(b[0], b[1], b[2], st("kelp_plant"));
                    self.set_block(up[0], up[1], up[2], with(s, "age", a + 1));
                }
            }
            "sweet_berry_bush" => {
                let a = age(s);
                if a < 3 && self.rng.gen_range(0..5) == 0 && self.sky_or_block_light(up) >= 9 {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                }
            }
            "cocoa" => {
                let a = age(s);
                if a < 2 && self.rng.gen_range(0..5) == 0 {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                }
            }
            // melting beside light (block light only; measured: ice -> water, a snow layer -> air next to glowstone)
            "ice" => {
                let (_, bl) = self.world.light(b[0], b[1], b[2]);
                let opacity = props::props(s).opacity as i32;
                if bl as i32 > 11 - opacity {
                    // (the Nether's "melts to air" rule is not handled)
                    self.set_block(b[0], b[1], b[2], st("water"));
                }
            }
            "snow" => {
                let (_, bl) = self.world.light(b[0], b[1], b[2]);
                if bl > 11 {
                    self.set_block(b[0], b[1], b[2], 0);
                }
            }
            "nether_wart" => {
                let a = age(s);
                if a < 3 && self.rng.gen_range(0..10) == 0 {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                }
            }
            "grass_block" | "mycelium" => {
                let above = self.world.get_block(up[0], up[1], up[2]);
                if (props::props(above).opacity >= 15)
                    || self.sky_or_block_light(up) < 4 && props::props(above).blocks_motion()
                {
                    self.set_block(b[0], b[1], b[2], st("dirt"));
                    return;
                }
                if self.sky_or_block_light(up) < 9 {
                    return;
                }
                for _ in 0..4 {
                    let t = [
                        b[0] + self.rng.gen_range(-1..=1),
                        b[1] + self.rng.gen_range(-3..=1),
                        b[2] + self.rng.gen_range(-1..=1),
                    ];
                    if name(self.world.get_block(t[0], t[1], t[2])) != "dirt" {
                        continue;
                    }
                    let ta = self.world.get_block(t[0], t[1] + 1, t[2]);
                    if (props::props(ta).opacity >= 15)
                        || self.sky_or_block_light([t[0], t[1] + 1, t[2]]) < 4
                    {
                        continue;
                    }
                    self.set_block(t[0], t[1], t[2], st(n));
                }
            }
            "farmland" => {
                let wet = (-4..=4).any(|dx| {
                    (0..=1).any(|dy| {
                        (-4..=4).any(|dz| {
                            matches!(
                                name(self.world.get_block(b[0] + dx, b[1] + dy, b[2] + dz)),
                                "water"
                            )
                        })
                    })
                });
                let m: i32 = BlockState(s)
                    .get("moisture")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                if wet {
                    if m < 7 {
                        self.set_block(b[0], b[1], b[2], with(s, "moisture", 7));
                    }
                } else if m > 0 {
                    self.set_block(b[0], b[1], b[2], with(s, "moisture", m - 1));
                } else if !matches!(
                    name(self.world.get_block(up[0], up[1], up[2])),
                    "wheat"
                        | "carrots"
                        | "potatoes"
                        | "beetroots"
                        | "melon_stem"
                        | "pumpkin_stem"
                        | "attached_melon_stem"
                        | "attached_pumpkin_stem"
                        | "torchflower_crop"
                        | "pitcher_crop"
                ) {
                    self.set_block(b[0], b[1], b[2], st("dirt"));
                }
            }
            "sugar_cane" | "cactus" => {
                if self.world.get_block(up[0], up[1], up[2]) != 0 {
                    return;
                }
                let mut h = 1;
                while name(self.world.get_block(b[0], b[1] - h, b[2])) == n {
                    h += 1;
                }
                if h >= 3 {
                    return;
                }
                let a = age(s);
                if a >= 15 {
                    self.set_block(up[0], up[1], up[2], st(n));
                    self.set_block(b[0], b[1], b[2], with(s, "age", 0));
                } else {
                    self.set_block(b[0], b[1], b[2], with(s, "age", a + 1));
                }
            }
            _ if n.ends_with("_leaves") => {
                let st_ = BlockState(s);
                if st_.get("persistent") == Some("false") && st_.get("distance") == Some("7") {
                    let drops = self.data.block_drops(s, None, false, 0, &mut self.rng);
                    self.set_block(b[0], b[1], b[2], 0);
                    self.drop_at_block(b, drops);
                }
            }
            _ if n.ends_with("_sapling") => {
                if self.sky_or_block_light(up) < 9 || self.rng.gen_range(0..7) != 0 {
                    return;
                }
                let stage: i32 = BlockState(s)
                    .get("stage")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                if stage == 0 {
                    self.set_block(b[0], b[1], b[2], with(s, "stage", 1));
                } else {
                    match n {
                        "oak_sapling" => self.grow_oak(b),
                        "birch_sapling" => self.grow_blob_tree(b, "birch", 5),
                        "spruce_sapling" => self.grow_spruce(b),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Crop growth factor from the farmland around and under the crop (vanilla-like: moist farmland
    /// under it counts 3, dry 1, neighbours a quarter of that; same crops on both axes or a
    /// diagonal halve it).
    fn growth_speed(&self, b: [i32; 3], crop: &str) -> f32 {
        let mut f = 1.0f32;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let s = self.world.get_block(b[0] + dx, b[1] - 1, b[2] + dz);
                let mut g = if name(s) == "farmland" {
                    if BlockState(s)
                        .get("moisture")
                        .and_then(|m| m.parse::<i32>().ok())
                        .unwrap_or(0)
                        > 0
                    {
                        3.0
                    } else {
                        1.0
                    }
                } else {
                    0.0
                };
                if dx != 0 || dz != 0 {
                    g /= 4.0;
                }
                f += g;
            }
        }
        let is = |dx: i32, dz: i32| name(self.world.get_block(b[0] + dx, b[1], b[2] + dz)) == crop;
        let row_x = is(-1, 0) || is(1, 0);
        let row_z = is(0, -1) || is(0, 1);
        if (row_x && row_z) || is(-1, -1) || is(1, -1) || is(1, 1) || is(-1, 1) {
            f /= 2.0;
        }
        f
    }

    /// A small oak: trunk 4-6 high, blob of leaves around the top (needs room above).
    pub(super) fn grow_oak(&mut self, b: [i32; 3]) {
        self.grow_blob_tree(b, "oak", 4);
    }

    /// Spruce from a sapling (approximation, not compared block for block): 6-9 logs, a cone of leaves with radii
    /// 0 / 1 / 2 / 1 / 2 ... from the top down, corners left out, the bottom 2 trunk blocks bare.
    pub(super) fn grow_spruce(&mut self, b: [i32; 3]) {
        let h: i32 = 6 + self.rng.gen_range(0..4);
        for y in 1..=h + 1 {
            let s = self.world.get_block(b[0], b[1] + y, b[2]);
            if s != 0 && !name(s).ends_with("_leaves") {
                return;
            }
        }
        let log = st("spruce_log");
        let leaves = BlockState::from_name("spruce_leaves")
            .and_then(|s| s.with("distance", "1"))
            .map(|s| s.0)
            .unwrap_or(0);
        let pattern: [i32; 8] = [0, 1, 2, 1, 2, 1, 2, 1];
        for (i, dy) in (2..=h).rev().enumerate() {
            let r = pattern[i.min(pattern.len() - 1)];
            for dx in -r..=r {
                for dz in -r..=r {
                    if r > 0 && dx.abs() == r && dz.abs() == r {
                        continue;
                    }
                    let p = [b[0] + dx, b[1] + dy, b[2] + dz];
                    if self.world.get_block(p[0], p[1], p[2]) == 0 {
                        self.set_block(p[0], p[1], p[2], leaves);
                    }
                }
            }
        }
        for y in 0..h {
            self.set_block(b[0], b[1] + y, b[2], log);
        }
        let below = [b[0], b[1] - 1, b[2]];
        if name(self.world.get_block(below[0], below[1], below[2])) == "grass_block" {
            self.set_block(below[0], below[1], below[2], st("dirt"));
        }
    }

    /// Straight trunk of `min_h`..`min_h`+2 logs with the oak/birch blob canopy.
    pub(super) fn grow_blob_tree(&mut self, b: [i32; 3], wood: &str, min_h: i32) {
        let h: i32 = min_h + self.rng.gen_range(0..3);
        for y in 1..=h + 1 {
            let s = self.world.get_block(b[0], b[1] + y, b[2]);
            if s != 0 && !name(s).ends_with("_leaves") {
                return;
            }
        }
        let (log, leaves) = (
            st(&format!("{wood}_log")),
            BlockState::from_name(&format!("{wood}_leaves"))
                .and_then(|s| s.with("distance", "1"))
                .map(|s| s.0)
                .unwrap_or(0),
        );
        for dy in h - 3..=h {
            let r: i32 = if dy >= h - 1 { 1 } else { 2 };
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs() == r && dz.abs() == r && (dy == h || self.rng.gen_range(0..2) == 0)
                    {
                        continue;
                    }
                    let p = [b[0] + dx, b[1] + dy, b[2] + dz];
                    if self.world.get_block(p[0], p[1], p[2]) == 0 {
                        self.set_block(p[0], p[1], p[2], leaves);
                    }
                }
            }
        }
        for y in 0..h {
            self.set_block(b[0], b[1] + y, b[2], log);
        }
        let below = [b[0], b[1] - 1, b[2]];
        if matches!(
            name(self.world.get_block(below[0], below[1], below[2])),
            "grass_block"
        ) {
            self.set_block(below[0], below[1], below[2], st("dirt"));
        }
    }
}
