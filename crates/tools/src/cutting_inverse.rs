//! The inverses of the cutting formulas (#6889): the surface speed of a
//! spindle speed and the feed per tooth of a feed rate, so that every
//! reader turns rpm and feed back into Vc and fz by one formula.
//!
//! Provenance: the textbook milling relations n = Vc*1000/(pi*D) and
//! vf = fz*z*n (the same public handbook source as
//! [`crate::cutting`]), solved for Vc and fz. Pure module: no flecs,
//! no I/O.

/// Surface speed of a spindle speed: Vc = pi*D*n/1000, m/min. This is
/// the inverse of [`crate::cutting::rpm_for`].
#[must_use]
pub fn surface_speed(d: f64, rpm: f64) -> f64 {
    std::f64::consts::PI * d * rpm / 1000.0
}

/// Feed per tooth: fz = vf/(n*z), mm. This is the inverse of
/// [`crate::cutting::feed_for`].
#[must_use]
pub fn feed_per_tooth(feed: f64, rpm: f64, z: u32) -> f64 {
    feed / (rpm * f64::from(z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutting::{feed_for, rpm_for};

    #[test]
    fn surface_speed_and_chip_load_invert_the_speed_and_feed() {
        // Vc = pi*D*n/1000 inverts n = Vc*1000/(pi*D).
        let d = 10.0;
        let n = rpm_for(100.0, d);
        assert!((surface_speed(d, n) - 100.0).abs() < 1e-9);
        // fz = vf/(n*z) inverts vf = fz*z*n.
        let (fz, z) = (0.05, 4u32);
        let vf = feed_for(fz, z, 3000.0);
        assert!((feed_per_tooth(vf, 3000.0, z) - fz).abs() < 1e-12);
    }
}
