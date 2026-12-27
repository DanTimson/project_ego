//! Godot-4.8-compatible compact JSON text for detached campaign/progression
//! values.
//!
//! `JSON.stringify(value)` in the inspected Godot build sorts object keys
//! recursively, uses compact separators, escapes only quote, backslash and the
//! standard short escape characters, and renders numbers in fixed notation.
//! The accepted production calls use both the default float precision and the
//! `full_precision = true` path (content-provider fingerprints).
//!
//! SHA-256 is deliberately not implemented here. Identity boundaries accept an
//! injected `Sha256Provider` or an opaque content fingerprint; production
//! callers compute the digest through the existing Godot facility or a later
//! owner-approved dependency.

use crate::ordered::OrderedValue;

/// Injected SHA-256 implementation returning a fallible lowercase hexadecimal
/// digest. Adapters reject provider and conversion failures before publishing.
pub trait Sha256Provider {
    fn sha256_hex(&self, text: &str) -> Result<String, String>;
}

/// Validate and return a provider digest: exactly 64 lowercase hex digits.
pub fn checked_sha256(provider: &dyn Sha256Provider, text: &str) -> Result<String, String> {
    let digest = provider.sha256_hex(text)?;
    if digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(digest)
    } else {
        Err("invalid SHA-256 provider result".to_string())
    }
}

/// Convenience adapter for test or adapter-provided closures.
pub struct ClosureSha256<F>(pub F);

impl<F: Fn(&str) -> String> Sha256Provider for ClosureSha256<F> {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        Ok((self.0)(text))
    }
}

/// Compact sorted-key JSON text with Godot's default float precision.
pub fn canonical_json(value: &OrderedValue) -> String {
    canonical_json_with(value, false)
}

/// Compact sorted-key JSON text; `full_precision` selects Godot's
/// `JSON.stringify(..., sort_keys = true, full_precision = true)` float path.
pub fn canonical_json_with(value: &OrderedValue, full_precision: bool) -> String {
    let mut out = String::new();
    write_value(value, full_precision, &mut out);
    out
}

/// Godot String length of the serialized text (Unicode scalar values).
pub fn canonical_json_chars(value: &OrderedValue) -> usize {
    canonical_json(value).chars().count()
}

/// Content-provider style `sha256:<hex>` fingerprint over normalized values.
/// Integral finite floats are normalized to integers before serialization,
/// matching `ScenarioContentProvider.canonical_fingerprint`.
pub fn content_fingerprint(
    snapshot: &OrderedValue,
    provider: &dyn Sha256Provider,
) -> Result<String, String> {
    let normalized = normalize_integral_floats(snapshot);
    let text = canonical_json_with(&normalized, true);
    Ok(format!("sha256:{}", checked_sha256(provider, &text)?))
}

fn normalize_integral_floats(value: &OrderedValue) -> OrderedValue {
    match value {
        OrderedValue::Float(number) if number.is_finite() && *number == number.floor() => {
            OrderedValue::Int(*number as i64)
        }
        OrderedValue::Array(items) => {
            OrderedValue::Array(items.iter().map(normalize_integral_floats).collect())
        }
        OrderedValue::Object(map) => OrderedValue::Object(
            map.iter()
                .map(|(key, item)| (key.clone(), normalize_integral_floats(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn write_value(value: &OrderedValue, full_precision: bool, out: &mut String) {
    match value {
        OrderedValue::Null => out.push_str("null"),
        OrderedValue::Bool(true) => out.push_str("true"),
        OrderedValue::Bool(false) => out.push_str("false"),
        OrderedValue::Int(number) => out.push_str(&number.to_string()),
        OrderedValue::Float(number) => {
            out.push_str(&godot_float(*number, full_precision));
        }
        OrderedValue::String(text) => write_string(text, out),
        OrderedValue::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(item, full_precision, out);
            }
            out.push(']');
        }
        OrderedValue::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                if let Some(item) = map.get(*key) {
                    write_value(item, full_precision, out);
                }
            }
            out.push('}');
        }
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn godot_float(number: f64, full_precision: bool) -> String {
    if number.is_nan() {
        return "null".to_string();
    }
    if number.is_infinite() {
        return if number.is_sign_negative() {
            "-1e99999".to_string()
        } else {
            "1e99999".to_string()
        };
    }
    if full_precision {
        godot_full_precision_float(number)
    } else {
        godot_default_float(number)
    }
}

fn godot_default_float(number: f64) -> String {
    let negative = number < 0.0;
    let abs = number.abs();
    if abs == 0.0 {
        return "0.0".to_string();
    }
    let formatted = if abs >= 1.0 {
        // Godot keeps the integer digits and spends 15 total digits before
        // trimming, with at least one fractional digit.
        let integer_text = format!("{:.0}", abs.trunc());
        let digits = integer_text.len() as i32;
        let decimals = std::cmp::max(1, 15 - digits) as usize;
        format!("{abs:.decimals$}")
    } else {
        // Below one, fifteen significant digits follow the leading fractional
        // zeros, capped at 32 fractional digits by Godot's formatter.
        let exponent = scientific_exponent(abs);
        let leading_zeros = (-exponent - 1).max(0);
        let decimals = std::cmp::min(leading_zeros + 15, 32) as usize;
        format!("{abs:.decimals$}")
    };
    let trimmed = trim_fraction(&formatted);
    if negative {
        format!("-{trimmed}")
    } else {
        trimmed
    }
}

fn godot_full_precision_float(number: f64) -> String {
    let negative = number < 0.0;
    let abs = number.abs();
    if abs == 0.0 {
        return "0.0".to_string();
    }
    let scientific = format!("{abs:e}");
    let (mantissa, exponent_text) = scientific
        .split_once('e')
        .unwrap_or((scientific.as_str(), "0"));
    let exponent: i32 = exponent_text.parse().unwrap_or(0);
    let sign = if negative { "-" } else { "" };
    if exponent >= 15 || exponent <= -5 {
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!("{sign}{mantissa}e{exponent_sign}{:02}", exponent.abs());
    }
    let digits: String = mantissa
        .chars()
        .filter(|character| *character != '.')
        .collect();
    let digits_len = digits.len() as i32;
    if exponent >= 0 {
        let integer_len = exponent + 1;
        if integer_len >= digits_len {
            let zeros = "0".repeat((integer_len - digits_len) as usize);
            return format!("{sign}{digits}{zeros}.0");
        }
        let split = integer_len as usize;
        return format!("{sign}{}.{}", &digits[..split], &digits[split..]);
    }
    let zeros = "0".repeat((-exponent - 1) as usize);
    let fraction = format!("{zeros}{digits}");
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        format!("{sign}0.0")
    } else {
        format!("{sign}0.{fraction}")
    }
}

fn scientific_exponent(abs: f64) -> i32 {
    let scientific = format!("{abs:.14e}");
    scientific
        .split_once('e')
        .and_then(|(_, exponent)| exponent.parse().ok())
        .unwrap_or(0)
}

fn trim_fraction(formatted: &str) -> String {
    let Some((integer, fraction)) = formatted.split_once('.') else {
        return format!("{formatted}.0");
    };
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        format!("{integer}.0")
    } else {
        format!("{integer}.{fraction}")
    }
}
