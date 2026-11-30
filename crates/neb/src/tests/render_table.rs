//! Unit tests for `render_table`.

use crate::output::{self, Role, Stream};
use std::fmt::Write as _;

use crate::render::table::*;

/// The table as the text it writes to stdout.
trait Render {
    fn render(&self, target: Target) -> String;
}

impl<const N: usize> Render for Table<N> {
    fn render(&self, target: Target) -> String {
        self.draw(target).to_string()
    }
}

const TERMINAL: Target = Target::Terminal {
    colour: false,
    width: None,
};

/// Where each column of `line` starts: after a gutter of two or more
/// spaces, in a line whose cells hold no spaces of their own.
fn starts(line: &str) -> Vec<usize> {
    let mut starts = vec![0];
    let bytes = line.as_bytes();
    for i in 2..bytes.len() {
        if bytes[i] != b' ' && bytes[i - 1] == b' ' && bytes[i - 2] == b' ' {
            starts.push(i);
        }
    }
    starts
}

fn fruit() -> Table<3> {
    let mut t = Table::new([
        Column::left("NAME"),
        Column::left("COLOUR"),
        Column::right("COUNT"),
    ]);
    t.row([Cell::bold("fig"), Cell::plain("purple"), Cell::muted("5")]);
    t.row([
        Cell::bold("clementine"),
        Cell::plain("orange"),
        Cell::muted("150"),
    ]);
    t.row([Cell::bold("kiwi"), Cell::plain("green"), Cell::muted("12")]);
    t
}

#[test]
fn terminal_table_has_header_and_two_space_gutters() {
    let drawn = fruit().render(TERMINAL);
    let lines: Vec<&str> = drawn.lines().collect();
    assert_eq!(lines.len(), 4, "a header and three records: {drawn:?}");
    assert_eq!(lines[0], "NAME        COLOUR  COUNT");
    assert_eq!(lines[1], "fig         purple      5");
    assert_eq!(lines[2], "clementine  orange    150");
    assert_eq!(lines[3], "kiwi        green      12");
    // Every column starts in the same place on every line, and the
    // widest cell sets it: `clementine`, then the two-space gutter.
    for line in &lines {
        assert_eq!(starts(line)[..2], [0, "clementine".len() + 2], "{line:?}");
        assert!(!line.contains('\t') && !line.ends_with(' '), "{line:?}");
    }
}

#[test]
fn numbers_are_right_aligned() {
    let drawn = fruit().render(TERMINAL);
    let lines: Vec<&str> = drawn.lines().collect();
    assert!(lines[0].ends_with("COUNT"), "{:?}", lines[0]);
    let end = lines[0].len();
    for (line, count) in lines[1..].iter().zip(["5", "150", "12"]) {
        assert_eq!(line.len(), end, "{line:?}");
        assert!(line.ends_with(&format!(" {count}")), "{line:?}");
    }
}

#[test]
fn absent_cell_renders_as_dash() {
    let mut t = Table::new([Column::left("ID"), Column::left("TAGS")]);
    t.row([Cell::bold("untagged"), Cell::muted("")]);
    t.row([Cell::bold("blank"), Cell::muted("  ")]);
    t.row([Cell::bold("tagged"), Cell::muted("a,b")]);
    assert_eq!(
        t.render(TERMINAL),
        "ID        TAGS\nuntagged  -\nblank     -\ntagged    a,b\n"
    );
    assert_eq!(
        t.render(Target::Piped),
        "untagged\t-\nblank\t-\ntagged\ta,b\n"
    );
}

/// STD-01 §R15: with no width known, nothing is cut.
#[test]
fn no_width_means_no_truncation() {
    let title = "long ".repeat(100);
    let title = title.trim_end();
    assert!(title.len() >= 499);
    let mut t = Table::new([Column::left("ID"), Column::left("TITLE")]);
    t.row([Cell::bold("a"), Cell::plain(title)]);
    for target in [
        TERMINAL,
        Target::Terminal {
            colour: true,
            width: None,
        },
        Target::Piped,
    ] {
        let drawn = t.render(target);
        assert!(drawn.contains(title), "{target:?}: {drawn:?}");
        assert!(!drawn.contains('…'), "{target:?}: {drawn:?}");
    }
}

#[test]
fn piped_table_is_tab_separated_without_header() {
    let drawn = fruit().render(Target::Piped);
    assert_eq!(
        drawn,
        "fig\tpurple\t5\nclementine\torange\t150\nkiwi\tgreen\t12\n"
    );
    let lines: Vec<&str> = drawn.lines().collect();
    assert_eq!(lines.len(), 3, "no header: {drawn:?}");
    for line in lines {
        assert_eq!(line.split('\t').count(), 3, "{line:?}");
    }
    assert!(!drawn.contains("\x1b["), "{drawn:?}");
    assert!(!drawn.contains("COUNT"), "{drawn:?}");
}

#[test]
fn colour_paints_cells_but_not_the_alignment() {
    let drawn = fruit().render(Target::Terminal {
        colour: true,
        width: None,
    });
    let first = drawn.lines().nth(1).unwrap();
    assert_eq!(
        first,
        "\x1b[1mfig\x1b[0m         purple      \x1b[2m5\x1b[0m"
    );
    assert!(!drawn.lines().next().unwrap().contains('\x1b'), "{drawn:?}");
}

/// A tab, a newline or an escape in a value would break the record into
/// more fields or lines, or reach the terminal as a control sequence.
#[test]
fn control_characters_in_a_cell_become_spaces() {
    let mut t = Table::new([Column::left("ID"), Column::left("TEXT")]);
    t.row([Cell::bold("x"), Cell::plain("one\ttwo\nthree\x1b[31m")]);
    assert_eq!(t.render(Target::Piped), "x\tone two three [31m\n");
    assert_eq!(t.render(TERMINAL).lines().count(), 2);
}

/// An empty result is an empty stdout, in both forms (§R16).
#[test]
fn no_records_is_no_output() {
    let t = Table::new([Column::left("ID")]);
    assert_eq!(t.render(TERMINAL), "");
    assert_eq!(t.render(Target::Piped), "");
}

fn fitted(width: usize) -> Target {
    Target::Terminal {
        colour: false,
        width: Some(width),
    }
}

/// A table like `list`: fixed STATUS and ID, optional flexible TAGS, and a
/// flexible TITLE.
fn listing() -> Table<4> {
    let mut t = Table::new([
        Column::left("STATUS"),
        Column::left("ID"),
        Column::left("TAGS").flexible().optional(1),
        Column::left("TITLE").flexible(),
    ]);
    t.row([
        Cell::plain("seed"),
        Cell::bold("a-single-global-taxonomy"),
        Cell::muted("design,schema"),
        Cell::muted("One global taxonomy of tags, not one per domain"),
    ]);
    t.row([
        Cell::plain("refuted"),
        Cell::bold("short"),
        Cell::muted(""),
        Cell::muted("Short"),
    ]);
    t
}

fn widths(drawn: &str) -> Vec<usize> {
    drawn.lines().map(|l| l.chars().count()).collect()
}

/// §R37: a table that already fits is drawn as it was without a width.
#[test]
fn a_table_that_fits_is_not_cut() {
    let whole = listing().render(TERMINAL);
    let natural = widths(&whole).into_iter().max().unwrap();
    for width in [natural, natural + 40] {
        let drawn = listing().draw(fitted(width));
        assert_eq!(drawn.to_string(), whole, "width {width}");
        assert!(drawn.dropped_notice().is_none());
    }
}

/// §R37, §R15: flexible columns give way and end in one `…`; a fixed cell
/// is never cut and no line is wider than the terminal.
#[test]
fn flexible_columns_are_cut_to_the_width() {
    let drawn = listing().draw(fitted(60)).to_string();
    for line in drawn.lines() {
        assert!(line.chars().count() <= 60, "{line:?}");
    }
    assert!(drawn.contains("a-single-global-taxonomy"), "{drawn:?}");
    let lines: Vec<&str> = drawn.lines().collect();
    assert_eq!(lines.len(), 3, "still one line per record: {drawn:?}");
    assert!(lines[1].ends_with('…'), "{:?}", lines[1]);
    assert_eq!(
        lines[1].matches('…').count(),
        2,
        "TAGS and TITLE: {lines:?}"
    );
    // The short cells fit whole, and the columns still line up.
    assert!(lines[2].contains("Short"), "{:?}", lines[2]);
    assert_eq!(starts(lines[0]).len(), 4, "{:?}", lines[0]);
    assert_eq!(starts(lines[1])[..3], starts(lines[0])[..3]);
}

/// Deterministic exact output at a width that cuts, so the split between
/// the flexible columns is pinned.
#[test]
fn the_width_left_is_shared_between_flexible_columns() {
    let mut t = Table::new([
        Column::left("ID"),
        Column::left("TAGS").flexible(),
        Column::left("TITLE").flexible(),
    ]);
    t.row([
        Cell::bold("id"),
        Cell::muted("aaaaaaaaaaaaaaaaaaaa"),
        Cell::plain("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
    ]);
    // 2 for ID, 4 for gutters, 24 for the two others: 12 each.
    assert_eq!(
        t.draw(fitted(30)).to_string(),
        "ID  TAGS          TITLE\n\
         id  aaaaaaaaaaa…  bbbbbbbbbbb…\n"
    );
    // A column needing less than its share gives the rest to the other.
    let mut t = Table::new([
        Column::left("ID"),
        Column::left("TAGS").flexible(),
        Column::left("TITLE").flexible(),
    ]);
    t.row([
        Cell::bold("id"),
        Cell::muted("tags"),
        Cell::plain("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
    ]);
    assert_eq!(
        t.draw(fitted(30)).to_string(),
        "ID  TAGS  TITLE\nid  tags  bbbbbbbbbbbbbbbbbbb…\n"
    );
}

/// A cut cell is cut before it is coloured: the escape stays whole.
#[test]
fn colour_wraps_the_cut_text() {
    let mut t = Table::new([Column::left("ID"), Column::left("TITLE").flexible()]);
    t.row([Cell::bold("a"), Cell::muted("0123456789abcdef")]);
    let drawn = t
        .draw(Target::Terminal {
            colour: true,
            width: Some(14),
        })
        .to_string();
    assert_eq!(
        drawn.lines().nth(1).unwrap(),
        "\x1b[1ma\x1b[0m   \x1b[2m012345678…\x1b[0m"
    );
}

/// §R37: with the fixed columns and the flexible floors too wide, optional
/// columns go lowest order first, and rightmost first among equals.
#[test]
fn optional_columns_are_dropped_in_their_declared_order() {
    let mut t = Table::new([
        Column::left("ID"),
        Column::left("ONE").optional(2),
        Column::left("TWO").optional(1),
        Column::left("THREE").optional(1),
        Column::left("NOTE").flexible(),
    ]);
    t.row([
        Cell::bold("id"),
        Cell::plain("1111"),
        Cell::plain("2222"),
        Cell::plain("3333"),
        Cell::plain("a long note about it"),
    ]);
    let all = t.draw(fitted(200));
    assert!(all.dropped_notice().is_none());
    // Everything fixed fits, the note is held to its floor of 8: 2+4+4+5+8
    // and four gutters is 31.
    let drawn = t.draw(fitted(31));
    assert_eq!(
        drawn.to_string(),
        "ID  ONE   TWO   THREE  NOTE\nid  1111  2222  3333   a long …\n"
    );
    // One column over: THREE goes, being the rightmost of order 1.
    let drawn = t.draw(fitted(30));
    assert_eq!(
        drawn.to_string(),
        "ID  ONE   TWO   NOTE\nid  1111  2222  a long note a…\n"
    );
    let notice = drawn.dropped_notice().expect("a column was dropped");
    assert_eq!(
        notice.line(false).unwrap(),
        "terminal too narrow: left out three; widen it or pipe the output for every column"
    );
    // Then TWO, then ONE.
    let drawn = t.draw(fitted(12));
    assert_eq!(drawn.to_string(), "ID  NOTE\nid  a long …\n");
    assert_eq!(
        drawn.dropped_notice().unwrap().line(false).unwrap(),
        "terminal too narrow: left out three, two, one; widen it or pipe the output for every column"
    );
}

/// §R37: a fixed cell is never cut, and with nothing left to drop the
/// table is drawn as wide as it must be.
#[test]
fn fixed_columns_are_never_cut_nor_dropped() {
    let mut t = Table::new([
        Column::left("ID"),
        Column::left("WHEN"),
        Column::left("WHY").flexible(),
    ]);
    t.row([
        Cell::bold("a-very-long-identifier"),
        Cell::muted("2026-11-29 10:00"),
        Cell::plain("because of reasons that run on and on"),
    ]);
    let drawn = t.draw(fitted(20));
    assert!(drawn.dropped_notice().is_none());
    let drawn = drawn.to_string();
    assert!(drawn.contains("a-very-long-identifier  2026-11-29 10:00  "));
    assert!(drawn.contains("because…"), "{drawn:?}");
}

/// The last column is never given up, even when optional.
#[test]
fn the_last_column_stays() {
    let mut t = Table::new([Column::left("A").optional(1), Column::left("B").optional(2)]);
    t.row([Cell::plain("aaaaaaaaaa"), Cell::plain("bbbbbbbbbb")]);
    assert_eq!(t.draw(fitted(5)).to_string(), "B\nbbbbbbbbbb\n");
}

/// A right-aligned column keeps its digits under the header when cut.
#[test]
fn right_aligned_columns_survive_a_drop() {
    let mut t = Table::new([
        Column::left("ID"),
        Column::left("NOTE").flexible().optional(1),
        Column::right("COUNT"),
    ]);
    t.row([Cell::bold("x"), Cell::plain("some note"), Cell::plain("7")]);
    assert_eq!(t.draw(fitted(10)).to_string(), "ID  COUNT\nx       7\n");
}

/// §R37 limits fitting to the human terminal table: a pipe carries every
/// column in full, whatever the terminal says.
#[test]
fn piped_output_is_whole_whatever_the_width() {
    let t = listing();
    let drawn = t.draw(Target::Piped);
    assert!(drawn.dropped_notice().is_none());
    let text = drawn.to_string();
    assert!(!text.contains('…') && !text.contains("STATUS"), "{text:?}");
    assert_eq!(
        text,
        "seed\ta-single-global-taxonomy\tdesign,schema\tOne global taxonomy of tags, not one per domain\n\
         refuted\tshort\t-\tShort\n"
    );
}
