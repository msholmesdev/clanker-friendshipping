# FriendShipping IO: design and prototype plan

Written 2026-11-29 from the owner's design reference of 2026-11-28, which was drafted for Phaser and TypeScript, and from the owner's canvas of palettes and map mockups. This version is for Clanker Engine. It is a starting point: every number is a first guess, and the open questions at the end are the owner's to answer.

## Status

- The project is the engine's template, empty: `cargo play` shows a cleared canvas. Nothing of the game is built.
- Next: step 1 of the plan below, one street screen, which settles the look and what it costs to draw.
- "What changed from the first draft" at the end lists what this version changed, so the owner can check each change.

## Game overview

FriendShipping IO is a top-down truck delivery game that runs in the browser, made for a small group of close friends. Players pick up goods at facilities, drive them through a city to destinations, and earn currency. They spend it on cosmetics or pool it in a shared bank that unlocks new cities.

| Term | Meaning |
|---|---|
| DF | Pickup facilities: distribution centers, manufacturing, mills and similar. Goods appear here. |
| RF | Destinations: lots, docks and export facilities. Goods are delivered here. |
| T | Truck. One per player account; a bot drives it while the player is offline. |
| G | Goods: a load waiting at a DF. |
| C | Currency, earned for each delivery. |

**World.** The map is a top-down view of either one large city or three smaller connected cities. Filler buildings, anything that is not a DF or RF, are placed at random; the original design calls for 64 different models. Stop signs and stop lights are a later addition.

**Status.** A personal project to share with close friends, built by AI agents on Clanker Engine.

## Driving and controls

Players drive in real time. The truck is not locked to the road: it has momentum, it slides when it turns hard at speed, and it can leave the street. Drifting is part of the feel.

- **Throttle, brake, steer.** Up drives forward, Down brakes and then reverses, Left and Right steer. The truck speeds up and slows down over time and does not stop dead.
- **Grip and drift.** Each step the truck loses part of its sideways speed; what is left is the slide. Lower grip slides more. The engine's kart toy drives this way (`crates/game/src/kart_toy.rs` and `kart_toy.toml` in the engine: `accel`, `brake`, `max_speed`, `turn_rate`, `turn_speed`, `grip`, `drag`), and is the model to start from.
- **Not road-only.** Buildings are solid and stop the truck. Everything else can be driven on. Whether grass, sidewalks and lots slow the truck or cost anything is an open question.
- **Auto-steer.** A button toggles it. A driver follows the shortest road route to the current target by steering and using the throttle, through the same controls a player uses. Pressing any driving key turns it off (suggested).
- **GPS route.** An optional purchase before any delivery that draws the best route on the map. Without it, players find their own way.
- **Inputs.** The engine gives a game seven buttons. Suggested: `up` throttle, `down` brake and reverse, `left` and `right` steer, `a` (Space or Z) a handbrake, `b` (X) auto-steer, `start` (Enter) the delivery board. Arrows and WASD both work without any code. The mouse can click the delivery board if the game sets `Game::POINTER`.

**Rules for the code.** One truck function takes an `Input` and moves a truck one step. The player's keys, auto-steer and every bot each produce an `Input` for it, so they all drive by the same rules. A bot is the game's own code that writes its input before the step.

The first draft's Pac-Man steering, a turn queued for the next intersection and movement from tile to tile, is dropped with the road lock.

## Deliveries, goods and rewards

A delivery pays more the farther it goes and the rarer its goods are, and loads nobody picks up get more valuable over time.

| Goods type | Where it can go | Pay |
|---|---|---|
| A | Any RF | Lower |
| B | One specific RF only | Higher |
| C (possible) | RFs that match the DF's category | To be decided |

Reward rules:

- Reward is based on distance and the rarity of the goods.
- Rarity is a small random percentage, rolled each time a DF has new goods ready.
- If goods sit at a DF with no pickup, their reward slowly rises.
- Deliveries a player drives while online pay significantly more than ones their bot completes offline.
- Possible gas mechanic: the truck refuels when it delivers, and the fuel cost depends on how efficient the route was.

A suggested starting formula, with every number in `tuning.toml`:

```
reward = base × L × m_type × (1 + r) × (1 + n) × m_driver
```

- `L` = length of the shortest road route from DF to RF, in cells of the map: road distance, not a straight line.
- `m_type` = goods multiplier, A lower, B higher.
- `r` = rarity roll, for example 0 to 0.15.
- `n` = neglect bonus, growing with the time the goods have waited.
- `m_driver` = 1 for manual online driving, lower for offline bot deliveries.
- Gas efficiency = shortest route length ÷ distance actually driven. With free driving a truck can cut across a lot and beat the road route, so hold it at 1.0.

**Delivery lengths.** Short deliveries take 1 to 2 minutes and long ones 10 to 15 minutes; map expansions may add options of about 20 minutes. A route's time is its length over the truck's average speed. As an example, at 300 pixels a second, five truck lengths of the mockups, a 1 to 2 minute trip is 18,000 to 36,000 pixels of road, 14 to 28 screens, and a 10 to 15 minute trip is 180,000 to 270,000. A city of 200 × 200 cells of 64 pixels is 12,800 pixels a side, and its longest route, corner to corner, about 85 seconds at that speed. So the prototype's map, its cell size and the truck's speed are tuned together, and the long routes wait for the three cities.

## Economy and progression

Currency has two jobs: personal cosmetics for trucks and trailers, and a shared bank all players pay into to unlock new cities.

- **Cosmetics.** Currency buys visual upgrades for the player's truck and trailer.
- **Currency cap.** Each player's bank account has a maximum balance.
- **Shared bank.** Players contribute currency to a pool that buys new cities to deliver to.
- **Other spending.** GPS routes and, if added, gas.

| Board | What it tracks |
|---|---|
| Distance | Longest total distance driven |
| Earnings | Most currency earned |
| Contributor | Most currency given to the shared bank |

Suggestions:

- The Earnings board should count lifetime earnings, not the current balance, because balances stop at the cap.
- Anything earned past the cap could go to the shared bank automatically, so capped players still help the group.

## Players, bots and scope

The first multiplayer version runs 20 to 40 trucks on one always-on server, with 10 to 15 invited friends taking over bot trucks.

| Setting | Current plan |
|---|---|
| Server | 1 server, running 24/7 |
| Trucks, bots and players | 20 to 40 |
| Test players | 10 to 15, invite only |
| When the player cap is reached | No new players can join for now |

Bots:

- Bots drive goods from DFs to RFs on their own and earn currency for each delivery.
- After a delivery, a bot picks one of the 4 closest DFs at random (this may change) and starts the next delivery.

Players:

- A new player links an email to their account and takes over one bot's truck.
- They start with a set amount of currency and choose every delivery while online.
- When they go offline, their bot finishes the current route or starts a new one, and those earnings go to the player's bank.
- Online manual deliveries earn significantly more than offline bot deliveries.
- Once an account is linked to a truck, no other player can control it.

## The look

The owner's canvas, "FriendShipping IO — Palettes & Map Mockups": https://claude.ai/artifact/HWijFTwV8Wkf13j2dW8QEN. It holds a board of palettes and six mockups of 1280 × 800: a street, a highway and a warehouse, each in two styles.

- **Top-down.** Buildings in three tones with drawn side faces, light from the north-east: lit roof, south face, deep west face.
- **Flat vector.** The same scenes from rounded rectangles alone: a roof with a strip of its face tone below it, rounded sidewalks, round trees.

Both are flat shapes with no gradients, in low-saturation pastels: "Monument Valley–inspired". Goods and route colors are brighter than the map on purpose, so loads, routes and markers stand out, and a type B load shares its color with its one drop-off, as lines do in Mini Motorways.

Sizes in the mockups, as a first scale: a truck is 60 × 22 pixels, a trailer of 42 and a cab of 15; a car 26 × 14; an avenue 112 wide with sidewalks of 14 to 18; a side street about 64; buildings 56 to 218 a side. One screen of the street holds about 175 shapes in the flat style and about 370 in the top-down one.

### Palettes

Four palettes share one structure: six ground and road colors, four building families of three tones, seven nature and marker colors. Desert Noon is the default daytime look.

| | Desert Noon | Slate Tide | Twilight | Rose Dawn |
|---|---|---|---|---|
| Ground | `#E6D2B8` | `#CCD8D4` | `#4D4968` | `#EDD1C6` |
| Sidewalk | `#F2E6D5` | `#E9EEEC` | `#5E5A7B` | `#F8EAE4` |
| Curb | `#D3B99B` | `#B4C4C0` | `#3F3C5A` | `#DDB8AA` |
| Road | `#8A8592` | `#6D7480` | `#2F2D44` | `#978B9C` |
| Lot | `#7A7582` | `#5F6672` | `#27253A` | `#85798A` |
| Lane line | `#F4EBDD` | `#EEF2F0` | `#E8C597` | `#FFF6F0` |
| Terracotta, roof / face / deep | `#DE9A80` `#C47E66` `#A6654F` | `#D69C88` `#BB826E` `#9D6A59` | `#C98B7B` `#A6705F` `#855A4E` | `#E2A28D` `#C98670` `#AB6C5A` |
| Sand | `#EED2A8` `#D8B78A` `#BC9A6F` | `#E7D4B6` `#CFBA99` `#B39D7D` | `#DDBE98` `#BC9E7B` `#9A8162` | `#F2D7B2` `#DCBE95` `#C0A179` |
| Slate-teal | `#93B6B2` `#729895` `#587D7B` | `#82A6AB` `#668C92` `#4F7379` | `#7B98A4` `#627E8A` `#4B6571` | `#9EBBB8` `#81A19E` `#688785` |
| Lilac | `#BCAACB` `#9F8DB2` `#827198` | `#ABA8C6` `#8F8BAD` `#747192` | `#9C90BA` `#7F739E` `#645983` | `#C8B4D0` `#AC97B6` `#8F7B9A` |
| Grass | `#B3BC9C` | `#A9BFA9` | `#56706F` | `#B8C3A4` |
| Trees | `#8C9C80` | `#83A089` | `#415A5A` | `#95A586` |
| Water | `#9DC3C0` | `#8CB7BD` | `#5E7E96` | `#A8CEC9` |
| Pickup | `#E0795D` | `#DA8160` | `#F0A27A` | `#D8705A` |
| Drop-off | `#3E8088` | `#2E6F79` | `#8CCFC6` | `#468A8D` |
| Trailer | `#F7F0E6` | `#F4F6F4` | `#EDE3DA` | `#FFF8F3` |
| Window | `#F5E6D0` | `#EAF0EE` | `#F2C98A` | `#FBEDE4` |
| Ink, for labels | `#3B3848` | `#2C3843` | `#F1E7DE` | `#483846` |

Goods and route colors, shared by all four: coral `#E0795D`, ochre `#D9A441`, teal `#3E8F8A`, cornflower `#6A86C2`, plum `#9B6FA6`, rose `#D47A98`.

### The look on the engine

- The flat vector style is the engine's vector art (A104): `d.round_rect`, `d.ellipse`, `d.polygon`, `d.stroke` and `*.shapes` files, with smooth edges, on a canvas of 1280 × 720, the size of the window (A105). The engine's balloon toy is the example. The top-down style's side faces are polygons, which the same commands draw.
- A truck that turns freely is a shape with `.rotate(heading)`. A low-poly mesh (A70) is the other way to draw one: lit from one side while it turns, as the kart toy's kart is, but with hard pixel edges, made for a canvas of 640 × 360. A game picks one style.
- A roof, its face and its deep side are three keys of one palette ramp, dark to light.
- `palette.txt` holds at most 32 colors. One palette of the canvas, with the six goods colors and the ink, is about 32, so one fits and four do not. `*.shapes` parts and meshes take palette keys; `d.round_rect` and the other commands drawn from code take any color. So a city drawn from code, with its colors in `tuning.toml`, can change palette, and art in asset files cannot. See "What the engine lacks".
- The engine has one font, 8 × 8 pixels, drawn larger by `d.text_scaled`. The mockups' labels are set in Outfit, which the engine cannot draw.
- A shadow in vector art is a translucent dark shape, as the mockups have; `Blend::Darker` is for pixel art and meshes.
- Cost is the risk. On 1280 × 720 the balloon toy's frame takes 6.2 ms in a release build, 4.2 ms of it the clear, and 100 shapes of 7 parts take 23.1 ms, more than a frame's 16.7 ms. A street screen is 175 to 370 shapes, and the browser is slower than the desktop. Step 1 measures it before anything else is built on it.

## Game references

Rally-X is the main inspiration; every other game here is listed for one idea worth borrowing.

- **Rally-X (1980)**, the main inspiration: its radar minimap, used to show DFs whose reward is rising.
- **Topdown Turbos, Full Throttle pixel racing, Retro City Rampage DX**: modern top-down driving feel.
- **Easy Delivery Co.**: a relaxed delivery loop and low-poly mood.
- **GTA 1 and 2**: a top-down city, and a camera that zooms out at speed.
- **Deliver At All Costs**: top-down delivery where the cargo itself is the challenge.
- **Cargo, Please!**: fines and cargo damage for reckless driving.
- **Art of Rally**: how low-poly models with flat colors read from a high camera.
- **Crazy Taxi**: a destination arrow, pay by distance, and a bonus for fast, clean runs.
- **Mini Motorways, Mini Metro**: color matching, so type B goods share a color with their one RF.
- **OpenTTD, Transport Tycoon**: supply chains for type C goods, mill to factory to store.
- **Euro Truck Simulator 2**: a job board showing route, distance and pay.
- **Death Stranding**: friends' work stays visible while they are offline: their bots keep driving in their cosmetics.
- **Stardew Valley bundles**: new cities need specific goods, not just money.
- **Lethal Company**: a shared group quota with a deadline.
- **slither.io, agar.io**: an always-on room, instant join and a live leaderboard.
- **PolyTrack**: low-poly browser driving; friends' "ghost" trucks show the best route times.
- **Idle games**: a "while you were away" summary of bot earnings at login.

## Single-player prototype

The prototype's job is to show that driving and delivering is fun on its own: one truck, one large map, 6 DFs and 6 RFs, running in a browser with no server.

| In the prototype | Saved for later |
|---|---|
| One large city, about 200 × 200 cells | Three connected cities |
| 6 DFs and 6 RFs, spread across the map | Goods type C and facility categories |
| One player truck that drives freely and drifts | Multiplayer and a server |
| Auto-steer button and GPS route line | Email accounts and a database |
| Goods types A and B, rewards, rarity, neglect bonus | Cosmetics shop and the shared bank |
| Currency counter and a delivery board | Gas, stop signs and stop lights |
| 3 to 5 bot trucks (late step, optional) | Leaderboards: track the stats now, show the boards later |
| Simple shapes in the canvas's palette | The 64 building models and finished truck art |
| Progress saved, which needs engine work | Hosting 24/7 |

Done when:

- A friend can open a link, play for 15 minutes without help, and finish both short and longer deliveries.
- Short routes take 1 to 2 minutes; the longest prototype routes take a few minutes. The 10 to 15 minute routes wait for the bigger map.
- Speed, map size and reward numbers can all be changed in `tuning.toml`.

## What the engine gives

| Need | Built as |
|---|---|
| Game rules apart from drawing | `step` is the only place the state changes, and `draw` returns a draw list. The engine enforces it. |
| A fixed tick | 60 steps a second with a constant `DT`, the same on every machine. The first draft's 20 a second is not a choice here. |
| One config file | `tuning.toml`, every field present, reloaded by `cargo play` when it is saved; `--set speed=140` for one run. |
| A debug overlay | `d.debug()`, shown by `--overlay` in `sim`. |
| The city as data | A `*.map` file: kinds of cell such as road, sidewalk, lot, building (solid), park, water, DF and RF, with spawns. A script can write it, as the RTS's `scripts/make_map.py` does. `map.set` changes a cell while the game runs. |
| Buildings that stop a truck | Solid kinds and `map.move_body`, for a box that does not turn; or the `physics` crate for bodies that turn. See "What the engine lacks". |
| The shortest road route, its length, the GPS line, a bot's way | `map.distance_field` from the destination over the road kinds: `distance(cell)` is `L`, and `step_from(cell)` the next cell of the route. It takes the place of the first draft's A*. |
| A camera that follows the truck | `d.camera(pos)`. |
| A minimap, a delivery board, a HUD | Draw commands, drawn last and tagged `hud`. There is no UI library. |
| Trucks, bots, goods that come and go | A `Vec` per kind with ids from `Ids`. |
| Tail lights, dust, a dusk tint | Layers and effects (A93), particles (A65). Whether they suit vector art is to be checked. |
| Engine, horn, pickup and delivery sounds | `assets/sounds.toml`, played through events. |
| Tests | `cargo test` with scripts of input; `cargo sim check`, `fuzz` and `search`; goals such as `first_delivery`; routes kept in `scripts/routes/`. |
| A long soak, bots for 30 minutes | `cargo sim run --frames 108000`, with `check_invariants` after every step. |
| A link friends open | `cargo ship`: a zip for Windows and a zip of the web page for itch.io; `cargo ship serve` to try the page. |
| A game built over many sessions | "A game that grows" in the engine's guide: a module a system, and a status that each session reads first and leaves up to date. |

None of the first draft's tools are used: no Phaser, TypeScript, Vite, Node.js, Vitest, Tiled, easystar.js, Colyseus or SQLite. The game is Rust, its only dependencies are the engine's crates and `serde`, and the engine's guide, `../clanker-engine/docs/guide.md`, is the reference.

## What the engine lacks

Each is a gap between this design and the engine as it is on 2026-11-29. None is built or proposed yet. When the game reaches one, it goes to the engine's owner as a Proposed row in the engine's `docs/decisions.md`; the game does not change the engine.

1. **A save.** The shipped player reads and writes no file and has no save, on the desktop or in a browser. "Progress saved in the browser" needs it.
2. **A server that is always on.** Multiplayer is built as lockstep (A97, shape 2): every client steps the same world from every player's input, on the desktop only. It suits a match that players start and finish together, not 20 to 40 trucks on a server that runs for weeks while players come and go and bots drive for those who are away. A97's shape 1, the state in SpacetimeDB tables, is the one written for a persistent game, and it is not built. Neither shape as written covers trucks steered in real time by players who join and leave, so this needs a study in the engine before Phase 2.
3. **Multiplayer in a browser.** The web page plays alone; a browser client for SpacetimeDB is not built.
4. **Accounts.** Nothing links an email to a truck. It belongs with the server.
5. **Zoom.** The camera moves and does not zoom, so a view that pulls back at speed, as in GTA, cannot be drawn.
6. **More than one palette.** One `palette.txt` of 32 colors: four palettes, a day and night cycle or a look for each city need either colors drawn from code, or something new.
7. **A body that turns.** A `Body` is a box that never turns, and a truck is long and turns freely. A small box at the cab, or the `physics` crate's turning bodies, are the choices today; the first is cheap and lets a trailer's corner pass through a wall.
8. **A trailer.** The `physics` crate has no joints (`docs/physics.md` lists them as waiting for a game that asks), so a truck that bends between cab and trailer is the game's own arithmetic, a trailer towed behind a hitch point, or a new piece of the engine.
9. **Touch.** The web page has no touch controls, so no phones.
10. **Fonts.** One 8 × 8 font.
11. **A city drawn as vector art from a map.** `d.tiles` draws a map from sprites and pixel ground. The mockups' rounded sidewalks and blocks would be drawn by the game itself from the map's cells. It may be enough, or the cost in step 1 may ask for more.

## Build plan

Each step ends with something that runs and a check. A step is roughly a session; the status at the top of this file says which is in hand. Commit after every step that works.

0. **The project.** Done 2026-11-29: this repository, from the engine's template.
   Done when: `cargo test` and `cargo lint` pass, and `cargo play` shows the cleared canvas.
1. **One street screen.** Declare the canvas, put one palette in, and draw the street mockup with the engine's commands: road, sidewalks, a park, a dozen buildings, parked cars, one truck. No driving.
   Done when: the owner has looked at it in `cargo play` and chosen the style, and the frame's draw time is known in a release build and in the browser, with twice the shapes of the mockup on screen.
2. **Driving.** One truck on an open lot with a few solid blocks: throttle, brake, reverse, steer, grip, and a camera that follows. Every number in `tuning.toml`.
   Done when: tests show it speeds up, stops, turns and slides, and never ends inside a block; fuzz finds nothing; and the owner has driven it and tuned the feel.
3. **The city as data.** The map file, written by a script: a grid of roads with a few long avenues, blocks of buildings, 6 DFs and 6 RFs far apart. The game draws the city from it, and a minimap.
   Done when: `cargo sim assets` shows the whole map, the truck can drive from one corner to the other, and an invariant holds that no truck is inside a building.
4. **Routes.** The distance field from a destination over the road cells, a route's length, and the GPS line.
   Done when: tests give the right length on a small hand-made map, and `--overlay` shows the field.
5. **Auto-steer.** A driver that turns the route into an `Input`: steer toward the route ahead, slow for a corner.
   Done when: a test drives from every DF to every RF with no input from a player, each within a bound of time.
6. **The delivery loop.** DFs make goods, type A or B, with a rarity roll. Drive onto a DF to pick up and onto an RF to drop off; type B shows its one RF in its color. One load at a time. Goals for the first pickup and the first delivery.
   Done when: a route to the first delivery is in `scripts/routes/` and `cargo test` replays it, and the currency goes up.
7. **Rewards, the board and tuning.** The reward formula, the neglect bonus and the driver multiplier, all from `tuning.toml`. A delivery board lists the loads with pay, distance and estimated time. The HUD shows currency, the load and its destination.
   Done when: short routes take 1 to 2 minutes, and each term of the formula has a test.
8. **Bots.** 3 to 5 bot trucks drive with the auto-steer driver, pick one of the 4 closest DFs at random, and take goods from the same DFs as the player.
   Done when: 108,000 frames, 30 minutes, run headless with every invariant held, one of them that no bot stands still for long, and goods at neglected DFs gain value.
9. **Stats, and a save.** Currency, total distance, lifetime earnings and the count of deliveries are in the state and on a stats panel. The save waits on the engine, gap 1.
   Done when: the stats are right in a test, and, once the engine can, a reload keeps them.
10. **Playtest.** `cargo ship`, the web zip on itch.io, and the link to 2 or 3 friends. Ask what was fun, what was boring, and how long deliveries felt.
    Done when: there is a short list of changes, and it is known whether longer routes stay fun.

## Later phases

| Phase | Name | What it adds |
|---|---|---|
| 1 | Single-player prototype, this plan | One truck, one map, 6 DFs and 6 RFs, a few bots. Runs in the browser with no server. |
| 2 | Multiplayer on one server | 2 or 3 friends drive at once, and bots run on the server. Waits on gaps 2 and 3. |
| 3 | Accounts and saving | Sign-in, offline bot earnings and the currency cap for each account. Waits on gap 4. |
| 4 | Friends test | 10 to 15 invited players, 20 to 40 trucks, cosmetics shop, shared bank and leaderboards. |
| 5 | Expansion | Three connected cities, 10 to 20 minute routes, goods type C, stop signs and stop lights. |

Each phase should be playable before the next one starts. On this engine the server is SpacetimeDB (A97), which also holds what the first draft gave to a database: accounts, banks, stats and leaderboards. Where it runs is open.

## Open questions

About the game, from the first draft where they still apply:

- [ ] Does auto-steer pay the same as manual driving, and does it need the GPS purchase?
- [ ] For type A goods, is the reward set at pickup, or at drop-off from the RF the driver chooses?
- [ ] Can trucks block or bump into each other?
- [ ] Is pickup and drop-off done by driving onto the spot, or by stopping and pressing a button?
- [ ] Should earnings over the currency cap flow into the shared bank?
- [ ] How should stop signs and stop lights work for bots?

New with free driving:

- [ ] What does leaving the road cost: nothing, a lower speed on grass and sidewalks, a fine, damage to the cargo?
- [ ] What does hitting a building or a parked car cost?
- [ ] Is there a handbrake, or does a drift come from speed and steering alone?
- [ ] Does the truck bend between cab and trailer, or is it one rigid shape?
- [ ] Is a route's distance for the reward still the road route, when a truck may cut across a lot?
- [ ] Do bots stay on the road and in a lane? A bot that drifts across a park looks wrong; one that never does is easy to tell from a player.

About the look and the build:

- [ ] Which style: flat vector or the three-tone top-down one? Step 1 shows both costs.
- [ ] Which palette first, and is a change of palette, by city or by time of day, wanted in the prototype?
- [ ] The scale: the mockups' 60-pixel truck on a 1280 × 720 canvas, or smaller trucks and more city in view?
- [ ] Is the minimap a radar in a corner, as in Rally-X, or a whole map that opens?

## What changed from the first draft

- The stack. Phaser, TypeScript, Vite, Node.js, Vitest, Tiled, Colyseus, SQLite and a VPS are replaced by Clanker Engine, its tools and SpacetimeDB. The sections "Recommended tools, languages and methods" and "Building with AI" are gone: the engine's guide and this project's AGENTS.md hold what they said.
- Driving. Free driving with drift takes the place of Pac-Man steering, queued turns, tile-to-tile movement and the road lock. The dead-end and U-turn question went with them.
- The tick is 60 a second, not 20.
- Pathfinding is the engine's distance field, not a hand-written A*.
- Distances are in cells and pixels, and "Delivery lengths" has new example numbers.
- Gas efficiency is held at 1.0.
- "The look" is new, from the canvas. "What the engine gives", "What the engine lacks" and the questions on free driving and the look are new.
- The plan's steps are rewritten for the engine, with a step for the look first. Saving in the browser is marked as waiting on the engine.
- Kept as written: the terms, goods and rewards, the economy, players and bots, the references, the prototype's scope and the phases.
