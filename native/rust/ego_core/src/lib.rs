#![forbid(unsafe_code)]

pub mod activation;
pub mod battle;
pub mod bridge;
pub mod campaign;
pub mod canonical;
pub mod combatant;
pub mod command;
pub mod grid;
pub mod modifier;
pub mod ordered;
pub mod progression;
pub mod rng;
pub mod rules;
pub mod schedule;
pub mod spatial;
pub mod status;
pub mod trace;

pub const API: &str = "ego_core/1";
pub const MAX_TILES: usize = 262144;
pub const MAX_TEXT: usize = 4096;
pub const MAX_STREAMS: usize = 4096;
pub const MAX_WEIGHTS: usize = 65536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidTile,
    InvalidWeight,
    ZeroTotal,
    Overflow,
    Limit,
    InvalidSnapshot,
    InvalidRequest,
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hex(pub i32, pub i32);

#[derive(Debug, Clone, Copy)]
pub struct Tile {
    pub hex: Hex,
    pub cost: i64,
    pub occupied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub state: u32,
    pub calls: i64,
    pub epoch: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub index: usize,
    pub total: i64,
    pub rolled: i64,
}
