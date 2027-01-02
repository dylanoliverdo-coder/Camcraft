//! The turns the rotary flute pass reads between two poses (#7667): the rotary
//! words that the posted block commands, each on its own straight line.
//! One rule: the pass reads the letters that the post writes. The
//! pose letters jump where the axis passes ±Y (A = ±90: B is free there
//! and `atan2` reads 0 on one side and 180 on the other), so what that
//! jump does depends on the machine:
//!
//! - one A rotary about X: the posts that turn A inside a cut write one
//!   angle about X and count on the short way. Nothing leans along X;
//! - an A-and-B pair: the posts write the joints of the shared solver,
//!   stepped by [`PostedWords`]. With A outer, B stays where the cut does
//!   not need it. With B outer they are the letters as they are, and the
//!   control does turn B 180 degrees in that block - but a B that turns
//!   without end counts on past 180;
//! - every other machine - a chain that is not known, no machine: the
//!   letters, as they are.
//!
//! A move that the post refuses (a pose out of reach, a joint out of
//! its travel, no continuous branch), a C-axis live-tool move and a half
//! turn of a lone A are read by their letters too, where the words or
//! their direction are not known.
//!
//! The machine does not name its post, and the posts can turn two ways
//! round between the same two poses. Then both arcs are read
//! ([`Ways::also`]): the one angle about X beside the pair's joints where
//! these differ, and both sides of a half turn.
//! Provenance: our own `cl::pose` and `cl::tilt_chain` laws, read the
//! way our own posts write them; no vendor material consulted.

use crate::cl::posted_words::PostedWords;
use crate::cl::tilt_chain::{chain_axis, lattice_angle, Chain};
use crate::cl::{angles_to_axis, axis_to_angles, x_tool_angle, Move, MoveKind, Toolpath};

/// Two turns about X closer than this are one arc, and a turn this close
/// to 180 degrees has no known direction: some posts write the angle as
/// it is, the others round to the short way, where float dust picks the
/// side. Ten times the stream's 0.001 degree.
const ARC_EPS: f64 = 0.01;

/// Which rotary words the machine's posts write for a pose.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum RotaryTurns {
    /// The pose letters: the chain is not known.
    #[default]
    Letters,
    /// The machine's only rotary is an A about X: one unwrapped angle.
    LoneA,
    /// An A-and-B pair whose outer rotary is A: the solved joints.
    AOuter(Box<Chain>),
    /// An A-and-B pair whose outer rotary is B: the solved joints are the
    /// pose letters, B counted on where it turns without end.
    BOuter(Box<Chain>),
}

/// One end of a move: the letters, the words where they are known
/// (`[A, B]` of the pair, `[A, 0]` of a lone A), and the one angle about X
/// where the pose has one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct End {
    letters: [f64; 3],
    words: Option<[f64; 2]>,
    about_x: Option<f64>,
}

/// One turn from the pose held coming in to the move's own, each word on
/// its own straight line, as the controller runs them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Swing {
    Letters([f64; 3], [f64; 3]),
    Words([f64; 2], [f64; 2]),
}

/// The turns of one move: the one of the words, and the others that a post
/// for this machine may write instead.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ways {
    pub(super) first: Swing,
    pub(super) also: Vec<Swing>,
}

impl Swing {
    /// The tool axis `s` of the way along. Upright when the letters say
    /// nothing a vector can hold.
    pub(super) fn axis(&self, s: f64) -> [f64; 3] {
        let on = |a: f64, b: f64| a + (b - a) * s;
        match self {
            Swing::Words(a, b) => chain_axis([on(a[0], b[0]), on(a[1], b[1])]),
            Swing::Letters(a, b) => {
                angles_to_axis([on(a[0], b[0]), on(a[1], b[1]), on(a[2], b[2])]).unwrap_or([0.0, 0.0, 1.0])
            }
        }
    }

    /// Whether any word turns inside the move.
    pub(super) fn turns(&self) -> bool {
        match self {
            Swing::Words(a, b) => a != b,
            Swing::Letters(a, b) => a != b,
        }
    }

    /// The widest turn of A or B, degrees (the sample count's).
    pub(super) fn widest(&self) -> f64 {
        let of = |a: &[f64], b: &[f64]| (b[0] - a[0]).abs().max((b[1] - a[1]).abs());
        match self {
            Swing::Words(a, b) => of(a, b),
            Swing::Letters(a, b) => of(a, b),
        }
    }
}

/// Whether a machine with another chain can turn some move of `path` by
/// another arc than `turns` or than the pose letters: a verdict read on
/// one chain then says nothing sure about the next. Every chain agrees
/// where the tool turns about X alone, by less than half a turn, with B
/// still, and the words of `turns` run the letters' own arc.
#[must_use]
pub fn rotary_turns_matter(turns: &RotaryTurns, path: &Toolpath) -> bool {
    let mut track = Track::new(turns, path.moves.first());
    path.moves.iter().any(|m| {
        let from = track.at.letters;
        let ways = track.step(m);
        let to = track.at.letters;
        if from == to && ways.also.is_empty() && !ways.first.turns() {
            return false;
        }
        let x = |l: [f64; 3]| x_tool_angle(l.map(lattice_angle));
        let one_arc = x(from).zip(x(to)).is_some_and(|(a, b)| from[1] == to[1] && (b - a).abs() < 180.0 - ARC_EPS);
        let mid = Swing::Letters(from, to).axis(0.5);
        let same = |w: &Swing| w.axis(0.5).iter().zip(&mid).all(|(p, q)| (p - q).abs() < 1e-4);
        m.rotary.is_some() || !one_arc || !same(&ways.first) || !ways.also.iter().all(same)
    })
}

/// The pose held over a path, stepped move by move as a post steps it.
pub(super) struct Track<'a> {
    turns: &'a RotaryTurns,
    at: End,
    /// The pair's words, stepped as the post steps them.
    posted: Option<PostedWords<'a>>,
}

impl<'a> Track<'a> {
    /// Standing on the first move's own pose, upright when it has none.
    pub(super) fn new(turns: &'a RotaryTurns, first: Option<&Move>) -> Self {
        let letters = first.and_then(|m| m.axis).map_or([0.0; 3], axis_to_angles);
        let posted = match turns {
            RotaryTurns::AOuter(chain) | RotaryTurns::BOuter(chain) => Some(PostedWords::new(chain)),
            RotaryTurns::Letters | RotaryTurns::LoneA => None,
        };
        let mut t = Self { turns, at: End { letters, words: None, about_x: None }, posted: posted.clone() };
        t.at = t.end(letters, false);
        // Standing there is no move: the post holds nothing yet.
        t.posted = posted;
        t
    }

    /// The move's turns; a move that states no axis keeps the pose. A
    /// C-axis live-tool move writes its C and no pose of ours, so the
    /// words after it are not known.
    pub(super) fn step(&mut self, m: &Move) -> Ways {
        let from = self.at;
        if m.rotary.is_some() {
            self.at = End { letters: m.axis.map_or(from.letters, axis_to_angles), words: None, about_x: None };
        } else if let Some(a) = m.axis {
            self.at = self.end(axis_to_angles(a), m.kind != MoveKind::Rapid);
        }
        self.ways(from, self.at)
    }

    fn ways(&self, from: End, to: End) -> Ways {
        let letters = Swing::Letters(from.letters, to.letters);
        let known = from.words.zip(to.words).map(|(a, b)| match self.turns {
            RotaryTurns::BOuter(_) => Swing::Letters([a[0], a[1], 0.0], [b[0], b[1], 0.0]),
            _ => Swing::Words(a, b),
        });
        let Some((a, b)) = from.about_x.zip(to.about_x) else {
            return Ways { first: known.unwrap_or(letters), also: Vec::new() };
        };
        let arc = |to: f64| Swing::Words([a, 0.0], [to, 0.0]);
        if (b - a).abs() > 180.0 - ARC_EPS {
            // Over the top or underneath: either can be the posted one.
            let first = known.filter(|_| *self.turns != RotaryTurns::LoneA).unwrap_or(letters);
            return Ways { first, also: vec![arc(b), arc(b - 360.0 * (b - a).signum())] };
        }
        // With B still, the pair's A runs the same arc if it turns as far.
        let same = matches!(known, Some(Swing::Words(p, q)) if p[1] == q[1] && (q[0] - p[0] - (b - a)).abs() < ARC_EPS);
        let also = if same || from == to { Vec::new() } else { vec![arc(b)] };
        Ways { first: known.unwrap_or(letters), also }
    }

    /// The words held now (the tests' view).
    #[cfg(test)]
    pub(super) fn words(&self) -> Option<[f64; 2]> {
        self.at.words
    }

    fn end(&mut self, letters: [f64; 3], cut: bool) -> End {
        let about_x = match self.turns {
            RotaryTurns::Letters | RotaryTurns::BOuter(_) => None,
            RotaryTurns::LoneA | RotaryTurns::AOuter(_) => self.about_x(letters),
        };
        let words = match &mut self.posted {
            Some(posted) => posted.step(letters, cut),
            None => about_x.map(|a| [a, 0.0]),
        };
        End { letters, words, about_x }
    }

    /// The angle about X, counted on from the held one the short way
    /// (-180 included, 180 not: the posts' own `Math.round`), read off
    /// the letters at the stream's 0.001 degree.
    fn about_x(&self, letters: [f64; 3]) -> Option<f64> {
        let t = x_tool_angle(letters.map(lattice_angle))?;
        let Some(held) = self.at.about_x else { return Some(t) };
        let d = t - held;
        Some(held + d - 360.0 * (d / 360.0 + 0.5).floor())
    }
}
