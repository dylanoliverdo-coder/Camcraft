//! Pins the runner guard of the cut gate (#5153): only the cut runner and the post-merge runner
//! may take a lane, and the list is never empty or longer than the lane limit.
use crate::cut_runners::{lanes, DEFAULT};

#[test]
fn an_unset_variable_is_the_cut_runner_alone() {
    assert_eq!(lanes("", 16).expect("the default"), vec!["self-hosted, camcraft-cut"]);
    assert_eq!(lanes("   \n", 16).expect("the default"), vec!["self-hosted, camcraft-cut"]);
    assert_eq!(lanes(DEFAULT, 16).expect("the default text"), vec!["self-hosted, camcraft-cut"]);
}

#[test]
fn the_two_allowed_runner_classes_are_taken() {
    let two = r#"[["self-hosted","camcraft-cut"],["self-hosted","camcraft-post-merge"]]"#;
    assert_eq!(
        lanes(two, 16).expect("two lanes"),
        vec!["self-hosted, camcraft-cut", "self-hosted, camcraft-post-merge"]
    );
    let four = r#"[["self-hosted","camcraft-post-merge"],["self-hosted","camcraft-post-merge"],
        ["self-hosted","camcraft-cut"],["self-hosted","camcraft-post-merge"]]"#;
    assert_eq!(lanes(four, 16).expect("four lanes").len(), 4);
}

#[test]
fn a_foreign_runner_is_refused_by_name() {
    let cases = [
        (r#"[["self-hosted","camcraft-pr-test"]]"#, "camcraft-pr-test"),
        (r#"[["ubuntu-latest"]]"#, "ubuntu-latest"),
        (r#"[["self-hosted"]]"#, "self-hosted"),
        (r#"[["self-hosted","camcraft-cut","extra"]]"#, "extra"),
        (r#"[["self-hosted","camcraft-post-merge","camcraft-cut"]]"#, "camcraft-post-merge, camcraft-cut"),
    ];
    for (text, named) in cases {
        let err = lanes(text, 16).expect_err(text);
        assert!(err.contains(named), "the message names {named}: {err}");
        assert!(err.contains("only [self-hosted, camcraft-cut]"), "the message names the rule: {err}");
    }
}

#[test]
fn an_empty_list_and_a_long_list_are_refused() {
    let err = lanes("[]", 16).expect_err("empty");
    assert!(err.contains("not a non-empty list"), "{err}");
    let err = lanes("{}", 16).expect_err("not an array");
    assert!(err.contains("not a non-empty list") && !err.contains("is an empty list"), "{err}");
    let long: String = format!(
        "[{}]",
        vec![r#"["self-hosted","camcraft-cut"]"#; 17].join(",")
    );
    let err = lanes(&long, 16).expect_err("too long");
    assert!(err.contains("17 lanes") && err.contains("the most is 16"), "{err}");
    assert!(lanes(&long, 17).is_ok(), "the limit is the argument, not a constant");
}

#[test]
fn a_text_that_is_not_json_is_refused() {
    for text in ["[[]]", r#"[["self-hosted",1]]"#] {
        let err = lanes(text, 16).expect_err(text);
        assert!(err.contains("not a non-empty list of labels"), "{text}: {err}");
    }
    let err = lanes(r#"[[""]]"#, 16).expect_err("an empty label");
    assert!(err.contains("only [self-hosted, camcraft-cut]"), "{err}");
    let err = lanes("nonsense", 16).expect_err("not JSON");
    assert!(err.contains("is not JSON"), "{err}");
}
