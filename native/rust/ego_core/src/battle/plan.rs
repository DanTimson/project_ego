//! Immutable ordered engine operations for one action command.
//!
//! Mirrors `core/battle/action_execution_plan.gd` and
//! `core/battle/action_recipe_resolver.gd`: an action resolves to a closed,
//! frozen recipe of typed operations executed against battle primitives.

use super::action::Action;

pub const ATTACK_MODE_MELEE: i64 = 0;
pub const RESOURCE_KIND_STAMINA: i64 = 0;
pub const OPERATION_TARGET_SELECTED_ENEMY: i64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackOp {
    pub scale_numerator: i64,
    pub scale_denominator: i64,
}

impl AttackOp {
    pub fn new(scale_numerator: i64, scale_denominator: i64) -> Self {
        assert!(
            scale_denominator > 0,
            "initiating attack scale denominator must be positive"
        );
        Self {
            scale_numerator,
            scale_denominator,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceDeltaOp {
    pub target: i64,
    pub resource: i64,
    pub amount: i64,
}

impl ResourceDeltaOp {
    pub fn new(target: i64, resource: i64, amount: i64) -> Self {
        assert!(amount <= 0, "CX-013 ResourceDeltaOp supports drains only");
        Self {
            target,
            resource,
            amount,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    Attack(AttackOp),
    ResourceDelta(ResourceDeltaOp),
}

impl Operation {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Attack(_) => "AttackOp",
            Self::ResourceDelta(_) => "ResourceDeltaOp",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionExecutionPlan {
    operations: Vec<Operation>,
}

impl ActionExecutionPlan {
    pub fn new(operations: Vec<Operation>) -> Self {
        Self { operations }
    }

    /// Callers cannot reorder or append to the stored sequence.
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub supported: bool,
    pub plan: Vec<Operation>,
    pub reason: String,
}

impl Resolution {
    pub fn unsupported(reason: impl Into<String>) -> Self {
        Self {
            supported: false,
            plan: Vec::new(),
            reason: reason.into(),
        }
    }

    pub fn ok(plan: Vec<Operation>) -> Self {
        Self {
            supported: true,
            plan,
            reason: String::new(),
        }
    }
}

/// Canonical action identity -> fresh immutable typed execution plan, mirroring
/// `core/battle/action_recipe_resolver.gd` and `DeclarativeActionRecipe.compile`.
pub fn resolve(action: &Action) -> Resolution {
    match action.id.as_str() {
        "crushing_blow" => return Resolution::ok(vec![Operation::Attack(AttackOp::new(3, 2))]),
        "shield_bash" => {
            return Resolution::ok(vec![Operation::ResourceDelta(ResourceDeltaOp::new(
                OPERATION_TARGET_SELECTED_ENEMY,
                RESOURCE_KIND_STAMINA,
                -action.magnitude,
            ))]);
        }
        _ => {}
    }
    if !action.declarative_recipe_error.is_empty() {
        return Resolution::unsupported(format!(
            "invalid declarative recipe: {}",
            action.declarative_recipe_error
        ));
    }
    let Some(recipe) = action.declarative_recipe() else {
        return Resolution::unsupported(format!("action {} is known but unsupported", action.id));
    };
    let canonical = action.id.as_str();
    if !canonical.contains(":action/") || canonical.starts_with(':') {
        return Resolution::unsupported(
            "invalid declarative recipe: action identity is not pack-namespaced",
        );
    }
    match compile_recipe(recipe, action.magnitude) {
        Ok(operations) => Resolution::ok(operations),
        Err(error) => Resolution::unsupported(format!("invalid declarative recipe: {error}")),
    }
}

fn recipe_int(value: Option<&serde_json::Value>, key: &str) -> Result<i64, String> {
    match value.and_then(|item| item.get(key)) {
        Some(serde_json::Value::Number(number)) => number
            .as_i64()
            .ok_or_else(|| format!("{key} must be an integer")),
        _ => Err(format!("{key} must be an integer")),
    }
}

fn compile_recipe(
    recipe: &serde_json::Value,
    action_magnitude: i64,
) -> Result<Vec<Operation>, String> {
    let operations = recipe
        .get("operations")
        .and_then(|value| value.as_array())
        .ok_or_else(|| "recipe operations must be a list".to_string())?;
    if operations.is_empty() {
        return Err("invalid empty normalized recipe".to_string());
    }
    let mut plan = Vec::with_capacity(operations.len());
    let mut attack_seen = false;
    for (index, operation) in operations.iter().enumerate() {
        let kind = operation
            .get("kind")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if attack_seen {
            return Err("operation after attack is not permitted".to_string());
        }
        match kind {
            "attack" => {
                if index + 1 != operations.len() {
                    return Err("attack operation must be final".to_string());
                }
                let numerator = recipe_int(Some(operation), "numerator")?;
                let denominator = recipe_int(Some(operation), "denominator")?;
                if numerator <= 0 || denominator <= 0 {
                    return Err(
                        "recipe operation attack scale numerator and denominator must be positive integers"
                            .to_string(),
                    );
                }
                plan.push(Operation::Attack(AttackOp::new(numerator, denominator)));
                attack_seen = true;
            }
            "resource_delta" => {
                let amount_kind = operation
                    .get("amount_kind")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                let amount = match amount_kind {
                    "fixed" => recipe_int(Some(operation), "amount")?,
                    "negative_action_magnitude" => -action_magnitude,
                    _ => return Err("invalid normalized recipe operation".to_string()),
                };
                if amount > 0 {
                    return Err("resolved declarative stamina delta would be positive".to_string());
                }
                if amount_kind == "fixed" && amount > 0 {
                    return Err(
                        "recipe operation resource_delta amount must be non-positive".to_string(),
                    );
                }
                plan.push(Operation::ResourceDelta(ResourceDeltaOp::new(
                    OPERATION_TARGET_SELECTED_ENEMY,
                    RESOURCE_KIND_STAMINA,
                    amount,
                )));
            }
            _ => return Err("invalid normalized recipe operation".to_string()),
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frozen_recipes_resolve() {
        let crushing = Action::from_dict(&json!({"id": "crushing_blow", "name": "x"})).unwrap();
        let resolution = resolve(&crushing);
        assert!(resolution.supported);
        assert_eq!(
            resolution.plan,
            vec![Operation::Attack(AttackOp::new(3, 2))]
        );

        let shield = Action::from_dict(&json!({
            "id": "shield_bash", "name": "x", "magnitude": 4
        }))
        .unwrap();
        let resolution = resolve(&shield);
        assert!(resolution.supported);
        assert_eq!(
            resolution.plan,
            vec![Operation::ResourceDelta(ResourceDeltaOp::new(0, 0, -4))]
        );

        let unknown = Action::from_dict(&json!({"id": "other", "name": "x"})).unwrap();
        let resolution = resolve(&unknown);
        assert!(!resolution.supported);
        assert!(resolution.reason.contains("known but unsupported"));
    }
}
