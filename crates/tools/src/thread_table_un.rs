//! Issue #6374 S1: the unified inch thread rows (UNC and UNF) with their class 2B minor-diameter limits and their tap drills.
//!
//! Provenance: ASME B1.1 (Unified Inch Screw Threads), the class 2B internal
//! thread table: basic major diameter, threads per inch and the minor
//! diameter minimum and maximum, in inches, as the standard prints them;
//! the tap drills are the number, letter and fractional drills of the
//! general machinist handbooks (Machinery's Handbook, "Tap drill sizes").
//! Every inch value is kept as the inch number and converted once to
//! millimetres (x 25.4). No vendor table is copied.
//!
//! The rows are the UNC and UNF sizes from No.0 to 1 1/2 in for which the
//! table gives the 2B limits (No.5-44, No.12-28 and 1-12 UNF are not rows:
//! no limits were checked for them, so they are not recognised).
//! Two printed drills lie a hair above the printed 2B maximum (33/64 for
//! 9/16-18, 37/64 for 5/8-18); those two rows name a metric drill inside
//! the band instead, so each tap drill of this table lies in its band.

/// Millimetres per inch (exact).
pub const MM_PER_INCH: f64 = 25.4;

/// The series of an inch row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnSeries {
    /// Unified coarse.
    Unc,
    /// Unified fine.
    Unf,
}

/// A tap drill, in the unit it is sold in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drill {
    /// A number, letter or fractional drill: its diameter in inches.
    In(f64),
    /// A metric drill: its diameter in millimetres.
    Mm(f64),
}

/// One row of the inch table (ASME B1.1, class 2B).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnRow {
    /// The callout, "1/4-20 UNC" or "No.10-32 UNF".
    pub name: &'static str,
    /// The series.
    pub series: UnSeries,
    /// Basic major diameter, inches.
    pub major_in: f64,
    /// Threads per inch.
    pub tpi: f64,
    /// 2B minor diameter minimum, inches.
    pub minor_min_in: f64,
    /// 2B minor diameter maximum, inches.
    pub minor_max_in: f64,
    /// The tap drill.
    pub drill: Drill,
    /// The drill's name ("No.7", "5/16", "13.0 mm").
    pub drill_name: &'static str,
}

impl UnRow {
    /// Basic major diameter, mm.
    #[must_use]
    pub fn major_mm(&self) -> f64 {
        self.major_in * MM_PER_INCH
    }
    /// Pitch, mm.
    #[must_use]
    pub fn pitch_mm(&self) -> f64 {
        MM_PER_INCH / self.tpi
    }
    /// 2B minor diameter minimum, mm.
    #[must_use]
    pub fn minor_min_mm(&self) -> f64 {
        self.minor_min_in * MM_PER_INCH
    }
    /// 2B minor diameter maximum, mm.
    #[must_use]
    pub fn minor_max_mm(&self) -> f64 {
        self.minor_max_in * MM_PER_INCH
    }
    /// The tap drill, mm.
    #[must_use]
    pub fn drill_mm(&self) -> f64 {
        match self.drill {
            Drill::In(d) => d * MM_PER_INCH,
            Drill::Mm(d) => d,
        }
    }
}

#[allow(clippy::too_many_arguments)]
const fn un(name: &'static str, series: UnSeries, major_in: f64, tpi: u32, min_in: f64, max_in: f64, drill: Drill, drill_name: &'static str) -> UnRow {
    UnRow { name, series, major_in, tpi: tpi as f64, minor_min_in: min_in, minor_max_in: max_in, drill, drill_name }
}

/// The UNC and UNF rows.
pub static STD_UN: [UnRow; 44] = [
    un("No.0-80 UNF", UnSeries::Unf, 0.06, 80, 0.0465, 0.0514, Drill::In(0.046875), "3/64"),
    un("No.1-64 UNC", UnSeries::Unc, 0.073, 64, 0.0561, 0.0623, Drill::In(0.0595), "No.53"),
    un("No.1-72 UNF", UnSeries::Unf, 0.073, 72, 0.058, 0.0635, Drill::In(0.0595), "No.53"),
    un("No.2-56 UNC", UnSeries::Unc, 0.086, 56, 0.0667, 0.0737, Drill::In(0.07), "No.50"),
    un("No.2-64 UNF", UnSeries::Unf, 0.086, 64, 0.0691, 0.0752, Drill::In(0.07), "No.50"),
    un("No.3-48 UNC", UnSeries::Unc, 0.099, 48, 0.0764, 0.0845, Drill::In(0.0785), "No.47"),
    un("No.3-56 UNF", UnSeries::Unf, 0.099, 56, 0.0797, 0.0865, Drill::In(0.082), "No.45"),
    un("No.4-40 UNC", UnSeries::Unc, 0.112, 40, 0.0849, 0.0939, Drill::In(0.089), "No.43"),
    un("No.4-48 UNF", UnSeries::Unf, 0.112, 48, 0.0894, 0.0968, Drill::In(0.0935), "No.42"),
    un("No.5-40 UNC", UnSeries::Unc, 0.125, 40, 0.0979, 0.1062, Drill::In(0.1015), "No.38"),
    un("No.6-32 UNC", UnSeries::Unc, 0.138, 32, 0.104, 0.114, Drill::In(0.1065), "No.36"),
    un("No.6-40 UNF", UnSeries::Unf, 0.138, 40, 0.111, 0.119, Drill::In(0.113), "No.33"),
    un("No.8-32 UNC", UnSeries::Unc, 0.164, 32, 0.13, 0.139, Drill::In(0.136), "No.29"),
    un("No.8-36 UNF", UnSeries::Unf, 0.164, 36, 0.134, 0.142, Drill::In(0.136), "No.29"),
    un("No.10-24 UNC", UnSeries::Unc, 0.19, 24, 0.145, 0.156, Drill::In(0.1495), "No.25"),
    un("No.10-32 UNF", UnSeries::Unf, 0.19, 32, 0.156, 0.164, Drill::In(0.159), "No.21"),
    un("No.12-24 UNC", UnSeries::Unc, 0.216, 24, 0.171, 0.181, Drill::In(0.177), "No.16"),
    un("1/4-20 UNC", UnSeries::Unc, 0.25, 20, 0.196, 0.207, Drill::In(0.201), "No.7"),
    un("1/4-28 UNF", UnSeries::Unf, 0.25, 28, 0.211, 0.22, Drill::In(0.213), "No.3"),
    un("5/16-18 UNC", UnSeries::Unc, 0.3125, 18, 0.252, 0.265, Drill::In(0.257), "F"),
    un("5/16-24 UNF", UnSeries::Unf, 0.3125, 24, 0.267, 0.277, Drill::In(0.272), "I"),
    un("3/8-16 UNC", UnSeries::Unc, 0.375, 16, 0.307, 0.321, Drill::In(0.3125), "5/16"),
    un("3/8-24 UNF", UnSeries::Unf, 0.375, 24, 0.33, 0.34, Drill::In(0.332), "Q"),
    un("7/16-14 UNC", UnSeries::Unc, 0.4375, 14, 0.36, 0.376, Drill::In(0.368), "U"),
    un("7/16-20 UNF", UnSeries::Unf, 0.4375, 20, 0.383, 0.395, Drill::In(0.390625), "25/64"),
    un("1/2-13 UNC", UnSeries::Unc, 0.5, 13, 0.417, 0.434, Drill::In(0.421875), "27/64"),
    un("1/2-20 UNF", UnSeries::Unf, 0.5, 20, 0.446, 0.457, Drill::In(0.453125), "29/64"),
    un("9/16-12 UNC", UnSeries::Unc, 0.5625, 12, 0.472, 0.49, Drill::In(0.484375), "31/64"),
    un("9/16-18 UNF", UnSeries::Unf, 0.5625, 18, 0.502, 0.515, Drill::Mm(13.0), "13.0 mm"),
    un("5/8-11 UNC", UnSeries::Unc, 0.625, 11, 0.527, 0.546, Drill::In(0.53125), "17/32"),
    un("5/8-18 UNF", UnSeries::Unf, 0.625, 18, 0.565, 0.578, Drill::Mm(14.5), "14.5 mm"),
    un("3/4-10 UNC", UnSeries::Unc, 0.75, 10, 0.642, 0.663, Drill::In(0.65625), "21/32"),
    un("3/4-16 UNF", UnSeries::Unf, 0.75, 16, 0.682, 0.696, Drill::In(0.6875), "11/16"),
    un("7/8-9 UNC", UnSeries::Unc, 0.875, 9, 0.755, 0.778, Drill::In(0.765625), "49/64"),
    un("7/8-14 UNF", UnSeries::Unf, 0.875, 14, 0.798, 0.814, Drill::In(0.8125), "13/16"),
    un("1-8 UNC", UnSeries::Unc, 1.0, 8, 0.865, 0.89, Drill::In(0.875), "7/8"),
    un("1 1/8-7 UNC", UnSeries::Unc, 1.125, 7, 0.97, 0.998, Drill::In(0.984375), "63/64"),
    un("1 1/8-12 UNF", UnSeries::Unf, 1.125, 12, 1.035, 1.053, Drill::In(1.046875), "1 3/64"),
    un("1 1/4-7 UNC", UnSeries::Unc, 1.25, 7, 1.095, 1.123, Drill::In(1.109375), "1 7/64"),
    un("1 1/4-12 UNF", UnSeries::Unf, 1.25, 12, 1.16, 1.178, Drill::In(1.171875), "1 11/64"),
    un("1 3/8-6 UNC", UnSeries::Unc, 1.375, 6, 1.195, 1.225, Drill::In(1.21875), "1 7/32"),
    un("1 3/8-12 UNF", UnSeries::Unf, 1.375, 12, 1.285, 1.303, Drill::In(1.296875), "1 19/64"),
    un("1 1/2-6 UNC", UnSeries::Unc, 1.5, 6, 1.32, 1.35, Drill::In(1.34375), "1 11/32"),
    un("1 1/2-12 UNF", UnSeries::Unf, 1.5, 12, 1.41, 1.428, Drill::In(1.421875), "1 27/64"),
];
