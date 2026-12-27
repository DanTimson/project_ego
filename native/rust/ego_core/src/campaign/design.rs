//! Normalized strategic, contested and province design validation.
//!
//! This mirrors the produced GDScript guards and their first-failure reason
//! strings; the province opening state is validated through the same contested
//! state validator used by checkpoint readers.

use crate::campaign::checkpoint::{is_integer_between, is_whole_between};
use crate::campaign::roster::{validate_entries, values_only};
use crate::ordered::{OrderedMap, OrderedValue, has_exact_keys};

const MAX_GOLD: i64 = 1_000_000;

pub enum Mode {
    Strategic,
    Contested,
    Province,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrategicDesign {
    content: OrderedValue,
}

impl StrategicDesign {
    pub fn parse(content: OrderedValue) -> Result<Self, &'static str> {
        match strategic_definition_error(&content) {
            Some(error) => Err(error),
            None => Ok(Self { content }),
        }
    }

    pub fn content(&self) -> &OrderedValue {
        &self.content
    }

    pub fn into_content(self) -> OrderedValue {
        self.content
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContestedDesign {
    content: OrderedValue,
}

impl ContestedDesign {
    pub fn parse(content: OrderedValue) -> Result<Self, &'static str> {
        match contested_definition_error(&content) {
            Some(error) => Err(error),
            None => Ok(Self { content }),
        }
    }

    pub fn content(&self) -> &OrderedValue {
        &self.content
    }

    pub fn into_content(self) -> OrderedValue {
        self.content
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProvinceDesign {
    content: OrderedValue,
}

impl ProvinceDesign {
    pub fn parse(content: OrderedValue) -> Result<Self, &'static str> {
        match province_definition_error(&content) {
            Some(error) => Err(error),
            None => Ok(Self { content }),
        }
    }

    pub fn content(&self) -> &OrderedValue {
        &self.content
    }

    pub fn into_content(self) -> OrderedValue {
        self.content
    }
}

fn field<'a>(value: &'a OrderedValue, key: &str) -> Option<&'a OrderedValue> {
    value
        .as_object()?
        .iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, item)| item)
}

fn map_get<'a>(map: &'a OrderedMap<String, OrderedValue>, key: &str) -> Option<&'a OrderedValue> {
    map.iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value)
}

fn map_has(map: &OrderedMap<String, OrderedValue>, key: &str) -> bool {
    map.iter().any(|(candidate, _)| candidate == key)
}

fn same_keys(
    left: &OrderedMap<String, OrderedValue>,
    right: &OrderedMap<String, OrderedValue>,
) -> bool {
    left.len() == right.len() && right.iter().all(|(key, _)| map_has(left, key))
}

fn is_string_in(value: Option<&OrderedValue>, allowed: &[&str]) -> bool {
    value
        .and_then(OrderedValue::as_str)
        .is_some_and(|text| allowed.contains(&text))
}

fn numeric_equals(value: Option<&OrderedValue>, expected: i64) -> bool {
    match value {
        Some(OrderedValue::Int(number)) => *number == expected,
        Some(OrderedValue::Float(number)) => *number == expected as f64,
        _ => false,
    }
}

fn int_field_between(value: &OrderedValue, key: &str, low: i64, high: i64) -> bool {
    field(value, key).is_some_and(|item| is_integer_between(item, low, high))
}

fn whole_field_between(value: &OrderedValue, key: &str, low: i64, high: i64) -> bool {
    field(value, key).is_some_and(|item| is_whole_between(item, low, high))
}

fn object_has_key(value: &OrderedValue, key: &str) -> bool {
    value.as_object().is_some_and(|map| map_has(map, key))
}

fn string_array_contains(items: &[OrderedValue], text: &str) -> bool {
    items.iter().any(|item| item.as_str() == Some(text))
}

pub fn strategic_definition_error(content: &OrderedValue) -> Option<&'static str> {
    let empty = OrderedMap::new();
    let buildings = match field(content, "buildings") {
        None => Some(&empty),
        Some(value) => value.as_object(),
    };
    let recruits = match field(content, "recruits") {
        None => Some(&empty),
        Some(value) => value.as_object(),
    };
    let Some(buildings) = buildings else {
        return Some("Invalid catalogue or default recruit reference.");
    };
    let Some(recruits) = recruits else {
        return Some("Invalid catalogue or default recruit reference.");
    };
    let Some(definitions) = field(content, "definitions").and_then(OrderedValue::as_object) else {
        return Some("Invalid catalogue or default recruit reference.");
    };
    let Some(recruit_def) = field(content, "recruit_def").and_then(OrderedValue::as_str) else {
        return Some("Invalid catalogue or default recruit reference.");
    };
    if !map_has(definitions, recruit_def)
        || (!recruits.is_empty() && !map_has(recruits, recruit_def))
    {
        return Some("Invalid catalogue or default recruit reference.");
    }
    for (id, row) in buildings.iter() {
        let Some(row_map) = row.as_object() else {
            return Some("Invalid building.");
        };
        let valid_building = map_get(row_map, "name").is_some_and(|value| value.as_str().is_some())
            && whole_field_between(row, "cost", 1, MAX_GOLD)
            && map_get(row_map, "requires").is_some_and(|value| value.as_array().is_some())
            && is_string_in(
                map_get(row_map, "effect"),
                &["income", "recovery", "recruit"],
            );
        if !valid_building {
            return Some("Invalid building.");
        }
        let effect = map_get(row_map, "effect").and_then(OrderedValue::as_str);
        if effect == Some("recruit") {
            let value = map_get(row_map, "value").and_then(OrderedValue::as_str);
            let Some(value) = value else {
                return Some("Invalid building recruit reference.");
            };
            let reference = map_get(recruits, value)
                .and_then(OrderedValue::as_object)
                .and_then(|option| map_get(option, "requires"))
                .and_then(OrderedValue::as_str);
            if reference != Some(id.as_str()) {
                return Some("Invalid building recruit reference.");
            }
        } else if !whole_field_between(row, "value", 1, 100) {
            return Some("Invalid building effect.");
        }
        if let Some(requires) = map_get(row_map, "requires").and_then(OrderedValue::as_array) {
            for prerequisite in requires {
                let Some(prerequisite) = prerequisite.as_str() else {
                    return Some("Missing prerequisite.");
                };
                if !map_has(buildings, prerequisite) {
                    return Some("Missing prerequisite.");
                }
            }
        }
    }
    let mut resolved: Vec<String> = Vec::new();
    for _ in 0..buildings.len() {
        for (id, row) in buildings.iter() {
            if !resolved.iter().any(|item| item == id) {
                let satisfied = field(row, "requires")
                    .and_then(OrderedValue::as_array)
                    .is_some_and(|requires| {
                        requires.iter().all(|item| {
                            item.as_str()
                                .is_some_and(|key| resolved.iter().any(|entry| entry == key))
                        })
                    });
                if satisfied {
                    resolved.push(id.clone());
                }
            }
        }
    }
    if resolved.len() != buildings.len() {
        return Some("Cyclic prerequisites.");
    }
    for (recruit_type, option) in recruits.iter() {
        let Some(option) = option.as_object() else {
            return Some("Invalid recruit.");
        };
        let valid_recruit = map_has(definitions, recruit_type)
            && map_get(option, "cost").is_some_and(|value| is_whole_between(value, 1, MAX_GOLD))
            && map_get(option, "requires").is_some_and(|value| value.as_str().is_some());
        if !valid_recruit {
            return Some("Invalid recruit.");
        }
        let requires = map_get(option, "requires")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if !requires.is_empty() {
            let valid_unlock = map_get(buildings, requires).is_some_and(|building| {
                field(building, "effect").and_then(OrderedValue::as_str) == Some("recruit")
                    && field(building, "value").and_then(OrderedValue::as_str)
                        == Some(recruit_type.as_str())
            });
            if !valid_unlock {
                return Some("Invalid recruit unlock.");
            }
        }
    }
    None
}

pub fn contested_definition_error(content: &OrderedValue) -> Option<&'static str> {
    if !values_only(content) {
        return Some("Content must contain detached values.");
    }
    for name in ["id", "rules", "player", "objective", "recruit_def"] {
        let valid = field(content, name)
            .and_then(OrderedValue::as_str)
            .is_some_and(|text| !text.is_empty());
        if !valid {
            return Some("Missing content identity/reference.");
        }
    }
    for name in [
        "factions",
        "provinces",
        "definitions",
        "armies",
        "buildings",
        "recruits",
        "policy",
    ] {
        if field(content, name)
            .and_then(OrderedValue::as_object)
            .is_none()
        {
            return Some("Missing content collection.");
        }
    }
    for name in [
        "army_limit",
        "army_cap",
        "garrison_cap",
        "round_limit",
        "recovery_cost",
        "recovery_life",
    ] {
        if !int_field_between(content, name, 1, 100) {
            return Some("Invalid authored limit or service.");
        }
    }
    let factions = field(content, "factions").and_then(OrderedValue::as_object)?;
    let provinces = field(content, "provinces").and_then(OrderedValue::as_object)?;
    let player = field(content, "player").and_then(OrderedValue::as_str)?;
    let objective = field(content, "objective").and_then(OrderedValue::as_str)?;
    let seed_ok = int_field_between(content, "seed", 0, 1_000_000);
    if !seed_ok
        || factions.len() < 2
        || !map_has(factions, player)
        || !map_has(provinces, objective)
    {
        return Some("Invalid factions, objective or seed.");
    }
    if strategic_definition_error(content).is_some() {
        return Some("Invalid construction/recruit catalogue.");
    }
    let deployment = field(content, "deployment").and_then(OrderedValue::as_array);
    let Some(deployment) = deployment else {
        return Some("Missing tactical layout or opening troops.");
    };
    if deployment.len() != 2
        || field(content, "battlefield")
            .and_then(OrderedValue::as_object)
            .is_none()
        || field(content, "units")
            .and_then(OrderedValue::as_array)
            .is_none()
    {
        return Some("Missing tactical layout or opening troops.");
    }
    let battlefield = field(content, "battlefield")?;
    let width_ok = has_exact_keys(battlefield, &["width", "height"])
        && int_field_between(battlefield, "width", 2, 30)
        && int_field_between(battlefield, "height", 1, 30);
    if !width_ok {
        return Some("Invalid battlefield size.");
    }
    let width = field(battlefield, "width").and_then(OrderedValue::as_i64)?;
    let height = field(battlefield, "height").and_then(OrderedValue::as_i64)?;
    let army_cap = field(content, "army_cap").and_then(OrderedValue::as_i64)?;
    let garrison_cap = field(content, "garrison_cap").and_then(OrderedValue::as_i64)?;
    let mut cells: Vec<OrderedValue> = Vec::new();
    for side in deployment {
        let Some(side_cells) = side.as_array() else {
            return Some("Legal army plus garrison cannot deploy completely.");
        };
        if (side_cells.len() as i64) < army_cap + garrison_cap {
            return Some("Legal army plus garrison cannot deploy completely.");
        }
        for cell in side_cells {
            let Some(pair) = cell.as_array() else {
                return Some("Invalid or overlapping deployment.");
            };
            if pair.len() != 2
                || cells.iter().any(|existing| existing == cell)
                || !is_integer_between(&pair[0], 0, width - 1)
                || !is_integer_between(&pair[1], 0, height - 1)
            {
                return Some("Invalid or overlapping deployment.");
            }
            cells.push(cell.clone());
        }
    }
    let mut homes: Vec<&str> = Vec::new();
    for (id, faction) in factions.iter() {
        let valid = !id.is_empty()
            && faction.get("name").and_then(OrderedValue::as_str).is_some()
            && field(faction, "home")
                .and_then(OrderedValue::as_str)
                .is_some();
        if !valid {
            return Some("Invalid faction/Home.");
        }
        let Some(home) = field(faction, "home").and_then(OrderedValue::as_str) else {
            return Some("Invalid faction/Home.");
        };
        if !map_has(provinces, home)
            || homes.contains(&home)
            || !int_field_between(faction, "gold", 0, 1_000_000)
        {
            return Some("Invalid faction/Home.");
        }
        homes.push(home);
        let home_owned = map_get(provinces, home)
            .and_then(OrderedValue::as_object)
            .and_then(|province| map_get(province, "owner"))
            .and_then(OrderedValue::as_str)
            == Some(id.as_str());
        if !home_owned {
            return Some("Opening Home must belong to its faction.");
        }
    }
    let rival_objective = map_get(provinces, objective).is_some_and(|province| {
        province.as_object().is_some()
            && field(province, "owner")
                .and_then(OrderedValue::as_str)
                .is_some_and(|owner| owner.is_empty() || owner == player)
    });
    if rival_objective {
        return Some("Objective must open under a rival.");
    }
    for (id, province) in provinces.iter() {
        let valid = !id.is_empty()
            && province.as_object().is_some()
            && field(province, "name")
                .and_then(OrderedValue::as_str)
                .is_some()
            && field(province, "owner")
                .and_then(OrderedValue::as_str)
                .is_some()
            && {
                let owner = field(province, "owner").and_then(OrderedValue::as_str);
                match owner {
                    Some(owner) if !owner.is_empty() => map_has(factions, owner),
                    Some(_) => true,
                    None => false,
                }
            }
            && field(province, "links")
                .and_then(OrderedValue::as_array)
                .is_some()
            && int_field_between(province, "income", 0, 1000)
            && field(province, "point")
                .and_then(OrderedValue::as_array)
                .is_some_and(|point| point.len() == 2);
        if !valid {
            return Some("Invalid province.");
        }
        let point = field(province, "point").and_then(OrderedValue::as_array)?;
        for coordinate in point {
            let in_range = match coordinate {
                OrderedValue::Int(value) => (0..=1).contains(value),
                OrderedValue::Float(value) => (0.0..=1.0).contains(value),
                _ => false,
            };
            if !in_range {
                return Some("Invalid map point.");
            }
        }
        let links = field(province, "links").and_then(OrderedValue::as_array)?;
        let mut seen: Vec<&str> = Vec::new();
        for link in links {
            let Some(link) = link.as_str() else {
                return Some("Graph links must be distinct and reciprocal.");
            };
            let reciprocal = map_get(provinces, link).is_some_and(|other| {
                other.as_object().is_some()
                    && field(other, "links")
                        .and_then(OrderedValue::as_array)
                        .is_some_and(|other_links| string_array_contains(other_links, id))
            });
            if link == id || seen.contains(&link) || !reciprocal {
                return Some("Graph links must be distinct and reciprocal.");
            }
            seen.push(link);
        }
    }
    if let Some((first, _)) = provinces.iter().next() {
        let mut reached: Vec<String> = vec![first.clone()];
        for _ in 0..provinces.len() {
            for id in reached.clone() {
                let links = map_get(provinces, &id)
                    .and_then(|province| field(province, "links"))
                    .and_then(OrderedValue::as_array)
                    .unwrap_or(&[]);
                for link in links {
                    if let Some(link) = link.as_str()
                        && !reached.iter().any(|entry| entry == link)
                    {
                        reached.push(link.to_string());
                    }
                }
            }
        }
        if reached.len() != provinces.len() {
            return Some("Disconnected graph.");
        }
    }
    let armies = field(content, "armies").and_then(OrderedValue::as_object)?;
    for (id, army) in armies.iter() {
        if id.starts_with("formed-") || id.is_empty() {
            return Some("Reserved or empty army ID.");
        }
        let valid = has_exact_keys(army, &["faction", "province", "moves"])
            && field(army, "faction")
                .and_then(OrderedValue::as_str)
                .is_some_and(|faction| map_has(factions, faction))
            && field(army, "province")
                .and_then(OrderedValue::as_str)
                .is_some_and(|province| map_has(provinces, province))
            && int_field_between(army, "moves", 0, 1);
        if !valid {
            return Some("Invalid opening army.");
        }
    }
    let definitions = field(content, "definitions").and_then(OrderedValue::as_object)?;
    for definition in definitions.values() {
        if definition.as_object().is_none() {
            return Some("Invalid definition.");
        }
    }
    let units = field(content, "units").and_then(OrderedValue::as_array)?;
    let mut ids: Vec<String> = Vec::new();
    let mut entries: Vec<OrderedValue> = Vec::new();
    for unit in units {
        let valid = has_exact_keys(unit, &["id", "def", "faction", "army", "province"])
            && field(unit, "id")
                .and_then(OrderedValue::as_str)
                .is_some_and(|id| !id.is_empty() && !id.starts_with("recruited-"))
            && {
                let id = field(unit, "id").and_then(OrderedValue::as_str);
                id.is_some_and(|id| !ids.iter().any(|existing| existing == id))
            }
            && field(unit, "def")
                .and_then(OrderedValue::as_str)
                .is_some_and(|def| map_has(definitions, def))
            && field(unit, "army")
                .and_then(OrderedValue::as_str)
                .is_some_and(|army| army.is_empty() || map_has(armies, army))
            && field(unit, "province")
                .and_then(OrderedValue::as_str)
                .is_some_and(|province| map_has(provinces, province))
            && field(unit, "faction")
                .and_then(OrderedValue::as_str)
                .is_some_and(|faction| faction.is_empty() || map_has(factions, faction));
        if !valid {
            return Some("Invalid/duplicate opening unit identity.");
        }
        let id = field(unit, "id").and_then(OrderedValue::as_str)?;
        let def = field(unit, "def").and_then(OrderedValue::as_str)?;
        ids.push(id.to_string());
        let definition = map_get(definitions, def)?;
        let life = field(definition, "life")
            .cloned()
            .unwrap_or(OrderedValue::Int(0));
        entries.push(OrderedValue::object([
            ("id", OrderedValue::String(id.to_string())),
            ("def", OrderedValue::String(def.to_string())),
            ("life", life),
            ("definition", definition.clone()),
        ]));
    }
    let rules = field(content, "rules").and_then(OrderedValue::as_str)?;
    if validate_entries(&OrderedValue::Array(entries), rules).is_err() {
        return Some("Invalid troop definitions.");
    }
    for def_type in definitions.keys() {
        let definition = map_get(definitions, def_type)?;
        let life = field(definition, "life")
            .cloned()
            .unwrap_or(OrderedValue::Int(0));
        let entry = OrderedValue::object([
            ("id", OrderedValue::String("validation".to_string())),
            ("def", OrderedValue::String(def_type.clone())),
            ("life", life),
            ("definition", definition.clone()),
        ]);
        if validate_entries(&OrderedValue::Array(vec![entry]), rules).is_err() {
            return Some("Invalid definition.");
        }
    }
    let policy = field(content, "policy").and_then(OrderedValue::as_object)?;
    if !map_get(policy, "commands").is_some_and(|value| is_integer_between(value, 1, 64)) {
        return Some("Invalid policy command bound.");
    }
    for key in ["enemy", "neutral", "objective", "advance", "hold"] {
        if !map_get(policy, key).is_some_and(|value| is_integer_between(value, 0, 1000)) {
            return Some("Invalid policy weight.");
        }
    }
    None
}

fn money_ok(value: &OrderedValue) -> bool {
    value.as_object().is_some()
        && whole_field_between(value, "gold", 0, MAX_GOLD)
        && whole_field_between(value, "crystals", 0, MAX_GOLD)
}

pub fn province_definition_error(content: &OrderedValue) -> Option<&'static str> {
    if let Some(error) = contested_definition_error(content) {
        return Some(error);
    }
    let Some(rules) = field(content, "province_rules") else {
        return Some("Invalid province rules.");
    };
    let Some(rules_map) = rules.as_object() else {
        return Some("Invalid province rules.");
    };
    let valid_rules = int_field_between(rules, "explore", 1, 100)
        && int_field_between(rules, "capture_loss", 1, 100)
        && int_field_between(rules, "recovery", 1, 100)
        && int_field_between(rules, "xp", 1, 100)
        && int_field_between(rules, "level_attack", 1, 100)
        && field(rules, "levels")
            .and_then(OrderedValue::as_array)
            .is_some_and(|levels| !levels.is_empty())
        && map_get(rules_map, "levels")
            .and_then(OrderedValue::as_array)
            .and_then(|levels| levels.first())
            .is_some_and(|first| numeric_equals(Some(first), 0))
        && field(rules, "stability")
            .and_then(OrderedValue::as_array)
            .is_some_and(|stability| !stability.is_empty())
        && field(rules, "policy")
            .and_then(OrderedValue::as_object)
            .is_some();
    if !valid_rules {
        return Some("Invalid province rules.");
    }
    let levels = field(rules, "levels").and_then(OrderedValue::as_array)?;
    let mut last = -1i64;
    for threshold in levels {
        if !is_integer_between(threshold, last + 1, 1_000_000) {
            return Some("Invalid XP thresholds.");
        }
        last = threshold.as_i64()?;
    }
    let stability = field(rules, "stability").and_then(OrderedValue::as_array)?;
    last = -1;
    for threshold in stability {
        let valid = threshold.as_array().is_some_and(|pair| {
            pair.len() == 2
                && is_integer_between(&pair[0], last + 1, 100)
                && is_integer_between(&pair[1], 0, 100)
        });
        if !valid {
            return Some("Invalid stability thresholds.");
        }
        let pair = threshold.as_array()?;
        last = pair[0].as_i64()?;
    }
    let first_stability = stability.first().and_then(OrderedValue::as_array)?;
    if first_stability.first().and_then(OrderedValue::as_i64) != Some(0) {
        return Some("Stability must cover zero.");
    }
    let policy = field(rules, "policy")?;
    for op in ["site", "explore", "travel", "service"] {
        if !int_field_between(policy, op, 0, 1000) {
            return Some("Invalid province policy.");
        }
    }
    let factions = field(content, "factions").and_then(OrderedValue::as_object)?;
    for faction in factions.values() {
        if !whole_field_between(faction, "crystals", 0, 1_000_000) {
            return Some("Invalid crystal treasury.");
        }
    }
    let provinces = field(content, "provinces").and_then(OrderedValue::as_object)?;
    let definitions = field(content, "definitions").and_then(OrderedValue::as_object)?;
    let garrison_cap = field(content, "garrison_cap").and_then(OrderedValue::as_i64)?;
    for province in provinces.values() {
        let context_ok = field(province, "terrain")
            .and_then(OrderedValue::as_str)
            .is_some()
            && is_string_in(field(province, "tier"), &["capital", "village"])
            && whole_field_between(province, "stability", 0, 100)
            && whole_field_between(province, "crystals", 0, 1000);
        if !context_ok {
            return Some("Invalid province context.");
        }
        for feature in ["resource", "site"] {
            let Some(value) = field(province, feature) else {
                return Some("Invalid discovery definition.");
            };
            let Some(feature_map) = value.as_object() else {
                return Some("Invalid discovery definition.");
            };
            if feature_map.is_empty() {
                continue;
            }
            let discovery_ok = field(value, "name")
                .and_then(OrderedValue::as_str)
                .is_some()
                && int_field_between(value, "threshold", 1, 100);
            if !discovery_ok {
                return Some("Invalid discovery threshold.");
            }
        }
        let resource = field(province, "resource")?;
        let resource_empty = resource.as_object().is_some_and(OrderedMap::is_empty);
        if !resource_empty && !money_ok(resource) {
            return Some("Invalid resource yield.");
        }
        let site = field(province, "site")?;
        let site_empty = site.as_object().is_some_and(OrderedMap::is_empty);
        if !site_empty {
            let guards = field(site, "guards").and_then(OrderedValue::as_array);
            let valid_site = guards.is_some_and(|guards| {
                !guards.is_empty()
                    && (guards.len() as i64) <= garrison_cap
                    && field(site, "reward").is_some_and(money_ok)
            });
            if !valid_site {
                return Some("Invalid site.");
            }
            let guards = field(site, "guards").and_then(OrderedValue::as_array)?;
            for guard in guards {
                let valid = guard
                    .as_str()
                    .is_some_and(|guard| map_has(definitions, guard));
                if !valid {
                    return Some("Unknown site guard.");
                }
            }
        }
        let bad_tribute = (site.as_object().is_some_and(|map| map_has(map, "tribute"))
            && !field(site, "tribute").is_some_and(money_ok))
            || (province
                .as_object()
                .is_some_and(|map| map_has(map, "tribute"))
                && !field(province, "tribute").is_some_and(money_ok));
        if bad_tribute {
            return Some("Invalid tribute.");
        }
    }
    let buildings = field(content, "buildings").and_then(OrderedValue::as_object)?;
    for building in buildings.values() {
        let valid = is_string_in(field(building, "district"), &["capital", "province"])
            && whole_field_between(building, "crystals", 0, MAX_GOLD)
            && whole_field_between(building, "crystal_yield", 0, 100);
        if !valid {
            return Some("Invalid district or facility yield.");
        }
        if object_has_key(building, "terrains") {
            let valid_terrains = field(building, "terrains")
                .and_then(OrderedValue::as_array)
                .is_some_and(|terrains| terrains.iter().all(|terrain| terrain.as_str().is_some()));
            if !valid_terrains {
                return Some("Invalid terrain eligibility.");
            }
        }
    }
    let recruits = field(content, "recruits").and_then(OrderedValue::as_object)?;
    for recruit in recruits.values() {
        let valid = match field(recruit, "crystals") {
            None => true,
            Some(value) => is_whole_between(value, 0, MAX_GOLD),
        };
        if !valid {
            return Some("Invalid recruit price.");
        }
    }
    let heroes = field(content, "heroes").and_then(OrderedValue::as_object);
    let equipment = field(content, "equipment").and_then(OrderedValue::as_object);
    let (Some(heroes), Some(equipment)) = (heroes, equipment) else {
        return Some("Missing hero/equipment catalogue.");
    };
    if heroes.len() < 2 {
        return Some("Missing hero/equipment catalogue.");
    }
    for hero in heroes.values() {
        let valid = hero.as_object().is_some()
            && field(hero, "name").and_then(OrderedValue::as_str).is_some()
            && field(hero, "def")
                .and_then(OrderedValue::as_str)
                .is_some_and(|def| map_has(definitions, def))
            && money_ok(hero);
        if !valid {
            return Some("Invalid hero.");
        }
    }
    let mut identities: Vec<String> = Vec::new();
    for hero in heroes.values() {
        let faction_defs = field(hero, "faction_defs").and_then(OrderedValue::as_object);
        if !faction_defs.is_some_and(|defs| defs.len() == factions.len()) {
            return Some("Missing faction hero definitions.");
        }
        let faction_defs = field(hero, "faction_defs").and_then(OrderedValue::as_object)?;
        for (faction, _) in factions.iter() {
            let identity = map_get(faction_defs, faction)
                .and_then(OrderedValue::as_str)
                .filter(|identity| map_has(definitions, identity));
            let Some(identity) = identity else {
                return Some("Unknown or shared hero definition.");
            };
            if identities.iter().any(|existing| existing == identity) {
                return Some("Unknown or shared hero definition.");
            }
            identities.push(identity.to_string());
        }
    }
    for item in equipment.values() {
        let valid = item.as_object().is_some()
            && field(item, "name").and_then(OrderedValue::as_str).is_some()
            && money_ok(item)
            && is_string_in(field(item, "slot"), &["hand", "body"])
            && is_string_in(field(item, "stat"), &["attack", "defence"])
            && whole_field_between(item, "value", 1, 100);
        if !valid {
            return Some("Invalid equipment.");
        }
    }
    let opening = opening_contested_state(content);
    if let Some(error) = contested_state_error(content, &opening) {
        return Some(error);
    }
    None
}

/// Build the contested opening state exactly as `ContestedCampaign.opening_state`.
pub fn opening_contested_state(definition: &OrderedValue) -> OrderedValue {
    let factions = field(definition, "factions")
        .and_then(OrderedValue::as_object)
        .cloned()
        .unwrap_or_default();
    let provinces = field(definition, "provinces")
        .and_then(OrderedValue::as_object)
        .cloned()
        .unwrap_or_default();
    let armies = field(definition, "armies")
        .and_then(OrderedValue::as_object)
        .cloned()
        .unwrap_or_default();
    let authored_units = field(definition, "units")
        .and_then(OrderedValue::as_array)
        .map(<[OrderedValue]>::to_vec)
        .unwrap_or_default();
    let definitions = field(definition, "definitions")
        .and_then(OrderedValue::as_object)
        .cloned()
        .unwrap_or_default();

    let mut state_factions: OrderedMap<String, OrderedValue> = OrderedMap::new();
    for (id, faction) in factions.iter() {
        let gold = field(faction, "gold")
            .cloned()
            .unwrap_or(OrderedValue::Int(0));
        state_factions.insert(
            id.clone(),
            OrderedValue::object([
                ("gold", gold),
                ("service", OrderedValue::Int(0)),
                ("services", OrderedValue::Array(Vec::new())),
            ]),
        );
    }
    let mut state_provinces: OrderedMap<String, OrderedValue> = OrderedMap::new();
    for (id, province) in provinces.iter() {
        let owner = field(province, "owner")
            .cloned()
            .unwrap_or(OrderedValue::String(String::new()));
        state_provinces.insert(
            id.clone(),
            OrderedValue::object([
                ("owner", owner),
                ("buildings", OrderedValue::Object(OrderedMap::new())),
            ]),
        );
    }
    let mut state_armies: OrderedMap<String, OrderedValue> = OrderedMap::new();
    for (id, army) in armies.iter() {
        let mut unit = army.clone();
        if let Some(map) = unit.as_object_mut() {
            map.insert("formed_round".to_string(), OrderedValue::Int(0));
        }
        state_armies.insert(id.clone(), unit);
    }
    let mut state_units: OrderedMap<String, OrderedValue> = OrderedMap::new();
    for authored in authored_units {
        let mut unit = authored.clone();
        let def = field(&authored, "def")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let life = map_get(&definitions, def)
            .and_then(|definition| field(definition, "life"))
            .cloned()
            .unwrap_or(OrderedValue::Int(0));
        let army_id = field(&authored, "army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let moved = !army_id.is_empty()
            && map_get(&state_armies, army_id)
                .and_then(|army| field(army, "moves"))
                .and_then(OrderedValue::as_i64)
                == Some(0);
        if let Some(map) = unit.as_object_mut() {
            map.insert("life".to_string(), life);
            map.insert("moved".to_string(), OrderedValue::Bool(moved));
        }
        let id = field(&authored, "id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        state_units.insert(id, unit);
    }
    let trace = OrderedValue::Array(Vec::new());
    let casualties = OrderedValue::Object(OrderedMap::new());
    OrderedValue::object([
        ("round", OrderedValue::Int(1)),
        ("completed", OrderedValue::Int(0)),
        ("phase", OrderedValue::String("player".to_string())),
        ("status", OrderedValue::String("active".to_string())),
        ("rival_index", OrderedValue::Int(0)),
        ("rival_commands", OrderedValue::Int(0)),
        ("serial", OrderedValue::Int(0)),
        ("next_army", OrderedValue::Int(1)),
        ("next_unit", OrderedValue::Int(1)),
        ("factions", OrderedValue::Object(state_factions)),
        ("provinces", OrderedValue::Object(state_provinces)),
        ("armies", OrderedValue::Object(state_armies)),
        ("units", OrderedValue::Object(state_units)),
        ("casualties", casualties),
        ("trace", trace),
    ])
}

/// Shared contested state validation (`contested_validation.state_error`).
pub fn contested_state_error(
    definition: &OrderedValue,
    state: &OrderedValue,
) -> Option<&'static str> {
    const STATE_KEYS: [&str; 15] = [
        "round",
        "completed",
        "phase",
        "status",
        "rival_index",
        "rival_commands",
        "serial",
        "next_army",
        "next_unit",
        "factions",
        "provinces",
        "armies",
        "units",
        "casualties",
        "trace",
    ];
    if !has_exact_keys(state, &STATE_KEYS) || !values_only(state) {
        return Some("Malformed strategic state.");
    }
    let round_limit = field(definition, "round_limit").and_then(OrderedValue::as_i64)?;
    let round_ok = field(state, "round")
        .is_some_and(|value| is_integer_between(value, 1, round_limit))
        && field(state, "completed").is_some_and(|value| is_integer_between(value, 0, round_limit));
    let phase_ok = is_string_in(field(state, "phase"), &["player", "complete"]);
    let status_ok = is_string_in(field(state, "status"), &["active", "victory", "defeat"]);
    if !round_ok
        || !phase_ok
        || !status_ok
        || !numeric_equals(field(state, "rival_index"), 0)
        || !numeric_equals(field(state, "rival_commands"), 0)
    {
        return Some("Impossible phase/counters or rival boundary.");
    }
    let round = field(state, "round").and_then(OrderedValue::as_i64)?;
    let completed = field(state, "completed").and_then(OrderedValue::as_i64)?;
    let phase = field(state, "phase").and_then(OrderedValue::as_str)?;
    let status = field(state, "status").and_then(OrderedValue::as_str)?;
    let boundary_ok = if status == "active" {
        phase == "player" && completed == round - 1
    } else {
        phase == "complete"
    };
    if !boundary_ok {
        return Some("Inconsistent round boundary.");
    }
    for key in ["serial", "next_army", "next_unit"] {
        let low = if key == "serial" { 0 } else { 1 };
        if !int_field_between(state, key, low, 1_000_000) {
            return Some("Impossible allocation counter.");
        }
    }
    let Some(factions_state) = field(state, "factions").and_then(OrderedValue::as_object) else {
        return Some("Invalid state collection.");
    };
    let Some(provinces_state) = field(state, "provinces").and_then(OrderedValue::as_object) else {
        return Some("Invalid state collection.");
    };
    for key in ["factions", "provinces", "armies", "units", "casualties"] {
        if field(state, key)
            .and_then(OrderedValue::as_object)
            .is_none()
        {
            return Some("Invalid state collection.");
        }
    }
    let definition_factions = field(definition, "factions").and_then(OrderedValue::as_object)?;
    let definition_provinces = field(definition, "provinces").and_then(OrderedValue::as_object)?;
    if !same_keys(factions_state, definition_factions)
        || !same_keys(provinces_state, definition_provinces)
    {
        return Some("Wrong faction/province identities.");
    }
    let mut maximum_income: i64 = 0;
    for province in definition_provinces.values() {
        maximum_income += field(province, "income")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
    }
    let definition_buildings = field(definition, "buildings").and_then(OrderedValue::as_object)?;
    for building in definition_buildings.values() {
        if field(building, "effect").and_then(OrderedValue::as_str) == Some("income") {
            maximum_income += field(building, "value")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0)
                * definition_factions.len() as i64;
        }
    }
    let next_army = field(state, "next_army").and_then(OrderedValue::as_i64)?;
    let next_unit = field(state, "next_unit").and_then(OrderedValue::as_i64)?;
    for (id, treasury) in factions_state.iter() {
        let initial_gold = map_get(definition_factions, id)
            .and_then(|faction| field(faction, "gold"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let valid = has_exact_keys(treasury, &["gold", "service", "services"])
            && int_field_between(
                treasury,
                "gold",
                0,
                initial_gold + maximum_income * completed,
            )
            && int_field_between(treasury, "service", 0, round)
            && field(treasury, "services")
                .and_then(OrderedValue::as_array)
                .is_some();
        if !valid {
            return Some("Impossible treasury/service budget.");
        }
    }
    for (id, province) in provinces_state.iter() {
        let valid = has_exact_keys(province, &["owner", "buildings"])
            && field(province, "owner")
                .and_then(OrderedValue::as_str)
                .is_some_and(|owner| owner.is_empty() || map_has(definition_factions, owner))
            && field(province, "buildings")
                .and_then(OrderedValue::as_object)
                .is_some();
        if !valid {
            return Some("Invalid control or buildings.");
        }
        let buildings = field(province, "buildings").and_then(OrderedValue::as_object)?;
        let is_home_faction = definition_factions.values().any(|faction| {
            field(faction, "home").and_then(OrderedValue::as_str) == Some(id.as_str())
        });
        let mut turns: Vec<i64> = Vec::new();
        for (building_id, turn) in buildings.iter() {
            let Some(turn_value) = turn.as_i64() else {
                return Some("Invalid building or service turn.");
            };
            if !is_home_faction
                || !map_has(definition_buildings, building_id)
                || !is_integer_between(turn, 1, round)
                || turns.contains(&turn_value)
            {
                return Some("Invalid building or service turn.");
            }
            turns.push(turn_value);
            if let Some(requires) = map_get(definition_buildings, building_id)
                .and_then(|building| field(building, "requires"))
                .and_then(OrderedValue::as_array)
            {
                for required in requires {
                    let Some(required) = required.as_str() else {
                        return Some("Invalid prerequisite chronology.");
                    };
                    let prerequisite_turn =
                        map_get(buildings, required).and_then(OrderedValue::as_i64);
                    if prerequisite_turn.is_none_or(|value| value >= turn_value) {
                        return Some("Invalid prerequisite chronology.");
                    }
                }
            }
        }
    }
    let mut occupied: Vec<String> = Vec::new();
    let mut army_counts: OrderedMap<String, i64> = OrderedMap::new();
    let definition_armies = field(definition, "armies").and_then(OrderedValue::as_object)?;
    let army_limit = field(definition, "army_limit").and_then(OrderedValue::as_i64)?;
    let armies_state = field(state, "armies").and_then(OrderedValue::as_object)?;
    for (id, army) in armies_state.iter() {
        let valid = has_exact_keys(army, &["faction", "province", "moves", "formed_round"])
            && field(army, "faction")
                .and_then(OrderedValue::as_str)
                .is_some_and(|faction| map_has(definition_factions, faction))
            && field(army, "province")
                .and_then(OrderedValue::as_str)
                .is_some_and(|province| {
                    map_get(provinces_state, province)
                        .and_then(|row| field(row, "owner"))
                        .and_then(OrderedValue::as_str)
                        == field(army, "faction").and_then(OrderedValue::as_str)
                })
            && field(army, "province")
                .and_then(OrderedValue::as_str)
                .is_some_and(|province| !occupied.iter().any(|existing| existing == province))
            && int_field_between(army, "moves", 0, 1)
            && int_field_between(army, "formed_round", 0, round)
            && !(field(army, "formed_round").and_then(OrderedValue::as_i64) == Some(round)
                && field(army, "moves").and_then(OrderedValue::as_i64) != Some(0));
        if !valid {
            return Some("Invalid army ownership, position or budget.");
        }
        if let Some(authored) = map_get(definition_armies, id) {
            let changed = field(army, "faction").and_then(OrderedValue::as_str)
                != field(authored, "faction").and_then(OrderedValue::as_str)
                || field(army, "formed_round").and_then(OrderedValue::as_i64) != Some(0);
            if changed {
                return Some("Changed army faction.");
            }
        } else if !crate::campaign::identity::is_allocated_id(id, "formed-", next_army)
            || field(army, "formed_round").and_then(OrderedValue::as_i64) == Some(0)
        {
            return Some("Unknown army identity.");
        }
        let faction = field(army, "faction")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let count = army_counts.get(&faction).copied().unwrap_or(0) + 1;
        army_counts.insert(faction, count);
        if count > army_limit {
            return Some("Too many field armies.");
        }
        if let Some(province) = field(army, "province").and_then(OrderedValue::as_str) {
            occupied.push(province.to_string());
        }
    }
    let mut containers: OrderedMap<String, i64> = OrderedMap::new();
    let units_state = field(state, "units").and_then(OrderedValue::as_object)?;
    let casualties_state = field(state, "casualties").and_then(OrderedValue::as_object)?;
    let authored_units = field(definition, "units").and_then(OrderedValue::as_array)?;
    let definitions = field(definition, "definitions").and_then(OrderedValue::as_object)?;
    let recruits_def = field(definition, "recruits").and_then(OrderedValue::as_object)?;
    let mut recruits: Vec<String> = Vec::new();
    for collection in [units_state, casualties_state] {
        for (id, unit) in collection.iter() {
            let valid = has_exact_keys(
                unit,
                &["id", "def", "faction", "army", "province", "life", "moved"],
            ) && field(unit, "id").and_then(OrderedValue::as_str) == Some(id.as_str())
                && field(unit, "def")
                    .and_then(OrderedValue::as_str)
                    .is_some_and(|def| map_has(definitions, def))
                && field(unit, "faction")
                    .and_then(OrderedValue::as_str)
                    .is_some_and(|faction| {
                        faction.is_empty() || map_has(definition_factions, faction)
                    })
                && field(unit, "moved").is_some_and(|moved| moved.as_bool().is_some())
                && field(unit, "army").and_then(OrderedValue::as_str).is_some()
                && field(unit, "province")
                    .and_then(OrderedValue::as_str)
                    .is_some()
                && field(unit, "def")
                    .and_then(OrderedValue::as_str)
                    .and_then(|def| map_get(definitions, def))
                    .is_some_and(|definition_row| {
                        let max_life = field(definition_row, "life_base")
                            .and_then(OrderedValue::as_i64)
                            .unwrap_or_else(|| {
                                field(definition_row, "life")
                                    .and_then(OrderedValue::as_i64)
                                    .unwrap_or(0)
                            });
                        field(unit, "life")
                            .is_some_and(|life| is_integer_between(life, 0, max_life))
                    });
            if !valid {
                return Some("Invalid unit values.");
            }
            let def = field(unit, "def").and_then(OrderedValue::as_str)?;
            let faction = field(unit, "faction").and_then(OrderedValue::as_str)?;
            let life = field(unit, "life").and_then(OrderedValue::as_i64)?;
            let army = field(unit, "army").and_then(OrderedValue::as_str)?;
            let province = field(unit, "province").and_then(OrderedValue::as_str)?;
            let moved = field(unit, "moved").and_then(OrderedValue::as_bool)?;
            if let Some(opening) = authored_units.iter().find(|authored| {
                field(authored, "id").and_then(OrderedValue::as_str) == Some(id.as_str())
            }) {
                let same_identity = field(opening, "def").and_then(OrderedValue::as_str)
                    == Some(def)
                    && field(opening, "faction").and_then(OrderedValue::as_str) == Some(faction);
                if !same_identity {
                    return Some("Changed opening identity.");
                }
            } else if !crate::campaign::identity::is_allocated_id(id, "recruited-", next_unit)
                || !map_has(recruits_def, def)
            {
                return Some("Unknown recruit identity.");
            } else {
                recruits.push(id.clone());
            }
            if life == 0 {
                let bad_casualty = !casualties_state.iter().any(|(key, _)| key == id)
                    || units_state.iter().any(|(key, _)| key == id)
                    || !army.is_empty()
                    || !province.is_empty();
                if bad_casualty {
                    return Some("Casualty cannot deploy.");
                }
                continue;
            }
            let duplicate_or_control = casualties_state.iter().any(|(key, _)| key == id)
                || !map_has(provinces_state, province)
                || map_get(provinces_state, province)
                    .and_then(|row| field(row, "owner"))
                    .and_then(OrderedValue::as_str)
                    != Some(faction);
            if duplicate_or_control {
                return Some("Duplicate identity or invalid troop control.");
            }
            let mut container = format!("garrison:{province}");
            let mut cap = field(definition, "garrison_cap")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            if !army.is_empty() {
                let belongs = armies_state
                    .iter()
                    .find(|(key, _)| key == army)
                    .map(|(_, value)| value)
                    .is_some_and(|army_row| {
                        field(army_row, "faction").and_then(OrderedValue::as_str) == Some(faction)
                            && field(army_row, "province").and_then(OrderedValue::as_str)
                                == Some(province)
                            && (!moved
                                || field(army_row, "moves").and_then(OrderedValue::as_i64)
                                    == Some(0))
                    });
                if !belongs {
                    return Some("Troop does not belong to exactly one co-located army/garrison.");
                }
                container = army.to_string();
                cap = field(definition, "army_cap")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
            }
            let count = containers.get(&container).copied().unwrap_or(0) + 1;
            containers.insert(container, count);
            if count > cap {
                return Some("Over-capacity roster.");
            }
        }
    }
    for (id, _) in armies_state.iter() {
        if !containers.iter().any(|(key, _)| key == id) {
            return Some("Empty army must disband.");
        }
    }
    for authored in authored_units {
        let id = field(authored, "id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if !units_state.iter().any(|(key, _)| key == id)
            && !casualties_state.iter().any(|(key, _)| key == id)
        {
            return Some("Missing persistent identity.");
        }
    }
    if recruits.len() as i64 != next_unit - 1 {
        return Some("Missing or duplicate recruit allocation.");
    }
    if let Some(error) = services_error(definition, state, maximum_income) {
        return Some(error);
    }
    let home_owner = definition_factions
        .iter()
        .find(|(key, _)| {
            key == field(definition, "player")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
        })
        .and_then(|(_, faction)| field(faction, "home"))
        .and_then(OrderedValue::as_str)
        .and_then(|home| map_get(provinces_state, home))
        .and_then(|province| field(province, "owner"))
        .and_then(OrderedValue::as_str);
    let player = field(definition, "player")
        .and_then(OrderedValue::as_str)
        .unwrap_or("");
    let objective_owner = field(definition, "objective")
        .and_then(OrderedValue::as_str)
        .and_then(|objective| map_get(provinces_state, objective))
        .and_then(|province| field(province, "owner"))
        .and_then(OrderedValue::as_str);
    let mut expected = "active";
    if home_owner != Some(player) {
        expected = "defeat";
    } else if objective_owner == Some(player) {
        expected = "victory";
    } else if completed >= round_limit {
        expected = "defeat";
    }
    let completed_ok = completed == round - 1 || completed == round;
    if status != expected || !completed_ok || (completed == round && completed != round_limit) {
        return Some("Inconsistent terminal state.");
    }
    let some_trace = field(state, "trace").and_then(OrderedValue::as_array);
    if !some_trace.is_some_and(|trace| trace.len() <= 20_000) {
        return Some("Invalid trace.");
    }
    if let Some(trace) = some_trace {
        for line in trace {
            if line.as_str().is_none() {
                return Some("Invalid trace line.");
            }
        }
    }
    None
}

fn services_error(
    definition: &OrderedValue,
    state: &OrderedValue,
    maximum_income: i64,
) -> Option<&'static str> {
    let definition_factions = field(definition, "factions").and_then(OrderedValue::as_object)?;
    let definition_buildings = field(definition, "buildings").and_then(OrderedValue::as_object)?;
    let definition_recruits = field(definition, "recruits").and_then(OrderedValue::as_object)?;
    let factions_state = field(state, "factions").and_then(OrderedValue::as_object)?;
    let provinces_state = field(state, "provinces").and_then(OrderedValue::as_object)?;
    let units_state = field(state, "units").and_then(OrderedValue::as_object)?;
    let casualties_state = field(state, "casualties").and_then(OrderedValue::as_object)?;
    let round = field(state, "round").and_then(OrderedValue::as_i64)?;
    let completed = field(state, "completed").and_then(OrderedValue::as_i64)?;
    let next_unit = field(state, "next_unit").and_then(OrderedValue::as_i64)?;
    let recovery_cost = field(definition, "recovery_cost")
        .and_then(OrderedValue::as_i64)
        .unwrap_or(0);
    let mut recorded_recruits: Vec<String> = Vec::new();
    for (faction, treasury) in factions_state.iter() {
        let home = map_get(definition_factions, faction)
            .and_then(|row| field(row, "home"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let buildings = map_get(provinces_state, home)
            .and_then(|province| field(province, "buildings"))
            .and_then(OrderedValue::as_object);
        let Some(buildings) = buildings else {
            return Some("Invalid control or buildings.");
        };
        let mut built: Vec<String> = Vec::new();
        let mut last = 0i64;
        let mut paid = 0i64;
        let services = field(treasury, "services").and_then(OrderedValue::as_array)?;
        for record in services {
            let valid = has_exact_keys(record, &["round", "op", "id"])
                && field(record, "round")
                    .is_some_and(|value| is_integer_between(value, last + 1, round))
                && field(record, "id").and_then(OrderedValue::as_str).is_some();
            if !valid {
                return Some("Invalid paid service chronology.");
            }
            let record_round = field(record, "round").and_then(OrderedValue::as_i64)?;
            last = record_round;
            let op = field(record, "op")
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            let record_id = field(record, "id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            match op {
                "build" => {
                    let paid_building = map_get(buildings, record_id)
                        .and_then(OrderedValue::as_i64)
                        == Some(record_round)
                        && !built.iter().any(|item| item == record_id);
                    if !paid_building {
                        return Some("Building lacks its paid service.");
                    }
                    built.push(record_id.to_string());
                    paid += map_get(definition_buildings, record_id)
                        .and_then(|row| field(row, "cost"))
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                }
                "recruit" => {
                    let unit = units_state
                        .iter()
                        .find(|(key, _)| key == record_id)
                        .map(|(_, value)| value)
                        .or_else(|| {
                            casualties_state
                                .iter()
                                .find(|(key, _)| key == record_id)
                                .map(|(_, value)| value)
                        });
                    let Some(unit) = unit else {
                        return Some("Invalid paid recruit identity.");
                    };
                    if unit.as_object().is_none_or(OrderedMap::is_empty)
                        || field(unit, "faction").and_then(OrderedValue::as_str) != Some(faction)
                        || !field(unit, "def")
                            .and_then(OrderedValue::as_str)
                            .is_some_and(|def| map_has(definition_recruits, def))
                        || recorded_recruits.iter().any(|item| item == record_id)
                        || !record_id.starts_with("recruited-")
                    {
                        return Some("Invalid paid recruit identity.");
                    }
                    let def = field(unit, "def").and_then(OrderedValue::as_str)?;
                    let recruit = map_get(definition_recruits, def)?;
                    let requires = field(recruit, "requires")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    if !requires.is_empty() {
                        let unlock_turn =
                            map_get(buildings, requires).and_then(OrderedValue::as_i64);
                        if unlock_turn.is_none_or(|turn| turn >= record_round) {
                            return Some("Recruit predates its unlock.");
                        }
                    }
                    recorded_recruits.push(record_id.to_string());
                    paid += field(recruit, "cost")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                }
                "recover" => {
                    if !record_id.is_empty() {
                        return Some("Invalid recovery service.");
                    }
                    paid += recovery_cost;
                }
                _ => return Some("Unknown service."),
            }
        }
        let service = field(treasury, "service").and_then(OrderedValue::as_i64)?;
        let gold = field(treasury, "gold").and_then(OrderedValue::as_i64)?;
        let initial_gold = map_get(definition_factions, faction)
            .and_then(|row| field(row, "gold"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        if last != service
            || built.len() != buildings.len()
            || gold > initial_gold + maximum_income * completed - paid
        {
            return Some("Inconsistent service counter, building ledger or paid treasury.");
        }
    }
    if recorded_recruits.len() as i64 != next_unit - 1 {
        return Some("Recruit lacks a paid service.");
    }
    None
}
