use anyhow::{Context, Result};
use std::io::{self, Read};
use waveform_analyzer::{DebugConfig, DebugSession, Query, QueryResponse, WaveformDb};

fn main() -> Result<()> {
    // Read JSON input from stdin or first argument
    let input = read_input()?;

    // Parse configuration
    let config: DebugConfig =
        serde_json::from_str(&input).context("Failed to parse input JSON")?;

    // Load waveform
    eprintln!("Loading waveform from: {}", config.vcd_path);
    let waveform = WaveformDb::load(&config.vcd_path)?;
    eprintln!("Loaded successfully!");

    // Process queries if provided
    if !config.queries.is_empty() {
        process_queries(waveform, &config.queries)?;
    } else {
        // Run debug session with hints
        let mut session = DebugSession::new(waveform, config.hints);
        session.analyze()?;

        // Generate and print report
        let report = session.generate_report();
        let output = serde_json::to_string_pretty(&report)?;
        println!("{}", output);
    }

    Ok(())
}

fn read_input() -> Result<String> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 {
        // Read from file argument
        std::fs::read_to_string(&args[1]).context("Failed to read input file")
    } else {
        // Read from stdin
        let mut buffer = String::new();
        io::stdin()
            .read_to_string(&mut buffer)
            .context("Failed to read from stdin")?;
        Ok(buffer)
    }
}

fn process_queries(mut waveform: WaveformDb, queries: &[Query]) -> Result<()> {
    let mut responses = Vec::new();

    for query in queries {
        let response = match query {
            Query::FindSignals { pattern } => {
                let signals = waveform.find_signals(pattern);
                QueryResponse::SignalList { signals }
            }
            Query::ListAllSignals => {
                let signals = waveform.find_signals("*");
                QueryResponse::SignalList { signals }
            }
            Query::GetValue { signal, time } => {
                // Find the signal first
                let signals = waveform.find_signals(signal);
                let value = signals
                    .first()
                    .map(|s| s.signal_ref)
                    .and_then(|sig_ref| waveform.get_value_at(sig_ref, *time));
                QueryResponse::SignalValue { value }
            }
            Query::GetTransitions { signal, time_range } => {
                // Find the signal first
                let signals = waveform.find_signals(signal);
                let transitions = if let Some(sig) = signals.first() {
                    waveform.get_transitions(sig.signal_ref, time_range.clone())?
                } else {
                    Vec::new()
                };
                QueryResponse::Transitions { transitions }
            }
        };
        responses.push(response);
    }

    // Print all responses as JSON array
    let output = serde_json::to_string_pretty(&responses)?;
    println!("{}", output);

    Ok(())
}
