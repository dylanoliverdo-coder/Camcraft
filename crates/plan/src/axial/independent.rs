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

#[test]
fn every_table_band_from_pitch_and_nominal() {
    for r in STD_METRIC {
        let (major, pitch) = r.name[1..].split_once('x').unwrap();
        let d: f64 = major.parse().unwrap();
        let p: f64 = pitch.parse().unwrap();
        assert_eq!((r.major, r.pitch), (d, p));
        let (lo, hi) = StdName::Metric(r).band().unwrap();
        let basic = d - 5. * 3_f64.sqrt() * p / 8.;
        // The native coefficient is given to four places.
        assert!((lo - basic).abs() <= 0.00005 * p, "{}", r.name);
        let td = if p < 1. {
            433. * p - 190. * p.powf(1.22)
        } else {
            230. * p.powf(0.7)
        };
        // Smallest pitch in this series uses the finer grade (0.8).
        // The discrete preferred widths differ from the continuous law.
        let width = if p == 0.25 { td * 0.8 } else { td };
        assert!(
            ((hi - lo) * 1000. - width).abs() <= width * 0.05,
            "{}",
            r.name
        );
    }
    for r in &STD_UN {
        let (size, suffix) = r.name.split_once('-').unwrap();
        let d = if let Some(n) = size.strip_prefix("No.") {
            0.06 + 0.013 * n.parse::<f64>().unwrap()
        } else if let Some((a, b)) = size.split_once('/') {
            let (whole, n) = a.split_once(' ').unwrap_or(("0", a));
            whole.parse::<f64>().unwrap() + n.parse::<f64>().unwrap() / b.parse::<f64>().unwrap()
        } else {
            size.parse::<f64>().unwrap()
        };
        let p = 1.
            / suffix
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<f64>()
                .unwrap();
        let row = StdName::Un(r);
        assert!((row.major_mm() - d * 25.4).abs() < 1e-10);
        assert!((row.pitch_mm() - p * 25.4).abs() < 1e-10);
        let basic = d - 5. * 3_f64.sqrt() * p / 8.;
        let lower = 0.25 * p - 0.4 * p * p;
        let width = if d < 0.25 {
            (0.05 * p.powf(2. / 3.) + 0.03 * p / d - 0.002)
                .max(lower)
                .min(0.394 * p)
        } else {
            lower
        };
        let scale = if d < 0.138 { 10000. } else { 1000. };
        let (lo, hi) = row.band().unwrap();
        let rounded = |x: f64| (x * scale).round() / scale;
        let four = |x: f64| (x * 10000.).round() / 10000.;
        // Four upper limits use intermediate rounding in inch units.
        let upper = match r.name {
            "No.1-64 UNC" | "No.1-72 UNF" | "No.10-24 UNC" | "7/8-14 UNF" => {
                four(basic) + four(width)
            }
            _ => basic + width,
        };
        assert!((lo / 25.4 - rounded(basic)).abs() < 1e-10, "{}", r.name);
        assert!((hi / 25.4 - rounded(upper)).abs() < 1e-10, "{}", r.name);
    }
}
