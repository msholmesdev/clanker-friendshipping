//! The delivery loop, build step 6: each pickup makes goods, one load waiting
//! at a time, of type A, for any drop-off, or B, for one drop-off only, with a
//! rarity roll. A truck that stops in a pickup's yard with its trailer empty
//! takes the load there; one that stops in the yard of a drop-off that takes
//! its load delivers it and is paid `base × L × m_type × (1 + r)`.
//!
//! A load waits at its pickup as a crate. A type A crate is plain cardboard,
//! for any drop-off. Each drop-off has a color of the goods colors, RF 1 the
//! first, and shows a small crate of it on its marker; a type B crate is in
//! its drop-off's color, as lines are in Mini Motorways. The truck's stripe is
//! the color of its load.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::{City, SiteId, SiteKind};
use crate::look::{Freight, Look, grow, shift};
use crate::palette::Family;

/// How the goods come and pay, the `[loads]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadTuning {
    /// Seconds before a pickup has new goods after its load is taken.
    pub restock: f32,
    /// The share of loads that are type B, for one drop-off only.
    pub b_chance: f32,
    /// The rarity roll, `r`, is from 0 up to this.
    pub rarity: f32,
    /// Currency for each cell of road from the pickup to the drop-off.
    pub base: f32,
    /// The pay of each type, `m_type`.
    pub pay_a: f32,
    pub pay_b: f32,
    /// Slower than this many pixels a second in a yard, a truck loads or
    /// unloads. Set it high and a truck loads as it drives through.
    pub load_speed: f32,
}

/// A load's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoodsKind {
    /// Goes to any drop-off, for lower pay.
    A,
    /// Goes to one drop-off only, for higher pay.
    B,
}

impl GoodsKind {
    pub fn letter(self) -> char {
        match self {
            GoodsKind::A => 'A',
            GoodsKind::B => 'B',
        }
    }
}

/// A load of goods: where it was made, where it may go, and its rarity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    pub id: u32,
    pub kind: GoodsKind,
    /// The pickup it was made at.
    pub from: SiteId,
    /// The one drop-off a type B load goes to; `None` for type A.
    pub to: Option<SiteId>,
    /// The rarity roll, `r`, from 0 up to the tuning's `rarity`.
    pub rarity: f32,
    /// The step it was made on, for the neglect bonus of step 7.
    pub made: u32,
}

impl Load {
    /// Whether the drop-off `at` takes it.
    pub fn goes_to(&self, at: SiteId) -> bool {
        at.kind == SiteKind::Dropoff && self.to.is_none_or(|to| to == at)
    }

    /// What the HUD calls it: `A TO ANY RF`, `B TO RF 3`.
    pub fn label(&self) -> String {
        match self.to {
            Some(to) => format!("{} TO {}", self.kind.letter(), to.label()),
            None => format!("{} TO ANY RF", self.kind.letter()),
        }
    }
}

/// A pickup's dock: the load waiting there, if any, and the steps until the
/// next one is ready while there is none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dock {
    pub site: SiteId,
    pub load: Option<Load>,
    pub restock: u32,
}

/// What a truck did in a yard this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handled {
    PickedUp(Load),
    Delivered { load: Load, at: SiteId, pay: u32 },
}

/// The goods of the game: the docks of the pickups, the load on the truck,
/// what has been paid, and the ids loads are given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goods {
    /// One dock for each pickup, in the order of their numbers.
    pub docks: Vec<Dock>,
    /// The load on the truck.
    pub cargo: Option<Load>,
    /// The currency the player has.
    pub money: u32,
    pub pickups: u32,
    pub deliveries: u32,
    /// The last delivery: where, what it paid and on which step, for the HUD.
    pub paid: Option<Paid>,
    /// Steps since the start.
    pub tick: u32,
    pub ids: Ids,
}

/// A delivery, as the HUD shows it for a while after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paid {
    pub site: SiteId,
    pub pay: u32,
    pub tick: u32,
}

impl Goods {
    /// A dock at each pickup of `city`, each with a load ready.
    pub fn new(city: &City, rng: &mut Rng, tuning: &LoadTuning) -> Goods {
        let mut goods = Goods {
            docks: Vec::new(),
            cargo: None,
            money: 0,
            pickups: 0,
            deliveries: 0,
            paid: None,
            tick: 0,
            ids: Ids::new(),
        };
        for site in pickups(city) {
            let load = goods.make(city, site, rng, tuning);
            goods.docks.push(Dock {
                site,
                load: Some(load),
                restock: 0,
            });
        }
        goods
    }

    /// A new load at `site`, its type, drop-off and rarity rolled.
    fn make(&mut self, city: &City, site: SiteId, rng: &mut Rng, tuning: &LoadTuning) -> Load {
        let dropoffs = dropoffs(city);
        let b = !dropoffs.is_empty() && rng.chance(tuning.b_chance);
        let to = b.then(|| dropoffs[rng.index(dropoffs.len())]);
        Load {
            id: self.ids.next_id(),
            kind: if b { GoodsKind::B } else { GoodsKind::A },
            from: site,
            to,
            rarity: rng.f32() * tuning.rarity.max(0.0),
            made: self.tick,
        }
    }

    /// The dock of a pickup.
    pub fn dock(&self, site: SiteId) -> Option<&Dock> {
        self.docks.iter().find(|dock| dock.site == site)
    }

    /// A step of the docks: the steps count down at each empty one, and a load
    /// is made where they run out. Gives the loads made.
    pub fn restock(&mut self, city: &City, rng: &mut Rng, tuning: &LoadTuning) -> Vec<Load> {
        self.tick += 1;
        let mut made = Vec::new();
        for at in 0..self.docks.len() {
            let dock = self.docks[at];
            if dock.load.is_some() {
                continue;
            }
            if dock.restock > 1 {
                self.docks[at].restock -= 1;
                continue;
            }
            let load = self.make(city, dock.site, rng, tuning);
            self.docks[at].load = Some(load);
            made.push(load);
        }
        made
    }

    /// Loads or unloads a truck that is in the yard of `site` and slow enough.
    pub fn handle(&mut self, city: &City, site: SiteId, speed: f32, tuning: &LoadTuning) -> Option<Handled> {
        if speed >= tuning.load_speed {
            return None;
        }
        match (site.kind, self.cargo) {
            (SiteKind::Pickup, None) => {
                let at = self.docks.iter().position(|dock| dock.site == site)?;
                let load = self.docks[at].load.take()?;
                self.docks[at].restock = steps(tuning.restock);
                self.cargo = Some(load);
                self.pickups += 1;
                Some(Handled::PickedUp(load))
            }
            (SiteKind::Dropoff, Some(load)) => {
                let pay = pay(city, &load, site, tuning)?;
                self.cargo = None;
                self.money = self.money.saturating_add(pay);
                self.deliveries += 1;
                self.paid = Some(Paid { site, pay, tick: self.tick });
                Some(Handled::Delivered { load, at: site, pay })
            }
            _ => None,
        }
    }

    /// Whatever must never be true of the goods, as one sentence.
    pub fn check(&self, city: &City) -> Result<(), String> {
        let pickups = pickups(city);
        let docked: Vec<SiteId> = self.docks.iter().map(|dock| dock.site).collect();
        if docked != pickups {
            return Err(format!(
                "the docks are at {}, not at the city's pickups, {}",
                labels(&docked),
                labels(&pickups)
            ));
        }
        let mut ids = Vec::new();
        for dock in &self.docks {
            if let Some(load) = dock.load {
                if load.from != dock.site {
                    return Err(format!("load {} waits at {} but was made at {}", load.id, dock.site.label(), load.from.label()));
                }
                ids.push(load.id);
            }
        }
        for load in self.docks.iter().filter_map(|dock| dock.load).chain(self.cargo) {
            if city.site(load.from).is_none_or(|site| site.kind != SiteKind::Pickup) {
                return Err(format!("load {} was made at {}, not a pickup of the city", load.id, load.from.label()));
            }
            match (load.kind, load.to) {
                (GoodsKind::A, None) => {}
                (GoodsKind::B, Some(to)) if city.site(to).is_some_and(|site| site.kind == SiteKind::Dropoff) => {}
                (kind, to) => {
                    return Err(format!("load {} of type {} goes to {:?}", load.id, kind.letter(), to.map(SiteId::label)));
                }
            }
            if !(load.rarity.is_finite() && load.rarity >= 0.0) {
                return Err(format!("load {} has a rarity of {}", load.id, load.rarity));
            }
            if load.id >= self.ids.count() {
                return Err(format!("load {} has an id not given out yet, {} were", load.id, self.ids.count()));
            }
        }
        if let Some(load) = self.cargo
            && ids.contains(&load.id)
        {
            return Err(format!("load {} is on the truck and at a dock at once", load.id));
        }
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(format!("two docks hold the same load: {ids:?}"));
        }
        Ok(())
    }
}

/// What a load pays at the drop-off `at`, or `None` if `at` does not take it
/// or no road joins the two: `base × L × m_type × (1 + r)`, rounded.
pub fn pay(city: &City, load: &Load, at: SiteId, tuning: &LoadTuning) -> Option<u32> {
    if !load.goes_to(at) {
        return None;
    }
    let cells = city.route_length(load.from, at)?;
    let kind = match load.kind {
        GoodsKind::A => tuning.pay_a,
        GoodsKind::B => tuning.pay_b,
    };
    let pay = tuning.base * cells as f32 * kind * (1.0 + load.rarity);
    Some(pay.round().max(0.0) as u32)
}

/// The city's pickups and its drop-offs, each by number.
pub fn pickups(city: &City) -> Vec<SiteId> {
    city.site_ids().into_iter().filter(|id| id.kind == SiteKind::Pickup).collect()
}

pub fn dropoffs(city: &City) -> Vec<SiteId> {
    city.site_ids().into_iter().filter(|id| id.kind == SiteKind::Dropoff).collect()
}

/// Of `sites`, the one the fewest cells of road from `from`, the first of
/// those on a tie.
pub fn nearest(city: &City, from: SiteId, sites: &[SiteId]) -> Option<SiteId> {
    let lengths = sites.iter().filter_map(|&to| city.route_length(from, to).map(|cells| (cells, to)));
    lengths.min_by_key(|&(cells, _)| cells).map(|(_, to)| to)
}

/// Seconds as whole steps.
pub fn steps(seconds: f32) -> u32 {
    (seconds.max(0.0) / DT).round() as u32
}

fn labels(ids: &[SiteId]) -> String {
    let labels: Vec<String> = ids.iter().map(|id| id.label()).collect();
    labels.join(", ")
}

/// The color of a drop-off: the goods color of its number.
pub fn dropoff_color(look: &Look, site: SiteId) -> Color {
    look.goods[(site.number.max(1) as usize - 1) % look.goods.len()]
}

/// The color a load is drawn in: its drop-off's for type B, cardboard, the
/// sand family's face, for type A.
pub fn load_color(look: &Look, load: &Load) -> Color {
    match load.to {
        Some(to) => dropoff_color(look, to),
        None => look.palette.tones(Family::Sand).face,
    }
}

/// The trailer a semi carries a load in, by the pickup it came from, the same
/// for every load of that pickup.
pub fn freight(load: &Load) -> Freight {
    Freight::ALL[(load.from.number.max(1) as usize - 1) % Freight::ALL.len()]
}

/// Size of a crate waiting in a yard, and of a drop-off's own on its marker,
/// in pixels a side.
pub const CRATE: f32 = 30.0;
pub const BADGE: f32 = 22.0;

impl Look<'_> {
    /// A crate of goods on the ground, `side` pixels a side, its middle on
    /// `pos`, tagged `kind:id`.
    pub fn load_crate(&self, d: &mut DrawList, pos: Vec2, side: f32, color: Color, (kind, id): (&'static str, u32)) {
        let p = self.palette;
        let whole = Rect::centered(pos, side, side);
        let round = side / 6.0;
        d.round_rect(shift(whole, vec2(-4.0, 5.0)), round, p.shadow).tag(kind, id);
        d.round_rect(whole, round, p.ink).tag(kind, id);
        let inner = grow(whole, -3.0);
        d.round_rect(inner, round - 2.0, color).tag(kind, id);
        for slat in [-1.0, 1.0] {
            let at = Rect::new(inner.x + 3.0, pos.y + slat * side / 5.0 - 1.0, inner.w - 6.0, 2.0);
            d.round_rect(at, 0.0, p.shadow).tag(kind, id);
        }
    }
}

/// The crates waiting at the pickups, and each drop-off's own crate on its
/// marker, in `view`. A drop-off's is tagged `rf_badge:number`.
pub fn draw(d: &mut DrawList, look: &Look, city: &City, goods: &Goods, view: Rect) {
    for site in &city.sites {
        if !grow(site.yard, 60.0).overlaps(view) {
            continue;
        }
        let center = site.yard.center();
        match site.kind {
            SiteKind::Dropoff => {
                let color = dropoff_color(look, site.id());
                look.load_crate(d, center, BADGE, color, ("rf_badge", site.number));
            }
            SiteKind::Pickup => {
                if let Some(load) = goods.dock(site.id()).and_then(|dock| dock.load) {
                    look.load_crate(d, center, CRATE, load_color(look, &load), ("load", load.id));
                }
            }
        }
    }
}
