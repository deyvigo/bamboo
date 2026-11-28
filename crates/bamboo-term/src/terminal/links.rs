//! Links in the text (H11.2): the hyperlinks a program marks with `OSC 8`, and the URLs
//! found in the text.
//!
//! A hyperlink goes in the style of its cells, as an index into the [`LinkTable`] of the
//! terminal, so a cell keeps its 8 bytes and the link follows the text into the history
//! and through a reflow. A URL is found only when asked, in the logical line under the
//! pointer.

use std::collections::HashMap;

use super::Terminal;
use super::search::{LineText, Reader};
use super::selection::Point;

/// The most hyperlinks a terminal keeps; text marked after that has none.
pub(super) const MAX_LINKS: usize = 4096;
/// The longest destination kept, in bytes; a longer one starts no hyperlink.
pub(super) const MAX_URI_BYTES: usize = 2048;

/// The schemes a URL in the text starts with, in lowercase.
const SCHEMES: [&str; 5] = ["https://", "http://", "ftp://", "file://", "mailto:"];
/// Characters that end a URL besides blanks and control characters.
const URL_STOPS: &str = "<>\"`";
/// Characters that do not count at the end of a URL: the end of a sentence around it.
const URL_TRAILING: &str = ".,:;!?'";

/// The destination of a hyperlink and the `id` it was given.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct LinkKey {
    id: Option<String>,
    uri: String,
}

/// The hyperlinks of a terminal, each kept once. Index `0` is no link.
#[derive(Debug, Default)]
pub(super) struct LinkTable {
    links: Vec<LinkKey>,
    indices: HashMap<LinkKey, u16>,
}

impl LinkTable {
    /// The index of the hyperlink to `uri` with `id`, adding it the first time. `None`
    /// when the table is full.
    fn intern(&mut self, id: Option<&str>, uri: &str) -> Option<u16> {
        let key = LinkKey {
            id: id.map(str::to_owned),
            uri: uri.to_owned(),
        };
        if let Some(&index) = self.indices.get(&key) {
            return Some(index);
        }
        if self.links.len() >= MAX_LINKS {
            return None;
        }
        self.links.push(key.clone());
        let index = u16::try_from(self.links.len()).ok()?;
        self.indices.insert(key, index);
        Some(index)
    }

    fn get(&self, index: u16) -> Option<&LinkKey> {
        self.links.get(usize::from(index).checked_sub(1)?)
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.links.len()
    }
}

/// A link under the pointer: where it goes and the cells of the view it takes, as
/// `(row, first column, last column)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub uri: String,
    pub cells: Vec<(usize, usize, usize)>,
}

/// The `id` in the parameters of an `OSC 8` (`id=abc:other=x`).
fn link_id(params: &[u8]) -> Option<&str> {
    std::str::from_utf8(params)
        .ok()?
        .split(':')
        .find_map(|param| param.strip_prefix("id="))
        .filter(|id| !id.is_empty())
}

/// The URLs in `chars`, as ranges of indices (end excluded).
fn find_urls(chars: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let boundary = at == 0 || !chars[at - 1].is_alphanumeric();
        let scheme = SCHEMES.iter().find(|scheme| {
            boundary
                && scheme.chars().enumerate().all(|(offset, wanted)| {
                    chars
                        .get(at + offset)
                        .is_some_and(|ch| ch.to_ascii_lowercase() == wanted)
                })
        });
        let Some(scheme) = scheme else {
            at += 1;
            continue;
        };
        let body = at + scheme.len();
        let mut end = body;
        while end < chars.len() {
            let ch = chars[end];
            if ch.is_whitespace() || ch.is_control() || ch == '\0' || URL_STOPS.contains(ch) {
                break;
            }
            end += 1;
        }
        // The end of a sentence, and a closing bracket that opens nothing in the URL.
        while let Some(&last) = chars[body..end].last() {
            let unbalanced = |open: char, close: char| {
                last == close
                    && chars[at..end].iter().filter(|ch| **ch == close).count()
                        > chars[at..end].iter().filter(|ch| **ch == open).count()
            };
            if URL_TRAILING.contains(last) || unbalanced('(', ')') || unbalanced('[', ']') {
                end -= 1;
            } else {
                break;
            }
        }
        if end > body {
            found.push((at, end));
            at = end;
        } else {
            at = body;
        }
    }
    found
}

impl Terminal {
    /// `OSC 8 ; params ; uri`: the text written from now on goes to `uri`, or to nothing
    /// when it is empty. The URI was split at each `;`, which it may have.
    pub(super) fn set_hyperlink(&mut self, params: &[u8], uri: &[&[u8]]) {
        let uri = uri.join(&b';');
        let link = std::str::from_utf8(&uri)
            .ok()
            .filter(|uri| {
                !uri.is_empty() && uri.len() <= MAX_URI_BYTES && !uri.chars().any(char::is_control)
            })
            .and_then(|uri| {
                let index = self.links.intern(link_id(params), uri);
                if index.is_none() {
                    tracing::debug!("hyperlink table full, text written without its link");
                }
                index
            })
            .unwrap_or(0);
        if self.pen.link != link {
            self.pen.link = link;
            self.pen_index = None;
        }
    }

    /// The hyperlink index of the cell of the absolute line `line` at `col`.
    fn link_of(&self, line: u64, col: usize) -> u16 {
        self.styles.get(self.line_cell(line, col).style).link
    }

    /// The link under the cell `(row, col)` of the view: a hyperlink of the program, or
    /// else a URL of the text. The cells it takes in other rows are given while they
    /// show.
    pub fn link_at(&self, row: usize, col: usize) -> Option<Link> {
        if row >= self.rows() || col >= self.cols() {
            return None;
        }
        let line = self.view_line(row);
        let col = self.char_start(line, col);
        let mut text = LineText::default();
        Reader::new(self, false).line_text(line, true, &mut text);
        let here = Point { line, col };
        let link = self.link_of(line, col);
        if link != 0 {
            return self.hyperlink_cells(link, here, &text);
        }
        let at = text.chars.iter().position(|(_, point)| *point == here)?;
        let chars: Vec<char> = text.chars.iter().map(|(ch, _)| *ch).collect();
        let (start, end) = find_urls(&chars)
            .into_iter()
            .find(|(start, end)| (*start..*end).contains(&at))?;
        // A hyperlink of the program in the same cells wins (R4).
        if text.chars[start..end]
            .iter()
            .any(|(_, point)| self.link_of(point.line, point.col) != 0)
        {
            return None;
        }
        Some(Link {
            uri: chars[start..end].iter().collect(),
            cells: self.view_cells(text.chars[start..end].iter().map(|(_, point)| *point)),
        })
    }

    /// The hyperlink `link` under `here`: with an `id`, every cell of the view that has
    /// it; without one, the cells of the logical line next to `here` that have it.
    fn hyperlink_cells(&self, link: u16, here: Point, text: &LineText) -> Option<Link> {
        let key = self.links.get(link)?;
        let points: Vec<Point> = if key.id.is_some() {
            (0..self.rows())
                .flat_map(|row| {
                    let line = self.view_line(row);
                    (0..self.cols()).map(move |col| Point { line, col })
                })
                .filter(|point| self.link_of(point.line, point.col) == link)
                .collect()
        } else {
            // `text` has no blanks at its end; the link may: read the cells themselves.
            let cols = self.cols();
            let cells: Vec<Point> = (text.first..=text.last)
                .flat_map(|line| (0..cols).map(move |col| Point { line, col }))
                .collect();
            let at = cells.iter().position(|point| *point == here)?;
            let has = |point: &Point| self.link_of(point.line, point.col) == link;
            let start = cells[..at]
                .iter()
                .rposition(|p| !has(p))
                .map_or(0, |p| p + 1);
            let end = cells[at..]
                .iter()
                .position(|p| !has(p))
                .map_or(cells.len(), |p| at + p);
            cells[start..end].to_vec()
        };
        Some(Link {
            uri: key.uri.clone(),
            cells: self.view_cells(points.into_iter()),
        })
    }

    /// The cells at `points`, in reading order, as runs of columns of each row of the
    /// view; those out of it are left out.
    fn view_cells(&self, points: impl Iterator<Item = Point>) -> Vec<(usize, usize, usize)> {
        let top = self.view_line(0);
        let rows = self.rows() as u64;
        let mut cells: Vec<(usize, usize, usize)> = Vec::new();
        for point in points {
            if point.line < top || point.line >= top + rows {
                continue;
            }
            let row = (point.line - top) as usize;
            let end = self.char_end(point.line, point.col);
            match cells.last_mut() {
                Some((last_row, _, last)) if *last_row == row && *last + 1 >= point.col => {
                    *last = (*last).max(end);
                }
                _ => cells.push((row, point.col, end)),
            }
        }
        cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Processor;

    fn terminal(rows: usize, cols: usize, text: &str) -> Terminal {
        let mut terminal = Terminal::new(rows, cols);
        Processor::new().advance(&mut terminal, text.as_bytes());
        terminal
    }

    fn urls(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        find_urls(&chars)
            .into_iter()
            .map(|(start, end)| chars[start..end].iter().collect())
            .collect()
    }

    #[test]
    fn urls_are_found_with_their_schemes_and_without_the_end_of_the_sentence() {
        assert_eq!(
            urls("see https://a.dev/x?y=1, or http://b.io. Mail mailto:me@x.org!"),
            ["https://a.dev/x?y=1", "http://b.io", "mailto:me@x.org"]
        );
        assert_eq!(
            urls("ftp://f.net/a file:///tmp/a%20b"),
            ["ftp://f.net/a", "file:///tmp/a%20b"]
        );
        assert_eq!(urls("HTTPS://UP.CASE"), ["HTTPS://UP.CASE"]);
        assert_eq!(urls("<https://in.angle>"), ["https://in.angle"]);
        assert_eq!(urls("\"https://quoted.io\""), ["https://quoted.io"]);
        assert!(urls("xhttps://glued.io https:// nothing").is_empty());
    }

    #[test]
    fn a_closing_bracket_counts_only_when_the_url_opens_one() {
        assert_eq!(
            urls("(https://es.wikipedia.org/wiki/Rust_(lenguaje))"),
            ["https://es.wikipedia.org/wiki/Rust_(lenguaje)"]
        );
        assert_eq!(urls("[https://a.io/x]"), ["https://a.io/x"]);
    }

    #[test]
    fn the_url_under_a_cell_is_found_across_a_split_row_and_not_a_line_break() {
        // 10 columns: the URL is split by the width after `https://a.`.
        let t = terminal(4, 10, "https://a.io/xy\r\nhttps://b\r\n.io");
        let link = t.link_at(1, 2).unwrap();
        assert_eq!(link.uri, "https://a.io/xy");
        assert_eq!(link.cells, [(0, 0, 9), (1, 0, 4)]);
        assert_eq!(t.link_at(2, 3).unwrap().uri, "https://b");
        assert_eq!(t.link_at(3, 0), None);
        assert_eq!(t.link_at(1, 7), None, "a blank after it");
    }

    #[test]
    fn an_osc_8_hyperlink_goes_where_it_says_and_ends_with_an_empty_uri() {
        let t = terminal(
            3,
            30,
            "go \x1b]8;;https://example.com\x1b\\here\x1b]8;;\x1b\\ now",
        );
        let link = t.link_at(0, 4).unwrap();
        assert_eq!(link.uri, "https://example.com");
        assert_eq!(link.cells, [(0, 3, 6)]);
        assert_eq!(t.link_at(0, 8), None);
        assert_eq!(t.link_at(0, 1), None);
    }

    #[test]
    fn a_hyperlink_with_an_id_is_one_link_in_pieces_and_wins_over_a_url() {
        let t = terminal(
            3,
            30,
            "\x1b]8;id=a;https://x.io\x1b\\one\x1b]8;;\x1b\\ - \x1b]8;id=a;https://x.io\x1b\\two\x1b]8;;\x1b\\",
        );
        assert_eq!(t.link_at(0, 0).unwrap().cells, [(0, 0, 2), (0, 6, 8)]);
        let t = terminal(
            3,
            40,
            "\x1b]8;;https://real.io\x1b\\https://shown.io\x1b]8;;\x1b\\",
        );
        assert_eq!(t.link_at(0, 2).unwrap().uri, "https://real.io");
    }

    #[test]
    fn a_hyperlink_survives_sgr_0_the_history_and_a_reflow() {
        let mut t = terminal(
            3,
            20,
            "\x1b]8;;https://x.io\x1b\\a\x1b[1mb\x1b[0mc\x1b]8;;\x1b\\",
        );
        assert_eq!(t.link_at(0, 2).unwrap().cells, [(0, 0, 2)]);
        Processor::new().advance(&mut t, b"\r\n1\r\n2\r\n3");
        t.scroll_up(1);
        assert_eq!(t.link_at(0, 1).unwrap().uri, "https://x.io");
        t.scroll_to_bottom();
        t.resize(3, 10);
        t.scroll_up(1);
        assert_eq!(t.link_at(0, 1).unwrap().uri, "https://x.io");
    }

    #[test]
    fn an_invalid_uri_starts_nothing_and_a_reset_ends_the_link() {
        let long = "x".repeat(MAX_URI_BYTES + 1);
        let t = terminal(3, 20, &format!("\x1b]8;;{long}\x1b\\a"));
        assert_eq!(t.link_at(0, 0), None);
        let mut t = terminal(3, 20, "\x1b]8;;https://x.io\x1b\\a\x1bcb");
        assert_eq!(
            t.link_at(0, 0),
            None,
            "ESC c clears the screen and ends the link"
        );
        Processor::new().advance(&mut t, b"\x1b]8;;https://y.io\x1b\\c");
        assert_eq!(t.link_at(0, 1).unwrap().uri, "https://y.io");
    }

    #[test]
    fn a_full_table_writes_the_text_without_a_link() {
        let mut t = Terminal::new(3, 20);
        let mut processor = Processor::new();
        for n in 0..MAX_LINKS {
            processor.advance(&mut t, format!("\x1b]8;;https://{n}.io\x1b\\").as_bytes());
        }
        assert_eq!(t.links.len(), MAX_LINKS);
        processor.advance(&mut t, b"\x1b]8;;https://more.io\x1b\\z\x1b]8;;\x1b\\");
        assert_eq!(t.links.len(), MAX_LINKS);
        assert_eq!(t.link_at(0, 0), None);
        // A link already kept still works.
        processor.advance(&mut t, b"\x1b]8;;https://5.io\x1b\\w");
        assert_eq!(t.link_at(0, 1).unwrap().uri, "https://5.io");
    }

    #[test]
    fn a_cell_is_still_eight_bytes() {
        assert_eq!(size_of::<crate::Cell>(), 8);
    }
}
