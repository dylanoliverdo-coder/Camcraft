//! Display-only cache of the Stock page off-stock warning of a placed DXF
//! profile (#3292 / #2238): the overhang is measured when the drawing, its
//! placement, the setup's stock (shape, placement, facets, top face) or the
//! display unit changes, not on each frame. Provenance: our own frame-cost
//! memo over `sketch::profile_off_stock_mm`; no vendor material consulted.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Weak};

use camcraft_app::geometry::Triangle;
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::sketch_data::SketchData;
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use flecs_ecs::prelude::{Entity, World};

/// One row for each placed profile; the cap holds a large profile list.
const CAP: usize = 64;

struct Ptr<T: ?Sized>(Weak<T>);

impl<T: ?Sized> PartialEq for Ptr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// Each input that `sketch::profile_off_stock_mm` reads.
#[derive(PartialEq)]
struct WarnKey {
    name: String,
    entity: Option<Entity>,
    drawing: Option<Ptr<SketchData>>,
    at: Option<Location>,
    setup: Option<String>,
    stock: Option<Entity>,
    shape: Option<StockShape>,
    stock_at: Option<Location>,
    facets: Option<Ptr<[Triangle]>>,
    face: Result<Option<Location>, &'static str>,
    unit: Unit,
}

impl WarnKey {
    fn read(world: &World, unit: Unit, name: &str) -> Self {
        let found = camcraft_app::sketch::find(world, name);
        let entity = found.as_ref().map(|(e, _)| *e);
        let setup = found.as_ref().and_then(|(_, sk)| sk.setup.clone());
        let stock = camcraft_app::setup::stock_entity(world, setup.as_deref());
        Self {
            name: name.to_owned(),
            entity,
            drawing: found.as_ref().map(|(_, sk)| Ptr(Arc::downgrade(&sk.data))),
            at: entity.and_then(|e| model::transform_of(world, &e)),
            stock,
            shape: stock.and_then(|s| model::stock_def_of(world, &s)),
            stock_at: stock.and_then(|s| model::transform_of(world, &s)),
            facets: stock.and_then(|s| model::facets_of(world, &s)).map(|f| Ptr(Arc::downgrade(&f))),
            face: camcraft_app::sketch::stock_face(world, setup.as_deref()),
            setup,
            unit,
        }
    }

    fn alive(&self) -> bool {
        self.drawing.as_ref().is_none_or(|d| d.0.strong_count() > 0)
            && self.facets.as_ref().is_none_or(|f| f.0.strong_count() > 0)
    }
}

thread_local! {
    static WARN_MEMO: RefCell<Vec<(WarnKey, Option<String>)>> = const { RefCell::new(Vec::new()) };
    static WARN_BUILDS: Cell<u64> = const { Cell::new(0) };
}

/// [`crate::state::off_stock_warning`], memoized by each input it reads.
#[must_use]
pub(crate) fn off_stock_warning(world: &World, unit: Unit, name: &str) -> Option<String> {
    let key = WarnKey::read(world, unit, name);
    let hit = WARN_MEMO.with(|m| {
        let mut m = m.borrow_mut();
        m.retain(|(k, _)| k.alive());
        let i = m.iter().position(|(k, _)| *k == key)?;
        let entry = m.remove(i);
        let warning = entry.1.clone();
        m.push(entry);
        Some(warning)
    });
    if let Some(warning) = hit {
        return warning;
    }
    WARN_BUILDS.with(|n| n.set(n.get().saturating_add(1)));
    let warning = crate::state::off_stock_warning(world, unit, name);
    WARN_MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= CAP {
            m.remove(0);
        }
        m.push((key, warning.clone()));
    });
    warning
}

/// How many fresh off-stock reads [`off_stock_warning`] ran on this thread.
#[cfg(test)]
#[must_use]
pub(crate) fn off_stock_builds() -> u64 {
    WARN_BUILDS.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::commands::{DeleteEntity, DxfOptions, History, ImportDxf, MoveSketch, SetStock};
    use camcraft_app::world::new_world;

    fn dxf(width: &str) -> Vec<u8> {
        format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
             0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n0\n20\n0\n10\n{width}\n20\n0\n10\n{width}\n20\n30\n10\n0\n20\n30\n\
             0\nENDSEC\n0\nEOF\n"
        )
        .into_bytes()
    }

    fn stock(world: &World, hist: &mut History, dx: f64) {
        let cmd = SetStock::new(world, StockShape::Box { dx, dy: 100.0, dz: 10.0 }, Location::default()).expect("stock");
        hist.execute(world, cmd);
    }

    fn fresh(world: &World, unit: Unit) -> Option<String> {
        crate::state::off_stock_warning(world, unit, "plate")
    }

    /// #5948 quick pass (frame cost): the Stock page warning is measured once
    /// for a still input, and again when the unit, the placement, the stock or
    /// the drawing changes; each read equals the uncached read.
    #[test]
    fn off_stock_warning_skips_still_reads_and_tracks_changed_inputs() {
        let world = new_world();
        let mut hist = History::default();
        let mm = Unit::Millimeters;
        stock(&world, &mut hist, 100.0);
        let cmd = ImportDxf::from_bytes(&world, None, "plate.dxf", &dxf("40"), &DxfOptions::default()).expect("dxf");
        hist.execute(&world, cmd);

        // Still input: one build, then hits that equal the fresh read.
        let b0 = off_stock_builds();
        let first = off_stock_warning(&world, mm, "plate");
        for _ in 0..4 {
            assert_eq!(off_stock_warning(&world, mm, "plate"), first);
        }
        assert_eq!(first, fresh(&world, mm));
        assert_eq!(off_stock_builds() - b0, 1, "a still read measures nothing");

        // Changed placement: moved 40 mm past the +X edge of the 100 mm box.
        hist.execute(&world, MoveSketch::new(&world, "plate", 50.0, 0.0, 0.0).expect("move"));
        let b1 = off_stock_builds();
        let moved = off_stock_warning(&world, mm, "plate");
        assert_eq!(moved, fresh(&world, mm));
        assert!(moved.is_some() && moved != first, "{first:?} -> {moved:?}");
        assert_eq!(off_stock_builds() - b1, 1);

        // Changed display unit.
        let b2 = off_stock_builds();
        let inch = off_stock_warning(&world, Unit::Inches, "plate");
        assert_eq!(inch, fresh(&world, Unit::Inches));
        assert!(inch.as_deref().is_some_and(|w| w.contains(" in (")), "{inch:?}");
        assert_eq!(off_stock_builds() - b2, 1);

        // Changed stock: a wider box holds the moved profile again.
        stock(&world, &mut hist, 400.0);
        let b3 = off_stock_builds();
        let wide = off_stock_warning(&world, mm, "plate");
        assert_eq!(wide, fresh(&world, mm));
        assert_eq!(wide, None, "the wider stock holds the profile");
        assert_eq!(off_stock_builds() - b3, 1);

        // Replaced drawing under the same name: a new allocation, a new read.
        hist.execute(&world, DeleteEntity::new(&world, "plate").expect("delete"));
        let cmd = ImportDxf::from_bytes(&world, None, "plate.dxf", &dxf("600"), &DxfOptions::default()).expect("dxf2");
        hist.execute(&world, cmd);
        let b4 = off_stock_builds();
        let big = off_stock_warning(&world, mm, "plate");
        assert_eq!(big, fresh(&world, mm));
        assert!(big.is_some(), "a 600 mm profile leaves the 400 mm stock");
        assert_eq!(off_stock_builds() - b4, 1);
    }
}
