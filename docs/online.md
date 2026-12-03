# Online play

FriendShipping IO's world lives on one SpacetimeDB server that is always on: every truck, the loads at the docks, each player's money and the shared bank. Players come and go; while one is away a bot drives their truck and earns for them at a lower rate, while anyone else is online: the world rests while nobody is. Built 2026-12-01.

It is not the engine's lockstep (A97's shape 2), where every client steps the same world from every player's input. That suits a match that players start and end together; this game is one world that runs for weeks. It is A97's shape 1: the state is tables on the server, and the server checks what each player says they did against the game's own rules.

## How it is split

| Part | Where | What it does |
|---|---|---|
| The server | `server/`, a SpacetimeDB module | Holds the tables. It checks each pose a player sends, loads and unloads trucks in yards, pays by the game's `goods::pay`, restocks the docks, and drives the bots ten times a second while a player is online. It builds the game crate in, so the city, routes, yards and pay are the same code as offline. |
| The game | `src/online.rs` | Plain data and no network: the other trucks, the server's docks, cargo and money, and the asks to load. `World::online` is `None` offline and left out of the state, so offline states, hashes and replays are unchanged. |
| The client | `online/`, the only crate that names the SpacetimeDB SDK | Connects, joins, reads the server's rows into the `World` each frame, and sends the truck's pose and asks. `cargo online` is a window; `cargo online-check` is two headless clients. |

**Who decides what.** Each client drives its own truck at 60 steps a second, as offline, and sends its pose ten times a second (`[online] send_every`). The server takes a pose only if the truck could have got there since the last one (`slack`, `jump`). The server alone decides loads and money: a truck slow in a yard sends an ask, and the load or the pay arrives back as rows. Other trucks are drawn from their last pose, led on by their velocity for at most `lead` seconds and eased toward it (`smooth`). Trucks do not bump each other, and each client's cars are its own.

**Who a player is.** A player signs in once with the engine's account (A125): SpacetimeAuth, the one sign-in of every Clanker game, the launcher and the hub, kept in `account.json` of the system's app data folder (`%APPDATA%\Clanker` on Windows). `cargo online` opens the system's browser on the sign-in when the player is signed out, and refreshes the token by itself after. The token's identity is the player: the same sign-in is the same truck on any machine. Their name is the one they chose in the hub, the launcher's Friends, in capitals and cut to 12; `--name` is used only while the hub has none or cannot be reached. While they play, the hub tells their friends they are in FriendShipping IO, on which database, and that they left when they quit.

**Who the server admits.** `client_connected` refuses a connection whose token is not the engine's client of SpacetimeAuth or of an issuer the database's owner trusts with the owner-only reducer `trust(issuer, audience)`; the owner, who published it, is always admitted. A refused client sees only its connection closed: `spacetime logs friendshipping` says why. The owner is recorded when the database is made, so a database published before 2026-12-02 is published again with `--delete-data`.

**Bots.** `[online] trucks` trucks exist from the start, every one a bot's. A player who joins takes the first one nobody has and keeps it by their identity. A bot drives the road route along the right-hand lane at `bot_speed`, from pickup to drop-off: after a delivery it heads for one of the four nearest pickups with a load, at random. Its pay is `bot_pay` of a player's.

**The world rests while nobody is online.** A database is billed for what it writes and reads (SpacetimeDB's energy), and a world that ticked for nobody wrote about 15 GB a day on Maincloud, 2026-12-03. So `tick` stops itself when it finds no player online, and the next `join` starts it again: the bots stand where they were, and drive on from there as if no time had passed. A tick writes only the poses of the bots on their way: a bot's way is written once, when it sets off, and where it is along it is worked out from when that was (`bot.set_off`). A truck's `distance` takes a bot's leg when it ends, and a player's from the small private `driven` row, at each site and when they go. Five minutes of 20 bots write about 150 bot rows and 130 truck rows, where they wrote 60,000 of each.

## Tables and reducers

| Table | Public | Holds |
|---|---|---|
| `player` | yes | A player's identity, name, truck and whether they are online. |
| `truck` | yes | Owner, name, whether a bot drives it, cargo, money, the numbers for the boards: earned, loads, deliveries, distance, given to the bank; and its `vehicle`, `Truck` or `Semi`, what the others draw it as. |
| `pose` | yes | Each truck's place, heading, velocity and time, apart from `truck` because it changes ten times a second. |
| `dock` | yes | Each pickup's load, or when its next is ready. |
| `bank` | yes | The shared bank. |
| `bot`, `driven`, `counter`, `tick_timer` | no | A bot's way and when it set off, the pixels a player has driven that their truck's row has not taken, the server's counts and seed, the tick's timer, there only while a player is online. |

`owner` and `trusted`, private, hold who published the database and the issuers it trusts.

Reducers: `join(name)`, `trust(issuer, audience)`, `drive(x, y, heading, vx, vy)`, `set_vehicle(vehicle)`, `pick_up(number)`, `deliver(number)` and `contribute(amount)`. A client calls `set_vehicle` whenever its truck's row says another vehicle than it drives, as on joining and after the key 5. A truck no player has is a bot's, a semi when its id is odd. `client_disconnected` hands the truck to its bot, and `tick` runs every `[online] tick` seconds while a player is online: `join` starts it, and it stops itself when nobody is.

## The hosted world

The world is on Maincloud, always on, as the database `clanker-friendshipping`, published by the owner's CLI login on 2026-12-02, so the owner is the one `init` recorded. The engine's hub, `clanker-hub`, is on the same server. A player plays it with

```powershell
cargo online --maincloud
```

which signs in with the engine's account as on this machine. Only the account's tokens are admitted there: the test issuer is on this machine and Maincloud cannot reach it, so `--as NAME` and `cargo online-check` play only on a local server. Its dashboard is `https://spacetimedb.com/clanker-friendshipping`, and `--server maincloud` in place of `--server http://127.0.0.1:3000` runs every `spacetime` command below on it, with `clanker-friendshipping` for `friendshipping`. After a change to the module or `tuning.toml`, build it and publish it there:

```powershell
spacetime publish --server maincloud --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm clanker-friendshipping
```

with `--break-clients` for an automatic migration, as below. `--delete-data` there empties the world every player shares.

## Running it on this machine

1. A SpacetimeDB server, in a terminal of its own: `spacetime start`.
2. Build the module and publish it as the database `friendshipping`:

   ```powershell
   cargo build --release --target wasm32-unknown-unknown --manifest-path server/Cargo.toml
   ```

   ```powershell
   spacetime publish --server http://127.0.0.1:3000 --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm friendshipping
   ```

3. Trust the engine's test issuer, as the owner, so made-up players can sign in on this machine:

   ```powershell
   spacetime call --server http://127.0.0.1:3000 friendshipping trust '"http://127.0.0.1:8765"' '"clanker-test"'
   ```

4. The hub, for names and presence: the engine's `cargo ship hub --server http://127.0.0.1:3000`, run in `../clanker-engine`, publishes `clanker-hub` on the same server and trusts the test issuer there. Without it the game plays, with `--name` for a name and no presence.
5. Play as yourself: `cargo online`, signing in in the browser. Or as two made-up players, in two windows: `cargo online --as ADA` and `cargo online --as BO`. Esc quits. `--hub URI` names a hub on another server than the game's.
6. Check it end to end: `cargo online-check` signs ADA and BO in through the test issuer. It checks that a token of an audience the database does not trust is refused; that the hub, if the server has one, takes ADA's name and her presence; that ADA's auto-steer takes a load and delivers it for pay, that BO sees her near where she drives, that ADA sees BO's truck as the vehicle he changes to, and that a bot takes over when she leaves. It runs in real time, about 80 to 150 seconds.

`spacetime sql --server http://127.0.0.1:3000 friendshipping "SELECT * FROM truck"` shows the tables.

After a change to the module's tables or reducers, generate the client's bindings again:

```powershell
spacetime generate --lang rust --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm --out-dir online/src/bindings -y
```

A change to `tuning.toml` changes the server too, since the module builds it in: publish again. A publish that adds a column to a table is an automatic migration when the column is the table's last and has a `#[default(...)]`, as `truck.vehicle` does: the rows keep their data and take the default. It disconnects every client, so the CLI asks before it, and `--break-clients` says yes:

```powershell
spacetime publish --server http://127.0.0.1:3000 --bin-path server/target/wasm32-unknown-unknown/release/friendshipping_server.wasm --break-clients friendshipping
```

Any other change of a table's columns, one removed, moved or with no default, needs `--delete-data`, which empties the world.

## Tests

- `cd server; cargo test`: the server's rules on SpacetimeDB's test datastore: who is admitted and who may trust an issuer, hub names in capitals, joining, a full server, a player's vehicle and the bots', poses refused, loading and paying in yards, restocking, the bank, the bot's share of pay, five minutes of bots running the loop and the rows they write, the tick stopping while nobody is online and starting at a join, the bots driving on from where they were after it, a bot row of the module before `set_off`, and a truck's distance.
- `cargo test --test online`: the game's side with no server.
- `cargo online-check`: the two together through a real server.

## Not built yet

- **The released game.** It plays alone: the shipped player and the web page step a `World` of their own, and online play is `cargo online`, for those with Rust. The browser and the shipped player both wait on the hook below.
- **The browser.** The client is desktop only. The engine's web player steps a `World` it owns, and a game cannot hand it data from outside between steps. The engine needs a hook for that, a proposal for its owner. The SDK has a browser build, which the engine's lockstep already uses.
- **Trucks bumping each other**, the neglect bonus, the currency cap, the delivery board, cosmetics and the boards. The `truck` table already counts what the boards need.
- **Cheating.** The server checks speed and yards, not walls: a client could drive through a building. That is fine among friends.
