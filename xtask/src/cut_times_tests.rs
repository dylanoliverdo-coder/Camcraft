//! Pins the cut-time record (#5347): the file format, the pairing of start and end, the table for
//! the release PR body, the three-hour threshold, and the timestamp form.
use crate::cut_times::{
    fmt_duration, line, parse, parse_duration, report, spans, stamp, step_sum, table, total, Event,
    Kind, Span, THRESHOLD,
};

fn ev(kind: Kind, step: &str, at: u64) -> Event {
    Event { kind, step: step.into(), at }
}

#[test]
fn a_record_line_round_trips_and_a_bad_line_is_refused_by_number() {
    let text = line(Kind::Start, "cut list", 1_764_676_800);
    let events = parse(&text).expect("the line parses");
    assert_eq!(events, vec![ev(Kind::Start, "cut list", 1_764_676_800)]);
    for (text, named) in [
        ("start\tcut list", "line 1"),
        ("begin\tcut list\t1", "'begin' is not start or end"),
        ("start\tcut list\tsoon", "'soon' is not a whole number"),
        ("start\tcut\tlist\t1", "line 1"),
    ] {
        let err = parse(text).expect_err(text);
        assert!(err.contains(named), "{text}: {err}");
    }
    assert_eq!(parse("").expect("empty"), vec![]);
}

#[test]
fn start_and_end_pair_by_step_and_a_double_start_is_refused() {
    let events = vec![
        ev(Kind::Start, "cut list", 100),
        ev(Kind::Start, "gate", 200),
        ev(Kind::End, "cut list", 160),
        ev(Kind::End, "gate", 500),
    ];
    let (closed, open) = spans(&events).expect("paired");
    assert_eq!(closed.len(), 2);
    assert_eq!(closed[0], Span { step: "cut list".into(), start: 100, end: 160 });
    assert_eq!(closed[1].secs(), 300);
    assert!(open.is_empty());
    let err = spans(&[ev(Kind::Start, "gate", 1), ev(Kind::Start, "gate", 2)]).expect_err("twice");
    assert!(err.contains("'gate' started twice"), "{err}");
    let err = spans(&[ev(Kind::End, "gate", 2)]).expect_err("no start");
    assert!(err.contains("'gate' ended without a start"), "{err}");
}

#[test]
fn an_open_step_is_named_and_the_total_covers_the_closed_steps() {
    let events = vec![ev(Kind::Start, "gate", 60), ev(Kind::Start, "tag", 90)];
    let (closed, open) = spans(&events).expect("open");
    assert!(closed.is_empty());
    assert_eq!(open, vec!["gate".to_string(), "tag".to_string()]);
    let text = table(&closed, &open);
    assert!(text.contains("| gate | | open | - |"), "{text}");
    assert!(text.contains("| **Total** | | | **0s (steps still open)** |"), "{text}");
}

#[test]
fn the_table_names_each_step_and_the_total() {
    let closed = vec![
        Span { step: "cut list".into(), start: 1_764_676_800, end: 1_764_676_800 + 1_500 },
        Span { step: "gate".into(), start: 1_764_678_300, end: 1_764_678_300 + 7_800 },
    ];
    let text = table(&closed, &[]);
    assert!(text.starts_with("| Step | Start (UTC) | End (UTC) | Duration |\n"), "{text}");
    assert!(text.contains("| cut list | 2025-12-02T12:00:00Z | 2025-12-02T12:25:00Z | 25m 0s |"), "{text}");
    assert!(text.contains("| gate | 2025-12-02T12:25:00Z | 2025-12-02T14:35:00Z | 2h 10m |"), "{text}");
    assert!(text.contains("| **Total** | | | **2h 35m** |"), "{text}");
    assert_eq!(total(&closed), 9_300);
}

#[test]
fn the_report_names_the_slow_steps_only_over_the_three_hour_limit() {
    let short = vec![Span { step: "gate".into(), start: 0, end: THRESHOLD }];
    let text = report(&short, &[], THRESHOLD);
    assert!(text.contains("The cut is under the limit"), "{text}");
    assert!(!text.contains("slowest"), "{text}");

    let long = vec![
        Span { step: "cut list".into(), start: 0, end: 600 },
        Span { step: "gate".into(), start: 600, end: 600 + 9_000 },
        Span { step: "tag".into(), start: 9_600, end: 9_600 + 1_800 },
    ];
    let text = report(&long, &[], THRESHOLD);
    assert!(text.contains("The cut is over the limit"), "{text}");
    let gate = text.find("- gate: 2h 30m").expect("the gate is named");
    let tag = text.find("- tag: 30m 0s").expect("the tag is named");
    let list = text.find("- cut list: 10m 0s").expect("the cut list is named");
    assert!(gate < tag && tag < list, "slowest first: {text}");

    let gapped = vec![
        Span { step: "cut list".into(), start: 0, end: 600 },
        Span { step: "gate".into(), start: 10_000, end: 11_000 },
    ];
    assert_eq!(total(&gapped), 11_000);
    assert_eq!(step_sum(&gapped), 1_600);
    let gapped_report = report(&gapped, &[], THRESHOLD);
    assert!(gapped_report.contains("The cut is over the limit"), "{gapped_report}");
    let gapped_table = table(&gapped, &[]);
    assert!(gapped_table.contains("| **Total** | | | **3h 3m** |"), "{gapped_table}");
    assert!(gapped_table.contains("| **Step sum** | | | **26m 40s** |"), "{gapped_table}");
}

#[test]
fn a_duration_is_hours_minutes_or_seconds() {
    assert_eq!(parse_duration("3h").expect("3h"), 10_800);
    assert_eq!(parse_duration("30m").expect("30m"), 1_800);
    assert_eq!(parse_duration("45s").expect("45s"), 45);
    for bad in ["3", "", "3 d", "3H", "-1h", "h"] {
        assert!(parse_duration(bad).is_err(), "{bad} is refused");
    }
    assert_eq!(fmt_duration(0), "0s");
    assert_eq!(fmt_duration(42), "42s");
    assert_eq!(fmt_duration(90), "1m 30s");
    assert_eq!(fmt_duration(1_500), "25m 0s");
    assert_eq!(fmt_duration(7_800), "2h 10m");
    assert_eq!(fmt_duration(THRESHOLD), "3h");
}

#[test]
fn a_stamp_is_rfc_3339_in_utc() {
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(stamp(1_764_676_800), "2025-12-02T12:00:00Z");
    assert_eq!(stamp(1_764_676_800 + 3_661), "2025-12-02T13:01:01Z");
}

#[test]
fn run_appends_start_and_end_and_prints_the_table() {
    let path = std::env::temp_dir().join(format!("camcraft-cut-times-{}.tsv", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let root = std::env::temp_dir();
    let file = path.to_string_lossy().to_string();
    let start = vec!["--file".to_string(), file.clone(), "start".to_string(), "cut".to_string(), "list".to_string()];
    assert_eq!(crate::cut_times::run(&root, &start).expect("start"), 0);
    let end_args = vec!["--file".to_string(), file.clone(), "end".to_string(), "cut".to_string(), "list".to_string()];
    assert_eq!(crate::cut_times::run(&root, &end_args).expect("end"), 0);
    let again = vec!["--file".to_string(), file.clone(), "end".to_string(), "cut".to_string(), "list".to_string()];
    let err = crate::cut_times::run(&root, &again).expect_err("end twice");
    assert!(err.contains("ended without a start"), "{err}");
    let text = vec!["--file".to_string(), file.clone(), "table".to_string()];
    assert_eq!(crate::cut_times::run(&root, &text).expect("table"), 0);
    let report = vec![
        "--file".to_string(),
        file.clone(),
        "--threshold".to_string(),
        "1s".to_string(),
        "report".to_string(),
    ];
    assert_eq!(crate::cut_times::run(&root, &report).expect("report"), 0);
    let report_after = vec![
        "report".to_string(),
        "--threshold".to_string(),
        "1s".to_string(),
        "--file".to_string(),
        file.clone(),
    ];
    assert_eq!(crate::cut_times::run(&root, &report_after).expect("report options after subcommand"), 0);
    let table_after = vec!["table".to_string(), "--file".to_string(), file.clone()];
    assert_eq!(crate::cut_times::run(&root, &table_after).expect("table options after subcommand"), 0);
    let unknown_after = vec!["report".to_string(), "--unknown".to_string()];
    assert!(crate::cut_times::run(&root, &unknown_after).is_err());
    let extra_pos = vec!["table".to_string(), "extra".to_string()];
    assert!(crate::cut_times::run(&root, &extra_pos).is_err());
    let _ = std::fs::remove_file(&path);
}
