use crate::{Choice, Error, MAX_STREAMS, MAX_TEXT, MAX_WEIGHTS, Result, Snapshot};

const MASK31: u32 = 0x7fff_ffff;
const FNV_OFFSET: u32 = 2166136261;
const FNV_PRIME: u32 = 16777619;

/// 32-bit FNV-1a over the UTF-8 bytes of `text`.
pub fn fnv1a(text: &str) -> Result<u32> {
    if text.len() > MAX_TEXT {
        return Err(Error::Limit);
    }
    let mut hash = FNV_OFFSET;
    for byte in text.as_bytes() {
        hash = (hash ^ u32::from(*byte)).wrapping_mul(FNV_PRIME);
    }
    Ok(hash)
}

#[derive(Clone)]
struct NamedStream {
    name: String,
    state: u32,
    calls: i64,
}

/// Named-stream RNG: independent streams seeded by UTF-8 FNV-1a and
/// `seed * 2654435761`, advanced by the masked LCG recurrence.
#[derive(Clone)]
pub struct Named {
    seed: u32,
    streams: Vec<NamedStream>,
}

impl Named {
    pub fn new(seed: i64) -> Self {
        Self {
            seed: seed as u32,
            streams: Vec::new(),
        }
    }

    pub fn roll(&mut self, x: i64, name: &str) -> Result<i64> {
        if name.len() > MAX_TEXT {
            return Err(Error::Limit);
        }
        if x <= 1 {
            return Ok(0);
        }
        let index = match self.streams.iter().position(|stream| stream.name == name) {
            Some(index) => index,
            None => {
                if self.streams.len() >= MAX_STREAMS {
                    return Err(Error::Limit);
                }
                let mixed = ((u64::from(self.seed) * 2_654_435_761) & 0xffff_ffff) as u32;
                let hash = fnv1a(name)?;
                let mut state = (hash ^ mixed) & MASK31;
                if state == 0 {
                    state = 1;
                }
                self.streams.push(NamedStream {
                    name: name.to_string(),
                    state,
                    calls: 0,
                });
                self.streams.len() - 1
            }
        };
        let stream = &mut self.streams[index];
        let calls = stream.calls.checked_add(1).ok_or(Error::Overflow)?;
        let state = ((1_103_515_245u64 * u64::from(stream.state) + 12_345) & 0x7fff_ffff) as u32;
        stream.state = state;
        stream.calls = calls;
        Ok(i64::from(state) % x)
    }

    pub fn streams(&self) -> Vec<(&str, u32, i64)> {
        self.streams
            .iter()
            .map(|stream| (stream.name.as_str(), stream.state, stream.calls))
            .collect()
    }
}

/// Legacy shared-state MSVC CRT RNG with the decimal-extension bounded adapter.
#[derive(Clone)]
pub struct Legacy {
    state: u32,
    calls: i64,
    epoch: String,
}

impl Legacy {
    pub fn new(seed: i64) -> Self {
        Self {
            state: seed as u32,
            calls: 0,
            epoch: "unseeded".to_string(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state,
            calls: self.calls,
            epoch: self.epoch.clone(),
        }
    }

    pub fn restore(&mut self, snap: Snapshot) -> Result<()> {
        if snap.calls < 0 {
            return Err(Error::InvalidSnapshot);
        }
        if snap.epoch.len() > MAX_TEXT {
            return Err(Error::Limit);
        }
        self.state = snap.state;
        self.calls = snap.calls;
        self.epoch = snap.epoch;
        Ok(())
    }

    pub fn seed_with(&mut self, value: i64, epoch: &str) -> Result<()> {
        if epoch.len() > MAX_TEXT {
            return Err(Error::Limit);
        }
        self.state = value as u32;
        if !epoch.is_empty() {
            self.epoch = epoch.to_string();
        }
        Ok(())
    }

    pub fn seed_map_generation(&mut self, seed: i64) -> i64 {
        let effective = if seed == 0 { 111 } else { seed };
        let _ = self.seed_with(effective, "map_generation");
        effective
    }

    pub fn seed_strategic_turn(&mut self, seed: i64, turn: i64) {
        let combined = seed.wrapping_add(turn) & 0xffff_ffff;
        let epoch = format!("strategic_turn/{turn}");
        let _ = self.seed_with(combined, &epoch);
    }

    fn next_local(state: &mut u32, calls: &mut i64) -> Result<i64> {
        *calls = calls.checked_add(1).ok_or(Error::Overflow)?;
        *state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
        Ok(i64::from((*state >> 16) & 0x7fff))
    }

    pub fn next_u15(&mut self) -> Result<i64> {
        let mut state = self.state;
        let mut calls = self.calls;
        let value = Self::next_local(&mut state, &mut calls)?;
        self.state = state;
        self.calls = calls;
        Ok(value)
    }

    pub fn below(&mut self, bound: i64) -> Result<i64> {
        if bound == 0 {
            return Ok(0);
        }
        let mut state = self.state;
        let mut calls = self.calls;
        let mut value = Self::next_local(&mut state, &mut calls)?;
        let mut reduced = bound;
        while reduced > 30_000 {
            reduced /= 10;
            let digit = Self::next_local(&mut state, &mut calls)? % 10;
            value = (value * 10 + digit) & 0xffff_ffff;
        }
        let result = value % bound;
        self.state = state;
        self.calls = calls;
        Ok(result)
    }

    pub fn roll(&mut self, x: i64) -> Result<i64> {
        if x <= 0 {
            return Ok(0);
        }
        self.below(x)
    }

    pub fn weighted(&mut self, weights: &[i64]) -> Result<Choice> {
        if weights.len() > MAX_WEIGHTS {
            return Err(Error::Limit);
        }
        if weights.iter().any(|&weight| weight < 0) {
            return Err(Error::InvalidWeight);
        }
        let mut total: i64 = 0;
        for &weight in weights {
            total = total.checked_add(weight).ok_or(Error::Overflow)?;
        }
        if total == 0 {
            return Err(Error::ZeroTotal);
        }
        let rolled = self.below(total)?;
        let mut cumulative: i64 = 0;
        let mut index = 0usize;
        for (position, &weight) in weights.iter().enumerate() {
            cumulative += weight;
            if cumulative > rolled {
                index = position;
                break;
            }
        }
        Ok(Choice {
            index,
            total,
            rolled,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn fnv1a_vectors_and_limit() {
        assert_eq!(fnv1a("").unwrap(), 2166136261);
        assert_eq!(fnv1a("combat").unwrap(), 484666913);
        assert_eq!(fnv1a("λ").unwrap(), 212506718);
        assert_eq!(fnv1a(&"a".repeat(MAX_TEXT)).unwrap(), 3556830661);
        assert_eq!(fnv1a(&"a".repeat(MAX_TEXT + 1)), Err(Error::Limit));
    }

    #[test]
    fn named_sequence_order_and_streams() {
        let mut rng = Named::new(12345);
        assert_eq!(rng.roll(100, "combat").unwrap(), 49);
        assert_eq!(rng.roll(100, "combat").unwrap(), 22);
        assert_eq!(rng.roll(100, "combat").unwrap(), 19);
        assert_eq!(rng.roll(100, "combat").unwrap(), 28);
        assert_eq!(rng.roll(7, "λ").unwrap(), 0);
        assert_eq!(rng.roll(1000, "combat").unwrap(), 173);
        let streams = rng.streams();
        assert_eq!(streams.len(), 2);
        assert_eq!(streams[0].0, "combat");
        assert_eq!(streams[0].2, 5);
        assert_eq!(streams[1].0, "λ");
        assert_eq!(streams[1].2, 1);
    }

    #[test]
    fn named_short_circuit_and_errors() {
        let mut rng = Named::new(-1);
        assert_eq!(rng.roll(1, "unused").unwrap(), 0);
        assert_eq!(rng.roll(0, "unused").unwrap(), 0);
        assert!(rng.streams().is_empty());
        let long = "a".repeat(MAX_TEXT + 1);
        assert_eq!(rng.roll(10, &long), Err(Error::Limit));
        assert!(rng.streams().is_empty());
    }

    #[test]
    fn named_limit_and_overflow_are_mutation_free() {
        let mut rng = Named::new(7);
        for i in 0..MAX_STREAMS {
            assert!(rng.roll(10, &format!("s{i}")).is_ok());
        }
        assert_eq!(rng.streams().len(), MAX_STREAMS);
        assert_eq!(rng.roll(10, "extra"), Err(Error::Limit));
        assert_eq!(rng.streams().len(), MAX_STREAMS);
        assert_eq!(rng.roll(1, "extra"), Ok(0));

        let mut full = Named::new(9);
        full.roll(10, "x").unwrap();
        full.streams[0].calls = i64::MAX;
        let before = full
            .streams()
            .into_iter()
            .map(|(_, s, c)| (s, c))
            .collect::<Vec<_>>();
        assert_eq!(full.roll(10, "x"), Err(Error::Overflow));
        let after = full
            .streams()
            .into_iter()
            .map(|(_, s, c)| (s, c))
            .collect::<Vec<_>>();
        assert_eq!(before, after);
    }

    #[test]
    fn named_clone_isolation() {
        let mut first = Named::new(42);
        first.roll(100, "a").unwrap();
        let mut second = first.clone();
        assert_eq!(second.streams(), first.streams());
        let next_first = first.roll(100, "a").unwrap();
        let next_second = second.roll(100, "a").unwrap();
        assert_eq!(next_first, next_second);
        first.roll(100, "a").unwrap();
        assert_ne!(first.streams(), second.streams());
    }

    #[test]
    fn legacy_sequence_and_snapshot() {
        let mut rng = Legacy::new(1);
        let values: Vec<i64> = (0..5).map(|_| rng.next_u15().unwrap()).collect();
        assert_eq!(values, vec![41, 18467, 6334, 26500, 19169]);
        let snap = rng.snapshot();
        assert_eq!(snap.state, 3403800452);
        assert_eq!(snap.calls, 5);
        assert_eq!(snap.epoch, "unseeded");
        let mut copy = rng.clone();
        rng.next_u15().unwrap();
        assert_eq!(copy.snapshot().calls, 5);
        let mut restored = Legacy::new(1);
        for _ in 0..5 {
            restored.next_u15().unwrap();
        }
        let expected_next = restored.next_u15().unwrap();
        copy.restore(snap.clone()).unwrap();
        assert_eq!(copy.next_u15().unwrap(), expected_next);
    }

    #[test]
    fn legacy_below_boundaries_and_negative() {
        let cases = [
            (1, 0, 28854610, 1),
            (2, 0, 28854610, 1),
            (7, 6, 28854610, 1),
            (100, 40, 28854610, 1),
            (30000, 440, 28854610, 1),
            (30001, 4403, 3396176589, 2),
            (100000, 4403, 3396176589, 2),
            (-7, 6, 28854610, 1),
        ];
        for (bound, expected, state, calls) in cases {
            let mut rng = Legacy::new(123);
            assert_eq!(rng.below(bound).unwrap(), expected);
            let snap = rng.snapshot();
            assert_eq!(snap.state, state);
            assert_eq!(snap.calls, calls);
        }
        let mut rng = Legacy::new(123);
        assert_eq!(rng.below(0).unwrap(), 0);
        assert_eq!(rng.snapshot().calls, 0);
        assert_eq!(rng.roll(0).unwrap(), 0);
        assert_eq!(rng.roll(-3).unwrap(), 0);
        assert_eq!(rng.snapshot().calls, 0);
        assert_eq!(rng.roll(1).unwrap(), 0);
        assert_eq!(rng.snapshot().calls, 1);
    }

    #[test]
    fn legacy_seeding_epochs() {
        let mut rng = Legacy::new(5);
        assert_eq!(rng.seed_map_generation(0), 111);
        let snap = rng.snapshot();
        assert_eq!(snap.state, 111);
        assert_eq!(snap.epoch, "map_generation");
        assert_eq!(rng.seed_map_generation(-1), -1);
        assert_eq!(rng.snapshot().state, u32::MAX);
        rng.seed_strategic_turn(5, -2);
        let snap = rng.snapshot();
        assert_eq!(snap.state, 3);
        assert_eq!(snap.epoch, "strategic_turn/-2");
        let _ = rng.seed_with(7, "");
        let snap = rng.snapshot();
        assert_eq!(snap.state, 7);
        assert_eq!(snap.epoch, "strategic_turn/-2");
        assert_eq!(
            rng.seed_with(8, &"e".repeat(MAX_TEXT + 1)),
            Err(Error::Limit)
        );
        assert_eq!(rng.snapshot().state, 7);
    }

    #[test]
    fn legacy_restore_and_overflow_errors_are_mutation_free() {
        let mut rng = Legacy::new(77);
        let before = rng.snapshot();
        assert_eq!(
            rng.restore(Snapshot {
                state: 1,
                calls: -1,
                epoch: "bad".to_string(),
            }),
            Err(Error::InvalidSnapshot)
        );
        assert_eq!(
            rng.restore(Snapshot {
                state: 1,
                calls: 0,
                epoch: "e".repeat(MAX_TEXT + 1),
            }),
            Err(Error::Limit)
        );
        assert_eq!(rng.snapshot(), before);

        rng.restore(Snapshot {
            state: 1,
            calls: i64::MAX,
            epoch: "max".to_string(),
        })
        .unwrap();
        let max = rng.snapshot();
        assert_eq!(rng.next_u15(), Err(Error::Overflow));
        assert_eq!(rng.snapshot(), max);
        assert_eq!(rng.below(10), Err(Error::Overflow));
        assert_eq!(rng.snapshot(), max);
        assert_eq!(rng.below(0).unwrap(), 0);
        // A multi-draw below at calls == i64::MAX - 1 must also stay untouched on overflow.
        rng.restore(Snapshot {
            state: 1,
            calls: i64::MAX - 1,
            epoch: "near".to_string(),
        })
        .unwrap();
        let near = rng.snapshot();
        assert_eq!(rng.below(30001), Err(Error::Overflow));
        assert_eq!(rng.snapshot(), near);
    }

    #[test]
    fn weighted_selection_and_errors() {
        let mut rng = Legacy::new(1);
        let choice = rng.weighted(&[10, 20, 30]).unwrap();
        assert_eq!(choice.index, 2);
        assert_eq!(choice.total, 60);
        assert_eq!(choice.rolled, 41);
        assert_eq!(rng.snapshot().calls, 1);

        let before = rng.snapshot();
        assert_eq!(rng.weighted(&[]).unwrap_err(), Error::ZeroTotal);
        assert_eq!(rng.weighted(&[0, 0]).unwrap_err(), Error::ZeroTotal);
        assert_eq!(rng.weighted(&[-1, 2]).unwrap_err(), Error::InvalidWeight);
        assert_eq!(rng.weighted(&[i64::MAX, 1]).unwrap_err(), Error::Overflow);
        let too_many = vec![1; MAX_WEIGHTS + 1];
        assert_eq!(rng.weighted(&too_many).unwrap_err(), Error::Limit);
        assert_eq!(rng.snapshot(), before);
    }

    #[test]
    fn legacy_roll_and_clone_isolation() {
        let mut a = Legacy::new(123);
        let mut b = a.clone();
        assert_eq!(a.roll(7).unwrap(), b.roll(7).unwrap());
        assert_eq!(a.roll(7).unwrap(), b.roll(7).unwrap());
        a.roll(7).unwrap();
        assert_ne!(a.snapshot().calls, b.snapshot().calls);
        assert_ne!(a.snapshot().state, b.snapshot().state);
    }
}
