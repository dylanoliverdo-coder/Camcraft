//! Pins `cargo xtask boundary` (#6886): what counts (code only, production only), the five classes, the
//! baseline file, the verdict (a deliberate rise fails, a fall asks to lower) and its place in quick.
//! Provenance: our own layering law (docs/process/code.md "Dependencies"), #6886.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::counter::{self, Patterns};
use super::*;
use crate::quick::{self, Diff, Quick};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn new() -> Fixture {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("xtask-boundary-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Fixture(root)
    }
    fn w(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("fixture dir");
        std::fs::write(p, text).expect("fixture file");
    }
    fn baseline(&self) -> String {
        std::fs::read_to_string(self.0.join(BASELINE)).expect("baseline")
    }
}

fn counts(rel: &str, text: &str) -> [usize; 5] {
    let p = Patterns::new().expect("patterns");
    let h = counter::count(rel, &counter::parse(text, &p).code, &p);
    [h[0].len(), h[1].len(), h[2].len(), h[3].len(), h[4].len()]
}

/// A production tree with one hit of each class, and test code that names every class too.
fn tree(fx: &Fixture) {
    fx.w(
        "crates/ui/src/lib.rs",
        "use flecs_ecs::prelude::*;\nmod panel;\n#[cfg(test)]\nmod panel_check;\n#[cfg(test)]\n#[path = \"odd/where.rs\"]\nmod where_tests;\n",
    );
    fx.w("crates/ui/src/panel.rs", "pub fn f(s: &mut S) {\n    s.history.execute(&s.world, Cmd);\n    app::units::set(&s.world, U);\n}\n");
    fx.w("crates/ui/src/panel_check.rs", "fn t() { flecs_ecs::x(); s.history.execute(w, c); }\n");
    fx.w("crates/ui/src/panel_check/deep.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/odd/where.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/egui_app/tests/main.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/save_tests.rs", "fn t() { std::fs::write(p, b); }\n");
    fx.w("crates/app/src/cli.rs", "fn save() { std::fs::write(p, b).ok(); }\n");
    fx.w("crates/app/src/client.rs", "fn other() { std::fs::write(p, b).ok(); }\n");
    fx.w("crates/app/src/posting_cli_opts.rs", "use flecs_ecs::x;\n");
    fx.w("crates/app/src/mcp/post.rs", "fn p(w: &World) { cmd.apply(&w); cmd.invert(&w); }\n");
    fx.w("crates/app/src/script/mod.rs", "fn s(h: &mut History) { h.execute_ephemeral(w, c); }\n");
    fx.w("crates/app/src/model.rs", "use flecs_ecs::x; // not a front end\n");
}

#[test]
fn comments_strings_and_test_items_do_not_count() {
    let text = "// flecs_ecs in a comment\n/* flecs_ecs\n block */ fn a() {}\nconst S: &str = \"flecs_ecs history.execute(\";\n\
                const R: &str = r#\"fs::write(\"#;\n#[cfg(test)]\nmod tests {\n    use flecs_ecs::x;\n    fn t() { std::fs::write(p, b); }\n}\n\
                #[test]\nfn one() {\n    history.execute(w, c);\n}\n#[cfg(all(test, unix))]\nuse flecs_ecs::y;\nfn real() { units::set(w, u); }\n";
    assert_eq!(counts("crates/ui/src/a.rs", text), [0, 1, 0, 0, 0]);
    // `cfg(not(test))` is production code.
    assert_eq!(counts("crates/ui/src/a.rs", "#[cfg(all(not(test), unix))]\nuse flecs_ecs::y;\n"), [1, 0, 0, 0, 0]);
}

#[test]
fn each_class_counts_its_own_sites() {
    let text = "use flecs_ecs::prelude::*; use flecs_ecs::World;\nfn f() {\n    self.history\n        .execute(&w, c);\n    history().execute(&w, c);\n\
                h.execute_ephemeral(&w, c);\n    runner.execute(&w);\n    model::clear_named(w, n);\n    app::machine::set(w, m);\n    theme_set(w, t);\n    self.set_document_work_offset(s);\n\
                set(w, x);\n    std::fs::write(p, b);\n    fs::write(p, b);\n    File::create(p);\n    cmd.apply(&w);\n    cmd.invert(&mut w);\n    v.apply(w);\n}\n\
                pub fn color_vision_set(w: &World) {}\n";
    // flecs_ecs is one line (two names); execute: chain over two lines, history(), ephemeral; not `runner.execute`.
    assert_eq!(counts("crates/ui/src/a.rs", text), [1, 3, 3, 3, 2]);
    // A commands/ directory may apply and invert; the dispatcher may execute.
    assert_eq!(counts("crates/ui/src/commands/a.rs", text)[4], 0);
    assert_eq!(counts(counter::DISPATCHER, text)[2], 0);
}

#[test]
fn test_only_files_are_found_by_name_declaration_path_and_directory() {
    let fx = Fixture::new();
    tree(&fx);
    let (now, hits) = measure(&fx.0).expect("measure");
    let files: Vec<&str> = hits.iter().map(|(f, _)| f.as_str()).collect();
    // Scanned: ui lib + panel, mcp, script, and each top-level `cli*.rs` (cli.rs, client.rs). Not: the
    // test files, posting_cli_opts.rs, model.rs.
    assert_eq!(files, ["crates/app/src/cli.rs", "crates/app/src/client.rs", "crates/app/src/mcp/post.rs", "crates/app/src/script/mod.rs", "crates/ui/src/lib.rs", "crates/ui/src/panel.rs"]);
    assert_eq!(now, [1, 1, 2, 2, 2]);
}

#[test]
fn baseline_parses_each_class_once() {
    let ok = render_baseline(&[1, 2, 3, 4, 5]);
    assert_eq!(parse_baseline(&ok), Ok([1, 2, 3, 4, 5]));
    let without_last = ok.replace("raw_apply_invert 5\n", "");
    assert!(parse_baseline(&without_last).unwrap_err().contains("raw_apply_invert is missing"));
    assert!(parse_baseline(&format!("{ok}fs_writes 4\n")).unwrap_err().contains("given twice"));
    assert!(parse_baseline(&format!("{ok}other 1\n")).unwrap_err().contains("unknown class"));
    assert!(parse_baseline(&ok.replace("fs_writes 4", "fs_writes four")).unwrap_err().contains("expected"));
}

#[test]
fn a_rise_fails_and_a_fall_asks_to_lower() {
    let (lines, code) = compare(&[1, 2, 3, 4, 5], &[1, 2, 3, 4, 5]);
    assert_eq!(code, 0);
    assert!(lines.iter().all(|l| l.ends_with(" ok")), "{lines:?}");
    let (lines, code) = compare(&[1, 2, 4, 3, 5], &[1, 2, 3, 4, 5]);
    assert_eq!(code, 1);
    assert!(lines[2].contains("RISE 3 -> 4: FAIL"), "{lines:?}");
    assert!(lines[3].contains("fell 4 -> 3: lower the baseline"), "{lines:?}");
}

#[test]
fn a_deliberate_rise_in_the_tree_fails_the_command() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 1, 2, 2, 2]));
    assert_eq!(run(&fx.0, &[]), Ok(0));
    // A new world write from a panel: the deny-list class rises.
    fx.w("crates/ui/src/panel2.rs", "fn g() { app::post_source::reset(w); }\n");
    assert_eq!(run(&fx.0, &[]), Ok(1));
    // --lower never writes a rise.
    let before = fx.baseline();
    assert_eq!(run(&fx.0, &["--lower".into()]), Ok(1));
    assert_eq!(fx.baseline(), before);
}

#[test]
fn a_fall_passes_and_lower_writes_only_the_fall() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 3, 2, 2, 2]));
    assert_eq!(run(&fx.0, &[]), Ok(0));
    assert!(fx.baseline().contains("deny_list_calls 3"));
    assert_eq!(run(&fx.0, &["--lower".into()]), Ok(0));
    assert_eq!(parse_baseline(&fx.baseline()), Ok([1, 1, 2, 2, 2]));
    assert!(run(&fx.0, &["--bogus".into()]).is_err());
    std::fs::remove_file(fx.0.join(BASELINE)).expect("rm");
    assert!(run(&fx.0, &[]).unwrap_err().contains("cannot read"));
}

#[test]
fn the_checked_in_baseline_matches_the_tree() {
    // The workspace itself: the baseline parses and no class is above it (the gate step's own check).
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let base = parse_baseline(&std::fs::read_to_string(root.join(BASELINE)).expect("checked-in baseline")).expect("parse");
    let (now, _) = measure(root).expect("measure");
    assert_eq!(compare(&now, &base).1, 0, "{:?}", compare(&now, &base).0);
}

#[test]
fn quick_runs_the_step_when_a_count_can_move() {
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    for f in ["crates/ui/src/a.rs", "crates/app/src/mcp/x.rs", "crates/app/src/cli_ui.rs", "crates/app/src/script/a.rs", BASELINE, "xtask/src/boundary_counter.rs"] {
        assert!(touched(&s(&[f])).is_some(), "{f}");
    }
    for f in ["crates/app/src/model.rs", "crates/app/src/mcp_x.rs", "crates/app/src/cli/x.rs", "crates/ui/tests/a.rs", "AGENTS.md"] {
        assert!(touched(&s(&[f])).is_none(), "{f}");
    }
    let fx = Fixture::new();
    tree(&fx);
    let changed = s(&["crates/app/src/mcp/post.rs"]);
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let before = |_: &str| -> Option<String> { None };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &before };
    let Ok(Quick::Plan(p)) = quick::plan(&fx.0, &diff, false) else { panic!("quick plan") };
    let last = p.steps.last().expect("a step");
    assert_eq!((last.name.as_str(), last.internal, last.args.len()), (NAME, true, 0));
    assert_eq!(with(crate::plan::Plan::default()).steps, vec![step()]);
}

#[test]
fn the_gate_step_runs_in_process_and_a_rise_is_a_fail_row() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 1, 2, 2, 2]));
    let logs = fx.0.join("logs");
    std::fs::create_dir_all(&logs).expect("logs");
    let s = step();
    let go = |dry: bool| not_cargo(&fx.0, &logs, dry, 1, &s).expect("not cargo").expect("done");
    assert!(go(true).ok);
    let green = go(false);
    assert!(green.ok, "{}", green.note);
    fx.w("crates/app/src/mcp/more.rs", "fn m() { let _ = std::fs::write(p, b); }\n");
    let red = go(false);
    assert!(!red.ok);
    assert_eq!(red.note, "rose: fs_writes");
    std::fs::remove_file(fx.0.join(BASELINE)).expect("rm");
    assert!(!go(false).ok, "a missing baseline is a FAIL row");
    // A cargo step is not this executor's.
    assert!(not_cargo(&fx.0, &logs, true, 1, &crate::plan::Step::new("x", &["test"], "")).is_none());
}

#[test]
fn an_empty_or_missing_scope_is_refused_by_name_and_never_lowered() {
    // Review of #6982: a renamed scope must not count 0 and pass; `--lower` must not write from it.
    let cli = ["crates/app/src/cli.rs", "crates/app/src/client.rs"];
    let cases: [(&str, &[&str]); 4] =
        [("crates/ui/src/", &["crates/ui/src/"]), ("crates/app/src/mcp/", &["crates/app/src/mcp/"]), ("crates/app/src/script/", &["crates/app/src/script/"]), ("crates/app/src/cli*.rs", &cli)];
    for (scope, gone) in cases {
        let fx = Fixture::new();
        tree(&fx);
        fx.w(BASELINE, &render_baseline(&[9, 9, 9, 9, 9]));
        let dir = gone[0].ends_with('/');
        for g in gone {
            let p = fx.0.join(g);
            let r = if dir { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            r.expect("rm scope");
        }
        let err = measure(&fx.0).expect_err("an empty scope is refused");
        assert!(err.contains(scope), "{scope}: {err}");
        let before = fx.baseline();
        assert!(run(&fx.0, &["--lower".into()]).is_err(), "{scope}");
        assert_eq!(fx.baseline(), before, "{scope}: --lower wrote from an empty scan");
        let logs = fx.0.join("logs");
        std::fs::create_dir_all(&logs).expect("logs");
        let row = not_cargo(&fx.0, &logs, false, 1, &step()).expect("internal").expect("done");
        assert!(!row.ok && row.note.contains(scope), "{scope}: {}", row.note);
        // A scope that exists with no `.rs` file is refused the same.
        if dir {
            fx.w(&format!("{}README.md", gone[0]), "x\n");
            assert!(measure(&fx.0).expect_err("no .rs").contains(scope), "{scope}");
        }
    }
    // Only test-only files in every scope: no production file is refused too.
    let fx = Fixture::new();
    for f in ["crates/ui/src/a_tests.rs", "crates/app/src/mcp/tests.rs", "crates/app/src/script/tests/x.rs", "crates/app/src/cli_tests.rs"] {
        fx.w(f, "fn t() {}\n");
    }
    assert!(measure(&fx.0).expect_err("no production file").contains("no production file"));
}

#[cfg(unix)]
#[test]
fn an_unreadable_directory_in_a_scope_is_refused_not_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fixture::new();
    tree(&fx);
    let sub = fx.0.join("crates/ui/src/panel_check");
    std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    let readable = std::fs::read_dir(&sub).is_ok(); // root reads it anyway: nothing to pin then
    let got = measure(&fx.0);
    std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755)).expect("chmod back");
    if !readable {
        assert!(got.expect_err("partial scan").contains("crates/ui/src/"));
    }
}

#[test]
fn a_checkout_under_a_tests_directory_counts_the_same() {
    // Review probe of #6982: the name test applies to the path inside the checkout, not to its ancestors.
    let outer = Fixture::new();
    let fx = Fixture(outer.0.join("tests").join("checkout"));
    tree(&fx);
    assert_eq!(measure(&fx.0).expect("measure").0, [1, 1, 2, 2, 2]);
}

/// The production tail after each test-only node: one history-execute and one fs-write site.
const REAL: &str = "fn real() { std::fs::write(p, b); history.execute(w, c); }\n";

#[test]
fn a_test_only_field_variant_or_tuple_field_blanks_only_itself() {
    // Review probes of #6982: a field (the RotaryAxisCache pattern) and the method after the struct.
    let cases = [
        "pub struct C {\n    a: u8,\n    #[cfg(test)]\n    pub probe: u8,\n}\nimpl C {\n    pub fn read(&self) { std::fs::write(p, b); history.execute(w, c); }\n}\n",
        "struct C {\n    #[cfg(test)]\n    probe: HashMap<K, Vec<(A, B)>>,\n    b: u8,\n}\n",
        "struct C {\n    a: u8,\n    #[cfg(test)]\n    probe: Box<dyn Fn(A, B) -> C>\n}\n",
        "struct C {\n    #[cfg(test)]\n    #[allow(dead_code)]\n    probe: [u8; 3],\n}\n",
        "enum E {\n    A,\n    #[cfg(test)]\n    Probe { x: u8, y: (u8, u8) },\n    B(u8),\n}\n",
        "enum E {\n    A,\n    #[cfg(test)]\n    Probe(u8, u16)\n}\n",
        "struct T(u8, #[cfg(test)] u16, u32);\nstruct U(u8, #[cfg(test)] u16);\n",
    ];
    for c in cases {
        let tail = if c.contains("read(") { String::new() } else { REAL.to_string() };
        assert_eq!(counts("crates/ui/src/a.rs", &format!("{c}{tail}")), [0, 0, 1, 1, 0], "{c}");
    }
}

#[test]
fn a_test_only_arm_statement_or_argument_blanks_only_itself() {
    let cases = [
        // match arms: expression with a comma, block without a comma, last arm, guard with a comparison.
        "fn f() {\n    match x {\n        #[cfg(test)]\n        A(a, b) => g(a, b),\n        B => std::fs::write(p, b),\n    }\n    history.execute(w, c);\n}\n",
        "fn f() {\n    match x {\n        #[cfg(test)]\n        A if a < b => { g(); }\n        B => std::fs::write(p, b),\n    }\n    history.execute(w, c);\n}\n",
        "fn f() {\n    match x {\n        B => std::fs::write(p, b),\n        #[cfg(test)]\n        A => g()\n    }\n    history.execute(w, c);\n}\n",
        // statements: `let` with a block value, a bare block, a macro call, a closure, one line.
        "fn f() {\n    #[cfg(test)]\n    let v = { a(); b() };\n    std::fs::write(p, b);\n    history.execute(w, c);\n}\n",
        "fn f() {\n    #[cfg(test)]\n    {\n        a();\n    }\n    std::fs::write(p, b);\n    history.execute(w, c);\n}\n",
        "fn f() {\n    #[cfg(test)]\n    assert!(a, \"{}\", b);\n    std::fs::write(p, b); history.execute(w, c);\n}\n",
        "fn f() {\n    #[cfg(test)]\n    let g = |a: u8| { a };\n    std::fs::write(p, b); history.execute(w, c);\n}\n",
        "fn f() { #[cfg(test)] probe(); std::fs::write(p, b); history.execute(w, c); }\n",
        // arguments and array elements.
        "fn f() { g(#[cfg(test)] probe(), std::fs::write(p, b)); h([#[cfg(test)] 1, 2]); history.execute(w, c); }\n",
    ];
    for c in cases {
        assert_eq!(counts("crates/ui/src/a.rs", c), [0, 0, 1, 1, 0], "{c}");
    }
}

#[test]
fn a_test_only_item_ends_at_its_body_or_semicolon() {
    let cases = [
        // generics and a `where` clause with commas, nested braces, a `;` inside brackets.
        "#[cfg(test)]\nfn t<A, B>(a: A) -> [u8; 2]\nwhere\n    A: Into<B>,\n    B: Clone,\n{\n    if x { std::fs::write(p, b); }\n}\n",
        "#[cfg(test)]\nimpl<A, B> X for Y<A, B> where A: Z, {\n    fn t() { history.execute(w, c); }\n}\n",
        "#[cfg(test)]\nconst T: [u8; 3] = [1, 2, 3];\n",
        "#[cfg(test)]\nuse std::{fs, io};\n",
        "#[cfg(test)] #[derive(Debug, Clone)] pub(crate) struct S { a: u8, b: u8 }\n",
        "#[cfg(all(unix, test))]\nstatic G: Lazy<u8> = Lazy::new(|| { std::fs::write(p, b); 1 });\n",
        "#[test]\nfn one() { std::fs::write(p, b); }\n",
    ];
    for c in cases {
        assert_eq!(counts("crates/ui/src/a.rs", &format!("{c}{REAL}")), [0, 0, 1, 1, 0], "{c}");
    }
}

#[test]
fn an_unbounded_or_non_test_attribute_keeps_the_code_counted() {
    // A node that the text ends inside is counted, not dropped (over-count, never a silent drop).
    assert_eq!(counts("crates/ui/src/a.rs", "fn f() {\n    #[cfg(test)]\n    std::fs::write(p, b)\n"), [0, 0, 0, 1, 0]);
    // `not(test)`, `any(test, ..)` and a `test` nested deeper than `all` are production.
    for a in ["#[cfg(not(test))]", "#[cfg(any(test, unix))]", "#[cfg(all(unix, not(test)))]", "#[cfg_attr(test, allow(x))]", "#[test_case]"] {
        assert_eq!(counts("crates/ui/src/a.rs", &format!("{a}\n{REAL}")), [0, 0, 1, 1, 0], "{a}");
    }
}

#[test]
fn a_bare_clear_named_call_counts() {
    // The review NIT of #6982: an imported `clear_named` is a world write too; a definition and a method are not.
    let text = "use app::model::clear_named;\nfn f() { clear_named(w, n); model::clear_named(w, n); s.clear_named(n); }\nfn clear_named() {}\n";
    assert_eq!(counts("crates/ui/src/a.rs", text), [0, 2, 0, 0, 0]);
}
