//! The random source injected into the simulation: Python's `random` with an explicit seed.

use crate::pyrandom::Random;

/// A deterministic random source, the same numbers as Python's `random` for the same seed.
#[derive(Clone, Debug)]
pub struct Rng {
    inner: Random,
}

impl Rng {
    /// Seeded with an integer, like `random.seed(n)`.
    pub fn seeded(seed: i64) -> Rng {
        Rng {
            inner: Random::new(seed),
        }
    }

    /// Seeded with a string, like `random.Random('<text>')`.
    pub fn from_str_seed(seed: &str) -> Rng {
        Rng {
            inner: Random::from_str_seed(seed),
        }
    }

    /// `random.random()`.
    pub fn float(&mut self) -> f64 {
        self.inner.random()
    }

    /// `random.randint(a, b)`, both ends included.
    pub fn int(&mut self, a: i64, b: i64) -> i64 {
        self.inner.randint(a, b)
    }

    /// `random.uniform(a, b)`.
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        self.inner.uniform(a, b)
    }

    /// `random.randrange(start, stop)`.
    pub fn range(&mut self, start: i64, stop: i64) -> i64 {
        self.inner.randrange(start, stop)
    }

    /// The underlying Python-compatible generator.
    pub fn inner(&mut self) -> &mut Random {
        &mut self.inner
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_numbers_as_python() {
        // Python: random.seed(42); random.randint(1, 100) -> 82, 15, 4
        let mut rng = super::Rng::seeded(42);
        assert_eq!(rng.int(1, 100), 82);
        assert_eq!(rng.int(1, 100), 15);
        assert_eq!(rng.int(1, 100), 4);
    }

    #[test]
    fn same_numbers_for_a_string_seed() {
        let a = super::Rng::from_str_seed("gate").float();
        let b = super::Rng::from_str_seed("gate").float();
        assert_eq!(a, b);
    }
}
