use crate::types::*;

mod propositions;
mod templates;
mod miner;

pub use propositions::PropositionConstructor;
pub use templates::TemplateChecker;
pub use miner::{SpecMiner, PropertyChecker};

/// A trace of boolean values for an atomic proposition over time
#[derive(Debug, Clone)]
pub struct PropositionTrace {
    /// The proposition being tracked
    pub proposition: AtomicProposition,

    /// Map from time to boolean value (only stores transitions)
    pub values: Vec<(u64, bool)>,
}

impl PropositionTrace {
    pub fn new(proposition: AtomicProposition) -> Self {
        Self {
            proposition,
            values: Vec::new(),
        }
    }

    /// Add a value at a specific time
    pub fn add(&mut self, time: u64, value: bool) {
        // Only store if value changed or this is the first value
        if self.values.is_empty() || self.values.last().unwrap().1 != value {
            self.values.push((time, value));
        }
    }

    /// Get value at or before a specific time
    pub fn get_at(&self, time: u64) -> Option<bool> {
        // Binary search for the right time
        for (t, val) in self.values.iter().rev() {
            if *t <= time {
                return Some(*val);
            }
        }
        None
    }

    /// Get all time points where the proposition is true
    pub fn get_true_times(&self) -> Vec<u64> {
        self.values
            .iter()
            .filter(|(_, val)| *val)
            .map(|(t, _)| *t)
            .collect()
    }

    /// Count number of times proposition transitioned to true
    pub fn count_rises(&self) -> usize {
        self.values
            .windows(2)
            .filter(|w| !w[0].1 && w[1].1)
            .count()
    }
}
