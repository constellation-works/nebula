//! List-shaped output: one kind of table, drawn by one renderer.
//!
//! On a terminal a table is borderless (STD-01 §R14): one header row, then
//! one line per record, columns two spaces apart, numbers right-aligned under
//! their header, and `-` in an absent cell. Anything else gets one
//! tab-separated line per record, with no header and no colour (§R9), and
//! every column present, so `cut -f` never shifts.
//!
//! A terminal table fits the terminal (§R37). Each column is declared fixed
//! (identifiers, states, times, numbers: the default, and never cut) or
//! [`flexible`](Column::flexible) (prose), and a column may be declared
//! [`optional`](Column::optional), with the order it is given up in. The
//! fixed columns keep their natural width; the flexible ones share what is
//! left, and a cell that does not fit ends in a single `…` (§R15). A flexible
//! column is never squeezed below [`FLOOR`] characters (or its header, if that
//! is longer), so it stays legible; when the fixed columns and those floors
//! together overrun the width, the optional columns are dropped, lowest order
//! first and the rightmost first among equals, and [`Drawn::dropped_notice`]
//! names them for stderr. A fixed cell is never cut, so a table of fixed
//! columns too wide for the terminal still wraps, because no declared column
//! is left to give up.
//!
//! With no width known, or for piped output, nothing is cut and nothing is
//! dropped (§R15): a column is as wide as its longest cell, and a long cell
//! makes a long line.
//!
//! Which form, and whether it is coloured, is the caller's [`Target`], which
//! [`Target::stdout`] takes from the output layer's one gate. The renderer
//! never asks the environment, so a test hands it either form.
//!
//! `list`, `inbox`, `near`, `tag list`, `review --short` and `log` are
//! tables. `trace` (a tree on a terminal, its own lines otherwise), `impact`,
//! `check`, `show` and `review`'s markdown are not, and neither are the
//! `near:` block under `capture` and `promote` or `triage`'s candidates.

use super::Notice;
use crate::output::{self, Role, Stream};
use std::fmt::{self, Write as _};

/// The fewest characters a flexible column is squeezed to, unless its own
/// cells are shorter. A cut cell keeps this many with its `…`.
const FLOOR: usize = 8;

/// The gutter between two columns.
const GUTTER: usize = 2;

/// Where a table is going, as far as its form is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A terminal: the aligned table, coloured when `colour` says so, and
    /// fitted to `width` columns when one is known. With `None` it is never
    /// cut (§R15).
    Terminal { colour: bool, width: Option<usize> },
    /// A pipe or a file: tab-separated lines, never coloured.
    Piped,
}

impl Target {
    /// stdout's target, as the output layer's gate decides it.
    pub(crate) fn stdout() -> Self {
        if output::stdout_on_terminal() {
            Self::Terminal {
                colour: output::colours(Stream::Stdout),
                width: output::stdout_width(),
            }
        } else {
            Self::Piped
        }
    }
}

/// Which side of its column a cell sits against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    /// For numbers, so their digits line up under the header.
    Right,
}

/// A column: its header, how its cells are aligned, and how it gives way
/// when the terminal is narrow. It is fixed and required unless declared
/// otherwise.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Column {
    header: &'static str,
    align: Align,
    flexible: bool,
    /// The order the column is dropped in, lowest first, if it may be.
    drop_order: Option<u8>,
}

impl Column {
    /// A column of text.
    pub(crate) const fn left(header: &'static str) -> Self {
        Self {
            header,
            align: Align::Left,
            flexible: false,
            drop_order: None,
        }
    }

    /// A column of numbers.
    pub(crate) const fn right(header: &'static str) -> Self {
        Self {
            header,
            align: Align::Right,
            flexible: false,
            drop_order: None,
        }
    }

    /// Prose: a column that is cut to fit, with `…`, while a fixed column
    /// keeps its width. Whatever is cut must stay whole in `--json` or `show`.
    pub(crate) const fn flexible(self) -> Self {
        Self {
            flexible: true,
            ..self
        }
    }

    /// A column the command can do without on a narrow terminal. Optional
    /// columns go in `order`, lowest first; of equal orders the rightmost
    /// goes first. A table never drops its last column.
    pub(crate) const fn optional(self, order: u8) -> Self {
        Self {
            drop_order: Some(order),
            ..self
        }
    }
}

/// How a cell is shown when colour is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    Role(Role),
    /// Emphasis for an identifier, which is no colour and so no role.
    Bold,
}

/// One value in a row.
#[derive(Debug, Clone)]
pub(crate) struct Cell {
    text: String,
    ink: Ink,
}

impl Cell {
    /// `text` in `role`'s colour.
    ///
    /// A control character becomes a space, so a record stays one line and
    /// its fields stay put, and `text` can carry no escape of its own. An
    /// empty or blank value is absent, and shows as `-`.
    pub(crate) fn new(role: Role, text: impl Into<String>) -> Self {
        let text: String = text
            .into()
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let text = if text.trim().is_empty() {
            "-".to_string()
        } else {
            text
        };
        Self {
            text,
            ink: Ink::Role(role),
        }
    }

    /// Plain text.
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self::new(Role::Neutral, text)
    }

    /// Secondary text.
    pub(crate) fn muted(text: impl Into<String>) -> Self {
        Self::new(Role::Muted, text)
    }

    /// An identifier, in bold.
    pub(crate) fn bold(text: impl Into<String>) -> Self {
        Self {
            ink: Ink::Bold,
            ..Self::plain(text)
        }
    }

    /// Characters a terminal shows for the cell. Each is taken as one column
    /// wide, which a wide script is not; such a row is still whole, only
    /// out of line.
    fn width(&self) -> usize {
        self.text.chars().count()
    }

    /// The cell as shown in `width` characters: whole when it fits, else cut
    /// to end in a single `…`. Cut before it is coloured, so no escape is
    /// ever split.
    fn painted(&self, colour: bool, width: usize) -> String {
        let cut;
        let text = if self.width() > width {
            cut = self
                .text
                .chars()
                .take(width.saturating_sub(1))
                .chain(std::iter::once('…'))
                .collect::<String>();
            cut.as_str()
        } else {
            self.text.as_str()
        };
        match self.ink {
            Ink::Role(role) => output::paint_if(colour, role, text),
            Ink::Bold => output::bold_if(colour, text),
        }
    }
}

/// A table of `N` columns, built a row at a time and rendered once.
#[derive(Debug, Clone)]
pub(crate) struct Table<const N: usize> {
    columns: [Column; N],
    rows: Vec<[Cell; N]>,
}

impl<const N: usize> Table<N> {
    pub(crate) fn new(columns: [Column; N]) -> Self {
        Self {
            columns,
            rows: Vec::new(),
        }
    }

    /// Add a record.
    pub(crate) fn row(&mut self, cells: [Cell; N]) {
        self.rows.push(cells);
    }

    /// The table for `target`, one line per record, and the columns a narrow
    /// terminal cost it. With no records it is nothing at all, header
    /// included: an empty result leaves stdout empty, and its notice says so
    /// on stderr (§R16).
    pub(crate) fn draw(&self, target: Target) -> Drawn {
        let mut out = Drawn {
            text: String::new(),
            dropped: Vec::new(),
        };
        if self.rows.is_empty() {
            return out;
        }
        match target {
            Target::Piped => {
                for row in &self.rows {
                    let fields: Vec<&str> = row.iter().map(|c| c.text.as_str()).collect();
                    let _ = writeln!(out.text, "{}", fields.join("\t"));
                }
            }
            Target::Terminal { colour, width } => {
                let Fit {
                    shown,
                    widths,
                    dropped,
                } = self.fit(width);
                let header = shown.iter().zip(&widths).map(|(&i, &w)| {
                    let header = self.columns[i].header;
                    (header.to_string(), header.chars().count(), w)
                });
                self.line(&mut out.text, &shown, header);
                for row in &self.rows {
                    let cells = shown.iter().zip(&widths).map(|(&i, &w)| {
                        let cell = &row[i];
                        (cell.painted(colour, w), cell.width().min(w), w)
                    });
                    self.line(&mut out.text, &shown, cells);
                }
                out.dropped = dropped;
            }
        }
        out
    }

    /// Which columns show, and how wide each is, for a terminal `width`
    /// columns across, or for no width at all.
    fn fit(&self, width: Option<usize>) -> Fit {
        let natural: Vec<usize> = (0..N)
            .map(|i| {
                self.rows
                    .iter()
                    .map(|row| row[i].width())
                    .fold(self.columns[i].header.chars().count(), usize::max)
            })
            .collect();
        let mut shown: Vec<usize> = (0..N).collect();
        let Some(width) = width else {
            return Fit {
                widths: natural,
                shown,
                dropped: Vec::new(),
            };
        };
        // The least each column can be: its width if fixed, its floor if not.
        let least = |i: usize| {
            if self.columns[i].flexible {
                natural[i].min(FLOOR.max(self.columns[i].header.chars().count()))
            } else {
                natural[i]
            }
        };
        let needed = |shown: &[usize]| {
            shown.iter().map(|&i| least(i)).sum::<usize>() + GUTTER * (shown.len() - 1)
        };
        let mut dropped = Vec::new();
        while needed(&shown) > width && shown.len() > 1 {
            let next = shown
                .iter()
                .enumerate()
                .filter_map(|(at, &i)| self.columns[i].drop_order.map(|order| (order, at)))
                .min_by_key(|&(order, at)| (order, std::cmp::Reverse(at)));
            let Some((_, at)) = next else { break };
            dropped.push(self.columns[shown.remove(at)].header);
        }
        // What is left over goes to the flexible columns, a share each; one
        // that needs less than its share gives the rest back to the others.
        let mut widths: Vec<usize> = shown.iter().map(|&i| least(i)).collect();
        let mut spare = width.saturating_sub(needed(&shown));
        loop {
            let hungry: Vec<usize> = (0..shown.len())
                .filter(|&at| widths[at] < natural[shown[at]] && self.columns[shown[at]].flexible)
                .collect();
            if spare == 0 || hungry.is_empty() {
                break;
            }
            let each = spare / hungry.len();
            if each == 0 {
                for &at in hungry.iter().take(spare) {
                    widths[at] += 1;
                }
                break;
            }
            for at in hungry {
                let give = each.min(natural[shown[at]] - widths[at]);
                widths[at] += give;
                spare -= give;
            }
        }
        Fit {
            shown,
            widths,
            dropped,
        }
    }

    /// One aligned line of `(shown, characters, width)` cells for the
    /// columns `shown`, a gutter between them and nothing after the last.
    fn line(
        &self,
        out: &mut String,
        shown: &[usize],
        cells: impl Iterator<Item = (String, usize, usize)>,
    ) {
        let last = shown.len() - 1;
        for (at, (text, chars, width)) in cells.enumerate() {
            if at > 0 {
                out.push_str(&" ".repeat(GUTTER));
            }
            let pad = " ".repeat(width - chars);
            match self.columns[shown[at]].align {
                Align::Right => {
                    out.push_str(&pad);
                    out.push_str(&text);
                }
                Align::Left if at == last => out.push_str(&text),
                Align::Left => {
                    out.push_str(&text);
                    out.push_str(&pad);
                }
            }
        }
        out.push('\n');
    }
}

/// The columns a terminal table shows and how wide each is.
struct Fit {
    /// Indexes of the columns drawn, in order.
    shown: Vec<usize>,
    /// The width of each of them, parallel to `shown`.
    widths: Vec<usize>,
    /// Headers of the optional columns given up, in the order they went.
    dropped: Vec<&'static str>,
}

/// A rendered table, and the columns a narrow terminal made it give up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drawn {
    text: String,
    dropped: Vec<&'static str>,
}

impl Drawn {
    /// The stderr notice naming the columns left out, if any were (§R37).
    pub(crate) fn dropped_notice(&self) -> Option<Notice> {
        if self.dropped.is_empty() {
            return None;
        }
        let names: Vec<String> = self.dropped.iter().map(|h| h.to_lowercase()).collect();
        Some(Notice::always(format!(
            "terminal too narrow: left out {}; widen it or pipe the output for every column",
            names.join(", ")
        )))
    }
}

/// What goes to stdout: the table.
impl fmt::Display for Drawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
