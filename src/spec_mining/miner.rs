use crate::spec_mining::{PropositionConstructor, PropositionTrace, TemplateChecker};
use crate::types::*;
use crate::WaveformDb;
use anyhow::{Context, Result};
use std::collections::HashMap;

/// Main spec mining engine
pub struct SpecMiner {
    /// User hints for targeted mining
    hints: UserHints,

    /// Maximum bound for eventual/until properties
    max_liveness_bound: usize,

    /// Minimum support threshold (filter out low-support properties)
    min_support: usize,
}

impl SpecMiner {
    pub fn new(hints: UserHints) -> Self {
        Self {
            hints,
            max_liveness_bound: 10, // Default: check up to 10 cycles ahead
            min_support: 1,          // Default: keep properties with at least 1 support
        }
    }

    pub fn with_liveness_bound(mut self, bound: usize) -> Self {
        self.max_liveness_bound = bound;
        self
    }

    pub fn with_min_support(mut self, support: usize) -> Self {
        self.min_support = support;
        self
    }

    /// Mine specifications from multiple golden waveforms
    pub fn mine_from_waveforms(&self, waveform_paths: &[String]) -> Result<MinedSpecs> {
        let mut all_properties: HashMap<String, MinedProperty> = HashMap::new();
        let mut stats = MiningStatistics {
            num_waveforms: waveform_paths.len(),
            num_signals_analyzed: 0,
            num_propositions_constructed: 0,
            num_properties_mined: 0,
            num_properties_filtered: 0,
        };

        // Mine from each waveform and merge results
        for (idx, path) in waveform_paths.iter().enumerate() {
            eprintln!("Mining waveform {}/{}: {}", idx + 1, waveform_paths.len(), path);

            let props = self.mine_single_waveform(path)?;

            // Merge properties
            for prop in props {
                let key = self.property_key(&prop);

                if let Some(existing) = all_properties.get_mut(&key) {
                    // Merge: add support, update liveness bound
                    existing.support += prop.support;
                    if let (Some(existing_bound), Some(new_bound)) =
                        (existing.liveness_bound, prop.liveness_bound)
                    {
                        existing.liveness_bound = Some(existing_bound.max(new_bound));
                    }
                } else {
                    all_properties.insert(key, prop);
                }
            }
        }

        // Filter properties
        let mut properties: Vec<MinedProperty> = all_properties
            .into_values()
            .filter(|p| p.support >= self.min_support)
            .collect();

        stats.num_properties_mined = properties.len();

        // Sort by support (descending)
        properties.sort_by(|a, b| b.support.cmp(&a.support));

        Ok(MinedSpecs { properties, stats })
    }

    /// Mine specifications from a single waveform
    fn mine_single_waveform(&self, path: &str) -> Result<Vec<MinedProperty>> {
        // Load waveform
        let mut waveform = WaveformDb::load(path)
            .with_context(|| format!("Failed to load waveform: {}", path))?;

        // Get signals to analyze
        let signals = self.get_signals_to_analyze(&mut waveform)?;

        // Construct atomic propositions
        let prop_constructor = PropositionConstructor::new(self.hints.clone());
        let prop_traces = prop_constructor.construct_propositions(&mut waveform, &signals)?;

        eprintln!("  Constructed {} proposition traces", prop_traces.len());

        // Mine properties using LTL templates
        let properties = self.mine_properties(&prop_traces)?;

        eprintln!("  Mined {} properties", properties.len());

        Ok(properties)
    }

    /// Get signals to analyze based on hints
    fn get_signals_to_analyze(&self, waveform: &mut WaveformDb) -> Result<Vec<SignalInfo>> {
        let mut signals = Vec::new();

        if self.hints.focus_signals.is_empty() {
            // No focus signals specified, analyze all signals
            // But limit to reasonable signals (e.g., control signals, not wide datapaths)
            let all_signals = waveform.find_signals("*");
            for sig in all_signals {
                // Only analyze signals up to 5 bits (as in the paper)
                if sig.length.unwrap_or(0) <= 5 {
                    signals.push(sig);
                }
            }
        } else {
            // Use focus signals
            for pattern in &self.hints.focus_signals {
                signals.extend(waveform.find_signals(pattern));
            }
        }

        Ok(signals)
    }

    /// Mine properties from proposition traces using LTL templates
    fn mine_properties(&self, traces: &[PropositionTrace]) -> Result<Vec<MinedProperty>> {
        let mut properties = Vec::new();

        // Try all pairs of propositions with all templates
        for (i, antecedent) in traces.iter().enumerate() {
            for (j, consequent) in traces.iter().enumerate() {
                if i == j {
                    continue; // Skip self-pairs
                }

                // Try each template
                for template in &[LTLTemplate::Next, LTLTemplate::Eventual] {
                    if let Some(prop) = TemplateChecker::mine_property(
                        *template,
                        antecedent,
                        consequent,
                        self.max_liveness_bound,
                    ) {
                        properties.push(prop);
                    }
                }
            }
        }

        Ok(properties)
    }

    /// Create a unique key for a property (for merging)
    fn property_key(&self, prop: &MinedProperty) -> String {
        format!(
            "{:?}:{}:{}",
            prop.template, prop.antecedent, prop.consequent
        )
    }
}

/// Check mined properties against a failing waveform
pub struct PropertyChecker {
    properties: Vec<MinedProperty>,
}

impl PropertyChecker {
    pub fn new(properties: Vec<MinedProperty>) -> Self {
        Self { properties }
    }

    /// Load properties from a file
    pub fn load_from_file(path: &str) -> Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        let specs: MinedSpecs = serde_json::from_str(&contents)?;
        Ok(Self::new(specs.properties))
    }

    /// Check all properties against a failing waveform
    pub fn check_waveform(
        &self,
        waveform_path: &str,
        time_range: Option<TimeRange>,
    ) -> Result<Vec<PropertyViolation>> {
        let mut violations = Vec::new();

        // Load waveform
        let mut waveform = WaveformDb::load(waveform_path)?;

        // For each property, check if it's violated
        for prop in &self.properties {
            if let Some(violation) = self.check_property(&mut waveform, prop, time_range.as_ref())? {
                violations.push(violation);
            }
        }

        // Sort by violation time (earliest first - these are likely root causes)
        violations.sort_by_key(|v| v.violation_time);

        Ok(violations)
    }

    /// Check a single property against the waveform
    fn check_property(
        &self,
        _waveform: &mut WaveformDb,
        _prop: &MinedProperty,
        _time_range: Option<&TimeRange>,
    ) -> Result<Option<PropertyViolation>> {
        // TODO: Implement property checking
        // 1. Reconstruct the atomic propositions
        // 2. Evaluate them on the waveform
        // 3. Check the LTL template
        // 4. If violated, record the violation time and evidence

        Ok(None)
    }
}
