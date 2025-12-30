use anyhow::{Context, Result};
use std::env;
use waveform_analyzer::*;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 3 {
        eprintln!("Usage: {} <golden.vcd> <failing.vcd>", args[0]);
        eprintln!("  Mines specifications from golden waveform and checks against failing waveform");
        std::process::exit(1);
    }

    let golden_path = &args[1];
    let failing_path = &args[2];

    eprintln!("=== Waveform Spec Mining Analysis ===");
    eprintln!("Golden waveform: {}", golden_path);
    eprintln!("Failing waveform: {}", failing_path);
    eprintln!();

    // Create hints for mining
    let hints = UserHints {
        focus_signals: vec![
            "*valid*".to_string(),
            "*ready*".to_string(),
            "*commit*".to_string(),
            "*stall*".to_string(),
            "*flush*".to_string(),
        ],
        ..Default::default()
    };

    // Mine specifications
    eprintln!("Step 1: Mining specifications from golden waveform...");
    let miner = SpecMiner::new(hints).with_liveness_bound(5).with_min_support(10);

    let mined_specs = miner.mine_from_waveforms(&[golden_path.clone()])?;

    eprintln!(
        "  Mined {} properties from golden waveform",
        mined_specs.properties.len()
    );
    eprintln!("  Top properties by support:");
    for (i, prop) in mined_specs.properties.iter().take(10).enumerate() {
        eprintln!(
            "    {}: {:?} (support={})",
            i + 1,
            prop.template,
            prop.support
        );
    }
    eprintln!();

    // Check against failing waveform
    eprintln!("Step 2: Checking properties against failing waveform...");
    let checker = PropertyChecker::new(mined_specs.properties);
    let violations = checker.check_waveform(failing_path, None)?;

    eprintln!("  Found {} property violations", violations.len());
    eprintln!();

    // Report violations
    if violations.is_empty() {
        eprintln!("✓ No property violations found!");
    } else {
        eprintln!("=== Property Violations (sorted by time) ===");
        for (i, violation) in violations.iter().take(20).enumerate() {
            eprintln!("{}. Time {}: {}", i + 1, violation.violation_time, violation.description);
            eprintln!("   Property: {:?}", violation.property.template);
            eprintln!("   Antecedent: {}", violation.property.antecedent);
            eprintln!("   Consequent: {}", violation.property.consequent);
            eprintln!();
        }

        if violations.len() > 20 {
            eprintln!("... and {} more violations", violations.len() - 20);
        }

        // Identify earliest violations (likely root causes)
        eprintln!("=== Earliest Violations (Likely Root Causes) ===");
        for (i, violation) in violations.iter().take(5).enumerate() {
            eprintln!(
                "{}. At cycle {}: {}",
                i + 1,
                violation.violation_time,
                violation.description
            );
        }
    }

    Ok(())
}
