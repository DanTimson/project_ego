use crate::{Error, Hex, MAX_TILES, Result, Tile};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

const NEIGHBORS: [(i32, i32); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];
const BIG: i64 = 1 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Node {
    cost: i64,
    seq: u64,
    hex: Hex,
}

struct Search {
    best: Vec<Option<i64>>,
    came: Vec<Option<Hex>>,
    order: Vec<Hex>,
    found: bool,
}

#[derive(Clone, Debug)]
pub struct Grid {
    tiles: Vec<Tile>,
    index: HashMap<Hex, usize>,
}

impl Grid {
    pub fn new(tiles: Vec<Tile>) -> Result<Self> {
        if tiles.len() > MAX_TILES {
            return Err(Error::Limit);
        }
        let mut index = HashMap::with_capacity(tiles.len());
        for (i, tile) in tiles.iter().enumerate() {
            if tile.cost < 0 {
                return Err(Error::InvalidTile);
            }
            if index.insert(tile.hex, i).is_some() {
                return Err(Error::InvalidTile);
            }
        }
        Ok(Self { tiles, index })
    }

    fn search(
        &self,
        start: Hex,
        goal: Option<Hex>,
        ignore: bool,
        max_cost: Option<i64>,
    ) -> Result<Search> {
        let mut best = vec![None; self.tiles.len()];
        let mut came = vec![None; self.tiles.len()];
        let mut order = vec![start];
        if let Some(&si) = self.index.get(&start) {
            best[si] = Some(0);
        }
        let mut heap = BinaryHeap::new();
        heap.push(Reverse(Node {
            cost: 0,
            seq: 0,
            hex: start,
        }));
        let mut counter = 0u64;
        let mut found = false;
        while let Some(Reverse(node)) = heap.pop() {
            let cost = node.cost;
            let cur = node.hex;
            if Some(cur) == goal {
                found = true;
                break;
            }
            if let Some(&ci) = self.index.get(&cur)
                && cost > best[ci].unwrap_or(BIG)
            {
                continue;
            }
            for (dq, dr) in NEIGHBORS {
                let nhex = Hex(cur.0.wrapping_add(dq), cur.1.wrapping_add(dr));
                let Some(&ni) = self.index.get(&nhex) else {
                    continue;
                };
                let tile = self.tiles[ni];
                if tile.cost == 0 {
                    continue;
                }
                if !ignore && tile.occupied && Some(nhex) != goal {
                    continue;
                }
                let Some(new_cost) = cost.checked_add(tile.cost) else {
                    return Err(Error::Overflow);
                };
                if max_cost.is_some_and(|limit| new_cost > limit) {
                    continue;
                }
                if new_cost >= best[ni].unwrap_or(BIG) {
                    continue;
                }
                if best[ni].is_none() {
                    order.push(nhex);
                }
                best[ni] = Some(new_cost);
                came[ni] = Some(cur);
                counter = counter.checked_add(1).ok_or(Error::Overflow)?;
                heap.push(Reverse(Node {
                    cost: new_cost,
                    seq: counter,
                    hex: nhex,
                }));
            }
        }
        Ok(Search {
            best,
            came,
            order,
            found,
        })
    }

    pub(crate) fn index_of(&self, hex: Hex) -> Option<usize> {
        self.index.get(&hex).copied()
    }

    pub(crate) fn tile_at(&self, index: usize) -> &Tile {
        &self.tiles[index]
    }

    pub(crate) fn set_cost(&mut self, index: usize, cost: i64) {
        self.tiles[index].cost = cost;
    }

    pub(crate) fn set_occupied(&mut self, index: usize, occupied: bool) {
        self.tiles[index].occupied = occupied;
    }

    pub fn path(&self, start: Hex, goal: Hex, ignore: bool, limit: i64) -> Result<Vec<Hex>> {
        if start == goal || !self.index.contains_key(&start) || !self.index.contains_key(&goal) {
            return Ok(Vec::new());
        }
        let cap = if limit >= 0 { Some(limit) } else { None };
        let result = self.search(start, Some(goal), ignore, cap)?;
        let goal_idx = *self.index.get(&goal).ok_or(Error::InvalidSnapshot)?;
        if !result.found && result.came[goal_idx].is_none() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cur = goal;
        let mut steps = 0usize;
        while cur != start {
            if steps >= self.tiles.len() {
                return Err(Error::InvalidSnapshot);
            }
            out.push(cur);
            let idx = *self.index.get(&cur).ok_or(Error::InvalidSnapshot)?;
            cur = result.came[idx].ok_or(Error::InvalidSnapshot)?;
            steps += 1;
        }
        out.reverse();
        Ok(out)
    }

    pub fn reachable(&self, start: Hex, budget: i64, ignore: bool) -> Result<Vec<(Hex, i64)>> {
        let result = self.search(start, None, ignore, Some(budget))?;
        let mut out = Vec::with_capacity(result.order.len());
        for &hex in &result.order {
            let cost = match self.index.get(&hex) {
                Some(&idx) => result.best[idx].ok_or(Error::InvalidSnapshot)?,
                None if hex == start => 0,
                None => return Err(Error::InvalidSnapshot),
            };
            out.push((hex, cost));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(q: i32, r: i32, cost: i64, occupied: bool) -> Tile {
        Tile {
            hex: Hex(q, r),
            cost,
            occupied,
        }
    }

    #[test]
    fn new_validates_tiles() {
        assert!(Grid::new(Vec::new()).is_ok());
        assert!(matches!(
            Grid::new(vec![tile(0, 0, -1, false)]),
            Err(Error::InvalidTile)
        ));
        assert!(matches!(
            Grid::new(vec![tile(0, 0, 1, false), tile(0, 0, 2, true)]),
            Err(Error::InvalidTile)
        ));
        let mut many = Vec::new();
        for i in 0..=MAX_TILES {
            many.push(tile(i as i32, 0, 1, false));
        }
        assert!(matches!(Grid::new(many), Err(Error::Limit)));
    }

    #[test]
    fn empty_grid_cases() {
        let grid = Grid::new(Vec::new()).unwrap();
        assert_eq!(grid.path(Hex(0, 0), Hex(1, 0), false, -1).unwrap(), vec![]);
        let reach = grid.reachable(Hex(3, 4), -5, false).unwrap();
        assert_eq!(reach, vec![(Hex(3, 4), 0)]);
        assert_eq!(grid.reachable(Hex(3, 4), 10, false).unwrap(), reach);
    }

    #[test]
    fn path_basics_and_limits() {
        let grid = Grid::new(vec![
            tile(0, 0, 1, false),
            tile(1, 0, 2, false),
            tile(2, 0, 3, false),
        ])
        .unwrap();
        assert_eq!(
            grid.path(Hex(0, 0), Hex(2, 0), false, -1).unwrap(),
            vec![Hex(1, 0), Hex(2, 0)]
        );
        assert_eq!(grid.path(Hex(0, 0), Hex(2, 0), false, 4).unwrap(), vec![]);
        assert_eq!(
            grid.path(Hex(0, 0), Hex(2, 0), false, 5).unwrap(),
            vec![Hex(1, 0), Hex(2, 0)]
        );
        assert_eq!(grid.path(Hex(0, 0), Hex(0, 0), false, -1).unwrap(), vec![]);
        assert_eq!(grid.path(Hex(0, 0), Hex(9, 9), false, -1).unwrap(), vec![]);
    }

    #[test]
    fn occupancy_and_blocked_tiles() {
        let grid = Grid::new(vec![
            tile(0, 0, 1, true),
            tile(1, 0, 1, true),
            tile(0, 1, 1, false),
            tile(1, 1, 0, false),
            tile(2, 0, 1, false),
        ])
        .unwrap();
        assert_eq!(
            grid.path(Hex(0, 0), Hex(1, 0), false, -1).unwrap(),
            vec![Hex(1, 0)]
        );
        assert_eq!(
            grid.path(Hex(0, 0), Hex(1, 0), true, -1).unwrap(),
            vec![Hex(1, 0)]
        );
        assert_eq!(grid.path(Hex(0, 0), Hex(2, 0), false, -1).unwrap(), vec![]);
        assert_eq!(
            grid.path(Hex(0, 0), Hex(2, 0), true, -1).unwrap(),
            vec![Hex(1, 0), Hex(2, 0)]
        );
        assert_eq!(grid.path(Hex(0, 0), Hex(1, 1), true, -1).unwrap(), vec![]);
        let reach = grid.reachable(Hex(0, 0), 10, false).unwrap();
        assert_eq!(reach, vec![(Hex(0, 0), 0), (Hex(0, 1), 1)]);
        let reach_all = grid.reachable(Hex(0, 0), 10, true).unwrap();
        assert_eq!(
            reach_all,
            vec![
                (Hex(0, 0), 0),
                (Hex(1, 0), 1),
                (Hex(0, 1), 1),
                (Hex(2, 0), 2),
            ]
        );
    }

    #[test]
    fn reachable_order_sentinel_and_negative_budget() {
        let grid = Grid::new(vec![
            tile(0, 0, 1, false),
            tile(1, 0, 1, false),
            tile(1, -1, 1, false),
            tile(0, -1, 1, false),
            tile(-1, 0, 1, false),
            tile(-1, 1, 1, false),
            tile(0, 1, 1, false),
        ])
        .unwrap();
        let reach = grid.reachable(Hex(0, 0), 10, false).unwrap();
        assert_eq!(
            reach,
            vec![
                (Hex(0, 0), 0),
                (Hex(1, 0), 1),
                (Hex(1, -1), 1),
                (Hex(0, -1), 1),
                (Hex(-1, 0), 1),
                (Hex(-1, 1), 1),
                (Hex(0, 1), 1),
            ]
        );
        assert_eq!(
            grid.reachable(Hex(0, 0), -1, false).unwrap(),
            vec![(Hex(0, 0), 0)]
        );
        let big = Grid::new(vec![
            tile(0, 0, 1, false),
            tile(1, 0, BIG, false),
            tile(2, 0, 1, false),
        ])
        .unwrap();
        assert_eq!(big.path(Hex(0, 0), Hex(2, 0), false, -1).unwrap(), vec![]);
        assert_eq!(
            big.reachable(Hex(0, 0), i64::MAX, false).unwrap(),
            vec![(Hex(0, 0), 0)]
        );
    }

    #[test]
    fn checked_overflow_and_wrapping_coordinates() {
        let overflow = Grid::new(vec![
            tile(0, 0, 1, false),
            tile(1, 0, 1, false),
            tile(2, 0, i64::MAX, false),
        ])
        .unwrap();
        assert!(matches!(
            overflow.path(Hex(0, 0), Hex(2, 0), false, -1),
            Err(Error::Overflow)
        ));
        let wrap = Grid::new(vec![
            tile(i32::MAX, 0, 1, false),
            tile(i32::MIN, 0, 1, false),
        ])
        .unwrap();
        assert_eq!(
            wrap.path(Hex(i32::MAX, 0), Hex(i32::MIN, 0), false, -1)
                .unwrap(),
            vec![Hex(i32::MIN, 0)]
        );
    }
}
