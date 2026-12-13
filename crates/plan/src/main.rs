//! Provenance: local options CLI over the same in-memory planning API.
use camcraft_plan::{Graph, Pick, State};
use serde_json::Value;
use std::{env, fs};
fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let usage = "plan RULES JOB options|pick|why-not|best|replay|recognize|compare|coverage|expand|profiles|next|moves|audit-moves|remaining|compare-stock|recesses|loads [observations.json or side:0 feature:1 tool:2 ...]";
    let mut read = || fs::read(args.next().ok_or(usage)?).map_err(|e| e.to_string());
    let data = read()?;
    let mut rules: camcraft_plan::Policy =
        serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if let Some(path) =
        env::var_os("PREFLOOR_HOLE_RULES").or_else(|| env::var_os("CAMCRAFT_HOLE_RULES"))
    {
        let raw = fs::read(path).map_err(|e| e.to_string())?;
        let contract: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        rules.shared = Some(
            serde_json::from_value(contract["global_rules"]["sizing"].clone())
                .map_err(|e| e.to_string())?,
        );
    }

    let raw = read()?;
    let cmd = args.next().ok_or(usage)?;
    if cmd == "recesses" {
        let q: camcraft_plan::recess::Query =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        println!(
            "{}",
            serde_json::to_value(q.pairs()?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if cmd == "expand" {
        let views: Vec<camcraft_plan::operations::View> =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        println!("{}", camcraft_plan::operations::expand(&views)?);
        return Ok(());
    }
    if cmd == "compare-stock" {
        let job: camcraft_plan::stock_compare::Check =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let source = std::fs::File::open(args.next().ok_or("missing reference mesh")?)
            .map_err(|e| e.to_string())?;
        let size = source.metadata().map_err(|e| e.to_string())?.len();
        println!("{}", job.run(std::io::BufReader::new(source), size)?);
        return Ok(());
    }
    if cmd == "remaining" {
        let program: camcraft_plan::remaining::Prefix =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        println!("{}", serde_json::json!(program.replay()?));
        return Ok(());
    }
    if cmd == "moves" || cmd == "audit-moves" {
        let queries: Vec<camcraft_plan::moves::Question> =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let menus = queries
            .iter()
            .map(|q| {
                if cmd == "moves" {
                    q.menu(&rules.order_checks)
                } else {
                    q.audit(&rules.order_checks)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        println!("{}", serde_json::json!(menus));
        return Ok(());
    }
    if cmd == "loads" {
        let body: camcraft_plan::load::Body =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        println!(
            "{}",
            serde_json::to_value(body.loads(&rules.vise)?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if cmd == "profiles" {
        let jobs: Vec<camcraft_plan::profiles::Profile> =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let results: Result<Vec<_>, _> = jobs.iter().map(|p| p.witnesses()).collect();
        println!(
            "{}",
            serde_json::to_value(results?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if cmd == "coverage" {
        let jobs: Vec<camcraft_plan::coverage::Work> =
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let results: Result<Vec<_>, _> = jobs.iter().map(|work| work.measure()).collect();
        println!(
            "{}",
            serde_json::to_value(results?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if cmd == "recognize" {
        let faces = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        println!("{}", camcraft_plan::recognition::recognize(faces));
        return Ok(());
    }
    let job = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let mut g = Graph::build(job, rules)?;
    if cmd == "next" {
        let data = fs::read(args.next().ok_or(usage)?).map_err(|e| e.to_string())?;
        let request = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        println!("{}", g.next_steps(request)?);
        return Ok(());
    }
    if cmd == "compare" {
        let observed = fs::read(args.next().ok_or(usage)?).map_err(|e| e.to_string())?;
        let rows: Vec<camcraft_plan::Observation> =
            serde_json::from_slice(&observed).map_err(|e| e.to_string())?;
        println!("{}", g.compare(&rows)?);
        return Ok(());
    }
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

    let (state, checks) = g.plan(&picks)?;
    let mut value: Value = match cmd.as_str() {
        "options" | "pick" => g.options(state),
        "why-not" => g.why_not(state, question.ok_or(usage)?)?,
        "best" => g.best(state),
        "replay" if state == State::default() => g.replay()?,
        _ => return Err(usage.into()),
    };
    value["plan_checks"] = serde_json::json!(checks);
    println!("{value}");
    Ok(())
}
