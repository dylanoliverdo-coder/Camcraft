//! Provenance: offline plate benchmark. Exact axial surfaces and drawing text in,
//! ordered CamCraft MCP requests out. Never executes, posts or grades a job.
#[path = "blind/mod.rs"]
mod plate;
use serde_json::json;

fn main() {
    let result = serde_json::from_reader::<_, Vec<plate::Input>>(std::io::stdin().lock());
    match result {
        Ok(rows) => {
            for input in rows {
                let out =
                    plate::plan(input).unwrap_or_else(|question| json!({"question":question}));
                println!("{}", out);
            }
        }
        Err(e) => {
            eprintln!("Invalid plate facts: {e}");
            std::process::exit(2)
        }
    }
}
