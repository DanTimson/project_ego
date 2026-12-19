use crate::activation::EgoActivation;
use ego_core::{
    self as core_sim, Error,
    activation::Activation,
    schedule::{
        self as sched, MAX_SIDES, MAX_UNITS, PhaseOutcome, RoundInput, Schedule, SideState,
        SideView, UnitState,
    },
};
use godot::prelude::*;

type CellHandles = Vec<Gd<EgoSidePass>>;
type UnitHandles = Vec<Gd<EgoActivation>>;
type LoadedState = (Vec<SideView>, CellHandles, UnitHandles);

fn error_reply(error: Error) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("ok", false);
    out.set("error", format!("{error:?}").as_str());
    out
}

fn value_reply<T: ToGodot>(result: core_sim::Result<T>) -> VarDictionary {
    match result {
        Ok(value) => {
            let mut out = VarDictionary::new();
            out.set("ok", true);
            out.set("value", &value.to_variant());
            out
        }
        Err(error) => error_reply(error),
    }
}

fn phase_reply(result: core_sim::Result<PhaseOutcome>, schedule: &Schedule) -> VarDictionary {
    match result {
        Ok(outcome) => {
            let mut value = VarDictionary::new();
            value.set("ended", outcome.ended);
            value.set("new_round", outcome.new_round);
            value.set("round", schedule.round_number());
            value.set("active_side", schedule.active_side());
            let mut out = VarDictionary::new();
            out.set("ok", true);
            out.set("value", &value);
            out
        }
        Err(error) => error_reply(error),
    }
}

fn parse_flag(value: i64) -> core_sim::Result<bool> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::InvalidRequest),
    }
}

struct ParsedSide {
    id: i64,
    leader_initiative: i64,
    is_attacker: bool,
    unit_count: usize,
}

fn parse_side_meta(data: &PackedInt64Array) -> core_sim::Result<Vec<ParsedSide>> {
    let slice = data.as_slice();
    if !slice.len().is_multiple_of(4) {
        return Err(Error::InvalidRequest);
    }
    let count = slice.len() / 4;
    if count > MAX_SIDES {
        return Err(Error::Limit);
    }
    let mut sides = Vec::with_capacity(count);
    let mut total_units = 0usize;
    for i in 0..count {
        let base = i * 4;
        let unit_count = usize::try_from(slice[base + 3]).map_err(|_| Error::InvalidRequest)?;
        total_units = total_units.checked_add(unit_count).ok_or(Error::Limit)?;
        if total_units > MAX_UNITS {
            return Err(Error::Limit);
        }
        sides.push(ParsedSide {
            id: slice[base],
            leader_initiative: slice[base + 1],
            is_attacker: parse_flag(slice[base + 2])?,
            unit_count,
        });
    }
    Ok(sides)
}

fn parse_side_meta_only(data: &PackedInt64Array) -> core_sim::Result<Vec<SideState>> {
    let slice = data.as_slice();
    if !slice.len().is_multiple_of(3) {
        return Err(Error::InvalidRequest);
    }
    let count = slice.len() / 3;
    if count > MAX_SIDES {
        return Err(Error::Limit);
    }
    let mut sides = Vec::with_capacity(count);
    for i in 0..count {
        let base = i * 3;
        sides.push(SideState::new(
            slice[base],
            slice[base + 1],
            parse_flag(slice[base + 2])?,
            false,
        ));
    }
    Ok(sides)
}

fn parse_cells(
    cells: &Array<Gd<EgoSidePass>>,
    expected: usize,
) -> core_sim::Result<Vec<Gd<EgoSidePass>>> {
    if cells.len() != expected {
        return Err(Error::InvalidRequest);
    }
    let mut out = Vec::with_capacity(expected);
    for i in 0..expected {
        let cell = cells.get(i).ok_or(Error::InvalidRequest)?;
        let id = cell.instance_id();
        if out
            .iter()
            .any(|existing: &Gd<EgoSidePass>| existing.instance_id() == id)
        {
            return Err(Error::InvalidRequest);
        }
        out.push(cell);
    }
    Ok(out)
}

fn parse_round_input(data: &[i64], base: usize) -> core_sim::Result<RoundInput> {
    Ok(RoundInput {
        speed: data[base],
        contribution: data[base + 1],
        stamina_base: data[base + 2],
        stamina_recovery: data[base + 3],
        zud: parse_flag(data[base + 4])?,
    })
}

fn parse_units(
    units: &Array<Gd<EgoActivation>>,
    flags: &PackedInt64Array,
    round_inputs: Option<&PackedInt64Array>,
    expected: usize,
    hydrate_limiters: bool,
) -> core_sim::Result<(Vec<Gd<EgoActivation>>, Vec<UnitState>)> {
    if expected > MAX_UNITS {
        return Err(Error::Limit);
    }
    if units.len() != expected {
        return Err(Error::InvalidRequest);
    }
    let flag_slice = flags.as_slice();
    if flag_slice.len() != expected.saturating_mul(2) {
        return Err(Error::InvalidRequest);
    }
    let input_slice = match round_inputs {
        Some(data) => {
            let slice = data.as_slice();
            if slice.len() != expected.saturating_mul(5) {
                return Err(Error::InvalidRequest);
            }
            Some(slice)
        }
        None => None,
    };
    let mut handles = Vec::with_capacity(expected);
    let mut views = Vec::with_capacity(expected);
    for i in 0..expected {
        let handle = units.get(i).ok_or(Error::InvalidRequest)?;
        let id = handle.instance_id();
        if handles
            .iter()
            .any(|existing: &Gd<EgoActivation>| existing.instance_id() == id)
        {
            return Err(Error::InvalidRequest);
        }
        let activation = if hydrate_limiters {
            handle.bind().clone_hydrated()
        } else {
            handle.bind().inner.clone()
        };
        let alive = parse_flag(flag_slice[i * 2])?;
        let living = parse_flag(flag_slice[i * 2 + 1])?;
        let inputs = match input_slice {
            Some(slice) => parse_round_input(slice, i * 5)?,
            None => RoundInput::default(),
        };
        handles.push(handle);
        views.push(UnitState::new(alive, living, inputs, activation));
    }
    Ok((handles, views))
}

fn load_state(
    side_meta: &PackedInt64Array,
    cells: &Array<Gd<EgoSidePass>>,
    units: &Array<Gd<EgoActivation>>,
    flags: &PackedInt64Array,
    round_inputs: Option<&PackedInt64Array>,
    hydrate_limiters: bool,
) -> core_sim::Result<LoadedState> {
    let parsed_sides = parse_side_meta(side_meta)?;
    if parsed_sides.len() != cells.len() {
        return Err(Error::InvalidRequest);
    }
    let cell_handles = parse_cells(cells, parsed_sides.len())?;
    let total_units: usize = parsed_sides.iter().map(|side| side.unit_count).sum();
    let (unit_handles, views) =
        parse_units(units, flags, round_inputs, total_units, hydrate_limiters)?;
    let mut sides = Vec::with_capacity(parsed_sides.len());
    let mut views = views.into_iter();
    for (i, parsed) in parsed_sides.into_iter().enumerate() {
        let passed = cell_handles[i].bind().passed;
        let side_units: Vec<UnitState> = views.by_ref().take(parsed.unit_count).collect();
        sides.push(SideView::new(
            SideState::new(
                parsed.id,
                parsed.leader_initiative,
                parsed.is_attacker,
                passed,
            ),
            side_units,
        ));
    }
    Ok((sides, cell_handles, unit_handles))
}

fn commit(units: &[Gd<EgoActivation>], sides: &[SideView], cells: &[Gd<EgoSidePass>]) {
    let mut unit_idx = 0usize;
    for (side_idx, side) in sides.iter().enumerate() {
        if let Some(cell) = cells.get(side_idx) {
            let mut cell = cell.clone();
            cell.bind_mut().passed = side.state.passed;
        }
        for unit in &side.units {
            if let Some(handle) = units.get(unit_idx) {
                let mut handle = handle.clone();
                handle.bind_mut().commit_staged(unit.activation.clone());
            }
            unit_idx += 1;
        }
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoSidePass {
    pub(crate) passed: bool,
}

#[godot_api]
impl EgoSidePass {
    #[func]
    fn get_passed(&self) -> bool {
        self.passed
    }

    #[func]
    fn set_passed(&mut self, value: bool) {
        self.passed = value;
    }

    #[func]
    fn assign(&mut self, other: Gd<EgoSidePass>) {
        self.passed = other.bind().passed;
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoSchedule {
    pub(crate) inner: Schedule,
}

#[godot_api]
impl EgoSchedule {
    #[func]
    fn get_round_number(&self) -> i64 {
        self.inner.round_number()
    }

    #[func]
    fn set_round_number(&mut self, value: i64) {
        self.inner.set_round_number(value);
    }

    #[func]
    fn get_active_side(&self) -> i64 {
        self.inner.active_side()
    }

    #[func]
    fn set_active_side(&mut self, value: i64) {
        self.inner.set_active_side(value);
    }

    #[func]
    fn assign(&mut self, other: Gd<EgoSchedule>) {
        self.inner = other.bind().inner.clone();
    }

    #[func]
    fn first_side(side_meta: PackedInt64Array) -> VarDictionary {
        value_reply(parse_side_meta_only(&side_meta).and_then(|sides| sched::first_side(&sides)))
    }

    #[func]
    fn end_phase_plan(
        &self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
    ) -> VarDictionary {
        value_reply(
            load_state(&side_meta, &cells, &units, &flags, None, false)
                .and_then(|(sides, _, _)| self.inner.end_phase_will_begin_round(&sides)),
        )
    }

    #[func]
    fn auto_end_phase_plan(
        &self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
    ) -> VarDictionary {
        value_reply(
            load_state(&side_meta, &cells, &units, &flags, None, false).and_then(
                |(sides, _, _)| {
                    self.inner.auto_end_phase_plan(&sides).map(|plan| {
                        let mut out = VarDictionary::new();
                        out.set("should_end", plan.should_end);
                        out.set("new_round", plan.new_round);
                        out
                    })
                },
            ),
        )
    }

    #[func]
    fn begin_battle(
        &mut self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
        round_inputs: PackedInt64Array,
    ) -> VarDictionary {
        let mut next = self.inner.clone();
        let result = load_state(
            &side_meta,
            &cells,
            &units,
            &flags,
            Some(&round_inputs),
            true,
        )
        .and_then(|(mut sides, cell_handles, unit_handles)| {
            let outcome = next.begin_battle(&mut sides)?;
            Ok((outcome, sides, cell_handles, unit_handles))
        });
        match result {
            Ok((outcome, sides, cell_handles, unit_handles)) => {
                commit(&unit_handles, &sides, &cell_handles);
                self.inner = next;
                phase_reply(Ok(outcome), &self.inner)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn begin_new_round(
        &mut self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
        round_inputs: PackedInt64Array,
    ) -> VarDictionary {
        let mut next = self.inner.clone();
        let result = load_state(
            &side_meta,
            &cells,
            &units,
            &flags,
            Some(&round_inputs),
            true,
        )
        .and_then(|(mut sides, cell_handles, unit_handles)| {
            let outcome = next.begin_new_round(&mut sides)?;
            Ok((outcome, sides, cell_handles, unit_handles))
        });
        match result {
            Ok((outcome, sides, cell_handles, unit_handles)) => {
                commit(&unit_handles, &sides, &cell_handles);
                self.inner = next;
                phase_reply(Ok(outcome), &self.inner)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn end_phase(
        &mut self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
        round_inputs: PackedInt64Array,
    ) -> VarDictionary {
        let mut next = self.inner.clone();
        let result = load_state(
            &side_meta,
            &cells,
            &units,
            &flags,
            Some(&round_inputs),
            true,
        )
        .and_then(|(mut sides, cell_handles, unit_handles)| {
            let outcome = next.end_phase(&mut sides)?;
            Ok((outcome, sides, cell_handles, unit_handles))
        });
        match result {
            Ok((outcome, sides, cell_handles, unit_handles)) => {
                commit(&unit_handles, &sides, &cell_handles);
                self.inner = next;
                phase_reply(Ok(outcome), &self.inner)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn auto_end_phase_if_exhausted(
        &mut self,
        side_meta: PackedInt64Array,
        cells: Array<Gd<EgoSidePass>>,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
        round_inputs: PackedInt64Array,
    ) -> VarDictionary {
        let mut next = self.inner.clone();
        let result = load_state(
            &side_meta,
            &cells,
            &units,
            &flags,
            Some(&round_inputs),
            true,
        )
        .and_then(|(mut sides, cell_handles, unit_handles)| {
            let outcome = next.auto_end_phase_if_exhausted(&mut sides)?;
            Ok((outcome, sides, cell_handles, unit_handles))
        });
        match result {
            Ok((outcome, sides, cell_handles, unit_handles)) => {
                if outcome.ended {
                    commit(&unit_handles, &sides, &cell_handles);
                    self.inner = next;
                }
                phase_reply(Ok(outcome), &self.inner)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn activatable(
        &self,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
    ) -> VarDictionary {
        let expected = units.len();
        let result = parse_units(&units, &flags, None, expected, false).map(|(_, views)| {
            let mut out = PackedInt64Array::new();
            for index in sched::activatable_indices(&views) {
                out.push(index as i64);
            }
            out
        });
        value_reply(result)
    }

    #[func]
    fn phase_done(
        &self,
        units: Array<Gd<EgoActivation>>,
        flags: PackedInt64Array,
    ) -> VarDictionary {
        let expected = units.len();
        value_reply(
            parse_units(&units, &flags, None, expected, false)
                .map(|(_, views)| sched::phase_done(&views)),
        )
    }

    #[func]
    fn battle_over(&self, living_counts: PackedInt64Array) -> VarDictionary {
        value_reply(sched::battle_over_counts(living_counts.as_slice()))
    }
}

#[allow(dead_code)]
fn _keep_activation_import() -> Activation {
    Activation::new()
}
