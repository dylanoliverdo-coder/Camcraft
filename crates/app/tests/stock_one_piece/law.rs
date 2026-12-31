//! Which posts must be held, by the metal that is measured ([`super::metal`]) and the words: two setups
//! that cut one piece of metal and state different materials.
//! Provenance: our own tests.

use std::collections::{BTreeMap, BTreeSet};

use super::metal::Body;

/// A setup as the user sees it.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its own word, else the one of the document.
    pub says: Option<String>,
    pub has_stock: bool,
    pub cuts: bool,
    /// Somebody picked its own stock.
    pub own_picked: bool,
    /// Its page says that it takes over what the setup before it leaves behind.
    pub on_the_page: bool,
}

/// The setups that hold the post, each with the one that it is compared with, and those of a warning.
pub type Law = (BTreeMap<usize, usize>, BTreeSet<usize>);

/// The rule in words. The metal in a setup is the one that the last cut in the body was made in, or the
/// block that the body is made of. The own stock that somebody picked is other metal. The setup that the
/// page names is on the same piece, as in #9632.
pub fn law(rows: &[Row], bodies: &[Option<Body>]) -> Option<Law> {
    let mut piece: Vec<usize> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let body = bodies[i].as_ref()?;
        let metal = Some(body.cuts.last().copied().unwrap_or(body.block)).filter(|k| *k < i && !row.own_picked).map(|k| piece[k]);
        let page = (row.on_the_page && i > 0).then(|| piece[i - 1]);
        if let (Some(metal), Some(page)) = (metal, page) {
            piece.iter_mut().filter(|p| **p == page).for_each(|p| *p = metal);
        }
        piece.push(metal.or(page).unwrap_or(i));
    }
    let page = pages(rows);
    let (wide, pages) = (rule(rows, &piece, |r| r.has_stock || r.cuts), rule(rows, &page, |r| r.has_stock));
    // A setup is named one time, against the reference of the piece where that is another material.
    let mut held = pages.0;
    held.extend(wide.0);
    let on_held: BTreeSet<usize> = held.keys().map(|i| piece[*i]).collect();
    let warned = wide.1.into_iter().chain(pages.1).filter(|i| !on_held.contains(&piece[*i])).collect();
    Some((held, warned))
}

/// The hold of #9632 alone, with the blocks that the pages name.
pub fn of_the_pages(rows: &[Row]) -> Law {
    rule(rows, &pages(rows), |r| r.has_stock)
}

fn pages(rows: &[Row]) -> Vec<usize> {
    let mut page: Vec<usize> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        page.push(if row.on_the_page && i > 0 { page[i - 1] } else { i });
    }
    page
}

/// One reading. `on`: the piece of each setup. `counts`: a piece starts at the first setup where it is true.
fn rule(rows: &[Row], on: &[usize], counts: impl Fn(&Row) -> bool) -> Law {
    let mut pieces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, piece) in on.iter().enumerate() {
        pieces.entry(*piece).or_default().push(i);
    }
    let (mut held, mut warned) = (BTreeMap::new(), BTreeSet::new());
    for piece in pieces.into_values() {
        let piece: Vec<usize> = piece.into_iter().skip_while(|i| !counts(&rows[*i])).collect();
        let Some(reference) = piece.iter().copied().find(|i| rows[*i].says.is_some()) else { continue };
        let cuts: Vec<usize> = piece.iter().copied().filter(|i| rows[*i].cuts && rows[*i].says.is_some()).collect();
        held.extend(cuts.iter().filter(|i| rows[**i].says != rows[reference].says).map(|i| (*i, reference)));
        warned.extend(piece.iter().copied().filter(|i| rows[*i].says.is_none() && (rows[*i].cuts || *i == piece[0] && !cuts.is_empty())));
    }
    (held, warned)
}
