use crate::reply;
use ego_core::Hex;
use ego_core::spatial::{Plan, Spatial};
use godot::prelude::*;

fn hex(v: Vector2i) -> Hex {
    Hex(v.x, v.y)
}
fn vec(Hex(x, y): Hex) -> Vector2i {
    Vector2i::new(x, y)
}

fn plan_value(plan: &Plan) -> VarDictionary {
    let mut path = Array::<Vector2i>::new();
    for &h in &plan.path {
        path.push(vec(h));
    }
    let mut d = VarDictionary::new();
    d.set("cost", plan.cost);
    d.set("stamina_cost", plan.stamina_cost);
    d.set("destination", vec(plan.destination));
    d.set("path", &path.to_variant());
    d.set("already_adjacent", plan.already_adjacent);
    d
}

fn plan_reply(result: ego_core::Result<Option<Plan>>) -> VarDictionary {
    let mut d = VarDictionary::new();
    match result {
        Ok(Some(plan)) => {
            d.set("ok", true);
            d.set("value", &plan_value(&plan).to_variant());
        }
        Ok(None) => {
            d.set("ok", true);
            d.set("value", &Variant::nil());
        }
        Err(e) => {
            d.set("ok", false);
            d.set("error", format!("{e:?}").as_str());
        }
    }
    d
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoSpatial {
    #[init(val = Spatial::empty())]
    pub(crate) inner: Spatial,
}

#[godot_api]
impl EgoSpatial {
    #[func]
    fn setup(&mut self, width: i64, height: i64) -> VarDictionary {
        match Spatial::new(width, height) {
            Ok(spatial) => {
                let mut coords = Array::<Vector2i>::new();
                for h in spatial.coords() {
                    coords.push(vec(h));
                }
                self.inner = spatial;
                reply::<Array<Vector2i>>(Ok(coords))
            }
            Err(e) => reply::<Array<Vector2i>>(Err(e)),
        }
    }

    #[func]
    fn width(&self) -> i64 {
        self.inner.width()
    }

    #[func]
    fn height(&self) -> i64 {
        self.inner.height()
    }

    #[func]
    fn set_width(&mut self, value: i64) {
        self.inner.set_width(value);
    }

    #[func]
    fn set_height(&mut self, value: i64) {
        self.inner.set_height(value);
    }

    #[func]
    fn distance(a: Vector2i, b: Vector2i) -> i64 {
        Spatial::distance(hex(a), hex(b))
    }

    #[func]
    fn contains(&self, at: Vector2i) -> bool {
        self.inner.contains(hex(at))
    }

    #[func]
    fn neighbours(&self, at: Vector2i) -> Array<Vector2i> {
        self.inner
            .neighbours(hex(at))
            .into_iter()
            .map(vec)
            .collect()
    }

    #[func]
    fn within(&self, centre: Vector2i, radius: i64) -> Array<Vector2i> {
        self.inner
            .within(hex(centre), radius)
            .into_iter()
            .map(vec)
            .collect()
    }

    #[func]
    fn ring(&self, centre: Vector2i, radius: i64) -> Array<Vector2i> {
        self.inner
            .ring(hex(centre), radius)
            .into_iter()
            .map(vec)
            .collect()
    }

    #[func]
    fn tile_bf_object(&self, at: Vector2i) -> i64 {
        self.inner.bf_object(hex(at)).unwrap_or(0)
    }

    #[func]
    fn set_tile_bf_object(&mut self, at: Vector2i, value: i64) -> bool {
        self.inner.set_bf_object(hex(at), value)
    }

    #[func]
    fn tile_move_cost(&self, at: Vector2i) -> i64 {
        self.inner.move_cost(hex(at)).unwrap_or(0)
    }

    #[func]
    fn set_tile_move_cost(&mut self, at: Vector2i, value: i64) -> bool {
        self.inner.set_move_cost(hex(at), value)
    }

    #[func]
    fn tile_stam_cost(&self, at: Vector2i) -> i64 {
        self.inner.stam_cost(hex(at)).unwrap_or(0)
    }

    #[func]
    fn set_tile_stam_cost(&mut self, at: Vector2i, value: i64) -> bool {
        self.inner.set_stam_cost(hex(at), value)
    }

    #[func]
    fn occupant_token(&self, at: Vector2i) -> i64 {
        self.inner.occupant_token(hex(at))
    }

    #[func]
    fn tokens(&self) -> PackedInt64Array {
        PackedInt64Array::from(self.inner.tokens())
    }

    #[func]
    fn first_token_location(&self, tokens: PackedInt64Array) -> VarDictionary {
        let mut out = VarDictionary::new();
        match self.inner.first_token_location(tokens.as_slice()) {
            Some(h) => {
                out.set("ok", true);
                out.set("value", &vec(h).to_variant());
            }
            None => {
                out.set("ok", true);
                out.set("value", &Variant::nil());
            }
        }
        out
    }

    #[func]
    fn place(&mut self, at: Vector2i) -> VarDictionary {
        reply(self.inner.place(hex(at)))
    }

    #[func]
    fn overwrite_occupant(&mut self, at: Vector2i) -> VarDictionary {
        reply(self.inner.overwrite_occupant(hex(at)))
    }

    #[func]
    fn remove_occupant(&mut self, at: Vector2i) -> i64 {
        self.inner.remove_occupant(hex(at))
    }

    #[func]
    fn relocate(&mut self, from: Vector2i, to: Vector2i, expected_token: i64) -> VarDictionary {
        reply(
            self.inner
                .relocate(hex(from), hex(to), expected_token)
                .map(|_| true),
        )
    }

    #[func]
    fn path(&self, start: Vector2i, goal: Vector2i, ignore: bool, limit: i64) -> VarDictionary {
        reply(
            self.inner
                .path(hex(start), hex(goal), ignore, limit)
                .map(|p| p.into_iter().map(vec).collect::<Array<Vector2i>>()),
        )
    }

    #[func]
    fn reachable(&self, start: Vector2i, budget: i64, ignore: bool) -> VarDictionary {
        reply(
            self.inner
                .reachable(hex(start), budget, ignore)
                .map(|entries| {
                    let mut out = VarDictionary::new();
                    for (h, cost) in entries {
                        out.set(vec(h), cost);
                    }
                    out
                }),
        )
    }

    #[func]
    fn move_plan(&self, start: Vector2i, goal: Vector2i, budget: i64) -> VarDictionary {
        plan_reply(self.inner.move_plan(hex(start), hex(goal), budget))
    }

    #[func]
    fn approach_plan(&self, start: Vector2i, target: Vector2i, budget: i64) -> VarDictionary {
        plan_reply(self.inner.approach_plan(hex(start), hex(target), budget))
    }

    #[func]
    fn projection(&self) -> PackedInt64Array {
        let coords = self.inner.coords();
        let mut data: Vec<i64> = Vec::with_capacity(coords.len() * 4);
        for h in coords {
            data.push(h.0 as i64);
            data.push(h.1 as i64);
            data.push(self.inner.move_cost(h).unwrap_or(0));
            data.push(i64::from(self.inner.occupant_token(h) != 0));
        }
        PackedInt64Array::from(data)
    }
}
