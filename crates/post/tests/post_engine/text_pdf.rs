//! The text PDF writer (#5911): the file is a valid PDF (header, every
//! cross-reference offset, trailer), a section starts a page, the string
//! characters are escaped, and a character outside Latin-1 prints as `?`.
//! Provenance: our own tests over our own writer; the file structure is
//! checked against ISO 32000-1 section 7.5.
//! Gate map (#5911): covers camcraft_post::text_pdf.

use camcraft_post::text_pdf;

fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

/// The number on the line that follows the last `marker` in `s`.
fn number_after(s: &str, marker: &str) -> usize {
    let at = s.rfind(marker).unwrap_or_else(|| panic!("no {marker}"));
    s[at + marker.len()..].trim_start().lines().next().unwrap_or("").trim().parse().expect("a number")
}

/// A PDF of the form the writer promises: header, every object where the
/// cross-reference table says, startxref at the table, the trailer size.
/// Returns the size of the table (the objects and the free entry).
fn assert_valid(bytes: &[u8]) -> usize {
    let s = text(bytes);
    assert!(s.starts_with("%PDF-1.4\n") && s.ends_with("%%EOF\n"));
    let xref = number_after(&s, "startxref");
    assert!(s[xref..].starts_with("xref\n"), "startxref does not point at the table");
    let table: Vec<&str> = s[xref..].lines().skip(1).collect();
    let count: usize = table[0].split(' ').nth(1).expect("count").parse().expect("count");
    assert_eq!(table[1], "0000000000 65535 f ");
    for n in 1..count {
        let row = table[1 + n];
        assert_eq!(row.len(), 19, "20-byte rows: {row:?}");
        let off: usize = row[..10].parse().expect("offset");
        assert!(s[off..].starts_with(&format!("{n} 0 obj\n")), "object {n} is not at {off}");
    }
    assert!(s.contains(&format!("/Size {count} /Root 1 0 R")), "{s}");
    count
}

#[test]
fn the_writer_makes_a_valid_pdf_of_one_page_and_of_many() {
    let one = text_pdf::build(&["A (line) with \\ and \u{e9} and \u{2603}".to_string()]);
    // catalog, tree, font, one page and its stream.
    assert_eq!(assert_valid(&one), 5 + 1);
    let s = text(&one);
    assert!(s.contains("(A \\(line\\) with \\\\ and \\351 and ?) '"), "{s}");
    let long = "x\n".repeat(150);
    let many = text_pdf::build(&[long, "second section".to_string()]);
    // 150 lines are 3 pages of 66, and the next section starts a page.
    assert_eq!(assert_valid(&many), 3 + 2 * 4 + 1);
    assert!(text(&many).contains("/Count 4"));
    assert_eq!(assert_valid(&text_pdf::build(&[])), 5 + 1, "an empty document has one empty page");
}
