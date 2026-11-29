//! Firework rockets used on a block (measured on vanilla 26.2 over the wire, scenario firework_rocket, 2026-11-29):
//! * use_item_on with a firework_rocket: a `firework_rocket` entity at the clicked point + 0.15 along the face
//!   normal (top face: y + 0.15), add_entity data = the user's entity id, item metadata 8; velocity
//!   (gauss x 0.001, 0.05, gauss x 0.001); the rocket is used up outside creative; sound
//!   entity.firework_rocket.launch, category 8 (ambient), volume 3, pitch 1.
//! * each tick: horizontal velocity x 1.15, vertical + 0.04, then the move (a rocket rises 9.4 blocks in 20 ticks,
//!   20.1 in 30, 34.8 in 40 — positions are synced every 10 ticks); lifetime 10 x (flight_duration + 1) +
//!   rand(6) + rand(7) ticks (flight 1: 20-30, 2: 35-39, 3: 41-49 seen); hitting a block explodes it at once.
//! * explosion: entity_event 17, then removed; with stars, living entities within 5 blocks take
//!   (5 + 2 x stars) x sqrt((5 - d) / 5) "fireworks" damage (a cow 2.0 blocks from a one-star rocket: 10 -> 4.59).
//!   The line-of-sight check uses the explosion exposure rays (approximation). Used in the air without an elytra:
//!   nothing happens (elytra boosting is not implemented).
use super::health::DamageSource;
use super::mob::move_box;
use super::proj::{PKind, Proj};
use super::{Game, Stack};
use basalt_protocol::{ids::play::clientbound as cb, Writer};
use rand::Rng;

impl Game {
    /// use_item_on with a firework rocket: launch it from the clicked face.
    pub(super) fn use_firework(&mut self, eid: i32, b: [i32; 3], face: usize, cursor: [f32; 3]) {
        let Some(p) = self.players.get_mut(&eid) else {
            return;
        };
        let slot = 36 + p.held;
        let s = p.inv[slot];
        if s.count <= 0 {
            return;
        }
        if p.gamemode != 1 {
            p.inv[slot].count -= 1;
            if p.inv[slot].count <= 0 {
                p.inv[slot] = Stack::default();
            }
            Self::send_window(p);
        }
        let n = [
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
        ][face.min(5)];
        let pos = [
            b[0] as f64 + cursor[0] as f64 + n[0] * 0.15,
            b[1] as f64 + cursor[1] as f64 + n[1] * 0.15,
            b[2] as f64 + cursor[2] as f64 + n[2] * 0.15,
        ];
        let gx: f64 = self.rng.sample(super::arrow::rand_distr_normal());
        let gz: f64 = self.rng.sample(super::arrow::rand_distr_normal());
        let vel = [gx * 0.001, 0.05, gz * 0.001];
        // ench.flight = flight_duration + 1 (0: no fireworks component, the default flight 1)
        let flight = if s.ench.flight == 0 {
            1
        } else {
            s.ench.flight as u32 - 1
        };
        let life = 10 * (flight + 1) + self.rng.gen_range(0..6) + self.rng.gen_range(0..7);
        let peid = self
            .sh
            .next_eid
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut item = s;
        item.count = 1;
        let mut pr = Proj::new_cloud(peid, pos, eid, item);
        pr.kind = PKind::Firework;
        pr.vel = vel;
        pr.sent_vel = vel;
        pr.life = life;
        self.projs.insert(peid, pr);
        self.sync_viewers_for(peid);
        self.play_sound("entity.firework_rocket.launch", 8, pos, 3.0, 1.0);
    }

    pub(super) fn tick_firework(&mut self, mut a: Proj) {
        let id = a.eid;
        a.age += 1;
        a.vel[0] *= 1.15;
        a.vel[2] *= 1.15;
        a.vel[1] += 0.04;
        let m = move_box(&self.world, a.pos, 0.25, 0.25, a.vel, 0.0, false);
        for k in 0..3 {
            a.pos[k] += m.moved[k];
        }
        let hit = m.h_collision || m.v_collision;
        if hit || a.age > a.life || a.pos[1] > 2048.0 {
            self.firework_explode(a);
            return;
        }
        if a.age.is_multiple_of(10) {
            let (yaw, pitch) = a.rot();
            let mut w = Writer::with_id(cb::ENTITY_POSITION_SYNC);
            w.varint(id)
                .f64(a.pos[0])
                .f64(a.pos[1])
                .f64(a.pos[2])
                .f64(a.vel[0])
                .f64(a.vel[1])
                .f64(a.vel[2])
                .f32(yaw)
                .f32(pitch)
                .bool(false);
            self.send_to_viewers(id, &w);
            a.sent_vel = a.vel;
        }
        self.projs.insert(id, a);
    }

    fn firework_explode(&mut self, a: Proj) {
        let id = a.eid;
        let mut w = Writer::with_id(cb::ENTITY_EVENT);
        w.i32(id).u8(17);
        self.send_to_viewers(id, &w);
        self.untrack(id);
        let stars = a.item.ench.stars as f32;
        if stars <= 0.0 {
            return;
        }
        let base = 5.0 + 2.0 * stars;
        let c = a.pos;
        let owner = a.owner;
        let owner_name = self.players.get(&owner).map(|p| p.name.clone());
        let dist = |p: [f64; 3]| {
            ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)).sqrt()
        };
        let mobs: Vec<(i32, f64, [f64; 6], [f64; 2])> = self
            .mobs
            .values()
            .filter(|m| m.alive())
            .map(|m| {
                let h = ((m.pos[0] - c[0]).powi(2) + (m.pos[2] - c[2]).powi(2))
                    .sqrt()
                    .max(1e-6);
                (
                    m.eid,
                    dist(m.pos),
                    m.aabb(),
                    [(c[0] - m.pos[0]) / h, (c[2] - m.pos[2]) / h],
                )
            })
            .filter(|m| m.1 <= 5.0)
            .collect();
        for (meid, d, bb, toward) in mobs {
            if self.exposure(c, bb) <= 0.0 {
                continue;
            }
            let dmg = base * ((5.0 - d) / 5.0).sqrt() as f32;
            self.damage_mob(meid, dmg, "fireworks", Some(owner), Some(id), Some(toward));
        }
        let players: Vec<(i32, f64, [f64; 6])> = self
            .players
            .values()
            .filter(|p| !p.dead && p.gamemode != 1 && p.gamemode != 3)
            .map(|p| {
                (
                    p.eid,
                    dist(p.pos),
                    [
                        p.pos[0] - 0.3,
                        p.pos[1],
                        p.pos[2] - 0.3,
                        p.pos[0] + 0.3,
                        p.pos[1] + 1.8,
                        p.pos[2] + 0.3,
                    ],
                )
            })
            .filter(|p| p.1 <= 5.0)
            .collect();
        for (peid, d, bb) in players {
            if self.exposure(c, bb) <= 0.0 {
                continue;
            }
            let dmg = base * ((5.0 - d) / 5.0).sqrt() as f32;
            let src = DamageSource {
                cause: Some(owner),
                direct: Some(id),
                killer: owner_name.clone(),
                hurt_yaw: None,
            };
            self.hurt_by(peid, dmg, "fireworks", src);
        }
    }
}
