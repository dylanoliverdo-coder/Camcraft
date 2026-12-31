//! Which way a turning nose ride cuts along the bar (#8351): from the
//! free end toward the chuck, or from the chuck end away from it, and
//! how a ride of each way enters and leaves its cut.
//!
//! An insert cuts with the quarter of its nose that its orientation
//! names (`camcraft_tools::orientation`): a right-hand OD tool
//! (orientation 2) and a boring bar (3) lead with their -Z side, so
//! they feed toward the chuck; orientations 1 and 4 lead with +Z. A
//! ride the wrong way cuts with the trailing side of the insert. The
//! offset curve is the same either way - the max-of-claims (or, in a
//! bore, min-of-claims) construction does not read a direction - so
//! only the walk and its two ends change:
//!
//! - away from the chuck: the walk of M5.2 B, a radial plunge at the
//!   window's bottom, the ride ascending, the exit of #229 at its top;
//! - toward the chuck, where the part ends at the window's top: the
//!   nose comes down in free air in front of the part's and the bar's
//!   free end, and feeds along the first ride radius onto the ride.
//!   Past the part's end there is no part to gouge, only bar, which
//!   the ride is there to cut. Where the part runs on past the
//!   window's top, the lead is radial at the plunge feed, the time
//!   reverse of the #229 exit. The ride descends, and leaves the
//!   window's bottom radially at the plunge feed - the time reverse of
//!   the plunge of the other way.
//!
//! Provenance: lathe tool orientation and cutting direction from the
//! LinuxCNC Lathe User Information (public docs, section 3) and
//! machine-tool handbook practice (a turning cycle starts in front of
//! the bar's free end and feeds toward the chuck). Our own design
//! otherwise; no vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};

use super::prof::Exit;
use super::profile;
use super::stock::StockEnv;

/// Which way along the bar a turning ride cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutWay {
    /// From the free end toward the chuck (-Z): an insert that leads
    /// with its -Z side - orientations 2 and 3, the defaults.
    TowardChuck,
    /// From the chuck end toward the free end (+Z): an insert that
    /// leads with its +Z side - orientations 1 and 4.
    AwayFromChuck,
}

/// How far the part must run past the window's top to count as running
/// on (mm): a window at the part's own end reads it to the float.
const ON: f64 = 1e-6;

/// How a ride enters and leaves its cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ends {
    /// Away from the chuck: a radial plunge at the window's bottom, the
    /// ride ascending, the exit at its top.
    Up(Exit),
    /// Toward the chuck: in at the window's top - `Some(front)`, from
    /// free air at station `front` along the first ride radius; `None`,
    /// by a radial lead at the plunge feed - the ride descending, out
    /// radially at the window's bottom at the plunge feed.
    Down(Option<f64>),
}

impl Ends {
    /// The ends of a ride of `way` whose window tops out at station
    /// `s_hi`, on a part whose silhouette ends at station `part_end`,
    /// inside `stock`, for a nose whose moves stand `reach` inside its
    /// steel (the nose radius plus the tolerance).
    pub(crate) fn of(way: CutWay, stock: Option<StockEnv>, s_hi: f64, part_end: f64, reach: f64) -> Ends {
        match way {
            CutWay::AwayFromChuck => Ends::Up(Exit::inside(stock, s_hi)),
            CutWay::TowardChuck if part_end > s_hi + ON => Ends::Down(None),
            CutWay::TowardChuck => {
                let bar_end = stock.map_or(s_hi, |e| if e.s_top.is_finite() { e.s_top.max(s_hi) } else { s_hi });
                Ends::Down(Some(bar_end + reach.max(0.0)))
            }
        }
    }
}

/// One rung's walk on `cl` (stations ascending), between the rapids
/// radius `rho_clear` and the cut, by `ends`.
pub(crate) fn ride(
    b: &mut PathBuilder,
    f: &profile::Frame,
    cl: &[(f64, f64)],
    rho_clear: f64,
    feed: f64,
    plunge_feed: f64,
    ends: Ends,
) {
    let (Some(first), Some(last)) = (cl.first(), cl.last()) else { return };
    let p = |q: &(f64, f64)| f.point(q.1, q.0);
    match ends {
        Ends::Up(exit) => {
            b.push(MoveKind::Rapid, f.point(rho_clear, first.0), None);
            b.push(MoveKind::Feed, p(first), Some(plunge_feed));
            for q in &cl[1..] {
                b.push(MoveKind::Feed, p(q), Some(feed));
            }
            let out = f.point(rho_clear, last.0);
            match exit {
                Exit::Rapid => b.push(MoveKind::Rapid, out, None),
                Exit::Feed => b.push(MoveKind::Feed, out, Some(plunge_feed)),
            }
        }
        Ends::Down(front) => {
            match front {
                Some(s) => {
                    b.push(MoveKind::Rapid, f.point(rho_clear, s), None);
                    b.push(MoveKind::Rapid, f.point(last.1, s), None);
                }
                None => b.push(MoveKind::Rapid, f.point(rho_clear, last.0), None),
            }
            b.push(MoveKind::Feed, p(last), Some(plunge_feed));
            for q in cl[..cl.len() - 1].iter().rev() {
                b.push(MoveKind::Feed, p(q), Some(feed));
            }
            b.push(MoveKind::Feed, f.point(rho_clear, first.0), Some(plunge_feed));
        }
    }
}
