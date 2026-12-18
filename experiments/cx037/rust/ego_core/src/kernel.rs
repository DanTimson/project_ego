use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const NEIGHBORS: [(i32, i32); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct Node {
    cost: u32,
    seq: u64,
    idx: usize,
}

enum Frontier {
    Sorted(Vec<Node>),
    Heap(BinaryHeap<Reverse<Node>>),
}

impl Frontier {
    fn new(algorithm: Algorithm) -> Self {
        match algorithm {
            Algorithm::Sorted => Self::Sorted(Vec::new()),
            Algorithm::Heap => Self::Heap(BinaryHeap::new()),
        }
    }

    fn push(&mut self, node: Node) {
        match self {
            Self::Sorted(nodes) => nodes.push(node),
            Self::Heap(heap) => heap.push(Reverse(node)),
        }
    }

    fn pop(&mut self) -> Option<Node> {
        match self {
            Self::Sorted(nodes) => {
                if nodes.is_empty() {
                    return None;
                }
                nodes.sort_unstable();
                Some(nodes.remove(0))
            }
            Self::Heap(heap) => heap.pop().map(|Reverse(node)| node),
        }
    }
}

fn index_of(width: usize, height: usize, q: i32, r: i32) -> Option<usize> {
    let row = usize::try_from(r).ok()?;
    if row >= height {
        return None;
    }
    let col_i = q.checked_add((r - (r & 1)) / 2)?;
    let col = usize::try_from(col_i).ok()?;
    if col >= width {
        return None;
    }
    Some(row * width + col)
}

fn coords_of(width: usize, idx: usize) -> (i32, i32) {
    let r = (idx / width) as i32;
    let col = (idx % width) as i32;
    (col - (r - (r & 1)) / 2, r)
}

fn better(current: Option<u32>, candidate: u32) -> bool {
    match current {
        Some(old) => candidate < old,
        None => true,
    }
}

struct Search {
    best: Vec<Option<u32>>,
    came: Vec<Option<usize>>,
    order: Vec<usize>,
    found: bool,
}

fn search(
    req: &WireRequest,
    total: usize,
    start: usize,
    goal: Option<usize>,
    limit: u32,
    ignore: bool,
) -> Result<Search, &'static str> {
    let mut frontier = Frontier::new(req.algorithm);
    frontier.push(Node {
        cost: 0,
        seq: 0,
        idx: start,
    });
    let mut best = vec![None::<u32>; total];
    best[start] = Some(0);
    let mut came = vec![None::<usize>; total];
    let mut order = vec![start];
    let mut counter = 0u64;
    let mut found = false;
    while let Some(Node { cost, idx, .. }) = frontier.pop() {
        if Some(idx) == goal {
            found = true;
            break;
        }
        if cost > best[idx].unwrap_or(u32::MAX) {
            continue;
        }
        let (cur_q, cur_r) = coords_of(req.width, idx);
        for (dq, dr) in NEIGHBORS {
            let Some(next) = index_of(req.width, req.height, cur_q + dq, cur_r + dr) else {
                continue;
            };
            let (move_cost, occupied) = req.tiles[next];
            if move_cost == 0 || (!ignore && occupied && Some(next) != goal) {
                continue;
            }
            let new_cost = cost.checked_add(move_cost).ok_or("cost overflow")?;
            if new_cost > limit || !better(best[next], new_cost) {
                continue;
            }
            if best[next].is_none() {
                order.push(next);
            }
            counter = counter.checked_add(1).ok_or("counter overflow")?;
            best[next] = Some(new_cost);
            came[next] = Some(idx);
            frontier.push(Node {
                cost: new_cost,
                seq: counter,
                idx: next,
            });
        }
    }
    Ok(Search {
        best,
        came,
        order,
        found,
    })
}

pub(super) fn solve(req: &WireRequest, q: &Query) -> Result<Answer, &'static str> {
    let total = req.width.checked_mul(req.height).ok_or("grid too large")?;
    match q {
        Query::Path {
            start,
            goal,
            ignore_occupants,
            max_cost,
        } => {
            let (start, goal) = (*start, *goal);
            if start == goal {
                return Ok(Answer::Path(Vec::new()));
            }
            let start_idx =
                index_of(req.width, req.height, start[0], start[1]).ok_or("invalid start")?;
            let goal_idx =
                index_of(req.width, req.height, goal[0], goal[1]).ok_or("invalid goal")?;
            let limit = u32::try_from(*max_cost).unwrap_or(u32::MAX);
            let result = search(
                req,
                total,
                start_idx,
                Some(goal_idx),
                limit,
                *ignore_occupants,
            )?;
            if !result.found {
                return Ok(Answer::Path(Vec::new()));
            }
            let mut path = Vec::new();
            let mut cur = goal_idx;
            while cur != start_idx {
                if path.len() >= total {
                    return Err("path cycle");
                }
                let (hq, hr) = coords_of(req.width, cur);
                path.push([hq, hr]);
                cur = result.came[cur].ok_or("broken path")?;
            }
            path.reverse();
            Ok(Answer::Path(path))
        }
        Query::Reachable {
            start,
            budget,
            ignore_occupants,
        } => {
            let start = *start;
            let start_idx =
                index_of(req.width, req.height, start[0], start[1]).ok_or("invalid start")?;
            let result = search(req, total, start_idx, None, *budget, *ignore_occupants)?;
            let mut out = Vec::with_capacity(result.order.len());
            for idx in result.order {
                let (hq, hr) = coords_of(req.width, idx);
                let cost = result.best[idx].ok_or("missing cost")?;
                let cost = i32::try_from(cost).map_err(|_| "cost out of range")?;
                out.push([hq, hr, cost]);
            }
            out.sort_unstable();
            Ok(Answer::Reachable(out))
        }
    }
}
