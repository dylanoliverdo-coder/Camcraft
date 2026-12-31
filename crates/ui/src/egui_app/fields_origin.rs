//! The number that a field showed first. A field shows fewer digits than the
//! document stores (four decimals of an inch), so a number typed back after
//! another edit would store the short text. It gives the stored number of the
//! first look again, to the last bit. A typed number that reads the same but
//! is not the shown number is the user's: it is stored, and is the first look.
//! Provenance: our own commit policy over egui's documented temp data.

use egui::Ui;

/// What a field showed first and what it wrote last. A stored number that is
/// neither came from elsewhere (undo, an agent, another operation): the first
/// look is then of that one.
#[derive(Clone, Copy, PartialEq)]
struct First {
    stored: f64,
    written: f64,
    /// What the shown number was measured from.
    frame: u64,
    /// The thing that the field belongs to (`fields_owner`): a value, as the
    /// zero is, so that one entry serves every operation that is opened.
    owner: u64,
}

/// Which number of a field it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::egui_app) enum Slot {
    /// The number in the field.
    Field,
    /// The stored height behind the field, over its work zero.
    Height,
}

/// Draw the field of `v` with `draw`; `shown` is its text of a stored number.
/// `frame` names what the shown number is measured from: another one starts a
/// new first look. The field keeps one for each `slot`, so a zero that moves
/// leaves nothing. A height has two: the number over the zero, and the inch text
/// inside it.
pub(in crate::egui_app) fn kept<R>(
    ui: &mut Ui,
    v: &mut f64,
    slot: Slot,
    frame: u64,
    shown: impl Fn(f64) -> String,
    draw: impl FnOnce(&mut Ui, &mut f64) -> R,
) -> R {
    let owner = super::owner::shift(ui) as u64;
    let key = ui.next_auto_id().with(("first_number", slot));
    let was = ui.data(|d| d.get_temp::<First>(key));
    let mut first = was
        .filter(|f| f.frame == frame && f.owner == owner && (*v == f.stored || *v == f.written))
        .unwrap_or(First { stored: *v, written: *v, frame, owner });
    let before = *v;
    super::numeric::forget_typed_number(ui);
    let out = draw(ui, v);
    if *v != first.stored && shown(*v) == shown(first.stored) {
        // Compared as numbers: "1.0" typed over "1.00" is the shown number.
        let shown_number = solidcraft_ui_kit::parse_number(&shown(first.stored));
        if super::numeric::typed_number(ui).zip(shown_number).is_some_and(|(typed, shown)| typed != shown) {
            first.stored = *v;
        } else if *v != before {
            *v = first.stored;
        }
    }
    first.written = *v;
    if was != Some(first) {
        ui.data_mut(|d| d.insert_temp(key, first));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of one field; `typed` is what the user leaves in it.
    fn draw(ctx: &egui::Context, v: &mut f64, frame: u64, typed: Option<f64>) {
        // The textures delta must be taken (egui panics when it is dropped).
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            kept(ui, v, Slot::Height, frame, |v| format!("{v:.1}"), |_, v| *v = typed.unwrap_or(*v));
        });
        out.textures_delta.clear();
    }

    /// Each work zero left an entry behind.
    #[test]
    fn a_field_keeps_one_first_number_however_often_the_zero_moves() {
        let (ctx, mut v) = (egui::Context::default(), 1.0);
        for zero in 0..50 {
            draw(&ctx, &mut v, f64::from(zero).to_bits(), None);
        }
        assert_eq!(ctx.data(|d| d.count::<First>()), 1);
    }

    /// The shown text of one zero is not the text of another: the number that
    /// was there first under the old zero does not come back under the new one.
    #[test]
    fn a_new_zero_starts_a_new_first_number() {
        let (ctx, mut v) = (egui::Context::default(), 1.04);
        draw(&ctx, &mut v, 1, None);
        draw(&ctx, &mut v, 1, Some(3.0));
        draw(&ctx, &mut v, 1, Some(1.0));
        assert_eq!(v, 1.04, "typed back under the same zero");
        draw(&ctx, &mut v, 1, Some(3.0));
        draw(&ctx, &mut v, 2, None);
        draw(&ctx, &mut v, 2, Some(1.0));
        assert_eq!(v, 1.0, "typed under another zero");
    }

    /// One entry for the field, however many operations are opened one after
    /// the other (the owner is a value in it).
    #[test]
    fn a_field_keeps_one_first_number_however_many_operations_are_opened() {
        let (ctx, mut v) = (egui::Context::default(), 12.7001);
        for n in 0..50 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::super::owner::owned(ui, &format!("operation {n}"), "operation", |ui| {
                    kept(ui, &mut v, Slot::Height, 1, |v| format!("{v:.1}"), |_, v| *v = if n == 0 { 25.4 } else { *v });
                });
            });
            out.textures_delta.clear();
        }
        assert_eq!(ctx.data(|d| d.count::<First>()), 1);
    }

    /// The first number of one operation is not the first number of the next
    /// one: P1 at 12.7001 and then 1.0, and 12.7 typed in P2 that stores 1.0.
    #[test]
    fn the_first_number_of_one_operation_is_not_given_to_the_next() {
        let ctx = egui::Context::default();
        let pass = |owner: &str, v: &mut f64, typed: Option<f64>| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::super::owner::owned(ui, owner, owner, |ui| {
                    kept(ui, v, Slot::Height, 1, |v| format!("{v:.1}"), |_, v| *v = typed.unwrap_or(*v));
                });
            });
            out.textures_delta.clear();
        };
        let mut p1 = 12.7001;
        pass("P1", &mut p1, None);
        pass("P1", &mut p1, Some(1.0));
        assert_eq!(p1, 1.0);
        let mut p2 = 1.0;
        pass("P2", &mut p2, None);
        pass("P2", &mut p2, Some(12.7));
        assert_eq!(p2, 12.7, "the number that was typed in P2, not the stored number of P1");
    }

    /// The owner moves the ids of the number fields only: a group, a scroll
    /// area or a tab drawn inside `owned` has the id that it has outside, so
    /// what the user folded or scrolled on one operation stays on the next.
    #[test]
    fn the_owner_moves_no_id_but_that_of_a_number_field() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for owner in ["P1", "P2"] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::super::owner::owned(ui, owner, owner, |ui| {
                    seen.push((ui.scope_id(), ui.next_auto_id(), ui.make_persistent_id(("camcraft.group", "Levels"))));
                });
            });
            out.textures_delta.clear();
        }
        assert_eq!(seen[0], seen[1], "the same ids on the page of every operation");
    }
}
