//! The colors of the city: four palettes of one structure, from the owner's
//! canvas, all in `tuning.toml`. The city is drawn from code with these colors,
//! so a change of palette is a change of one index in the state.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The three tones of one family of buildings, light to dark: the lit roof, the
/// south face and the deep west face.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tones {
    pub roof: Color,
    pub face: Color,
    pub deep: Color,
}

/// A family of buildings and vehicles: which [`Tones`] of the palette it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Terracotta,
    Sand,
    Teal,
    Lilac,
}

/// One palette: ground and road, four families of buildings, nature and markers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    /// The name the HUD shows, in capitals, since the font has no others worth
    /// reading at its size.
    pub name: String,
    pub ground: Color,
    pub sidewalk: Color,
    pub curb: Color,
    pub road: Color,
    pub lot: Color,
    pub lane: Color,
    pub terracotta: Tones,
    pub sand: Tones,
    pub teal: Tones,
    pub lilac: Tones,
    pub grass: Color,
    pub tree: Color,
    /// The lit side of a tree's crown, in the top-down style.
    pub tree_light: Color,
    pub water: Color,
    pub pickup: Color,
    pub dropoff: Color,
    pub trailer: Color,
    /// A semi's tank, and the darker end of a trailer: its rear doors, a
    /// tank's walkway and hatches.
    pub trailer_shade: Color,
    pub trailer_deep: Color,
    pub window: Color,
    /// Labels, and the glass of a windshield.
    pub ink: Color,
    /// Text on a label of ink.
    pub ink_text: Color,
    /// A shadow on the ground: translucent, `#rrggbbaa`.
    pub shadow: Color,
}

impl Family {
    pub const ALL: [Family; 4] = [Family::Terracotta, Family::Sand, Family::Teal, Family::Lilac];

    /// The family after this one, round again after the last.
    pub fn next(self) -> Family {
        let at = Family::ALL.iter().position(|&family| family == self).unwrap_or(0);
        Family::ALL[(at + 1) % Family::ALL.len()]
    }
}

impl Palette {
    pub fn tones(&self, family: Family) -> Tones {
        match family {
            Family::Terracotta => self.terracotta,
            Family::Sand => self.sand,
            Family::Teal => self.teal,
            Family::Lilac => self.lilac,
        }
    }
}

/// Which palette is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteName {
    DesertNoon,
    SlateTide,
    Twilight,
    RoseDawn,
}

impl PaletteName {
    /// The four, in the order of the digit keys that pick them, 1 to 4.
    pub const ALL: [PaletteName; 4] = [
        PaletteName::DesertNoon,
        PaletteName::SlateTide,
        PaletteName::Twilight,
        PaletteName::RoseDawn,
    ];

    /// The palette after this one, round again after the last.
    pub fn next(self) -> PaletteName {
        match self {
            PaletteName::DesertNoon => PaletteName::SlateTide,
            PaletteName::SlateTide => PaletteName::Twilight,
            PaletteName::Twilight => PaletteName::RoseDawn,
            PaletteName::RoseDawn => PaletteName::DesertNoon,
        }
    }
}

/// The four palettes, a table each in `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palettes {
    pub desert_noon: Palette,
    pub slate_tide: Palette,
    pub twilight: Palette,
    pub rose_dawn: Palette,
}

impl Palettes {
    pub fn get(&self, name: PaletteName) -> &Palette {
        match name {
            PaletteName::DesertNoon => &self.desert_noon,
            PaletteName::SlateTide => &self.slate_tide,
            PaletteName::Twilight => &self.twilight,
            PaletteName::RoseDawn => &self.rose_dawn,
        }
    }
}
