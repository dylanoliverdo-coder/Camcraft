//! Independent hand calculations from RoyMech's metric tolerance calculator
//! and C&W Manufacturing's public thread engagement calculator. Values are
//! lengths, not handbook text. Sources and rounding in AXIAL.md.
use super::*;

#[test]
fn metric_hand_examples() {
    // Input nominal, coarse pitch, independently rounded minor and TD1 in mm.
    for (d, p, minor, width) in [
        (4, 0.7, 3.242, 0.180),
        (5, 0.8, 4.134, 0.200),
        (6, 1., 4.917, 0.236),
        (8, 1.25, 6.647, 0.265),
        (10, 1.5, 8.376, 0.300),
        (12, 1.75, 10.106, 0.335),
        (16, 2., 13.835, 0.375),
    ] {
        let row = standard(&format!("M{d}x{p}-6H")).unwrap();
        let pitch: f64 = p;
        let d1 = f64::from(d) - 5. * 3_f64.sqrt() * pitch / 8.;
        assert_eq!((d1 * 1000.).round() / 1000., minor);
        let td = if pitch < 1. {
            433. * pitch - 190. * pitch.powf(1.22)
        } else {
            230. * pitch.powf(0.7)
        };
        // Nearest preferred grade step. Check both the continuous
        // approximation and the exact selected grade width independently.
        assert!((width * 1000. - td).abs() <= td * 0.03);
        assert_eq!(row.major_mm(), f64::from(d));
        assert_eq!(row.pitch_mm(), p);
        let (lo, hi) = row.band().unwrap();
        assert!((lo - minor).abs() <= 0.00050001);
        assert!((hi - lo - width).abs() < 1e-10);
    }
}

#[test]
fn unified_hand_examples() {
    for (name, d, n) in [
        ("10-32 UNF", 0.190, 32),
        ("1/4-20 UNC", 0.25, 20),
        ("5/16-18 UNC", 0.3125, 18),
        ("3/8-16 UNC", 0.375, 16),
        ("1/2-13 UNC", 0.5, 13),
    ] {
        let row = standard(&format!("{name}-2B")).unwrap();
        let p: f64 = 1. / f64::from(n);
        let basic = d - 5. * 3_f64.sqrt() * p / 8.;
        let lower = 0.25 * p - 0.4 * p * p;
        let td = if d < 0.25 {
            (0.05 * p.powf(2. / 3.) + 0.03 * p / d - 0.002)
                .max(lower)
                .min(0.394 * p)
        } else {
            lower
        };
        let inch = |x: f64| (x * 1000.).round() / 1000. * 25.4;
        let (lo, hi) = row.band().unwrap();
        for (read, hand) in [
            (row.major_mm(), d * 25.4),
            (row.pitch_mm(), 25.4 * p),
            (lo, inch(basic)),
            (hi, inch(basic + td)),
        ] {
            assert!((read - hand).abs() < 1e-9, "{name} {read} != {hand}");
        }
    }
}
