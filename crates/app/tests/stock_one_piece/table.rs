//! Each job posts byte for byte the program of `main`, or it is held and names the two
//! materials. `jobs_on_main.txt` is the output of this file on a build of `main`:
//! `cargo test -p camcraft-app --test files_s stock_one_piece::table -- --nocapture`, its JOB lines. When the
//! Fanuc post itself changes, make it again.
//! Provenance: our own tests.

use super::{jobs, oracle};

/// One line for a job: its name, the S and F words and a number for the whole text of the program,
/// or the refusal.
pub fn line(name: &str, program: &Result<String, String>) -> String {
    match program {
        Ok(text) => format!("{name} | {} | {:016x}", super::doc::words(text), sum(text)),
        Err(why) => format!("{name} | HELD {}", why.replace('\n', " ")),
    }
}

fn sum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn each_job_posts_as_on_main_or_is_held() {
    let main: Vec<&str> = include_str!("jobs_on_main.txt").lines().collect();
    let (mut wrong, mut held, mut same, mut unknown) = (Vec::new(), 0, 0, 0);
    let jobs = jobs::all();
    let names: Vec<&str> = jobs.iter().map(|(n, _)| n.as_str()).collect();
    for (name, d) in &jobs {
        let program = d.program();
        println!("JOB {}", line(name, &program));
        // A block beside the others has no job of the same shape: what the check says is compared by its words.
        let pairs = oracle::pairs(d).unwrap_or_else(|| {
            unknown += 1;
            let pieces = camcraft_app::stock_one_piece::pieces(&d.w);
            pieces.iter().flat_map(|p| p.differing().into_iter().filter_map(|s| Some((s.setup.clone(), p.against(s)?.setup.clone())))).collect()
        });
        println!("PAIR {name} | {pairs:?}");
        if pairs.is_empty() {
            same += 1;
            if !main.contains(&line(name, &program).as_str()) {
                wrong.push(format!("not as main: {}", line(name, &program)));
            }
            continue;
        }
        held += 1;
        let ways = |why: &str| why.contains("one piece, ") && why.contains(" materials: ") && why.contains("Mild steel") && why.contains("Brass") && why.contains(" - state ");
        let names_both = |why: &str| pairs.iter().all(|(s, of)| why.contains(s.as_str()) && why.contains(of.as_str()));
        if !program.as_ref().is_err_and(|why| ways(why) && names_both(why)) {
            wrong.push(format!("not held for {pairs:?}: {}", line(name, &program)));
        }
    }
    println!("held {held}, as main {same}, not measured {unknown}");
    assert!(unknown < 12, "{unknown}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(main.len(), names.len(), "a job without a line of main: {names:#?}");
    assert!(held >= 10 && same >= 20, "held {held}, as main {same}");
}
