//! Exact Godot-4.8 `hash()` and `RandomNumberGenerator` compatibility for
//! progression selections.
//!
//! Observed on the frozen CX-043 probe runtime:
//! - String hash is 32-bit djb2 over Unicode scalar values.
//! - Int hash is the 64-bit Wang mix truncated to 32 bits.
//! - Float/Array/Dictionary hashes use the observed murmur3-one-32 mix with
//!   the Godot variant seeds (0x07f0_7c65, 0x4516_f40e, 0x176e_7b6d).
//! - `RandomNumberGenerator` is PCG32 with fixed increment
//!   `(1442695040888963407 << 1) | 1` and the standard two-step seeding.

use crate::canonical::canonical_json;
use crate::ordered::{OrderedMap, OrderedValue};

const FLOAT_SEED: u32 = 0x07f0_7c65;
const ARRAY_SEED: u32 = 0x4516_f40e;
const DICTIONARY_SEED: u32 = 0x176e_7b6d;

const PCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const PCG_INCREMENT: u64 = 2_885_390_081_777_926_815;

fn wang64(value: u64) -> u32 {
    let mut mixed = (!value).wrapping_add(value << 18);
    mixed ^= mixed >> 31;
    mixed = mixed.wrapping_mul(21);
    mixed ^= mixed >> 11;
    mixed = mixed.wrapping_add(mixed << 6);
    mixed ^= mixed >> 22;
    mixed as u32
}

fn murmur3_one_32(value: u32, seed: u32) -> u32 {
    let mut block = value.wrapping_mul(0xcc9e_2d51);
    block = block.rotate_left(15);
    block = block.wrapping_mul(0x1b87_3593);
    let mut mixed = seed ^ block;
    mixed = mixed.rotate_left(13);
    mixed.wrapping_mul(5).wrapping_add(0xe654_6b64)
}

fn murmur3_finish(mut hash: u32, length: u32) -> u32 {
    hash ^= length;
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2_ae35);
    hash ^= hash >> 16;
    hash
}

/// Godot `String.hash()`: 32-bit djb2 over Unicode scalar values.
pub fn godot_hash_string(text: &str) -> u32 {
    let mut hash: u32 = 5381;
    for character in text.chars() {
        hash = hash.wrapping_mul(33).wrapping_add(character as u32);
    }
    hash
}

/// Godot `Variant.hash()` over detached values.
pub fn godot_hash(value: &OrderedValue) -> u32 {
    match value {
        OrderedValue::Null => 0,
        OrderedValue::Bool(flag) => u32::from(*flag),
        OrderedValue::Int(number) => wang64(*number as u64),
        OrderedValue::Float(number) => {
            let bits = number.to_bits();
            let low = bits as u32;
            let high = (bits >> 32) as u32;
            murmur3_one_32(high, murmur3_one_32(low, FLOAT_SEED))
        }
        OrderedValue::String(text) => godot_hash_string(text),
        OrderedValue::Array(items) => {
            let mut hash = ARRAY_SEED;
            for item in items {
                hash = murmur3_one_32(godot_hash(item), hash);
            }
            murmur3_finish(hash, 0)
        }
        OrderedValue::Object(map) => {
            let mut hash = DICTIONARY_SEED;
            for (key, item) in map.iter() {
                hash = murmur3_one_32(godot_hash_string(key), hash);
                hash = murmur3_one_32(godot_hash(item), hash);
            }
            murmur3_finish(hash, 0)
        }
    }
}

/// Godot `RandomNumberGenerator` (PCG32) used by progression draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GodotRng {
    state: u64,
}

impl GodotRng {
    /// Set `seed` exactly as GDScript `rng.seed = seed_value` does.
    pub fn new(seed: i64) -> Self {
        let mut state = 0u64;
        state = state
            .wrapping_mul(PCG_MULTIPLIER)
            .wrapping_add(PCG_INCREMENT);
        state = state.wrapping_add(seed as u64);
        state = state
            .wrapping_mul(PCG_MULTIPLIER)
            .wrapping_add(PCG_INCREMENT);
        Self { state }
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn randi(&mut self) -> u32 {
        let old_state = self.state;
        self.state = old_state
            .wrapping_mul(PCG_MULTIPLIER)
            .wrapping_add(PCG_INCREMENT);
        let xorshifted = (((old_state >> 18) ^ old_state) >> 27) as u32;
        let rotation = (old_state >> 59) as u32;
        xorshifted.rotate_right(rotation)
    }

    /// GDScript `randi_range(from, to)`: exact bounded draw matching Godot
    /// 4.8 `RandomPCG::random(int32_t, int32_t)`.
    ///
    /// Observed on the frozen runtime: endpoints truncate to 32 bits, equal
    /// endpoints return without consuming a word, reversed endpoints swap,
    /// the range spans at most `2^32`, and values below `2^32 % range` are
    /// rejected.
    pub fn randi_range(&mut self, from: i64, to: i64) -> i64 {
        let mut low = from as i32;
        let mut high = to as i32;
        if low == high {
            return i64::from(low);
        }
        if low > high {
            std::mem::swap(&mut low, &mut high);
        }
        let range = (i64::from(high) - i64::from(low) + 1) as u64;
        let bias = (1u64 << 32) % range;
        loop {
            let value = u64::from(self.randi());
            if value >= bias {
                return i64::from(low) + (value % range) as i64;
            }
        }
    }
}

/// Stream seed for `unit_advancement.offer`: `hash("unit.offer:%d")`.
pub fn unit_offer_seed(seed_value: i64) -> i64 {
    i64::from(godot_hash_string(&format!("unit.offer:{seed_value}")))
}

/// Stream seed for `unit_advancement.auto_pick`: `hash("unit.auto:%d")`.
pub fn unit_auto_seed(seed_value: i64) -> i64 {
    i64::from(godot_hash_string(&format!("unit.auto:{seed_value}")))
}

fn hash_array(items: Vec<OrderedValue>) -> i64 {
    i64::from(godot_hash(&OrderedValue::Array(items)))
}

/// Queue offer stream: `hash([seed, battle, unit_id, level, "offer"])`.
pub fn queue_offer_seed(seed_value: i64, battle: &str, unit_id: &str, level: i64) -> i64 {
    hash_array(vec![
        OrderedValue::Int(seed_value),
        OrderedValue::String(battle.to_string()),
        OrderedValue::String(unit_id.to_string()),
        OrderedValue::Int(level),
        OrderedValue::String("offer".to_string()),
    ])
}

/// Queue automatic-pick stream: `hash([seed, row_id, "auto"])`.
pub fn queue_auto_seed(seed_value: i64, row_id: &str) -> i64 {
    hash_array(vec![
        OrderedValue::Int(seed_value),
        OrderedValue::String(row_id.to_string()),
        OrderedValue::String("auto".to_string()),
    ])
}

/// Queue medal stream argument: `hash([seed, battle, unit_id, "medals"])`.
pub fn queue_medal_seed(seed_value: i64, battle: &str, unit_id: &str) -> i64 {
    hash_array(vec![
        OrderedValue::Int(seed_value),
        OrderedValue::String(battle.to_string()),
        OrderedValue::String(unit_id.to_string()),
        OrderedValue::String("medals".to_string()),
    ])
}

/// Medal RNG seed:
/// `JSON.stringify(["medals", seed_value, battle, unit_id]).hash()`.
pub fn medal_rng_seed(seed_value: i64, battle: &str, unit_id: &str) -> i64 {
    let text = canonical_json(&OrderedValue::Array(vec![
        OrderedValue::String("medals".to_string()),
        OrderedValue::Int(seed_value),
        OrderedValue::String(battle.to_string()),
        OrderedValue::String(unit_id.to_string()),
    ]));
    i64::from(godot_hash_string(&text))
}

/// Ordered weighted selection matching `unit_advancement._draw`: sum weights,
/// draw `randi_range(0, total - 1)`, then subtract weights in dictionary order.
pub fn weighted_choice(weights: &OrderedMap<String, i64>, rng: &mut GodotRng) -> Option<String> {
    if weights.is_empty() {
        return None;
    }
    let total: i64 = weights.values().copied().sum();
    if total <= 0 {
        return None;
    }
    let mut roll = rng.randi_range(0, total - 1);
    for (key, weight) in weights.iter() {
        roll -= *weight;
        if roll < 0 {
            return Some(key.clone());
        }
    }
    None
}
