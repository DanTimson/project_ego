use crate::grid::Grid;
use crate::{Error, Hex, MAX_TILES, Result, Tile};

pub const IMPASSABLE: i64 = 0;
const NEIGHBORS: [(i32, i32); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];
const BIG: i64 = 1 << 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub cost: i64,
    pub stamina_cost: i64,
    pub destination: Hex,
    pub path: Vec<Hex>,
    pub already_adjacent: bool,
}

#[derive(Debug, Clone, Copy)]
struct Extra {
    bf_object: i64,
    stam_cost: i64,
    token: i64,
}

#[derive(Clone, Debug)]
pub struct Spatial {
    grid: Grid,
    extras: Vec<Extra>,
    next_token: i64,
    invalid_costs: usize,
    width: i64,
    height: i64,
    min_q: i64,
    max_q: i64,
    min_r: i64,
    max_r: i64,
}

impl Default for Spatial {
    fn default() -> Self {
        Self::empty()
    }
}

impl Spatial {
    pub fn empty() -> Self {
        Self {
            grid: Grid::new(Vec::new()).expect("empty grid"),
            extras: Vec::new(),
            next_token: 1,
            invalid_costs: 0,
            width: 0,
            height: 0,
            min_q: 0,
            max_q: 0,
            min_r: 0,
            max_r: 0,
        }
    }

    pub fn new(width: i64, height: i64) -> Result<Self> {
        if width < 1 || height < 1 {
            return Err(Error::InvalidTile);
        }
        let count = usize::try_from(width.checked_mul(height).ok_or(Error::Limit)?)
            .map_err(|_| Error::Limit)?;
        if count > MAX_TILES {
            return Err(Error::Limit);
        }
        let mut tiles = Vec::with_capacity(count);
        let mut extras = Vec::with_capacity(count);
        let mut min_q = i64::MAX;
        let mut max_q = i64::MIN;
        let mut min_r = i64::MAX;
        let mut max_r = i64::MIN;
        for row in 0..height {
            for col in 0..width {
                let q = col - (row - (row & 1)) / 2;
                let hex = Hex(
                    i32::try_from(q).map_err(|_| Error::Limit)?,
                    i32::try_from(row).map_err(|_| Error::Limit)?,
                );
                min_q = min_q.min(i64::from(hex.0));
                max_q = max_q.max(i64::from(hex.0));
                min_r = min_r.min(i64::from(hex.1));
                max_r = max_r.max(i64::from(hex.1));
                tiles.push(Tile {
                    hex,
                    cost: 1,
                    occupied: false,
                });
                extras.push(Extra {
                    bf_object: 1,
                    stam_cost: 0,
                    token: 0,
                });
            }
        }
        Ok(Self {
            grid: Grid::new(tiles)?,
            extras,
            next_token: 1,
            invalid_costs: 0,
            width,
            height,
            min_q,
            max_q,
            min_r,
            max_r,
        })
    }

    pub fn width(&self) -> i64 {
        self.width
    }
    pub fn height(&self) -> i64 {
        self.height
    }
    pub fn set_width(&mut self, value: i64) {
        self.width = value;
    }
    pub fn set_height(&mut self, value: i64) {
        self.height = value;
    }

    pub fn coords(&self) -> Vec<Hex> {
        (0..self.extras.len())
            .map(|i| self.grid.tile_at(i).hex)
            .collect()
    }

    pub fn contains(&self, at: Hex) -> bool {
        self.grid.index_of(at).is_some()
    }

    fn validate_costs(&self) -> Result<()> {
        if self.invalid_costs != 0 {
            Err(Error::InvalidTile)
        } else {
            Ok(())
        }
    }

    pub fn bf_object(&self, at: Hex) -> Option<i64> {
        self.grid.index_of(at).map(|i| self.extras[i].bf_object)
    }

    pub fn move_cost(&self, at: Hex) -> Option<i64> {
        self.grid.index_of(at).map(|i| self.grid.tile_at(i).cost)
    }

    pub fn stam_cost(&self, at: Hex) -> Option<i64> {
        self.grid.index_of(at).map(|i| self.extras[i].stam_cost)
    }

    pub fn occupant_token(&self, at: Hex) -> i64 {
        self.grid.index_of(at).map_or(0, |i| self.extras[i].token)
    }

    pub fn tokens(&self) -> Vec<i64> {
        self.extras.iter().map(|e| e.token).collect()
    }

    pub fn first_token_location(&self, tokens: &[i64]) -> Option<Hex> {
        if tokens.is_empty() {
            return None;
        }
        self.extras.iter().enumerate().find_map(|(i, extra)| {
            tokens
                .contains(&extra.token)
                .then(|| self.grid.tile_at(i).hex)
        })
    }

    pub fn set_bf_object(&mut self, at: Hex, value: i64) -> bool {
        match self.grid.index_of(at) {
            Some(i) => {
                self.extras[i].bf_object = value;
                true
            }
            None => false,
        }
    }

    pub fn set_move_cost(&mut self, at: Hex, value: i64) -> bool {
        let Some(i) = self.grid.index_of(at) else {
            return false;
        };
        let old = self.grid.tile_at(i).cost;
        if old < 0 && value >= 0 {
            self.invalid_costs -= 1;
        }
        if old >= 0 && value < 0 {
            self.invalid_costs += 1;
        }
        self.grid.set_cost(i, value);
        true
    }

    pub fn set_stam_cost(&mut self, at: Hex, value: i64) -> bool {
        match self.grid.index_of(at) {
            Some(i) => {
                self.extras[i].stam_cost = value;
                true
            }
            None => false,
        }
    }

    fn allocate(&mut self) -> Result<i64> {
        let token = self.next_token;
        let next = token.checked_add(1).ok_or(Error::Overflow)?;
        self.next_token = next;
        Ok(token)
    }

    fn is_free_index(&self, i: usize) -> bool {
        let t = self.grid.tile_at(i);
        t.cost != IMPASSABLE && self.extras[i].token == 0
    }

    pub fn place(&mut self, at: Hex) -> Result<i64> {
        let i = self.grid.index_of(at).ok_or(Error::InvalidTile)?;
        if !self.is_free_index(i) {
            return Err(Error::InvalidRequest);
        }
        let token = self.allocate()?;
        self.extras[i].token = token;
        self.grid.set_occupied(i, true);
        Ok(token)
    }

    pub fn overwrite_occupant(&mut self, at: Hex) -> Result<i64> {
        let i = self.grid.index_of(at).ok_or(Error::InvalidTile)?;
        let token = self.allocate()?;
        self.extras[i].token = token;
        self.grid.set_occupied(i, true);
        Ok(token)
    }

    pub fn remove_occupant(&mut self, at: Hex) -> i64 {
        let Some(i) = self.grid.index_of(at) else {
            return 0;
        };
        let old = self.extras[i].token;
        self.extras[i].token = 0;
        self.grid.set_occupied(i, false);
        old
    }

    pub fn relocate(&mut self, from: Hex, to: Hex, expected_token: i64) -> Result<()> {
        if expected_token == 0 {
            return Err(Error::InvalidRequest);
        }
        let from_i = self.grid.index_of(from).ok_or(Error::InvalidTile)?;
        let to_i = self.grid.index_of(to).ok_or(Error::InvalidTile)?;
        if self.extras[from_i].token != expected_token {
            return Err(Error::InvalidRequest);
        }
        if !self.is_free_index(to_i) {
            return Err(Error::InvalidRequest);
        }
        self.extras[to_i].token = expected_token;
        self.grid.set_occupied(to_i, true);
        self.extras[from_i].token = 0;
        self.grid.set_occupied(from_i, false);
        Ok(())
    }

    pub fn path(&self, start: Hex, goal: Hex, ignore: bool, limit: i64) -> Result<Vec<Hex>> {
        self.validate_costs()?;
        self.grid.path(start, goal, ignore, limit)
    }

    pub fn reachable(&self, start: Hex, budget: i64, ignore: bool) -> Result<Vec<(Hex, i64)>> {
        self.validate_costs()?;
        self.grid.reachable(start, budget, ignore)
    }

    fn path_costs(&self, path: &[Hex]) -> Result<(i64, i64)> {
        let mut cost = 0i64;
        let mut stamina = 0i64;
        for &hex in path {
            let i = self.grid.index_of(hex).ok_or(Error::InvalidSnapshot)?;
            cost = cost
                .checked_add(self.grid.tile_at(i).cost)
                .ok_or(Error::Overflow)?;
            stamina = stamina
                .checked_add(self.extras[i].stam_cost)
                .ok_or(Error::Overflow)?;
        }
        Ok((cost, stamina))
    }

    fn path_move_cost(&self, path: &[Hex]) -> Result<i64> {
        let mut cost = 0i64;
        for &hex in path {
            let i = self.grid.index_of(hex).ok_or(Error::InvalidSnapshot)?;
            cost = cost
                .checked_add(self.grid.tile_at(i).cost)
                .ok_or(Error::Overflow)?;
        }
        Ok(cost)
    }

    pub fn move_plan(&self, start: Hex, goal: Hex, budget: i64) -> Result<Option<Plan>> {
        let Some(goal_i) = self.grid.index_of(goal) else {
            return Ok(None);
        };
        if !self.is_free_index(goal_i) {
            return Ok(None);
        }
        let path = self.path(start, goal, false, budget)?;
        if path.is_empty() {
            return Ok(None);
        }
        let (cost, stamina_cost) = self.path_costs(&path)?;
        if cost > budget {
            return Ok(None);
        }
        Ok(Some(Plan {
            cost,
            stamina_cost,
            destination: goal,
            path,
            already_adjacent: false,
        }))
    }

    pub fn neighbours(&self, hex: Hex) -> Vec<Hex> {
        let mut out = Vec::new();
        for (dq, dr) in NEIGHBORS {
            let n = Hex(hex.0.wrapping_add(dq), hex.1.wrapping_add(dr));
            if self.grid.index_of(n).is_some() {
                out.push(n);
            }
        }
        out
    }

    pub fn distance(a: Hex, b: Hex) -> i64 {
        let dq = b.0 as i64 - a.0 as i64;
        let dr = b.1 as i64 - a.1 as i64;
        (dq.abs() + (dq + dr).abs() + dr.abs()) / 2
    }

    pub fn within(&self, centre: Hex, radius: i64) -> Vec<Hex> {
        let mut out = Vec::new();
        if radius < 0 || self.extras.is_empty() {
            return out;
        }
        let r = radius as i128;
        let cq = centre.0 as i128;
        let cr = centre.1 as i128;
        let lo_dq = (-r).max(self.min_q as i128 - cq);
        let hi_dq = r.min(self.max_q as i128 - cq);
        for dq in lo_dq..=hi_dq {
            let lo = (-r).max(-dq - r).max(self.min_r as i128 - cr);
            let hi = r.min(-dq + r).min(self.max_r as i128 - cr);
            for dr in lo..=hi {
                let h = Hex((cq + dq) as i32, (cr + dr) as i32);
                if self.grid.index_of(h).is_some() {
                    out.push(h);
                }
            }
        }
        out
    }

    pub fn ring(&self, centre: Hex, radius: i64) -> Vec<Hex> {
        if radius <= 0 {
            return if self.contains(centre) {
                vec![centre]
            } else {
                Vec::new()
            };
        }
        self.within(centre, radius)
            .into_iter()
            .filter(|&h| Self::distance(centre, h) == radius)
            .collect()
    }

    pub fn approach_plan(&self, start: Hex, target: Hex, budget: i64) -> Result<Option<Plan>> {
        if Self::distance(start, target) == 1 {
            return Ok(Some(Plan {
                cost: 0,
                stamina_cost: 0,
                destination: target,
                path: Vec::new(),
                already_adjacent: true,
            }));
        }
        let mut best_cost = BIG;
        let mut best_dest = target;
        let mut best_path: Vec<Hex> = Vec::new();
        for h in self.neighbours(target) {
            let Some(i) = self.grid.index_of(h) else {
                continue;
            };
            if !self.is_free_index(i) {
                continue;
            }
            let p = self.path(start, h, false, budget)?;
            if p.is_empty() {
                continue;
            }
            let cost = self.path_move_cost(&p)?;
            if cost > budget || cost >= best_cost {
                continue;
            }
            best_cost = cost;
            best_dest = h;
            best_path = p;
        }
        if best_path.is_empty() {
            return Ok(None);
        }
        let stamina_cost = self.path_costs(&best_path)?.1;
        Ok(Some(Plan {
            cost: best_cost,
            stamina_cost,
            destination: best_dest,
            path: best_path,
            already_adjacent: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topology_and_plans() {
        let mut s = Spatial::new(7, 7).unwrap();
        assert_eq!(s.coords().len(), 49);
        let start = Hex(0, 0);
        let goal = Hex(2, 0);
        let token = s.place(start).unwrap();
        assert!(s.place(start).is_err());
        assert_eq!(s.occupant_token(start), token);
        assert!(s.move_plan(start, goal, 10).unwrap().is_some());
        s.relocate(start, goal, token).unwrap();
        assert_eq!(s.occupant_token(start), 0);
        assert_eq!(s.occupant_token(goal), token);
        assert!(s.relocate(start, goal, token).is_err());
        let bad = Spatial::new(1, 1).unwrap();
        assert!(
            bad.path(Hex(0, 0), Hex(1, 0), false, -1)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn within_extreme_radius_and_first_location() {
        let mut s = Spatial::new(4, 3).unwrap();
        let centre = Hex(1, 1);
        let small = s.within(centre, 2);
        assert_eq!(s.within(centre, i64::MAX), small);
        assert_eq!(s.within(centre, i64::MIN), Vec::new());
        assert_eq!(s.within(centre, -1), Vec::new());
        let big = s.within(Hex(1, 1), 100);
        assert_eq!(big.len(), 12);
        assert_eq!(s.ring(Hex(1, 1), i64::MAX), Vec::new());
        let a = s.place(Hex(0, 0)).unwrap();
        let b = s.place(Hex(1, 0)).unwrap();
        assert_eq!(s.first_token_location(&[b, a]), Some(Hex(0, 0)));
        assert_eq!(s.first_token_location(&[0]), Some(Hex(2, 0)));
        assert_eq!(s.first_token_location(&[]), None);
        assert_eq!(s.first_token_location(&[999]), None);
    }

    #[test]
    fn negative_cost_rejected_and_limits() {
        let mut s = Spatial::new(3, 3).unwrap();
        let _ = Tile {
            hex: Hex(0, 0),
            cost: 1,
            occupied: false,
        };
        assert!(s.set_move_cost(Hex(1, 0), -1));
        assert!(matches!(
            s.path(Hex(0, 0), Hex(2, 0), false, -1),
            Err(Error::InvalidTile)
        ));
        assert!(matches!(Spatial::new(513, 513), Err(Error::Limit)));
    }
}
