use crate::modifier::{Hook, Modifier};
use crate::trace::Trace;

use super::handlers;

/// Closed handler dispatch. The registry indirection of GDScript resolves to
/// the same 14 named handlers; unknown names are skipped and recorded.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pipeline;

pub static PIPELINE: Pipeline = Pipeline;

#[derive(Clone, Debug, Default)]
pub struct HookContext {
    pub stat: Option<String>,
    pub against: Option<String>,
    pub school: Option<String>,
    pub target_subtypes: Option<Vec<String>>,
    pub known_spells: Option<std::collections::BTreeSet<String>>,
}

impl HookContext {
    pub fn for_stat(stat: &str) -> Self {
        Self {
            stat: Some(stat.to_string()),
            ..Self::default()
        }
    }
}

impl Pipeline {
    /// Modifiers for one hook, sorted by (ability, source, handler). The sort
    /// is for determinism only; hook order carries the mechanics.
    pub fn at<'a>(&self, mods: &'a [Modifier], hook: Hook) -> Vec<&'a Modifier> {
        let mut out: Vec<&Modifier> = mods.iter().filter(|m| m.hook == hook).collect();
        out.sort_by(|a, b| {
            a.ability
                .cmp(&b.ability)
                .then_with(|| a.source.cmp(&b.source))
                .then_with(|| a.handler.cmp(&b.handler))
        });
        out
    }

    /// Returns `(value, trace)`. Unknown handlers are skipped and recorded.
    pub fn resolve(
        &self,
        base: f64,
        mods: &[Modifier],
        hook: Hook,
        ctx: &mut HookContext,
        label: &str,
    ) -> (f64, Trace) {
        let label = if label.is_empty() {
            format!("hook:{}", hook.code())
        } else {
            label.to_string()
        };
        let mut trace = Trace::new(label);
        trace.base = base;
        let mut value = base;
        for modifier in self.at(mods, hook) {
            if !handlers::known(&modifier.handler) {
                trace.step(
                    modifier.describe(),
                    value,
                    value,
                    format!("no handler '{}' — skipped", modifier.handler),
                );
                continue;
            }
            let before = value;
            value = handlers::resolve_value(
                &modifier.handler,
                ctx,
                value,
                &modifier.params,
                modifier.power,
            );
            trace.step(modifier.describe(), before, value, modifier.handler.clone());
        }
        trace.result = value;
        (value, trace)
    }

    pub fn flag(&self, mods: &[Modifier], hook: Hook, ctx: &HookContext) -> bool {
        for modifier in self.at(mods, hook) {
            if !handlers::known(&modifier.handler) {
                continue;
            }
            if handlers::resolve_flag(&modifier.handler, ctx, &modifier.params, modifier.power) {
                return true;
            }
        }
        false
    }
}
