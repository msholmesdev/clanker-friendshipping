# Online play

FriendShipping IO's world lives on one SpacetimeDB server that is always on: every truck, the loads at the docks, each player's money and the shared bank. Players come and go; while one is away a bot drives their truck and earns for them at a lower rate. Built 2026-12-01.

It is not the engine's lockstep (A97's shape 2), where every client steps the same world from every player's input. That suits a match that players start and end together; this game is one world that runs for weeks. It is A97's shape 1: the state is tables on the server, and the server checks what each player says they did against the game's own rules.

## How it is split

| Part | Where | What it does |
|---|---|---|
| The server | `server/`, a SpacetimeDB module | Holds the tables. It checks each pose a player sends, loads and unloads trucks in yards, pays by the game's `goods::pay`, restocks the docks, and drives the bots ten times a second. It builds the game crate in, so the city, routes, yards and pay are the same code as offline. |
| The game | `src/online.rs` | Plain data and no network: the other trucks, the server's docks, cargo and money, and the asks to load. `World::online` is `None` offline and left out of the state, so offline states, hashes and replays are unchanged. |
| The client | `online/`, the only crate that names the SpacetimeDB SDK | Connects, joins, reads the server's rows into the `World` each frame, and sends the truck's pose and asks. `cargo online` is a window; `cargo online-check` is two headless clients. |

**Who decides what.** Each client drives its own truck at 60 steps a second, as offline, and sends its pose ten times a second (`[online] send_every`). The server takes a pose only if the truck could have got there since the last one (`slack`, `jump`). The server alone decides loads and money: a truck slow in a yard sends an ask, and the load or the pay arrives back as rows. Other trucks are drawn from their last pose, led on by their velocity for at most `lead` seconds and eased toward it (`smooth`). Trucks do not bump each other, and each client's cars are its own.

**Bots.** `[online] trucks` trucks exist from the start, every one a bot's. A player who joins takes the first one nobody has and keeps it by their token. A bot drives the road route along the right-hand lane at `bot_speed`, from pickup to drop-off: after a delivery it heads for one of the four nearest pickups with a load, at random. Its pay is `bot_pay` of a player's.

## Tables and reducers

| Table | Public | Holds |
|---|---|---|
| `player` | yes | A player's identity, name, truck and whether they are online. |
| `truck` | yes | Owner, name, whether a bot drives it, cargo, money and the numbers for the boards: earned, loads, deliveries, distance, given to the bank. |
| `pose` | yes | Each truck's place, heading, velocity and time, apart from `truck` because it changes ten times a second. |
| `dock` | yes | Each pickup's load, or when its next is ready. |
| `bank` | yes | The shared bank. |
| `bot`, `counter`, `tick_timer` | no | A bot's way, the server's counts and seed, the tick's timer. |

Reducers: `join(name)`, `drive(x, y, heading, vx, vy)`, `pick_up(number)`, `deliver(number)` and `contribute(amount)`. `client_disconnected` hands the truck to its bot, and `tick` runs every `[online] tick` seconds.

## Running it on this machine

1. A SpacetimeDB server, in a terminal of its own: `spacetime start`.
2. Build the module and publish it as the database `friendshipping`:

   ```powershell
   cargo build --release --target wasm32-unknown-unknown --manifest-path server/Cargo.toml
   ```

   ```powershell
   spacetime publish --server http://127.0.0.1:3000 --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm friendshipping
   ```

3. Play: `cargo online --name ADA`, and another window with `cargo online --name BO`. Esc quits.
4. Check it end to end: `cargo online-check` drives one client's truck by the auto-steer to a load and a delivery, and checks the other sees it and that a bot takes over when it leaves. It runs in real time, about 80 to 150 seconds.

`spacetime sql --server http://127.0.0.1:3000 friendshipping "SELECT * FROM truck"` shows the tables. `cargo online` keeps its token in `out/online/NAME.token`; delete it and the next join is a new player, with a new truck.

After a change to the module's tables or reducers, generate the client's bindings again:

```powershell
spacetime generate --lang rust --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm --out-dir online/src/bindings -y
```

A change to `tuning.toml` changes the server too, since the module builds it in: publish again. A publish that changes a table's columns needs `--delete-data`, which empties the world.

## Tests

- `cd server; cargo test`: the server's rules on SpacetimeDB's test datastore: joining, a full server, poses refused, loading and paying in yards, restocking, the bank, the bot's share of pay, and five minutes of bots running the loop.
- `cargo test --test online`: the game's side with no server.
- `cargo online-check`: the two together through a real server.

## Not built yet

- **The browser.** The client is desktop only. The engine's web player steps a `World` it owns, and a game cannot hand it data from outside between steps. The engine needs a hook for that, a proposal for its owner. The SDK has a browser build, which the engine's lockstep already uses.
- **Hosting.** Publishing to a hosted server (maincloud or a VPS) puts a public database on the owner's account, so it is the owner's to do.
- **Sign-in.** A player is their token file; nothing links an email.
- **Trucks bumping each other**, the neglect bonus, the currency cap, the delivery board, cosmetics and the boards. The `truck` table already counts what the boards need.
- **Cheating.** The server checks speed and yards, not walls: a client could drive through a building. That is fine among friends.
