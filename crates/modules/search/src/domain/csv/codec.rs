//! CSV as RFC 4180 writes it, by hand. Reading it takes one pass over the
//! text, whatever it holds.

use super::problem::{FileError, MAX_IMPORT_COLUMNS};

const BOM: char = '\u{feff}';

/// What goes between two cells of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Separator {
    #[default]
    Comma,
    /// What a spreadsheet expects where the comma is the decimal sign.
    Semicolon,
}

impl Separator {
    fn character(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Semicolon => ';',
        }
    }
}

/// The rows as a file a spreadsheet opens: UTF-8 with its mark and CRLF.
pub(super) fn write<'a>(
    rows: impl IntoIterator<Item = Vec<&'a str>>,
    separator: Separator,
) -> String {
    let mut text = String::from(BOM);
    for row in rows {
        for (position, cell) in row.into_iter().enumerate() {
            if position > 0 {
                text.push(separator.character());
            }
            write_cell(&mut text, cell);
        }
        text.push_str("\r\n");
    }
    text
}

fn write_cell(text: &mut String, cell: &str) {
    let quoted = cell.contains(['"', ',', ';', '\t', '\r', '\n']);
    if quoted {
        text.push('"');
    }
    for piece in pieces(cell) {
        if runs_as_formula(piece) {
            text.push('\'');
        }
        text.push_str(&piece.replace('"', "\"\""));
    }
    if quoted {
        text.push('"');
    }
}

/// What a cell breaks into if a spreadsheet takes another separator than the
/// one of the file: then its quotes, in the middle of a cell, say nothing.
fn pieces(cell: &str) -> impl Iterator<Item = &str> {
    cell.split_inclusive([',', ';', '\t', '\r', '\n'])
}

/// Whether a piece gets a `'` in front: a spreadsheet would run one that
/// starts with a sign of a formula. One that already starts with `'` and
/// then such a sign gets another, so that reading takes off only the one
/// written and every cell comes back as it was.
fn runs_as_formula(piece: &str) -> bool {
    piece
        .trim_start_matches('\'')
        .starts_with(['=', '+', '-', '@'])
}

/// Takes off the `'` that [`write_cell`] puts.
pub(super) fn unguarded(cell: &str) -> String {
    pieces(cell).map(unguarded_piece).collect()
}

/// Takes off only the first one, which others put in their files too.
pub(super) fn unguarded_start(cell: &str) -> &str {
    unguarded_piece(cell)
}

fn unguarded_piece(piece: &str) -> &str {
    piece
        .strip_prefix('\'')
        .filter(|rest| runs_as_formula(rest))
        .unwrap_or(piece)
}

/// A row of a file, with its number as a spreadsheet shows it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) number: u32,
    pub(super) cells: Vec<String>,
}

/// The header and the rows of a file, as they are written: whoever knows
/// where the file comes from takes off its `'`. Blank lines are skipped, but counted.
/// Reading stops at the first row beyond `max_rows`.
pub(super) fn read(bytes: &[u8], max_rows: usize) -> Result<(Record, Vec<Record>), FileError> {
    let text = std::str::from_utf8(bytes).map_err(|_| FileError::Unreadable)?;
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let mut reader = Reader {
        text,
        at: 0,
        separator: separator_of(text),
        number: 0,
    };
    // One more than allowed, to notice it.
    let header = reader
        .next_filled(MAX_IMPORT_COLUMNS + 1)?
        .ok_or(FileError::Empty)?;
    if header.cells.len() > MAX_IMPORT_COLUMNS {
        return Err(FileError::Unreadable);
    }
    let mut rows = Vec::new();
    while let Some(mut row) = reader.next_filled(header.cells.len())? {
        if rows.len() == max_rows {
            return Err(FileError::TooManyRows);
        }
        row.cells.resize(header.cells.len(), String::new());
        rows.push(row);
    }
    Ok((header, rows))
}

/// `;` if the first line that says something has more of them than commas,
/// outside quotes; `,` otherwise.
fn separator_of(text: &str) -> u8 {
    let (mut commas, mut semicolons, mut quoted) = (0_usize, 0_usize, false);
    for byte in text.trim_start_matches(['\r', '\n']).bytes() {
        match byte {
            b'"' => quoted = !quoted,
            b',' if !quoted => commas += 1,
            b';' if !quoted => semicolons += 1,
            b'\r' | b'\n' if !quoted => break,
            _ => {}
        }
    }
    if semicolons > commas { b';' } else { b',' }
}

struct Reader<'a> {
    text: &'a str,
    /// In bytes. It only stops at ASCII ones or the end, so the text can
    /// always be cut there.
    at: usize,
    separator: u8,
    /// Of the last row read.
    number: u32,
}

impl Reader<'_> {
    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// The next row with something in its first `keep` cells.
    fn next_filled(&mut self, keep: usize) -> Result<Option<Record>, FileError> {
        let mut cells = Vec::new();
        while self.at < self.text.len() {
            self.number = self.number.saturating_add(1);
            cells.clear();
            self.row(keep, &mut cells)?;
            if cells.iter().any(|cell| !cell.is_empty()) {
                return Ok(Some(Record {
                    number: self.number,
                    cells,
                }));
            }
        }
        Ok(None)
    }

    /// Reads one row and its line break, keeping its first `keep` cells.
    fn row(&mut self, keep: usize, cells: &mut Vec<String>) -> Result<(), FileError> {
        loop {
            let kept = cells.len() < keep;
            let cell = self.cell(kept)?;
            if kept {
                cells.push(cell);
            }
            let end = self.byte();
            self.at += usize::from(end.is_some());
            match end {
                Some(byte) if byte == self.separator => {}
                Some(b'\r') => {
                    self.at += usize::from(self.byte() == Some(b'\n'));
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }
    }

    /// Reads up to the separator or the line break that ends the cell. A
    /// cell that is not kept is gone over without copying it.
    fn cell(&mut self, kept: bool) -> Result<String, FileError> {
        let mut cell = String::new();
        if self.byte() == Some(b'"') {
            self.at += 1;
            loop {
                let rest = &self.text[self.at..];
                let quote = rest.find('"').ok_or(FileError::Unreadable)?;
                if kept {
                    cell.push_str(&rest[..quote]);
                }
                self.at += quote + 1;
                if self.byte() != Some(b'"') {
                    break;
                }
                if kept {
                    cell.push('"');
                }
                self.at += 1;
            }
        }
        // Unquoted, or what follows the closing quote; a quote here is one
        // more character.
        let rest = &self.text[self.at..];
        let end = rest
            .bytes()
            .position(|byte| byte == self.separator || byte == b'\r' || byte == b'\n')
            .unwrap_or(rest.len());
        if kept {
            cell.push_str(&rest[..end]);
        }
        self.at += end;
        Ok(cell)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::time::{Duration, Instant};

    use super::*;

    fn rows(text: &str) -> Vec<(u32, Vec<String>)> {
        let (header, rows) = read(text.as_bytes(), 500).unwrap();
        std::iter::once(header)
            .chain(rows)
            .map(|record| (record.number, record.cells))
            .collect()
    }

    fn row(number: u32, cells: &[&str]) -> (u32, Vec<String>) {
        (
            number,
            cells.iter().map(|cell| (*cell).to_owned()).collect(),
        )
    }

    #[test]
    fn what_is_written_is_read_back() {
        let cells = [
            "",
            "plain",
            "a,b;c",
            "say \"hi\"",
            "\"",
            "two\nlines",
            "two\r\nlines",
            "one\rreturn",
            "=1+1",
            "+34",
            "-",
            "@all",
            "\tindented",
            "\rreturn first",
            "'quoted'",
            "'",
            "''",
            "'=not a formula",
            "''-twice",
            "x;=1+1;y",
            "x,'=1+1",
            "\t=1",
            "\r\n\r\n- a\n''- b;",
            "  spaces  ",
            "ñandú 🌳",
        ];
        let header: Vec<&str> = cells.to_vec();
        for separator in [Separator::Comma, Separator::Semicolon] {
            let written = write([header.clone(), header.clone()], separator);
            for (_, read) in rows(&written) {
                let read: Vec<_> = read.iter().map(|cell| unguarded(cell)).collect();
                assert_eq!(read, cells);
            }
        }
    }

    #[test]
    fn only_a_quote_before_a_sign_of_a_formula_is_added_and_removed() {
        let written = write([vec!["=a", "'=a", "'a"]], Separator::Comma);
        assert_eq!(written, "\u{feff}'=a,''=a,'a\r\n");
        for (written, read) in [("'=a", "=a"), ("''=a", "'=a"), ("'a", "'a")] {
            assert_eq!(unguarded(written), read);
            assert_eq!(unguarded_start(written), read);
        }
    }

    #[test]
    fn no_piece_of_a_cell_starts_a_formula_with_any_separator() {
        let hidden = ["a;=1", "a,+1", "a\t-1", "a\n@b", "a\r=1", "\t=1", "a;'=1"];
        for separator in [Separator::Comma, Separator::Semicolon] {
            let written = write([hidden.to_vec()], separator);
            for piece in written.split([',', ';', '\t', '\r', '\n', '"']) {
                assert!(!piece.starts_with(['=', '+', '-', '@']), "{written:?}");
            }
        }
    }

    #[test]
    fn a_file_of_others_only_loses_the_first_one() {
        assert_eq!(unguarded_start("'=a,'-b"), "=a,'-b");
    }

    #[test]
    fn every_line_break_and_the_mark_are_read() {
        assert_eq!(
            rows("\u{feff}a,b\n1,2\r\n3,4\r5,6"),
            [
                row(1, &["a", "b"]),
                row(2, &["1", "2"]),
                row(3, &["3", "4"]),
                row(4, &["5", "6"]),
            ]
        );
    }

    #[test]
    fn blank_rows_are_skipped_and_counted() {
        assert_eq!(
            rows("a,b\n\n,\n\"x\ny\",2\n\n3,\n"),
            [
                row(1, &["a", "b"]),
                row(4, &["x\ny", "2"]),
                row(6, &["3", ""])
            ]
        );
    }

    #[test]
    fn short_rows_are_filled_and_long_ones_cut() {
        assert_eq!(
            rows("a,b\n1\n1,2,3")[1..],
            [row(2, &["1", ""]), row(3, &["1", "2"])]
        );
    }

    #[test]
    fn the_header_chooses_the_separator() {
        assert_eq!(
            rows("\"a,b,c\";d;e\n1,5;2;3")[1],
            row(2, &["1,5", "2", "3"])
        );
        assert_eq!(rows("\n\na;b\n1;2")[1], row(4, &["1", "2"]));
        assert_eq!(rows("a,b;c\n1,2;3")[1], row(2, &["1", "2;3"]));
    }

    #[test]
    fn a_file_that_cannot_be_read_says_why() {
        for (bytes, error) in [
            (&b""[..], FileError::Empty),
            (b"\r\n\n,,\n", FileError::Empty),
            (b"\xff\xfea\0", FileError::Unreadable),
            (b"a\n\"open", FileError::Unreadable),
            (b"a\n\"open\"\"", FileError::Unreadable),
        ] {
            assert_eq!(read(bytes, 500), Err(error), "{bytes:?}");
        }
        let columns = "a,".repeat(MAX_IMPORT_COLUMNS);
        assert_eq!(read(columns.as_bytes(), 500), Err(FileError::Unreadable));
    }

    #[test]
    fn it_stops_at_the_first_row_too_many() {
        // The quote after it is never reached.
        let text = format!("a\n{}\"open", "1\n".repeat(501));
        assert_eq!(read(text.as_bytes(), 500), Err(FileError::TooManyRows));
    }

    #[test]
    fn any_five_mebibytes_are_read_fast() {
        const SIZE: usize = 5 * 1024 * 1024;
        let files = [
            "\"".repeat(SIZE),
            ",".repeat(SIZE),
            ";".repeat(SIZE),
            "\n".repeat(SIZE),
            "\r".repeat(SIZE),
            "a".repeat(SIZE),
            "a,\n".repeat(SIZE / 3),
            format!("a\n{}", ",".repeat(SIZE)),
            format!("a\n\"{}", "\"\"".repeat(SIZE / 2)),
        ];
        let started = Instant::now();
        for file in &files {
            // Whatever it answers, it answers.
            let _ = read(file.as_bytes(), 500);
        }
        // Far above what a linear pass takes even without optimizing, and
        // far below a quadratic one.
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
