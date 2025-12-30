use crate::spec_mining::PropositionTrace;
use crate::types::*;

/// Result of checking an LTL template on two proposition traces
#[derive(Debug, Clone)]
pub struct TemplateCheckResult {
    pub template: LTLTemplate,
    pub support: usize,
    pub falsifiable: bool,
    pub falsified: bool,
    pub liveness_bound: Option<usize>,
}

/// Check LTL templates on proposition traces
pub struct TemplateChecker;

impl TemplateChecker {
    /// Check the Next template: G(a → Xb)
    /// "Whenever a is true, b must be true in the next cycle"
    pub fn check_next(
        antecedent: &PropositionTrace,
        consequent: &PropositionTrace,
    ) -> TemplateCheckResult {
        let mut support = 0;
        let mut falsifiable = false;
        let mut falsified = false;

        // Get all time points where antecedent is true
        let a_true_times = antecedent.get_true_times();

        for &time in &a_true_times {
            falsifiable = true;

            // Check if b is true at time + 1
            if let Some(b_val) = consequent.get_at(time + 1) {
                if b_val {
                    support += 1;
                } else {
                    falsified = true;
                }
            }
        }

        TemplateCheckResult {
            template: LTLTemplate::Next,
            support,
            falsifiable,
            falsified,
            liveness_bound: None,
        }
    }

    /// Check the Eventual template: G(a → XFb)
    /// "Whenever a is true, b must eventually become true within some bound"
    pub fn check_eventual(
        antecedent: &PropositionTrace,
        consequent: &PropositionTrace,
        max_bound: usize,
    ) -> TemplateCheckResult {
        let mut support = 0;
        let mut falsifiable = false;
        let mut falsified = false;
        let mut max_delay = 0;

        // Get all time points where antecedent is true
        let a_true_times = antecedent.get_true_times();

        for &time in &a_true_times {
            falsifiable = true;

            // Search for b becoming true within max_bound cycles
            let mut found = false;
            for delta in 1..=max_bound {
                if let Some(b_val) = consequent.get_at(time + delta as u64) {
                    if b_val {
                        support += 1;
                        max_delay = max_delay.max(delta);
                        found = true;
                        break;
                    }
                }
            }

            if !found {
                falsified = true;
            }
        }

        TemplateCheckResult {
            template: LTLTemplate::Eventual,
            support,
            falsifiable,
            falsified,
            liveness_bound: Some(max_delay),
        }
    }

    /// Check the Until template: G(a → X(aUb))
    /// "Once a starts, it must hold until b becomes true"
    pub fn check_until(
        antecedent: &PropositionTrace,
        consequent: &PropositionTrace,
        max_bound: usize,
    ) -> TemplateCheckResult {
        let mut support = 0;
        let mut falsifiable = false;
        let mut falsified = false;

        // Get all time points where antecedent is true
        let a_true_times = antecedent.get_true_times();

        for &time in &a_true_times {
            falsifiable = true;

            // Check that 'a' holds until 'b' becomes true
            let mut a_held = true;
            let mut b_found = false;

            for delta in 1..=max_bound {
                let check_time = time + delta as u64;

                // Check if b is true
                if let Some(b_val) = consequent.get_at(check_time) {
                    if b_val {
                        b_found = true;
                        break;
                    }
                }

                // Check if a is still true
                if let Some(a_val) = antecedent.get_at(check_time) {
                    if !a_val {
                        a_held = false;
                        break;
                    }
                }
            }

            if a_held && b_found {
                support += 1;
            } else if !a_held || !b_found {
                falsified = true;
            }
        }

        TemplateCheckResult {
            template: LTLTemplate::Until,
            support,
            falsifiable,
            falsified,
            liveness_bound: None,
        }
    }

    /// Check the Alternating template: mutex + ordering
    /// "a and b cannot be true simultaneously, and they alternate"
    pub fn check_alternating(
        antecedent: &PropositionTrace,
        consequent: &PropositionTrace,
    ) -> TemplateCheckResult {
        let mut support = 0;
        let mut falsifiable = false;
        let mut falsified = false;

        // Get all transitions
        let mut all_times: Vec<u64> = antecedent.values.iter().map(|(t, _)| *t).collect();
        all_times.extend(consequent.values.iter().map(|(t, _)| *t));
        all_times.sort();
        all_times.dedup();

        for &time in &all_times {
            let a_val = antecedent.get_at(time).unwrap_or(false);
            let b_val = consequent.get_at(time).unwrap_or(false);

            // Check mutex property: a and b cannot both be true
            if a_val && b_val {
                falsified = true;
                break;
            }

            // Check ordering: after a falls, b must rise before a rises again
            // This is complex and would require state tracking
            // Simplified version: just check mutex for now
            falsifiable = true;
            if !(a_val && b_val) {
                support += 1;
            }
        }

        TemplateCheckResult {
            template: LTLTemplate::Alternating,
            support,
            falsifiable,
            falsified,
            liveness_bound: None,
        }
    }

    /// Mine a property by checking a template on two traces
    pub fn mine_property(
        template: LTLTemplate,
        antecedent: &PropositionTrace,
        consequent: &PropositionTrace,
        max_eventual_bound: usize,
    ) -> Option<MinedProperty> {
        let result = match template {
            LTLTemplate::Next => Self::check_next(antecedent, consequent),
            LTLTemplate::Eventual => Self::check_eventual(antecedent, consequent, max_eventual_bound),
            LTLTemplate::Until => Self::check_until(antecedent, consequent, max_eventual_bound),
            LTLTemplate::Alternating => Self::check_alternating(antecedent, consequent),
        };

        // Only return properties that were falsifiable and not falsified
        if result.falsifiable && !result.falsified && result.support > 0 {
            Some(MinedProperty {
                template,
                antecedent: format!("{:?}", antecedent.proposition),
                consequent: format!("{:?}", consequent.proposition),
                support: result.support,
                liveness_bound: result.liveness_bound,
                falsifiable: result.falsifiable,
            })
        } else {
            None
        }
    }
}
