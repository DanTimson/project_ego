use serde::Deserialize;
#[derive(Deserialize, Clone, Copy, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    Sorted,
    #[default]
    Heap,
}
type Hex = [i32; 2];
#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Query {
    Path {
        start: Hex,
        goal: Hex,
        ignore_occupants: bool,
        max_cost: i32,
    },
    Reachable {
        start: Hex,
        budget: u32,
        ignore_occupants: bool,
    },
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct WireRequest {
    width: usize,
    height: usize,
    tiles: Vec<(u32, bool)>,
    queries: Vec<Query>,
    #[serde(default)]
    pub algorithm: Algorithm,
}
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(untagged)]
pub enum Answer {
    Path(Vec<Hex>),
    Reachable(Vec<[i32; 3]>),
}

mod kernel;
pub const LIMIT: usize = 2 * 1024 * 1024;
pub const ERROR: &str = r#"{"error":"invalid request"}"#;
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Reply {
    results: Vec<Answer>,
}

/// Only parse constructs an executable request. Wire decoding alone is insufficient.
#[derive(Debug)]
pub struct Request(WireRequest);

impl Request {
    pub fn set_algorithm(&mut self, algorithm: Algorithm) {
        self.0.algorithm = algorithm;
    }

    pub fn parse(text: &str) -> Result<Self, &'static str> {
        if text.len() > LIMIT || !text.trim_start().starts_with('{') {
            return Err("request");
        }
        let req: WireRequest = serde_json::from_str(text).map_err(|_| "schema")?;
        if !(1..=64).contains(&req.width)
            || !(1..=64).contains(&req.height)
            || req.width.checked_mul(req.height) != Some(req.tiles.len())
            || req.tiles.iter().any(|t| t.0 > 65535)
            || !(1..=4096).contains(&req.queries.len())
        {
            return Err("size or cost");
        }
        let valid = |[x, y]: Hex| {
            (0..req.height as i32).contains(&y)
                && x.checked_add(y / 2)
                    .is_some_and(|c| (0..req.width as i32).contains(&c))
        };
        for q in &req.queries {
            let ok = match *q {
                Query::Path {
                    start,
                    goal,
                    max_cost,
                    ..
                } => valid(start) && valid(goal) && max_cost >= -1,
                Query::Reachable { start, budget, .. } => valid(start) && budget <= i32::MAX as u32,
            };
            if !ok {
                return Err("endpoint or budget");
            }
        }
        Ok(Self(req))
    }
    pub fn execute(&self) -> Result<Reply, &'static str> {
        let results = self
            .0
            .queries
            .iter()
            .map(|q| kernel::solve(&self.0, q))
            .collect::<Result<_, _>>()?;
        Ok(Reply { results })
    }
}

pub fn run(text: &str) -> Result<String, &'static str> {
    serde_json::to_string(&Request::parse(text)?.execute()?).map_err(|_| "encoding")
}
