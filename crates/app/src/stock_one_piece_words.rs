//! The words for a piece whose setups do not say one material (`stock_one_piece`): the row, the line of
//! the gate, the line on the stock page, and each way out.
//! Provenance: our own words.

use super::{Piece, Said, reference};
use crate::tools::WorkMaterial;

/// "Setup1", "Setup1 and Setup2", "Setup1, Setup2 and Setup3".
#[must_use]
pub fn list(said: &[&Said]) -> String {
    let names: Vec<&str> = said.iter().map(|s| s.setup.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The verb for one setup or for several.
pub(super) fn verb<'a>(said: &[&Said], one: &'a str, more: &'a str) -> &'a str {
    if said.len() == 1 { one } else { more }
}

/// A material as it is stated: "Brass", or "Brass (document)" where the document speaks.
fn stated(material: WorkMaterial, of_document: bool) -> String {
    format!("{}{}", material.label(), if of_document { " (document)" } else { "" })
}

impl Piece {
    /// "Setup1 says Mild steel, Setup2 and Setup3 say Brass (document)"
    pub(crate) fn says(&self) -> String {
        let mut groups: Vec<(WorkMaterial, bool, Vec<&Said>)> = Vec::new();
        for said in self.stating() {
            let Some(m) = said.material else { continue };
            match groups.iter_mut().find(|(n, of_document, _)| (*n, *of_document) == (m, said.of_document)) {
                Some((.., all)) => all.push(said),
                None => groups.push((m, said.of_document, vec![said])),
            }
        }
        let words = groups.iter().map(|(m, of_document, all)| format!("{} {} {}", list(all), verb(all, "says", "say"), stated(*m, *of_document)));
        words.collect::<Vec<_>>().join(", ")
    }

    /// "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass", or
    /// "Setup2 states no material. Setup1 says Mild steel for the same piece"
    #[must_use]
    pub fn title(&self) -> String {
        if !self.is_held() {
            let silent = self.silent();
            return format!("{} {} no material. {} for the same piece", list(&silent), verb(&silent, "states", "state"), self.says());
        }
        let many = match self.materials().len() {
            2 => "two".to_owned(),
            3 => "three".to_owned(),
            n => n.to_string(),
        };
        format!("One piece, {many} materials: {}", self.says())
    }

    /// "Setup2 cuts what Setup1 leaves behind", or
    /// "its tools do not take their numbers for Mild steel"
    #[must_use]
    pub fn facts(&self) -> String {
        if self.is_held() {
            let mut groups: Vec<(&Said, Vec<&Said>)> = Vec::new();
            for cut in self.differing() {
                let Some(of) = self.against(cut) else { continue };
                match groups.iter_mut().find(|(s, _)| *s == of) {
                    Some((_, all)) => all.push(cut),
                    None => groups.push((of, vec![cut])),
                }
            }
            let facts = groups.iter().map(|(of, cut)| format!("{} {} what {} leaves behind", list(cut), verb(cut, "cuts", "cut"), of.setup));
            return facts.collect::<Vec<_>>().join(", and ");
        }
        let silent = self.silent();
        if silent.iter().all(|s| s.cuts.is_empty()) {
            return "nothing cuts there yet".to_owned();
        }
        let m = reference(&self.0).and_then(|s| s.material).map_or("", |m| m.label());
        format!("{} tools do not take their numbers for {m}", verb(&silent, "its", "their"))
    }

    /// What the page of `setup` says: which other material the piece has, and that the post waits.
    #[must_use]
    pub fn note(&self, setup: &str) -> Option<String> {
        let its = self.0.iter().find(|s| s.setup == setup)?;
        // Two setups are compared where both cut, or where one of them is a reference of the other one.
        let of = |a: &Said, b: &Said| self.against(a) == Some(b);
        let pair = |s: &Said| !s.cuts.is_empty() && !its.cuts.is_empty() || of(s, its) || of(its, s);
        its.material?;
        let others: Vec<&Said> = self.0.iter().filter(|s| s.material.is_some() && s.material != its.material && pair(s)).collect();
        let says: Vec<String> = others.iter().filter_map(|s| Some(format!("{} says {}", s.setup, stated(s.material?, s.of_document)))).collect();
        let agree = verb(&others, "the two", "they");
        (!says.is_empty()).then(|| format!("{} for the same piece. The post waits until {agree} agree.", says.join(", ")))
    }

    /// This is about `setup`, nobody picked its source, and the own stock there ends it, alone or with the
    /// one of each other setup.
    #[must_use]
    pub fn can_pick(&self, setup: &str) -> bool {
        let about = |s: &Said| if self.is_held() { self.note(setup).is_some() } else { self.silent().contains(&s) };
        let at = self.0.iter().skip(1).position(|s| s.setup == setup && !s.picked && s.can_own && about(s)).map(|i| i + 1);
        at.is_some_and(|i| self.agree_after(&[i]) || self.each_pick().is_some())
    }

    /// What the page of `setup` says after [`Self::note`]: how to say that it is another piece. A warning
    /// has no such line, so it names the other material first.
    #[must_use]
    pub fn pick_line(&self, setup: &str) -> Option<String> {
        let other = if self.is_held() { String::new() } else { format!("{} for the same piece. ", self.says()) };
        self.can_pick(setup).then(|| format!("{other}If it is another piece, click \"Its own stock\"."))
    }

    /// The instruction where one pick is not enough.
    #[must_use]
    pub fn each_pick(&self) -> Option<&'static str> {
        (self.with_own_stock().is_none() && self.with_each_own_stock()).then_some("pick \"Its own stock\" for each setup that is another piece")
    }

    /// How to give `material` to the piece, in words.
    #[must_use]
    pub fn way(&self, material: WorkMaterial) -> String {
        let m = material.label();
        let (bare, on): (Vec<&Said>, Vec<&Said>) = self.to_change(material).into_iter().partition(|s| s.block.is_none());
        let state = format!("state {m} on the stock of {}", list(&on));
        let give = format!("give {} a stock and state {m} there", list(&bare));
        match self.why_not(material) {
            None => state,
            Some(_) if !bare.is_empty() && on.is_empty() => give,
            Some(_) if !bare.is_empty() => format!("{state} and {give}"),
            Some(why) => format!("give {m} by hand ({why})"),
        }
    }

    /// The line of the gate or of the warning, with each way out.
    #[must_use]
    pub fn problem(&self) -> String {
        let mut ways: Vec<String> = self.materials().iter().map(|m| self.way(*m)).collect();
        if let Some(name) = self.with_own_stock() {
            ways.push(format!("let {name} start from its own stock if it is another piece"));
        }
        ways.extend(self.each_pick().map(str::to_owned));
        let (title, ways) = (self.title(), ways.join(", or "));
        if self.is_held() {
            format!("{}, and {} - {ways}", title.replacen("One", "one", 1), self.facts())
        } else {
            format!("{title}: {} - {ways}", self.facts())
        }
    }
}
