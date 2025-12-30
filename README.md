# Wellen Wrapper

A Rust-based waveform analysis tool built on top of [wellen](https://github.com/ekiwi/wellen) for debugging hardware designs. Supports VCD, FST, and GHW formats.

## Features

- **Fast VCD/FST/GHW parsing** using the wellen library
- **Signal search** with wildcard pattern matching
- **Value queries** at specific time points
- **Transition analysis** within time ranges
- **JSON-based input/output** for easy integration with tools and scripts
- **User hint system** for guided debugging sessions

## Building

```bash
cargo build --release
```

## Usage

The tool accepts JSON input via file argument or stdin:

```bash
./target/release/waveform-debug config.json
# or
cat config.json | ./target/release/waveform-debug
```

### Input JSON Format

```json
{
  "vcd_path": "path/to/waveform.vcd",
  "hints": {
    "focus_signals": ["pattern1", "pattern2"],
    "bug_timepoint": {
      "start": 1000,
      "end": 2000
    },
    "expected_behavior": "Description of expected behavior",
    "context": {
      "key": "value"
    }
  },
  "queries": [
    {
      "type": "find_signals",
      "pattern": "*clock*"
    },
    {
      "type": "get_value",
      "signal": "TOP.reset",
      "time": 100
    },
    {
      "type": "get_transitions",
      "signal": "TOP.clock",
      "time_range": {
        "start": 0,
        "end": 1000
      }
    },
    {
      "type": "list_all_signals"
    }
  ]
}
```

### Query Types

1. find_signals: Search for signals matching a pattern
   - Supports `*` wildcards for flexible matching
   - Case-insensitive substring search

2. get_value: Get signal value at a specific time
   - Returns the value at or before the specified time

3. get_transitions: Get all signal transitions in a time range
   - Returns all value changes within the specified range

4. list_all_signals: List all signals in the waveform

### Output Format

The tool outputs JSON with query results:

```json
[
  {
    "type": "signal_list",
    "signals": [
      {
        "name": "TOP.clock",
        "signal_type": "Wire",
        "length": 1
      }
    ]
  },
  {
    "type": "signal_value",
    "value": {
      "time": 100,
      "value": "Binary([1], 1)"
    }
  },
  {
    "type": "transitions",
    "transitions": [
      {
        "time": 0,
        "value": "Binary([0], 1)"
      },
      {
        "time": 1,
        "value": "Binary([1], 1)"
      }
    ]
  }
]
```

## Examples

### Find all clock signals

```bash
echo '{
  "vcd_path": "sim.vcd",
  "queries": [{"type": "find_signals", "pattern": "*clock*"}]
}' | ./target/release/waveform-debug
```

### Debug with hints

```bash
cat > debug-session.json << EOF
{
  "vcd_path": "sim.vcd",
  "hints": {
    "focus_signals": ["core.rename.free_list.*"],
    "bug_timepoint": {"start": 1000, "end": 1050},
    "expected_behavior": "freelist should never be empty during allocation"
  }
}
EOF

./target/release/waveform-debug debug-session.json
```

### Analyze signal transitions

```bash
cat > transitions.json << EOF
{
  "vcd_path": "sim.vcd",
  "queries": [
    {
      "type": "get_transitions",
      "signal": "TOP.reset",
      "time_range": {"start": 0, "end": 100}
    }
  ]
}
EOF

./target/release/waveform-debug transitions.json
```

## Spec Mining for Bug Localization

The tool now supports **LTL specification mining** based on the approach from ["RTL Bug Localization Through LTL Specification Mining" (MEMOCODE '19)](https://dl.acm.org/doi/10.1145/3359986.3361202).

1. Mine specifications from "golden" (passing) waveforms
2. Extract fine-grained LTL properties that capture normal behavior
3. Check properties against failing waveforms
4. Identify violations with temporal (when) and spatial (where) locality
5. Rank findings by violation time - earliest violations often point to root causes

### Supported LTL Templates

- Next `G(a → Xb)`: "a is always followed by b in the next cycle"
- Eventual `G(a → XFb)`: "a is eventually followed by b" (bounded)
- Until `G(a → X(aUb))`: "once a starts, it holds until b"
- Alternating: mutex + ordering properties

### Atomic Propositions

The tool constructs atomic propositions from signals:

**Basic**:
- 1-bit signal values
- Signal transitions: `$rose`, `$fell`, `$stable`, `$changed`

**State Transitions** (for multi-bit signals):
- Specific transitions: `state 0 → 1`
- General transitions: `any state → 0` (reset behavior)

### Usage Example

```json
{
  "vcd_path": "failing.vcd",
  "hints": {
    "golden_waveforms": [
      "passing_test1.vcd",
      "passing_test2.vcd"
    ],
    "focus_signals": ["*valid*", "*ready*"],
    "bug_timepoint": {"start": 1000, "end": 2000},
    "interfaces": [
      {
        "type": "ready_valid",
        "name": "cpu_to_cache",
        "ready": "icache.io_cpu_req_ready",
        "valid": "icache.io_cpu_req_valid"
      }
    ],
    "module_types": [
      {
        "type": "fifo",
        "name": "fetch_buffer",
        "wr_en": "fb.do_enq",
        "rd_en": "fb.do_deq",
        "full": "fb.full",
        "empty": "fb.empty"
      }
    ]
  }
}
```


---


- **Word-level specifications**: Value relationships, arithmetic invariants
- **X-propagation detection**: Identify uninitialized signal propagation
- **Data flow tracing**: Track data transformations through pipeline
- **Comparative analysis**: Diff failing vs passing waveforms
- **Custom assertions**: User-defined property templates
