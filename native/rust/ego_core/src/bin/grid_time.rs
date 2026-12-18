//! Timing control: preconstructed immutable grid, no adapter or I/O in samples.
#![forbid(unsafe_code)]
use ego_core::{Hex, Tile, grid::Grid};
use std::{hint::black_box, time::Instant};
fn main() {
    for n in [9, 24] {
        let tiles = (0..n * n)
            .map(|i| {
                let row = i / n;
                Tile {
                    hex: Hex(i % n - row / 2, row),
                    cost: i64::from(1 + i % 3),
                    occupied: false,
                }
            })
            .collect();
        let g = Grid::new(tiles).expect("fixed timing grid");
        let mut samples = Vec::new();
        for sweep in 0..8 {
            let t = Instant::now();
            for _ in 0..20 {
                black_box(
                    g.path(Hex(0, 0), Hex(n - 1 - (n - 1) / 2, n - 1), false, -1)
                        .expect("fixed path"),
                );
                black_box(g.reachable(Hex(0, 0), 12, false).expect("fixed reachable"));
            }
            if sweep != 0 {
                samples.push(t.elapsed().as_micros());
            }
        }
        println!("{n} {samples:?}");
    }
}
