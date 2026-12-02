//! `cargo online-check`: two headless clients on a SpacetimeDB server, in
//! real time, to check online play end to end. ADA hands her truck to the
//! auto-steer, which drives the delivery loop; BO stands still and watches.
//!
//! It checks that ADA's truck takes a load from the server and delivers it
//! for pay, that BO sees ADA's truck as hers and near where she drives it,
//! and that a bot takes ADA's truck when she goes.
//!
//! ```text
//! cargo online-check [--server http://127.0.0.1:3000] [--database friendshipping] [--seconds 150]
//! ```

#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use engine::prelude::*;
use friendshipping::World;
use friendshipping::city::CELL;
use online::{Client, DATABASE, LOCAL, token_file};

struct Seen {
    loaded: Option<f32>,
    delivered: Option<(f32, u32)>,
    /// The most pixels between where ADA drives and where BO shows her, once
    /// she has driven for two seconds; and how many frames BO saw her.
    most_apart: f32,
    frames_seen: u32,
}

fn main() -> ExitCode {
    let mut server = LOCAL.to_string();
    let mut database = DATABASE.to_string();
    let mut seconds = 150.0f32;
    let mut given = std::env::args().skip(1);
    while let Some(flag) = given.next() {
        let value = given.next().unwrap_or_default();
        match flag.as_str() {
            "--server" => server = value,
            "--database" => database = value,
            "--seconds" => seconds = value.parse().unwrap_or(seconds),
            other => {
                eprintln!("no flag {other}");
                return ExitCode::from(2);
            }
        }
    }
    match check(&server, &database, seconds) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            println!("ok");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("FAILED: {error}");
            ExitCode::from(1)
        }
    }
}

fn check(server: &str, database: &str, seconds: f32) -> Result<Vec<String>, String> {
    let out = Path::new("out/online-check");
    let mut ada = Client::connect(server, database, "ADA", Some(&token_file(out, "ADA")))?;
    let mut bo = Client::connect(server, database, "BO", Some(&token_file(out, "BO")))?;
    let tuning = friendshipping::Tuning::default();
    let mut ada_world = World::new(1, tuning.clone());
    let mut bo_world = World::new(2, tuning);
    ada.put_online(&mut ada_world);
    bo.put_online(&mut bo_world);
    let mut lines = vec![format!("ADA drives truck {}, BO truck {}", ada.me + 1, bo.me + 1)];
    // What ADA's truck had from before, a run of its own or its bot's.
    ada.sync(&mut ada_world);
    let (money, deliveries) = (ada_world.goods.money, ada_world.goods.deliveries);
    let had_load = ada_world.goods.cargo.is_some();
    let mut seen = Seen {
        loaded: None,
        delivered: None,
        most_apart: 0.0,
        frames_seen: 0,
    };
    let start = Instant::now();
    let step = Duration::from_secs_f32(DT);
    let mut frame = 0u32;
    let mut events = Vec::new();
    while start.elapsed().as_secs_f32() < seconds && seen.delivered.is_none() {
        let t = frame as f32 * DT;
        ada.sync(&mut ada_world);
        bo.sync(&mut bo_world);
        // ADA presses X once: the auto-steer drives.
        let press = Input { b: frame == 1, ..Input::NONE };
        ada_world.step(&press, &mut events);
        bo_world.step(&Input::NONE, &mut events);
        ada.send(&mut ada_world);
        bo.send(&mut bo_world);
        if seen.loaded.is_none() && (had_load || ada_world.goods.cargo.is_some()) {
            seen.loaded = Some(t);
            lines.push(format!("{t:.1} s: ADA loaded at the server, {:?}", ada_world.goods.cargo.map(|load| load.label())));
        }
        if seen.delivered.is_none() && ada_world.goods.deliveries > deliveries && ada_world.goods.money > money {
            seen.delivered = Some((t, ada_world.goods.money - money));
        }
        if let Some(remote) = bo_world.online.as_ref().and_then(|online| online.others.iter().find(|remote| remote.id == ada.me)) {
            if remote.name != "ADA" || remote.bot {
                return Err(format!("BO sees ADA's truck as {} (bot: {})", remote.name, remote.bot));
            }
            seen.frames_seen += 1;
            if t > 2.0 {
                seen.most_apart = seen.most_apart.max((remote.shown.pos - ada_world.truck.pos).length());
            }
        }
        frame += 1;
        events.clear();
        // Real time: the server refuses a truck faster than its top speed.
        let due = start + step * frame;
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    let driven = ada_world.distance;
    lines.push(format!(
        "{:.1} s: ADA drove {driven:.0} px; BO saw her in {} frames, at most {:.0} px from where she was",
        start.elapsed().as_secs_f32(),
        seen.frames_seen,
        seen.most_apart
    ));
    if seen.loaded.is_none() {
        return Err(format!("ADA took no load in {seconds} s. {}", lines.join(" / ")));
    }
    let (at, pay) = seen.delivered.ok_or_else(|| format!("ADA delivered nothing in {seconds} s. {}", lines.join(" / ")))?;
    lines.push(format!("{at:.1} s: ADA delivered for ${pay}"));
    if seen.frames_seen < frame / 2 {
        return Err(format!("BO saw ADA in only {} of {frame} frames", seen.frames_seen));
    }
    if seen.most_apart > CELL * 2.0 {
        return Err(format!("BO showed ADA {:.0} px from where she was, past two cells", seen.most_apart));
    }
    // ADA goes: a bot takes her truck, and BO sees it.
    ada.disconnect();
    let gone = Instant::now();
    loop {
        // The connection closes as it is read.
        ada.tick();
        bo.sync(&mut bo_world);
        let bot = bo_world.online.as_ref().and_then(|online| online.others.iter().find(|remote| remote.id == ada.me)).is_some_and(|remote| remote.bot);
        if bot {
            lines.push(format!("{:.2} s after ADA left, a bot drives her truck", gone.elapsed().as_secs_f32()));
            break;
        }
        if gone.elapsed() > Duration::from_secs(5) {
            return Err(format!("no bot took ADA's truck within 5 s of her leaving. {}", lines.join(" / ")));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bo.disconnect();
    Ok(lines)
}
