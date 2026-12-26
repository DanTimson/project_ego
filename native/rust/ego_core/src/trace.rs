use serde_json::{Map, Value};

/// A value that can explain itself. Mirrors `core/trace.gd`: the same steps are
/// the tooltip, the combat log and the differential target.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub label: String,
    pub base: f64,
    pub result: f64,
    pub steps: Vec<TraceStep>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TraceStep {
    pub source: String,
    pub before: f64,
    pub after: f64,
    pub note: String,
}

impl Trace {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// Exact `Trace.step` contract: unchanged steps with no note are omitted.
    pub fn step(
        &mut self,
        source: impl Into<String>,
        before: f64,
        after: f64,
        note: impl Into<String>,
    ) {
        let note = note.into();
        if before != after || !note.is_empty() {
            self.steps.push(TraceStep {
                source: source.into(),
                before,
                after,
                note,
            });
        }
    }

    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("label".into(), Value::String(self.label.clone()));
        out.insert("base".into(), number(self.base));
        out.insert("result".into(), number(self.result));
        out.insert(
            "steps".into(),
            Value::Array(
                self.steps
                    .iter()
                    .map(|step| {
                        let mut item = Map::new();
                        item.insert("source".into(), Value::String(step.source.clone()));
                        item.insert("before".into(), number(step.before));
                        item.insert("after".into(), number(step.after));
                        item.insert("note".into(), Value::String(step.note.clone()));
                        Value::Object(item)
                    })
                    .collect(),
            ),
        );
        Value::Object(out)
    }
}

fn number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= i64::MAX as f64 {
        Value::from(value as i64)
    } else {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}
