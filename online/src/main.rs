//! `cargo online`: FriendShipping IO on a SpacetimeDB server, in a window.
//!
//! ```text
//! cargo online [--server http://127.0.0.1:3000] [--database friendshipping] [--maincloud] [--hub URI] [--name NAME] [--as NAME] [--scale 1]
//! ```
//!
//! `--maincloud` plays on the hosted world, `clanker-friendshipping` on
//! Maincloud, with the hub beside it there; with neither it and `--server`,
//! the server is the one on this machine.
//!
//! The player signs in once with the engine's account (A125), the one of
//! every game, the launcher and the hub, kept in `account.json` of the
//! system's app data folder: signed out, the system's browser opens on the
//! sign-in. The account is who the player is to the server, so the same
//! sign-in is the same truck on any machine. Their name is the one they chose
//! in the hub, the launcher's `Friends`; `--name` is used only while the hub
//! has none or cannot be reached. While they play, the hub tells their
//! friends they are in this game.
//!
//! `--as NAME` signs in a made-up player NAME through the engine's test
//! issuer instead, for a server on this machine whose owner trusts it: two
//! windows, two players, with no account.
//!
//! The truck drives as in `cargo play`; the others on the server drive round
//! it, and the loads and the money are the server's. Esc quits; a bot drives
//! the truck while its player is away.

#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use engine::assets::Assets;
use engine::prelude::*;
use engine::{Framebuffer, Overlay, QUARTERS, rasterize_at, scaled_size};
use friendshipping::{Event, World};
use online::{Client, DATABASE, HOSTED_DATABASE, HubLink, LOCAL, MAINCLOUD, hub_name};
use play::{Flow, Held, Key, SignIn, SignedIn};

struct Args {
    server: String,
    database: String,
    /// The hub's server: the game's own unless told otherwise.
    hub: Option<String>,
    name: Option<String>,
    test_player: Option<String>,
    scale: u32,
}

const USAGE: &str = "cargo online [--server URI] [--database NAME] [--maincloud] [--hub URI] [--name NAME] [--as NAME] [--scale N]";

fn args() -> Result<Args, String> {
    let mut args = Args {
        server: LOCAL.to_string(),
        database: DATABASE.to_string(),
        hub: None,
        name: None,
        test_player: None,
        scale: 1,
    };
    let mut given = std::env::args().skip(1);
    while let Some(flag) = given.next() {
        let mut value = || given.next().ok_or(format!("{flag} wants a value"));
        match flag.as_str() {
            "--server" => args.server = value()?,
            "--database" => args.database = value()?,
            "--maincloud" => {
                args.server = MAINCLOUD.to_string();
                args.database = HOSTED_DATABASE.to_string();
            }
            "--hub" => args.hub = Some(value()?),
            "--name" => args.name = Some(value()?),
            "--as" => args.test_player = Some(value()?),
            "--scale" => args.scale = value()?.parse().map_err(|_| "--scale is a whole number".to_string())?,
            "--help" | "-h" => return Err(USAGE.to_string()),
            other => return Err(format!("no flag {other}; {USAGE}")),
        }
    }
    Ok(args)
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The player's ID token: the account's, signing in in the browser first if
/// the player is signed out, or a made-up player's of the test issuer.
fn sign_in(args: &Args) -> Result<String, String> {
    if let Some(subject) = &args.test_player {
        let issuer = net::TestIssuer::start()?;
        return Ok(issuer.token(&subject.to_ascii_lowercase(), now()));
    }
    let mut account =
        play::AccountSignIn::of_this_system().ok_or("this system names no app data folder for the account")?;
    let mut asked = false;
    let start = Instant::now();
    loop {
        account.poll();
        match account.state() {
            SignedIn::In(token) => return Ok(token),
            SignedIn::Unavailable(why) => return Err(why),
            SignedIn::Out(why) if asked => {
                return Err(why.unwrap_or_else(|| "the sign-in did not finish".to_string()));
            }
            SignedIn::Out(_) => {
                println!("Signing in: the browser opens on the sign-in, one for every game and the hub.");
                account.start();
                asked = true;
            }
            SignedIn::Browser | SignedIn::Refreshing => {}
        }
        if start.elapsed() > Duration::from_secs(310) {
            return Err("the sign-in did not finish in five minutes".to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The name the others see: the hub's, or `--name`, or the test player's, or
/// `DRIVER`.
fn name(args: &Args, hub: &str, token: &str) -> String {
    match hub_name(hub, token) {
        Ok(Some(name)) => return name,
        Ok(None) => println!("The hub has no name for you yet: choose one in the launcher's Friends."),
        Err(why) => println!("No name from the hub: {why}."),
    }
    (args.name.clone())
        .or_else(|| args.test_player.clone())
        .unwrap_or_else(|| "DRIVER".to_string())
}

/// The window's game: the world, its client, the hub, and the time not yet
/// stepped.
struct Window {
    world: World,
    client: Client,
    hub: HubLink,
    assets: &'static Assets,
    carry: Duration,
}

impl play::Driver for Window {
    fn title(&self) -> String {
        format!("{} - online as {}", World::TITLE, self.client.name)
    }

    fn point(&mut self, _pointer: Option<(i32, i32)>) {}

    fn turn_wheel(&mut self, _notches: i32) {}

    fn advance(&mut self, held: Held, elapsed: Duration) -> Flow {
        if held.has(Key::Escape) {
            return Flow::Quit;
        }
        self.hub.poll(elapsed);
        let mut events = self.client.sync(&mut self.world);
        let step = Duration::from_secs_f32(DT);
        self.carry += elapsed;
        let input = held.input();
        let mut steps = 0;
        while self.carry >= step && steps < play::MAX_STEPS {
            self.world.step(&input, &mut events);
            self.carry -= step;
            steps += 1;
        }
        if steps == play::MAX_STEPS {
            self.carry = Duration::ZERO;
        }
        self.client.send(&mut self.world);
        for event in events {
            match event {
                Event::PickedUp { site, .. } => println!("loaded at {}", site.label()),
                Event::Delivered { site, pay, money, .. } => println!("delivered at {}: +${pay}, ${money}", site.label()),
                _ => {}
            }
        }
        Flow::Continue
    }

    fn picture(&self, quarters: u32) -> Framebuffer {
        let mut list = DrawList::new();
        self.world.draw(&mut list);
        if quarters > QUARTERS
            && let Some(scaled) = list.scaled(quarters)
        {
            return rasterize_at(&scaled, self.assets, scaled_size(World::CANVAS_SIZE, quarters), Overlay::Off);
        }
        rasterize_at(&list, self.assets, World::CANVAS_SIZE, Overlay::Off)
    }
}

fn main() -> ExitCode {
    let args = match args() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let token = match sign_in(&args) {
        Ok(token) => token,
        Err(error) => {
            eprintln!("error: cannot sign in: {error}");
            return ExitCode::from(2);
        }
    };
    let hub_server = args.hub.clone().unwrap_or_else(|| args.server.clone());
    let name = name(&args, &hub_server, &token);
    let client = match Client::connect(&args.server, &args.database, &token, &name) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("error: {error}\nthe server is `spacetime start`, with the module published: see docs/online.md");
            return ExitCode::from(2);
        }
    };
    println!("joined {} as {}, truck {}", args.server, client.name, client.me + 1);
    let Ok(assets) = Assets::of::<World>() else {
        eprintln!("error: the game's assets do not load; `cargo sim assets` says why");
        return ExitCode::from(2);
    };
    let mut world = World::new(0, friendshipping::Tuning::default());
    client.put_online(&mut world);
    let window = Window {
        world,
        client,
        hub: HubLink::open(&hub_server, &token, &args.database),
        assets,
        carry: Duration::ZERO,
    };
    match play::show(window, World::CANVAS_SIZE, args.scale.max(1)) {
        Ok(mut window) => {
            window.hub.leave();
            window.client.disconnect();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
