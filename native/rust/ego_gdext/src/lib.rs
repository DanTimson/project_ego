use ego_core::{
    self as core_sim, Error, Hex, Snapshot, Tile,
    grid::Grid,
    rng::{self, Legacy, Named},
};
use godot::prelude::*;

mod activation;
mod command;
mod schedule;
mod spatial;

struct EgoExtension;
// SAFETY: gdext manages registration; no custom lifecycle hooks.
#[gdextension]
unsafe impl ExtensionLibrary for EgoExtension {}

fn reply<T: ToGodot>(result: core_sim::Result<T>) -> VarDictionary {
    match result {
        Ok(value) => vdict! { "ok" =>  true, "value" => &value.to_variant() },
        Err(e) => vdict! { "ok" =>  false, "error" =>  format!("{e:?}").as_str() },
    }
}

fn text(value: &GString) -> core_sim::Result<String> {
    if value.len() > core_sim::MAX_TEXT {
        return Err(Error::Limit);
    }
    let s = value.to_string();
    if s.len() > core_sim::MAX_TEXT {
        return Err(Error::Limit);
    }
    Ok(s)
}

fn grid(data: &PackedInt64Array) -> core_sim::Result<Grid> {
    if data.len() > 4 * core_sim::MAX_TILES {
        return Err(Error::Limit);
    }
    if !data.len().is_multiple_of(4) {
        return Err(Error::InvalidTile);
    }
    let mut tiles = Vec::with_capacity(data.len() / 4);
    for t in data.as_slice().as_chunks::<4>().0 {
        let coord = |x| i32::try_from(x).map_err(|_| Error::InvalidTile);
        tiles.push(Tile {
            hex: Hex(coord(t[0])?, coord(t[1])?),
            cost: t[2],
            occupied: match t[3] {
                0 => false,
                1 => true,
                _ => return Err(Error::InvalidTile),
            },
        });
    }
    Grid::new(tiles)
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoGrid {}
#[godot_api]
impl EgoGrid {
    #[func]
    fn identity() -> GString {
        core_sim::API.into()
    }

    #[func]
    fn path(
        data: PackedInt64Array,
        start: Vector2i,
        goal: Vector2i,
        ignore: bool,
        limit: i64,
    ) -> VarDictionary {
        reply(
            grid(&data)
                .and_then(|g| g.path(Hex(start.x, start.y), Hex(goal.x, goal.y), ignore, limit))
                .map(|path| {
                    path.into_iter()
                        .map(|Hex(x, y)| Vector2i::new(x, y))
                        .collect::<Array<Vector2i>>()
                }),
        )
    }

    #[func]
    fn reachable(
        data: PackedInt64Array,
        start: Vector2i,
        budget: i64,
        ignore: bool,
    ) -> VarDictionary {
        reply(
            grid(&data)
                .and_then(|g| g.reachable(Hex(start.x, start.y), budget, ignore))
                .map(|entries| {
                    let mut out = VarDictionary::new();
                    for (Hex(x, y), cost) in entries {
                        out.set(Vector2i::new(x, y), cost);
                    }
                    out
                }),
        )
    }
}

#[derive(GodotClass)]
#[class(init,base=RefCounted)]
struct EgoNamed {
    #[init(val=Named::new(0))]
    inner: Named,
}
#[godot_api]
impl EgoNamed {
    #[func]
    fn reset(&mut self, seed: i64) {
        self.inner = Named::new(seed);
    }
    #[func]
    fn fnv1a(name: GString) -> VarDictionary {
        reply(text(&name).and_then(|s| rng::fnv1a(&s)))
    }
    #[func]
    fn roll(&mut self, bound: i64, name: GString) -> VarDictionary {
        reply(text(&name).and_then(|s| self.inner.roll(bound, &s)))
    }
    #[func]
    fn streams(&self, counts: bool) -> VarDictionary {
        let mut out = VarDictionary::new();
        for (name, state, calls) in self.inner.streams() {
            out.set(
                &StringName::from(name),
                if counts { calls } else { i64::from(state) },
            );
        }
        out
    }
}

#[derive(GodotClass)]
#[class(init,base=RefCounted)]
struct EgoLegacy {
    #[init(val=Legacy::new(1))]
    inner: Legacy,
}
#[godot_api]
impl EgoLegacy {
    #[func]
    fn snapshot(&self) -> VarDictionary {
        let s = self.inner.snapshot();
        vdict! {"state" => s.state,"calls" => s.calls,"epoch" => s.epoch.as_str()}
    }
    #[func]
    fn restore_state(&mut self, state: i64, calls: i64, epoch: GString) -> VarDictionary {
        reply(
            text(&epoch)
                .and_then(|epoch| {
                    self.inner.restore(Snapshot {
                        state: state as u32,
                        calls,
                        epoch,
                    })
                })
                .map(|_| true),
        )
    }
    #[func]
    fn seed_with(&mut self, value: i64, epoch: GString) -> VarDictionary {
        reply(
            text(&epoch)
                .and_then(|s| self.inner.seed_with(value, &s))
                .map(|_| true),
        )
    }
    #[func]
    fn map_seed(&mut self, value: i64) -> i64 {
        self.inner.seed_map_generation(value)
    }
    #[func]
    fn turn_seed(&mut self, value: i64, turn: i64) {
        self.inner.seed_strategic_turn(value, turn);
    }
    #[func]
    fn next_u15(&mut self) -> VarDictionary {
        reply(self.inner.next_u15())
    }
    #[func]
    fn below(&mut self, bound: i64) -> VarDictionary {
        reply(self.inner.below(bound))
    }
    #[func]
    fn weighted(&mut self, weights: PackedInt64Array) -> VarDictionary {
        reply(self.inner.weighted(weights.as_slice()).map(|choice|vdict!{"index" => choice.index as i64,"total" => choice.total,"rolled" => choice.rolled}))
    }
}
