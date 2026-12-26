use crate::Hex;
use crate::combatant::Combatant;
use crate::modifier::Modifier;
use crate::spatial::Spatial;

use super::Environment;
use super::damage::DamageContext;
use super::pipeline::{PIPELINE, Pipeline};

/// Read-only view required by the derived aura rules.
pub trait AuraWorld {
    fn unit(&self, id: &str) -> Option<&Combatant>;
    fn field(&self) -> &Spatial;
    fn unit_position(&self, id: &str) -> Option<Hex>;
    fn side_of(&self, id: &str) -> Option<i64>;
}

/// Battle surface used by exchanges and the death lifecycle. Implemented by
/// the owned battle in workstream B and by focused rule tests.
pub trait BattleWorld: AuraWorld + Environment {
    fn unit_mut(&mut self, id: &str) -> Option<&mut Combatant>;
    fn occupant_at(&self, at: Hex) -> Option<String>;
    fn remove_occupant(&mut self, at: Hex);
    fn side_ids(&self) -> Vec<i64>;
    fn side_units(&self, side: i64) -> Vec<String>;
    fn remove_from_side(&mut self, side: i64, id: &str);
    fn add_to_side(&mut self, side: i64, id: &str);

    fn pipeline(&self) -> Option<&Pipeline> {
        Some(&PIPELINE)
    }

    fn adjacent_occupants(&self, at: Hex) -> Vec<String> {
        let mut out = Vec::new();
        for neighbour in self.field().neighbours(at) {
            if let Some(id) = self.occupant_at(neighbour) {
                out.push(id);
            }
        }
        out
    }

    fn speed_contribution(&self, unit: &Combatant) -> i64 {
        let context = DamageContext {
            pipeline: self.pipeline(),
            environment: None,
        };
        context.speed_contribution(unit)
    }
}

/// Environment view backed by a world's existing provider method.
pub struct WorldEnvironment<'a, W: ?Sized + Environment>(pub &'a W);

impl<W: Environment + ?Sized> Environment for WorldEnvironment<'_, W> {
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier> {
        self.0.modifiers_for(unit)
    }
}
