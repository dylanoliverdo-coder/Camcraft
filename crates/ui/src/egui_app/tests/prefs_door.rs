//! #877: the theme and the colour-vision mode are the user's
//! preferences, not the document's. A pick is written to the per-user
//! file at once, survives a restart, is not an unsaved change, and
//! neither File > New nor opening a project (even an older one that
//! still names a theme) changes it. A corrupt file starts at the
//! defaults with a status note. The tests point the store at a temp
//! folder: a headless State never touches the user's real file.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::state (state_prefs).

use std::path::PathBuf;

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::prefs::{self, FILE_NAME};
use camcraft_app::schema::{ColorVision, ThemeRef};

use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::{CommandKind, State};

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-prefs-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn light() -> ThemeRef {
    ThemeRef::Named("light".into())
}

#[test]
fn a_pick_survives_new_open_and_a_restart() {
    let d = temp_dir("keep");
    let store = d.join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(theme_of(&state.world), ThemeRef::Dark, "no file yet: the default");
    run(&mut state, CommandKind::SelectTheme(light()));
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    let (saved, _) = prefs::load(&store);
    assert_eq!((saved.theme, saved.color_vision), (light(), ColorVision::Deutan), "written at the pick");
    assert!(!state.history.is_dirty(), "a preference is not an unsaved change");

    run(&mut state, CommandKind::NewDocument);
    assert_eq!(theme_of(&state.world), light(), "File > New keeps the theme");
    let old = d.join("old.camproj");
    std::fs::write(&old, r#"{"version": 41, "theme": {"named": "dark"}, "entities": []}"#).expect("old project");
    run(&mut state, CommandKind::OpenProjectFile(old));
    assert_eq!(theme_of(&state.world), light(), "an older file's theme key does not win");
    assert_eq!(color_vision_of(&state.world), ColorVision::Deutan);

    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(theme_of(&restarted.world), light(), "the theme survives a restart");
    assert_eq!(color_vision_of(&restarted.world), ColorVision::Deutan, "so does the colour-vision mode");
}

#[test]
fn a_corrupt_preferences_file_starts_dark_and_says_why() {
    let store = temp_dir("corrupt").join(FILE_NAME);
    std::fs::write(&store, "{ not json").expect("corrupt file");
    let mut state = State::new();
    state.load_prefs_from(store);
    assert_eq!(theme_of(&state.world), ThemeRef::Dark);
    assert_eq!(color_vision_of(&state.world), ColorVision::Off);
    assert!(state.status.contains("preferences ignored"), "{}", state.status);
}

/// #6303: a pick whose write fails is named on the status line; the pick
/// stays in force, and the next pick writes the file again.
#[test]
fn a_failed_preferences_write_is_named_and_the_next_pick_tries_again() {
    let dir = temp_dir("write-fails");
    // The file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join(FILE_NAME));
    run(&mut state, CommandKind::SelectTheme(light()));
    assert_eq!(theme_of(&state.world), light(), "the pick stays in force this session");
    assert!(state.status.contains("preferences not saved"), "named: {}", state.status);
    let store = dir.join(FILE_NAME);
    state.prefs_store = Some(store.clone());
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    assert_eq!(prefs::load(&store).0.color_vision, ColorVision::Deutan, "the next save tries again and lands");
}

/// #6303: the failed write stands as one failed row in the Issues card,
/// until a write lands; the row names the refusal and the retry.
#[test]
fn a_failed_preferences_write_is_a_row_until_a_write_lands() {
    let dir = temp_dir("row");
    // The file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join(FILE_NAME));
    run(&mut state, CommandKind::SelectTheme(light()));
    let row = rows::collect(&state)
        .into_iter()
        .find(|r| r.fix == Fix::OpenSettings)
        .expect("the failed write is a row of the card");
    assert_eq!(row.level, Level::Failed);
    assert_eq!(row.subject(), Some("Preferences"));
    assert!(row.cause.starts_with("Preferences not saved:"), "{}", row.cause);
    assert!(row.cause.contains("The next save tries again."), "{}", row.cause);
    // A write that lands clears the row.
    let store = dir.join(FILE_NAME);
    state.prefs_store = Some(store.clone());
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    assert_eq!(prefs::load(&store).0.color_vision, ColorVision::Deutan, "the write lands");
    assert!(state.prefs_save_failure.is_none(), "the reason is gone");
    let rows = rows::collect(&state);
    assert!(rows.iter().all(|r| r.fix != Fix::OpenSettings), "the row goes with the landed write");
}

#[test]
fn a_headless_state_keeps_its_picks_in_memory() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectTheme(light()));
    assert_eq!(theme_of(&state.world), light());
    assert!(state.prefs_path().is_none(), "no store: the user's file is never written by a test");
}

/// #1873, #1876: the cadmpeg path has its own setter, so a pick that
/// writes the preferences keeps the path that the file states.
#[test]
fn a_pick_keeps_the_stated_cadmpeg_path() {
    let store = temp_dir("cadmpeg").join(FILE_NAME);
    let stated = prefs::ViewPrefs { cadmpeg_path: Some("/opt/cad/cadmpeg".into()), ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the path");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, note) = prefs::load(&store);
    assert_eq!(note, None);
    assert_eq!(saved.theme, light(), "the pick is written");
    assert_eq!(saved.cadmpeg_path.as_deref(), Some("/opt/cad/cadmpeg"), "the path is still there");
}

/// #3812: no control sets the external MCP servers yet, so a pick keeps
/// those of the file. A refused entry stays too, byte for byte: a save
/// never removes text that the app did not change.
#[test]
fn a_pick_keeps_the_external_mcp_servers() {
    let store = temp_dir("mcp-servers").join(FILE_NAME);
    let rows = serde_json::json!([
        {"args": ["mcp"], "command": "solidcraft-cli", "id": "solidcraft"},
        {"args": ["--tokenizer=bpe"], "command": "x", "id": "refused"},
        {"command": "y", "id": "other"},
    ]);
    // The list as the writer prints it: two-space indent, one level deep.
    let pretty = serde_json::to_string_pretty(&rows).expect("json").replace('\n', "\n  ");
    let block = format!("\"externalMcpServers\": {pretty}");
    let text = format!("{{\n  \"format\": \"{}\",\n  {block}\n}}", prefs::FORMAT);
    std::fs::write(&store, &text).expect("a file with servers");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.theme, light(), "the pick is written");
    let ids: Vec<_> = saved.external_mcp_servers.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["solidcraft", "other"], "the refused entry is not used");
    let written = std::fs::read_to_string(&store).expect("read back");
    assert!(written.contains(&block), "the stated list is kept byte for byte:\n{written}");
}
