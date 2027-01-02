//! Display-only stock swing diameter for fixed-speed turning readouts.
//! The real cutting suggestion and post read the app's geometry directly.
//! Provenance: own cache of cutting_turn::working_diameter.
use std::sync::{Arc, Mutex, Weak};
use camcraft_app::{cutting_turn, geometry::Triangle, model, posting, setup};

struct Entry {
    mesh: Weak<[Triangle]>,
    pose: [u64; 7],
    centre: [u64; 2],
    diameter: Option<f64>,
}

#[derive(Default)]
struct Inner {
    entry: Option<Entry>,
    walks: usize,
}

#[derive(Default)]
pub(crate) struct TurningDiameterCache {
    inner: Mutex<Inner>,
}

impl TurningDiameterCache {
    pub(crate) fn read(&self, world: &camcraft_app::world::World, setup: Option<&str>) -> Option<f64> {
        let entity = model::find_by_name(world, &setup::stock_entity_name(world, setup))
            .filter(|e| model::is_stock(world, e))?;
        let facets = model::facets_of(world, &entity)?;
        let mesh = Arc::downgrade(&facets);
        let pose = crate::frame_cache::pose_bits(&model::transform_of(world, &entity).unwrap_or_default());
        let (_, origin) = posting::wcs_context(world, setup);
        let centre = [origin[0].to_bits(), origin[1].to_bits()];
        let mut inner = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = &inner.entry
            && entry.mesh.ptr_eq(&mesh) && entry.pose == pose && entry.centre == centre
        {
            return entry.diameter;
        }
        let diameter = cutting_turn::working_diameter(world, setup);
        inner.walks = inner.walks.saturating_add(1);
        inner.entry = Some(Entry { mesh, pose, centre, diameter });
        diameter
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::{commands::{History, SetStock}, stock::StockShape, world::new_world};

    #[test]
    fn still_turning_speed_reads_reuse_the_stock_swing_and_stock_changes_refresh_it() {
        let world = new_world();
        let mut history = History::default();
        let cache = TurningDiameterCache::default();
        for (walks, diameter) in [(1, 12.0), (2, 24.0)] {
            history.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter, height: 20.0 }, Default::default()).expect("stock"));
            for _ in 0..3 {
                let shown = cache.read(&world, None).expect("working diameter");
                assert!((shown - diameter).abs() < 1e-6);
            }
            assert_eq!(cache.inner.lock().expect("lock").walks, walks);
        }
    }
}
