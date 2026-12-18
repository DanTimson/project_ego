//! Single bounded JSON request. No wire types leak into the simulation.
#![forbid(unsafe_code)]
use ego_core::{API, Error, Hex, Result, Tile, grid::Grid};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Identity {},
    Path {
        tiles: Vec<(i32, i32, i64, bool)>,
        start: [i32; 2],
        goal: [i32; 2],
        ignore: bool,
        limit: i64,
    },
    Reachable {
        tiles: Vec<(i32, i32, i64, bool)>,
        start: [i32; 2],
        ignore: bool,
        budget: i64,
    },
    Named {
        seed: i64,
        stream: String,
        bound: i64,
    },
    Legacy {
        seed: i64,
        bound: i64,
    },
    Weighted {
        seed: i64,
        weights: Vec<i64>,
    },
}
fn grid(rows: Vec<(i32, i32, i64, bool)>) -> Result<Grid> {
    Grid::new(
        rows.into_iter()
            .map(|(x, y, cost, occupied)| Tile {
                hex: Hex(x, y),
                cost,
                occupied,
            })
            .collect(),
    )
}
fn query(data: &[u8]) -> Result<Value> {
    use Request::*;
    let req = serde_json::from_slice(data).map_err(|_| Error::InvalidRequest)?;
    let value = match req {
        Identity {} => json!(API),
        Path {
            tiles,
            start: [x, y],
            goal: [u, v],
            ignore,
            limit,
        } => json!(
            grid(tiles)?
                .path(Hex(x, y), Hex(u, v), ignore, limit)?
                .into_iter()
                .map(|Hex(q, r)| [q, r])
                .collect::<Vec<_>>()
        ),
        Reachable {
            tiles,
            start: [x, y],
            ignore,
            budget,
        } => json!(
            grid(tiles)?
                .reachable(Hex(x, y), budget, ignore)?
                .into_iter()
                .map(|(Hex(q, r), c)| (q, r, c))
                .collect::<Vec<_>>()
        ),
        Named {
            seed,
            stream,
            bound,
        } => {
            let mut rng = ego_core::rng::Named::new(seed);
            let draw = rng.roll(bound, &stream)?;
            json!({"draw":draw,"streams":rng.streams()})
        }
        Legacy { seed, bound } => {
            let mut rng = ego_core::rng::Legacy::new(seed);
            let draw = rng.roll(bound)?;
            let s = rng.snapshot();
            json!({"draw":draw,"state":s.state,"calls":s.calls})
        }
        Weighted { seed, weights } => {
            let mut rng = ego_core::rng::Legacy::new(seed);
            let c = rng.weighted(&weights)?;
            json!({"index":c.index,"rolled":c.rolled,"calls":rng.snapshot().calls})
        }
    };
    Ok(json!({"ok":true,"value":value}))
}
fn run() -> Result<Value> {
    let mut data = Vec::new();
    io::stdin()
        .take(1048577)
        .read_to_end(&mut data)
        .map_err(|_| Error::InvalidRequest)?;
    if data.len() > 1048576 {
        return Err(Error::Limit);
    }
    query(&data)
}
fn main() {
    match run() {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!("{}", json!({"ok":false,"error":format!("{e:?}")}));
            std::process::exit(2)
        }
    }
}
