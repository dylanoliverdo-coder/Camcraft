//! A small PDF writer for text documents (#5911, first user: the setup
//! sheet of the app): plain text pages in the built-in Courier font, A4,
//! no outside program and no crate. It knows strings and bytes only: no
//! document, no world.
//! Provenance: ISO 32000-1 (PDF 1.4) file structure - header, numbered
//! objects, cross-reference table, trailer - read from the public spec.

/// Characters on one line: 515 pt of width at 5.4 pt (Courier 9 pt).
const COLS: usize = 95;
/// Lines on one page: 762 pt of height at 11 pt.
const ROWS: usize = 66;

/// One PDF string character. Printable ASCII goes as it is, with the
/// three string-special characters escaped. A Latin-1 character goes as an
/// octal escape (the font is WinAnsi). Any other character goes as `?`:
/// visible, never dropped.
fn push_char(out: &mut String, c: char) {
    match c {
        '(' | ')' | '\\' => {
            out.push('\\');
            out.push(c);
        }
        ' '..='~' => out.push(c),
        '\t' => out.push(' '),
        '\u{a0}'..='\u{ff}' => out.push_str(&format!("\\{:03o}", u32::from(c))),
        _ => out.push('?'),
    }
}

/// `text` cut into lines of at most `COLS` characters.
fn wrap(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().filter(|c| *c != '\r').collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(COLS).map(|c| c.iter().collect()).collect()
}

/// The content stream of one page.
fn page_stream(lines: &[String]) -> String {
    let mut s = String::from("BT\n/F1 9 Tf\n11 TL\n40 802 Td\n");
    for line in lines {
        s.push('(');
        line.chars().for_each(|c| push_char(&mut s, c));
        s.push_str(") '\n");
    }
    s.push_str("ET\n");
    s
}

/// The bytes of a PDF with one or more pages for each section: a section
/// starts on a new page. A document with no text has one empty page.
#[must_use]
pub fn build(sections: &[String]) -> Vec<u8> {
    let mut pages: Vec<Vec<String>> = Vec::new();
    for section in sections {
        let lines: Vec<String> = section.lines().flat_map(wrap).collect();
        pages.extend(lines.chunks(ROWS).map(<[String]>::to_vec));
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    // Objects: 1 catalog, 2 page tree, 3 font, then a page and its
    // content stream for each page.
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    for (i, lines) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        let stream = page_stream(lines);
        objects.push(format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for o in &offsets {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    out.into_bytes()
}
