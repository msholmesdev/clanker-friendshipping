# FriendShipping IO: design and prototype plan

Written 2026-11-29 from the owner's design reference of 2026-11-28, which was drafted for Phaser and TypeScript, and from the owner's canvas of palettes and map mockups. This version is for Clanker Engine. It is a starting point: every number is a first guess, and the open questions at the end are the owner's to answer.

## Status

- Step 1, one street screen, is done, 2026-11-30: the owner chose the **top-down** style. "Step 1: what was built and what it costs" has its numbers.
- Step 2, driving, is built, 2026-11-30: one truck drives, first on an open lot of 2560 × 1600 with nine solid buildings and now in the city of step 3, and the view follows it. Up is the throttle, Down the brake and then reverse, Left and Right steer, Space or Z the handbrake; since step 5 X is the auto-steer and the keys 1 to 4 the palette. "Step 2: what was built" below says how it drives.
- Step 2 is not done: the owner has not driven it and tuned the feel, in `tuning.toml`'s `[truck]` and `[camera]`, which `cargo play` applies as the file is saved.
- Step 3, the city as data, is built, 2026-11-30: `cargo play` drives the truck through a city of 200 × 200 cells of 64 pixels, 12,800 pixels a side, read from `assets/city.map`, which `scripts/make_city.py` writes. A minimap in the top-right corner shows the whole city, the 6 pickups and 6 drop-offs, the view and the truck. "Step 3: what was built" below has the rest. It waits on the owner's look at it in `cargo play`.
- `cargo test` and `cargo lint` pass, and `cargo sim fuzz` found nothing in 300 runs of a minute in the city, with X and Enter pressed at random: the truck slid in 272, hit something in 290, reached a pickup's yard in 46 and the GPS's target's in 20. After step 6 it found nothing in 120 more runs of a minute: 10 took a load, and none delivered one in a minute of random keys. With the traffic it found nothing in 120 more: the truck hit something in 107, and 3 took a load.
- The lot of step 2 is gone; the driving tests drive on an open lot of their own, made by hand as a map.
- A top-down frame of the city takes 2.1 ms natively with its traffic, and about 4 ms when a window draws it at 1920 × 1080 (A108). A step takes 0.3 ms with 40 cars.
- Every frame must stay one the window can scale: see "The look on the engine". `tests/city.rs` fails on a frame that does not.
- Step 4, routes, is built, 2026-11-30: each pickup and drop-off has a distance field over the road, the GPS draws the way from the truck to the site Enter picks, on the road and on the minimap, and `City::route_length` gives a route's `L` in cells. `--overlay` shows the target's field. "Step 4: what was built" below has the rest. It waits on the owner's look in `cargo play`.
- The city's routes are short for the design: every pickup to every drop-off is 77 to 381 cells, about 16 to 81 seconds at 300 pixels a second, where the design asks 1 to 2 minutes for a short route. See the open question on the scale.
- Step 5, auto-steer, is built, 2026-11-30: X hands the wheel to a driver that takes the truck along the GPS's route to the target's yard and stops there, by the same buttons a player presses; any driving key takes the wheel back. It drives from every pickup to every drop-off on its own, in 20 to 87 seconds. The palette moved from X to the keys 1 to 4. "Step 5: what was built" below has the rest. It waits on the owner's look in `cargo play`.
- Step 6, the delivery loop, is built, 2026-12-01: each pickup has a load waiting as a crate, type A, plain cardboard, for any drop-off, or B, in the color of its one drop-off, with a rarity roll; a truck stopped in a yard loads and unloads, and is paid `base × L × m_type × (1 + r)`; the GPS turns to the next site of the loop by itself, so X drives the whole loop. "Step 6: what was built" below has the rest. It waits on the owner's look in `cargo play`.
- Traffic, the owner's ask of 2026-12-01 and not a step of the plan, is built: 40 cars, `[traffic]`'s `count`, drive round the truck on the right-hand side of the road, each on trips of its own to road cells picked at random; they slow for bends, stop short of the truck and of the car ahead, never drive into the truck, and the truck bumps off them. The auto-steer now keeps to the right-hand lane too, and slows and waits for cars. "Traffic: what was built" below has the rest. It waits on the owner's look in `cargo play`.
- Online play is built, 2026-12-01, the owner's ask and phase 2's core, with SpacetimeDB and not the engine's lockstep: `docs/online.md`. One server holds every truck, the docks and loads, the money and the shared bank; a client drives its own truck and sends its pose, the server checks it, loads, unloads and pays by the game's rules, and drives with bots the trucks of players who are away, at `bot_pay` of a player's pay. `cargo online --name NAME` plays it in a window on the desktop; `cargo online-check` played two clients through a local server: one's auto-steer loaded at 50 s and delivered for $165 at 78 s, the other saw it in every frame at most 29 pixels from where it was, and a bot took its truck 0.02 s after it left. It waits on the owner's look. A browser client waits on the engine (gap 3).
- Online sign-in is hooked to the engine's hub (A125), 2026-12-02: a player is their engine account, the one sign-in of every game, the launcher and the hub, and no longer a token file; their name is the one they chose in the hub, and the hub tells their friends they are in FriendShipping IO. The module admits only that account's tokens, and those of an issuer its owner trusts, the engine's test issuer on this machine; `cargo online --as NAME` signs a made-up player in through it. `cargo online-check` passed through a local server and its hub: a token of an untrusted audience refused, ADA's hub name and presence taken, a load at 28 s, $447 at 111 s, BO seeing her at most 29 pixels off, a bot in 0.02 s. Gap 4 is closed for sign-in; saving, offline earnings and the currency cap stay phase 3's.
- The semi, the owner's sprite sheet of 2026-12-02 and their ask for a second vehicle, is built, 2026-12-02: a player drives the small truck or the semi, 112 × 28 with a trailer and its tractor alone, the bobtail, while it has no load, and the key 5 changes between them; the trailer is one of five freights by the pickup the load came from; the key 6 turns the cab through the four colors. The auto-steer drives a loaded semi and a bobtail from every pickup to every drop-off. "The semi: what was built" below has the rest. Online, every player sees each truck as the vehicle its player drives, and the bots drive both. It waits on the owner's look in `cargo play`, and online on the owner's look on Maincloud.
- The world is hosted, 2026-12-02: the module, with the `vehicle` column and the owner check, is published on Maincloud as `clanker-friendshipping`, which `cargo online --maincloud` plays, with the engine's `clanker-hub` beside it there. Its 16 bot trucks drove from the first tick; the owner's account joined it as MATTHEW in truck 1, and a bot took the truck back when the window closed. The local database `friendshipping` stays for development. The released game is still single-player: the engine's shipped player cannot take a world from a server (gap 3).
- The cars no longer pile onto each other round the truck at a crossing, 2026-12-02: a car never moves into a car ahead of it, and a ring of cars waiting for each other lets go one that is not blocked by the other's body. "Traffic: what was built" has the rest.
- The hosted world wrote about 15 GB a day for nobody, the owner's bill of 2026-12-03: its tick drove the bots ten times a second around the clock and wrote each bot's whole way and its truck's row every tick. Now the tick stops while nobody is online and a tick writes only the bots' poses: `docs/online.md`, "The world rests while nobody is online". Built and checked on a local server, a world of the old module included, which migrates by itself; Maincloud has it once the owner publishes it there.
- Next: the owner drives the city among the cars, tunes the truck and the traffic, and plays the loop; then step 7, the neglect bonus, the driver multiplier and the delivery board.
- `Cargo.toml` pins an engine commit older than the engine beside this folder, and CI builds the pinned one, which lacks all of the above: `cargo ship pin` before a release.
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
- Cost was the risk, and step 1 measured it: see "Step 1: what was built and what it costs". After the engine's fast fills of 2026-11-30 the top-down street takes 2.1 ms of a frame's 16.7 ms.
- The window draws each frame at its own size, up to 1920 × 1080 (A108, `WINDOW_DRAW_MAX`): every length times 1.25 or 1.5, so an edge on a 1920 × 1080 screen is as sharp as on the canvas. It works only while every command of the frame scales: `clear`, `rect`, `text`, `shape`, `polygon`, `stroke`, `ellipse`, `round_rect`, `triangle` and `mesh` do. A sprite, `tiles`, lights, a `gradient`, a `noise`, a layer of effects, a `circle`, a `line` or a `rect_outline` does not, and one of them in a frame shows the canvas stretched, with no error. So: `ellipse` for a circle, `stroke` for a line, and none of the others. `cargo sim run --input "..." --shot end --window 1920x1080` writes what such a window draws, and names a command that kept it from scaling.
- Text is sharp where its scale times the window's is whole. A scale of 4 is at every window; a scale of 2 is at 1 and 1.5 and soft at 1.25; a scale of 1 is soft at both. So what a player reads at a glance in the real HUD is scale 4. The step 1 labels are scale 2 and 1.
- An opaque `d.rect` is the fastest fill and keeps sharp edges at every scale. A translucent one is still filled a pixel at a time, so a building's shadow is a `d.round_rect` with no radius.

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

Each is a gap between this design and the engine as it is on 2026-11-29. 12 and 13 are built; none of the others is built or proposed yet. When the game reaches one, it goes to the engine's owner as a Proposed row in the engine's `docs/decisions.md`; the game does not change the engine.

1. **A save.** The shipped player reads and writes no file and has no save, on the desktop or in a browser. "Progress saved in the browser" needs it.
2. **A server that is always on.** Multiplayer is built as lockstep (A97, shape 2): every client steps the same world from every player's input, on the desktop only. It suits a match that players start and finish together, not 20 to 40 trucks on a server that runs for weeks while players come and go and bots drive for those who are away. Built in the game, 2026-12-01, as A97's shape 1, the state in SpacetimeDB tables: `server/`, a module of the game's own that builds the game in, and `online/`, a client of the game's own that runs the engine's window through `play::show` with a `Driver` of its own. The engine needed no change on the desktop. See `docs/online.md`.
3. **Multiplayer in a browser.** The web page plays alone. Online play's client is desktop only: the engine's web player owns its `World` and has no way to take data from outside between steps, and `play::show`, which the desktop client uses, does not build for the browser. The engine needs a hook, such as `show` in the browser or a player that hands its state to the game's code between steps; it goes to the engine's owner. The SDK's browser build is there, as the engine's lockstep uses it.
4. **Accounts.** Built, 2026-12-02, on the engine's one sign-in and hub (A125): a player signs in once with the engine's account, SpacetimeAuth's, and that identity is their truck on any machine; their name is the hub's. The module admits only the engine's client or an issuer its owner trusts. The game's own boards and saved progress are still its tables.
5. **Zoom.** The camera moves and does not zoom, so a view that pulls back at speed, as in GTA, cannot be drawn.
6. **More than one palette.** One `palette.txt` of 32 colors: four palettes, a day and night cycle or a look for each city need either colors drawn from code, or something new.
7. **A body that turns.** A `Body` is a box that never turns, and a truck is long and turns freely. A small box at the cab, or the `physics` crate's turning bodies, are the choices today; the first is cheap and lets a trailer's corner pass through a wall. Step 2 does it in the game, 2026-11-30: `src/collide.rs` pushes the truck's whole turned box out of upright rectangles. Step 3 gives it the city's solids: each building's footprint, a rectangle a little inside its cells, found from the cells under the truck by an index the game keeps. A footprint inside its cells, rather than the cells themselves, keeps two buildings side by side apart, so a truck that scrapes along a row of them never catches on the seam between two. A turned box against a map's cells in the engine would serve the next game too, and would need the same care at seams.
8. **A trailer.** The `physics` crate has no joints (`docs/physics.md` lists them as waiting for a game that asks), so a truck that bends between cab and trailer is the game's own arithmetic, a trailer towed behind a hitch point, or a new piece of the engine.
9. **Touch.** The web page has no touch controls, so no phones.
10. **Fonts.** One 8 × 8 font.
11. **A city drawn as vector art from a map.** `d.tiles` draws a map from sprites and pixel ground, which a window cannot scale. Step 3 draws the city in the game, 2026-11-30: `src/city.rs` works out blocks, buildings, parks and roads as rectangles from the map's cells once, and draws what is in view with the vector commands. Making a frame's list from about 40,000 rectangles, 35,000 of them painted lines, takes 0.1 ms, so nothing more is needed from the engine yet. `cargo sim assets` draws a map on its sheet at its own size, so the map's `cell 2 2` is the sheet's size and the game's 64 pixels a cell are its own constant; a map whose cells differ in the world and on the sheet would need the engine.
12. **A fast `clear` and `rect`.** Built in the engine 2026-11-30, the day step 1 found it. On 1280 × 720 `d.clear` took 4.1 ms and now takes 0.4 ms, and an opaque `d.rect` is as fast. The game draws its large rectangles with `d.rect` again. Left over: a translucent `d.rect` is still filled a pixel at a time, which costs the 21 building shadows 0.8 ms, so those are `d.round_rect` with no radius.
13. **A frame's time on screen.** Built in the engine 2026-11-30 (A109): F3 in `cargo play` and in the shipped player shows how long a frame takes to draw and to step, and the frames a second, so a friend can read off what their machine does.

## Build plan

Each step ends with something that runs and a check. A step is roughly a session; the status at the top of this file says which is in hand. Commit after every step that works.

0. **The project.** Done 2026-11-29: this repository, from the engine's template.
   Done when: `cargo test` and `cargo lint` pass, and `cargo play` shows the cleared canvas.
1. **One street screen.** Declare the canvas, put one palette in, and draw the street mockup with the engine's commands: road, sidewalks, a park, a dozen buildings, parked cars, one truck. No driving.
   Done when: the owner has looked at it in `cargo play` and chosen the style, and the frame's draw time is known in a release build and in the browser, with twice the shapes of the mockup on screen.
   Done 2026-11-30: built and measured in both styles and all four palettes, and the owner chose top-down.
2. **Driving.** One truck on an open lot with a few solid blocks: throttle, brake, reverse, steer, grip, and a camera that follows. Every number in `tuning.toml`.
   Done when: tests show it speeds up, stops, turns and slides, and never ends inside a block; fuzz finds nothing; and the owner has driven it and tuned the feel.
   Built 2026-11-30, with the tests, and fuzz finds nothing. Waiting on the owner's drive and tuning.
3. **The city as data.** The map file, written by a script: a grid of roads with a few long avenues, blocks of buildings, 6 DFs and 6 RFs far apart. The game draws the city from it, and a minimap.
   Done when: `cargo sim assets` shows the whole map, the truck can drive from one corner to the other, and an invariant holds that no truck is inside a building.
   Built 2026-11-30, with the tests: all three hold. Waiting on the owner's look.
4. **Routes.** The distance field from a destination over the road cells, a route's length, and the GPS line.
   Done when: tests give the right length on a small hand-made map, and `--overlay` shows the field.
   Built 2026-11-30, with the tests: both hold.
5. **Auto-steer.** A driver that turns the route into an `Input`: steer toward the route ahead, slow for a corner.
   Done when: a test drives from every DF to every RF with no input from a player, each within a bound of time.
   Built 2026-11-30, with the test: all 36 arrive within their bound.
6. **The delivery loop.** DFs make goods, type A or B, with a rarity roll. Drive onto a DF to pick up and onto an RF to drop off; type B shows its one RF in its color. One load at a time. Goals for the first pickup and the first delivery.
   Done when: a route to the first delivery is in `scripts/routes/` and `cargo test` replays it, and the currency goes up.
   Built 2026-12-01, with the tests: both hold.
7. **Rewards, the board and tuning.** The reward formula, the neglect bonus and the driver multiplier, all from `tuning.toml`. A delivery board lists the loads with pay, distance and estimated time. The HUD shows currency, the load and its destination.
   Done when: short routes take 1 to 2 minutes, and each term of the formula has a test.
8. **Bots.** 3 to 5 bot trucks drive with the auto-steer driver, pick one of the 4 closest DFs at random, and take goods from the same DFs as the player.
   Done when: 108,000 frames, 30 minutes, run headless with every invariant held, one of them that no bot stands still for long, and goods at neglected DFs gain value.
9. **Stats, and a save.** Currency, total distance, lifetime earnings and the count of deliveries are in the state and on a stats panel. The save waits on the engine, gap 1.
   Done when: the stats are right in a test, and, once the engine can, a reload keeps them.
10. **Playtest.** `cargo ship`, the web zip on itch.io, and the link to 2 or 3 friends. Ask what was fun, what was boring, and how long deliveries felt.
    Done when: there is a short list of changes, and it is known whether longer routes stay fun.

## Step 1: what was built and what it costs

Built 2026-11-30, and the owner chose the top-down style the same day. The street is the flat mockup's own layout, 1280 × 800, as data in `src/street.rs`: 6 blocks, a park with a pond, 2 lots, 21 buildings, 27 trees, 15 cars and 6 trucks. Both styles draw that same data, from `src/look.rs`, so the top-down screen is the flat one's buildings with a height, not the top-down mockup's own, taller ones. All of it is drawn from code with colors from `tuning.toml`, so all four palettes work and a palette is one value in the state.

A draw command here is one rectangle, polygon or ellipse: each lane dash is one, which the mockup counts as one path for a whole line. The flat street is 303 commands and the top-down one 560.

Times are for one whole frame, on the owner's desktop, 8 threads and an RTX 3070, on the engine at `ba33bdf`. Native is `tests/draw_time.rs` in a release build, the middle of 31 frames. A frame at 60 a second has 16.7 ms.

Native, by the size the window draws:

| Street drawn | Flat, 1280 × 720 | Flat, 1920 × 1080 | Top-down, 1280 × 720 | Top-down, 1600 × 900 | Top-down, 1920 × 1080 |
|---|---|---|---|---|---|
| once, the mockup | 1.6 ms | 3.2 ms | 2.1 ms | 3.4 ms | 4.1 ms |
| twice | 2.8 ms | 5.5 ms | 3.8 ms | 5.8 ms | 7.0 ms |
| four times | 5.3 ms | 10.0 ms | 7.2 ms | 10.6 ms | 13.2 ms |
| eight times | 10.2 ms | | 14.0 ms | | |

In the browser: the page of `cargo ship web` in Chromium 156, the middle of about 150 frames, timed inside the page's animation callback, so with the step and the copy to the screen. A page of 1366 × 768 draws the canvas's 1280 × 720; one of 1920 × 1080 draws 1920 × 1080.

| Street drawn | Flat, page of 1366 × 768 | Top-down, page of 1366 × 768 | Top-down, page of 1920 × 1080 |
|---|---|---|---|
| once, the mockup | 3.4 ms, 60 fps | 4.1 ms, 60 fps | 6.3 ms, 60 fps |
| twice | 5.0 ms, 60 fps | 6.5 ms, 60 fps | 10.4 ms, 60 fps |
| four times | 8.0 ms, 60 fps | 11.1 ms, 60 fps | 19.2 ms, 52 fps |
| eight times | | 20.3 ms, 48 fps | |

- The top-down street has room for about four times the mockup's shapes on the canvas, and three times at 1920 × 1080, in the browser on this machine.
- 1920 × 1080 costs about twice the canvas, natively, and 1.5 times in the browser. A window of 2560 × 1440 draws 1920 × 1080 too, since that is `WINDOW_DRAW_MAX`, and the rest is stretched.
- The browser's frame is 1.5 to 2 times the native one.
- Where the time goes, native, one top-down street on the canvas, over a `clear` of 0.4 ms: blocks and park 0.2 ms, buildings 0.7 ms, trees 0.4 ms, all 21 vehicles 0.1 ms. A truck that has turned costs the same as one that has not.
- Before the engine's fast fills of 2026-11-30 the same frames took 7.7 ms flat and 12.0 ms top-down natively, and 11.4 ms and 17.1 ms in the browser: top-down was over a frame's time there with the mockup alone. The `clear` was 4.1 ms of each.
- These are from a fast desktop. A friend's laptop is not measured: F3 shows it on theirs.
- Not looked at: the web page in Firefox or Safari, and the window in fullscreen as a person sees it, which is the owner's look. The frame at 1920 × 1080 and 1600 × 900 was looked at as `--window` shots.

## Step 2: what was built

Built 2026-11-30.

- **The truck** is one rigid box of 60 × 22, cab and trailer, drawn as the step-1 truck. `truck::drive` is the one function that moves a truck a step from an `Input`, as "Rules for the code" asks, so the auto-steer and bots will drive by it too. It is the kart toy's model with four changes. The throttle and reverse fill the speed up to their most and no further, `max_speed` and `max_reverse`. Drag and a constant `roll` slow it first, so a truck that coasts stops, in about 5 s from 230 pixels a second. It turns about its rear wheels, `pivot` pixels behind its middle, so the cab swings and the back follows; 0 turns it on the spot like the kart. And the handbrake, `a`, lowers the grip to `handbrake_grip` and slows it by `handbrake`, for a slide.
- **Grip and slides.** Each step the truck loses `grip` of its sideways speed a second; what is left is the slide. A slide past `skid_speed`, or the handbrake past it, leaves skid marks from the rear wheels: up to 480 steps of them, eight seconds, the oldest going first, drawn as one translucent line a wheel.
- **What stops it** is its whole box against every building's footprint and four walls at the lot's edge, in `src/collide.rs`: the four axes of separation between a turned box and an upright rectangle, and the shortest way out. The truck is pushed out of each solid it overlaps and loses its speed into it, keeps `bounce` of it, and scrapes along the wall at `scrape`. Up to four passes; if it is still wedged it stays where it was the step before, stopped. So it never ends inside a solid, which is an invariant checked after every step. A hit at `bump_speed` or more is the event `bumped`. This takes the place of the default of a small box at the cab with `map.move_body`, which lets the trailer's corner pass through a wall (gap 7), and needs no map, which step 3 brings.
- **The view** leads the truck by `look_ahead` seconds of its velocity and catches up by `follow` of the way a second, and stops at the lot's edge.
- **The lot** is `src/lot.rs`: asphalt with rows of bays and two dashed lines that show the speed, nine top-down buildings on six blocks, three grass islands with trees, a dock marker for step 6, and a sidewalk round the edge. Buildings are solid and nothing else is; grass and sidewalks cost nothing yet, an open question. Buildings, trees and the truck are drawn back to front by where each meets the ground, so a roof hides a truck north of it.
- **The HUD** shows the lot and palette, the speed in pixels a second at text scale 4, and the keys.
- **Tests:** `tests/driving.rs` that it speeds up to its most and no further, coasts to a stop, brakes sooner and then reverses, steers only while it rolls and the other way in reverse, turns about its rear wheels, slides on a hard turn and more with the handbrake or less grip, leaves skid marks and keeps at most 480, stops at a building's face with a bump, is never inside a solid when driven into corners and steered against walls or round the lot for a minute, and keeps its heading in range. `tests/lot.rs` that the buildings stand on blocks apart, that the start, dock, islands and trees are clear, what is drawn and in what order, that the view keeps the truck on screen and stops at the edge, the palettes, the tuning, and that every frame scales.
- **The cost:** top-down, natively, 1.3 ms a frame on the canvas, 2.2 ms at 1600 × 900 and 2.4 ms at 1920 × 1080; flat 1.1 ms on the canvas.
- **First numbers,** for the owner to tune: top speed 340 pixels a second, 0 to top in about 3.5 s, braking from 230 to a stop in half a second, reverse to 110, full steer 2.2 radians a second from 120 pixels a second, grip 6.

## Step 3: what was built

Built 2026-11-30.

- **The map** is `assets/city.map`, 200 × 200 cells, written by `python scripts/make_city.py` from a seed, the same file every time. Its kinds: `road`; `ground`, a block's own ground; `park`, and `tree`, a park cell with a tree on it; `water`, solid; `lot`; one kind of building for each family of tones, `terracotta`, `sand`, `teal` and `lilac`, solid; `warehouse`, solid; and the yards, `pickup` and `dropoff`. The start is a spawn on the road.
- **The script** lays a grid: a street of one cell round the edge, blocks 4 to 7 cells wide and 3 to 5 tall, a street of one cell between them and every fifth an avenue of two. About one block in 14 joins a neighbor across a street, never across an avenue. 12 blocks large enough become sites, each picked as far as it goes from those picked before, starting in the middle, pickups and drop-offs in turn: a warehouse with a yard two cells deep along one side, open to the street. Of the rest, about 7 in 100 are parks, with a tree on 4 cells in 10 and a pond in the larger ones, as are half the joined blocks; 6 in 100 are half parking lot; and the rest are cut into buildings of 2 or 3 cells a side, no two of one family side by side, one in 10 left as a courtyard. Today that is 1,060 blocks, 3,660 buildings and 1,240 trees, and 36% of the cells are road.
- **The city in the game** is `src/city.rs`. A cell is 64 pixels, so a street is 64 pixels of asphalt and an avenue 128, against the mockups' 64 and 112, and the city is 12,800 pixels a side, the design's first scale. Worked out from the map once: each block, every rectangle of cells that is not road, with a sidewalk and curb of 16 pixels inside its cells; each building's footprint, 6 pixels inside its cells and its block's ground, with a height from 6 to 16 and a roof from a hash of its cell, and a warehouse in the color of its yard; the parks, ponds, lots and yards; a tree on each tree cell, moved and sized by a hash; the road as straight bands, with lane dashes, an avenue's center line and its four lanes, and a crosswalk wherever a band meets a crossing one; and the lines of the parking bays. A map whose blocks or buildings are not rectangles is an error that says where.
- **What stops the truck** is every building's and warehouse's footprint, the ponds, and walls round the city. A step meets only the solids on the cells round the truck, by an index from each cell to its solid. Parks, lots, yards and sidewalks are driven on, as before.
- **The state** holds the city as its map alone, so a snapshot is the map's rows, and the rest is made again when a state is read back. A step takes 0.01 ms; a copy of the world 0.25 ms, which the engine makes for a bookmark or a rewind, not every frame.
- **The sites** are numbered DF 1 to 6 and RF 1 to 6, north first. Each yard has its edge, a ring and a label in the pickup or drop-off color, and the HUD names the yard the truck is in. Today the pickups lie more to the north and the drop-offs more to the south, and every two sites are more than 2,500 pixels apart.
- **The minimap**, 200 pixels a side in a frame at the top right, is the city in its sidewalk color, with the road bands, parks and ponds, a dot for each site, the view as a box, and the truck. It is about 300 commands, drawn every frame, of a frame of about 800.
- **Tests:** `tests/city.rs`, that the city is made from its map with 6 sites of each kind; that every building is on its block's ground, at least 90 pixels a side, with nothing solid within 4 pixels; that every road cell is in a straight band, and two avenues each way cross the whole city; that the sites are far apart and their yards and the start are clear; that the trees stand on tree cells; that the state holds only the map and a state read back has the same city; that a map with a block or a building that is not a rectangle, or no start, is an error; that a careful driver goes from the top-left corner to the bottom-right one, along the top, down an avenue and along the bottom, in under two minutes and never inside a solid, and that a minute of every kind of driving keeps out of them too; and the view, the drawing in both styles, the markers, the order things are drawn in, the palettes, the tuning and that every frame scales, as for step 2.
- **The cost:** top-down, natively, 1.9 ms a frame on the canvas, 2.9 ms at 1600 × 900 and 3.4 ms at 1920 × 1080; flat 1.6 ms on the canvas. That is about the street of step 1, with the minimap besides. Measured while a fuzz ran beside it.
- **Not done:** the minimap shows the whole city and does not open larger, and nothing on it is a route yet; the owner has not looked at the city in `cargo play`.

## Step 4: what was built

Built 2026-11-30.

- **The fields.** When the city is made, each of its 12 sites gets the engine's distance field from its yard's cells over the `road` kind, to the four sides: how many steps each road cell is from the yard. Nothing else is in it, not a lot, a park or another site's yard, so a route keeps to the road. The 12 take 10 ms to make with the city, and its copies share them, so a copy of the world costs no more.
- **A route** (`City::route`, in `src/route.rs`) walks down the target's field from the cell a point is on, a cell a step nearer each time, and keeps going the way it goes while that is as short as any other, so it turns only where it must; where two ways are as short from the start, it takes the one the truck faces. The engine's own `step_from` tries up, then left, first, and so would jog at every crossing a route could turn at. A truck off the road, in a yard, a lot, a park or on a sidewalk, first finds the road through the cells round it where nothing solid stands, at most 6 steps, and takes the cell with the fewest steps to it and from it; it stops at the first road cell, so it never cuts across a lot from one street to another. A route takes about 8 µs.
- **A route's length** is in cells, the `L` of the reward formula. `City::route_length(from, to)` counts the steps out of the first yard, along the road and into the other, from whichever cell of the first yard is nearest. Between the 6 pickups and 6 drop-offs of today's city it is 77 to 381 cells, 183 in the middle.
- **The GPS.** The state holds a target, `DF 1` at the start, and Enter picks the next: DF 1 to 6, RF 1 to 6, none, and round. A line 10 pixels wide in the target's color, translucent, runs on the road from the truck through the middle of each cell where the route turns to its last cell, in the yard; the minimap draws the same line, and the target's dot larger in a ring; and a HUD label under the title says `GPS RF 3 - 84 CELLS`, or `NO ROAD NEAR` where there is none within reach. `target_yard` is a goal for `cargo sim search`, and an invariant holds that the target is a site of the city. This stands in for the delivery board of step 7, which will set the target.
- **The overlay.** `--overlay` draws the target's field in the cells in view: an arrow from each road cell toward the engine's `step_from`, its distance, and each yard cell outlined, every command tagged `field` with its cell's distance. It draws only what is in view, a few hundred commands, where the engine's `d.debug().field` draws every cell of the map, 40,000.
- **Tests:** `tests/routes.rs`, on a map of 10 × 7 cells whose distances are counted by hand in the test: the field's distance at the yard, beside it, along a street and at the start, and none off the road; the route from the start, its 12 cells and its two turns; the way the truck faces where two ways tie; from a yard and a sidewalk to the road, not through a warehouse; the length from one site to the other each way, 8; no route from the middle of a park 15 cells wide, or to a yard a pond and its warehouse wall off. In the city: every pickup reaches every drop-off by a length near the cells between them, and the same each way within 2; from over 4,000 road cells to each of the 12 sites, a route walks down the field cell by cell to the yard; Enter's order and its events; the line, the minimap's route, the label and the field drawn, and none of them with no target; the line's straight legs from the truck into the yard; the goal and the invariant. `tests/city.rs`'s check that every frame scales now draws the GPS line too.
- **The cost:** top-down, natively, 2.0 ms a frame on the canvas and about 4 ms at 1920 × 1080; a step 0.07 ms.
- **Not done:** the owner has not looked at it in `cargo play`.

## Step 5: what was built

Built 2026-11-30.

- **The driver** is `src/driver.rs`: `Driver::input` takes the truck and its route and gives the `Input` for the step, which `truck::drive` then moves the truck by, as it does the player's keys. So the auto-steer drives by the truck's own rules, slides and all, and the bots of step 8 can use the same driver. It steers toward a point on the middles of the route's cells, `look_ahead` pixels ahead and `look_ahead_time` seconds of its speed more, pressing left or right while the way is more than `slack` off. It keeps to `cruise` on a straight and to a speed from which half its brake brings it to `corner` at each turn ahead and to a stop at the middle of the yard's first cell. Where the way is more than a quarter turn off it slows to a crawl, and where it is behind, it stops and backs up with the wheel turned the other way, so the nose swings round, for up to `back_up` seconds. Slower than `stuck_speed` for `stuck_time` while it means to move, it backs up the same way: a three-point turn in a street of one cell, as many points as it takes. All of it is the `[driver]` table of `tuning.toml`.
- **The controls.** X (`b`) turns the auto-steer on and off, as the design suggested, and Up, Down, Left, Right or the handbrake take the wheel back as they are pressed. It drives to the GPS's target and holds the truck still in the yard, keeping the wheel until a new target; with no target, or no road near, it brakes to a stop and does not reverse. The HUD's GPS label reads `AUTO` for `GPS` while it drives. The palette moved to the digit keys, 1 to 4 for the four, for which the game reads the keys (`Game::KEYS`, A94). The brake lights show the brake the truck drove by, the auto-steer's or the player's.
- **How it drives.** From the middle of each pickup's yard, facing east whichever way the yard opens, to each drop-off: all 36 arrive, in 20 to 87 seconds, about 280 pixels a second over the whole way, with 2 bumps in all. Over its longest drive it steers on 6 steps in 100 and changes side about once in a second and a half, so it does not weave.
- **Tests:** `tests/autosteer.rs`: from every pickup to every drop-off with no input, each within its route's length at 200 pixels a second and 10 seconds more, never inside a solid; on the hand-made town of `tests/routes.rs`, facing west on a street a cell wide with its way east, it backs up and gets there within 20 seconds, and facing its way it gets there with no bump and stays stopped in the yard; X on and off and each driving key taking the wheel, with their events; with no target it brakes to a stop and shows its brake lights; and a run with it is the same every time. `tests/city.rs`'s palette test presses 1 to 4.
- **Not done:** the owner has not watched it in `cargo play`. It keeps to the middle of a street, where a lane would look more like a driver, and it does not slow for anything but turns: there is nothing else on the road yet.

## Step 6: what was built

Built 2026-12-01.

- **The goods** are `src/goods.rs`. Each pickup has a dock with at most one load waiting; all six have one at the start. A load is type B, for one drop-off picked at random, `b_chance` of the time, 35%, and type A, for any drop-off, otherwise; its rarity, `r`, is rolled from 0 up to `rarity`, 0.15, when it is made, and the step it was made on is kept for step 7's neglect bonus. Once a load is taken the dock makes the next after `restock` seconds, 20. All of it is the `[loads]` table of `tuning.toml`. The state holds the docks, the load on the truck, the money, the count of pickups and deliveries, and the last delivery, in `World::goods`.
- **Loading.** A truck whose middle is in a pickup's yard, with its trailer empty and slower than `load_speed`, 40 pixels a second, takes the load there; one in the yard of a drop-off that takes its load, any for type A and its own for type B, delivers it. So it is "drive onto it and stop", the design's first choice of the open question. The title at the top left says what the yard does: `DF 2 - STOP TO LOAD`, `TRUCK FULL`, `NEXT LOAD IN 12 S`, `RF 3 - THIS LOAD IS FOR RF 1`, `PAID $164`.
- **The pay** is `base × L × m_type × (1 + r)`, rounded, with `L` the road route from the load's pickup to the drop-off it is delivered at, in cells: `base` 1, `pay_a` 1, `pay_b` 1.6. A type A load is paid by the drop-off the driver picks, the provisional answer to the open question. Step 7 adds the neglect bonus and the driver multiplier. Today a delivery pays about 80 to 700.
- **The GPS** turns by itself after each: from a pickup to the load's drop-off, or for type A the nearest by road; from a drop-off to the nearest pickup with a load waiting. Enter still picks any site. So the auto-steer, which keeps the wheel when the target changes, drives the whole loop on its own: from the start, DF 1 at 51 s, RF 1 at 80 s for $92, DF 4, RF 1 again at 128 s. It is what a bot of step 8 will do.
- **The look.** A load waits as a crate of 30 pixels on its pickup's marker: plain cardboard, the sand family's face, for type A, and for type B the color of its drop-off. Each drop-off has its own color, the goods colors in order, RF 1 coral to RF 6 rose, and a crate of 22 pixels of it on its marker, so a colored crate says where it goes. The truck's trailer has a stripe in its load's color, and none when empty. The HUD has the money at scale 4 left of the minimap, `+$92` under it for four seconds after a delivery, and a third label, `LOAD B TO RF 2 - $164`, with a dot of the load's color, or `EMPTY - LOAD AT A DF`.
- **Why crates and not rings.** A ring of RF 1's coral round its marker read as a pickup, whose marker is coral; and a type A load in the drop-off color matched RF 3's teal. Shapes keep the two apart: a ring is a site's kind, a crate is goods.
- **Goals and routes:** `first_pickup` and `first_delivery`, with a route to each in `scripts/routes/`, replayed by `tests/deliveries.rs`. Each is the auto-steer's drive from the start, `b` and then no input, kept as the replay of `cargo sim run --input "b wait:N"` with its goal: a search of random buttons does not drive 3,000 frames down a road.
- **Tests:** `tests/deliveries.rs`, on a town of 10 × 7 cells with one pickup and two drop-offs: a load at every pickup at the start and about a third type B over 200 seeds; a stopped truck takes the load and the GPS turns to the nearer drop-off, or a type B's own; the next load is ready 20 seconds later to the step, and the title counts it down; a truck too fast or full takes nothing; a type A load paid by its length at either drop-off, the money, the `+$` for four seconds; a type B load refused at the wrong drop-off and paid at its own; the formula; the crates, badges, stripe and HUD drawn; in the city, the auto-steer making two deliveries with no player in six minutes; a load out of place failing the check; a run the same every time and going on from a snapshot; and the routes. The auto-steer's drive from every pickup to every drop-off empties the docks first, so the GPS stays on its drop-off.
- **Not done:** the owner has not played it. There is no delivery board, so the player cannot see what each pickup holds without driving there; the minimap does not show the loads; there is no sound for a pickup or a delivery.

## Traffic: what was built

Built 2026-12-01, at the owner's ask for "more driving": cars that drive themselves to places of their own, properly, on the road. They are the city's cars, not the bots of step 8, which drive trucks for pay.

- **The cars** are `src/traffic.rs`: a `Traffic` in the state, `World::traffic`, with its own `Rng`, so the goods roll as they did. A car is 28 × 14, the mockups' car, drawn by `Look::car` in a building family's roof color, and stands among the buildings and trees in the order they are drawn. All its numbers are the `[traffic]` table of `tuning.toml`.
- **Where they live.** 40 cars, `count`, live within 24 cells, `reach`, of the truck: at the start anywhere there but within 5 cells of it, and after that a car farther than 28 cells and out of view is gone and a new one comes on a road cell out of view. So there are about 4 on a screen wherever the truck drives, without a car for each of the city's 40,000 cells. Over three minutes of the auto-steer's loop about 750 come and go: the truck outdrives them.
- **Trips.** A car drives to a road cell picked at random 8 to 30 cells away, `trip_min` and `trip_max`, and plans the next trip before it gets there, so it never stops for it. A trip is A* over the road cells, within a box round its two ends, with a cost for each cell and more for a turn, so it keeps to a street rather than zigzag; it never turns back but at a dead end, and it ends on a cell from which the road goes straight on.
- **Lanes.** A trip's cells become a line through the middle of the right-hand lane of each run of road: a quarter of a street's width right of its middle, the middle of an avenue's right-hand cell. Where two lanes cross is a corner, where a run of road narrows or widens the lane moves over, and the corners are rounded into bends of up to 26 pixels. A car moves along that line, so it stays in its lane and on the road: a test checks every point of every car's way for three minutes.
- **Speed.** A car keeps to 170 pixels a second, `cruise`, slows for each bend to the speed `lateral` allows round it, and slows and stops for what is on its way ahead: `gap`, 10 pixels, short of a car, and 40 short of the truck, so the truck has room to drive round it. It looks for the truck where it is and where it will be in the next second when the truck crosses its way, so it waits at a crossing the truck is about to take.
- **Who goes first.** A car always gives way to the truck, but for one that is itself in the truck's way and does not face it: that one drives on out of it, and the auto-steer waits for it. Cars that wait for each other in a ring go in turn: in a ring through the truck the car that waits for the truck, and in one of cars alone the lowest id of those that wait only for where the next car will be, not for where it stands; that car still stops short of the other's body. Where each car of a ring has the next one's body on its way, they all go as far as they can without moving into each other, and the one that can slide clear does. Over three minutes the cars move 99% of the time and wait 4.4 seconds at most for another car.
- **Cars never pile up**, since 2026-12-02, at the owner's report of cars stacked on each other round the truck at a crossing. A car that went first in a ring used to ignore the other car altogether, and one at the end of a line that stood still too long let the cars behind go through it, so with the truck across a crossing they drove into each other, up to 20 pixels deep, and pulled apart only when the truck left. Now a car never moves into a car ahead of its middle, as it never moves into the truck: it holds still, but for a touch of 1 pixel, `TOUCH`. A car behind is not held: a car's rear swings out round a bend, and may touch one that follows too close, by under 3 pixels and for a few frames. The per-step check fails two cars more than 7 pixels, half a car's width, into each other. `patience` and going through a car are gone: with cars that never move into each other they changed nothing.
- **The truck and a car.** A car never moves into the truck, nor into a car ahead of it: it holds still. The truck bumps off a car as off a building, by its turned box and not a box round it (`truck::drive_among`, `collide::way_out_of_box`), with a `bumped` event; a car is never pushed.
- **The auto-steer keeps right.** It follows the GPS's route along the right-hand lanes, the same lines the cars keep to (`traffic::route_line`), where it followed the middles of the cells. It slows to keep `follow_gap`, 16 pixels, behind a car on its way or straight ahead of its nose, and backs up when one holds it up for 3 seconds. From each pickup to the next drop-off through traffic it takes 50 to 90 seconds, with no bump into a car in all six (47 to 95, with one, before the cars stopped piling up); the step-5 test, from every pickup to every drop-off, now runs with no traffic, so its bound stays the driver's own, and all 36 still arrive in it. The loop from the start now reaches DF 1 at 61 seconds and RF 1 at 93, and the two routes in `scripts/routes/` were made again, on 2026-12-02 too.
- **Tests:** `tests/traffic.rs`, on a grid of 24 × 12 cells with streets, an avenue and no traffic of its own: a car in the right-hand lane of a street and of an avenue each way, to the pixel; a trip with as few turns as the grid allows and no turning back; a car that stops short of the truck parked in its lane and goes on when it leaves; one that stops behind the car ahead; the truck bumping off a car that stands still and never ending inside it; and a car off the road or inside the truck failing the check. In the city: 40 cars at the start, none beside the truck; three minutes of the auto-steer's loop, every car on the road and its way too, moving most of the time, none stuck for long, and the truck into a car at most twice; the auto-steer from each pickup to the next drop-off through traffic; the truck standing across three crossings for a minute each, cars waiting for it and none more than 3.5 pixels into another; the cars in view drawn and no others; and a run the same every time and going on from a snapshot. The driving tests' open lot and the corner-to-corner drive run with no traffic: they test the truck.
- **Not done:** the owner has not seen it. The cars are not on the minimap. There are no traffic lights or stop signs: cars give way by who is on whose way. At the start the auto-steer, turning round toward DF 1, touches a building at 84 pixels a second: its new line along the lane leaves it less room to turn than the middle of the street did. A car stuck behind the truck parked in its lane waits for as long as the truck stays.

## The semi: what was built

Built 2026-12-02, from the "Truck sprite sheet" of the owner's canvas, at their ask for another vehicle that a player chooses beside the small truck.

- **Two vehicles, three rigs.** `truck::Vehicle` is what a player drives, `Truck` or `Semi`; `truck::Rig` is the box it is now and the table of `tuning.toml` that drives it: `[truck]`, 60 × 22; `[semi]`, 112 × 28 with a trailer; `[bobtail]`, the semi's tractor alone, 43 × 24, as wide as its cab. The rig is part of `Truck` in the state. Each rig is rigid and turns about its own `pivot`, as the sheet says.
- **The trailer comes and goes with the load.** A semi with no load is a bobtail. When it takes a load it hooks a trailer on behind the tractor, and when it delivers it leaves it: the nose stays where it was and the box grows or shrinks behind it (`Truck::rigged`). A bobtail loads only where the trailer has room behind it, no building, pond, city edge or car in its box: the title says `DF 1 - NO ROOM FOR THE TRAILER`, and online it does not ask the server. A rig that does not match the load fails the per-step check.
- **Keys.** 5 changes the vehicle, while the truck is slower than `load_speed` and the other has room where it stands, nose where the old one's was; 6 turns the cab through terracotta, sand, teal and lilac. `vehicle` and `cab` at the top of `tuning.toml` are what the game starts with. Each change is an event, `vehicle_changed` and `cab_changed`.
- **How it drives.** The semi is slower to start and stop than the small truck, tops out at 420 against 500, and turns about a point 12 pixels behind its middle; the bobtail is quick, 480, and tight. The auto-steer reads the rig's table, and holds a long rig's nose as near its line as the small truck's: its `slack` is the small truck's, less for a longer rig. Without that a loaded semi in the lane by the city's west edge, 2 pixels from it, rubbed along it at 54 pixels a second. From every pickup to every drop-off with no traffic, the small truck takes 1,685 seconds in all with 4 bumps, the loaded semi 1,772 with 6, and the bobtail 1,607 with 17. The loop from the start through traffic, `cargo sim run --set vehicle=semi --input "b wait:9000"`, takes DF 1's load at 57 seconds and delivers it at 93, against 55 and 86 for the small truck; each delivers twice in 150 seconds. With a semi's first numbers, accel 70, turn rate 1.5 and pivot 24, it topped out at 184 pixels a second, under the auto-steer's 200, and took 17 seconds of backing and filling to turn out of DF 1's yard with its trailer on.
- **The look** is the sheet's, part for part, by `Look::semi`, at its size: the tires under the body, the trailer, the sleeper in the cab family's face tone, the cab and hood in its roof tone, fenders in its deep tone, the windshield in ink, ochre marker lights, headlights, and red tail lights. The freight is `goods::freight`, by the pickup the load came from: DF 1 and DF 6 a box trailer with a band of the goods color, DF 2 a container all in it, DF 3 lumber on a flatbed strapped in it, DF 4 a flatbed under a tarp of it, DF 5 a tank banded in it. The bobtail shows the plate the trailer sits on. The colors the sheet gives every palette are `[semi_colors]`, and each palette has `trailer_shade` and `trailer_deep`. In the top-down style it has a shadow, as the buildings and the small truck do. Every part is a polygon, so a window draws it at its own size.
- **Online.** The server holds every pose to the fastest rig's top speed (`Tuning::top_speed`), so a semi's poses pass, and a semi's client hooks its trailer on when the server puts a load on it. The server's `truck` table has a `vehicle`, `Truck` or `Semi`, which a player's client sets with the reducer `set_vehicle` whenever the row says another than it drives: on joining and after the key 5. A player's bot drives their truck as it is; a truck no player has is a bot's, a semi when its id is odd (`bot_vehicle`). Every client reads each truck's vehicle into its `Remote` and draws it as `Rig::of(vehicle, loaded)`, a semi with its trailer of the load's freight and a bobtail without, and stands it by that rig's half, so a loaded semi's trailer is in front of what is behind it. The column is last and has a default, so publishing it over a database that has none is an automatic migration on SpacetimeDB 2.16.3: no data goes, its trucks start as small trucks, and each bot takes its own at its next site; the publish disconnects every client, so it asks `--break-clients`. That was tried on a scratch database on this machine, and `cargo online-check` ran on it, where BO changes to the vehicle his truck on the server is not and ADA sees it.
- **Tests:** `tests/semi.rs`, on the town of `tests/deliveries.rs`: the boxes and the nose kept as the trailer comes and goes; each rig's table and the server's bound; the key 5 when slow and not when driving; no room for the trailer, to change or to load, and the title; the key 6 through the four colors, drawn; loading and delivering, the trailer on and off; the check of a rig against its load; the freight of each pickup; each freight drawn in the load's color and the bobtail with no trailer; every part scaled for a window in both styles; online, the trailer on and off with the server's load; and a run in a semi the same every time and going on from a snapshot. `tests/autosteer.rs` drives a loaded semi and a bobtail from every pickup to every drop-off. The two routes in `scripts/routes/` were made again, as their tuning had no `[semi]`; the small truck drives them as before.
- **Not done:** the owner has not seen it or driven it. The flat style draws the semi as the top-down does, without the shadow. The module with the `vehicle` column is published on Maincloud as `clanker-friendshipping`, 2026-12-02; a local `friendshipping` made before it needs the command in `docs/online.md`, with `--break-clients`. A remote truck's cab is still its id's color (`cab_of`), not the one its player picked with the key 6. The semi pays as the small truck does.

## Later phases

| Phase | Name | What it adds |
|---|---|---|
| 1 | Single-player prototype, this plan | One truck, one map, 6 DFs and 6 RFs, a few bots. Runs in the browser with no server. |
| 2 | Multiplayer on one server | 2 or 3 friends drive at once, and bots run on the server. Waits on gaps 2 and 3. |
| 3 | Accounts and saving | Offline bot earnings and the currency cap for each account. Sign-in is built on the engine's account (gap 4). |
| 4 | Friends test | 10 to 15 invited players, 20 to 40 trucks, cosmetics shop, shared bank and leaderboards. |
| 5 | Expansion | Three connected cities, 10 to 20 minute routes, goods type C, stop signs and stop lights. |

Each phase should be playable before the next one starts. On this engine the server is SpacetimeDB (A97), which also holds what the first draft gave to a database: accounts, banks, stats and leaderboards. Where it runs is open.

## Open questions

About the game, from the first draft where they still apply:

- [ ] Does auto-steer pay the same as manual driving, and does it need the GPS purchase?
- [ ] For type A goods, is the reward set at pickup, or at drop-off from the RF the driver chooses? Step 6 pays it at drop-off, by the RF chosen.
- [ ] Can trucks block or bump into each other?
- [ ] Is pickup and drop-off done by driving onto the spot, or by stopping and pressing a button? Step 6 loads a truck that stops in the yard, under `load_speed`, with no button.
- [ ] Should earnings over the currency cap flow into the shared bank?
- [ ] How should stop signs and stop lights work for bots? The traffic has none: a car gives way to what is on its way, and the truck goes first.

New with free driving:

- [ ] What does leaving the road cost: nothing, a lower speed on grass and sidewalks, a fine, damage to the cargo?
- [ ] What does hitting a building or a parked car cost? Or a car of the traffic: today the truck bumps off it, and nothing more.
- [ ] Is there a handbrake, or does a drift come from speed and steering alone?
- [ ] Does the truck bend between cab and trailer, or is it one rigid shape? The owner's semi sheet says rigid, and the semi is built so.
- [ ] What does the semi give for its size? Today it drives slower and needs more room, for the same pay as the small truck.
- [ ] Is a route's distance for the reward still the road route, when a truck may cut across a lot?
- [ ] Do bots stay on the road and in a lane? A bot that drifts across a park looks wrong; one that never does is easy to tell from a player. Since the traffic, the auto-steer keeps to the right-hand lane, as the cars do.

About the look and the build:

- [x] Which style: flat vector or the three-tone top-down one? Top-down, the owner's choice, 2026-11-30.
- [ ] What is the weakest machine and browser that must hold 60 frames a second? Step 1's times are from a fast desktop; F3 shows a frame's time on any machine. `WINDOW_DRAW_MAX` comes down if that machine cannot draw 1920 × 1080.
- [ ] Does the city use the top-down mockup's taller buildings? Step 1 gave the flat mockup's buildings a height, which is shorter.
- [ ] Which palette first, and is a change of palette, by city or by time of day, wanted in the prototype?
- [ ] The scale: the mockups' 60-pixel truck on a 1280 × 720 canvas, or smaller trucks and more city in view? With 64 pixels a cell the city's routes are 16 to 81 seconds at 300 pixels a second, short of the design's 1 to 2 minutes for a short route: a larger city, larger cells, a slower truck, or the three cities.
- [ ] Is the minimap a radar in a corner, as in Rally-X, or a whole map that opens? Step 3 has the whole city small in a corner.
- [ ] Is the GPS line always there, or only once bought, as the design has it? Step 4 shows it whenever there is a target.
- [ ] Is the city's grid too regular? Step 3's streets meet at right angles, with blocks joined here and there; curved roads, a river or districts with a look of their own are for the script to add.
- [ ] Should water stop a truck? In step 3 a pond does, as a building does.
- [ ] How many cars, and should they be on the minimap? 40 round the truck give about 4 on a screen. In multiplayer each player would need cars round them, or the traffic becomes city-wide.
- [ ] Should a car stuck behind a truck parked in its lane turn round, or honk?
- [ ] Should the GPS turn to the next site by itself after a pickup or a delivery, as step 6 has it, or wait for the player or the delivery board?
- [ ] The goods colors hold the pickup's coral and the drop-off's teal, so RF 1's own color is the pickup color. Step 6 keeps them apart by shape, a crate for goods and a ring for a site; a set of six goods colors apart from both would be plainer.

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
