//! #9377: the proof that counts where several operations show one place.
//! Provenance: our own rule, no outside source.

use super::Proof::{self, OwnBox, Part, Start, Uncut};
use super::one_each;

/// Each order of `list`.
fn orders(list: &[Proof]) -> Vec<Vec<Proof>> {
    if list.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for i in 0..list.len() {
        let mut rest = list.to_vec();
        let first = rest.remove(i);
        out.extend(orders(&rest).into_iter().map(|o| [vec![first], o].concat()));
    }
    out
}

#[test]
fn the_strictest_proof_of_a_place_counts_in_each_order() {
    for (sources, want) in [
        (vec![Uncut, Uncut], Uncut),
        (vec![Uncut, Start], Start),
        (vec![Uncut, Part], Part),
        (vec![Start, Part], Part),
        (vec![Uncut, Start, Part], Part),
        (vec![OwnBox, OwnBox], OwnBox),
        // The box of the setup's own is read with the part. A different source does not leave the place out.
        (vec![OwnBox, Start], Part),
        (vec![OwnBox, OwnBox, Uncut], Part),
        (vec![OwnBox, Uncut, Start, Part], Part),
    ] {
        for order in orders(&sources) {
            // A place on each side is not mixed in.
            let near = order.iter().map(|p| ([0.0, -20.0, 0.0], *p));
            let places = [([0.0, -40.0, 0.0], Uncut)].into_iter().chain(near).chain([([0.0, 20.0, 0.0], Uncut)]).collect();
            let got: Vec<Proof> = one_each(places).into_iter().map(|(_, p)| p).collect();
            assert_eq!(got, [Uncut, want, Uncut], "{order:?}");
        }
    }
}
