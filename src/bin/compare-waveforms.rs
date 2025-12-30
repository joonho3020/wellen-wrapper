use anyhow::Result;
use std::collections::HashMap;
use std::env;
use waveform_analyzer::*;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 3 {
        eprintln!("Usage: {} <good.vcd> <bad.vcd>", args[0]);
        std::process::exit(1);
    }

    let good_path = &args[1];
    let bad_path = &args[2];

    eprintln!("=== Waveform Comparison Analysis ===");
    eprintln!("Good waveform: {}", good_path);
    eprintln!("Bad waveform: {}", bad_path);
    eprintln!();

    // Key signals to analyze
    let key_signals = vec![
        "*commit*valid*",
        "*rob*empty*",
        "*rob*full*",
        "*rob*head*",
        "*rob*tail*",
        "*stall*",
        "*flush*",
        "*ready*",
    ];

    // Load both waveforms
    eprintln!("Loading waveforms...");
    let mut good_wf = WaveformDb::load(good_path)?;
    let mut bad_wf = WaveformDb::load(bad_path)?;
    eprintln!("Loaded successfully!");
    eprintln!();

    // Analyze commit signal behavior
    eprintln!("=== Analyzing Commit Signal ===");
    analyze_commit_signal(&mut good_wf, &mut bad_wf)?;
    eprintln!();

    // Analyze ROB signals
    eprintln!("=== Analyzing ROB Signals ===");
    analyze_rob_signals(&mut good_wf, &mut bad_wf)?;
    eprintln!();

    // Analyze stall/ready signals
    eprintln!("=== Analyzing Control Signals ===");
    analyze_control_signals(&mut good_wf, &mut bad_wf)?;

    Ok(())
}

fn analyze_commit_signal(good: &mut WaveformDb, bad: &mut WaveformDb) -> Result<()> {
    // Find commit valid signal
    let commit_signals = good.find_signals("*rob*commit*0*valid*");

    if commit_signals.is_empty() {
        eprintln!("  ⚠ Could not find commit valid signal");
        return Ok(());
    }

    let commit_sig = &commit_signals[0];
    eprintln!("  Analyzing: {}", commit_sig.name);

    // Count transitions in good waveform (sample first 10000 cycles)
    let good_transitions = good.get_transitions(
        commit_sig.signal_ref,
        TimeRange { start: 0, end: 10000 },
    )?;

    // Count how many times it goes high (commits)
    let good_commits: usize = good_transitions
        .windows(2)
        .filter(|w| w[0].value.contains("0") && w[1].value.contains("1"))
        .count();

    eprintln!("  Good waveform: {} commits in first 10000 cycles", good_commits);

    // Check bad waveform
    let bad_signals = bad.find_signals("*rob*commit*0*valid*");
    if let Some(bad_sig) = bad_signals.first() {
        let bad_transitions = bad.get_transitions(
            bad_sig.signal_ref,
            TimeRange { start: 0, end: 10000 },
        )?;

        let bad_commits: usize = bad_transitions
            .windows(2)
            .filter(|w| w[0].value.contains("0") && w[1].value.contains("1"))
            .count();

        eprintln!("  Bad waveform:  {} commits in first 10000 cycles", bad_commits);

        if bad_commits < good_commits / 2 {
            eprintln!("  ⚠ BAD WAVEFORM HAS SIGNIFICANTLY FEWER COMMITS!");
        }

        // Find when commits stop
        let mut last_commit_time = 0;
        for window in bad_transitions.windows(2) {
            if window[0].value.contains("0") && window[1].value.contains("1") {
                last_commit_time = window[1].time;
            }
        }

        eprintln!("  Last commit in bad waveform at time: {}", last_commit_time);
    }

    Ok(())
}

fn analyze_rob_signals(good: &mut WaveformDb, bad: &mut WaveformDb) -> Result<()> {
    // Check ROB full/empty signals
    let rob_signals = vec!["*rob*full*", "*rob*empty*"];

    for pattern in rob_signals {
        let signals = bad.find_signals(pattern);
        if let Some(sig) = signals.first() {
            eprintln!("  Checking: {}", sig.name);

            let transitions = bad.get_transitions(
                sig.signal_ref,
                TimeRange { start: 0, end: 10000 },
            )?;

            if transitions.is_empty() {
                continue;
            }

            // Check if signal gets stuck
            let last_val = &transitions.last().unwrap().value;
            let last_time = transitions.last().unwrap().time;

            // Count how long it stays in last value
            let stuck_time = 10000 - last_time;
            if stuck_time > 1000 {
                eprintln!("    ⚠ Signal stuck at value {} for {} cycles (from {})",
                    last_val, stuck_time, last_time);
            }
        }
    }

    Ok(())
}

fn analyze_control_signals(good: &mut WaveformDb, bad: &mut WaveformDb) -> Result<()> {
    let control_patterns = vec!["*stall*", "*flush*", "*ready*"];

    for pattern in control_patterns {
        let signals = bad.find_signals(pattern);

        if signals.len() > 10 {
            eprintln!("  Found {} signals matching '{}' (showing first 5)", signals.len(), pattern);
        }

        for sig in signals.iter().take(5) {
            let transitions = bad.get_transitions(
                sig.signal_ref,
                TimeRange { start: 0, end: 10000 },
            )?;

            if transitions.len() < 5 {
                // Signal barely changes - might be stuck
                eprintln!("    {} - very few transitions ({})", sig.name, transitions.len());
            }
        }
    }

    Ok(())
}
