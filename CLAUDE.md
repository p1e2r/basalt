# Basalt — handoff notes for Claude Code

Clean-room Rust reimplementation of Minecraft Java 26.2 (protocol 776). MIT licensed.
Never translate decompiled Mojang code; match behaviour by observing a real server/client
(over the wire, or through the test-only oracle mod's data dumps).

**What may be committed:** never commit Mojang code, assets (textures, models, sounds, lang), jars, or
bulk generated data (./data, ./vanilla incl. vanilla/oracle dumps and caches are gitignored). Small
measured constants — values observed from vanilla behaviour, e.g. a 16-entry colour table or a handful
of light levels — ARE allowed, each with a comment saying where/how it was measured (tool, date).

Read NOTES.md for verified packet formats.

## Status (updated 2026-11-29, daily cloud run)
- Done & working: crates/nbt, crates/data (tables generated from ./data at build time),
  crates/protocol (framing, compression, varints, NBT, text), crates/probe (joins a server and
  dumps packets; `basalt-probe proxy LISTEN TARGET DUMPDIR` logs both directions).
- crates/client: **milestone 1 done.** Joins vanilla 26.2 on 25566, renders chunks (meshing
  workers, frustum culling, fog, sky, HUD), walks with vanilla-accepted physics, chat,
  creative/survival break, place, hotbar. Textures come from vanilla/client.jar (`--jar`).
  Headless test mode: `basalt-client --screenshot out.png --wait 10 [--cmd 'tp @s 0 100 0']
  [--chat msg] [--look yaw,pitch] [--walk secs] [--click l|r]`; env BASALT_NOFOG / BASALT_NOCULL
  / BASALT_DIAG for debugging.
- crates/world: **done.** Paletted containers, chunk network encode, heightmaps, sky/block light
  (BFS, incremental, matches vanilla's stored light exactly on real chunks), Anvil region
  read/write (vanilla 26.2 worlds keep regions in world/dimensions/minecraft/overworld/region).
  Block light/opacity props are an approximate table (props.rs).
- crates/server: **milestone 2 done.** `basalt-server [--port 25565] [--world DIR | --memory]
  [--gamemode creative] [--view N] [--compression N]`. Status ping, offline login, configuration
  (29 synced registries + 15 tag registries built from ./data), join sequence, chunk streaming
  with batch acks, movement, break/place (orientation for logs/stairs/slabs/doors/torches…),
  chat, commands (/gamemode /tp /give /time /say /list /spawn /save), tab list, player
  entities, keepalive, world + player persistence. Flat generator until worldgen is wired in.
  Verified: real 26.2 client joins, renders, sees a second (basalt-client) player, chat,
  placed blocks; restart keeps blocks/inventory/position. `tools/server-smoke.sh` runs the
  two-client smoke test. Generation runs on a worker pool (gen.rs); `--flat` for superflat.
- crates/worldgen structures (M3c, crates/worldgen/src/structure/, rules in NOTES.md "Overworld structures"): all
  overworld random_spread sets (spacing/salt/spread, frequency reduction, exclusion zones, weighted tries, biome check
  points) -> start positions = vanilla for every placed type in 9 sites (64x64 chunks at seeds 12345/42/1 + one site per
  village biome/outpost); jigsaw assembly (villages x5, outposts, trail ruins, trial chambers incl. pool aliases, ancient
  cities) piece-for-piece = vanilla (10k+ pieces); templates read at runtime from vanilla/server.jar ($BASALT_STRUCTURES),
  processors (rule/block_rot/protected_blocks; capped skipped), gravity for terrain_matching, waterlogging, feature pool
  elements; shipwrecks, ruined portals (all 7), cold ocean ruins, igloos (9/9 piece-exact), swamp huts (measured layout)
  placed. Terrain adaptation (structure/adapt.rs, 2026-11-24): beard_thin / beard_box fitted empirically from vanilla worlds
  generated with and without structures (NOTES.md "Terrain adaptation"). `/locate structure <id|#tag>` in the server =
  vanilla (m3_locate_structure, 13 ids + tag). Block-exact inside vanilla piece boxes: trial chambers 99.5-99.8 %,
  villages 98.95-99.75 % (was 90-97.5), outposts 99.7 % (was 90.5), ancient cities 96.6 % (was 13.5; rest is sculk),
  igloos 95.7-100 %, swamp huts 97.7-100 %, desert pyramids 98.4-99.9 % (3/9 vanilla boxes sit 1-2 lower: 72-82 %),
  jungle temples 86-98 % (mossy draw order fitted), mineshafts 88.5-90.1 % (piece generator fitted: 65/65 vanilla
  mineshafts, 8274 pieces exact; per-block randoms statistical; mesa y not fitted), ruined portals 67-94 %, shipwrecks 74-90 %, cold ocean ruins ~89.5 %,
  strongholds (concentric rings 123/128 + 122/128 exact vs /locate, rest 1 chunk off; pieces fitted: 48/48 strongholds,
  7750 pieces exact; measured layouts + fitted shell brick draws: 77-82 %), ocean monuments (start 40/40, measured building
  layout 92.5 % in-sample / 88.9 % elsewhere; rooms not fitted). Woodland mansions not generated. Parity: `tools/structure-parity.sh` (harness
  worldgen_structures; vanilla worlds via tools/structure-world.sh in vanilla/structures/), `examples/structures`.
- crates/worldgen: **terrain + most decoration done** (M3b: exact 5x5 neighbour decoration,
  trees/huge mushrooms/vegetation, lakes, springs, geodes, monster rooms; seed 12345 r3: biomes
  100%, exact 99.0-99.6%, all non-structure blocks 99.2-99.6%; ~75-105 ms/chunk). Remaining:
  lush caves, dark-oak drift, jungle/mangrove/cherry trees, corals, dripstone, sculk, glow lichen.
  Earlier summary: Noise router/density functions, aquifers,
  ore veins, multi-noise biomes, surface rules, cave/canyon carvers, ores + disks + freeze.
  vs vanilla seed 12345 (15x15 chunks at two sites): biomes 100.000%, shape 99.6-99.7%, exact
  terrain blocks 99.3-99.45%. Missing: trees/vegetation, lakes, springs, geodes, monster rooms,
  structures, nether/end. Compare: `cargo run -p basalt-worldgen --release --example compare --
  vanilla/srv/world/dimensions/minecraft/overworld/region <cx> <cz> <radius>`.
  Build the server with --release (worldgen ~40 ms/chunk in release).

- crates/check + tools/check-all.sh: **test harness (M18a).** `basalt-check` is a GPU-free protocol
  bot (login/config/play, chunk + entity + inventory + chat tracking, vanilla-like physics, dig/place/
  click/eat/drop/attack) running ~50 scenarios (M1 M2 M3 M4 M5 Env Items) against fresh Basalt servers
  (`--debug` enables `/basalt:state|block|items` JSON queries) and/or the vanilla server on 25566
  (queries via `data get entity` / `execute if`), with differential comparison (`--diff`).
  `tools/check-all.sh [--quick] [--no-vanilla] [--real-client] [--ci]` = build, `cargo test --workspace`,
  worldgen parity vs vanilla worlds generated by the server jar under vanilla/parity/<seed> (cached),
  scenarios + differential, optional real-client smoke; prints a table, writes target/check/results.json.
  Single scenarios: `target/release/basalt-check --filter m4_fall,Env [--vanilla 127.0.0.1:25566 | --diff]`;
  `--list`; `--probe ADDR name cmd...` for poking a server by hand. CI: .github/workflows/check.yml.
  Vanilla-measured behaviour learned by the harness is in NOTES.md ("Test harness findings").

- Client oracle (M7/M14 parity, stage 1 = block meshing): tools/oracle-mod is a TEST-ONLY Fabric
  client mod (never shipped, not built by cargo/CI; `tools/oracle-mod/build.sh`, `launch.py`) that
  runs the installed vanilla 26.2 client and dumps its own outputs (schema: tools/oracle-mod/SCHEMA.md;
  dumps stay in vanilla/oracle, gitignored). `basalt-check client-mesh [--seed S --n N]` generates
  scenes, runs the oracle + `basalt-client --mesh-dump`, diffs quads by geometry. Seed 1 / n 20000:
  84,726 scenes, 1,231,508 vanilla quads; mismatching quads 1,402,649 -> 623,922 -> 32,849 (2.7 %) after the
  fluid renderer (heights, flow uv, overlay, culling, light), inset-face smooth light, model offsets,
  position-seeded weighted variants and the element rotation sign fixes (rules in NOTES.md). Remaining, each
  class < 1 % of quads: light 10.6k (sculk sensor tendrils, dried ghast, chorus flower, vault), ambient
  occlusion on inset faces 7.9k (~10 % of vertices: a diagonal cell sometimes counts differently), uv 6.8k
  (sculk vein, resin clump, glow lichen, fences/uvlock with x rotation), culling ~3.3k (sculk sensors,
  trapdoors/doors, dried ghast), shade 0.9k, lever/tripwire hook/hanging sign geometry 0.5k, bamboo variants.

### Hand-off (2026-11-24 wrap-up — the user took the laptop away; back Wed 25 Nov 8 pm WIB)
Play-test bugs the user reported on 24 Nov and where they stand:
| Bug | State |
|---|---|
| Font: buttons read "Si ngl epl ayer" | fixed (11b527b): UI atlas overflowed before the ascii font page; scenario font_widths |
| Grass flicker | fixed (ffc14f8): missing mipmaps (shimmer), diagnosed from motion recordings of both clients (`client-visual --motion`); 4 mip levels, coverage-preserving alpha. @invariant (545068a) covers coplanar overlays. Ask the user to confirm in play |
| Dropped items teleport | fixed (bfe958a): client simulates items/orbs between server syncs; scenario item_drop_smooth |
| No pickup animation | fixed (dc5b9de): flying item + hotbar pop + sound; scenario pickup_anim. Pop size/timing are estimates, not oracle-compared |
| Pickup slot order | fixed + verified (dc5b9de, 13f7446): fuzz_pickup 750 cases = vanilla |
| Chat history / keys | fixed (81a4dc2): history, Tab, PageUp/Down, Home/End, Shift selection, Ctrl/Cmd A/C/X/V; scenario chat_keys |
| Water physics | movement fixed (c4a3f9a, harness client-water 4/4 = real client); splash/bubbles/sounds, lava, currents, Depth Strider, Dolphin's Grace, swim pose: agent branch worktree-agent-ae0d6e8c9e8320a65 (see below) |
| Landing sounds | fixed (9dc6124): server sends onlookers small/big_fall + block fall + hurt (= vanilla, m4_fall_damage); client plays them locally + dust (dust amount not measured) |
| Animals end up in water | fixed (merge 5ada958): water-avoiding stroll, float back to land, spawn rules; m5_animals_avoid_water / m5_animal_float / m5_chicken_fall |
| Double-block breaking + support | fixed (merge fe6053e): both halves, drops from the lower half, support pops, /setblock+/fill destroy drops; m4_double_block_break / m4_support_break |
| Throwables (eggs etc.) + tool actions | in progress: agent branch worktree-agent-a68d4f6072bc2774f (see below) |
| Scoreboard sidebar / boss bars | done (75989f4) |

Half-done work (unmerged branches, pushed to origin):
- worktree-agent-a68d4f6072bc2774f (7b1026f) — throwables/use_item. Server done + = vanilla (scenarios throw_basics,
  throw_eggs, throw_pearl, throw_xp_bottle, throw_hit_mob, throw_splash, throw_lingering, bow_shoot, trident_throw,
  wind_charge: --diff pass): snowball, egg (1/8 baby, 1/32 four), ender pearl (5 dmg, 20-tick cooldown), xp bottle,
  splash potions (46-potion table measured), lingering clouds, wind charge, bow, trident. Client partial (thrown-item
  sprites, flight prediction, break particles, use/release sent) with NO client scenario and the use_item-after-block-use
  rule unmeasured. pr_ready not run on the branch. Todo: crossbow, trident enchants, endermites, egg variants, tipped/
  spectral arrows, bow enchants, buckets, flint and steel, bonemeal, shears, hoe/shovel/axe, fishing rod.
- worktree-agent-ae0d6e8c9e8320a65 (3b8e7f8) — water effects fitted to the real client (oracle FxParticle/FxSound hooks):
  splash sound 0.2 x |dy| (high_speed above 0.25), 13 bubbles + 13 drops, underwater enter/exit (within 2 ticks),
  sprint-swim starts/ends 3 ticks after the eyes go under/out; client-water now 12 cases (movement 12/12, effects 11/12:
  fall_3 particle-speed tolerance loosened, not re-run); client scenario water_splash. WIP, never run: lava, current,
  swim_fwd, wade, Dolphin's Grace, Depth Strider cases in water.rs — the client still needs mob-effect tracking
  (UPDATE_MOB_EFFECT), boots enchants, lava + current physics; swim pose not recorded (no oracle hook). Server doesn't
  yet send onlookers entity.player.splash (cat 7, vol 0.2 x speed). pr_ready not run on the branch.
- worktree-agent-a8aab1358eb6aafd2 — WIP m8_portal_place measurement scenario for vanilla's exit-portal build rule (no fix yet).

Next steps for a fresh session, in order (updated 2026-11-28 by the daily cloud run):
0. Shared-vanilla flakes: m5_undead_sun fixed (clears the weather first, 2026-11-26); m5_chicken_fall passes alone. Still
   seen under load: throw_pearl pearl_dz (Basalt 11.7-12.9 vs vanilla 12.8-13.0, tol 0.2 — noisy on both sides),
   items_tracking pos_packets_60t, m4_double_block_break (vanilla chickens lay eggs into the cells). Re-run alone before believing.
   2026-11-28: m8_portal_travel's VANILLA run failed "arena chunks did not load" for bot c911m8portaltra. Likely cause: the
   long-running vanilla server saved that bot in the Nether after an interrupted run; Ctx::arena now returns a bot found in
   another dimension to the overworld first (2026-11-29, untested against that state — the fresh server passed). Its
   travel_ticks_le_110 metric is wall-clock and flakes under load (vanilla 147 ticks once). Arena origins follow the spec
   index: append new scenarios at the END of the list in scenarios/mod.rs.
1. (done 2026-11-24 cloud session) agent branches merged.
2. use_item: DONE for hoe/shovel/axe/shears/honeycomb/bone meal (tool_actions), buckets (tool_buckets), crossbow, fishing rod
   (2026-11-26); bow Power/Punch/Flame/Infinity, spectral + tipped arrows, crossbow Quick Charge/Multishot/Piercing, trident
   Loyalty, milk/potion/honey drinking (2026-11-27: bow_enchants, crossbow_enchants, trident_loyalty, drink); firework
   rockets from blocks, endermites from pearls, egg variants, bone meal on berries/cocoa/flowers/petals/kelp/moss/all saplings,
   berry picking (2026-11-29: firework_rocket, endermite_pearls, throw_egg_variants, tool_actions bm_*). Remaining: trident
   Riptide/Channeling (needs lightning), elytra + rocket boosting, crossbow rockets, fishing hooks on entities + Luck of the
   Sea, fish buckets (no fish mobs), huge mushrooms from bone meal, 2x2/branching sapling trees (jungle, dark oak, acacia,
   cherry, mangrove), tipped arrows kept in loaded crossbows (charged_projectiles stores only the item id).
3. Water effects (client): splash/bubbles/sounds, lava, currents, Depth Strider, Dolphin's Grace, swim pose — needs the real
   client + oracle (extend `basalt-check client-water`); server: onlooker entity.player.splash not sent yet.
4. Ask the user to play-test the fixes above (grass, pickups, chat, water, landing) in the real game — and now flowing water/lava.
5. Remaining plan: M8 End follow-ups (ender dragon fight = M12: dragon entity/AI, active exit portal, gateways, crystal beams +
   healing, crystal respawn; eye of ender flight to strongholds (needs a non-flat Basalt scenario world), endermen,
   end cities + shulkers, chorus fruit teleport, arrows hitting crystals, primed TNT entity), the Nether exit-portal build rule,
   M6 fluids follow-ups (mobs/items pushed by flowing water beyond the item fit, the source-start item drift case, lava fire
   spread, block_ticks), other scheduled block ticks, M9 redstone (left for a Fable session), M3c woodland mansions, M11-M14.
6. Disk: keep ~/Downloads/rustcraft under 20 GB with `cargo xtask clean-disk`; enable the shared worktree build folder (.claude/worktrees/.cargo/config.toml.off -> config.toml) only when no agent is running.

- Throwables (2026-11-24): use_item for snowball, egg, ender pearl, xp bottle, splash/lingering potions (+ area effect cloud), wind charge, player bow, trident throw/pickup done and diffed vs vanilla (scenarios throw_*, bow_shoot, trident_throw, wind_charge). basalt-client: item-sprite billboards, own flight prediction, break/splash particles, sends use_item for throwables (PARTIAL: client scenario not written, untested in a real window, trident drawn as a sprite). Remaining: crossbow, trident Loyalty/Riptide/Channeling, endermite from pearls, egg chicken variants (blue/brown egg), wind charge damage on entity hit, tipped/spectral arrows, bow Infinity/Power, potion effects on mobs, buckets, flint and steel, bonemeal, shears, hoe/shovel/axe, fishing rod, client scenario for projectiles.
- Water (M7, 2026-11-24): basalt-client plays splash/underwater sounds + bubble/splash particles like the real client (basalt-check client-water now also diffs local fx; 12 cases pass; scenario water_splash). PARTIAL: client-water cases for lava, flowing-water current, swim_fwd, wade, Dolphin's Grace and Depth Strider are written (crates/check/src/client/water.rs) but never run; basalt-client has no handling for them yet (needs mob-effect tracking, boots enchant, lava/current physics); server onlooker splash not sent. See NOTES.md.

### Cloud session (2026-11-24, from 10:30 WIB — the user switched work to the cloud while travelling)
- Environment: claude.ai cloud container, 2 cores / 8 GB, no GPU (Xvfb + Mesa llvmpipe/lavapipe for the real client and basalt-client),
  checkout /home/claude/basalt, vanilla/ -> /home/claude/vanilla (server.jar, client.jar, srv/). Vanilla test server: vanilla/srv/run.sh
  (console.fifo + server.log, port 25566). Structure-parity world generation needs ~3 GB per world and is very slow on 2 cores: skip it
  unless worldgen/structure code changed.
- Merged + pushed: worktree-agent-a68d4f6072bc2774f (throwables) and worktree-agent-ae0d6e8c9e8320a65 (water effects).
  Gate on the merged tree: cargo test --workspace green; clippy: no new lints from the merges (7 toolchain-version lints in older
  files differ from the Mac baseline); scenarios --diff vs vanilla: 269/280 (the failures are vanilla-side, e.g. m6_break_contents,
  m6_random_ticks — shared-world interference); basalt-only 99/100 with m8_portal_travel flaky under --jobs 2 (passes 3/3 alone).

### Daily cloud runs (scheduled, owner away until Mon 30 Nov)
- Fresh container each day: checkout /home/claude/basalt, `apt-get install -y openjdk-25-jre-headless` +
  `update-alternatives --set java /usr/lib/jvm/java-25-openjdk-amd64/bin/java`, `cargo xtask extract-data` (~1 min).
- vanilla/srv: server.properties (eula, online-mode=false, network-compression-threshold=-1, level-seed=12345,
  server-port=25566, spawn-protection=0) + run.sh that keeps a writer on console.fifo (`sleep infinity > console.fifo &`,
  then `exec java -Xmx2G -jar ../server.jar nogui < console.fifo > server.log`). Start it with
  `setsid nohup vanilla/srv/run.sh &` — without setsid the tool's shell exit kills the fifo writer and the server stops on EOF.

### Task list
- [x] M1 client builds, joins vanilla, renders chunks
- [x] M2 crates/world: sections/paletted containers, light, Anvil region read/write
- [x] M2 crates/server: login/config/play, chunk streaming, movement, break/place, chat, multiplayer
- [x] M2 verify with real 26.2 client (tools/run-vanilla-client.py) + basalt-client
- [x] M3a worldgen terrain/biomes/surface/carvers/ores vs vanilla seed 12345, wired into server
- [x] M3b features: trees + vegetation, lakes, springs, geodes, monster rooms; exact neighbour mode
      — done: tools/check-all.sh green 2026-11-23 (M3 4/4, parity seeds 12345/42/1)
- [~] M3c structures (overworld) — placement + jigsaw + template structures done, see crates/worldgen status;
      done 2026-11-24: terrain adaptation (beard_thin/beard_box), igloos, swamp huts (south orientation unverified),
      desert pyramids + jungle temples (measured layouts, structure/temple.rs), mineshafts (structure/mineshaft.rs,
      pieces exact incl. mesa; NOTES.md "Mineshafts"; biome check at the moved room fixed the 4 extra seed-12345 starts);
      strongholds (structure/stronghold.rs: rings, pieces exact, measured layouts; /locate stronghold in
      m3_locate_structure), ocean monuments (structure/monument.rs: start exact, measured layout); multi-site vanilla
      worlds: tools/structure-sites.sh;
      todo: woodland mansions (start rule + pieces; NOTES.md "Woodland mansions"), monument rooms, stronghold inner
      brick order + library/portal draws, encapsulate/bury adaptation, desert sinking rule, mesa mineshaft y, mineshaft per-block random order,
      ancient-city sculk, ocean-ruin clusters, portal processors, chest loot + template entities
- [x] M4 survival gameplay — done, check-all M4 22/22 + Env 26/26 + Items 2/2 (2026-11-23) (crates/game rules; server game/{items,inv,health}.rs):
      hardness/tool dig times (server validates), loot-table drops as item entities + pickup/merge/
      despawn, Q-drop, all container_click modes, 2x2 + crafting table crafting, armor slots,
      health/hunger/saturation/regen/starve, fall damage, eating, death (drops inventory) + respawn.
      Tool durability (damage component, persisted). Environment (game/env.rs): air supply 300 +
      drowning (Respiration, Water Breathing, conduit power w/ frame detection, turtle helmet),
      powder-snow freezing (ticks_frozen 140, thaw 2/tick, leather immunity, entity-data synced),
      suffocation, lava, fire/burning, campfire, magma, cactus, berry bush, void. Status effects
      (/effect), enchantments on stacks (/enchant), /setblock /fill /kill. Armor reduction done in M5. Double blocks + support pops done (2026-11-24; breaking either half of a tall plant/door removes the other, dependants of a removed block pop with tool-less drops via dig / creative / /setblock / /fill / falling sand; /setblock + /fill destroy drop; scenarios m4_double_block_break + m4_support_break match vanilla; rules in NOTES.md "Double blocks and support pops"; pops from explosions/piston not wired yet). Tool actions done (2026-11-26, game/tools.rs + bucket.rs + fishing.rs + bow.rs crossbow: hoe/shovel/axe/shears/honeycomb/bone meal, buckets, crossbow, fishing rod; scenarios tool_actions, tool_buckets, crossbow, fishing = vanilla). Missing: death
      screen in basalt-client (auto-respawns), human-driven real-client inventory test.
- [x] M5 mobs — done, check-all M5 12/12 + Diff 34/34 vs vanilla (2026-11-23) (server game/{mob,ai,path,combat,arrow,explosion,spawn,track}.rs):
      zombie/skeleton/creeper/spider/cow/pig/sheep/chicken with vanilla-measured spawn packets +
      metadata (baby, sheep colour/sheared, creeper fuse, aggressive, burning, death pose); generic
      visibility tracking for mobs+arrows; AABB block collision, step-up, gravity, water buoyancy;
      A* pathfinding (unit-tested); goals: wander, look, panic, tempt, target (spiders only in the
      dark), melee, skeleton archery (arrows stick/hit), creeper swell + explosion (ray-march blocks,
      exposure damage, explosion-decay loot, measured explode packet); undead burn in daylight;
      natural spawning (dark monsters 24..128 blocks away, per-player cap 40; animals on chunk
      generation and rarely afterwards), despawn >128 / random >32; attack/interact packets
      (crit, cooldown, knockback, sword/tool wear), armor reduction + wear for all armor-affected
      damage (health.rs hurt_by), loot via entity tables (on-fire smelting, sheep colour), shearing,
      milking, flint-and-steel creepers; /summon <type> [x y z] [baby NoAI Color:N sheared ignited],
      /kill @e[type=..], /mobs [r] (debug). Mobs persist in <world>/entities.json. --no-spawning.
      XP orbs + /xp done (game/xporb.rs: mob kills by players and ores drop orbs that drift and are collected; vanilla XP model — level, float progress, gained-points counter; m5_xp_orbs + m5_xp_command match vanilla; client XP bar M7/xp_bar). Breeding done (game/breed.rs; m5_breeding matches vanilla: baby 3.3 s after feeding, 1-7 xp). Sheep eat grass (regrow wool; m5_sheep_eat_grass). Land animals avoid water (land-only wander targets, water path cost 8) and swim back to shore (float goal); m5_animals_avoid_water 0 % of samples in a lake vs vanilla 2.4 %, m5_animal_float, m5_chicken_fall match vanilla (2026-11-24). Missing: zombie reinforcements/drowned conversion,
      mob-vs-mob pushing, swimming AI beyond buoyancy, peaceful natural regen. /difficulty done (saved per world; mob/arrow/explosion damage scaling, starvation floor, peaceful removes + refuses monsters; m5_difficulty matches vanilla).
- [~] M6 world logic (weather done: /weather + cycle + rain/thunder levels, scenario m6_weather matches vanilla; containers done: chests (single/double/trapped), barrels, furnace/blast furnace/smoker as block entities (server game/container.rs; Anvil-persisted, windows + click modes + lid events + smelting + XP; scenarios m6_chest_*, m6_double_chest, m6_barrel, m6_break_contents, m6_furnace_*, m6_blast_smoker, m6_container_persistence all match vanilla; client screens M7/chest + M7/furnace; falling blocks done (server game/falling.rs: sand/gravel/powder/anvils as falling_block entities, columns, torch → item, powder hardens; m6_falling_blocks matches vanilla incl. 24-tick 10-block drop; client draws them, M7/falling_block); random ticks done (server game/randomtick.rs + /gamerule random_tick_speed: crops, grass spread/decay, leaf decay, sugar cane, cactus, farmland, oak saplings; m6_random_ticks matches vanilla outcomes); ender chests done (per-player EnderItems, scenario m6_ender_chest); fluids done (2026-11-26, game/fluid.rs: scheduled water/lava ticks, levels/falling/slope finding/infinite sources/draining, washing away, obsidian/cobblestone/stone; items drift in currents; scenarios m6_fluids + m6_item_drift = vanilla; 2026-11-27: waterlogged blocks spread with face occlusion, bubble columns (block states), basalt generator; rules + gaps in NOTES.md 'Fluids'); 2026-11-28: fluid ticks saved in chunks (vanilla fluid_ticks) + m6_fluid_ticks_persist, bubble columns push items/mobs (m6_bubble_push = vanilla); 2026-11-29: random ticks for stems (fruit), berries, cocoa, kelp, torchflower, birch/spruce saplings, ice/snow melt (m6_random_ticks_plants = vanilla); todo: chest/furnace models in the client, current push on mobs, other block ticks, 2x2/branching sapling trees, attached stems reverting)
- [~] M7 client parity (19/19 tools/client-scenarios.sh, 2026-11-23; asset grid 0 problems; input parity vs the real client:
      `basalt-check client-input` 0 divergences (oracle scripted-input channel, tools/oracle-mod Control.java, port 25789);
      done: held item + equip anim, item name above hotbar, break/dig particles, menus like vanilla (blurred world /
      panorama backdrops, title with splash, pause icons, options + all sub-pages, language switching, server list pings
      with MOTD/players/ping bars/favicons); todo: singleplayer (integrated basalt-server), check-all --client group,
      clouds, below-horizon void sky, sky tint, glint, unifont fallback (CJK etc.), toasts (recipe unlocks), advancements/stats screens)
- [~] M8 Nether/End, portals, structures — **End (2026-11-28)**: worldgen `Dimension::End` (end_islands density, End biome
      source, 8-block noise cells, spikes/cages/crystal tops, small islands, chorus plants, gateways, platform): parity
      `tools/parity.sh --end` (harness worldgen_end) 100.000 % biomes/shape/exact/features at 5 sites x seeds 12345, 42.
      Server END dimension (game/dim.rs, Layout::END), execute in, end portal frames + eyes + 3x3 portal, travel to the
      platform and back (credits / respawn command), exit podium (inactive), end crystals (game/crystal.rs); scenarios
      m8_end_execute_in / m8_end_portal / m8_end_podium / m8_end_crystals (= vanilla) + m8_end_persistence. Todo: dragon fight,
      endermen, end cities, eye of ender throws, gateways teleport. **Nether started (2026-11-23)**:
      worldgen `Generator::new_dim(seed, Dimension::Nether)` (legacy random source, nether biome preset, nether_cave
      carver, gen range 0..128 inside the 0..256 dimension, nether features in features/nether.rs). Parity
      (`tools/parity.sh --nether 12345 42`, harness `worldgen_nether`, worlds cached in vanilla/parity-nether/<seed>):
      biomes 100% at all 10 sites, shape 99.83-99.99, exact 99.81-99.98, features 99.31-99.97 (fungus forests drift,
      basalt deltas / soul sand valley features unverified). Server: one world/generator/players/entities per
      dimension (game/dim.rs, swapped in as "current"), login/respawn per dimension, nether saved in
      world/dimensions/minecraft/the_nether/region, `execute in <dim> run <cmd>`, portals (game/portal.rs: frames 2x3..21x21,
      fire/flint and steel lighting, breaking, 80-tick travel 8:1, exit search 16/128 + vanilla's PortalForcer build).
      Scenarios m8_execute_in / m8_portal_frames / m8_portal_travel (diff vs vanilla, pass) + m8_nether_persistence;
      client: sky-less dimensions (fog colour background, ambient light, dimension fog), client scenario `nether`.
      Todo: End, structures (fortress, bastion), nether mobs, portal POI files (Basalt keeps basalt-portals.json),
      portal sounds/nausea in the client, entity travel through portals, the overworld region folder is still `region/`.
- [~] M13 partial: /scoreboard (objectives, players, operation) + /bossbar (add/remove/list/get/set; game/bossbar.rs, custom_boss_events.dat) match vanilla (m13_scoreboard, m13_bossbar); basalt-client draws the sidebar and boss bars (crates/client/src/board.rs) with geometry identical to the real client in client_visual scenes scoreboard_sidebar / scoreboard_full / bossbars (also fixed the UI atlas overflow that dropped the ascii font page); todo: tab list (+ list-slot score), below_name score, teams
- [ ] M9 redstone
- [~] M10 enchant/anvil/grindstone/smithing/brewing (server game/{station,stackx}.rs + container.rs Kind::{Enchant,Anvil,Grind,Smith,Brewing}, crates/game ench.rs data-driven
      enchantment rules; basalt-client screens). Differential vs vanilla (2026-11-24): m10_menus, m10_enchant_table, m10_anvil_cases (17 cases, results+cost identical), m10_anvil_take,
      m10_grindstone, m10_smithing, m10_brewing (400-tick brew, fuel 20 -> 19) all match; potion table measured by m10_brew_table (vanilla only) and pinned by a unit test.
      Stack now carries repair cost / custom name / stored enchantments / potion / trim (stackx.rs); `/give` accepts item components (damage, repair_cost, custom_name,
      enchantments, stored_enchantments, potion_contents). Todo: enchant result distribution statistics, anvil item-name default (rename to the item's own name), real-client
      live test of the new screens, brewing stand persistence scenario, /setblock block-entity NBT.
- [ ] M11 villagers/raids/AI
- [ ] M12 bosses/endgame
- [~] M13 commands/datapacks/advancements/scoreboards — commands so far (2026-11-24, scenarios m13_world_commands,
      m13_misc_commands, m13_scoreboard all match vanilla): seed, me, msg/tell/w, setworldspawn, spawnpoint, defaultgamemode,
      item replace entity, clone, particle (simple particles), stopsound, tag, rotate, data get entity|block, scoreboard
      objectives (add/remove/list/setdisplay) + players (set/add/remove/get/list/reset), synced packets, scoreboard.dat.
      selector tag= / scores= / level= filters. Todo: scoreboard criteria other than dummy, enable/modify, data merge/modify,
      teams, bossbar, function/datapacks, advancements, client sidebar rendering.
- [ ] M14 client polish
- [~] M16 lossless vanilla worlds + admin files (admin done: server.properties / ops.json / whitelist.json / banned-*.json in vanilla formats, op levels from commands.json, op/deop/whitelist/ban/ban-ip/pardon/pardon-ip/banlist/kick, login refusals; no ops.json = everyone op; scenario m2_admin; level files done: vanilla overworld region path, level.dat + data/minecraft/*.dat and players/data/<uuid>.dat read and written keeping unknown tags — the official 26.2 server opens Basalt's saves (blocks, seed, player position/inventory/enchantments/XP checked), scenario m16_vanilla_files; todo: entities/ and poi/ folders, block/fluid ticks, structures in chunks)  - [ ] M17 performance  - [~] M18 tests/CI/docs/plugins
      (done: crates/check harness, check-all.sh, CI workflow; todo: --client group (visual/asset/input/UI/perf), docs, plugins)
- Server gaps: survival drops go straight to inventory (no item entities), no container_click /
  crafting, no mobs, no fluids/redstone ticking (Basalt is offline-mode only by design). Real-client walking/
  breaking driven by a human not yet verified (only bot-driven).
- Known client gaps: no entity models (boxes only), survival dig time not hardness-based,
  no inventory screen, no sounds, edge chunks without loaded neighbours are not meshed.

## Testing rules (from the user, 2026-11-23)
- Every new feature ships with a scenario test in the check harness (crates/check).
- Run `tools/check-all.sh` and get a clean pass/fail table before marking anything done.
- Prefer differential checks against vanilla (25566) over hand-written expectations.
- **Run `tools/pr_ready.sh` before merging** (fmt gate for new files, clippy: only NEW warnings vs
  tools/baselines/clippy.txt, `cargo test --workspace`, then only the harnesses affected by your diff;
  `--all` runs everything, `--no-vanilla` skips the differential/fuzz ones, `--client` adds the client group).
  `basalt-check --list-affected` shows what your change touches; results are cached in
  target/check/cache.json (`--no-cache` to force). New harnesses must declare their source paths in
  crates/check/src/harness.rs.
- Randomized differential harnesses (`basalt-check --fuzz clicks|commands|dig|place|worldgen`, each with
  `--cases N --seed S`, `--long`, `--replay FILE`; cases are recorded in target/check/cases/) diff Basalt
  against vanilla per case. Known gaps live in crates/check/known-divergences.txt (`<harness> <class>`);
  only NEW mismatch classes fail. Fix a divergence, then delete its line. `tools/check-all.sh --fuzz` runs them.
- **Client harness group (built 2026-11-23, `basalt-check --group client`, run by `tools/check-all.sh --client`
  and `cargo xtask pr-ready --client`; rows SKIP, never fail, without GPU / real client / display / CI):**
  `client_visual` (8 scenes: flat noon/sunset/night, underwater, cave room, seed-12345 terrain, inventory, title;
  real vanilla window captured with `cargo xtask window-screenshot` (MC_WINDOW_PID picks our client) vs
  basalt-client `--script` ops `config`/`gui`/`screenshot` at the same size; per-tile SSIM + histogram; limits in
  tools/baselines/client-visual.json; images in target/check/client-visual/<scene>/), `client_assets`
  (`--asset-grid` blocks+items), `client_ui_<scenario>` (one row per `basalt-client --scenario`), `client_input`,
  `client_dig`, `client_clicks`, `client_mesh` (oracle), `client_perf` (rd 8/16/32, tools/baselines/client-perf.json,
  fail on >20 % regression). `--update-baseline` re-records visual limits / perf numbers (they describe current
  parity, not perfection: tighten them as the client improves). Several oracle clients may run side by side:
  `ORACLE_CTL_PORT` (the driver picks a free one if 25789 is taken), visual uses vanilla/oracle-visual and `ORACLE_WIN`.
- Client work (M7, M14) is done only when `tools/check-all.sh --client` passes: visual parity vs the
  vanilla client (same seed/pos/rotation/time, per-region SSIM/histogram, diff images on failure),
  asset coverage (every block state + item renders, no missing model/texture), input parity
  (serverbound packets diffed vs the vanilla client through the proxy), UI tests (inventory/
  crafting clicks asserted against server state), perf benchmarks (FPS, mesh time, memory at render
  distance 8/16/32 with regression thresholds).

## Local setup (macOS, Windows, Linux)
Everything runs through `cargo xtask <task>` (alias in .cargo/config.toml; xtask/ is a workspace crate).
The old `tools/*.sh` scripts are thin wrappers around the same tasks, so existing commands still work on macOS.
1. Java 25 + Rust (+ `curl`, which ships with macOS, Linux and Windows 10+). `cargo xtask extract-data`
   (downloads the official server jar via Mojang's version manifest, runs its data generator into ./data).
   Required before any build (crates/data and crates/world generate tables from ./data in build.rs).
2. Minecraft folder detection lives in ONE place, `crates/paths` (basalt-paths): macOS
   `~/Library/Application Support/minecraft`, Windows `%APPDATA%\.minecraft`, Linux `~/.minecraft`
   (override: `BASALT_MINECRAFT_DIR`). Client jar: `--jar` / `BASALT_JAR`, else `vanilla/client.jar`, else
   `<mc>/versions/26.2/26.2.jar`. Sounds/panorama/languages: `--assets/--asset-index` / `BASALT_ASSETS` /
   `BASALT_ASSET_INDEX`, else `<mc>/assets` + the index named in `<mc>/versions/26.2/26.2.json`.
3. Test server (macOS/Linux): vanilla/srv/run.sh (online-mode=false, network-compression-threshold=-1,
   level-seed=12345, server-port=25566). Console via `echo cmd > vanilla/srv/console.fifo`.
   Windows has no FIFOs: the differential harnesses that drive the vanilla console (`--diff`, `--fuzz`,
   `dig_others`) need macOS/Linux or WSL; use `--no-vanilla` on Windows. (check-all's parity world
   generation uses a stdin pipe, so it is portable.)
4. Test client: the user's normal launcher with 26.2, joining localhost. Real-client helpers
   (tools/run-vanilla-client.py, tools/oracle-mod/launch.py) are optional Python and detect the OS.
5. Tasks (ports in docs/headers of xtask/src/*.rs):
   - `cargo xtask pr-ready [--client] [--all] [--no-vanilla] [--update-baselines] [--base REF]`
   - `cargo xtask check-all [--quick] [--no-vanilla] [--real-client] [--ci] [--fuzz] [--fuzz-long]`
   - `cargo xtask smoke [OUTDIR]` (env PORT), `cargo xtask client-scenarios [NAMES|all]` (env PORT, VANILLA, OUT)
   - `cargo xtask window-screenshot out.png` / `window-bounds`: capture ONLY the Minecraft window
     (macOS: swiftc-compiled tools/mc-window-*.swift; Windows: PowerShell + PrintWindow; Linux/X11: xdotool +
     ImageMagick `import` or `xwd`; title prefix `Minecraft`, override `MC_WINDOW_TITLE`).
6. Disk (keep ~/Downloads/rustcraft under 20 GB; user's rule 2026-11-24): `cargo xtask clean-disk [--aggressive] [--dry-run]`
   removes finished agent worktrees (no unmerged commits, nothing changed in 30 min, no process inside; branches stay),
   sweeps build folders (target/, target-play/) with cargo-sweep (2 days; aggressive: 0 days + incremental caches), keeps
   the newest 3 runs per harness in target/check (also pruned at the end of every pr-ready) and drops motion frame dumps.
   It never touches vanilla/ or data/ (jars, oracle dumps, parity worlds: expensive to regenerate) or a running agent.
   Agent worktrees share one build folder: .claude/worktrees/.cargo/config.toml (untracked) sets build.target-dir to the
   main checkout's target/. In a new worktree, `ln -s ../../../target target` so the harness finds target/release.
   Caveat: worktrees building different code at the same time overwrite each other's binaries in the shared folder —
   build and test one at a time, or point BASALT_SERVER (and --client) at copies of your own binaries. The config
   applies to agents already running too (it did on 2026-11-24 and clobbered the main binaries): only enable it
   (rename config.toml.off -> config.toml) when no agent is running, and create new worktrees after that.
7. CI: .github/workflows/build.yml builds release binaries (server, client, probe, check) on windows-latest
   (x86_64-pc-windows-msvc), macos-14 (aarch64-apple-darwin) and ubuntu-latest, runs `cargo test --workspace`
   and uploads the binaries; check.yml runs the harness on Linux. Both generate ./data with `cargo xtask extract-data`.
   Linux needs only pkg-config + libx11/libxkbcommon dev headers (winit/wgpu dlopen at runtime) and
   libasound2-dev for the opt-in audio feature (`--features basalt-client/audio`; macOS/Windows have audio always on).
   wgpu backends are the defaults (Metal / DX12 / Vulkan). `basalt-server` stops via SIGINT on unix; on Windows the
   check harness kills it (no graceful save).

## Plan
1. Fix client build; get it joining vanilla on 25566 and rendering chunks.
2. crates/world + crates/server: real 26.2 client can join, walk, break/place, chat, multiplayer.
3. crates/worldgen: data-driven noise router, multi-noise biomes, surface rules, carvers,
   features; compare to vanilla seed 12345 chunk-by-chunk. API:
   `Generator::new(seed).generate_chunk(cx, cz) -> GeneratedChunk { blocks: Vec<[u16;4096]>
   (24 sections, y<<8|z<<4|x), biomes: Vec<[u8;64]> (y<<4|z<<2|x) }`.
4. Survival gameplay: block hardness + tool tiers/speeds, drops (loot tables), item entities +
   pickup, inventory (container_click), crafting from vanilla recipe JSON (2x2 + table),
   health/hunger/saturation/fall damage, death + respawn.
5. Mobs: spawning rules, AI (pathfinding, goals), combat (melee/ranged, knockback, armor),
   loot tables.
6. World logic: fluids, falling blocks, day/night + weather, random ticks/growth,
   furnaces/chests and other block entities.
7. Client parity: inventory/crafting UI, sounds, entity models, menus (title, server list,
   pause, settings).
8. Nether/End: dimensions, portals, structures.
9. Redstone: vanilla update order, pistons, hoppers, observers, rails.
10. Enchanting, anvil, brewing, smithing, XP.
11. Villagers + trading, raids, full mob AI.
12. Bosses/endgame: ender dragon, wither, warden, elytra, end cities, 26.x features.
13. Full commands + datapacks/functions, advancements, scoreboards.
14. Client polish: all screens, particles, animations, lighting/AO, sky, sounds/music,
    resource packs, keybinds.
16. Lossless vanilla world compatibility + server admin files (server.properties, ops,
    whitelist, bans).
17. Performance: multithreading, lighting engine, LOD.
18. Parity test suite, CI builds for macOS/Windows/Linux, docs, plugin API.


## Daily log
(One entry appended each day at 8 am Jakarta by the long-run loop: what changed, check numbers, agents, open issues.)

### 2026-11-24 (Tue)
- Merged: M8 Nether (b45d78e: worldgen biomes 100 %, shape/exact 99.8-99.99 %, per-dimension server, portals); client
  harness group (c00436d); M10 enchanting/anvil/grindstone/smithing/brewing (699b0fa, all m10_* = vanilla); M3c structures
  stages 1-4 (8f43c5f, 8082f64, 9115b2c, 57bb118: 165/165 starts, jigsaw 3986/3986 pieces, terrain adaptation fitted
  (villages 98.9-99.8 %, ancient cities 96.6 %), igloos, swamp huts, temples, mineshafts, strongholds 77-82 %, monuments).
- M16: admin files (6b0d3b6), vanilla level files (8d8c533), players/data .dat (a04c6e3): the official server opens Basalt saves.
- M13: /seed /me /msg /setworldspawn /spawnpoint /defaultgamemode /item /clone (7044793), /particle /stopsound /tag
  /rotate (0b566d3), /data get (f5886d9), /scoreboard + operation + selector tag=/scores=/level= (82a8d6e, 6999ffa,
  f9898af), /bossbar + client sidebar/boss bars (75989f4). Ender chests (59f40f3).
- Play-test fixes: font advances (11b527b, UI atlas overflow), grass shimmer = missing mipmaps (ffc14f8, diagnosed from
  2 s motion recordings of both clients; flat_noon SSIM 0.888 -> 0.955), item drops hanging/teleporting (bfe958a), pickup
  animation + hotbar pop + vanilla insertion order (dc5b9de; fuzz_pickup 750 cases 0 mismatches, 13f7446), chat-box keys
  (81a4dc2), player water physics fitted to the real client (c4a3f9a, client-water 4/4 cases).
- Checks: pr_ready green on main after every merge; client_visual 12/12 scenes; client scenarios 35/35; fuzz: clicks 0,
  commands 0 new (8 known), pickup 0, place/dig known only; client_mesh <= 32849 baseline.
- Agents: running — double-block breaking + support checks, land animals avoiding water (both due 8:30 pm on their
  branches). Stopped: the portal-placement agent (no progress; WIP scenario on worktree-agent-a8aab1358eb6aafd2, unmerged).
- Open: water splash/bubbles/sounds, Depth Strider/Dolphin's Grace/lava/currents; landing sounds + particles; throwables,
  tool actions, buckets (requested, continue Wed 25 Nov 8 pm); woodland mansions; m8 exit-portal build rule.
- Schedule: the user takes the laptop away; the loop ends tonight 9 pm WIB with a hand-off in this file.
- Later on 24 Nov: landing sounds (9dc6124), merged double-block breaking + support pops (fe6053e) and land animals
  avoiding water (5ada958), `cargo xtask clean-disk` (6d9fded): ~/Downloads/rustcraft 103 GB -> 16 GB (26 finished
  worktrees removed, debug incremental cache, target-play). Mistake: the shared worktree target-dir config applied to
  running agents at once and overwrote main's binaries for ~10 min; disabled (config.toml.off), result cache discarded,
  gate re-run from scratch. Wrap-up brought forward by the user to ~10 am: crons cancelled, agents committed their WIP
  (branches above), main gated and pushed. Shared vanilla server flakes seen today: m8_portal_travel, m5_chicken_fall,
  m5_undead_sun, m6_break_contents, m5_zombie_hit (vanilla side, pass when run alone).

### 2026-11-26 (Thu) — daily cloud run (scheduled; owner away until Mon 30 Nov)
- Setup: fresh container, Java 25, extract-data, vanilla/srv recreated (see "Daily cloud runs"; the server must be started
  with setsid or it dies with the tool's shell).
- Merged to main: tool actions + buckets (1897843: game/tools.rs, game/bucket.rs; scenarios tool_actions 52 cases,
  tool_buckets 20 cases), M6 fluids (d94e0fa: game/fluid.rs, scenario m6_fluids 10 cases incl. per-cell arrival ticks),
  m5_undead_sun weather fix (3a80180), crossbow (6f1cd47: charged_projectiles component on
  the wire + NBT, scenario crossbow), fishing rod (522abf6, c122bac: game/fishing.rs, scenario fishing incl. a Lure III
  catch), items drifting in currents (90847d1: scenario m6_item_drift). All new scenarios pass --diff vs vanilla 26.2.
- Gate (main at 90847d1, `basalt-check --diff --jobs 2`, all scenarios, 1481 s): 298 results, 14 failed. Every Basalt
  scenario passed; failing diffs: vanilla reference runs failed (m6_chest_clicks, m6_double_chest, m5_chicken_fall,
  throw_hit_mob, m2_command_forms — vanilla server under load / shared world), timing-noisy metrics (throw_pearl pearl_dx,
  bow_half_speed, items_tracking pos_packets_60t, m1_chunk_streaming vanilla 96 vs 117 after moving) and fishing (Basalt
  casts flew into the far pool wall: fixed in c122bac, 2/2 catches after). cargo test (server + check) green; clippy: no
  new lints in touched files besides pre-existing toolchain ones.
- Decisions made on the owner's behalf: buckets act on use_item with a server-side look ray against approximate outline
  boxes; crossbows need an arrow even in creative (measured); the item-current push is a rough fit (0.085/tick) and only
  the flowing-cell drift case is compared (source-start case noted); fluid ticks are not persisted across restarts yet;
  M9 redstone left for the planned Fable session.
- Open: see "Next steps" (updated today) — use_item enchant variants, client water effects, fluid follow-ups, End, redstone.

### 2026-11-27 (Fri) — daily cloud run (scheduled; owner away until Mon 30 Nov)
- Setup as in "Daily cloud runs" (Java 25 installed, extract-data, vanilla/srv recreated, started with setsid).
- Merged to main (all new scenarios pass --diff vs vanilla 26.2):
  - 0de8c36 bow enchantments (Power/Punch/Flame/Infinity), spectral + tipped arrows, status effects on mobs (game/mobfx.rs;
    splash/lingering potions now affect mobs too), the vanilla "bigger hit during the hurt cooldown" rule in damage_mob,
    crossbow Quick Charge / Multishot / Piercing, creative crossbows loading intangible arrows. Scenarios bow_enchants,
    crossbow_enchants.
  - 0881d61 + 9e45a14 drinking (milk clears effects -> bucket, potions -> glass bottle, honey cures poison; eating/drinking
    finishes in creative too; stews leave bowls), fluids blocked by full collision faces (waterlogged stairs), stair
    collision shapes, basalt generator, set_block runs fluid reactions after its broadcast (viewers kept a stale state when
    a reaction replaced the same block). Scenario drink; m6_fluids cases waterlogged_slab / waterlogged_stairs_pillar / lava_basalt.
  - a924ae8 bubble columns (soul sand / magma, whole column at once, revert when the base goes; m6_fluids bubble_* cases).
  - 47bf1fa trident Loyalty (spawn data 11/12, homing return fitted to vanilla return times; scenario trident_loyalty).
- Check-bot fix: intangible_projectile is sent as an empty NBT compound; the bot failed to parse it, which had hidden
  vanilla's creative crossbow load (yesterday's "creative needs an arrow" note was wrong; Basalt now = vanilla).
- Gates: pr_ready on 0de8c36 — fmt pass, cargo test 132 pass, clippy 2 "new" lints only in untouched client files
  (toolchain differences vs the Mac baseline), 114 affected harnesses: 106 pass, 8 failed under load, all 8 pass when re-run
  alone (m3_locate_structure, m8_portal_travel, m6_chest_close_cursor, m5_animals_avoid_water, m5_animal_float, throw_pearl,
  m1_chunk_streaming, m5_cow_loot vanilla side). For the later commits: --diff of M4/M6/M8/Items/Env (195 results, 4 failed:
  m6_random_ticks vanilla side, env_fire, tool_actions — all pass alone), m6_fluids 16 cases, projectile set 27/27.
- Decisions made on the owner's behalf: mob effect rules for undead (immune to poison/regeneration, harming/healing swapped)
  follow the game's documented behaviour and are not diffed yet; Loyalty homing constants (0.95 damping, 0.05 x level pull,
  4 ticks stuck) are fitted to measured return times, not observed per tick; bubble column timing is not measured (final
  states only) and Basalt converts instantly; multishot side-arrow shot pitches are a guess (not compared).
- Open: entity push by currents/bubble columns, fluid ticks in chunks, End, redstone (Fable), villagers; see "Next steps".

### 2026-11-28 (Sat) — daily cloud run (scheduled; owner away until Mon 30 Nov)
- Setup as in "Daily cloud runs" (apt-get update was needed before installing openjdk-25; vanilla/srv recreated, setsid).
- Merged to main (all new scenarios = vanilla 26.2 over the wire unless noted):
  - cf31b46 The End worldgen: `minecraft:end_islands` density (crates/worldgen/src/end.rs), End biome source, noise cell
    size read from the settings (the End is size_horizontal 2: fill_noise had 4x8 hard-coded), features end_spike /
    end_island / chorus_plant / end_gateway / end_platform (features/end.rs). `tools/parity.sh --end` + harness worldgen_end:
    seeds 12345 and 42 x 5 sites (incl. the outer islands at chunks ~104,104): biomes, shape, exact, features 100.000 %.
    Server: END dimension (Layout::END, sea level 0, region dimensions/minecraft/the_end), scenario m8_end_execute_in.
  - 65dbd84 End portals (game/endportal.rs): eye of ender on frames, inward-facing ring opens the 3x3 portal, travel to
    100.5 49 0.5 (yaw 90, platform rebuilt), leaving the End = game_event 4 + wait for the respawn command, seenCredits saved;
    scenario m8_end_portal. 842dd28 moved the new specs to the end of the scenario list (arena origins follow the index;
    inserting them shifted m8_portal_travel onto terrain where the known exit-placement gap shows).
  - 2b26978 exit podium (inactive form, block for block = vanilla, m8_end_podium) + m8_end_persistence (Basalt only).
  - 2801568 pending fluid ticks saved in / read from chunk `fluid_ticks` (vanilla format; vanilla-saved ticks now run too),
    due ticks wait for their 3x3 chunks; scenario m6_fluid_ticks_persist (fails without the fix).
  - fe639e0 bubble columns push items (and mobs, unmeasured): m6_bubble_push within 0.25-0.5 blocks of vanilla.
  - c7f3571 end crystals (game/crystal.rs): on every spike (positions = vanilla), end_crystal item, hit -> power-6 explosion
    (the blast on obsidian leaves the floor intact in both servers), persisted with the mobs; scenario m8_end_crystals.
- Checks: cargo test (worldgen, world, server, check) green; clippy: no new lints in touched code (only pre-existing
  toolchain ones); overworld parity seed 12345 (5 sites) and nether parity seed 12345 unchanged after the worldgen refactor
  (structure parity skipped: the overworld noise/biome paths are unchanged, cells stay 4x8); M8 group --diff 16/16 after the
  reorder; M6 + m16_vanilla_files --diff 51/51 (second run; the first had 3 vanilla-side load failures). Full gate
  (`basalt-check --diff --jobs 2`, 1657 s): 327 results, 10 failed, every Basalt scenario passed; the failing diffs are
  vanilla reference runs that failed (m6_break_contents, m6_random_ticks, m5_animal_float, m8_portal_travel), the noisy
  m1_chunk_streaming (vanilla 100 vs 117 chunks) and one m6_fluids water_infinite cell (passes alone). cargo test
  --workspace green.
- Decisions made on the owner's behalf: End features and the podium follow the documented game behaviour verified against
  vanilla output (no decompiled code); spike fire is placed by worldgen (vanilla's crystal entity lights it); the podium is
  built when a player first enters the End (no dragon yet), with "bedrock on top of column 0,0" as the built marker instead of
  vanilla's DragonFight level data; crystals live in the per-dimension entities json; crystals hit by explosions vanish
  without exploding; bubble-column push on mobs uses the item rule unmeasured.
- Open: m8_portal_travel vanilla-side "arena chunks did not load" (see Next steps 0), dragon fight, endermen, eye of ender.


### 2026-11-29 (Sun) — daily cloud run (scheduled; owner away until Mon 30 Nov)
- Setup as in "Daily cloud runs" (Java 21 preinstalled; installed openjdk-25 + update-alternatives, extract-data, vanilla/srv, setsid).
- Merged to main (all new scenarios = vanilla 26.2 over the wire):
  - 15acd24 egg variants: blue / brown eggs hatch cold / warm chickens — chicken metadata 18, serializer 30 (NOTES' old "19 / ser 31"
    was out of date); cold/warm chickens lay blue/brown eggs; scenario throw_egg_variants. Harness: Ctx::arena brings a bot saved
    in another dimension back to the overworld first (likely cause of the m8_portal_travel vanilla "arena chunks" failure).
  - 2be3f6f firework rockets used on blocks (game/firework.rs: spawn point, acceleration, lifetime, entity_event 17, block hits,
    star damage, launch sound) + the fireworks item component (wire, NBT, /give, player files); scenario firework_rocket.
  - 1414fb2 bone meal on berry bushes, cocoa, tall flowers, pink petals/wildflowers, torchflower, kelp, moss, every sapling kind
    (birch blob tree, approximate spruce); berry picking by clicking; tool_actions bm_* cases (20).
  - c522ef1 endermites: 5 % of pearl landings, at the thrower's pre-teleport spot (MobKind::Endermite); scenario endermite_pearls.
  - c5b63ca random ticks: stems set fruit (attached stems), berries, cocoa, torchflower -> flower, kelp, birch/spruce saplings,
    ice/snow melt beside light; scenario m6_random_ticks_plants.
- Checks: cargo test (server, check) green; clippy: no new lints in touched code; gate `basalt-check --filter Items,M6,M8,M4 --diff
  --jobs 2` (1260 s): 186 results, 6 failed — throw_pearl (Basalt, passes 7/7 alone before and after the changes), throw_hit_mob
  (vanilla side), tool_buckets empty_water_on_water (passes alone), m6_random_ticks_plants (vanilla pumpkin needed > 40 s: wait
  raised to 80 s, passes). M5 --diff: only the known m5_chicken_fall vanilla flake.
- Decisions made on the owner's behalf: rockets keep only flight duration + star count (stars written back as plain small balls);
  firework line-of-sight uses the explosion exposure rays; endermite stats/lifetime/xp are wiki values (only health measured);
  birch/spruce trees from saplings are simple shapes (not block-exact, only "grew" is compared); moss bone meal is an approximate
  patch; mushrooms take bone meal without growing; chicken variants are persisted as registry ids.
- Open: elytra (rocket boosting), Riptide/Channeling (lightning), huge mushrooms + 2x2/branching sapling trees, attached stems
  reverting, current push on mobs, End dragon fight, redstone (Fable session), villagers; see "Next steps".
