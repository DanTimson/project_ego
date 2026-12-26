pub mod auras;
pub mod charge;
pub mod counterattack;
pub mod damage;
pub mod death_lifecycle;
pub mod genesis_death_replacement;
pub mod handlers;
pub mod morale;
pub mod pipeline;
pub mod stamina;
pub mod statuses;
pub mod world;
pub mod wounds;

use crate::Result;
use crate::combatant::Combatant;
use crate::modifier::Modifier;

/// Injected randomness seam. Implementations are the existing `Named` and
/// `Legacy` state machines or test fakes; rules never choose a generator.
pub trait Roller {
    fn roll(&mut self, bound: i64, stream: &str) -> Result<i64>;
}

impl Roller for crate::rng::Named {
    fn roll(&mut self, bound: i64, stream: &str) -> Result<i64> {
        crate::rng::Named::roll(self, bound, stream)
    }
}

impl Roller for crate::rng::Legacy {
    fn roll(&mut self, bound: i64, _stream: &str) -> Result<i64> {
        crate::rng::Legacy::roll(self, bound)
    }
}

/// Battle RNG carrier over the two existing state machines. Rules still only
/// see `Roller`; the composition root chooses the variant.
#[derive(Clone)]
pub enum RngRuntime {
    Named(crate::rng::Named),
    Legacy(crate::rng::Legacy),
    /// Deterministic test seam: every roll returns the maximum result.
    /// Never selected by production construction; only by an explicit injected
    /// roller override at the composition boundary.
    MaxRoll,
}

impl RngRuntime {
    pub fn named(seed: i64) -> Self {
        Self::Named(crate::rng::Named::new(seed))
    }

    pub fn legacy(seed: i64) -> Self {
        Self::Legacy(crate::rng::Legacy::new(seed))
    }

    pub fn max_roll() -> Self {
        Self::MaxRoll
    }

    /// Pre-roll checkpoint used to restore RNG state when a resolving rule
    /// returns an error. Named copies only its stream table; legacy stores its
    /// scalar state and trace length (never the accumulated trace).
    pub fn rollback_checkpoint(&self) -> RngRollback {
        match self {
            Self::Named(named) => RngRollback::Named(named.snapshot()),
            Self::Legacy(legacy) => RngRollback::Legacy(legacy.rollback_checkpoint()),
            Self::MaxRoll => RngRollback::MaxRoll,
        }
    }

    pub fn restore_rollback(&mut self, checkpoint: RngRollback) {
        match (self, checkpoint) {
            (Self::Named(named), RngRollback::Named(snapshot)) => {
                let _ = named.restore(snapshot);
            }
            (Self::Legacy(legacy), RngRollback::Legacy(checkpoint)) => {
                legacy.restore_rollback(checkpoint);
            }
            _ => {}
        }
    }
}

pub enum RngRollback {
    Named(crate::rng::NamedSnapshot),
    Legacy((u32, i64, String, bool, usize)),
    MaxRoll,
}

impl Roller for RngRuntime {
    fn roll(&mut self, bound: i64, stream: &str) -> Result<i64> {
        match self {
            Self::Named(rng) => rng.roll(bound, stream),
            Self::Legacy(rng) => rng.roll(bound),
            Self::MaxRoll => Ok((bound - 1).max(0)),
        }
    }
}

/// Live environment provider (auras). Recomputed on every query by design.
pub trait Environment {
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier>;
}

/// Adapter for a test/closure environment.
pub struct FnEnvironment<F>(pub F);

impl<F> Environment for FnEnvironment<F>
where
    F: Fn(&Combatant) -> Vec<Modifier>,
{
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier> {
        (self.0)(unit)
    }
}

pub struct EmptyEnvironment;

impl Environment for EmptyEnvironment {
    fn modifiers_for(&self, _unit: &Combatant) -> Vec<Modifier> {
        Vec::new()
    }
}
