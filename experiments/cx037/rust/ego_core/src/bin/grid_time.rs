//! In-process timings. Input: one validated batch, compact JSON on stdin.
use ego_core::{Algorithm, Request, run};
use std::{
    hint::black_box,
    io::{self, Read},
    time::Instant,
};
fn main() {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut req = Request::parse(&text).unwrap();
    let expected = req.execute().unwrap();
    req.set_algorithm(Algorithm::Sorted);
    assert_eq!(req.execute().unwrap(), expected);
    let modes = ["parse", "sorted", "heap", "json", "encode"];
    for round in 0..8 {
        for i in 0..modes.len() {
            let mode = modes[(round * 3 + i) % modes.len()];
            req.set_algorithm(if mode == "sorted" {
                Algorithm::Sorted
            } else {
                Algorithm::Heap
            });
            let t = Instant::now();
            let mut n = 0;
            loop {
                match mode {
                    "parse" => {
                        black_box(Request::parse(&text).unwrap());
                    }
                    "json" => {
                        black_box(run(&text).unwrap());
                    }
                    "encode" => {
                        black_box(serde_json::to_string(&expected).unwrap());
                    }
                    _ => {
                        black_box(req.execute().unwrap());
                    }
                }
                n += 1;
                if t.elapsed().as_millis() >= 105 {
                    break;
                }
            }
            println!("{} {} {} {}", round, mode, n, t.elapsed().as_micros());
        }
    }
}
