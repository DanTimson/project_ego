use serde_json::{Map, Value};

pub type Params = Map<String, Value>;

/// Closed semantic query vocabulary. The numeric values are the canonical
/// order used by `ModifierSemantic` and serialized restrictions.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModifierSemantic {
    StaminaMutationSuppressed = 0,
    MeleeExchangeSuppressed = 1,
    MoraleUnderflowSuppressed = 2,
}

impl ModifierSemantic {
    pub const ALL: [Self; 3] = [
        Self::StaminaMutationSuppressed,
        Self::MeleeExchangeSuppressed,
        Self::MoraleUnderflowSuppressed,
    ];

    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::StaminaMutationSuppressed => "stamina.mutation_suppressed",
            Self::MeleeExchangeSuppressed => "combat.melee_exchange_suppressed",
            Self::MoraleUnderflowSuppressed => "morale.underflow_suppressed",
        }
    }

    pub fn from_code(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::StaminaMutationSuppressed),
            1 => Some(Self::MeleeExchangeSuppressed),
            2 => Some(Self::MoraleUnderflowSuppressed),
            _ => None,
        }
    }

    pub fn from_name(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "stamina.mutation_suppressed" => Some(Self::StaminaMutationSuppressed),
            "combat.melee_exchange_suppressed" => Some(Self::MeleeExchangeSuppressed),
            "morale.underflow_suppressed" => Some(Self::MoraleUnderflowSuppressed),
            _ => None,
        }
    }

    /// Parse a JSON array of codes or names into canonical sorted unique order.
    pub fn parse(value: &Value) -> Result<Vec<Self>, String> {
        let Value::Array(items) = value else {
            return Err("modifier semantics must be an array".into());
        };
        let mut parsed = Vec::new();
        for raw in items {
            let query = match raw {
                Value::Number(number) => number
                    .as_i64()
                    .and_then(Self::from_code)
                    .ok_or_else(|| "modifier semantic values must be names".to_string())?,
                Value::String(text) => {
                    let normalized = text.trim().to_lowercase();
                    Self::from_name(&normalized)
                        .ok_or_else(|| format!("unknown modifier semantic '{normalized}'"))?
                }
                _ => return Err("modifier semantic values must be names".into()),
            };
            if !parsed.contains(&query) {
                parsed.push(query);
            }
        }
        parsed.sort();
        Ok(parsed)
    }

    pub fn parse_names(value: &Value) -> Result<Vec<Self>, String> {
        let Value::Array(items) = value else {
            return Err("modifier semantics must be an array".into());
        };
        if items.iter().any(|item| !matches!(item, Value::String(_))) {
            return Err("modifier semantic values must be names".into());
        }
        Self::parse(value)
    }

    pub fn names(values: &[Self]) -> Vec<String> {
        let mut parsed = values.to_vec();
        parsed.sort();
        parsed.dedup();
        parsed
            .into_iter()
            .map(|query| query.name().to_string())
            .collect()
    }

    pub fn to_value_list(values: &[Self]) -> Vec<Value> {
        values
            .iter()
            .map(|query| Value::String(query.name().to_string()))
            .collect()
    }
}

/// Resolution order. The numeric code is the hook order and is architectural.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hook {
    StatPassive = 10,
    DamageBase = 20,
    DamageVsTarget = 30,
    Evasion = 40,
    DefenceApply = 50,
    DamageTaken = 60,
    OnHit = 70,
    OnDamaged = 80,
    Counterattack = 90,
    OnKill = 100,
    OnDeath = 110,
    Stamina = 120,
    Morale = 130,
    Ammo = 140,
    StatusResist = 150,
    Aura = 160,
}

impl Hook {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::StatPassive => "STAT_PASSIVE",
            Self::DamageBase => "DAMAGE_BASE",
            Self::DamageVsTarget => "DAMAGE_VS_TARGET",
            Self::Evasion => "EVASION",
            Self::DefenceApply => "DEFENCE_APPLY",
            Self::DamageTaken => "DAMAGE_TAKEN",
            Self::OnHit => "ON_HIT",
            Self::OnDamaged => "ON_DAMAGED",
            Self::Counterattack => "COUNTERATTACK",
            Self::OnKill => "ON_KILL",
            Self::OnDeath => "ON_DEATH",
            Self::Stamina => "STAMINA",
            Self::Morale => "MORALE",
            Self::Ammo => "AMMO",
            Self::StatusResist => "STATUS_RESIST",
            Self::Aura => "AURA",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "STAT_PASSIVE" => Some(Self::StatPassive),
            "DAMAGE_BASE" => Some(Self::DamageBase),
            "DAMAGE_VS_TARGET" => Some(Self::DamageVsTarget),
            "EVASION" => Some(Self::Evasion),
            "DEFENCE_APPLY" => Some(Self::DefenceApply),
            "DAMAGE_TAKEN" => Some(Self::DamageTaken),
            "ON_HIT" => Some(Self::OnHit),
            "ON_DAMAGED" => Some(Self::OnDamaged),
            "COUNTERATTACK" => Some(Self::Counterattack),
            "ON_KILL" => Some(Self::OnKill),
            "ON_DEATH" => Some(Self::OnDeath),
            "STAMINA" => Some(Self::Stamina),
            "MORALE" => Some(Self::Morale),
            "AMMO" => Some(Self::Ammo),
            "STATUS_RESIST" => Some(Self::StatusResist),
            "AURA" => Some(Self::Aura),
            _ => None,
        }
    }

    pub fn from_code(value: i64) -> Option<Self> {
        match value {
            10 => Some(Self::StatPassive),
            20 => Some(Self::DamageBase),
            30 => Some(Self::DamageVsTarget),
            40 => Some(Self::Evasion),
            50 => Some(Self::DefenceApply),
            60 => Some(Self::DamageTaken),
            70 => Some(Self::OnHit),
            80 => Some(Self::OnDamaged),
            90 => Some(Self::Counterattack),
            100 => Some(Self::OnKill),
            110 => Some(Self::OnDeath),
            120 => Some(Self::Stamina),
            130 => Some(Self::Morale),
            140 => Some(Self::Ammo),
            150 => Some(Self::StatusResist),
            160 => Some(Self::Aura),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub ability: i64,
    pub handler: String,
    pub hook: Hook,
    pub power: i64,
    pub params: Params,
    pub source: String,
    pub duration: i64,
    pub semantics: Vec<ModifierSemantic>,
    pub outside_multipliers: bool,
}

impl Default for Modifier {
    fn default() -> Self {
        Self {
            ability: 0,
            handler: String::new(),
            hook: Hook::StatPassive,
            power: 0,
            params: Params::new(),
            source: String::new(),
            duration: -1,
            semantics: Vec::new(),
            outside_multipliers: false,
        }
    }
}

impl Modifier {
    pub fn new(
        ability: i64,
        handler: impl Into<String>,
        hook: Hook,
        power: i64,
        source: impl Into<String>,
    ) -> Self {
        Self {
            ability,
            handler: handler.into(),
            hook,
            power,
            source: source.into(),
            ..Self::default()
        }
    }

    pub fn with_params(mut self, params: Value) -> Self {
        if let Value::Object(map) = params {
            self.params = map;
        }
        self
    }

    pub fn with_semantics(mut self, mut semantics: Vec<ModifierSemantic>) -> Self {
        semantics.sort();
        semantics.dedup();
        self.semantics = semantics;
        self
    }

    pub fn make(
        ability: i64,
        handler: impl Into<String>,
        hook: Hook,
        power: i64,
        params: Params,
        source: impl Into<String>,
        semantics: Vec<ModifierSemantic>,
    ) -> Self {
        Self {
            ability,
            handler: handler.into(),
            hook,
            power,
            params,
            source: source.into(),
            duration: -1,
            semantics: normalize_semantics(semantics),
            outside_multipliers: false,
        }
    }

    pub fn from_dict(
        specification: &Value,
        default_power: i64,
        default_source: &str,
    ) -> Result<Self, String> {
        let Value::Object(map) = specification else {
            return Err("modifier must be an object".into());
        };
        let semantics = match map.get("semantics") {
            Some(value) => ModifierSemantic::parse_names(value)?,
            None => Vec::new(),
        };
        let ability = map.get("ability").map_or(0, |v| gd_int(v, 0));
        let handler = map.get("handler").map_or_else(String::new, gd_string);
        let hook_name = map
            .get("hook")
            .map_or_else(|| "STAT_PASSIVE".to_string(), gd_string);
        let hook = Hook::from_name(&hook_name)
            .ok_or_else(|| format!("unknown modifier hook '{hook_name}'"))?;
        let power = map
            .get("power")
            .map_or(default_power, |v| gd_int(v, default_power));
        let params = match map.get("params") {
            None | Some(Value::Null) => Params::new(),
            Some(Value::Object(params)) => params.clone(),
            Some(_) => return Err("modifier params must be an object".into()),
        };
        let source = map
            .get("source")
            .map_or_else(|| default_source.to_string(), gd_string);
        Ok(Self {
            ability,
            handler,
            hook,
            power,
            params,
            source,
            duration: -1,
            semantics,
            outside_multipliers: false,
        })
    }

    pub fn has_semantic(&self, query: ModifierSemantic) -> bool {
        self.semantics.contains(&query)
    }

    pub fn semantic_names(&self) -> Vec<String> {
        ModifierSemantic::names(&self.semantics)
    }

    pub fn copy(&self) -> Self {
        self.clone()
    }

    pub fn describe(&self) -> String {
        let label = if self.source.is_empty() {
            &self.handler
        } else {
            &self.source
        };
        if self.power == 0 {
            label.clone()
        } else {
            format!("{label} {:+}", self.power)
        }
    }

    /// Shape used by `Status.to_dict()`: duration and outside_multipliers are
    /// deliberately absent, matching the GDScript serializer.
    pub fn to_dict(&self) -> Value {
        let mut out = Map::new();
        out.insert("ability".into(), Value::from(self.ability));
        out.insert("handler".into(), Value::String(self.handler.clone()));
        out.insert("hook".into(), Value::String(self.hook.name().to_string()));
        out.insert("power".into(), Value::from(self.power));
        out.insert("params".into(), Value::Object(self.params.clone()));
        out.insert("source".into(), Value::String(self.source.clone()));
        if !self.semantics.is_empty() {
            out.insert(
                "semantics".into(),
                Value::Array(ModifierSemantic::to_value_list(&self.semantics)),
            );
        }
        Value::Object(out)
    }

    /// Full definition-snapshot shape, preserving duration and outside flag.
    pub fn to_definition_json(&self) -> Value {
        let mut out = self.to_dict();
        if let Value::Object(map) = &mut out {
            map.insert("duration".into(), Value::from(self.duration));
            map.insert(
                "outside_multipliers".into(),
                Value::Bool(self.outside_multipliers),
            );
        }
        out
    }

    pub fn from_definition_json(specification: &Value) -> Result<Self, String> {
        let mut modifier = Self::from_dict(specification, 0, "")?;
        if let Value::Object(map) = specification {
            if let Some(value) = map.get("duration") {
                modifier.duration = gd_int(value, -1);
            }
            if let Some(value) = map.get("outside_multipliers") {
                modifier.outside_multipliers = gd_bool(value, false);
            }
        }
        Ok(modifier)
    }
}

fn normalize_semantics(mut values: Vec<ModifierSemantic>) -> Vec<ModifierSemantic> {
    values.sort();
    values.dedup();
    values
}

pub fn gd_int(value: &Value, default: i64) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|float| float as i64))
            .unwrap_or(default),
        Value::Bool(flag) => i64::from(*flag),
        Value::String(text) => text.parse::<i64>().unwrap_or(default),
        _ => default,
    }
}

pub fn gd_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

pub fn gd_bool(value: &Value, default: bool) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().map_or(default, |float| float != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Null => false,
        _ => default,
    }
}

pub fn params_object(value: &Value) -> Result<Params, String> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        Value::Null => Ok(Params::new()),
        _ => Err("expected an object".into()),
    }
}
