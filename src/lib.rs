use anyhow::{Context, Result};
use std::path::Path;
use wellen::simple::{read, Waveform};
use wellen::{Hierarchy, SignalRef};

pub mod types;
pub mod spec_mining;

pub use types::*;
pub use spec_mining::*;

/// Main waveform database that holds parsed VCD data
pub struct WaveformDb {
    pub(crate) waveform: Waveform,
}

impl WaveformDb {
    /// Load a VCD file from disk
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();

        // Load the waveform file using the simple API
        let waveform = read(path)
            .with_context(|| format!("Failed to load waveform from {:?}", path))?;

        Ok(Self { waveform })
    }

    /// Find signals matching a pattern (supports wildcards)
    pub fn find_signals(&self, pattern: &str) -> Vec<SignalInfo> {
        let mut results = Vec::new();

        // Convert pattern to lowercase for case-insensitive search
        let pattern_lower = pattern.to_lowercase();
        let use_wildcard = pattern_lower.contains('*');
        let hierarchy = self.waveform.hierarchy();

        // Iterate through all signals in the hierarchy
        for item in hierarchy.iter_vars() {
            let full_name = item.full_name(hierarchy);
            let full_name_lower = full_name.to_lowercase();

            let matches = if use_wildcard {
                // Simple wildcard matching
                let pattern_parts: Vec<&str> = pattern_lower.split('*').collect();
                self.wildcard_match(&full_name_lower, &pattern_parts)
            } else {
                // Substring search
                full_name_lower.contains(&pattern_lower)
            };

            if matches {
                results.push(SignalInfo {
                    name: full_name,
                    signal_ref: item.signal_ref(),
                    signal_type: format!("{:?}", item.var_type()),
                    length: item.length(),
                });
            }
        }

        results
    }

    /// Simple wildcard matching helper
    fn wildcard_match(&self, text: &str, pattern_parts: &[&str]) -> bool {
        if pattern_parts.is_empty() {
            return text.is_empty();
        }

        let mut text = text;
        for (i, part) in pattern_parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }

            if i == 0 {
                // First part must match at the beginning
                if !text.starts_with(part) {
                    return false;
                }
                text = &text[part.len()..];
            } else if i == pattern_parts.len() - 1 {
                // Last part must match at the end
                if !text.ends_with(part) {
                    return false;
                }
            } else {
                // Middle parts must appear in order
                if let Some(pos) = text.find(part) {
                    text = &text[pos + part.len()..];
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// Get signal value at a specific time
    pub fn get_value_at(&mut self, signal_ref: SignalRef, time: u64) -> Option<SignalValue> {
        // Load the signal
        self.waveform.load_signals(&[signal_ref]);

        // Get the loaded signal
        let signal = self.waveform.get_signal(signal_ref)?;
        let time_table = self.waveform.time_table();

        // Find the value at or before the requested time
        let mut last_value = None;
        for (time_idx, value) in signal.iter_changes() {
            let t = time_table.get(time_idx as usize).copied().unwrap_or(0);
            if t > time {
                break;
            }
            last_value = Some(SignalValue {
                time: t,
                value: self.format_signal_value(&value),
            });
        }

        last_value
    }

    /// Get all transitions of a signal in a time range
    pub fn get_transitions(
        &mut self,
        signal_ref: SignalRef,
        time_range: TimeRange,
    ) -> Result<Vec<SignalValue>> {
        let mut transitions = Vec::new();

        // Load the signal
        self.waveform.load_signals(&[signal_ref]);

        // Get the loaded signal
        let signal = self.waveform.get_signal(signal_ref)
            .context("Failed to load signal")?;
        let time_table = self.waveform.time_table();

        // Collect all transitions in the range
        for (time_idx, value) in signal.iter_changes() {
            let time = time_table.get(time_idx as usize).copied().unwrap_or(0);
            if time >= time_range.start && time <= time_range.end {
                transitions.push(SignalValue {
                    time,
                    value: self.format_signal_value(&value),
                });
            }
        }

        Ok(transitions)
    }

    /// Format signal value as string
    fn format_signal_value(&self, value: &wellen::SignalValue) -> String {
        format!("{:?}", value)
    }

    /// Get hierarchy information
    pub fn get_hierarchy(&self) -> &Hierarchy {
        self.waveform.hierarchy()
    }

    /// Get time table information
    pub fn get_time_range(&self) -> Option<(u64, u64)> {
        let time_table = self.waveform.time_table();
        let start = time_table.first()?;
        let end = time_table.last()?;
        Some((*start, *end))
    }
}

/// Debug session that includes user hints and findings
pub struct DebugSession {
    pub waveform: WaveformDb,
    pub hints: UserHints,
    pub findings: Vec<Finding>,
}

impl DebugSession {
    pub fn new(waveform: WaveformDb, hints: UserHints) -> Self {
        Self {
            waveform,
            hints,
            findings: Vec::new(),
        }
    }

    /// Run basic analysis based on hints
    pub fn analyze(&mut self) -> Result<()> {
        // If user provided focus signals, check them
        if !self.hints.focus_signals.is_empty() {
            self.analyze_focus_signals()?;
        }

        Ok(())
    }

    fn analyze_focus_signals(&mut self) -> Result<()> {
        for pattern in &self.hints.focus_signals {
            let signals = self.waveform.find_signals(pattern);

            if signals.is_empty() {
                self.findings.push(Finding {
                    severity: Severity::Warning,
                    signal_path: pattern.clone(),
                    time: None,
                    description: format!("No signals found matching pattern: {}", pattern),
                    evidence: vec![],
                });
            }
        }

        Ok(())
    }

    /// Generate a JSON report
    pub fn generate_report(&self) -> Report {
        let time_range = self.waveform.get_time_range();

        Report {
            findings: self.findings.clone(),
            statistics: Statistics {
                time_range,
                total_signals: self.waveform.get_hierarchy().iter_vars().count(),
            },
        }
    }
}
