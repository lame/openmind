//! Reading comma separated files piece by piece, so a file of any size fits in memory.

/// More than any cell of a report has.
const LONGEST_ROW: usize = 1 << 20;

/// What was read of a piece of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<Vec<String>>,
    /// How many bytes these rows take. The next piece begins there.
    pub used: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsvFault {
    /// A quote is opened and never closed, or one row is longer than any report has.
    NeverEnds,
    /// It is a spreadsheet or another binary file.
    NotText,
}

/// Whether more of the file follows this piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    Follows,
    None,
}

/// What separates the cells: the sign that the first line has most of, outside of quotes.
pub fn separator(head: &[u8]) -> u8 {
    let line = head
        .split(|byte| *byte == b'\n' || *byte == b'\r')
        .next()
        .unwrap_or_default();
    let mut counts = [(b',', 0_usize), (b';', 0), (b'\t', 0)];
    let mut is_quoted = false;
    for byte in line {
        is_quoted ^= *byte == b'"';
        for (sign, count) in &mut counts {
            *count = count.saturating_add(usize::from(!is_quoted && byte == sign));
        }
    }
    // The first of those that are equal, so a file of one column has commas.
    let best = counts.iter().rev().max_by_key(|(_, count)| *count);
    best.map_or(b',', |(sign, _)| *sign)
}

/// The mark that some programs put before a text.
pub fn mark_length(bytes: &[u8]) -> usize {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    separator: u8,
}

/// How a cell ended.
#[derive(PartialEq, Eq)]
enum End {
    Cell,
    Row,
    /// The piece is over before the cell is known to be.
    Piece,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn step(&mut self) {
        self.at = self.at.saturating_add(1);
    }

    /// Everything up to the quote that closes the cell. A quote in it is written twice.
    fn quoted(&mut self, cell: &mut Vec<u8>) -> bool {
        self.step();
        while let Some(byte) = self.peek() {
            self.step();
            if byte != b'"' {
                cell.push(byte);
                continue;
            }
            if self.peek() != Some(b'"') {
                return true;
            }
            cell.push(b'"');
            self.step();
        }
        false
    }

    fn cell(&mut self, cell: &mut Vec<u8>) -> End {
        if self.peek() == Some(b'"') && !self.quoted(cell) {
            return End::Piece;
        }
        while let Some(byte) = self.peek() {
            self.step();
            if byte == self.separator {
                return End::Cell;
            }
            match byte {
                b'\n' => return End::Row,
                b'\r' => {
                    self.at = self
                        .at
                        .saturating_add(usize::from(self.peek() == Some(b'\n')));
                    return End::Row;
                }
                _ => cell.push(byte),
            }
        }
        End::Piece
    }

    /// The next row. `None` if the piece ends in the middle of it.
    fn row(&mut self, rest: Rest) -> Option<Vec<String>> {
        let mut row = Vec::new();
        loop {
            let mut cell = Vec::new();
            let start = self.at;
            let end = self.cell(&mut cell);
            if end == End::Piece && (rest == Rest::Follows || self.is_open(start)) {
                return None;
            }
            row.push(unsafe_cell(text(cell)));
            if end != End::Cell {
                return Some(row);
            }
        }
    }

    /// Whether the cell that began here has a quote that nothing closed.
    fn is_open(&self, start: usize) -> bool {
        let cell = self.bytes.get(start..).unwrap_or_default();
        let is_open = cell.iter().fold(false, |open, byte| open ^ (*byte == b'"'));
        cell.starts_with(b"\"") && is_open
    }
}

/// Where Windows-1252 has signs of its own, from 0x80 on. The five that it leaves out stay blank.
const OF_WINDOWS: &str = "\u{20ac}\u{fffd}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\u{2030}\u{160}\u{2039}\u{152}\u{fffd}\u{17d}\u{fffd}\u{fffd}\u{2018}\u{2019}\u{201c}\u{201d}\u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{fffd}\u{17e}\u{178}";

fn of_windows(byte: u8) -> char {
    let own = byte.checked_sub(0x80).map(usize::from);
    let own = own.and_then(|place| OF_WINDOWS.chars().nth(place));
    own.unwrap_or(char::from(byte))
}

/// Files from Windows are often not UTF-8.
fn text(cell: Vec<u8>) -> String {
    let text = String::from_utf8(cell)
        .unwrap_or_else(|wrong| wrong.as_bytes().iter().copied().map(of_windows).collect());
    text.trim().to_owned()
}

/// The next rows of a file, at most `most`. Empty lines are left out.
pub fn rows(bytes: &[u8], separator: u8, most: usize, rest: Rest) -> Result<Rows, CsvFault> {
    if bytes.contains(&0) {
        return Err(CsvFault::NotText);
    }
    let mut reader = Reader {
        bytes,
        at: 0,
        separator,
    };
    let mut read = Rows::default();
    while read.rows.len() < most && reader.at < bytes.len() {
        // The last sign may be the first half of a line's end.
        let Some(row) = reader.row(rest) else {
            let left = bytes.len().saturating_sub(read.used);
            if rest == Rest::None || left > LONGEST_ROW {
                return Err(CsvFault::NeverEnds);
            }
            break;
        };
        read.used = reader.at;
        if row.iter().any(|cell| !cell.is_empty()) {
            read.rows.push(row);
        }
    }
    Ok(read)
}

/// One line of a file. A cell that a spreadsheet would run as a formula gets a sign before it.
pub fn line(cells: &[String]) -> String {
    let mut line = String::new();
    for (place, cell) in cells.iter().enumerate() {
        if place > 0 {
            line.push(',');
        }
        line.push_str(&written(cell));
    }
    line.push_str("\r\n");
    line
}

/// What a spreadsheet takes for the start of a formula. A number below zero is none.
fn is_formula(cell: &str) -> bool {
    let is_number = |rest: &str| {
        rest.chars()
            .all(|sign| sign.is_ascii_digit() || " .()-".contains(sign))
    };
    match cell.split_at_checked(1) {
        Some(("=" | "@" | "\t" | "\r", _)) => true,
        Some(("+" | "-", rest)) => !is_number(rest),
        Some(_) | None => false,
    }
}

fn written(cell: &str) -> String {
    let safe = if is_formula(cell) {
        format!("'{cell}")
    } else {
        cell.to_owned()
    };
    if safe.contains(['"', ',', ';', '\n', '\r', '\t']) || safe != safe.trim() {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// What was in the cell before someone made it safe. Other programs write the sign before every
/// number with a plus or a minus too.
fn unsafe_cell(cell: String) -> String {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@', '\t', '\r']) => rest.to_owned(),
        Some(_) | None => cell,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Vec<String>> {
        rows(text.as_bytes(), separator(text.as_bytes()), 100, Rest::None)
            .unwrap()
            .rows
    }

    #[test]
    fn quotes_hold_commas_lines_and_quotes() {
        let text = "Name,Note\r\n\"Diaz, Ana\",\"said \"\"hi\"\"\nand left\"\r\n\r\nBo,\r\n";
        assert_eq!(
            read(text),
            [
                vec!["Name", "Note"],
                vec!["Diaz, Ana", "said \"hi\"\nand left"],
                vec!["Bo", ""],
            ]
        );
    }

    #[test]
    fn a_file_from_windows_keeps_its_signs() {
        let bytes = b"Name,Price\nZo\xeb O\x92Hara,\x8020\n";
        let read = rows(bytes, b',', 10, Rest::None).unwrap().rows;
        assert_eq!(read[1], ["Zo\u{eb} O\u{2019}Hara", "\u{20ac}20"]);
    }

    #[test]
    fn the_first_line_says_what_separates_the_cells() {
        assert_eq!(read("a;b\n1,5;2")[1], ["1,5", "2"]);
        assert_eq!(read("a\tb\n1\t2")[1], ["1", "2"]);
        assert_eq!(read("\"a;b;c\",d\n1,2")[1], ["1", "2"]);
        assert_eq!(read("only\none")[1], ["one"]);
    }

    #[test]
    fn a_file_reads_the_same_wherever_it_is_cut() {
        let text = "id,note\r\n1,\"a \"\"b\"\"\r\nc\"\r\n2,\u{e9}t\u{e9}\r\n3,last";
        let bytes = text.as_bytes();
        for cut in 0..=bytes.len() {
            let first = rows(&bytes[..cut], b',', 100, Rest::Follows).unwrap();
            let second = rows(&bytes[first.used..], b',', 100, Rest::None).unwrap();
            let both = [first.rows, second.rows].concat();
            assert_eq!(both, read(text), "cut at {cut}");
        }
    }

    #[test]
    fn only_so_many_rows_are_read_at_once() {
        let first = rows(b"1\n2\n3\n", b',', 2, Rest::None).unwrap();
        assert_eq!((first.rows.len(), first.used), (2, 4));
    }

    #[test]
    fn what_is_no_text_or_never_ends_is_refused() {
        let read = |bytes: &[u8]| rows(bytes, b',', 9, Rest::None);
        assert_eq!(read(b"PK\x03\x04\0"), Err(CsvFault::NotText));
        assert_eq!(read(b"a\n\"b"), Err(CsvFault::NeverEnds));
        let long = format!("\"{}", "x".repeat(LONGEST_ROW + 1));
        let endless = rows(long.as_bytes(), b',', 9, Rest::Follows);
        assert_eq!(endless, Err(CsvFault::NeverEnds));
    }

    #[test]
    fn a_file_of_windows_keeps_its_accents() {
        let read = rows(b"Jos\xe9\n", b',', 9, Rest::None).unwrap();
        assert_eq!(read.rows, [["Jos\u{e9}"]]);
    }

    /// The page of the app writes the same file, and its test reads the same list.
    #[test]
    fn what_is_written_reads_back_and_never_runs() {
        let cells: Vec<(String, String)> =
            serde_json::from_str(include_str!("csv_cells.json")).unwrap();
        for (cell, written) in cells {
            let text = line(&[cell.clone(), "end".to_owned()]);
            assert_eq!(text, format!("{written},end\r\n"), "{cell:?}");
            // Spaces around a cell mean nothing.
            assert_eq!(read(&text), [[cell.trim(), "end"]]);
        }
    }

    #[test]
    fn a_number_that_another_program_made_safe_is_a_number() {
        assert_eq!(
            read("'+13055550123,'-12.50,'tis")[0],
            ["+13055550123", "-12.50", "'tis"]
        );
    }
}
