# FriendShipping IO

A game on Clanker Engine, a 2D engine in Rust made for AI agents: everything is code or plain data, and every frame can be run, read, drawn and checked headless. So far one truck drives through a city of 200 × 200 cells read from a map, with a minimap, a GPS line along the road to a pickup or drop-off, an auto-steer that drives it there, the delivery loop: loads to pick up at the pickups and deliver for pay at the drop-offs, and the city's traffic, cars that drive their own trips round the truck on the right-hand side of the road, in the top-down style the owner chose, in four palettes: build step 6, and traffic; and online play on a SpacetimeDB server, on the desktop.

The game is FriendShipping IO, a top-down truck delivery game for a browser. `docs/design.md` is its design and its build plan: read the Status at its top first, and bring it up to date before a session ends.

## Tools

- Clanker Engine, at `../clanker-engine`, used by path. Its guide, `../clanker-engine/docs/guide.md`, is how to make a game with it: read it first. The reference docs it links, and the source of its crates, are there too. Nothing else in that repository is about making a game.
- `cargo sim`, `cargo play` and `cargo ship`, the engine's tools for this game, in `tools/`.
- Rust 1.99.0, pinned by `rust-toolchain.toml`.
- No other crates in the game: a test fails if `[dependencies]` holds anything but `engine` and `serde`.
- SpacetimeDB 2.16.3, the `spacetime` command, for online play: `docs/online.md`. Only `server/` and `online/` name it, never the game.

## The project

- The canvas is 1280×720, `CANVAS_SIZE`, the size of the window, as flat vector art wants. Screenshots are ×1 unless `--scale` says otherwise.
- A larger window draws the frame at its own size, up to `WINDOW_DRAW_MAX`, 1920×1080 (`FILL_WINDOW`, A107 and A108). That holds only while every draw command scales: use `ellipse` for a circle and `stroke` for a line, and no sprite, `tiles`, gradient, noise, light, effect layer or `rect_outline`. One of them and the window shows the canvas stretched, with no error; a test in `tests/city.rs` fails on it, and `cargo sim run --input "..." --shot end --window 1920x1080` shows what a window draws.
- HUD text a player reads at a glance is `d.text_scaled` at scale 4, which is sharp at every window size.
- The engine's `CANVAS` constant is still 320×180: use `canvas_rect(World::CANVAS_SIZE)`.
- The origin is top-left, +x is right, +y is down. Units are pixels and seconds.
- The game steps at a fixed 60 Hz. Frame 0 is the state after `new`, frame N the state after N steps.
- `src/lib.rs` is the game, a `World` that implements the engine's `Game`, whose `NAME` is `friendshipping` and `TITLE` `FriendShipping IO`: the state, the tuning, the events, the camera that follows the truck, and the HUD.
- `src/palette.rs` is the four palettes, `Palette` and `PaletteName`, and a building family's three tones.
- `src/look.rs` is how a block, a park, a building, a tree, a car and a truck are drawn in each `Style`, flat or top-down, from a `Look`: a style, a palette and the goods colors. `round_box` is a rounded rectangle that has turned, for a vehicle. The flat style is still there beside the chosen one.
- `src/truck.rs` is how a truck drives: `drive`, the one function that moves a truck a step from an `Input`, for the player, the auto-steer now and the bots later; its `[truck]` tuning; and its skid marks. The truck is one rigid box of 60×22, cab and trailer.
- `src/collide.rs` is a turned box against an upright rectangle: the shortest way out, by the four axes of separation. The engine's `map.move_body` moves only a box that never turns.
- `src/city.rs` is the city, a `City` worked out from the map `city` once: its blocks, buildings, parks, ponds, lots, the yards of the 6 pickups and 6 drop-offs, trees, the road as straight bands and their painted lines, the solids with an index by cell, each site's distance field over the road, how it is drawn, and the minimap. A cell is `CELL`, 64 pixels. In the state a city is its map alone, made again from it when a state is read. `World::in_city` puts a world in a city of a test's own.
- `src/route.rs` is the way along the road to a site: `City::route` from a point, which walks down the site's distance field and turns only where it must, `City::route_length` from one site's yard to another's, in cells, the `L` of the reward, the GPS line, and the field in the debug layer for `--overlay`. The state holds the GPS's target, a `SiteId`, and no route: a route is worked out where it is wanted.
- `src/driver.rs` is the auto-steer: a `Driver` whose `input` turns a route, as a line along its right-hand lanes, into the buttons a player presses, steering toward a point ahead on it, braking for each turn, for a car on its way and to a stop in the yard, and backing round where the way is behind it, it is stuck, or a car holds it up for 3 seconds; and its `[driver]` tuning. The state holds it while it has the wheel, as `World::autosteer`.
- `src/goods.rs` is the delivery loop: a `Goods` in the state, `World::goods`, with a `Dock` at each pickup holding the `Load` waiting there, type A or B with its rarity roll, the load on the truck, the money and the counts; loading and unloading in a yard, the restock, the pay, `base × L × m_type × (1 + r)`, and its `[loads]` tuning; and the crates drawn at the pickups and each drop-off's own crate, its color, on its marker. After a pickup or a delivery the GPS turns to the next site by itself, in `World::handle_goods`.
- `src/traffic.rs` is the traffic: a `Traffic` in the state, `World::traffic`, of `Car`s that live within `reach` cells of the truck and come and go out of view; each car's trip, A* over the road cells with a cost for each turn, made into a line along the right-hand lane (`lane`, `lane_points`) with its corners rounded into bends (`rounded`), which the car moves along; slowing for bends, for the car ahead and for the truck, and who goes first; and its `[traffic]` tuning. `route_line` makes the GPS's route a line along the lanes for the auto-steer. The truck bumps off a car as off a wall (`truck::drive_among`, `collide::way_out_of_box`), and a car never moves into the truck.
- `src/online.rs` is online play as the `World` sees it, plain data and no network: `World::online`, `None` offline and left out of the state; the other trucks as `Remote`s, led on and eased toward their poses and drawn with their names; the server's docks, cargo and money taken in by `World::apply_shared`, which turns the GPS as offline; and the `Ask`s to load and unload that a truck in a yard puts in the outbox online, where offline it loads itself. Its `[online]` tuning is the server's too.
- `server/` is the SpacetimeDB module, a workspace of its own that builds the game in: the shared world as tables, the reducers that check a player's pose and load, unload and pay by the game's rules, and the bots that drive a truck no player has or whose player is away. `cd server; cargo test` tests its rules on SpacetimeDB's test datastore.
- `online/` is the client, the only crate of the workspace that names the SDK: `Client` connects, joins, reads the rows into a `World` and sends its pose and asks; `cargo online` is its window, through `play::show`, and `cargo online-check` two headless clients through a server. `online/src/bindings` is what `spacetime generate` wrote. `docs/online.md` says how it all runs.
- `src/street.rs` is the street screen of build step 1, the owner's street mockup as data. The game no longer shows it; it stays as the reference for the look, and `tests/draw_time.rs` measures it.
- `tuning.toml` holds the tuning: the style and palette the game starts with, how a truck drives (`[truck]`), how the auto-steer drives it (`[driver]`), how goods come and pay (`[loads]`), how the cars drive (`[traffic]`), how online play goes (`[online]`), how the view follows it (`[camera]`), and every color of the four palettes. The city is drawn from code with those colors. `assets/` holds `city.map`, which `scripts/make_city.py` writes and nobody edits by hand, and `palette.txt`, which is only the colors `cargo sim assets` draws the map in.
- Up is the throttle, Down the brake and then reverse, Left and Right steer, `a` the handbrake, `b` the auto-steer on and off, and `start` the GPS's target: DF 1 to 6, RF 1 to 6, none. Any of the driving buttons takes the wheel back from the auto-steer. The digit keys 1 to 4 pick the palette, so the game sets `Game::KEYS`; scripts write them `2`. The style changes only in `tuning.toml`.
- The buttons are `left`, `right`, `up`, `down`, `a`, `b` and `start`. In the window: arrows or WASD, Space or Z for `a`, X for `b`, Enter for `start`. Game code reads `Input`, never keys.
- The mouse is read only by a game that sets `Game::POINTER`: then `Input` has the left, right and middle buttons and the pointer in canvas pixels, and scripts write it as `mouse_left@120,40`. The guide has the rest.
- `tests/dependencies.rs` checks the dependencies, `tests/world.rs` the assets folder and that a run is the same every time, `tests/driving.rs` how the truck drives and what stops it, on an open lot of its own with no traffic, `tests/routes.rs` the distance fields, routes and their lengths on a small map counted by hand and in the city, the GPS line and the target, `tests/autosteer.rs` the auto-steer from every pickup to every drop-off with no player, its turn round in a narrow street, and handing the wheel back, `tests/deliveries.rs` the loads, loading, the restock, the pay, a type B load refused at the wrong drop-off, the drawing and the HUD on a small map, the auto-steer running the loop with no player, and the routes in `scripts/routes/`, `tests/traffic.rs` the cars' lanes, trips, stopping for the truck and the car ahead, the truck bumping off a car, three minutes of cars in the city that keep to the road and keep moving, and the auto-steer through traffic, `tests/online.rs` online play with no server: the other trucks eased and drawn, the asks in a yard, and what the server holds taken in, `tests/city.rs` the city made from its map, a drive from one corner to the other, the view, the drawing, the minimap and the palettes, `tests/common` maps made by hand for a test, and `tests/street.rs` the step-1 street's drawing. `tests/draw_time.rs` measures a frame, on the canvas and at a window's size, and a step, and asserts nothing: `cargo test --release --test draw_time -- --ignored --nocapture`.
- `scripts/routes/` holds routes to the goals `first_pickup` and `first_delivery`: replays with a `goal`, made from `cargo sim run --input "b wait:N"`, since the auto-steer is the shortest way there. A change that moves the city or the driving can stop them; make them again the same way.
- `Cargo.toml` pins the engine's commit in `[workspace.metadata.engine] rev`, and `.github/workflows/ship.yml` builds the game on GitHub for Windows, Linux and the browser from it.

## Working rules

- Change only this folder. The engine is read-only.
- Check the engine's API against its guide and source, not memory.
- Write tests with the code. A feature without a headless test is not finished.
- Keep tool output short by default, because it lands in an agent's context. Write full dumps to files.
- `cargo test` and `cargo lint` both pass when the work is done.

## Environment

- Windows 11. The default shell is PowerShell.
- The folder is a git repository on branch `main`.

## Commands

- `cargo test`: every test of the game.
- `cargo lint`: clippy on the game and its tools with warnings as errors. It enforces the bans that keep game code deterministic.
- `cargo sim run --input "right:40 right+a:20"`: run a script headless. It prints the frames and the hash, and writes the state, the events and the replay in `out/sim`. `--get PATH` prints one field of the end state, `--events all` the events.
- `cargo sim run --input "right:40" --shot end`: the same with a ×2 PNG of the end frame in `out/sim`. `--sheet every:10` puts up to 16 frames on one sheet, and `--pick X,Y` names every draw command that wrote that pixel.
- `cargo play`: the window, to play. R resets, F3 shows a frame's time, F11 is fullscreen, F12 bookmarks the frame on screen, Esc quits. It applies edits to `tuning.toml` and the asset files as they are saved. An agent that opens it gives it `--out out/test/NAME`.
- `cargo sim assets` draws every sprite and map on one sheet, `cargo sim sound NAME` writes a sound as a WAV and a picture, `cargo sim check` and `cargo sim fuzz` check runs, and `cargo sim search` finds input that reaches a goal. `cargo sim run --help` lists every flag, and the guide has the rest.
- `python scripts/make_city.py`: writes `assets/city.map` from a seed, the same file every time; `--seed` and `--size` change the city. `cargo sim assets` then shows the whole map.
- `cargo online --name ADA`: the game on the SpacetimeDB server at `http://127.0.0.1:3000`, as `spacetime start` runs it, with the module published as `friendshipping`; `cargo online-check` checks two clients through it in real time. `docs/online.md` has the publish and generate commands.
- `cargo ship`: the game for people without Rust, in `out/ship`: a zip for this machine and a zip of the web page for itch.io. `cargo ship serve` plays the web page on localhost, and `cargo ship pin` pins the engine's commit for CI. The guide's "Shipping" has the rest.
