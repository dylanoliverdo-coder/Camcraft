//! Provenance: offline plate benchmark. Exact axial surfaces and drawing text in,
//! ordered CamCraft MCP requests out. Never executes, posts or grades a job.
#[path = "blind/placed/mod.rs"]
mod placed;
#[path = "blind/mod.rs"]
mod plate;
use serde_json::json;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--placed") {
        let rows: Vec<placed::Input> = serde_json::from_reader(std::io::stdin().lock())
            .unwrap_or_else(|_| {
                eprintln!("Invalid placed facts");
                std::process::exit(2)
            });
        for row in rows {
            println!("{}", placed::plan(row));
        }
        return;
    }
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
