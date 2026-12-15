//! The contrast law of the theme (M6.1 D), in the UI kit crate (#4394):
//! both built-in columns clear their own readability gate, the follow law
//! is an identity on its base and a translation on a new accent, an
//! accent-only file derives its family and says so, and an unreadable
//! file refuses by name, and the egui visuals keep strong text, pressed
//! chrome and the text cursor readable (#4655). Moved unchanged from `crates/ui/tests/theme_files.rs`
//! with the module; this binary builds egui and serde_json only.
//! Provenance: our own tests, specced from the ROADMAP's M6.1 notes and
//! WCAG 2.1's contrast definition.
//!
//! Gate map (M4.4): covers ui_kit::contrast, ui_kit::theme_files, ui_kit::theme.

use camcraft_ui_kit::contrast;
use camcraft_ui_kit::theme::Tokens;
use camcraft_ui_kit::theme_files as tf;
use egui::Color32;

/// M6.1 D, the arithmetic itself: both built-in columns must clear
/// the gate they enforce on files - a no-op file lands its base
/// exactly, so its base had better be legal - and `on_fill`'s choices
/// on the four built-in fills are the snapshot's memory.
#[test]
fn both_builtin_columns_clear_their_own_gate() {
    assert_eq!(contrast::readable(&Tokens::DARK), None, "dark must read");
    assert_eq!(contrast::readable(&Tokens::LIGHT), None, "light must read");
    assert!((contrast::ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01, "the formula's ceiling");
    assert!((contrast::ratio(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.001, "and its floor");
    // #655: SolidCraft's dark accent is light enough that black reads
    // better on it (5.9:1 against white's 3.5:1).
    assert_eq!(contrast::on_fill(Tokens::DARK.accent), Color32::BLACK);
    // and on its light accent too (4.8:1 against 4.4:1).
    assert_eq!(contrast::on_fill(Tokens::LIGHT.accent), Color32::BLACK);
    // On the hover accent (one step lighter) white never read 4.5:1 -
    // 3.8 dark, 4.3 light - while black clears both. Since #4655 the
    // pressed fill is no longer the hover accent (see the strong-text
    // test below); the arithmetic itself stays pinned here.
    assert_eq!(contrast::on_fill(Tokens::DARK.accent_hover), Color32::BLACK);
    // #655: SolidCraft's light hover step is darker, so white reads on it.
    assert_eq!(contrast::on_fill(Tokens::LIGHT.accent_hover), Color32::WHITE);
}

/// The follow law is an identity on its own base (the built-ins stay
/// byte-for-byte the hand-tuned tables, snapshots intact) and a
/// translation on a new one.
#[test]
fn the_follow_law_round_trips_and_translates() {
    for base in [Tokens::DARK, Tokens::LIGHT] {
        assert_eq!(contrast::follow(base.accent, &base, base.accent_hover), base.accent_hover);
        assert_eq!(contrast::follow(base.accent, &base, base.field_active), base.field_active);
        assert_eq!(contrast::follow(base.accent, &base, base.selection_bg), base.selection_bg);
    }
    // Hover's step on both columns is a lift; onto a rust accent it
    // stays a lift. The number is the law's - pinned.
    let rust = Color32::from_rgb(0xC0, 0x50, 0x4D);
    let hover = contrast::follow(rust, &Tokens::DARK, Tokens::DARK.accent_hover);
    // #655: the dark base is SolidCraft's palette, so its hover step is.
    assert_eq!(hover, Color32::from_rgb(0xCB, 0x74, 0x59));
    assert!(contrast::luma(hover) > contrast::luma(rust), "hover lifts");
}

/// An accent-only file gets the whole family for free - and says so,
/// one note per state that moved. This is the ROADMAP's sentence
/// rendered: hover/active/selection generated from the accent, not
/// trusted from a hand.
#[test]
fn an_accent_only_file_derives_its_family_and_says_so() {
    let t = tf::parse_text(
        r##"{"format":"camcraft-theme/1","descriptor":{"name":"Rust"},"base":"dark",
            "colors":{"accent":"#C0504D"}}"##,
        "rust",
    )
    .expect("a red accent is legal - the derivation carries the family with it");
    assert_eq!(t.tokens.accent_hover, Color32::from_rgb(0xCB, 0x74, 0x59)); // lifts (#655 dark base)
    assert_eq!(t.tokens.selection_stroke, t.tokens.accent_hover, "the stroke rides the hover");
    // #655: the dark base's pressed fill is its soft accent, as is its
    // selection fill, so both translate to the same red.
    assert_eq!(t.tokens.field_active, Color32::from_rgb(0xBD, 0x00, 0x00));
    assert_eq!(t.tokens.selection_bg, Color32::from_rgb(0xBD, 0x00, 0x00));
    assert_eq!(t.notes.len(), 4, "{:?}", t.notes); // hover, active, bg, stroke
    for kw in ["accent_hover", "field_active", "selection_bg", "selection_stroke"] {
        assert!(t.notes.iter().any(|n| n.contains(kw)), "{:?}", t.notes);
    }
    assert_eq!(contrast::readable(&t.tokens), None, "and the derived table still reads");
}

/// The gate's refusals, each named with its pair and its ratio: an
/// unreadable theme is refused, not rendered (Prime Directive, chrome
/// edition) - and never half-lands.
#[test]
fn unreadable_files_refuse_by_name() {
    for (key, value, want) in [
        ("text", "#404040", "text on ink"),
        ("text_dim", "#6E757E", "text_dim on ink"),
        ("selection_stroke", "#2E3136", "selection_stroke on ink_alt"),
    ] {
        let text = format!(
            r#"{{"format":"camcraft-theme/1","descriptor":{{"name":"B"}},"base":"dark","colors":{{"{key}":"{value}"}}}}"#
        );
        let err = tf::parse_text(&text, "gate").expect_err(want);
        assert!(err.contains(want), "{err}");
    }
}

/// #4612, #4537 (bundle #4655): egui 0.36 draws strong text in the
/// pressed widget ink (`Visuals::strong_text_color`). That ink was black
/// for the pressed accent, so every `ui.strong` and every group title
/// drew black on the dark panels (1.6:1). Strong text must read on each
/// ground it is drawn on, and the pressed ink on the pressed fill.
#[test]
fn strong_text_reads_on_every_ground_in_both_themes() {
    for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        let v = t.visuals();
        let strong = v.strong_text_color();
        for (ground, bg) in [("panel", v.panel_fill), ("window", v.window_fill), ("well", v.extreme_bg_color)] {
            let r = contrast::ratio(strong, bg);
            // Strong text is a bold label: the 3:1 tier (#655 contrast rule).
            assert!(r >= contrast::DIM, "{name}: strong text on the {ground} reads {r:.2}:1");
        }
        let pressed = &v.widgets.active;
        for (fill, bg) in [("weak fill", pressed.weak_bg_fill), ("fill", pressed.bg_fill)] {
            // Button labels draw in the override ink in every state.
            for (ink, c) in [("pressed ink", pressed.fg_stroke.color), ("label ink", t.text)] {
                let r = contrast::ratio(c, bg);
                assert!(r >= contrast::BODY, "{name}: {ink} on the pressed {fill} reads {r:.2}:1");
            }
        }
    }
}

/// #4538 (bundle #4655): the text cursor kept egui's dark default, a pale
/// blue, and vanished on the light theme's white field. It is the body
/// text ink now, 2 px wide, on the text edit ground of each theme.
#[test]
fn the_text_cursor_reads_on_the_text_field_in_both_themes() {
    for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        let v = t.visuals();
        let cursor = v.text_cursor.stroke;
        assert!(cursor.width >= 2.0, "{name}: the cursor is {} px wide", cursor.width);
        for (ground, bg) in [("text edit ground", v.text_edit_bg_color()), ("field", t.field_bg)] {
            let r = contrast::ratio(cursor.color, bg);
            // The cursor is a mark: the 3:1 tier (#655 contrast rule).
            assert!(r >= contrast::UI, "{name}: the cursor on the {ground} reads {r:.2}:1");
        }
    }
}

/// #655 (sn3ro's pre-check, finding 3): the faint ink is the disabled
/// tier. On the two strip grounds it stays under the dim ink and visible,
/// and the dim ink - the live small text of the status band, the home
/// page and the build badge - clears the 3:1 tier on both. The faint ink
/// may be under 3:1 (WCAG excuses disabled text), so live text never
/// uses it (`only_disabled_states_paint_the_faint_ink` in camcraft-ui).
#[test]
fn the_faint_ink_is_the_disabled_tier_and_live_dim_text_reads() {
    for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        for (ground, bg) in [("ink", t.ink), ("ink_alt", t.ink_alt), ("strip", t.strip_fill())] {
            let dim = contrast::ratio(t.text_dim, bg);
            let faint = contrast::ratio(t.text_faint, bg);
            assert!(dim >= contrast::DIM, "{name}: text_dim on {ground} reads {dim:.2}:1");
            assert!(faint < dim, "{name}: text_faint on {ground} ({faint:.2}:1) must stay under text_dim ({dim:.2}:1)");
            assert!(faint >= 2.0, "{name}: disabled text on {ground} reads {faint:.2}:1, under 2:1 it vanishes");
        }
    }
}
