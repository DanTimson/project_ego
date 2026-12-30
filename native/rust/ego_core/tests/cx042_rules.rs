use std::collections::BTreeMap;

use ego_core::activation::Activation;
use ego_core::combatant::{AttackKind, Combatant, Definition};
use ego_core::modifier::{Hook, Modifier, ModifierSemantic, Params, gd_int, gd_string};
use ego_core::rng::Named;
use ego_core::rules::auras::{
    self, Aura, AuraBook, Scope, Side as AuraSide, Stacking as AuraStacking,
};
use ego_core::rules::charge;
use ego_core::rules::counterattack::{self, ExchangeAction, NoCounter};
use ego_core::rules::damage::{self, DamageContext};
use ego_core::rules::death_lifecycle::{self, DeathResolver, LifecycleEventKind};
use ego_core::rules::genesis_death_replacement::{
    self, GenesisDeathReplacementResolver, ReplacementDecision, ResolverInput,
};
use ego_core::rules::pipeline::{HookContext, PIPELINE, Pipeline};
use ego_core::rules::statuses;
use ego_core::rules::world::{AuraWorld, BattleWorld};
use ego_core::rules::{Environment, FnEnvironment, Roller, stamina, wounds};
use ego_core::spatial::Spatial;
use ego_core::status::{self, Capability, Status};
use ego_core::trace::Trace;
use ego_core::{Error, Hex};
use serde_json::{Value, json};

const PIPELINE_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/pipeline_fixture.json"
));
const MODIFIER_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/modifier_fixture.json"
));
const STATUS_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/status_fixture.json"
));
const AURA_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/aura_fixture.json"
));
const COUNTER_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/counter_fixture.json"
));

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn params(value: Value) -> Params {
    value.as_object().cloned().unwrap_or_default()
}

fn set_stat(unit: &mut Combatant, key: &str, value: &Value) {
    let int = gd_int(value, 0);
    match key {
        "name" => unit.name = gd_string(value),
        "content_id" => unit.content_id = gd_string(value),
        "instance_id" => unit.instance_id = gd_string(value),
        "definition_id" => unit.definition_id = int,
        "tier" => unit.tier = int,
        "attack" => unit.attack = int,
        "counter_attack" => unit.counter_attack = int,
        "ranged_attack" => unit.ranged_attack = int,
        "shooting_range" => unit.shooting_range = int,
        "defence" => unit.defence = int,
        "ranged_defence" => unit.ranged_defence = int,
        "resist" => unit.resist = int,
        "life_base" => unit.life_base = int,
        "life" => unit.life = int,
        "stamina_base" => unit.stamina_base = int,
        "stamina" => unit.set_stamina(int),
        "morale_base" => unit.morale_base = int,
        "morale" => unit.morale = int,
        "speed" => unit.speed = int,
        "attack_bonus" => unit.attack_bonus = int,
        "defence_bonus" => unit.defence_bonus = int,
        "conditional_bonus" => unit.conditional_bonus = int,
        "ammo_base" => unit.ammo_base = int,
        "ammo" => unit.set_ammo(int),
        "stamina_recovery" => unit.stamina_recovery = int,
        "movement_remaining" => unit.set_movement_remaining(int),
        "steps_this_round" => unit.set_steps_this_round(int),
        "action_spent" => unit.set_action_spent(value.as_bool().unwrap_or(false)),
        "forced_rest" => unit.set_forced_rest(value.as_bool().unwrap_or(false)),
        "resting" => unit.set_resting(value.as_bool().unwrap_or(false)),
        "alive" => unit.alive = value.as_bool().unwrap_or(true),
        "battle_owned" => unit.battle_owned = value.as_bool().unwrap_or(false),
        "discarded" => unit.discarded = value.as_bool().unwrap_or(false),
        "morale_break_accumulator" => unit.morale_break_accumulator = int,
        "flags" => {
            for flag in value.as_array().cloned().unwrap_or_default() {
                unit.set_flag(gd_string(&flag));
            }
        }
        "subtypes" => {
            for subtype in value.as_array().cloned().unwrap_or_default() {
                unit.add_subtype(gd_string(&subtype));
            }
        }
        "modifiers" => {
            for spec in value.as_array().cloned().unwrap_or_default() {
                unit.modifiers
                    .push(Modifier::from_dict(&spec, 0, "").unwrap());
            }
        }
        "damage_received" => {
            for (index, item) in value
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .take(4)
                .enumerate()
            {
                unit.damage_received[index] = gd_int(item, 0);
            }
        }
        "original_definition" => {
            unit.original_definition = Definition::from_json(value).unwrap().normalize(-1);
        }
        _ => {}
    }
}

fn build_unit(spec: &Value) -> Combatant {
    let mut unit = Combatant::new();
    if let Some(map) = spec.as_object() {
        for (key, value) in map {
            set_stat(&mut unit, key, value);
        }
    }
    unit
}

fn kinds(value: i64) -> AttackKind {
    AttackKind::from_code(value).unwrap()
}

fn offset_to_axial(col: i64, row: i64) -> Hex {
    let q = col - (row - (row & 1)) / 2;
    Hex(q as i32, row as i32)
}

#[derive(Clone)]
struct TestSide {
    id: i64,
    units: Vec<String>,
}

struct TestWorld {
    units: Vec<Combatant>,
    field: Spatial,
    tokens: BTreeMap<String, i64>,
    token_units: BTreeMap<i64, String>,
    sides: Vec<TestSide>,
    book: AuraBook,
    pipeline: bool,
}

impl TestWorld {
    fn new(width: i64, height: i64) -> Self {
        Self {
            units: Vec::new(),
            field: Spatial::new(width, height).unwrap(),
            tokens: BTreeMap::new(),
            token_units: BTreeMap::new(),
            sides: Vec::new(),
            book: AuraBook::new(),
            pipeline: true,
        }
    }

    fn side(&mut self, id: i64) -> &mut TestSide {
        if let Some(index) = self.sides.iter().position(|side| side.id == id) {
            return &mut self.sides[index];
        }
        self.sides.push(TestSide {
            id,
            units: Vec::new(),
        });
        self.sides.last_mut().unwrap()
    }

    fn add_unit(&mut self, id: &str, mut unit: Combatant, at: Hex, side: i64) {
        if unit.instance_id.is_empty() {
            unit.instance_id = id.to_string();
        }
        if unit.name == "unit" {
            unit.name = id.to_string();
        }
        if let Ok(token) = self.field.place(at) {
            self.tokens.insert(id.to_string(), token);
            self.token_units.insert(token, id.to_string());
        }
        self.units.push(unit);
        let side = self.side(side);
        if !side.units.iter().any(|entry| entry == id) {
            side.units.push(id.to_string());
        }
    }

    fn has_placement(&self, id: &str) -> bool {
        self.tokens.contains_key(id)
    }

    fn unit_name(&self, id: &str) -> Option<&Combatant> {
        self.units.iter().find(|unit| unit.instance_id == id)
    }
}

impl AuraWorld for TestWorld {
    fn unit(&self, id: &str) -> Option<&Combatant> {
        self.units.iter().find(|unit| unit.instance_id == id)
    }
    fn field(&self) -> &Spatial {
        &self.field
    }
    fn unit_position(&self, id: &str) -> Option<Hex> {
        let token = *self.tokens.get(id)?;
        if token == 0 {
            return None;
        }
        self.field.first_token_location(&[token])
    }
    fn side_of(&self, id: &str) -> Option<i64> {
        self.sides
            .iter()
            .find(|side| side.units.iter().any(|entry| entry == id))
            .map(|side| side.id)
    }
}

impl Environment for TestWorld {
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier> {
        auras::modifiers_for(unit, &self.book, self, None)
    }
}

impl BattleWorld for TestWorld {
    fn unit_mut(&mut self, id: &str) -> Option<&mut Combatant> {
        self.units.iter_mut().find(|unit| unit.instance_id == id)
    }
    fn occupant_at(&self, at: Hex) -> Option<String> {
        let token = self.field.occupant_token(at);
        if token == 0 {
            None
        } else {
            self.token_units.get(&token).cloned()
        }
    }
    fn remove_occupant(&mut self, at: Hex) {
        let old = self.field.remove_occupant(at);
        if old != 0 {
            self.token_units.remove(&old);
            self.tokens.retain(|_, token| *token != old);
        }
    }
    fn side_ids(&self) -> Vec<i64> {
        self.sides.iter().map(|side| side.id).collect()
    }
    fn side_units(&self, side: i64) -> Vec<String> {
        self.sides
            .iter()
            .find(|entry| entry.id == side)
            .map(|entry| entry.units.clone())
            .unwrap_or_default()
    }
    fn remove_from_side(&mut self, side: i64, id: &str) {
        if let Some(entry) = self.sides.iter_mut().find(|entry| entry.id == side)
            && let Some(position) = entry.units.iter().position(|unit| unit == id)
        {
            entry.units.remove(position);
        }
    }
    fn add_to_side(&mut self, side: i64, id: &str) {
        let entry = self.side(side);
        if !entry.units.iter().any(|unit| unit == id) {
            entry.units.push(id.to_string());
        }
    }
    fn pipeline(&self) -> Option<&Pipeline> {
        if self.pipeline { Some(&PIPELINE) } else { None }
    }
}

fn marker(ability: i64, remove_on_damage: bool) -> Status {
    let mut effect = Status::new();
    effect.id = format!("runtime-{ability:x}");
    effect.remove_on_damage = remove_on_damage;
    effect.modifiers.push(Modifier::make(
        ability,
        "add_flat",
        Hook::StatPassive,
        0,
        Params::new(),
        "",
        Vec::new(),
    ));
    effect
}

fn approx(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

fn trace_sources(traces: &[Trace]) -> Vec<String> {
    traces
        .iter()
        .flat_map(|trace| trace.steps.iter().map(|step| step.source.clone()))
        .collect()
}

fn source_names(trace: &Trace) -> Vec<String> {
    trace.steps.iter().map(|step| step.source.clone()).collect()
}

#[test]
fn modifier_pipeline_fixture_and_helpers() {
    let fx = fixture(MODIFIER_FIXTURE);
    let hooks = fx["hooks"].as_object().unwrap();
    for (name, value) in hooks {
        let hook = Hook::from_name(name).unwrap();
        assert_eq!(hook.code(), gd_int(value, -1));
    }
    let pipeline = Pipeline;
    for case in fx["cases"].as_array().unwrap() {
        let mut mods = Vec::new();
        for spec in case["mods"].as_array().unwrap() {
            let hook = Hook::from_code(gd_int(&spec["hook"], 10)).unwrap();
            mods.push(Modifier::make(
                gd_int(&spec["ability"], 0),
                gd_string(&spec["handler"]),
                hook,
                gd_int(&spec["power"], 0),
                params(spec["params"].clone()),
                gd_string(&spec["source"]),
                Vec::new(),
            ));
        }
        let mut ctx = HookContext::default();
        if let Some(map) = case["ctx"].as_object() {
            if let Some(stat) = map.get("stat") {
                ctx.stat = Some(gd_string(stat));
            }
            if let Some(against) = map.get("against") {
                ctx.against = Some(gd_string(against));
            }
            if let Some(school) = map.get("school") {
                ctx.school = Some(gd_string(school));
            }
        }
        if let Some(list) = case["ctx_target_subtypes"].as_array() {
            ctx.target_subtypes = Some(list.iter().map(gd_string).collect());
        }
        let hook = Hook::from_code(gd_int(&case["hook"], 10)).unwrap();
        if gd_string(&case["mode"]) == "flag" {
            let got = pipeline.flag(&mods, hook, &ctx);
            assert_eq!(
                got,
                case["expected"].as_bool().unwrap(),
                "{}",
                gd_string(&case["label"])
            );
        } else {
            let base = case["base"].as_f64().unwrap_or(0.0);
            let (got, _) = pipeline.resolve(base, &mods, hook, &mut ctx, "");
            let want = case["expected"].as_f64().unwrap_or(0.0);
            assert!(
                approx(got, want),
                "{}: got {got} want {want}",
                gd_string(&case["label"])
            );
        }
    }
    let mut ghost = Modifier::new(99, "not_implemented", Hook::StatPassive, 5, "opcode 99")
        .with_params(json!({"stat": "attack"}));
    let mut ctx = HookContext::for_stat("attack");
    let (value, trace) = pipeline.resolve(
        8.0,
        std::slice::from_ref(&ghost),
        Hook::StatPassive,
        &mut ctx,
        "",
    );
    assert_eq!(value, 8.0);
    assert!(
        trace
            .steps
            .iter()
            .any(|step| step.note.contains("no handler"))
    );

    let mods: Vec<Modifier> = fx["spell_grants"]["mods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|spec| {
            Modifier::make(
                gd_int(&spec["ability"], 0),
                gd_string(&spec["handler"]),
                Hook::from_code(gd_int(&spec["hook"], 10)).unwrap(),
                gd_int(&spec["power"], 0),
                params(spec["params"].clone()),
                gd_string(&spec["source"]),
                Vec::new(),
            )
        })
        .collect();
    let expected: Vec<String> = fx["spell_grants"]["expected"]
        .as_array()
        .unwrap()
        .iter()
        .map(gd_string)
        .collect();
    assert_eq!(ego_core::rules::handlers::spells_granted(&mods), expected);
    ghost.power = 1;
    let terrain = Modifier::make(
        1,
        "terrain_knowledge",
        Hook::StatPassive,
        3,
        params(json!({"terrain": "forest"})),
        "",
        Vec::new(),
    );
    assert_eq!(
        ego_core::rules::handlers::knows_terrain(&[terrain], "forest"),
        3
    );
    let magic = Modifier::make(
        1,
        "damage_type",
        Hook::StatPassive,
        0,
        params(json!({"applies_to": "melee", "type": "magic"})),
        "",
        Vec::new(),
    );
    assert_eq!(
        ego_core::rules::handlers::defence_stat_for(&[magic], false),
        "resist"
    );
}

#[test]
fn damage_pipeline_fixture_vectors() {
    let fx = fixture(PIPELINE_FIXTURE);
    for case in fx["attack_value"].as_array().unwrap() {
        let unit = build_unit(&case["unit"]);
        let (got, _) =
            damage::current_attack(&unit, kinds(gd_int(&case["kind"], 0)), None).unwrap();
        assert!(
            approx(got, case["expected"].as_f64().unwrap()),
            "{}: got {got}",
            gd_string(&case["label"])
        );
    }
    for case in fx["defence_value"].as_array().unwrap() {
        let unit = build_unit(&case["unit"]);
        let (got, _) =
            damage::current_defence(&unit, kinds(gd_int(&case["kind"], 0)), None).unwrap();
        assert_eq!(
            got,
            gd_int(&case["expected"], 0),
            "{}",
            gd_string(&case["label"])
        );
    }
    for case in fx["multipliers"]["wound"].as_array().unwrap() {
        let mut unit = Combatant::new();
        unit.life_base = gd_int(&case["life_base"], 0);
        unit.life = gd_int(&case["life"], 0);
        let (got, _) = wounds::modifier(&unit);
        assert!(approx(got, case["expected"].as_f64().unwrap()));
    }
    for case in fx["multipliers"]["stamina"].as_array().unwrap() {
        let mut unit = Combatant::new();
        unit.set_stamina(gd_int(&case["stamina"], 0));
        let (got, _) = stamina::modifier(&unit);
        assert!(approx(got, case["expected"].as_f64().unwrap()));
    }
    for case in fx["multipliers"]["morale"].as_array().unwrap() {
        let mut unit = Combatant::new();
        unit.morale = gd_int(&case["morale"], 0);
        unit.morale_base = gd_int(&case["morale_base"], 0);
        let (got, _) = ego_core::rules::morale::modifier(&unit);
        assert!(
            approx(got, case["expected"].as_f64().unwrap()),
            "morale {} got {got}",
            unit.morale
        );
    }
    for case in fx["attack_entry"].as_array().unwrap() {
        let mut unit = Combatant::new();
        let base = gd_int(&case["base"], 0);
        unit.attack = base;
        unit.counter_attack = base;
        unit.ranged_attack = base;
        unit.morale = 10;
        unit.morale_base = 10;
        if case["no_fight"].as_bool().unwrap() {
            unit.set_flag("Не сражается");
        }
        let (got, _) =
            damage::current_attack(&unit, kinds(gd_int(&case["kind"], 0)), None).unwrap();
        assert_eq!(
            got as i64,
            gd_int(&case["expected"], 0),
            "base {base} kind {} no_fight {}",
            case["kind"],
            case["no_fight"]
        );
    }
    let mut disabled = Combatant::new();
    disabled.attack = 7;
    disabled.counter_attack = 7;
    disabled.ranged_attack = 7;
    disabled.morale = 10;
    disabled.modifiers.push(Modifier::make(
        0x26,
        "modifier_0x26",
        Hook::DamageVsTarget,
        0,
        Params::new(),
        "0x26",
        vec![ModifierSemantic::MeleeExchangeSuppressed],
    ));
    assert_eq!(
        damage::current_attack(&disabled, AttackKind::Melee, None)
            .unwrap()
            .0 as i64,
        0
    );
    assert_eq!(
        damage::current_attack(&disabled, AttackKind::Counter, None)
            .unwrap()
            .0 as i64,
        0
    );
    assert_eq!(
        damage::current_attack(&disabled, AttackKind::Ranged, None)
            .unwrap()
            .0 as i64,
        7
    );

    for case in fx["conditional_attack_power"].as_array().unwrap() {
        let unit = build_unit(&case["unit"]);
        let selected = case["selected_ordinary_1_5x"].as_bool().unwrap();
        let (got, trace) = damage::attack_power_before_randomisation(
            &unit,
            kinds(gd_int(&case["kind"], 0)),
            selected,
            1,
            1,
            None,
        )
        .unwrap();
        assert_eq!(
            got,
            gd_int(&case["expected"], 0),
            "{}",
            gd_string(&case["label"])
        );
        if selected {
            let sources = source_names(&trace);
            let branch = sources
                .iter()
                .position(|source| source == "selected ordinary 1.5x branch")
                .unwrap();
            let conditional = sources
                .iter()
                .position(|source| source == "conditional attack contribution")
                .unwrap();
            assert!(branch < conditional);
        }
    }
    let mut immune = Combatant::new();
    immune.attack = 20;
    immune.defence = 7;
    immune.ranged_defence = 7;
    immune.life_base = 20;
    immune.life = 20;
    immune.set_stamina(0);
    immune.morale = 10;
    immune.modifiers.push(Modifier::make(
        0x12,
        "modifier_0x12",
        Hook::Stamina,
        0,
        Params::new(),
        "0x12",
        vec![ModifierSemantic::StaminaMutationSuppressed],
    ));
    assert_eq!(
        damage::current_attack(&immune, AttackKind::Melee, None)
            .unwrap()
            .0 as i64,
        8
    );
    assert_eq!(
        damage::current_defence(&immune, AttackKind::Melee, None)
            .unwrap()
            .0,
        3
    );
    assert_eq!(
        damage::current_defence(&immune, AttackKind::Ranged, None)
            .unwrap()
            .0,
        3
    );

    for case in fx["defence_tail"].as_array().unwrap() {
        let mut unit = Combatant::new();
        unit.defence = gd_int(&case["value"], 0);
        unit.ranged_defence = gd_int(&case["value"], 0);
        unit.set_stamina(gd_int(&case["stamina"], 0));
        let (got, _) =
            damage::current_defence(&unit, kinds(gd_int(&case["kind"], 0)), None).unwrap();
        assert_eq!(got, gd_int(&case["expected"], 0));
    }
    for case in fx["morale_attack"].as_array().unwrap() {
        let mut unit = Combatant::new();
        let base = gd_int(&case["base"], 0);
        unit.attack = base;
        unit.counter_attack = base;
        unit.ranged_attack = base;
        unit.morale = gd_int(&case["morale"], 0);
        unit.morale_base = 999;
        let (got, _) =
            damage::current_attack(&unit, kinds(gd_int(&case["kind"], 0)), None).unwrap();
        assert_eq!(got as i64, gd_int(&case["expected"], 0));
    }
    for case in fx["roll_attack"].as_array().unwrap() {
        let mut rng = Named::new(gd_int(&case["seed"], 0));
        let expected: Vec<i64> = case["expected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| gd_int(v, 0))
            .collect();
        for want in expected {
            let (got, _) =
                damage::roll_attack(gd_int(&case["attack"], 0), &mut rng, "attack").unwrap();
            assert_eq!(got, want);
        }
    }
    for case in fx["resolve"].as_array().unwrap() {
        let attacker = build_unit(&case["attacker"]);
        let defender = build_unit(&case["defender"]);
        let mut rng = Named::new(gd_int(&case["seed"], 0));
        let expected: Vec<i64> = case["expected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| gd_int(v, 0))
            .collect();
        for want in expected {
            let (got, _) = damage::resolve_attack(
                &attacker,
                &defender,
                kinds(gd_int(&case["kind"], 0)),
                &mut rng,
                false,
                1,
                1,
                None,
            )
            .unwrap();
            assert_eq!(got, want, "{}", gd_string(&case["label"]));
        }
    }
    assert!(damage::trunc0_ratio(19, 3, 2).unwrap() == 28);
    assert!(damage::trunc0_ratio(-3, 3, 2).unwrap() == -4);
    assert!(damage::trunc0_half(5) == 2 && damage::trunc0_half(-5) == -2);
    assert!(
        damage::trunc0_half(9007199254740995) == 4503599627370497
            && damage::trunc0_half(-9007199254740995) == -4503599627370497
    );
}

struct MidpointRoller;
impl Roller for MidpointRoller {
    fn roll(&mut self, bound: i64, _stream: &str) -> ego_core::Result<i64> {
        Ok(bound / 2)
    }
}

#[test]
fn ranged_damage_branches() {
    let context = DamageContext::pipeline_only();
    let modifier = |ability: i64, power: i64| {
        Modifier::make(
            ability,
            "cx012_numeric_branch",
            Hook::DamageVsTarget,
            power,
            Params::new(),
            "numeric branch",
            Vec::new(),
        )
    };
    let resistance_modifier = |power: i64| {
        Modifier::make(
            0x06,
            "stat_delta",
            Hook::StatPassive,
            power,
            params(json!({"stat": "resist"})),
            "represented resistance provider",
            Vec::new(),
        )
    };
    let resolve = |ranged_defence: i64,
                   resistance: i64,
                   modifiers: Vec<Modifier>,
                   target_modifiers: Vec<Modifier>|
     -> (i64, Vec<Trace>, i64) {
        let mut attacker = Combatant::new();
        attacker.name = "attacker".into();
        attacker.ranged_attack = 20;
        attacker.life = 30;
        attacker.life_base = 30;
        attacker.set_stamina(10);
        attacker.morale = 10;
        attacker.modifiers = modifiers;
        let mut defender = Combatant::new();
        defender.name = "target".into();
        defender.ranged_defence = ranged_defence;
        defender.resist = resistance;
        defender.life = 40;
        defender.life_base = 40;
        defender.set_stamina(10);
        defender.morale = 10;
        defender.modifiers = target_modifiers;
        let mut rng = MidpointRoller;
        damage::resolve_ranged_attack(&attacker, &defender, &mut rng, Some(&context)).unwrap()
    };
    let cases: [(i64, i64, Vec<Modifier>, i64, i64); 8] = [
        (7, 2, vec![], 13, 1),
        (2, 4, vec![modifier(0x1C, 1)], 16, 2),
        (2, 7, vec![modifier(0x1C, 1), modifier(0x5F, 3)], 16, 2),
        (9, 20, vec![modifier(0x11, 1), modifier(0x4D, 3)], 19, 1),
        (9, 20, vec![modifier(0x4D, 3)], 14, 1),
        (7, 3, vec![modifier(0x3C, 8)], 18, 1),
        (7, 3, vec![modifier(0x3C, 3)], 13, 1),
        (
            12,
            3,
            vec![
                modifier(0x1C, 1),
                modifier(0x11, 1),
                modifier(0x4D, 9),
                modifier(0x3C, 8),
            ],
            17,
            2,
        ),
    ];
    for (index, (rdef, resist, mods, want_damage, want_channel)) in cases.into_iter().enumerate() {
        let (damage, traces, channel) = resolve(rdef, resist, mods, vec![]);
        assert_eq!(damage, want_damage, "case {index}");
        assert_eq!(channel, want_channel, "case {index}");
        let sources = trace_sources(&traces);
        if index == 0 {
            assert!(
                sources.contains(&"ordinary ranged-defence branch".to_string()),
                "case {index} uses the ordinary ranged branch"
            );
            assert!(
                !sources.contains(&"ranged resistance branch".to_string()),
                "case {index} has no resistance branch"
            );
        }
        if index == 1 {
            assert!(
                sources.contains(&"ranged resistance branch".to_string()),
                "case {index} uses the resistance branch"
            );
            assert!(
                !sources.contains(&"ordinary ranged-defence branch".to_string()),
                "case {index} has no ordinary branch"
            );
        }
        if index == 3 {
            let halving = sources
                .iter()
                .position(|s| s == "modifier 0x11 ranged-defence halving")
                .unwrap();
            let subtraction = sources
                .iter()
                .position(|s| s == "modifier 0x4D ranged-defence subtraction")
                .unwrap();
            let defence_sub = sources
                .iter()
                .position(|s| s == "defence subtraction")
                .unwrap();
            assert!(halving < subtraction && subtraction < defence_sub);
        }
        if index == 7 {
            assert!(!sources.contains(&"modifier 0x11 ranged-defence halving".to_string()));
            assert!(!sources.contains(&"modifier 0x4D ranged-defence subtraction".to_string()));
            assert!(!sources.contains(&"modifier 0x3C excess over resistance".to_string()));
        }
    }
    // Clamped negative resistance in 0x1C branch and 0x3C excess comparison.
    let (damage, traces, channel) = resolve(
        12,
        2,
        vec![modifier(0x1C, 1), modifier(0x5F, 3)],
        vec![resistance_modifier(-7)],
    );
    assert_eq!((damage, channel), (23, 2));
    let ordered = trace_sources(&traces);
    let clamp = ordered
        .iter()
        .position(|s| s == "final resistance clamp")
        .unwrap();
    let subtract = ordered
        .iter()
        .position(|s| s == "modifier 0x5F resistance subtraction")
        .unwrap();
    let defence_sub = ordered
        .iter()
        .position(|s| s == "defence subtraction")
        .unwrap();
    assert!(clamp < subtract && subtract < defence_sub);

    let (damage, traces, channel) =
        resolve(7, 2, vec![modifier(0x3C, 3)], vec![resistance_modifier(-7)]);
    assert_eq!((damage, channel), (16, 1));
    let excess = traces
        .iter()
        .flat_map(|trace| trace.steps.iter())
        .find(|step| step.source == "modifier 0x3C excess over resistance")
        .unwrap();
    assert_eq!(excess.note, "max(0, 3 - 0)");
    let (damage, channel, _) = {
        let (d, _, c) = resolve(7, 2, vec![modifier(0x1C, 0)], vec![]);
        (d, c, 0)
    };
    assert_eq!((damage, channel), (13, 1));
    let (base, _trace) = damage::current_resistance(
        &{
            let mut unit = Combatant::new();
            unit.name = "target".into();
            unit.resist = 4;
            unit.life = 40;
            unit.life_base = 40;
            unit.set_stamina(0);
            unit.morale = 10;
            unit.modifiers = vec![resistance_modifier(3)];
            unit
        },
        Some(&context),
    )
    .unwrap();
    assert_eq!(base, 7);
    let (base, trace) = damage::current_resistance(
        &{
            let mut unit = Combatant::new();
            unit.name = "target".into();
            unit.resist = 2;
            unit.life = 40;
            unit.life_base = 40;
            unit.set_stamina(0);
            unit.morale = 10;
            unit.modifiers = vec![resistance_modifier(-7)];
            unit
        },
        Some(&context),
    )
    .unwrap();
    assert_eq!(base, 0);
    let ordered = source_names(&trace);
    let clamp = ordered
        .iter()
        .position(|s| s == "final resistance clamp")
        .unwrap();
    let total = ordered
        .iter()
        .position(|s| s == "resistance provider total")
        .unwrap();
    assert!(total < clamp);
    let clamp_step = trace
        .steps
        .iter()
        .find(|step| step.source == "final resistance clamp")
        .unwrap();
    assert_eq!((clamp_step.before, clamp_step.after), (-5.0, 0.0));
}

#[test]
fn statuses_fixture_and_boundaries() {
    let fx = fixture(STATUS_FIXTURE);
    for case in fx["durations"].as_array().unwrap() {
        let got = statuses::effective_duration(
            gd_int(&case["base"], 0),
            gd_int(&case["concentration"], 0),
            gd_int(&case["duration_mod"], 0),
            gd_int(&case["target_resist"], 0),
            gd_int(&case["resist_duration"], 0),
            gd_int(&case["thaumaturgy"], 0),
        )
        .unwrap();
        assert_eq!(got, gd_int(&case["expected"], 0));
    }
    let base_unit = || {
        let mut unit = Combatant::new();
        unit.name = "u".into();
        unit.attack = 5;
        unit.life = 30;
        unit.life_base = 30;
        unit.set_stamina(10);
        unit.stamina_base = 10;
        unit.morale = 10;
        unit.morale_base = 10;
        unit
    };
    for case in fx["sequences"].as_array().unwrap() {
        let mut unit = base_unit();
        for spec in case["effects"].as_array().unwrap() {
            statuses::apply(&mut unit, Status::from_dict(spec).unwrap());
        }
        let reduce_by = gd_int(&case["reduce_by"], 0);
        if reduce_by > 0 {
            let tags: Vec<String> = case["reduce_tags"]
                .as_array()
                .unwrap()
                .iter()
                .map(gd_string)
                .collect();
            statuses::reduce_duration(&mut unit, reduce_by, true, &tags);
        }
        let mut removed = 0;
        let remove_id = gd_string(&case["remove_id"]);
        if !remove_id.is_empty() {
            removed = statuses::remove(&mut unit, &remove_id);
        }
        let ids: Vec<String> = unit.statuses.iter().map(|s| s.id.clone()).collect();
        let durations: Vec<i64> = unit.statuses.iter().map(|s| s.duration).collect();
        let powers: Vec<i64> = unit.statuses.iter().map(|s| s.power).collect();
        let expected = &case["after"];
        let want_ids: Vec<String> = expected["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(gd_string)
            .collect();
        let want_durations: Vec<i64> = expected["durations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| gd_int(v, 0))
            .collect();
        let want_powers: Vec<i64> = expected["powers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| gd_int(v, 0))
            .collect();
        assert_eq!(ids, want_ids, "{}", gd_string(&case["label"]));
        assert_eq!(durations, want_durations, "{}", gd_string(&case["label"]));
        assert_eq!(powers, want_powers, "{}", gd_string(&case["label"]));
        assert_eq!(
            removed,
            gd_int(&expected["removed"], 0),
            "{}",
            gd_string(&case["label"])
        );
    }
    for case in fx["provisional_lifecycle"].as_array().unwrap() {
        let mut unit = base_unit();
        if let Some(map) = case["unit"].as_object() {
            for (key, value) in map {
                set_stat(&mut unit, key, value);
            }
        }
        unit.life_base = case["unit"].get("life").map_or(30, |v| gd_int(v, 30));
        for spec in case["effects"].as_array().unwrap() {
            statuses::apply(&mut unit, Status::from_dict(spec).unwrap());
        }
        for _ in 0..gd_int(&case["steps"], 0) {
            statuses::tick_round(&mut unit).unwrap();
        }
        let expected = &case["after"];
        assert_eq!(
            unit.life,
            gd_int(&expected["life"], 0),
            "{}",
            gd_string(&case["label"])
        );
        assert_eq!(unit.stamina(), gd_int(&expected["stamina"], 0));
        assert_eq!(unit.morale, gd_int(&expected["morale"], 0));
        assert_eq!(unit.alive, expected["alive"].as_bool().unwrap());
        let ids: Vec<String> = unit.statuses.iter().map(|s| s.id.clone()).collect();
        let want_ids: Vec<String> = expected["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(gd_string)
            .collect();
        assert_eq!(ids, want_ids);
        let durations: Vec<i64> = unit.statuses.iter().map(|s| s.duration).collect();
        let want_durations: Vec<i64> = expected["durations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| gd_int(v, 0))
            .collect();
        assert_eq!(durations, want_durations);
    }
    // Isolation and serialization.
    let mut prototype = Status::new();
    prototype.id = "boon".into();
    prototype.name = "Synthetic boon".into();
    prototype.source = "fixture".into();
    prototype.duration = 4;
    prototype.power = 3;
    prototype.tags.push("buff".into());
    prototype.modifiers.push(Modifier::make(
        2,
        "stat_delta",
        Hook::StatPassive,
        3,
        params(json!({"stat": "attack"})),
        "synthetic status",
        Vec::new(),
    ));
    let mut left = base_unit();
    let mut right = base_unit();
    statuses::apply(&mut left, prototype.copy());
    statuses::apply(&mut right, prototype.copy());
    left.statuses[0].duration = 1;
    left.statuses[0].modifiers[0].power = 9;
    left.statuses[0].modifiers[0]
        .params
        .insert("stat".into(), Value::String("defence".into()));
    assert_eq!(right.statuses[0].duration, 4);
    assert_eq!(right.statuses[0].modifiers[0].power, 3);
    assert_eq!(
        gd_string(&right.statuses[0].modifiers[0].params["stat"]),
        "attack"
    );
    let serialized = right.statuses[0].to_dict();
    assert_eq!(serialized["id"], "boon");
    assert_eq!(serialized["duration"], 4);
    assert_eq!(serialized["modifiers"][0]["hook"], "STAT_PASSIVE");

    // Numeric status modifier remains a later provider.
    let context = DamageContext::pipeline_only();
    let actor = base_unit();
    let mut boon = Status::new();
    boon.id = "attack_boon".into();
    boon.duration = 4;
    boon.modifiers.push(Modifier::make(
        2,
        "stat_delta",
        Hook::StatPassive,
        3,
        params(json!({"stat": "attack"})),
        "synthetic status",
        Vec::new(),
    ));
    let mut actor = actor;
    statuses::apply(&mut actor, boon);
    assert_eq!(
        damage::current_attack(&actor, AttackKind::Melee, Some(&context))
            .unwrap()
            .0,
        8.0
    );
    statuses::remove(&mut actor, "attack_boon");
    assert_eq!(
        damage::current_attack(&actor, AttackKind::Melee, Some(&context))
            .unwrap()
            .0,
        5.0
    );

    let mut ranged = base_unit();
    ranged.ranged_attack = 0;
    let mut ranged_boon = Status::new();
    ranged_boon.id = "ranged_boon".into();
    ranged_boon.duration = 4;
    ranged_boon.modifiers.push(Modifier::make(
        2,
        "stat_delta",
        Hook::StatPassive,
        6,
        params(json!({"stat": "ranged_attack"})),
        "synthetic status",
        Vec::new(),
    ));
    statuses::apply(&mut ranged, ranged_boon);
    let (zero, zero_trace) =
        damage::current_attack(&ranged, AttackKind::Ranged, Some(&context)).unwrap();
    assert_eq!(zero as i64, 0);
    assert!(
        !zero_trace
            .steps
            .iter()
            .any(|step| step.source.contains("synthetic status"))
    );
    ranged.ranged_attack = 1;
    assert_eq!(
        damage::current_attack(&ranged, AttackKind::Ranged, Some(&context))
            .unwrap()
            .0 as i64,
        7
    );

    let mut wounded = base_unit();
    wounded.life = 5;
    wounded.life_base = 20;
    let mut painless = Status::new();
    painless.id = "painless".into();
    painless.duration = 4;
    painless.modifiers.push(Modifier::make(
        13,
        "grant_flag",
        Hook::StatPassive,
        0,
        params(json!({"flag": "Не чувствует боли"})),
        "status flag",
        Vec::new(),
    ));
    statuses::apply(&mut wounded, painless);
    assert!(wounded.has_flag("Не чувствует боли"));
    assert_eq!(wounds::modifier(&wounded).0, 1.0);
    statuses::remove(&mut wounded, "painless");
    assert!(wounds::modifier(&wounded).0 < 1.0);

    // Restrictions and fail-closed parsing.
    assert!(statuses::effective_duration(5, 2, 100, 4, 50, 1).unwrap() == 6);
    let parsed = status::parse_restrictions(&json!(["movement", "melee", "melee"])).unwrap();
    assert_eq!(parsed, vec![Capability::Movement, Capability::Melee]);
    assert!(status::parse_restrictions(&json!("movement")).is_err());
    assert!(status::parse_restrictions(&Value::Null).is_err());
    assert!(Status::from_dict(&json!({"id": "obsolete", "prevents_action": true})).is_err());
    let all_status = Status::from_dict(&json!({
        "id": "all",
        "restrictions": ["movement", "ranged", "melee", "casting", "activated_action", "melee"]
    }))
    .unwrap();
    assert_eq!(
        all_status.to_dict()["restrictions"],
        json!(["movement", "melee", "ranged", "casting", "activated_action"])
    );
    let mut blocked = base_unit();
    let all = Status::from_dict(&json!({
        "id": "all",
        "name": "Synthetic movement block",
        "restrictions": ["movement", "ranged"]
    }))
    .unwrap();
    statuses::apply(&mut blocked, all);
    assert!(!statuses::can_perform(&blocked, Capability::Movement.code()).0);
    assert_eq!(
        statuses::can_perform(&blocked, Capability::Movement.code()).1,
        "Synthetic movement block"
    );
    assert!(!statuses::can_perform(&blocked, 999).0);
    assert_eq!(
        statuses::restriction_reason(&blocked, 999),
        "unknown restricted by unknown capability"
    );
    assert_eq!(
        statuses::restriction_reason(&blocked, Capability::Ranged.code()),
        "ranged restricted by Synthetic movement block"
    );
    assert!(statuses::restriction_reason(&blocked, Capability::Melee.code()).is_empty());
    let zero_duration = Status::from_dict(&json!({"id": "zero", "duration": 0})).unwrap();
    let before = blocked.clone();
    statuses::apply(&mut blocked, zero_duration);
    assert_eq!(blocked, before);

    // Semantic vocabulary parsing and copy isolation.
    let parsed = ModifierSemantic::parse(&json!([
        "morale.underflow_suppressed",
        "stamina.mutation_suppressed",
        "morale.underflow_suppressed"
    ]))
    .unwrap();
    assert_eq!(
        parsed,
        vec![
            ModifierSemantic::StaminaMutationSuppressed,
            ModifierSemantic::MoraleUnderflowSuppressed
        ]
    );
    let native = Modifier::make(
        0,
        "noop",
        Hook::Stamina,
        0,
        params(json!({"nested": {"value": 1}})),
        "",
        parsed.clone(),
    );
    let mut copy = native.copy();
    copy.semantics.clear();
    if let Some(Value::Object(nested)) = copy.params.get_mut("nested") {
        nested.insert("value".into(), Value::from(2));
    }
    assert_eq!(native.semantics.len(), 2);
    assert_eq!(native.params["nested"]["value"], 1);
    assert_eq!(
        native.semantic_names(),
        vec![
            "stamina.mutation_suppressed".to_string(),
            "morale.underflow_suppressed".to_string()
        ]
    );
    assert!(ModifierSemantic::parse(&json!(["plugin.opaque"])).is_err());
}

fn aura_book_for_case(case: &Value, world: &mut TestWorld) {
    let mut units = BTreeMap::new();
    for spec in case["units"].as_array().unwrap() {
        let name = gd_string(&spec["name"]);
        let mut unit = Combatant::new();
        unit.name = name.clone();
        unit.life = gd_int(&spec["life"], 0);
        unit.life_base = gd_int(&spec["life_base"], 0);
        unit.set_stamina(gd_int(&spec["stamina"], 0));
        unit.stamina_base = gd_int(&spec["stamina_base"], 0);
        unit.morale = gd_int(&spec["morale"], 0);
        unit.morale_base = gd_int(&spec["morale_base"], 0);
        unit.alive = spec["alive"].as_bool().unwrap_or(true);
        for subtype in spec["subtypes"].as_array().cloned().unwrap_or_default() {
            unit.add_subtype(gd_string(&subtype));
        }
        let q = gd_int(&spec["q"], 0) as i32;
        let r = gd_int(&spec["r"], 0) as i32;
        let side_map = if gd_string(&spec["side"]) == "a" {
            0
        } else {
            1
        };
        world.add_unit(&name, unit, Hex(q, r), side_map);
        units.insert(name, ());
    }
    let mut book = AuraBook::new();
    for spec in case["auras"].as_array().unwrap() {
        let mut aura = Aura::default();
        aura.id = gd_string(&spec["id"]);
        aura.name = aura.id.clone();
        aura.scope = match gd_string(&spec["scope"]).as_str() {
            "battlefield" => Scope::Battlefield,
            "self" => Scope::SelfOnly,
            _ => Scope::Adjacent,
        };
        aura.affects = match gd_string(&spec["affects"]).as_str() {
            "enemy" => AuraSide::Enemy,
            "all" => AuraSide::All,
            _ => AuraSide::Ally,
        };
        aura.stacking = match gd_string(&spec["stacking"]).as_str() {
            "cumulative" => AuraStacking::Cumulative,
            _ => AuraStacking::Maximum,
        };
        aura.power = gd_int(&spec["power"], 0);
        if let Some(tick) = spec["tick"].as_object() {
            for (key, value) in tick {
                aura.tick.insert(key.clone(), gd_int(value, 0));
            }
        }
        for subtype in spec["only_subtypes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            aura.only_subtypes.push(gd_string(&subtype));
        }
        for subtype in spec["except_subtypes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            aura.except_subtypes.push(gd_string(&subtype));
        }
        let source = gd_string(&spec["source"]);
        aura.source = source.clone();
        book.push(&source, aura);
    }
    world.book = book;
}

#[test]
fn aura_fixture_vectors() {
    let fx = fixture(AURA_FIXTURE);
    for case in fx["cases"].as_array().unwrap() {
        let mut world = TestWorld::new(gd_int(&case["width"], 1), gd_int(&case["height"], 1));
        aura_book_for_case(case, &mut world);
        for want in case["expected"].as_array().unwrap() {
            let name = gd_string(&want["unit"]);
            let unit = world.unit_name(&name).unwrap().clone();
            let active = auras::active_for(&unit, &world.book, &world, None);
            let mut got_ids: Vec<String> = active.iter().map(|aura| aura.id.clone()).collect();
            got_ids.sort();
            let mut want_ids: Vec<String> = want["active"]
                .as_array()
                .unwrap()
                .iter()
                .map(gd_string)
                .collect();
            want_ids.sort();
            assert_eq!(got_ids, want_ids, "{} active", name);
            let (totals, _) = auras::tick_for(&unit, &world.book, &world).unwrap();
            let want_tick = want["tick"].as_object().unwrap();
            assert_eq!(totals.len(), want_tick.len(), "{} tick size", name);
            for (key, value) in want_tick {
                assert_eq!(
                    totals.get(key).copied(),
                    Some(gd_int(value, 0)),
                    "{} tick {key}",
                    name
                );
            }
            let mut unit_mut = world.unit_name(&name).unwrap().clone();
            auras::apply_tick(&mut unit_mut, &totals).unwrap();
            let after = &want["after"];
            assert_eq!(
                unit_mut.life,
                gd_int(&after["life"], 0),
                "{} after life",
                name
            );
            assert_eq!(unit_mut.stamina(), gd_int(&after["stamina"], 0));
            assert_eq!(unit_mut.morale, gd_int(&after["morale"], 0));
            assert_eq!(unit_mut.alive, after["alive"].as_bool().unwrap());
        }
    }
    // Aura modifier provider and proposed position.
    let mut world = TestWorld::new(4, 3);
    let mut leader = Combatant::new();
    leader.name = "leader".into();
    leader.life = 10;
    leader.life_base = 10;
    leader.set_stamina(10);
    leader.morale = 10;
    let near = {
        let mut unit = Combatant::new();
        unit.name = "near".into();
        unit.life = 10;
        unit.life_base = 10;
        unit.set_stamina(10);
        unit.morale = 10;
        unit
    };
    world.add_unit("leader", leader, Hex(1, 1), 0);
    world.add_unit("near", near, Hex(2, 1), 0);
    let mut aura = Aura {
        id: "speed_aura".into(),
        name: "speed_aura".into(),
        scope: Scope::Adjacent,
        affects: AuraSide::Ally,
        stacking: AuraStacking::Maximum,
        source: "leader".into(),
        power: 2,
        ..Aura::default()
    };
    aura.modifiers.push(Modifier::make(
        5,
        "stat_delta",
        Hook::StatPassive,
        2,
        params(json!({"stat": "speed"})),
        "aura",
        Vec::new(),
    ));
    world.book.push("leader", aura);
    let near = world.unit_name("near").unwrap().clone();
    let mods = auras::modifiers_for(&near, &world.book, &world, None);
    assert_eq!(mods.len(), 1);
    let mods = auras::modifiers_for(&near, &world.book, &world, Some(Hex(0, 0)));
    assert!(mods.is_empty());
}

fn counter_unit(spec: &Value) -> Combatant {
    let mut unit = Combatant::new();
    unit.name = "u".into();
    unit.attack = 8;
    unit.counter_attack = 6;
    unit.defence = 0;
    unit.life = 30;
    unit.set_stamina(10);
    unit.stamina_base = 10;
    unit.morale = 10;
    unit.morale_base = 10;
    if let Some(map) = spec.as_object() {
        for (key, value) in map {
            set_stat(&mut unit, key, value);
        }
    }
    unit.life_base = unit.life;
    unit
}

fn counter_world(attacker: &Combatant, defender: &Combatant) -> TestWorld {
    let mut world = TestWorld::new(3, 2);
    world.pipeline = false;
    let mut a = attacker.clone();
    a.instance_id = "attacker".into();
    let mut d = defender.clone();
    d.instance_id = "defender".into();
    world.add_unit("attacker", a, offset_to_axial(0, 0), 0);
    world.add_unit("defender", d, offset_to_axial(1, 0), 1);
    world
}

#[test]
fn counterattack_fixture_vectors() {
    let fx = fixture(COUNTER_FIXTURE);
    for case in fx["refusals"].as_array().unwrap() {
        let defender = counter_unit(&case["defender"]);
        let attacker = counter_unit(&case["attacker"]);
        let reason = counterattack::why_no_counter(
            &defender,
            &attacker,
            kinds(gd_int(&case["kind"], 0)),
            None,
        );
        assert_eq!(
            reason.code(),
            gd_int(&case["expected"], 0),
            "{}",
            gd_string(&case["label"])
        );
    }
    for case in fx["exchanges"].as_array().unwrap() {
        let attacker = counter_unit(&case["attacker"]);
        let defender = counter_unit(&case["defender"]);
        let mut world = counter_world(&attacker, &defender);
        let mut rng = Named::new(gd_int(&case["seed"], 0));
        let ex = counterattack::resolve(
            &mut world,
            &mut rng,
            "attacker",
            "defender",
            kinds(gd_int(&case["kind"], 0)),
            None,
            None,
            DeathResolver::Disabled,
        )
        .unwrap();
        let want_order: Vec<(String, i64)> = case["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    gd_string(&entry.as_array().unwrap()[0]),
                    gd_int(&entry.as_array().unwrap()[1], 0),
                )
            })
            .collect();
        let got_order: Vec<(String, i64)> = ex
            .order
            .iter()
            .map(|(kind, value)| (kind.name().to_string(), *value))
            .collect();
        assert_eq!(got_order, want_order, "{}", gd_string(&case["label"]));
        assert_eq!(ex.counter_first, case["counter_first"].as_bool().unwrap());
        assert_eq!(ex.attacker_died, case["attacker_died"].as_bool().unwrap());
        assert_eq!(ex.defender_died, case["defender_died"].as_bool().unwrap());
        if let Some(value) = case.get("attack_damage") {
            assert_eq!(ex.attack_damage, gd_int(value, 0));
        }
        if let Some(value) = case.get("counter_damage") {
            assert_eq!(ex.counter_damage, gd_int(value, 0));
        }
    }
    assert_eq!(counterattack::morale_kill_share(AttackKind::Melee), 1.0);
    assert_eq!(counterattack::morale_kill_share(AttackKind::Counter), 0.5);
    assert_eq!(counterattack::morale_kill_share(AttackKind::Ranged), 0.5);
    for case in fx["riders"].as_array().unwrap() {
        assert_eq!(
            counterattack::rider_fires(
                &gd_string(&case["ability"]),
                kinds(gd_int(&case["kind"], 0))
            ),
            case["expected"].as_bool().unwrap()
        );
    }
}

#[test]
fn counterattack_contextual_and_lifecycle_boundaries() {
    let attacker = counter_unit(&json!({"name": "attacker", "life": 50}));
    let mut status_disabled = counter_unit(&json!({"name": "status-disabled", "life": 50}));
    let mut effect = Status::new();
    effect.id = "numeric-0x26".into();
    effect.modifiers.push(Modifier::make(
        0x26,
        "modifier_0x26",
        Hook::DamageVsTarget,
        0,
        Params::new(),
        "",
        vec![ModifierSemantic::MeleeExchangeSuppressed],
    ));
    status_disabled.statuses.push(effect);
    assert!(!status_disabled.has_flag("Не сражается"));
    assert_eq!(
        counterattack::why_no_counter(&status_disabled, &attacker, AttackKind::Melee, None),
        NoCounter::CannotFight
    );

    let mut aura_disabled = counter_unit(&json!({"name": "aura-disabled", "life": 50}));
    aura_disabled.instance_id = "aura-disabled".into();
    let aura_mod = Modifier::make(
        0x26,
        "modifier_0x26",
        Hook::DamageVsTarget,
        0,
        Params::new(),
        "",
        vec![ModifierSemantic::MeleeExchangeSuppressed],
    );
    let env = FnEnvironment(move |unit: &Combatant| {
        if unit.instance_id == "aura-disabled" {
            vec![aura_mod.clone()]
        } else {
            Vec::new()
        }
    });
    let ctx = DamageContext {
        pipeline: Some(&PIPELINE),
        environment: Some(&env),
    };
    assert_eq!(
        counterattack::why_no_counter(&aura_disabled, &attacker, AttackKind::Melee, Some(&ctx)),
        NoCounter::CannotFight
    );
    let mut exhausted = counter_unit(&json!({"name": "exhausted", "stamina": 0}));
    exhausted.modifiers.push(Modifier::make(
        0x12,
        "modifier_0x12",
        Hook::Stamina,
        0,
        Params::new(),
        "",
        vec![ModifierSemantic::StaminaMutationSuppressed],
    ));
    assert_eq!(
        counterattack::why_no_counter(&exhausted, &attacker, AttackKind::Melee, None),
        NoCounter::Exhausted
    );

    // Charge consumption is flat post-defence and capped by current life.
    let make_world = |attacker: Combatant, defender: Combatant| -> TestWorld {
        let mut world = TestWorld::new(3, 2);
        world.pipeline = false;
        let mut a = attacker;
        a.instance_id = "attacker".into();
        let mut d = defender;
        d.instance_id = "defender".into();
        world.add_unit("attacker", a, offset_to_axial(0, 0), 0);
        world.add_unit("defender", d, offset_to_axial(1, 0), 1);
        world
    };
    let attacker = counter_unit(&json!({"attack": 3}));
    let defender = counter_unit(&json!({"counter_attack": 0, "defence": 20, "life": 30}));
    let mut world = make_world(attacker.clone(), defender.clone());
    let mut rng = Named::new(1);
    let ordinary = counterattack::resolve(
        &mut world,
        &mut rng,
        "attacker",
        "defender",
        AttackKind::Melee,
        None,
        None,
        DeathResolver::Disabled,
    )
    .unwrap();
    assert_eq!(ordinary.attack_damage, 0);
    let mut world = make_world(attacker.clone(), defender);
    let mut rng = Named::new(1);
    let charged = counterattack::resolve(
        &mut world,
        &mut rng,
        "attacker",
        "defender",
        AttackKind::Melee,
        None,
        Some(6),
        DeathResolver::Disabled,
    )
    .unwrap();
    assert_eq!(charged.attack_damage, 6);
    let capped_defender = counter_unit(&json!({"counter_attack": 0, "defence": 0, "life": 5}));
    let mut world = make_world(attacker.clone(), capped_defender);
    let mut rng = Named::new(1);
    let capped = counterattack::resolve(
        &mut world,
        &mut rng,
        "attacker",
        "defender",
        AttackKind::Melee,
        None,
        Some(6),
        DeathResolver::Disabled,
    )
    .unwrap();
    assert_eq!(capped.attack_damage, 5);
    assert_eq!(capped.order[0], (counterattack::OrderKind::Attack, 5));
    assert_eq!(
        capped
            .traces
            .iter()
            .flat_map(|t| t.steps.iter())
            .filter(|s| s.source == "target-life cap")
            .count(),
        1
    );
    assert_eq!(world.unit_name("defender").unwrap().life, 0);
    assert!(capped.defender_died);
    // Retaliation remains charge-free and RNG-identical.
    let a = counter_unit(&json!({"attack": 3, "life": 50}));
    let d = counter_unit(&json!({"counter_attack": 7, "defence": 0, "life": 50}));
    let mut world = make_world(a.clone(), d.clone());
    let mut r1 = Named::new(7);
    let plain = counterattack::resolve(
        &mut world,
        &mut r1,
        "attacker",
        "defender",
        AttackKind::Melee,
        None,
        None,
        DeathResolver::Disabled,
    )
    .unwrap();
    let mut world = make_world(a, d);
    let mut r2 = Named::new(7);
    let charged = counterattack::resolve(
        &mut world,
        &mut r2,
        "attacker",
        "defender",
        AttackKind::Melee,
        None,
        Some(2),
        DeathResolver::Disabled,
    )
    .unwrap();
    assert_eq!(plain.counter_damage, charged.counter_damage);
    // Action scale input reaches the initiating attack.
    let a = counter_unit(&json!({"attack": 20, "life": 50}));
    let d = counter_unit(&json!({"counter_attack": 0, "defence": 0, "life": 100}));
    let mut world = make_world(a, d);
    let mut rng = Named::new(1);
    let action = ExchangeAction {
        initiating_attack_scale_numerator: Some(3),
        initiating_attack_scale_denominator: Some(2),
    };
    let scaled = counterattack::resolve(
        &mut world,
        &mut rng,
        "attacker",
        "defender",
        AttackKind::Melee,
        Some(&action),
        None,
        DeathResolver::Disabled,
    )
    .unwrap();
    let sources = trace_sources(&scaled.traces);
    assert!(sources.contains(&"initiating attack scale 3/2".to_string()));
}

fn death_world() -> (TestWorld, Combatant, Combatant, Combatant) {
    let mut field = TestWorld::new(5, 5);
    let mut victim = Combatant::new();
    victim.name = "victim".into();
    victim.instance_id = "victim".into();
    victim.life = 1;
    victim.life_base = 10;
    victim.set_stamina(3);
    victim.stamina_base = 8;
    victim.morale = 7;
    victim.morale_base = 12;
    victim.set_ammo(2);
    victim.ammo_base = 5;
    victim.speed = 4;
    let mut ally = Combatant::new();
    ally.name = "ally".into();
    ally.instance_id = "ally".into();
    ally.life = 10;
    ally.life_base = 10;
    ally.morale = 5;
    ally.morale_base = 10;
    let mut enemy = Combatant::new();
    enemy.name = "enemy".into();
    enemy.instance_id = "enemy".into();
    enemy.life = 10;
    enemy.life_base = 10;
    enemy.morale = 5;
    enemy.morale_base = 10;
    field.add_unit("victim", victim.clone(), offset_to_axial(2, 2), 0);
    field.add_unit("ally", ally.clone(), offset_to_axial(1, 2), 0);
    field.add_unit("enemy", enemy.clone(), offset_to_axial(3, 2), 1);
    (field, victim, ally, enemy)
}

fn damage_world(
    world: &mut TestWorld,
    id: &str,
    amount: i64,
    resolver: Option<&dyn Fn(&Combatant) -> ReplacementDecision>,
) -> damage::DamageOutcome {
    let death = match resolver {
        Some(resolver) => DeathResolver::Lifecycle(resolver),
        None => DeathResolver::Lifecycle(&death_lifecycle::no_replacement),
    };
    death_lifecycle::apply_damage_world(world, id, amount, 0, death).unwrap()
}

fn original_snapshot(tier: i64, life_base: i64) -> Definition {
    let mut original = Combatant::new();
    original.name = "original".into();
    original.content_id = "synthetic:unit/7".into();
    original.definition_id = 7;
    original.tier = tier;
    original.attack = 4;
    original.counter_attack = 3;
    original.life_base = life_base;
    original.stamina_base = 9;
    original.morale_base = 11;
    original.speed = 3;
    original.ammo_base = 4;
    original.set_flag("original");
    original.definition_snapshot()
}

fn replacement_definition() -> Definition {
    Definition::from_json(&json!({
        "name": "replacement-901",
        "content_id": "synthetic:unit/901",
        "tier": 4,
        "life_base": 921,
        "stamina_base": 6,
        "morale_base": 13,
        "ammo_base": 7,
        "speed": 2
    }))
    .unwrap()
}

#[test]
fn death_lifecycle_vectors() {
    // Ordinary final death.
    let (mut world, victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(1, true), marker(2, false)];
    let outcome = damage_world(&mut world, "victim", 3, None);
    assert!(outcome.fatal_event && !outcome.final_alive);
    assert_eq!(world.unit("victim").unwrap().damage_received, [3, 0, 0, 0]);
    assert!(world.unit("victim").unwrap().statuses.is_empty());
    assert!(!world.unit("victim").unwrap().alive);
    assert!(!world.has_placement("victim"));
    assert!(world.side_units(0).iter().any(|id| id == "victim"));
    assert!(!world.unit("victim").unwrap().discarded);
    assert!(victim.life == 1);

    // Morale reaction, immunity and underflow before revival.
    let (mut world, _victim, _ally, _enemy) = death_world();
    let mut immune = Combatant::new();
    immune.name = "immune".into();
    immune.instance_id = "immune".into();
    immune.life = 10;
    immune.life_base = 10;
    immune.morale = 5;
    immune.modifiers.push(Modifier::make(
        0x13,
        "add_flat",
        Hook::StatPassive,
        0,
        Params::new(),
        "",
        vec![ModifierSemantic::MoraleUnderflowSuppressed],
    ));
    world.add_unit("immune", immune, offset_to_axial(2, 1), 0);
    let mut broken = Combatant::new();
    broken.name = "broken".into();
    broken.instance_id = "broken".into();
    broken.life = 10;
    broken.life_base = 10;
    broken.morale = 0;
    world.add_unit("broken", broken, offset_to_axial(1, 3), 0);
    world.unit_mut("victim").unwrap().statuses = vec![marker(death_lifecycle::REVIVE, false)];
    let outcome = damage_world(&mut world, "victim", 1, None);
    assert!(outcome.fatal_event && outcome.final_alive);
    assert_eq!(world.unit("ally").unwrap().morale, 4);
    assert_eq!(world.unit("enemy").unwrap().morale, 6);
    assert_eq!(world.unit("immune").unwrap().morale, 5);
    assert_eq!(world.unit("broken").unwrap().morale, 0);
    assert_eq!(world.unit("broken").unwrap().morale_break_accumulator, 10);

    // Revival preservation.
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.statuses = vec![marker(death_lifecycle::REVIVE, false), marker(2, false)];
        unit.morale_break_accumulator = 30;
        unit.set_movement_remaining(2);
        unit.set_action_spent(true);
    }
    let before = {
        let unit = world.unit("victim").unwrap();
        (
            unit.stamina(),
            unit.ammo(),
            unit.morale,
            unit.movement_remaining(),
            unit.action_spent(),
        )
    };
    damage_world(&mut world, "victim", 1, None);
    {
        let unit = world.unit("victim").unwrap();
        assert_eq!(unit.life, 10);
        assert_eq!(unit.morale_break_accumulator, 0);
        assert_eq!(
            (
                unit.stamina(),
                unit.ammo(),
                unit.morale,
                unit.movement_remaining(),
                unit.action_spent()
            ),
            before
        );
        assert!(unit.statuses.is_empty());
    }

    // Rollback alone and rollback before revival.
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.name = "temporary".into();
        unit.content_id = "synthetic:unit/999".into();
        unit.definition_id = 999;
        unit.tier = 4;
        unit.life_base = 40;
        unit.speed = 8;
        unit.ammo_base = 12;
        unit.set_movement_remaining(7);
        unit.set_ammo(9);
        unit.original_definition = original_snapshot(2, 17);
        unit.statuses = vec![marker(death_lifecycle::ROLLBACK, false)];
    }
    damage_world(&mut world, "victim", 1, None);
    {
        let unit = world.unit("victim").unwrap();
        assert_eq!(unit.definition_id, 7);
        assert_eq!(unit.content_id, "synthetic:unit/7");
        assert_eq!(unit.movement_remaining(), 2);
        assert_eq!(unit.ammo(), 4);
        assert_eq!(unit.stamina(), 3);
        assert_eq!(unit.morale, 7);
        assert!(!unit.alive);
    }
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.set_movement_remaining(1);
        unit.set_ammo(2);
        unit.original_definition = original_snapshot(2, 17);
        unit.statuses = vec![marker(death_lifecycle::ROLLBACK, false)];
    }
    damage_world(&mut world, "victim", 1, None);
    assert_eq!(world.unit("victim").unwrap().movement_remaining(), 1);
    assert_eq!(world.unit("victim").unwrap().ammo(), 2);

    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.life_base = 40;
        unit.original_definition = original_snapshot(2, 17);
        unit.statuses = vec![
            marker(death_lifecycle::ROLLBACK, false),
            marker(death_lifecycle::REVIVE, false),
        ];
    }
    damage_world(&mut world, "victim", 1, None);
    {
        let unit = world.unit("victim").unwrap();
        assert!(unit.alive);
        assert_eq!(unit.life, 17);
        assert_eq!(unit.definition_id, 7);
    }

    // Replacement and revival precedence.
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.original_definition = original_snapshot(3, 17);
        unit.statuses = vec![marker(2, false)];
        unit.set_movement_remaining(9);
        unit.set_action_spent(true);
        unit.morale_break_accumulator = 20;
    }
    let decision = ReplacementDecision::resolved(replacement_definition(), 901, 3);
    let outcome = damage_world(&mut world, "victim", 1, Some(&move |_| decision.clone()));
    assert!(outcome.final_alive);
    {
        let unit = world.unit("victim").unwrap();
        assert_eq!(unit.definition_id, 901);
        assert_eq!(
            (unit.life, unit.stamina(), unit.ammo(), unit.morale),
            (921, 6, 7, 13)
        );
        assert!(unit.statuses.is_empty());
        assert_eq!(unit.morale_break_accumulator, 0);
        assert_eq!(unit.movement_remaining(), 9);
        assert!(unit.action_spent());
        assert!(world.has_placement("victim"));
    }
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.definition_id = 8;
        unit.statuses = vec![marker(death_lifecycle::REVIVE, false)];
    }
    let decision = ReplacementDecision::resolved(replacement_definition(), 901, 3);
    let outcome = damage_world(&mut world, "victim", 1, Some(&move |_| decision.clone()));
    assert!(outcome.final_alive);
    assert_eq!(world.unit("victim").unwrap().definition_id, 8);
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(death_lifecycle::REVIVE, false)];
    let bogus = ReplacementDecision {
        status: "bogus".into(),
        ..ReplacementDecision::default()
    };
    let outcome = damage_world(&mut world, "victim", 1, Some(&move |_| bogus.clone()));
    assert!(outcome.final_alive);
    assert!(world.unit("victim").unwrap().alive);

    // Transfer and battle-owned final handling.
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(2, false)];
    world.unit_mut("victim").unwrap().set_movement_remaining(2);
    let position = world.unit_position("victim");
    let before = {
        let unit = world.unit("victim").unwrap();
        (
            unit.life,
            unit.stamina(),
            unit.ammo(),
            unit.movement_remaining(),
            unit.action_spent(),
            unit.statuses.clone(),
        )
    };
    assert!(death_lifecycle::transfer_to_opposite_side(&mut world, "victim").unwrap());
    assert!(!world.side_units(0).iter().any(|id| id == "victim"));
    assert_eq!(
        world
            .side_units(1)
            .iter()
            .filter(|id| *id == "victim")
            .count(),
        1
    );
    assert_eq!(world.unit_position("victim"), position);
    let after = {
        let unit = world.unit("victim").unwrap();
        (
            unit.life,
            unit.stamina(),
            unit.ammo(),
            unit.movement_remaining(),
            unit.action_spent(),
            unit.statuses.clone(),
        )
    };
    assert_eq!(after, before);
    death_lifecycle::transfer_to_opposite_side(&mut world, "victim").unwrap();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.life = 1;
        unit.set_action_spent(true);
        unit.statuses = vec![
            marker(death_lifecycle::REVIVE, false),
            marker(death_lifecycle::TRANSFER, false),
        ];
    }
    damage_world(&mut world, "victim", 1, None);
    {
        let unit = world.unit("victim").unwrap();
        assert!(unit.alive);
        assert!(world.side_units(1).iter().any(|id| id == "victim"));
        assert!(unit.action_spent());
    }
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(death_lifecycle::TRANSFER, false)];
    damage_world(&mut world, "victim", 1, None);
    {
        let unit = world.unit("victim").unwrap();
        assert!(!unit.alive);
        assert!(world.side_units(1).iter().any(|id| id == "victim"));
        assert!(!world.side_units(0).iter().any(|id| id == "victim"));
        assert!(!world.has_placement("victim"));
    }
    let (mut world, _victim, _ally, _enemy) = death_world();
    let mut owned = Combatant::new();
    owned.name = "owned".into();
    owned.instance_id = "owned".into();
    owned.life = 1;
    owned.life_base = 5;
    owned.battle_owned = true;
    world.add_unit("owned", owned, offset_to_axial(0, 0), 0);
    damage_world(&mut world, "owned", 1, None);
    assert!(world.unit("owned").unwrap().discarded);
    assert!(!world.side_units(0).iter().any(|id| id == "owned"));
    assert!(!world.has_placement("owned"));

    // Runtime-only markers and remove-on-damage ordering.
    let (mut world, _victim, _ally, _enemy) = death_world();
    world
        .unit_mut("victim")
        .unwrap()
        .modifiers
        .push(Modifier::make(
            death_lifecycle::REVIVE,
            "add_flat",
            Hook::StatPassive,
            0,
            Params::new(),
            "",
            Vec::new(),
        ));
    world.unit_mut("victim").unwrap().statuses = vec![marker(2, false)];
    let outcome = damage_world(&mut world, "victim", 1, None);
    assert!(outcome.final_death);
    assert!(!world.unit("victim").unwrap().alive);
    assert!(world.unit("victim").unwrap().statuses.is_empty());
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(death_lifecycle::REVIVE, true)];
    let outcome = damage_world(&mut world, "victim", 1, None);
    assert!(outcome.final_death);

    // Unresolved replacement fails closed before mutation.
    let (mut world, _victim, _ally, _enemy) = death_world();
    {
        let unit = world.unit_mut("victim").unwrap();
        unit.name = "temporary".into();
        unit.definition_id = 999;
        unit.original_definition = original_snapshot(2, 17);
        unit.statuses = vec![
            marker(death_lifecycle::ROLLBACK, false),
            marker(genesis_death_replacement::GENESIS_REPLACEMENT_MARKER, false),
            marker(2, false),
        ];
    }
    let before_statuses = world.unit("victim").unwrap().statuses.clone();
    let before_original = world.unit("victim").unwrap().original_definition.clone();
    let outcome = damage_world(
        &mut world,
        "victim",
        1,
        Some(&|_| ReplacementDecision::unresolved("synthetic unresolved replacement")),
    );
    assert_eq!(
        outcome.error.as_deref(),
        Some("synthetic unresolved replacement")
    );
    assert_eq!(world.unit("ally").unwrap().morale, 5);
    assert_eq!(world.unit("enemy").unwrap().morale, 5);
    let unit = world.unit("victim").unwrap();
    assert_eq!(unit.definition_id, 999);
    assert_eq!(unit.original_definition, before_original);
    assert_eq!(unit.statuses, before_statuses);
    assert!(!unit.alive && unit.life == 0);
    assert!(!world.has_placement("victim"));
    let exchange_context = {
        let (mut w, _v, _a, _e) = death_world();
        w.unit_mut("enemy").unwrap().attack = 100;
        w.unit_mut("enemy").unwrap().set_stamina(10);
        w
    };
    let mut world = exchange_context;
    let mut rng = Named::new(7);
    let ex = counterattack::resolve(
        &mut world,
        &mut rng,
        "enemy",
        "victim",
        AttackKind::Melee,
        None,
        None,
        DeathResolver::Lifecycle(&|_| {
            ReplacementDecision::unresolved("synthetic unresolved replacement")
        }),
    )
    .unwrap();
    assert_eq!(ex.runtime_error, "synthetic unresolved replacement");
}

#[test]
fn death_lifecycle_events_and_scenario_helpers() {
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().statuses = vec![marker(death_lifecycle::REVIVE, false)];
    let outcome = damage_world(&mut world, "victim", 1, None);
    let lifecycle = outcome.lifecycle.unwrap();
    let names: Vec<&str> = lifecycle
        .events
        .iter()
        .map(|e| e.kind.event_name())
        .collect();
    assert_eq!(
        names,
        vec![
            "death_started",
            "death_morale",
            "death_morale",
            "statuses_cleared",
            "revived"
        ]
    );
    assert!(lifecycle.events.iter().any(|event| matches!(
        event.kind,
        LifecycleEventKind::DeathMorale {
            target: _,
            delta: -1,
            applied: true,
            morale: 4
        }
    )));
    // JSON shape for events.
    let json = lifecycle.events[0].to_json();
    assert_eq!(json["event"], "death_started");
    assert_eq!(json["unit"], "victim");

    let mut unit = Combatant::new();
    unit.definition_id = 5;
    unit.tier = 2;
    assert!(death_lifecycle::has_scenario_final_details(&unit));
    unit.definition_id = 0;
    unit.tier = 1;
    assert!(!death_lifecycle::has_scenario_final_details(&unit));
    let details = death_lifecycle::scenario_final_details(&unit, Some(0));
    assert_eq!(details.side, Some(0));
    assert_eq!(details.content_id, "");
    assert_eq!(details.ammo, 0);
}

#[test]
fn genesis_death_replacement_resolver_vectors() {
    let source_definition = |name: &str, life: i64| -> Value {
        json!({
            "name": name,
            "tier": 1,
            "life_base": life,
            "stamina_base": 7,
            "morale_base": 9,
            "ammo_base": 3,
            "speed": 2,
            "modifiers": []
        })
    };
    let make_input = |sources: Vec<(i64, Option<Value>)>,
                      compatibility: Option<Value>,
                      override_value: &str,
                      mode: &str| {
        let mut resolver_input = ResolverInput::new("genesis");
        resolver_input.mode = mode.into();
        resolver_input.compatibility_override = override_value.into();
        resolver_input.provider_can_resolve_sources = true;
        resolver_input.compatibility = compatibility.and_then(|value| value.as_object().cloned());
        for (record, value) in sources {
            resolver_input.sources.insert(record, value);
        }
        resolver_input
    };
    let all_sources = || -> Vec<(i64, Option<Value>)> {
        [21, 37, 56, 65]
            .into_iter()
            .map(|source| {
                (
                    source,
                    Some(json!({
                        "content_id": format!("balance_mod:unit/{source}"),
                        "definition": source_definition(&format!("modified-{source}"), 100 + source)
                    })),
                )
            })
            .collect()
    };

    let mut input = make_input(
        all_sources(),
        Some(json!({"identity": "genesis", "source": "pack"})),
        "",
        "strict",
    );
    input.profile = "genesis".into();
    let resolver = GenesisDeathReplacementResolver::new(input);
    assert_eq!(resolver.configuration_error, "");
    let mut victim = Combatant::new();
    victim.instance_id = "victim".into();
    victim.tier = 1;
    victim.life = 0;
    victim.alive = false;
    victim.statuses.push(marker(
        genesis_death_replacement::GENESIS_REPLACEMENT_MARKER,
        false,
    ));
    let decision = resolver.decision_for(&victim);
    assert_eq!(decision.status, "resolved");
    assert_eq!(decision.definition_id, 21);
    let definition = decision.definition.as_ref().unwrap();
    assert_eq!(
        definition.content_id.as_deref(),
        Some("balance_mod:unit/21")
    );
    assert_eq!(definition.life_base, Some(121));
    assert_eq!(genesis_death_replacement::source_record_for_tier(0), -1);

    // Mismatch, native, override.
    let mut mismatch_input = make_input(
        all_sources(),
        Some(json!({"identity": "unspecified"})),
        "",
        "strict",
    );
    mismatch_input.profile = "genesis".into();
    let mismatch = GenesisDeathReplacementResolver::new(mismatch_input);
    assert!(mismatch.configuration_error.contains("Genesis-compatible"));
    let mut native_input = make_input(
        all_sources(),
        Some(json!({"identity": "unspecified"})),
        "",
        "strict",
    );
    native_input.profile = "native".into();
    let native = GenesisDeathReplacementResolver::new(native_input);
    assert_eq!(native.decision_for(&victim).status, "not_applicable");
    let mut override_input = make_input(
        all_sources(),
        Some(json!({"identity": "new_horizons"})),
        "genesis",
        "strict",
    );
    override_input.profile = "genesis".into();
    let overridden = GenesisDeathReplacementResolver::new(override_input);
    let state = overridden.normalized_state();
    assert_eq!(state["compatibility_override"], true);
    assert_eq!(state["compatibility_source"], "load_override");
    let mut tier4 = victim.clone();
    tier4.tier = 4;
    assert_eq!(overridden.decision_for(&tier4).definition_id, 65);

    // Strict and permissive validation.
    let missing_sources: Vec<(i64, Option<Value>)> = [21, 37, 65]
        .into_iter()
        .map(|source| {
            (
                source,
                Some(json!({
                    "content_id": format!("partial:unit/{source}"),
                    "definition": source_definition(&format!("modified-{source}"), 100 + source)
                })),
            )
        })
        .collect();
    let mut missing_input = make_input(
        missing_sources.clone(),
        Some(json!({"identity": "genesis"})),
        "",
        "strict",
    );
    missing_input.profile = "genesis".into();
    let missing = GenesisDeathReplacementResolver::new(missing_input);
    assert!(!missing.configuration_error.is_empty());
    assert!(
        missing
            .diagnostics
            .iter()
            .any(|d| d.details.get("source_record") == Some(&Value::from(56)))
    );
    let malformed_sources: Vec<(i64, Option<Value>)> = all_sources()
        .into_iter()
        .map(|(source, value)| {
            if source == 37 {
                (
                    source,
                    Some(json!({
                        "content_id": "bad:unit/37",
                        "definition": {"name": "bad", "modifiers": ["malformed"]}
                    })),
                )
            } else {
                (source, value)
            }
        })
        .collect();
    let mut malformed_input = make_input(
        malformed_sources,
        Some(json!({"identity": "genesis"})),
        "",
        "strict",
    );
    malformed_input.profile = "genesis".into();
    let malformed = GenesisDeathReplacementResolver::new(malformed_input);
    assert!(!malformed.configuration_error.is_empty());
    assert!(
        malformed
            .diagnostics
            .iter()
            .any(|d| d.details.get("source_record") == Some(&Value::from(37)))
    );
    let mut permissive_input = make_input(
        missing_sources,
        Some(json!({"identity": "genesis"})),
        "",
        "permissive",
    );
    permissive_input.profile = "genesis".into();
    let permissive = GenesisDeathReplacementResolver::new(permissive_input);
    assert_eq!(permissive.configuration_error, "");
    assert!(
        permissive
            .diagnostics
            .iter()
            .any(|d| d.details.get("source_record") == Some(&Value::from(56)))
    );
    assert_eq!(permissive.decision_for(&victim).status, "resolved");
    let mut tier3 = victim.clone();
    tier3.tier = 3;
    let invalid = permissive.decision_for(&tier3);
    assert_eq!(invalid.status, "unresolved");
    assert!(
        invalid
            .error
            .as_deref()
            .unwrap()
            .contains("source record 56")
    );
    let mut tier5 = victim.clone();
    tier5.tier = 5;
    assert_eq!(permissive.decision_for(&tier5).status, "unresolved");

    // Generic lifecycle consumes a resolved replacement decision.
    let (mut world, _victim, _ally, _enemy) = death_world();
    world.unit_mut("victim").unwrap().tier = 1;
    world.unit_mut("victim").unwrap().statuses = vec![marker(
        genesis_death_replacement::GENESIS_REPLACEMENT_MARKER,
        false,
    )];
    let decision = resolver.decision_for(world.unit("victim").unwrap());
    let life = decision
        .definition
        .as_ref()
        .and_then(|definition| definition.life_base)
        .unwrap();
    let outcome = damage_world(&mut world, "victim", 1, Some(&move |_| decision.clone()));
    assert!(outcome.final_alive);
    let unit = world.unit("victim").unwrap();
    assert_eq!(unit.life, life);
    assert_eq!(unit.content_id, "balance_mod:unit/21");
}

#[test]
fn charge_and_activation_integration() {
    assert_eq!(charge::command_entry_charge(Hex(0, 0), Hex(4, 0), false), 0);
    assert_eq!(charge::command_entry_charge(Hex(0, 0), Hex(4, 0), true), 2);
    assert_eq!(charge::command_entry_charge(Hex(0, 0), Hex(1, 0), true), 0);
    assert_eq!(charge::command_entry_charge(Hex(0, 0), Hex(0, 0), true), 0);
    let mut unit = Combatant::new();
    unit.attack = 5;
    unit.modifiers.push(Modifier::make(
        0x25,
        "modifier_0x25",
        Hook::DamageVsTarget,
        0,
        Params::new(),
        "0x25",
        Vec::new(),
    ));
    let context = DamageContext::pipeline_only();
    let decision =
        charge::genesis_charge(&unit, Hex(0, 0), Hex(4, 0), true, Some(&context)).unwrap();
    assert!(decision.applicable && decision.value == 2);

    // Stamina mutation suppression boundary.
    let mut protected = Combatant::new();
    protected.name = "protected".into();
    protected.set_stamina(3);
    protected.stamina_base = 10;
    protected.speed = 3;
    protected.set_movement_remaining(3);
    protected.modifiers.push(Modifier::make(
        0,
        "noop",
        Hook::Stamina,
        0,
        Params::new(),
        "",
        vec![ModifierSemantic::StaminaMutationSuppressed],
    ));
    let trace = stamina::apply_tactical_drain(&mut protected, -2, true).unwrap();
    assert_eq!(protected.stamina(), 3);
    assert!(
        trace
            .steps
            .iter()
            .any(|s| s.source == "stamina.mutation_suppressed")
    );
    assert!(approx(stamina::modifier(&protected).0, 0.7));
    let raw = stamina::apply_tactical_drain(&mut protected, -2, false).unwrap();
    assert_eq!(protected.stamina(), 1);
    assert!(
        raw.steps
            .iter()
            .any(|s| s.source == "tactical stamina mutation")
    );
    let mut raw_unit = Combatant::new();
    raw_unit.name = "raw".into();
    raw_unit.set_stamina(3);
    raw_unit.modifiers.push(Modifier::make(
        18,
        "noop",
        Hook::Stamina,
        0,
        Params::new(),
        "",
        Vec::new(),
    ));
    let _ = stamina::apply_tactical_drain(&mut raw_unit, -2, false).unwrap();
    assert_eq!(raw_unit.stamina(), 1);
    assert!(
        stamina::speed_penalty(&{
            let mut u = Combatant::new();
            u.set_stamina(4);
            u
        }) == -1
    );
    assert!(stamina::is_exhausted(&{
        let mut u = Combatant::new();
        u.set_stamina(0);
        u
    }));
}

#[test]
fn ownership_cloning_and_refusal_atomicity() {
    let mut unit = Combatant::new();
    unit.name = "owner".into();
    unit.instance_id = "owner-1".into();
    unit.set_flag("a");
    unit.add_subtype("s");
    unit.attack = 9;
    unit.life_base = 17;
    unit.life = 11;
    unit.set_stamina(4);
    unit.morale = 12;
    unit.ammo_base = 5;
    unit.set_ammo(2);
    unit.modifiers
        .push(Modifier::new(7, "stat_delta", Hook::StatPassive, 2, "x"));
    unit.statuses
        .push(Status::from_dict(&json!({"id": "s", "modifiers": []})).unwrap());
    let mut clone = unit.clone();
    clone.attack = 99;
    clone.statuses[0].duration = 1;
    assert_eq!(unit.attack, 9);
    assert_eq!(unit.statuses[0].duration, -1);

    let snapshot = unit.definition_snapshot();
    let json = snapshot.to_json();
    let reparsed = Definition::from_json(&json).unwrap();
    assert_eq!(reparsed, snapshot);
    unit.attack = 1;
    unit.name = "changed".into();
    unit.set_flag("b");
    unit.modifiers.clear();
    unit.restore_definition(&snapshot);
    assert_eq!(unit.attack, 9);
    assert_eq!(unit.name, "owner");
    assert!(unit.flags.contains("a") && !unit.flags.contains("b"));
    assert_eq!(unit.modifiers.len(), 1);
    assert_eq!(unit.life, 11);
    assert_eq!(unit.stamina(), 4);

    assert!(status::is_capability(0) && status::is_capability(4) && !status::is_capability(5));
    assert_eq!(status::capability_name(999), "unknown");

    // Invalid damage channel rejects without mutation.
    let before = unit.clone();
    let outcome = damage::apply_received_damage_no_resolver(&mut unit, 1, 9);
    assert_eq!(outcome.unwrap_err(), Error::InvalidRequest);
    assert_eq!(unit, before);

    // Activation is the single live resource owner.
    let mut activation = Activation::new();
    activation.set_stamina(4);
    activation.set_movement_remaining(2);
    let report = activation.effective_speed(5, 1).unwrap();
    assert_eq!(report.value, 5);
    let before_activation = activation.clone();
    assert_eq!(
        activation
            .begin_round(i64::MAX, 1, 10, 0, false)
            .unwrap_err(),
        Error::Overflow
    );
    assert_eq!(activation, before_activation);
}

#[test]
fn aura_upkeep_fatal_transition_is_single() {
    let mut world = TestWorld::new(5, 5);
    let mut owned = Combatant::new();
    owned.name = "owned".into();
    owned.instance_id = "owned".into();
    owned.life = 1;
    owned.life_base = 1;
    owned.set_stamina(1);
    owned.morale = 5;
    owned.speed = 1;
    owned.battle_owned = true;
    let mut persistent = Combatant::new();
    persistent.name = "persistent".into();
    persistent.instance_id = "persistent".into();
    persistent.life = 1;
    persistent.life_base = 1;
    persistent.set_stamina(1);
    persistent.morale = 5;
    persistent.speed = 1;
    let mut ally = Combatant::new();
    ally.name = "ally".into();
    ally.instance_id = "ally".into();
    ally.life = 10;
    ally.life_base = 10;
    ally.set_stamina(1);
    ally.morale = 5;
    ally.speed = 1;
    let mut enemy = Combatant::new();
    enemy.name = "enemy".into();
    enemy.instance_id = "enemy".into();
    enemy.life = 10;
    enemy.life_base = 10;
    enemy.set_stamina(1);
    enemy.morale = 5;
    enemy.speed = 1;
    world.add_unit("owned", owned, offset_to_axial(0, 0), 0);
    world.add_unit("persistent", persistent, offset_to_axial(2, 2), 0);
    world.add_unit("ally", ally, offset_to_axial(1, 2), 0);
    world.add_unit("enemy", enemy, offset_to_axial(4, 4), 1);
    let make_aura = |id: &str, source: &str| {
        let mut aura = Aura {
            id: id.into(),
            name: id.into(),
            scope: Scope::SelfOnly,
            affects: AuraSide::Ally,
            stacking: AuraStacking::Maximum,
            source: source.into(),
            ..Aura::default()
        };
        aura.tick.insert("life".into(), -1);
        aura
    };
    world
        .book
        .push("owned", make_aura("self-drain-owned", "owned"));
    world.book.push(
        "persistent",
        make_aura("self-drain-persistent", "persistent"),
    );
    let book = world.book.clone();
    let first = death_lifecycle::apply_aura_upkeep(
        &mut world,
        "owned",
        &book,
        DeathResolver::Lifecycle(&death_lifecycle::no_replacement),
    )
    .unwrap()
    .unwrap();
    assert!(first.fell);
    assert_eq!(
        first
            .lifecycle
            .as_ref()
            .unwrap()
            .events
            .iter()
            .filter(|e| e.kind.event_name() == "death_started")
            .count(),
        1
    );
    let second = death_lifecycle::apply_aura_upkeep(
        &mut world,
        "persistent",
        &book,
        DeathResolver::Lifecycle(&death_lifecycle::no_replacement),
    )
    .unwrap()
    .unwrap();
    assert!(second.fell);
    assert_eq!(world.unit("ally").unwrap().morale, 4);
    assert!(!world.side_units(0).iter().any(|id| id == "owned"));
    assert!(world.unit("owned").unwrap().discarded);
    assert!(world.side_units(0).iter().any(|id| id == "persistent"));
    assert!(!world.unit("persistent").unwrap().alive);
    assert!(!world.has_placement("persistent"));
    // Later upkeep does not reopen either finalized fatal event.
    let again = death_lifecycle::apply_aura_upkeep(
        &mut world,
        "persistent",
        &book,
        DeathResolver::Lifecycle(&death_lifecycle::no_replacement),
    )
    .unwrap();
    assert!(again.is_none());
    assert_eq!(world.unit("ally").unwrap().morale, 4);
}

#[test]
fn aura_environment_and_standalone_damage_boundaries() {
    // Aura modifiers enter the live environment channel at the right stage.
    let mut world = TestWorld::new(5, 3);
    let mut leader = Combatant::new();
    leader.name = "leader".into();
    leader.life = 10;
    leader.life_base = 10;
    leader.set_stamina(10);
    leader.morale = 10;
    let mut target = Combatant::new();
    target.name = "target".into();
    target.attack = 5;
    target.ranged_attack = 0;
    target.life = 20;
    target.life_base = 20;
    target.set_stamina(10);
    target.morale = 10;
    world.add_unit("leader", leader, Hex(1, 1), 0);
    world.add_unit("target", target, Hex(2, 1), 0);
    let mut aura = Aura {
        id: "attack_aura".into(),
        name: "attack_aura".into(),
        scope: Scope::Adjacent,
        affects: AuraSide::Ally,
        stacking: AuraStacking::Maximum,
        source: "leader".into(),
        power: 3,
        ..Aura::default()
    };
    aura.modifiers.push(Modifier::make(
        5,
        "stat_delta",
        Hook::StatPassive,
        3,
        params(json!({"stat": "attack"})),
        "aura",
        Vec::new(),
    ));
    aura.modifiers.push(Modifier::make(
        6,
        "stat_delta",
        Hook::StatPassive,
        3,
        params(json!({"stat": "ranged_attack"})),
        "aura",
        Vec::new(),
    ));
    world.book.push("leader", aura);
    {
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(&world),
        };
        let target = world.unit("target").unwrap().clone();
        let (melee, _) =
            damage::current_attack(&target, AttackKind::Melee, Some(&context)).unwrap();
        assert_eq!(melee as i64, 8);
        let (ranged, ranged_trace) =
            damage::current_attack(&target, AttackKind::Ranged, Some(&context)).unwrap();
        assert_eq!(ranged as i64, 0);
        assert!(
            !ranged_trace
                .steps
                .iter()
                .any(|step| step.source.contains("aura"))
        );
    }
    world.unit_mut("target").unwrap().ranged_attack = 1;
    {
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(&world),
        };
        let target = world.unit("target").unwrap().clone();
        let (ranged, _) =
            damage::current_attack(&target, AttackKind::Ranged, Some(&context)).unwrap();
        assert_eq!(ranged as i64, 4);
    }

    // Standalone received-damage sink with no resolver and a failing resolver.
    let mut unit = Combatant::new();
    unit.name = "casualty".into();
    unit.life = 2;
    unit.life_base = 5;
    let outcome = damage::apply_received_damage_no_resolver(&mut unit, 5, 0).unwrap();
    assert!(outcome.fatal_event && outcome.final_death && !outcome.final_alive);
    assert!(!unit.alive && unit.life == 0);
    let mut unit = Combatant::new();
    unit.name = "casualty".into();
    unit.life = 2;
    unit.life_base = 5;
    fn failing(
        _unit: &mut Combatant,
    ) -> std::result::Result<ego_core::rules::death_lifecycle::LifecycleOutcome, String> {
        Err("death resolver returned no result".into())
    }
    let outcome = damage::apply_received_damage(&mut unit, 5, 0, Some(failing)).unwrap();
    assert_eq!(
        outcome.error.as_deref(),
        Some("death resolver returned no result")
    );
    assert!(!unit.alive);

    // Definition normalization and aura parsing/serialization.
    let definition = Definition::from_json(&json!({
        "name": "x",
        "life": 5,
        "stamina": 3,
        "flags": ["a"]
    }))
    .unwrap();
    let normalized = definition.normalize(9);
    assert_eq!(normalized.definition_id, Some(9));
    assert_eq!(normalized.life_base, Some(5));
    assert_eq!(normalized.stamina_base, Some(3));
    assert!(normalized.flags.unwrap().contains("a"));
    let aura = Aura::from_dict(
        &json!({
            "id": "aura",
            "scope": "SELF",
            "affects": "ALLY",
            "stacking": "CUMULATIVE",
            "power": 2,
            "tick": {"life": 1},
            "modifiers": [{"handler": "stat_delta", "params": {"stat": "attack"}}]
        }),
        "source-unit",
    )
    .unwrap();
    assert_eq!(aura.source, "source-unit");
    assert_eq!(aura.scope, Scope::SelfOnly);
    assert_eq!(aura.stacking, AuraStacking::Cumulative);
    assert_eq!(aura.modifiers[0].power, 2);
    assert_eq!(aura.modifiers[0].source, "aura");
    let roundtrip = Aura::from_dict(&aura.to_dict(), &aura.source).unwrap();
    assert_eq!(roundtrip, aura);
}

#[test]
fn rollback_provider_clamp() {
    let (mut world, ..) = death_world();
    let unit = world.unit_mut("victim").unwrap();
    let delta = |power| {
        Modifier::from_dict(
            &serde_json::json!({"handler":"stat_delta", "power":power,"params":{"stat":"speed"}}),
            0,
            "",
        )
        .unwrap()
    };
    unit.original_definition = original_snapshot(2, 17);
    unit.original_definition.speed = Some(2);
    unit.original_definition.modifiers = Some(vec![delta(4)]);
    unit.modifiers = vec![delta(20)];
    unit.set_stamina(2);
    unit.set_movement_remaining(12);
    let mut runtime = Status::new();
    runtime.id = "runtime-speed".into();
    runtime.modifiers.push(delta(2));
    unit.statuses = vec![runtime, marker(death_lifecycle::ROLLBACK, false)];
    damage_world(&mut world, "victim", 1, None);
    let unit = world.unit("victim").unwrap();
    assert_eq!(
        (
            unit.speed,
            unit.modifiers[0].power,
            unit.movement_remaining()
        ),
        (2, 4, 6)
    );
    assert!(unit.statuses.is_empty());
}
