//! `cargo online`: FriendShipping IO on a SpacetimeDB server, in a window.
//!
//! ```text
//! cargo online --name ADA [--server http://127.0.0.1:3000] [--database friendshipping] [--out out/online] [--scale 1]
//! ```
//!
//! The truck drives as in `cargo play`; the others on the server drive round
//! it, and the loads and the money are the server's. Esc quits; a bot drives
//! the truck while its player is away. The token in `--out` is who the
//! player is to the server: keep it to keep the truck.

#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use engine::assets::Assets;
use engine::prelude::*;
use engine::{Framebuffer, Overlay, QUARTERS, rasterize_at, scaled_size};
use friendshipping::{Event, World};
use online::{Client, DATABASE, LOCAL, token_file};
use play::{Flow, Held, Key};

struct Args {
    server: String,
    database: String,
    name: String,
    out: PathBuf,
    scale: u32,
}

fn args() -> Result<Args, String> {
    let mut args = Args {
        server: LOCAL.to_string(),
        database: DATABASE.to_string(),
        name: String::new(),
        out: PathBuf::from("out/online"),
        scale: 1,
    };
    let mut given = std::env::args().skip(1);
    while let Some(flag) = given.next() {
        let mut value = || given.next().ok_or(format!("{flag} wants a value"));
        match flag.as_str() {
            "--server" => args.server = value()?,
            "--database" => args.database = value()?,
            "--name" => args.name = value()?,
            "--out" => args.out = PathBuf::from(value()?),
            "--scale" => args.scale = value()?.parse().map_err(|_| "--scale is a whole number".to_string())?,
            "--help" | "-h" => {
                return Err("cargo online --name NAME [--server URI] [--database NAME] [--out DIR] [--scale N]".to_string());
            }
            other => return Err(format!("no flag {other}; --help lists them")),
        }
    }
    if args.name.is_empty() {
        return Err("--name NAME: the name the others see, up to 12 letters and digits".to_string());
    }
    Ok(args)
}

/// The window's game: the world, its client, and the time not yet stepped.
struct Window {
    world: World,
    client: Client,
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
    let token = token_file(&args.out, &args.name);
    let client = match Client::connect(&args.server, &args.database, &args.name, Some(&token)) {
        Ok(client) => client,
        Err(error) => {
            eprintln!(
                "error: {error}\nthe server is `spacetime start`, with the module published: see docs/online.md"
            );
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
        assets,
        carry: Duration::ZERO,
    };
    match play::show(window, World::CANVAS_SIZE, args.scale.max(1)) {
        Ok(window) => {
            window.client.disconnect();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
