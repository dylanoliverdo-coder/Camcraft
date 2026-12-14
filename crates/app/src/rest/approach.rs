//! Approach envelope for vertical rapids after a setup change.
//! Uses CamCraft's whole-face proof. No stock centre samples qualify.
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Body, CarryTurn, Dexel, SimOp, sure_box_top};

pub(super) fn faced<'a>(
    base: &Body,
    turns: impl Iterator<Item = &'a CarryTurn>,
    passes: &[SimOp<'_>],
) -> Option<Dexel> {
    let (min, max) = base.continuous_bounds()?;
    let mut corners: [Point3; 8] = std::array::from_fn(|i| {
        Point3::new(
            [min.x, max.x][i & 1],
            [min.y, max.y][(i >> 1) & 1],
            [min.z, max.z][i >> 2],
        )
    });
    let mut crossed = false;
    for turn in turns {
        for p in &mut corners {
            *p = turn.apply(*p);
        }
        crossed = true;
    }
    if !crossed || !corners.iter().all(|p| p.is_finite()) {
        return None;
    }
    let (mut x0, mut x1, mut y0, mut y1, mut z0, mut z1) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for p in corners {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
        z0 = z0.min(p.z);
        z1 = z1.max(p.z);
    }
    if x0 >= x1 || y0 >= y1 || z0 >= z1 {
        return None;
    }
    // Carry all original metal. The sole credit is a set of full
    // passes in the receiving setup covering the entire box, including
    // borders. A missed edge or lane gap leaves the raw warning intact.
    let top = sure_box_top(passes, (x0, x1, y0, y1), z1)?;
    if !top.is_finite() || top <= z0 {
        return None;
    }
    Dexel::block(x0, y0, x1, y1, top, base.dex.cell).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_sim::{
        cl::{Move, MoveKind, Toolpath},
        stock_sim::Columns,
        verify::{Warning, acquit_by_prior},
    };

    #[test]
    fn the_whole_turned_blank_must_be_below_the_rapid() {
        let blank = Body::on_floor(Dexel::block(-5., -4., 5., 4., 0., 0.25).unwrap(), -16.);
        let flip =
            CarryTurn::from_matrix([[1., 0., 0.], [0., -1., 0.], [0., 0., -1.]], [0., 0., -6.])
                .unwrap();
        let pass = |y| {
            Move::new(
                MoveKind::Feed,
                Point3::new(-6., y, 0.),
                Point3::new(6., y, 0.),
                Some(100.),
            )
        };
        let read = |moves: &[Move]| {
            faced(
                &blank,
                [&flip].into_iter(),
                &[SimOp {
                    moves,
                    radius: 2.,
                    ball: false,
                    cone: None,
                    corner: None,
                }],
            )
        };
        assert!(read(&[]).is_none());
        assert!(read(&[pass(-2.)]).is_none());
        assert!(
            read(&[pass(-2.), pass(2.001)]).is_none(),
            "hairline uncut band"
        );
        let top = read(&[pass(-2.), pass(2.)]).expect("the last setup faced the full envelope");
        let rapid = |end| Move::new(MoveKind::Rapid, Point3::new(0., 0., 15.), end, None);
        let path = Toolpath {
            moves: vec![
                rapid(Point3::new(0., 0., 1.)),
                rapid(Point3::new(0., 0., -0.1)),
                rapid(Point3::new(1., 0., 1.)),
            ],
            cycles: vec![],
            notes: vec![],
            comps: vec![],
            threads: vec![],
            probes: vec![],
            breaks: vec![],
            plasma: None,
            skipped: 0,
        };
        let mut warnings = (0..3)
            .map(|at| Warning::RapidInStock { at })
            .collect::<Vec<_>>();
        warnings.push(Warning::PlungeTooDeep {
            at: 1,
            mm: 2.,
            limit_mm: 1.,
        });
        acquit_by_prior(&path, &Columns::of_grid(&top), 1., 1e-6, &mut warnings);
        assert_eq!(
            warnings,
            vec![
                Warning::RapidInStock { at: 1 },
                Warning::RapidInStock { at: 2 },
                Warning::PlungeTooDeep {
                    at: 1,
                    mm: 2.,
                    limit_mm: 1.
                }
            ]
        );
    }
}
