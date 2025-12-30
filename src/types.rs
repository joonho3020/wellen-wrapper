use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wellen::SignalRef;

/// Information about a signal found in the waveform
#[derive(Debug, Clone, Serialize)]
pub struct SignalInfo {
    pub name: String,
    #[serde(skip)]
    pub signal_ref: SignalRef,
    pub signal_type: String,
    pub length: Option<u32>,
}

/// A signal value at a specific time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalValue {
    pub time: u64,
    pub value: String,
}

/// Time range for queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRange {
    pub start: u64,
    pub end: u64,
}

/// User hints to guide debugging
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserHints {
    #[serde(default)]
    pub focus_signals: Vec<String>,

    #[serde(default)]
    pub bug_timepoint: Option<TimeRange>,

    #[serde(default)]
    pub expected_behavior: Option<String>,

    #[serde(default)]
    pub context: HashMap<String, String>,

    // NEW: Spec mining support
    #[serde(default)]
    pub golden_waveforms: Vec<String>,

    #[serde(default)]
    pub interfaces: Vec<InterfaceHint>,

    #[serde(default)]
    pub module_types: Vec<ModuleTypeHint>,
}

/// Interface type hints for domain-specific atomic propositions
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InterfaceHint {
    ReadyValid {
        name: String,
        ready: String,
        valid: String,
        data: Option<String>,
    },
    Decoupled {
        name: String,
        ready: String,
        valid: String,
        bits: String,
    },
}

/// Module type hints for targeted proposition construction
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModuleTypeHint {
    Fifo {
        name: String,
        wr_en: String,
        rd_en: String,
        full: String,
        empty: String,
    },
    Counter {
        name: String,
        count: String,
        enable: String,
        reset: String,
        max_value: Option<u64>,
    },
    Fsm {
        name: String,
        state: String,
    },
}

/// Severity of a finding
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Evidence supporting a finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub signal: String,
    pub time: u64,
    pub value: String,
    pub description: Option<String>,
}

/// A finding from the analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub signal_path: String,
    pub time: Option<u64>,
    pub description: String,
    pub evidence: Vec<Evidence>,
}

/// Statistics about the waveform
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Statistics {
    pub time_range: Option<(u64, u64)>,
    pub total_signals: usize,
}

/// Final analysis report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub statistics: Statistics,
}

/// Input configuration for the CLI tool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebugConfig {
    pub vcd_path: String,

    #[serde(default)]
    pub hints: UserHints,

    #[serde(default)]
    pub queries: Vec<Query>,
}

/// Query types supported by the tool
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Query {
    FindSignals {
        pattern: String,
    },
    GetValue {
        signal: String,
        time: u64,
    },
    GetTransitions {
        signal: String,
        time_range: TimeRange,
    },
    ListAllSignals,
}

/// Response for queries
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueryResponse {
    SignalList {
        signals: Vec<SignalInfo>,
    },
    SignalValue {
        value: Option<SignalValue>,
    },
    Transitions {
        transitions: Vec<SignalValue>,
    },
}

// ============================================================================
// Spec Mining Types
// ============================================================================

/// Atomic proposition - a boolean expression over signals
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AtomicProposition {
    /// Direct 1-bit signal value
    Signal { name: String },

    /// Signal rose from 0 to 1
    Rose { signal: String },

    /// Signal fell from 1 to 0
    Fell { signal: String },

    /// Signal did not change (delta = 0)
    Stable { signal: String },

    /// Signal changed (delta = 1)
    Changed { signal: String },

    /// State transition: from specific state to specific state
    StateTransition { signal: String, from: u64, to: u64 },

    /// Transition from any state to specific state
    TransitionTo { signal: String, to: u64 },

    /// Domain-specific propositions
    ReadyValidTransaction { ready: String, valid: String },
    ReadyValidBackpressure { ready: String, valid: String },
    FifoOverflow { wr_en: String, rd_en: String, full: String },
    FifoUnderflow { rd_en: String, empty: String },
    CounterOverflow { count: String, enable: String, max: u64 },
}

/// LTL template types from the paper
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LTLTemplate {
    /// G(a → Xb): a is always followed by b in next cycle
    Next,

    /// G(a → XFb): a is eventually followed by b (bounded)
    Eventual,

    /// G(a → X(aUb)): once a starts, it holds until b
    Until,

    /// ¬aWb ∧ G((a → X(¬aUb)) ∧ (b → X(¬bWa))): alternating pattern
    Alternating,
}

/// A mined LTL property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinedProperty {
    pub template: LTLTemplate,

    /// Antecedent proposition (the 'a' in templates)
    pub antecedent: String,

    /// Consequent proposition (the 'b' in templates)
    pub consequent: String,

    /// Support: number of times the property "completed" successfully
    pub support: usize,

    /// For bounded liveness: the maximum observed delay
    pub liveness_bound: Option<usize>,

    /// Was this property ever falsifiable (antecedent held)?
    pub falsifiable: bool,
}

/// Result of checking a property against a waveform
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyViolation {
    pub property: MinedProperty,

    /// Time when the violation occurred
    pub violation_time: u64,

    /// Description of the violation
    pub description: String,

    /// Supporting evidence
    pub evidence: Vec<Evidence>,
}

/// Request to mine specifications from golden waveforms
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MineSpecsRequest {
    /// Paths to golden (passing) waveforms
    pub golden_waveforms: Vec<String>,

    /// Hints for targeted mining
    pub hints: UserHints,

    /// Output path for mined properties
    pub output_path: Option<String>,
}

/// Result of spec mining
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinedSpecs {
    /// All mined properties
    pub properties: Vec<MinedProperty>,

    /// Statistics about mining
    pub stats: MiningStatistics,
}

/// Statistics from the mining process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiningStatistics {
    pub num_waveforms: usize,
    pub num_signals_analyzed: usize,
    pub num_propositions_constructed: usize,
    pub num_properties_mined: usize,
    pub num_properties_filtered: usize,
}

/// Request to check properties against a failing waveform
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPropertiesRequest {
    /// Path to the failing waveform
    pub failing_waveform: String,

    /// Path to mined properties file
    pub properties_path: String,

    /// Optional time range to focus on
    pub time_range: Option<TimeRange>,
}
