//! Campaign identity, allocation and opaque provenance boundaries.

use crate::ordered::{OrderedMap, OrderedValue};

/// Canonical `<pack>:<kind>/<number>` identity predicate, matching
/// `ContentId.is_canonical` (`^[a-z0-9_]+:[a-z_]+/[0-9]+$`).
pub fn is_canonical_content_id(text: &str) -> bool {
    let Some((pack, rest)) = text.split_once(':') else {
        return false;
    };
    let Some((kind, number)) = rest.split_once('/') else {
        return false;
    };
    !pack.is_empty()
        && pack
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        && !kind.is_empty()
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        && !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// Campaign roster unit definition identity: `campaign:unit/<number>` and a
/// canonical `ContentId`.
pub fn is_campaign_unit_definition(def: &str) -> bool {
    def.starts_with("campaign:unit/") && is_canonical_content_id(def)
}

/// True when `id` is a canonical allocated id with `prefix` and a positive
/// numeric suffix below `next`, matching contested validation `_allocated`.
pub fn is_allocated_id(id: &str, prefix: &str, next: i64) -> bool {
    let Some(suffix) = id.strip_prefix(prefix) else {
        return false;
    };
    if suffix.is_empty() || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if suffix.starts_with('0') {
        return false;
    }
    let Ok(value) = suffix.parse::<i64>() else {
        return false;
    };
    value > 0 && value < next
}

/// Injected opaque content provenance from the content adapter
/// (`ScenarioContentProvider.content_provenance()`). Native code compares and
/// stores it without recomputing or interpreting the fingerprint digest.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentProvenance {
    value: OrderedValue,
}

impl ContentProvenance {
    /// Validate the detached provenance shape. The fingerprint remains opaque:
    /// only non-empty string identity and optional provider metadata strings
    /// are checked.
    pub fn from_value(value: OrderedValue) -> Result<Self, &'static str> {
        let Some(map) = value.as_object() else {
            return Err("invalid content provenance");
        };
        let Some(pack) = map.get(&"pack".to_string()).and_then(OrderedValue::as_str) else {
            return Err("invalid content provenance");
        };
        if pack.is_empty() {
            return Err("invalid content provenance");
        }
        let Some(fingerprint) = map
            .get(&"fingerprint".to_string())
            .and_then(OrderedValue::as_str)
        else {
            return Err("invalid content provenance");
        };
        if fingerprint.is_empty() {
            return Err("invalid content provenance");
        }
        for key in map.keys() {
            match key.as_str() {
                "pack" | "fingerprint" => {}
                "version" | "build" | "error" => {
                    if map
                        .get(key)
                        .and_then(OrderedValue::as_str)
                        .is_none_or(str::is_empty)
                    {
                        return Err("invalid content provenance");
                    }
                }
                _ => return Err("invalid content provenance"),
            }
        }
        Ok(Self { value })
    }

    pub fn pack(&self) -> &str {
        self.field("pack")
    }

    pub fn fingerprint(&self) -> &str {
        self.field("fingerprint")
    }

    pub fn value(&self) -> &OrderedValue {
        &self.value
    }

    pub fn into_value(self) -> OrderedValue {
        self.value
    }

    fn field(&self, key: &str) -> &str {
        self.value
            .get(key)
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
    }
}

impl TryFrom<OrderedValue> for ContentProvenance {
    type Error = &'static str;

    fn try_from(value: OrderedValue) -> Result<Self, Self::Error> {
        Self::from_value(value)
    }
}

/// Verify a roster content provenance carries the campaign pack and matches
/// the supplied opaque fingerprint value.
pub fn roster_provenance_matches(
    provenance: &ContentProvenance,
    expected_fingerprint: &str,
) -> bool {
    provenance.pack() == "campaign" && provenance.fingerprint() == expected_fingerprint
}

/// Convenience accessor for object entries without borrowing a temporary key.
pub fn object_field<'a>(
    map: &'a OrderedMap<String, OrderedValue>,
    key: &str,
) -> Option<&'a OrderedValue> {
    map.iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value)
}
