#![forbid(unsafe_code)]
//! Adapter for plain-text output from the QNX SDK traceprinter utility.
//! This module does not directly parse proprietary .kev files.

use di_model::{TraceEvent, TraceWarning};
use std::collections::BTreeMap;
use std::io::{self, BufRead};

#[derive(Debug, Default)]
pub struct TraceParse {
    pub events: Vec<TraceEvent>,
    pub warnings: Vec<TraceWarning>,
    pub skipped_lines: usize,
    /// Raw kernel ticks per second, from the QNX trace header, when present.
    pub cycles_per_second: Option<u64>,
    pub cpu_count: Option<u16>,
    pub buffer_count_by_cpu: BTreeMap<u16, usize>,
    pub missing_buffers: u64,
}

pub fn parse_traceprinter<R: BufRead>(input: R) -> io::Result<TraceParse> {
    let mut result = TraceParse::default();
    let mut last_buffer_sequence: BTreeMap<u16, u64> = BTreeMap::new();

    for (index, line) in input.lines().enumerate() {
        let line = line?;
        let source_line = index + 1;
        let line = line.trim();

        if line.starts_with("t:0x") {
            match parse_event(line, source_line) {
                Some(event) => {
                    if event.class == "CONTROL" && event.name == "BUFFER" {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        let sequence = parts
                            .windows(3)
                            .find(|parts| parts[0] == "sequence" && parts[1] == "=")
                            .and_then(|parts| parts[2].trim_end_matches(',').parse::<u64>().ok());
                        if let Some(sequence) = sequence {
                            *result.buffer_count_by_cpu.entry(event.cpu).or_default() += 1;
                            if let Some(previous) = last_buffer_sequence.insert(event.cpu, sequence) {
                                if sequence > previous.saturating_add(1) {
                                    result.missing_buffers += sequence - previous - 1;
                                    result.warnings.push(TraceWarning {
                                        source_line,
                                        explanation: format!(
                                            "CPU {} trace buffer sequence gap: {} to {}",
                                            event.cpu, previous, sequence
                                        ),
                                    });
                                } else if sequence <= previous {
                                    result.warnings.push(TraceWarning {
                                        source_line,
                                        explanation: format!(
                                            "CPU {} non-increasing buffer sequence {} after {}",
                                            event.cpu, sequence, previous
                                        ),
                                    });
                                }
                            }
                        } else {
                            result.warnings.push(TraceWarning {
                                source_line,
                                explanation: "CONTROL:BUFFER lacks a parseable sequence number".to_owned(),
                            });
                        }
                    }
                    result.events.push(event);
                },
                None => result.warnings.push(TraceWarning {
                    source_line,
                    explanation: "Malformed traceprinter event".to_string(),
                }),
            }
        } else if let Some((key, value)) = line.split_once("::") {
            match key.trim() {
                "TRACE_CYCLES_PER_SEC" => {
                    match value.trim().parse::<u64>() {
                        Ok(rate) if rate > 0 => {
                            if result.cycles_per_second.is_some_and(|previous| previous != rate) {
                                result.warnings.push(TraceWarning {
                                    source_line,
                                    explanation: "Conflicting QNX kernel clock frequencies".to_owned(),
                                });
                            }
                            result.cycles_per_second = Some(rate);
                        },
                        _ => result.warnings.push(TraceWarning {
                            source_line,
                            explanation: "Invalid QNX kernel clock frequency".to_owned(),
                        }),
                    }
                }
                "TRACE_CPU_NUM" => {
                    match value.trim().parse::<u16>() {
                        Ok(cpus) if cpus > 0 => {
                            if result.cpu_count.is_some_and(|previous| previous != cpus) {
                                result.warnings.push(TraceWarning {
                                    source_line,
                                    explanation: "Conflicting QNX CPU counts".to_owned(),
                                });
                            }
                            result.cpu_count = Some(cpus);
                        },
                        _ => result.warnings.push(TraceWarning {
                            source_line,
                            explanation: "Invalid CPU count".to_owned(),
                        }),
                    }
                }
                _ => {}
            }
            result.skipped_lines += 1;
        } else if line.is_empty()
            || line.starts_with("--")
            || line.starts_with("TRACEPRINTER")
            || line.starts_with("TRACEPARSER")
        {
            result.skipped_lines += 1;
        } else if let Some(event) = result.events.last_mut() {
            // traceprinter can place event arguments on subsequent lines.
            for (key, value) in parse_fields(line) {
                if key == "pid" {
                    event.pid = parse_number(&value).or(event.pid);
                }
                if key == "tid" {
                    event.tid = parse_number(&value).or(event.tid);
                }
                event.fields.push((key, value));
            }
        } else {
            result.skipped_lines += 1;
        }
    }

    Ok(result)
}

fn parse_event(line: &str, source_line: usize) -> Option<TraceEvent> {
    let (clock, after_clock) = line.strip_prefix("t:0x")?.split_once(" CPU:")?;
    let clock_ticks = u64::from_str_radix(clock, 16).ok()?;
    let cpu_text = after_clock.split_whitespace().next()?;
    let cpu = cpu_text.parse::<u16>().ok()?;
    let remaining = after_clock[cpu_text.len()..].trim_start();
    let (class, rest) = remaining.split_once(':')?;
    let class = class.trim();
    if class.is_empty() {
        return None;
    }

    let mut parts = rest.trim().splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or_default().trim().to_string();
    if name.is_empty() {
        return None;
    }
    let fields = parse_fields(parts.next().unwrap_or_default());
    let pid = fields
        .iter()
        .find(|(key, _)| key == "pid")
        .and_then(|(_, value)| parse_number(value));
    let tid = fields
        .iter()
        .find(|(key, _)| key == "tid")
        .and_then(|(_, value)| parse_number(value));

    Some(TraceEvent {
        source_line,
        clock_ticks,
        cpu,
        class: class.to_string(),
        name,
        pid,
        tid,
        fields,
    })
}

fn parse_fields(input: &str) -> Vec<(String, String)> {
    input
        .split_whitespace()
        .filter_map(|word| {
            let (key, value) = word.split_once(':')?;
            if key.is_empty() || value.is_empty() {
                None
            } else {
                Some((key.to_string(), value.to_string()))
            }
        })
        .collect()
}

fn parse_number(value: &str) -> Option<u32> {
    if let Some(hex) = value.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u32>().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qnx_thread_event_keeps_original_line_and_ticks() {
        let data = "TRACEPRINTER version 0.99\n-- KERNEL EVENTS --\nt:0x4f86735e CPU:00 THREAD  :THREADY       pid:1511472 tid:1\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert!(result.warnings.is_empty());
        assert_eq!(result.events.len(), 1);
        let event = &result.events[0];
        assert_eq!(event.source_line, 3);
        assert_eq!(event.clock_ticks, 0x4f86735e);
        assert_eq!(event.class, "THREAD");
        assert_eq!(event.name, "THREADY");
        assert_eq!(event.pid, Some(1511472));
        assert_eq!(event.tid, Some(1));
    }

    #[test]
    fn multiline_arguments_are_attached_to_previous_event() {
        let data = "t:0x100 CPU:01 PROCESS :PROCCREATE_NAME\n  ppid:0\n  pid:1\n  name:procnto-smp-instr\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert_eq!(result.events[0].pid, Some(1));
        assert_eq!(result.events[0].fields.len(), 3);
    }

    #[test]
    fn reads_real_qnx_8_trace_header_and_curated_events() {
        let data = include_str!("../../../fixtures/traceprinter/qnx8-20261119-reduced.txt");
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert!(result.warnings.is_empty());
        assert_eq!(result.cycles_per_second, Some(1497738392));
        assert_eq!(result.cpu_count, Some(2));
        assert_eq!(result.events.len(), 12);
    }

    #[test]
    fn detects_kernel_buffer_sequence_gaps() {
        let data = "t:0x1 CPU:00 CONTROL :BUFFER sequence = 1, num_events = 100\n\\
                    t:0x2 CPU:00 CONTROL :BUFFER sequence = 3, num_events = 100\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert_eq!(result.missing_buffers, 1);
        assert_eq!(result.warnings.len(), 1);
        assert_eq!(result.buffer_count_by_cpu.get(&0), Some(&2));
    }

    #[test]
    fn empty_event_name_and_corrupt_control_buffer_are_not_silently_skipped() {
        let data = "t:0x10 CPU:00 THREAD:    \n                    t:0x11 CPU:00 CONTROL:BUFFER sequence = bogus\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert_eq!(result.warnings.len(), 2);
        assert!(result.warnings[1].explanation.contains("BUFFER"));
    }

    #[test]
    fn conflicting_frequency_and_cpu_headers_are_warnings() {
        let data = "TRACE_CYCLES_PER_SEC:: 100\nTRACE_CYCLES_PER_SEC:: 200\n\
                    TRACE_CPU_NUM:: 2\nTRACE_CPU_NUM:: 4\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert_eq!(result.warnings.len(), 2);
        assert!(result.warnings[0].explanation.contains("Conflicting"));
    }

    #[test]
    fn malformed_timestamp_is_reported() {
        let data = "t:0xGG CPU:00 THREAD:THRUNNING pid:2 tid:1\n";
        let result = parse_traceprinter(data.as_bytes()).unwrap();
        assert_eq!(result.events.len(), 0);
        assert_eq!(result.warnings.len(), 1);
    }
}