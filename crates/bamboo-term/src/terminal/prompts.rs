//! Moving between the prompts the shell marked (`OSC 133`, H10.5) and selecting the
//! output of a command.
//!
//! A row is a prompt when its first cell has [`Cell::PROMPT`], and the output of a
//! command starts on a row with [`Cell::OUTPUT`]. A command goes from a prompt to the row
//! before the next one; its output, from the first output row after its prompt to its end.
//! The rows are read by absolute line, through the history and then the screen, from the
//! view outwards, and the search stops at what it looks for.

use super::Terminal;
use crate::Cell;

impl Terminal {
    /// The first absolute line that still exists.
    fn first_line(&self) -> u64 {
        self.history.discarded()
    }

    /// The last absolute line: the bottom row of the screen.
    fn last_line(&self) -> u64 {
        self.screen_line() + self.rows() as u64 - 1
    }

    fn marks_of(&self, line: u64) -> u16 {
        self.line_cell(line, 0).flags & Cell::MARKS
    }

    fn is_prompt(&self, line: u64) -> bool {
        self.marks_of(line) & Cell::PROMPT != 0
    }

    /// Whether the absolute line has no text: only spaces, whatever their style.
    fn is_blank(&self, line: u64) -> bool {
        (0..self.cols()).all(|col| self.line_cell(line, col).ch == ' ')
    }

    /// Scrolls the view so that the `n`-th prompt above its top row (`n` < 0) or below
    /// it (`n` > 0) is at the top; the farthest one there is when there are fewer. A
    /// prompt among the last rows, which cannot go to the top, takes the view back to the
    /// live screen. Says whether the view moved; nothing happens without a prompt that
    /// way, or on the alternate screen.
    pub fn jump_to_prompt(&mut self, n: i32) -> bool {
        if self.inactive.is_some() || n == 0 {
            return false;
        }
        let top = self.view_line(0);
        let wanted = n.unsigned_abs() as usize;
        let mut found = None;
        let mut count = 0;
        let mut visit = |line: u64, this: &Self| {
            if this.is_prompt(line) {
                found = Some(line);
                count += 1;
            }
            count == wanted
        };
        if n < 0 {
            for line in (self.first_line()..top).rev() {
                if visit(line, self) {
                    break;
                }
            }
        } else {
            for line in top + 1..=self.last_line() {
                if visit(line, self) {
                    break;
                }
            }
        }
        let Some(line) = found else {
            return false;
        };
        let offset = self.screen_line().saturating_sub(line);
        self.set_display_offset(offset as usize)
    }

    /// Selects by whole rows the output of the command on the row `view_row` of the view
    /// (the one under the pointer). Without a row, or when that command has no output, the
    /// output of the last command that has one. Says whether anything was selected;
    /// nothing changes otherwise, or on the alternate screen.
    pub fn select_command_output(&mut self, view_row: Option<usize>) -> bool {
        if self.inactive.is_some() {
            return false;
        }
        let under = view_row
            .filter(|&row| row < self.rows())
            .map(|row| self.view_line(row))
            .and_then(|line| self.output_of_command_at(line));
        let Some((first, last)) = under.or_else(|| self.last_output()) else {
            return false;
        };
        self.select_lines(first, last);
        true
    }

    /// The first and last line of the output of the command that `line` is in.
    fn output_of_command_at(&self, line: u64) -> Option<(u64, u64)> {
        let start = (self.first_line()..=line)
            .rev()
            .find(|&line| self.is_prompt(line));
        let end = (line + 1..=self.last_line())
            .find(|&line| self.is_prompt(line))
            .unwrap_or(self.last_line() + 1);
        self.output_between(start, end)
    }

    /// The output of the last command that has one, looking from the bottom up.
    fn last_output(&self) -> Option<(u64, u64)> {
        let mut end = self.last_line() + 1;
        loop {
            let start = (self.first_line()..end)
                .rev()
                .find(|&line| self.is_prompt(line));
            if let Some(output) = self.output_between(start, end) {
                return Some(output);
            }
            match start {
                Some(start) if start > self.first_line() => end = start,
                _ => return None,
            }
        }
    }

    /// The output of the command that starts on the prompt `start` (or at the first line,
    /// when its prompt is gone) and ends before the line `end`: from its first output row
    /// to its last row with text. `None` when it has no output.
    fn output_between(&self, start: Option<u64>, end: u64) -> Option<(u64, u64)> {
        // The prompt row itself is the command line, not output.
        let from = start.map_or(self.first_line(), |start| start + 1);
        let first = (from..end).find(|&line| self.marks_of(line) & Cell::OUTPUT != 0)?;
        let last = (first..end).rev().find(|&line| !self.is_blank(line))?;
        Some((first, last))
    }
}
