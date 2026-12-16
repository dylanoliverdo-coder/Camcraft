//! Walk the editor's Hub calls from a terminal, with the same code the window
//! runs: claim a six-digit code, check a posted program, read its sheet's timer.
//! It never starts or ends a timer. `--release` (needs `--job`) sends the post to
//! the job's cart instead of only checking it; with several `--job`, to each in
//! turn on one sign-in. Lab use:
//! `cargo run -p camcraft-nc-editor --example hub_probe -- --hub http://127.0.0.1:PORT --code 123456 C:\path\O21.nc`

use std::path::PathBuf;

use camcraft_nc_editor::Posted;
use camcraft_nc_editor::hub::{Hub, answer_ok, cart_request, origin, s, sheet_request};
use serde_json::Value;

fn main() {
    let mut hub_url = None;
    let mut code = None;
    let mut path = None;
    let mut jobs: Vec<String> = Vec::new();
    let mut release = false;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--hub" => hub_url = it.next(),
            "--code" => code = it.next(),
            "--job" => jobs.extend(it.next()),
            "--release" => release = true,
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let (Some(url), Some(code), Some(path)) = (hub_url.as_deref().and_then(origin), code, path) else {
        eprintln!("usage: hub_probe --hub URL --code 123456 [--job J] POSTED.nc");
        std::process::exit(2);
    };
    let posted = Posted::open(&path).unwrap_or_else(|e| {
        eprintln!("open: {e}");
        std::process::exit(2)
    });
    let mut hub = Hub::new(url, None).expect("client");
    let claimed = hub.claim(&code).unwrap_or_else(|e| {
        eprintln!("claim: {e}");
        std::process::exit(1)
    });
    println!("claim: ok, expires {}", s(&claimed, "expires_utc"));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let first = jobs.first().cloned();
    let runs: Vec<Option<String>> = if release { jobs.into_iter().map(Some).collect() } else { vec![first] };
    for job in runs {
    if release {
        println!("== release under job {}", job.as_deref().unwrap_or(""));
    }
    let body = sheet_request(name, &posted.original, job.as_deref(), None, None).unwrap_or_else(|e| {
        eprintln!("request: {e}");
        std::process::exit(2)
    });
    let t0 = std::time::Instant::now();
    let body = if release {
        cart_request(&body, job.as_deref().unwrap_or("")).unwrap_or_else(|e| {
            eprintln!("release: {e}");
            std::process::exit(2)
        })
    } else {
        body
    };
    let answer = if release { hub.cart(&body) } else { hub.setup_sheet(&body) };
    let doc = answer.unwrap_or_else(|e| {
        eprintln!("setup sheet: {e}");
        std::process::exit(1)
    });
    if let Err(e) = answer_ok(&body, &doc) {
        eprintln!("setup sheet: {e}");
        std::process::exit(1)
    }
    println!("setup sheet: {} in {:.1} s: {}", s(&doc, "verdict"), t0.elapsed().as_secs_f64(), s(&doc, "said"));
    if let Some(c) = doc.get("cart").filter(|c| c.is_object()) {
        println!(
            "cart: kept {} released {} job {} record {}: {}",
            c.get("kept").unwrap_or(&Value::Null),
            c.get("released").unwrap_or(&Value::Null),
            s(c, "job"),
            s(c, "record"),
            s(c, "said")
        );
    }
    for g in doc.get("gates").and_then(Value::as_array).into_iter().flatten() {
        println!("  gate {}: {}", s(g, "id"), s(g, "state"));
    }
    let Some(t) = doc.get("timer").filter(|t| t.is_object()) else {
        println!("timer: none in the answer");
        continue;
    };
    println!("timer key: part {} revision {} group {} program {}", s(t, "part"), s(t, "revision"), s(t, "group"), s(t, "program"));
    match hub.timer(s(t, "part"), s(t, "revision"), s(t, "group")) {
        Ok(block) => {
            let machines = block.get("machines").and_then(Value::as_array).map_or(0, Vec::len);
            let runs = block.get("runs").and_then(Value::as_array).map_or(0, Vec::len);
            println!("timer: {} machines, {} runs, schema {}", machines, runs, s(&block, "schema"));
        }
        Err(e) => {
            eprintln!("timer: {e}");
            std::process::exit(1)
        }
    }
    }
}
