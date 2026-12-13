//! Provenance: local step-zero CLI over the same in-memory planning API.
use camcraft_plan::{Graph, Pick, State};
use serde_json::Value;
use std::{env, fs};
fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let usage = "plan RULES JOB options|pick|why-not|best|replay [side:0 feature:1 tool:2 ...]";
    let mut read = || fs::read(args.next().ok_or(usage)?).map_err(|e| e.to_string());
    let rules = serde_json::from_slice(&read()?).map_err(|e| e.to_string())?;
    let job = serde_json::from_slice(&read()?).map_err(|e| e.to_string())?;
    let cmd = args.next().ok_or(usage)?;
    let mut picks = Vec::new();
    for arg in args {
        let (k, i) = arg.split_once(':').ok_or(usage)?;
        let i = i.parse::<usize>().map_err(|_| usage)?;
        picks.push(match k {
            "side" => Pick::Side(i),
            "feature" => Pick::Feature(i),
            "tool" => Pick::Tool(i),
            _ => return Err(usage.into()),
        });
    }
    let question = if cmd == "why-not" {
        Some(picks.pop().ok_or(usage)?)
    } else {
        None
    };
    let mut g = Graph::build(job, rules)?;
    let mut state = State::default();
    for p in picks {
        state = g.pick(state, p)?
    }
    let value: Value = match cmd.as_str() {
        "options" | "pick" => g.options(state),
        "why-not" => g.why_not(state, question.ok_or(usage)?)?,
        "best" => g.best(state),
        "replay" if state == State::default() => g.replay()?,
        _ => return Err(usage.into()),
    };
    println!("{value}");
    Ok(())
}
