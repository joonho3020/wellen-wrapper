use crate::types::*;
use crate::spec_mining::PropositionTrace;
use crate::WaveformDb;
use anyhow::Result;
use std::collections::HashMap;
use wellen::SignalRef;

/// Constructs atomic propositions from signals in the waveform
pub struct PropositionConstructor {
    /// Hints from the user for domain-specific construction
    hints: UserHints,
}

impl PropositionConstructor {
    pub fn new(hints: UserHints) -> Self {
        Self { hints }
    }

    /// Construct all atomic propositions for signals in the waveform
    pub fn construct_propositions(
        &self,
        waveform: &mut WaveformDb,
        signals: &[SignalInfo],
    ) -> Result<Vec<PropositionTrace>> {
        let mut traces = Vec::new();

        // 1. Basic signal propositions (for 1-bit signals)
        traces.extend(self.construct_basic_propositions(waveform, signals)?);

        // 2. Delta traces (changed/stable)
        traces.extend(self.construct_delta_propositions(waveform, signals)?);

        // 3. State transition propositions (for multi-bit signals)
        traces.extend(self.construct_state_transitions(waveform, signals)?);

        // 4. Domain-specific propositions
        traces.extend(self.construct_domain_specific(waveform)?);

        Ok(traces)
    }

    /// Construct basic propositions from 1-bit signals
    fn construct_basic_propositions(
        &self,
        waveform: &mut WaveformDb,
        signals: &[SignalInfo],
    ) -> Result<Vec<PropositionTrace>> {
        let mut traces = Vec::new();

        for signal in signals {
            // Only process 1-bit signals
            if signal.length != Some(1) {
                continue;
            }

            // Create Signal proposition
            let prop = AtomicProposition::Signal {
                name: signal.name.clone(),
            };
            let trace = self.evaluate_proposition(waveform, &prop, signal.signal_ref)?;
            traces.push(trace);

            // Create Rose proposition
            let rose_prop = AtomicProposition::Rose {
                signal: signal.name.clone(),
            };
            let rose_trace = self.compute_rose(waveform, signal.signal_ref, &rose_prop)?;
            traces.push(rose_trace);

            // Create Fell proposition
            let fell_prop = AtomicProposition::Fell {
                signal: signal.name.clone(),
            };
            let fell_trace = self.compute_fell(waveform, signal.signal_ref, &fell_prop)?;
            traces.push(fell_trace);
        }

        Ok(traces)
    }

    /// Construct delta (changed/stable) propositions
    fn construct_delta_propositions(
        &self,
        waveform: &mut WaveformDb,
        signals: &[SignalInfo],
    ) -> Result<Vec<PropositionTrace>> {
        let mut traces = Vec::new();

        for signal in signals {
            // Changed proposition
            let changed_prop = AtomicProposition::Changed {
                signal: signal.name.clone(),
            };
            let changed_trace = self.compute_changed(waveform, signal.signal_ref, &changed_prop)?;
            traces.push(changed_trace);

            // Stable proposition
            let stable_prop = AtomicProposition::Stable {
                signal: signal.name.clone(),
            };
            let stable_trace = self.compute_stable(waveform, signal.signal_ref, &stable_prop)?;
            traces.push(stable_trace);
        }

        Ok(traces)
    }

    /// Construct state transition propositions for multi-bit signals
    fn construct_state_transitions(
        &self,
        waveform: &mut WaveformDb,
        signals: &[SignalInfo],
    ) -> Result<Vec<PropositionTrace>> {
        let mut traces = Vec::new();

        for signal in signals {
            // Only process multi-bit signals (likely state registers)
            // Limit to reasonable width (e.g., <= 5 bits as in the paper)
            if signal.length.unwrap_or(0) <= 1 || signal.length.unwrap_or(0) > 5 {
                continue;
            }

            // Get all unique values this signal takes
            let unique_values = self.get_unique_values(waveform, signal.signal_ref)?;

            // Create state transition propositions for common transitions
            for (from, to) in self.find_common_transitions(waveform, signal.signal_ref, &unique_values)? {
                let prop = AtomicProposition::StateTransition {
                    signal: signal.name.clone(),
                    from,
                    to,
                };
                let trace = self.compute_state_transition(waveform, signal.signal_ref, from, to, &prop)?;
                traces.push(trace);
            }

            // Create "transition to" propositions for each state (useful for reset behavior)
            for value in &unique_values {
                let prop = AtomicProposition::TransitionTo {
                    signal: signal.name.clone(),
                    to: *value,
                };
                let trace = self.compute_transition_to(waveform, signal.signal_ref, *value, &prop)?;
                traces.push(trace);
            }
        }

        Ok(traces)
    }

    /// Construct domain-specific propositions based on hints
    fn construct_domain_specific(&self, waveform: &mut WaveformDb) -> Result<Vec<PropositionTrace>> {
        let mut traces = Vec::new();

        // Ready-Valid interfaces
        for hint in &self.hints.interfaces {
            match hint {
                InterfaceHint::ReadyValid { name: _, ready, valid, data: _ } |
                InterfaceHint::Decoupled { name: _, ready, valid, bits: _ } => {
                    // Transaction fired: ready ∧ valid
                    let prop = AtomicProposition::ReadyValidTransaction {
                        ready: ready.clone(),
                        valid: valid.clone(),
                    };
                    let trace = self.compute_rv_transaction(waveform, ready, valid, &prop)?;
                    traces.push(trace);

                    // Backpressure: ¬ready ∧ valid
                    let backpressure = AtomicProposition::ReadyValidBackpressure {
                        ready: ready.clone(),
                        valid: valid.clone(),
                    };
                    let bp_trace = self.compute_rv_backpressure(waveform, ready, valid, &backpressure)?;
                    traces.push(bp_trace);
                }
            }
        }

        // FIFOs/Queues
        for hint in &self.hints.module_types {
            match hint {
                ModuleTypeHint::Fifo { name: _, wr_en, rd_en, full, empty } => {
                    // Overflow: wr_en ∧ full ∧ ¬rd_en
                    let overflow = AtomicProposition::FifoOverflow {
                        wr_en: wr_en.clone(),
                        rd_en: rd_en.clone(),
                        full: full.clone(),
                    };
                    let overflow_trace = self.compute_fifo_overflow(waveform, wr_en, rd_en, full, &overflow)?;
                    traces.push(overflow_trace);

                    // Underflow: rd_en ∧ empty
                    let underflow = AtomicProposition::FifoUnderflow {
                        rd_en: rd_en.clone(),
                        empty: empty.clone(),
                    };
                    let underflow_trace = self.compute_fifo_underflow(waveform, rd_en, empty, &underflow)?;
                    traces.push(underflow_trace);
                }
                ModuleTypeHint::Counter { name: _, count, enable, reset: _, max_value } => {
                    if let Some(max) = max_value {
                        // Overflow: count == max ∧ enable
                        let overflow = AtomicProposition::CounterOverflow {
                            count: count.clone(),
                            enable: enable.clone(),
                            max: *max,
                        };
                        let overflow_trace = self.compute_counter_overflow(waveform, count, enable, *max, &overflow)?;
                        traces.push(overflow_trace);
                    }
                }
                _ => {}
            }
        }

        Ok(traces)
    }

    // ========================================================================
    // Helper methods for evaluating propositions
    // ========================================================================

    fn evaluate_proposition(
        &self,
        waveform: &mut WaveformDb,
        prop: &AtomicProposition,
        signal_ref: SignalRef,
    ) -> Result<PropositionTrace> {
        let mut trace = PropositionTrace::new(prop.clone());

        // Load signal
        waveform.waveform.load_signals(&[signal_ref]);
        let signal = waveform.waveform.get_signal(signal_ref)
            .ok_or_else(|| anyhow::anyhow!("Failed to load signal"))?;
        let time_table = waveform.waveform.time_table();

        // Evaluate at each time point
        for (time_idx, value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            let bool_val = self.signal_value_to_bool(&value);
            trace.add(time, bool_val);
        }

        Ok(trace)
    }

    fn compute_rose(
        &self,
        waveform: &mut WaveformDb,
        signal_ref: SignalRef,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        let mut trace = PropositionTrace::new(prop.clone());

        waveform.waveform.load_signals(&[signal_ref]);
        let signal = waveform.waveform.get_signal(signal_ref)
            .ok_or_else(|| anyhow::anyhow!("Failed to load signal"))?;
        let time_table = waveform.waveform.time_table();

        let mut prev_val = false;
        for (time_idx, value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            let curr_val = self.signal_value_to_bool(&value);
            let rose = !prev_val && curr_val;
            trace.add(time, rose);
            prev_val = curr_val;
        }

        Ok(trace)
    }

    fn compute_fell(
        &self,
        waveform: &mut WaveformDb,
        signal_ref: SignalRef,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        let mut trace = PropositionTrace::new(prop.clone());

        waveform.waveform.load_signals(&[signal_ref]);
        let signal = waveform.waveform.get_signal(signal_ref)
            .ok_or_else(|| anyhow::anyhow!("Failed to load signal"))?;
        let time_table = waveform.waveform.time_table();

        let mut prev_val = false;
        for (time_idx, value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            let curr_val = self.signal_value_to_bool(&value);
            let fell = prev_val && !curr_val;
            trace.add(time, fell);
            prev_val = curr_val;
        }

        Ok(trace)
    }

    fn compute_changed(
        &self,
        waveform: &mut WaveformDb,
        signal_ref: SignalRef,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        let mut trace = PropositionTrace::new(prop.clone());

        waveform.waveform.load_signals(&[signal_ref]);
        let signal = waveform.waveform.get_signal(signal_ref)
            .ok_or_else(|| anyhow::anyhow!("Failed to load signal"))?;
        let time_table = waveform.waveform.time_table();

        // Changed is true at each transition point
        for (time_idx, _value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            trace.add(time, true);
            // Immediately after, it's false
            trace.add(time + 1, false);
        }

        Ok(trace)
    }

    fn compute_stable(
        &self,
        waveform: &mut WaveformDb,
        signal_ref: SignalRef,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        let mut trace = PropositionTrace::new(prop.clone());

        waveform.waveform.load_signals(&[signal_ref]);
        let signal = waveform.waveform.get_signal(signal_ref)
            .ok_or_else(|| anyhow::anyhow!("Failed to load signal"))?;
        let time_table = waveform.waveform.time_table();

        // Stable is the opposite of changed
        for (time_idx, _value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            trace.add(time, false);
            trace.add(time + 1, true);
        }

        Ok(trace)
    }

    // Placeholder implementations for state transitions
    // These would need actual implementation based on signal values

    fn get_unique_values(&self, _waveform: &mut WaveformDb, _signal_ref: SignalRef) -> Result<Vec<u64>> {
        // TODO: Implement - extract all unique values the signal takes
        Ok(vec![])
    }

    fn find_common_transitions(
        &self,
        _waveform: &mut WaveformDb,
        _signal_ref: SignalRef,
        _unique_values: &[u64],
    ) -> Result<Vec<(u64, u64)>> {
        // TODO: Implement - find common state transitions
        Ok(vec![])
    }

    fn compute_state_transition(
        &self,
        _waveform: &mut WaveformDb,
        _signal_ref: SignalRef,
        _from: u64,
        _to: u64,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_transition_to(
        &self,
        _waveform: &mut WaveformDb,
        _signal_ref: SignalRef,
        _to: u64,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_rv_transaction(
        &self,
        _waveform: &mut WaveformDb,
        _ready: &str,
        _valid: &str,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement - ready ∧ valid
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_rv_backpressure(
        &self,
        _waveform: &mut WaveformDb,
        _ready: &str,
        _valid: &str,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement - ¬ready ∧ valid
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_fifo_overflow(
        &self,
        _waveform: &mut WaveformDb,
        _wr_en: &str,
        _rd_en: &str,
        _full: &str,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement - wr_en ∧ full ∧ ¬rd_en
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_fifo_underflow(
        &self,
        _waveform: &mut WaveformDb,
        _rd_en: &str,
        _empty: &str,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement - rd_en ∧ empty
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn compute_counter_overflow(
        &self,
        _waveform: &mut WaveformDb,
        _count: &str,
        _enable: &str,
        _max: u64,
        prop: &AtomicProposition,
    ) -> Result<PropositionTrace> {
        // TODO: Implement - count == max ∧ enable
        Ok(PropositionTrace::new(prop.clone()))
    }

    fn signal_value_to_bool(&self, value: &wellen::SignalValue) -> bool {
        // Convert signal value to boolean
        // For now, simple conversion - anything non-zero is true
        match value {
            wellen::SignalValue::Binary(bytes, _len) => bytes.get(0).map(|&b| b != 0).unwrap_or(false),
            wellen::SignalValue::FourValue(bytes, _len) => bytes.get(0).map(|&b| b != 0).unwrap_or(false),
            wellen::SignalValue::NineValue(bytes, _len) => bytes.get(0).map(|&b| b != 0).unwrap_or(false),
            wellen::SignalValue::Event => true,
            wellen::SignalValue::String(_) => false,
            wellen::SignalValue::Real(_) => false,
        }
    }
}
