//! Walk setup mode (contract section 11) against a Hub, the way the editor's two
//! buttons do: sign in by code, post the program as a setup post, post it again
//! with the same id (the same commit must come back), post it once more with one
//! comment line added (a new commit), then ask for the release review and print it.
//! Setup posts are never staged or sent; the release review never squashes.
//!
//! `setup_probe --hub URL --code 123456 --job J --operation OP1 --machine ID
//!  --intent "what you are doing" POSTED.nc`

use std::path::PathBuf;

use camcraft_nc_editor::Posted;
use camcraft_nc_editor::hub::{Hub, origin, post_id, release_ok, s, setup_ok, setup_request, sheet_request};
use serde_json::Value;

fn die(what: &str, e: impl std::fmt::Display) -> ! {
    eprintln!("{what}: {e}");
    std::process::exit(1)
}

fn main() {
    let (mut hub_url, mut code, mut job, mut op, mut machine, mut intent, mut path) =
        (None, None, None, None, None, None, None);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--hub" => hub_url = it.next(),
            "--code" => code = it.next(),
            "--job" => job = it.next(),
            "--operation" => op = it.next(),
            "--machine" => machine = it.next(),
            "--intent" => intent = it.next(),
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let (Some(url), Some(code), Some(job), Some(op), Some(machine), Some(intent), Some(path)) =
        (hub_url.as_deref().and_then(origin), code, job, op, machine, intent, path)
    else {
        eprintln!("usage: setup_probe --hub URL --code 123456 --job J --operation OP --machine ID --intent TEXT POSTED.nc");
        std::process::exit(2);
    };
    let posted = Posted::open(&path).unwrap_or_else(|e| die("open", e));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
    let mut hub = Hub::new(url, None).expect("client");
    let claimed = hub.claim(&code).unwrap_or_else(|e| die("claim", e));
    println!("claim: ok, expires {}", s(&claimed, "expires_utc"));

    let mut edited = posted.original.clone();
    edited.extend_from_slice(b"(SETUP PROBE EDIT)\n");
    let first_id = post_id(&posted.original);
    let mut commits: Vec<String> = Vec::new();
    for (label, bytes, id) in [
        ("setup post 1", &posted.original, first_id.clone()),
        ("same post again (same id)", &posted.original, first_id.clone()),
        ("edited post (new id)", &edited, post_id(&edited)),
    ] {
        let sheet = sheet_request(&name, bytes, Some(&job), None, None).unwrap_or_else(|e| die("request", e));
        let body = setup_request(&sheet, &job, &op, &machine, &intent, &id).unwrap_or_else(|e| die("checklist", e));
        let t0 = std::time::Instant::now();
        let doc = hub.setup_post(&body).unwrap_or_else(|e| die(label, e));
        setup_ok(&body, &doc).unwrap_or_else(|e| die(label, e));
        let setup = &doc["setup"];
        println!(
            "{label}: verdict {} in {:.1} s; kept {} commit {} posts {} warnings {}: {}",
            s(&doc, "verdict"),
            t0.elapsed().as_secs_f64(),
            setup.get("kept").unwrap_or(&Value::Null),
            s(setup, "commit"),
            setup.get("posts").unwrap_or(&Value::Null),
            setup.get("warnings").unwrap_or(&Value::Null),
            s(setup, "said"),
        );
        commits.push(s(setup, "commit").to_owned());
    }
    println!(
        "retry kept the same commit: {}; the edit made a new one: {}",
        commits[0] == commits[1],
        commits[2] != commits[1]
    );

    let t0 = std::time::Instant::now();
    let r = hub.setup_release(&job).unwrap_or_else(|e| die("release review", e));
    release_ok(&job, &r).unwrap_or_else(|e| die("release review", e));
    println!(
        "release review {} in {:.1} s: released {} head {}: {}",
        r.get("review").unwrap_or(&Value::Null),
        t0.elapsed().as_secs_f64(),
        r.get("released").unwrap_or(&Value::Null),
        s(&r, "head"),
        s(&r, "said")
    );
    for why in r.get("reasons").and_then(Value::as_array).into_iter().flatten() {
        println!("  reason: {}", why.as_str().unwrap_or_default());
    }
    if let Some(read) = r.get("read").filter(|x| x.is_object()) {
        let n = |k: &str| read.get(k).and_then(Value::as_array).map_or(0, Vec::len);
        println!(
            "  read {} state {}: {} · matches {} · hand edits {} · questions {} · notes {}",
            s(read, "id"),
            s(read, "state"),
            s(read, "said"),
            read.get("matches").unwrap_or(&Value::Null),
            n("hand_edits"),
            n("questions"),
            n("notes")
        );
    }
    for o in r.get("operations").and_then(Value::as_array).into_iter().flatten() {
        println!(
            "  op {} nc {} proven {} newest {}",
            s(o, "operation"),
            s(o, "nc_sha256").get(..12).unwrap_or_default(),
            o.get("proven").unwrap_or(&Value::Null),
            o.get("newest").unwrap_or(&Value::Null)
        );
    }
}
