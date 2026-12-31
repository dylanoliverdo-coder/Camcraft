//! The page of `cargo xtask review-brief` (#9750): sections with a line budget, a cut that says its size, and the
//! quotation of text that other people wrote.
//! Provenance: the limits of issue #9750; the Markdown quotation of CommonMark; our own code.

/// The page has at most this number of lines.
pub const PAGE: usize = 200;
/// A quoted line is cut after this number of characters.
const QUOTE: usize = 220;

/// One part of the page. `cap` counts its lines without the heading; free lines of other parts go to a part that
/// needs more, in the order of `Section::greed` (0 takes nothing more).
#[derive(Debug, Clone, Default)]
pub struct Section {
    pub title: String,
    pub lines: Vec<String>,
    pub cap: usize,
    pub greed: u8,
}

impl Section {
    pub fn new(title: &str, cap: usize, greed: u8) -> Section {
        Section { title: title.to_string(), lines: Vec::new(), cap, greed }
    }

    pub fn push(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }
}

/// The page: each part with its heading, never more than `PAGE` lines.
pub fn render(title: &str, sections: &[Section]) -> String {
    // The title, and a blank line and a heading for each part.
    let fixed = 1 + 2 * sections.len();
    let mut room: Vec<usize> = sections.iter().map(|s| s.lines.len().min(s.cap)).collect();
    let mut free = PAGE.saturating_sub(fixed + room.iter().sum::<usize>());
    let mut order: Vec<usize> = (0..sections.len()).filter(|&i| sections[i].greed > 0).collect();
    order.sort_by_key(|&i| sections[i].greed);
    for i in order {
        let more = (sections[i].lines.len() - room[i]).min(free);
        room[i] += more;
        free -= more;
    }
    let mut out = vec![title.to_string()];
    for (s, &n) in sections.iter().zip(&room) {
        out.push(String::new());
        out.push(format!("## {}", s.title));
        out.extend(cut(&s.lines, n));
    }
    out.truncate(PAGE);
    out.join("\n") + "\n"
}

/// The first lines that fit in `n`; a cut takes the last one of them to say how many lines it left out.
pub fn cut(lines: &[String], n: usize) -> Vec<String> {
    if lines.len() <= n {
        return lines.to_vec();
    }
    let keep = n.saturating_sub(1);
    let mut out = lines[..keep].to_vec();
    out.push(format!("({} more lines of this part are left out)", lines.len() - keep));
    out
}

/// Text that is safe in a page: one line, no HTML, no picture, no control or direction character.
pub fn plain(text: &str) -> String {
    let hidden = |c: char| {
        matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let mut s: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|&c| !hidden(c)).collect();
    s = s.replace('<', "&lt;").replace("![", "&#33;[");
    let s = s.trim();
    if s.chars().count() <= QUOTE {
        return s.to_string();
    }
    s.chars().take(QUOTE).collect::<String>() + " ..."
}

/// One line of a quotation.
pub fn quote(text: &str) -> String {
    format!("> {}", plain(text))
}

/// A path or a name in backticks; a backtick in it cannot end the code span.
pub fn code(text: &str) -> String {
    format!("`{}`", plain(text).replace('`', "'"))
}

/// The one way to write a "no" or a "none" (review 6542175170 of #9763): the claim stands only when nothing is
/// `missing`. If not, the line says "not known" and names what was not read.
pub fn none(what: &str, claim: &str, missing: &[String]) -> String {
    if missing.is_empty() {
        return format!("{what}: {claim}");
    }
    format!("{what}: not known. Nothing found in the part that was read. NOT READ: {}", plain(&list(missing, 6)))
}

/// Up to `n` entries, then the number of the others.
pub fn list(entries: &[String], n: usize) -> String {
    let shown = entries.iter().take(n).cloned().collect::<Vec<_>>().join(", ");
    match entries.len().saturating_sub(n) {
        0 => shown,
        more => format!("{shown} (+{more} more)"),
    }
}
